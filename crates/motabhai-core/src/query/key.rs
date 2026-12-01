//! A query written as text, so builds can store the queries a page ran and
//! run them again later.
//!
//! The text is a TOML inline table holding only what differs from
//! [`Query::children`]:
//!
//! ```text
//! { children = "/blog", filter = [["eq", "tag", "rust"]], order_by = ["-pub_date"], limit = 5 }
//! ```
//!
//! Filters are arrays: `[op, field, value]` for comparisons, `["truthy",
//! field]`, `["and", [filters]]`, `["or", [filters]]` and `["not", filter]`.
//! Strings, numbers, booleans and lists are TOML values; the other field
//! values are one-entry tables (`{ date = "2026-11-29" }`, `{ datetime =
//! "..." }`, `{ markdown = "..." }`, `{ html = "..." }`), so every value
//! reads back as the same variant.

use toml::Value as Toml;
use toml::value::Array;

use super::{Filter, OrderKey, Query, Source};
use crate::field::{DateTime, Value};

impl Query {
    /// This query as text that [`Query::from_key`] reads back. Equal
    /// queries have equal keys.
    #[must_use]
    pub fn key(&self) -> String {
        let mut table = toml::Table::new();
        let Source::Children(path) = &self.source;
        table.insert("children".into(), Toml::String(path.clone()));
        if !self.filters.is_empty() {
            let filters = self.filters.iter().map(encode_filter).collect();
            table.insert("filter".into(), Toml::Array(filters));
        }
        if let Some(keys) = &self.order_by {
            let keys = keys.iter().map(|k| Toml::String(k.to_string())).collect();
            table.insert("order_by".into(), Toml::Array(keys));
        }
        if self.offset != 0 {
            table.insert("offset".into(), Toml::Integer(to_i64(self.offset)));
        }
        if let Some(limit) = self.limit {
            table.insert("limit".into(), Toml::Integer(to_i64(limit)));
        }
        if self.include_hidden {
            table.insert("include_hidden".into(), Toml::Boolean(true));
        }
        if self.include_undiscoverable {
            table.insert("include_undiscoverable".into(), Toml::Boolean(true));
        }
        Toml::Table(table).to_string()
    }

    /// Reads a query written by [`Query::key`]. Returns `None` for text it
    /// did not write.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        let table: toml::Table = toml::from_str(&format!("q = {key}")).ok()?;
        let Toml::Table(table) = table.get("q")? else {
            return None;
        };
        let mut query = Self::children(table.get("children")?.as_str()?);
        for (name, value) in table {
            match name.as_str() {
                "children" => {}
                "filter" => {
                    for filter in value.as_array()? {
                        query.filters.push(decode_filter(filter)?);
                    }
                }
                "order_by" => {
                    let keys = value
                        .as_array()?
                        .iter()
                        .map(|k| k.as_str().map(OrderKey::parse));
                    query.order_by = Some(keys.collect::<Option<_>>()?);
                }
                "offset" => query.offset = usize::try_from(value.as_integer()?).ok()?,
                "limit" => query.limit = Some(usize::try_from(value.as_integer()?).ok()?),
                "include_hidden" => query.include_hidden = value.as_bool()?,
                "include_undiscoverable" => query.include_undiscoverable = value.as_bool()?,
                _ => return None,
            }
        }
        Some(query)
    }
}

fn to_i64(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn encode_filter(filter: &Filter) -> Toml {
    let op = |op: &str, field: &str, value: &Value| {
        Toml::Array(vec![op.into(), field.into(), encode_value(value)])
    };
    let many = |op: &str, filters: &[Filter]| {
        Toml::Array(vec![
            op.into(),
            Toml::Array(filters.iter().map(encode_filter).collect()),
        ])
    };
    match filter {
        Filter::Eq(f, v) => op("eq", f, v),
        Filter::Ne(f, v) => op("ne", f, v),
        Filter::Lt(f, v) => op("lt", f, v),
        Filter::Le(f, v) => op("le", f, v),
        Filter::Gt(f, v) => op("gt", f, v),
        Filter::Ge(f, v) => op("ge", f, v),
        Filter::Contains(f, v) => op("contains", f, v),
        Filter::Truthy(f) => Toml::Array(vec!["truthy".into(), f.as_str().into()]),
        Filter::And(all) => many("and", all),
        Filter::Or(any) => many("or", any),
        Filter::Not(inner) => Toml::Array(vec!["not".into(), encode_filter(inner)]),
    }
}

fn decode_filter(raw: &Toml) -> Option<Filter> {
    let parts: &Array = raw.as_array()?;
    let op = parts.first()?.as_str()?;
    let field = || parts.get(1)?.as_str().map(str::to_owned);
    let value = || decode_value(parts.get(2)?);
    let many = || {
        parts
            .get(1)?
            .as_array()?
            .iter()
            .map(decode_filter)
            .collect::<Option<Vec<_>>>()
    };
    Some(match op {
        "eq" => Filter::Eq(field()?, value()?),
        "ne" => Filter::Ne(field()?, value()?),
        "lt" => Filter::Lt(field()?, value()?),
        "le" => Filter::Le(field()?, value()?),
        "gt" => Filter::Gt(field()?, value()?),
        "ge" => Filter::Ge(field()?, value()?),
        "contains" => Filter::Contains(field()?, value()?),
        "truthy" => Filter::Truthy(field()?),
        "and" => Filter::And(many()?),
        "or" => Filter::Or(many()?),
        "not" => Filter::Not(Box::new(decode_filter(parts.get(1)?)?)),
        _ => return None,
    })
}

fn encode_value(value: &Value) -> Toml {
    let tagged = |tag: &str, text: String| {
        let mut table = toml::Table::new();
        table.insert(tag.into(), Toml::String(text));
        Toml::Table(table)
    };
    match value {
        Value::String(s) => Toml::String(s.clone()),
        Value::Markdown(s) => tagged("markdown", s.clone()),
        Value::Html(s) => tagged("html", s.clone()),
        Value::Integer(i) => Toml::Integer(*i),
        Value::Float(f) => Toml::Float(*f),
        Value::Boolean(b) => Toml::Boolean(*b),
        Value::Date(d) => tagged("date", d.to_string()),
        Value::DateTime(dt) => tagged("datetime", dt.to_string()),
        Value::List(items) => Toml::Array(items.iter().map(|s| s.as_str().into()).collect()),
        // Templates cannot filter by blocks or cells, so these never read
        // back.
        Value::Flow(_) => tagged("flow", String::new()),
        Value::Notebook(_) => tagged("notebook", String::new()),
    }
}

fn decode_value(raw: &Toml) -> Option<Value> {
    Some(match raw {
        Toml::String(s) => Value::String(s.clone()),
        Toml::Integer(i) => Value::Integer(*i),
        Toml::Float(f) => Value::Float(*f),
        Toml::Boolean(b) => Value::Boolean(*b),
        Toml::Array(items) => Value::List(
            items
                .iter()
                .map(|i| i.as_str().map(str::to_owned))
                .collect::<Option<_>>()?,
        ),
        Toml::Table(table) => {
            let (tag, text) = table.iter().next().filter(|_| table.len() == 1)?;
            let text = text.as_str()?;
            match tag.as_str() {
                "markdown" => Value::Markdown(text.to_owned()),
                "html" => Value::Html(text.to_owned()),
                "date" => Value::Date(text.parse().ok()?),
                "datetime" => Value::DateTime(DateTime::parse(text)?),
                _ => return None,
            }
        }
        Toml::Datetime(_) => return None,
    })
}
