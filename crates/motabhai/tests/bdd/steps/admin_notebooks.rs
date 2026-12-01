//! Steps for the admin's notebook editor (`admin_notebooks.feature`).
//!
//! Vocabulary:
//!
//! - `When I post to "<path>" as multipart with:` posts the `| name | value |`
//!   rows as `multipart/form-data`, as the New page form does when the
//!   notebook format is chosen.
//! - `When I post to "<path>" with the fixture notebook "<name>" as the file
//!   "<field>" and:` is the same, with one more part: the file field named
//!   `<field>`, holding a notebook from `tests/fixtures/notebooks/`.
//! - `When I post to "<path>" with a file named "<name>" containing "<text>"
//!   as the file "<field>" and:` is the same with a small text file.
//! - `When I remember the cells revision of the response` keeps the value
//!   of the edit page's `_cells.rev` input, and `When I post to "<path>"
//!   with the remembered cells revision and:` posts the `| name | value |`
//!   rows urlencoded, as `I post to "<path>" with:` does, followed by
//!   `_cells.rev` with that value, as the page that was remembered would.
//!   `Then the response carries the remembered cells revision` checks that a
//!   re-rendered page still has it.
//! - `When I request the first notebook image in the response` requests the
//!   first `src="/admin/notebook/output?..."` of the last response.
//! - `When I request the first notebook image of the page in the response`
//!   requests the first `src` of the last response that names a notebook
//!   image file beside a page (`.../nb-<hash>.<ext>`), as a built page or
//!   the preview has them.

use std::path::Path;

use cucumber::gherkin::Step;
use cucumber::{then, when};

use super::rows;
use super::serve::{form_encode, get, response, send, server};
use crate::SiteWorld;

const BOUNDARY: &str = "motabhai-scenario-boundary";

fn post_multipart(
    world: &mut SiteWorld,
    path: &str,
    step: &Step,
    file: Option<(&str, &str, &[u8])>,
) {
    let address = server(world).address.clone();
    let mut body = Vec::new();
    for row in rows(step, true) {
        let value = row.get(1).cloned().unwrap_or_default();
        body.extend_from_slice(
            format!(
                "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{}\"\r\n\r\n{value}\r\n",
                row[0]
            )
            .as_bytes(),
        );
    }
    if let Some((field, name, bytes)) = file {
        body.extend_from_slice(
            format!(
                "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{field}\"; \
                 filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(bytes);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(format!("--{BOUNDARY}--\r\n").as_bytes());
    let headers = [
        (
            "Content-Type",
            format!("multipart/form-data; boundary={BOUNDARY}"),
        ),
        ("Origin", format!("http://{address}")),
    ];
    world.response = Some(send(&address, "POST", path, &headers, &body));
}

#[when(expr = "I post to {string} as multipart with:")]
fn post_fields(world: &mut SiteWorld, step: &Step, path: String) {
    post_multipart(world, &path, step, None);
}

#[when(expr = "I post to {string} with the fixture notebook {string} as the file {string} and:")]
fn post_fixture(world: &mut SiteWorld, step: &Step, path: String, name: String, field: String) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/notebooks")
        .join(&name);
    let bytes = std::fs::read(&source)
        .unwrap_or_else(|e| panic!("no fixture notebook {name:?} ({}): {e}", source.display()));
    post_multipart(world, &path, step, Some((&field, &name, &bytes)));
}

#[when(
    expr = "I post to {string} with a file named {string} containing {string} as the file {string} and:"
)]
fn post_text_file(
    world: &mut SiteWorld,
    step: &Step,
    path: String,
    name: String,
    text: String,
    field: String,
) {
    post_multipart(world, &path, step, Some((&field, &name, text.as_bytes())));
}

/// Where the remembered `_cells.rev` is kept.
const REVISION: &str = "cells revision";

/// The value of the last response's `_cells.rev` input.
fn cells_revision(world: &SiteWorld) -> String {
    let body = &response(world).body;
    let marker = "name=\"_cells.rev\" value=\"";
    let start = body
        .find(marker)
        .unwrap_or_else(|| panic!("the response has no _cells.rev input:\n{body}"))
        + marker.len();
    let end = body[start..].find('"').expect("an unterminated value");
    body[start..start + end].to_owned()
}

#[when("I remember the cells revision of the response")]
fn remember_revision(world: &mut SiteWorld) {
    let rev = cells_revision(world);
    world.remembered.insert(REVISION.to_owned(), rev);
}

#[then("the response carries the remembered cells revision")]
fn carries_revision(world: &mut SiteWorld) {
    let remembered = world.remembered.get(REVISION).cloned();
    assert!(remembered.is_some(), "no cells revision was remembered");
    assert_eq!(Some(cells_revision(world)), remembered);
}

#[when(expr = "I post to {string} with the remembered cells revision and:")]
fn post_with_revision(world: &mut SiteWorld, step: &Step, path: String) {
    let rev = world
        .remembered
        .get(REVISION)
        .cloned()
        .expect("no cells revision was remembered");
    let mut pairs: Vec<(String, String)> = rows(step, true)
        .into_iter()
        .map(|row| (row[0].clone(), row.get(1).cloned().unwrap_or_default()))
        .collect();
    pairs.push(("_cells.rev".to_owned(), rev));
    let body = pairs
        .iter()
        .map(|(name, value)| format!("{}={}", form_encode(name), form_encode(value)))
        .collect::<Vec<_>>()
        .join("&");
    let address = server(world).address.clone();
    let headers = [
        (
            "Content-Type",
            "application/x-www-form-urlencoded".to_owned(),
        ),
        ("Origin", format!("http://{address}")),
    ];
    world.response = Some(send(&address, "POST", &path, &headers, body.as_bytes()));
}

#[when("I request the first notebook image in the response")]
fn request_image(world: &mut SiteWorld) {
    let body = &response(world).body;
    let marker = "src=\"/admin/notebook/output?";
    let start = body
        .find(marker)
        .unwrap_or_else(|| panic!("the response has no notebook image:\n{body}"))
        + "src=\"".len();
    let end = body[start..].find('"').expect("an unterminated src");
    let url = body[start..start + end].replace("&amp;", "&");
    let address = server(world).address.clone();
    world.response = Some(get(&address, &url));
}

#[when("I request the first notebook image of the page in the response")]
fn request_page_image(world: &mut SiteWorld) {
    let body = &response(world).body;
    let url = body
        .match_indices("src=\"")
        .filter_map(|(at, marker)| {
            let start = at + marker.len();
            let end = body[start..].find('"')?;
            Some(&body[start..start + end])
        })
        .find(|src| {
            src.starts_with('/')
                && src
                    .rsplit('/')
                    .next()
                    .is_some_and(|name| name.starts_with("nb-") && !name.contains('?'))
        })
        .unwrap_or_else(|| panic!("the response has no notebook image of a page:\n{body}"))
        .to_owned();
    let address = server(world).address.clone();
    world.response = Some(get(&address, &url));
}
