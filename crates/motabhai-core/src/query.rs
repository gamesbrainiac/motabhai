//! The query API.
//!
//! A [`Query`] is a plain description: where records come from, how they are
//! filtered and ordered, and which slice is wanted. It is executed against a
//! [`Database`] with [`Query::all`], [`Query::first`] or [`Query::count`].
//!
//! Keeping queries as cloneable, comparable values (rather than iterators over
//! borrowed records) is deliberate: the render layer wraps them as template
//! objects that chain naturally, and incremental builds record each executed
//! query as a dependency of the page that ran it.

use std::cmp::Ordering;
use std::fmt;

use crate::db::{Database, Record};
use crate::field::Value;

mod key;

/// Where a query takes its records from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Source {
    /// The direct children of the record with this
    /// [key](crate::Record::key): a content path, or `<lang>:<path>` for an
    /// alternative.
    Children(String),
}

/// A sort key: a field name, ascending unless `descending` is set.
///
/// System fields such as `_id` and `_path` work as well as model fields.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct OrderKey {
    /// The field to sort by.
    pub field: String,
    /// Whether to sort from largest to smallest.
    pub descending: bool,
}

impl OrderKey {
    /// Parses the `order_by` notation used in models and templates: a field
    /// name, optionally prefixed with `-` for descending order.
    #[must_use]
    pub fn parse(key: &str) -> Self {
        match key.strip_prefix('-') {
            Some(field) => Self {
                field: field.to_owned(),
                descending: true,
            },
            None => Self {
                field: key.to_owned(),
                descending: false,
            },
        }
    }

    /// An ascending key.
    #[must_use]
    pub fn asc(field: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            descending: false,
        }
    }

    /// A descending key.
    #[must_use]
    pub fn desc(field: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            descending: true,
        }
    }
}

impl fmt::Display for OrderKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.descending {
            f.write_str("-")?;
        }
        f.write_str(&self.field)
    }
}

/// A condition on a record's fields.
///
/// A comparison with a field the record does not have is false, except for
/// [`Filter::Ne`], which is true.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Filter {
    /// The field equals the value.
    Eq(String, Value),
    /// The field is missing or differs from the value.
    Ne(String, Value),
    /// The field is less than the value.
    Lt(String, Value),
    /// The field is less than or equal to the value.
    Le(String, Value),
    /// The field is greater than the value.
    Gt(String, Value),
    /// The field is greater than or equal to the value.
    Ge(String, Value),
    /// A list field contains the value, or a string field contains it as a
    /// substring.
    Contains(String, Value),
    /// The field is set and truthy (see [`Value::is_truthy`]).
    Truthy(String),
    /// Every filter matches.
    And(Vec<Filter>),
    /// At least one filter matches.
    Or(Vec<Filter>),
    /// The filter does not match.
    Not(Box<Filter>),
}

impl Filter {
    /// `field == value`.
    pub fn eq(field: impl Into<String>, value: impl Into<Value>) -> Self {
        Self::Eq(field.into(), value.into())
    }

    /// `field != value`.
    pub fn ne(field: impl Into<String>, value: impl Into<Value>) -> Self {
        Self::Ne(field.into(), value.into())
    }

    /// `field < value`.
    pub fn lt(field: impl Into<String>, value: impl Into<Value>) -> Self {
        Self::Lt(field.into(), value.into())
    }

    /// `field <= value`.
    pub fn le(field: impl Into<String>, value: impl Into<Value>) -> Self {
        Self::Le(field.into(), value.into())
    }

    /// `field > value`.
    pub fn gt(field: impl Into<String>, value: impl Into<Value>) -> Self {
        Self::Gt(field.into(), value.into())
    }

    /// `field >= value`.
    pub fn ge(field: impl Into<String>, value: impl Into<Value>) -> Self {
        Self::Ge(field.into(), value.into())
    }

    /// `value in field`.
    pub fn contains(field: impl Into<String>, value: impl Into<Value>) -> Self {
        Self::Contains(field.into(), value.into())
    }

    /// The field is truthy.
    pub fn truthy(field: impl Into<String>) -> Self {
        Self::Truthy(field.into())
    }

    /// Whether `record` satisfies this filter.
    #[must_use]
    pub fn matches(&self, record: &Record) -> bool {
        let cmp = |field: &str, value: &Value, ok: fn(Ordering) -> bool| {
            record
                .get(field)
                .and_then(|v| v.compare(value))
                .is_some_and(ok)
        };
        match self {
            Self::Eq(f, v) => cmp(f, v, Ordering::is_eq),
            Self::Ne(f, v) => !cmp(f, v, Ordering::is_eq),
            Self::Lt(f, v) => cmp(f, v, Ordering::is_lt),
            Self::Le(f, v) => cmp(f, v, Ordering::is_le),
            Self::Gt(f, v) => cmp(f, v, Ordering::is_gt),
            Self::Ge(f, v) => cmp(f, v, Ordering::is_ge),
            Self::Contains(f, v) => record.get(f).is_some_and(|field| field.contains(v)),
            Self::Truthy(f) => record.get(f).is_some_and(|v| v.is_truthy()),
            Self::And(all) => all.iter().all(|f| f.matches(record)),
            Self::Or(any) => any.iter().any(|f| f.matches(record)),
            Self::Not(inner) => !inner.matches(record),
        }
    }
}

/// A description of a set of records. See the [module docs](self).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Query {
    /// Where the records come from.
    pub source: Source,
    /// Conditions every returned record satisfies.
    pub filters: Vec<Filter>,
    /// The sort order. `None` uses the parent model's `children.order_by`,
    /// then `_id`.
    pub order_by: Option<Vec<OrderKey>>,
    /// How many matching records to skip.
    pub offset: usize,
    /// The most records to return.
    pub limit: Option<usize>,
    /// Whether to include records with `_hidden = true`.
    pub include_hidden: bool,
    /// Whether to include records with `_discoverable = false`.
    pub include_undiscoverable: bool,
}

impl Query {
    /// The direct children of the record with the
    /// [key](crate::Record::key) `key`: a content path such as `/blog`, or
    /// `de:/blog` for an alternative.
    pub fn children(key: impl Into<String>) -> Self {
        Self {
            source: Source::Children(normalize_key(&key.into())),
            filters: Vec::new(),
            order_by: None,
            offset: 0,
            limit: None,
            include_hidden: false,
            include_undiscoverable: false,
        }
    }

    /// Adds a filter. Filters combine with "and".
    #[must_use]
    pub fn filter(mut self, filter: Filter) -> Self {
        self.filters.push(filter);
        self
    }

    /// Replaces the sort order.
    #[must_use]
    pub fn order_by(mut self, keys: impl IntoIterator<Item = OrderKey>) -> Self {
        self.order_by = Some(keys.into_iter().collect());
        self
    }

    /// Returns at most `n` records.
    #[must_use]
    pub fn limit(mut self, n: usize) -> Self {
        self.limit = Some(n);
        self
    }

    /// Skips the first `n` records.
    #[must_use]
    pub fn offset(mut self, n: usize) -> Self {
        self.offset = n;
        self
    }

    /// Sets whether hidden records are included.
    #[must_use]
    pub fn include_hidden(mut self, include: bool) -> Self {
        self.include_hidden = include;
        self
    }

    /// Sets whether undiscoverable records are included.
    #[must_use]
    pub fn include_undiscoverable(mut self, include: bool) -> Self {
        self.include_undiscoverable = include;
        self
    }

    /// Runs the query and returns the matching records in order.
    #[must_use]
    pub fn all<'db>(&self, db: &'db Database) -> Vec<&'db Record> {
        let Source::Children(key) = &self.source;
        let Some(parent) = db.by_key(key) else {
            return Vec::new();
        };
        let mut records: Vec<&Record> = db
            .child_records(parent)
            .filter(|r| self.include_hidden || !r.is_hidden())
            .filter(|r| self.include_undiscoverable || r.is_discoverable())
            .filter(|r| self.filters.iter().all(|f| f.matches(r)))
            .collect();
        let keys = match &self.order_by {
            Some(keys) => keys.as_slice(),
            None => db
                .model(parent.model())
                .map_or(&[][..], |m| m.children.order_by.as_slice()),
        };
        // Children arrive sorted by `_id`, and the sort is stable, so `_id`
        // breaks ties.
        records.sort_by(|a, b| compare_records(a, b, keys));
        records
            .into_iter()
            .skip(self.offset)
            .take(self.limit.unwrap_or(usize::MAX))
            .collect()
    }

    /// Runs the query and returns the first matching record.
    #[must_use]
    pub fn first<'db>(&self, db: &'db Database) -> Option<&'db Record> {
        self.clone().limit(1).all(db).into_iter().next()
    }

    /// Runs the query and returns the number of matching records, after
    /// `offset` and `limit` are applied.
    #[must_use]
    pub fn count(&self, db: &Database) -> usize {
        self.all(db).len()
    }
}

/// Orders by each key in turn. A missing value sorts before any value, and
/// values of different types compare as equal.
fn compare_records(a: &Record, b: &Record, keys: &[OrderKey]) -> Ordering {
    for key in keys {
        let ordering = match (a.get(&key.field), b.get(&key.field)) {
            (Some(x), Some(y)) => x.compare(&y).unwrap_or(Ordering::Equal),
            (None, Some(_)) => Ordering::Less,
            (Some(_), None) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        };
        let ordering = if key.descending {
            ordering.reverse()
        } else {
            ordering
        };
        if ordering.is_ne() {
            return ordering;
        }
    }
    Ordering::Equal
}

/// Normalises a record key: its content path, with its language if it has
/// one.
fn normalize_key(key: &str) -> String {
    match crate::db::split_key(key) {
        (Some(alt), path) => format!("{alt}:{path}"),
        (None, path) => path,
    }
}

/// Normalises a content path: a leading `/`, no trailing `/` except for the
/// root, and no empty segments.
#[must_use]
pub fn normalize_path(path: &str) -> String {
    let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    format!("/{}", segments.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_keys_parse_and_display() {
        assert_eq!(OrderKey::parse("-pub_date"), OrderKey::desc("pub_date"));
        assert_eq!(OrderKey::parse("title"), OrderKey::asc("title"));
        assert_eq!(OrderKey::desc("x").to_string(), "-x");
    }

    #[test]
    fn paths_are_normalized() {
        assert_eq!(normalize_path(""), "/");
        assert_eq!(normalize_path("/"), "/");
        assert_eq!(normalize_path("blog/"), "/blog");
        assert_eq!(normalize_path("//blog//first-post/"), "/blog/first-post");
    }
}
