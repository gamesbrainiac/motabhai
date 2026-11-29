//! S3: the output uploaded to a bucket, by Amazon S3's REST API.
//!
//! The bucket is listed first (`ListObjectsV2`, under the prefix). A file is
//! uploaded (`PutObject`) when the bucket has no object for it or the
//! object's `ETag` is not the file's MD5, and with `delete`, every listed
//! object the output does not have is deleted (`DeleteObject`). An object
//! uploaded in parts has an `ETag` that is not an MD5, so it is uploaded again
//! once, and from then on compares as unchanged.
//!
//! Amazon S3 buckets are addressed as `https://<bucket>.s3.<region>.amazonaws.com/`
//! (or by path, for names with dots); with an `endpoint`, as
//! `<endpoint>/<bucket>/`, which is what other services with this API
//! expect. Every request is signed with AWS Signature Version 4.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use md5::Md5;
use motabhai_core::{Error, Result};
use sha2::{Digest, Sha256};

/// An S3 target's settings.
#[allow(clippy::struct_field_names)]
pub(crate) struct Bucket<'a> {
    pub target: &'a str,
    pub bucket: &'a str,
    pub region: &'a str,
    pub endpoint: Option<&'a str>,
    pub prefix: &'a str,
    pub delete: bool,
}

/// The environment variables credentials come from.
const ACCESS_KEY_VAR: &str = "AWS_ACCESS_KEY_ID";
const SECRET_KEY_VAR: &str = "AWS_SECRET_ACCESS_KEY";
const SESSION_TOKEN_VAR: &str = "AWS_SESSION_TOKEN";

/// The SHA-256 of an empty body.
const EMPTY_SHA256: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

pub(crate) struct Credentials {
    access_key: String,
    secret_key: String,
    session_token: Option<String>,
}

impl Credentials {
    pub(crate) fn from_env(target: &str) -> Result<Self> {
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        let required = |name: &str| {
            var(name).ok_or_else(|| Error::DeployCredentials {
                target: target.to_owned(),
                variable: name.to_owned(),
            })
        };
        Ok(Self {
            access_key: required(ACCESS_KEY_VAR)?,
            secret_key: required(SECRET_KEY_VAR)?,
            session_token: var(SESSION_TOKEN_VAR),
        })
    }
}

pub(crate) fn deploy(bucket: &Bucket<'_>, output_dir: &Path) -> Result<crate::Deployed> {
    let client = Client {
        credentials: Credentials::from_env(bucket.target)?,
        agent: ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_connect(Some(std::time::Duration::from_secs(15)))
            .build()
            .into(),
        bucket,
    };

    let remote = client.list()?;
    let mut uploaded = 0;
    let mut unchanged = 0;
    let mut local = std::collections::HashSet::new();
    for file in crate::files(output_dir)? {
        let key = format!("{}{file}", bucket.prefix);
        let path = output_dir.join(&file);
        let bytes = std::fs::read(&path).map_err(|e| Error::io(&path, e))?;
        if remote.get(&key).map(String::as_str) == Some(hex(&Md5::digest(&bytes)).as_str()) {
            unchanged += 1;
        } else {
            let extension = file.rsplit_once('.').map_or("", |(_, e)| e);
            let content_type = motabhai_core::media::content_type(&extension.to_ascii_lowercase());
            client.put(&key, &bytes, content_type)?;
            uploaded += 1;
        }
        local.insert(key);
    }
    let mut deleted = 0;
    if bucket.delete {
        for key in remote.keys().filter(|k| !local.contains(*k)) {
            client.delete(key)?;
            deleted += 1;
        }
    }
    Ok(crate::Deployed::Uploaded {
        uploaded,
        deleted,
        unchanged,
    })
}

struct Client<'a> {
    credentials: Credentials,
    agent: ureq::Agent,
    bucket: &'a Bucket<'a>,
}

impl Client<'_> {
    /// The bucket's URL without a trailing `/`, and its host.
    fn base(&self) -> (String, String) {
        let Bucket {
            bucket,
            region,
            endpoint,
            ..
        } = self.bucket;
        let url = match endpoint {
            Some(endpoint) => format!("{endpoint}/{bucket}"),
            None if bucket.contains('.') => format!("https://s3.{region}.amazonaws.com/{bucket}"),
            None => format!("https://{bucket}.s3.{region}.amazonaws.com"),
        };
        let host = url
            .split_once("://")
            .map_or(url.as_str(), |(_, rest)| rest)
            .split('/')
            .next()
            .unwrap_or_default()
            .to_owned();
        (url, host)
    }

    /// Every object under the prefix, with its `ETag`.
    fn list(&self) -> Result<BTreeMap<String, String>> {
        let mut objects = BTreeMap::new();
        let mut token: Option<String> = None;
        loop {
            let mut query = vec![
                ("list-type".to_owned(), "2".to_owned()),
                ("prefix".to_owned(), self.bucket.prefix.to_owned()),
            ];
            if let Some(token) = &token {
                query.push(("continuation-token".to_owned(), token.clone()));
            }
            let body = self.send("GET", "", &query, None, "list the bucket")?;
            for contents in elements(&body, "Contents") {
                if let (Some(key), Some(etag)) = (
                    elements(contents, "Key").next(),
                    elements(contents, "ETag").next(),
                ) {
                    objects.insert(unescape(key), unescape(etag).trim_matches('"').to_owned());
                }
            }
            let truncated = elements(&body, "IsTruncated").next() == Some("true");
            token = elements(&body, "NextContinuationToken")
                .next()
                .map(unescape);
            if !truncated || token.is_none() {
                return Ok(objects);
            }
        }
    }

    fn put(&self, key: &str, bytes: &[u8], content_type: &str) -> Result<()> {
        self.send(
            "PUT",
            key,
            &[],
            Some((bytes, content_type)),
            &format!("upload {key}"),
        )
        .map(drop)
    }

    fn delete(&self, key: &str) -> Result<()> {
        self.send("DELETE", key, &[], None, &format!("delete {key}"))
            .map(drop)
    }

    /// Sends one signed request for `key` (empty for the bucket itself) and
    /// returns the response body, failing on any status but 2xx.
    fn send(
        &self,
        method: &str,
        key: &str,
        query: &[(String, String)],
        body: Option<(&[u8], &str)>,
        doing: &str,
    ) -> Result<String> {
        let (base, host) = self.base();
        let path_start = base.split_once("://").map_or(0, |(scheme, rest)| {
            scheme.len() + 3 + rest.find('/').unwrap_or(rest.len())
        });
        let mut path = base[path_start..].to_owned();
        path.push('/');
        path.push_str(&encode(key, false));
        let canonical_query = canonical_query(query);
        let mut url = format!("{}{path}", &base[..path_start]);
        if !canonical_query.is_empty() {
            url.push('?');
            url.push_str(&canonical_query);
        }

        let payload_hash =
            body.map_or_else(|| EMPTY_SHA256.to_owned(), |(b, _)| hex(&Sha256::digest(b)));
        let amz_date = motabhai_core::jiff::Timestamp::now()
            .strftime("%Y%m%dT%H%M%SZ")
            .to_string();
        let mut headers = vec![
            ("host".to_owned(), host),
            ("x-amz-content-sha256".to_owned(), payload_hash),
            ("x-amz-date".to_owned(), amz_date.clone()),
        ];
        if let Some(token) = &self.credentials.session_token {
            headers.push(("x-amz-security-token".to_owned(), token.clone()));
        }
        let authorization = authorization(&Request {
            method,
            path: &path,
            query: &canonical_query,
            headers: &headers,
            payload_hash: &headers[1].1,
            access_key: &self.credentials.access_key,
            secret_key: &self.credentials.secret_key,
            region: self.bucket.region,
            amz_date: &amz_date,
        });

        let failed = |reason: String| Error::DeployFailed {
            target: self.bucket.target.to_owned(),
            reason: format!("could not {doing}: {reason}"),
        };
        let mut request = ureq::http::Request::builder()
            .method(method)
            .uri(&url)
            .header("authorization", authorization);
        // `host` is set from the URL by the client.
        for (name, value) in headers.iter().skip(1) {
            request = request.header(name, value);
        }
        if let Some((_, content_type)) = body {
            request = request.header("content-type", content_type);
        }
        let sent = match body {
            Some((bytes, _)) => request.body(bytes).map(|r| self.agent.run(r)),
            None => request.body(()).map(|r| self.agent.run(r)),
        };
        let mut response = sent
            .map_err(|e| failed(e.to_string()))?
            .map_err(|e| failed(e.to_string()))?;
        let status = response.status();
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|e| failed(e.to_string()))?;
        if status.is_success() {
            return Ok(text);
        }
        let code = elements(&text, "Code").next().map(unescape);
        let message = elements(&text, "Message").next().map(unescape);
        let reason = match (code, message) {
            (Some(code), Some(message)) => format!("{status}: {code}: {message}"),
            (Some(code), None) => format!("{status}: {code}"),
            _ => status.to_string(),
        };
        Err(failed(reason))
    }
}

/// What Signature Version 4 signs.
struct Request<'a> {
    method: &'a str,
    /// The URI path, already encoded.
    path: &'a str,
    /// The canonical query string.
    query: &'a str,
    /// Lowercase names, in any order; all are signed.
    headers: &'a [(String, String)],
    payload_hash: &'a str,
    access_key: &'a str,
    secret_key: &'a str,
    region: &'a str,
    /// `YYYYMMDDTHHMMSSZ`, as sent in `x-amz-date`.
    amz_date: &'a str,
}

/// The `Authorization` header for a request to S3, by AWS Signature
/// Version 4.
fn authorization(request: &Request<'_>) -> String {
    let mut headers: Vec<(String, String)> = request
        .headers
        .iter()
        .map(|(n, v)| (n.to_ascii_lowercase(), v.trim().to_owned()))
        .collect();
    headers.sort();
    let canonical_headers = headers.iter().fold(String::new(), |mut out, (n, v)| {
        let _ = writeln!(out, "{n}:{v}");
        out
    });
    let signed_headers = headers
        .iter()
        .map(|(n, _)| n.as_str())
        .collect::<Vec<_>>()
        .join(";");
    let canonical_request = format!(
        "{}\n{}\n{}\n{canonical_headers}\n{signed_headers}\n{}",
        request.method, request.path, request.query, request.payload_hash
    );
    let date = &request.amz_date[..8];
    let scope = format!("{date}/{}/s3/aws4_request", request.region);
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{}\n{scope}\n{}",
        request.amz_date,
        hex(&Sha256::digest(canonical_request.as_bytes()))
    );
    let key = [date, request.region, "s3", "aws4_request"].iter().fold(
        format!("AWS4{}", request.secret_key).into_bytes(),
        |key, part| hmac(&key, part.as_bytes()).to_vec(),
    );
    let signature = hex(&hmac(&key, string_to_sign.as_bytes()));
    format!(
        "AWS4-HMAC-SHA256 Credential={}/{scope},SignedHeaders={signed_headers},Signature={signature}",
        request.access_key
    )
}

/// HMAC-SHA256 (RFC 2104).
fn hmac(key: &[u8], message: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64;
    let mut block = [0u8; BLOCK];
    if key.len() > BLOCK {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let pad = |byte: u8| block.map(|b| b ^ byte);
    let inner = Sha256::new()
        .chain_update(pad(0x36))
        .chain_update(message)
        .finalize();
    Sha256::new()
        .chain_update(pad(0x5c))
        .chain_update(inner)
        .finalize()
        .into()
}

/// Query parameters sorted and encoded as Signature Version 4 wants them,
/// which also serves as the URL's query.
fn canonical_query(query: &[(String, String)]) -> String {
    let mut pairs: Vec<(String, String)> = query
        .iter()
        .map(|(k, v)| (encode(k, true), encode(v, true)))
        .collect();
    pairs.sort();
    pairs
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&")
}

/// Percent-encodes every byte but the unreserved characters, and `/` too
/// when `slash` is set (S3 keeps the slashes of a key's path).
fn encode(text: &str, slash: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'.' | b'_' | b'~')
            || (byte == b'/' && !slash)
        {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// The text of every `<name>…</name>` element in `xml`, as written.
fn elements<'a>(xml: &'a str, name: &str) -> impl Iterator<Item = &'a str> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let mut rest = xml;
    std::iter::from_fn(move || {
        let start = rest.find(&open)? + open.len();
        let end = start + rest[start..].find(&close)?;
        let text = &rest[start..end];
        rest = &rest[end + close.len()..];
        Some(text)
    })
}

/// Replaces XML's character references with their characters.
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp..];
        let Some(semi) = rest.find(';') else { break };
        let entity = &rest[1..semi];
        let c = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => entity
                .strip_prefix("#x")
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        if let Some(c) = c {
            out.push(c);
            rest = &rest[semi + 1..];
        } else {
            out.push('&');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

/// Lower-case hexadecimal.
fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The "GET Object" example of the Signature Version 4 documentation
    /// for Amazon S3 ("Signature Calculations for the Authorization Header:
    /// Transferring Payload in a Single Chunk"). No scenario can check a
    /// signature: the stand-in server would have to sign the same way.
    #[test]
    fn signature_matches_the_aws_example() {
        let headers = [
            ("Host", "examplebucket.s3.amazonaws.com"),
            ("Range", "bytes=0-9"),
            ("x-amz-content-sha256", EMPTY_SHA256),
            ("x-amz-date", "20130524T000000Z"),
        ]
        .map(|(n, v)| (n.to_owned(), v.to_owned()));
        let authorization = authorization(&Request {
            method: "GET",
            path: "/test.txt",
            query: "",
            headers: &headers,
            payload_hash: EMPTY_SHA256,
            access_key: "AKIAIOSFODNN7EXAMPLE",
            secret_key: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            region: "us-east-1",
            amz_date: "20130524T000000Z",
        });
        assert_eq!(
            authorization,
            "AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request,\
             SignedHeaders=host;range;x-amz-content-sha256;x-amz-date,\
             Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"
        );
    }

    #[test]
    fn hmac_matches_rfc_4231() {
        // Test case 2 of RFC 4231.
        assert_eq!(
            hex(&hmac(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }
}
