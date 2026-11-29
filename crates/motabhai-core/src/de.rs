//! Deserialisation helpers shared by model and content parsing.

use std::fmt;
use std::marker::PhantomData;
use std::ops::Range;

use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};
use toml::Spanned;

/// A TOML table read as a list of `(key, value)` pairs in document order, with
/// the span of every key and value.
///
/// Model fields need their order kept (it is the order of the admin form), and
/// errors are reported in file order, which keeps test expectations stable.
#[derive(Debug)]
pub(crate) struct Entries<T>(pub Vec<(Spanned<String>, Spanned<T>)>);

impl<T> Default for Entries<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Entries<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct EntriesVisitor<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for EntriesVisitor<T> {
            type Value = Entries<T>;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a table")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut entries = Vec::new();
                while let Some(key) = map.next_key::<Spanned<String>>()? {
                    let value = map.next_value::<Spanned<T>>()?;
                    entries.push((key, value));
                }
                Ok(Entries(entries))
            }
        }

        deserializer.deserialize_map(EntriesVisitor(PhantomData))
    }
}

/// Shifts a span found inside embedded TOML so it indexes the whole file.
pub(crate) fn shift(span: Range<usize>, offset: usize) -> Range<usize> {
    span.start + offset..span.end + offset
}

/// Whether `name` is a valid user field name: a lowercase ASCII letter
/// followed by lowercase letters, digits and underscores.
pub(crate) fn is_field_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Turns an identifier such as `pub_date` or `blog-post` into a label such as
/// `Pub date` or `Blog post`.
pub(crate) fn humanize(id: &str) -> String {
    let spaced = id.replace(['_', '-'], " ");
    let mut chars = spaced.trim().chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, serde::Deserialize)]
    struct Doc {
        fields: Entries<toml::Value>,
    }

    #[test]
    fn entries_keep_document_order_and_spans() {
        let text = "[fields]\nzeta = 1\nalpha = 2\nmid = 3\n";
        let doc: Doc = toml::from_str(text).unwrap();
        let keys: Vec<&str> = doc
            .fields
            .0
            .iter()
            .map(|(k, _)| k.get_ref().as_str())
            .collect();
        assert_eq!(keys, ["zeta", "alpha", "mid"]);
        let (key, value) = &doc.fields.0[1];
        assert_eq!(&text[key.span()], "alpha");
        assert_eq!(&text[value.span()], "2");
    }

    #[test]
    fn field_names_and_labels() {
        assert!(is_field_name("pub_date2"));
        for bad in ["", "_id", "Title", "pub-date", "2x"] {
            assert!(!is_field_name(bad), "{bad}");
        }
        assert_eq!(humanize("pub_date"), "Pub date");
        assert_eq!(humanize("blog-post"), "Blog post");
    }
}
