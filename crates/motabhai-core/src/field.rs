//! Field types and the values records hold.
//!
//! A model declares each field's [`FieldType`]. Content files give values as
//! TOML, which `Field::parse_value` checks against the type and converts to a
//! [`Value`]. Problems come back as a `Problem` without a location, so the
//! caller can point it at the right place: a value in a content file, or a
//! `default` in a model file.

use std::cmp::Ordering;
use std::fmt;
use std::sync::Arc;

use jiff::civil;
use jiff::tz::Offset;

use crate::notebook::Notebook;

/// The type of a model field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FieldType {
    /// A single line of plain text.
    String,
    /// Multi-line plain text.
    Text,
    /// Markdown source, rendered to HTML by the render layer.
    Markdown,
    /// Raw HTML, emitted without escaping.
    Html,
    /// A 64-bit signed integer.
    Integer,
    /// A 64-bit float. Integers are accepted and converted.
    Float,
    /// `true` or `false`.
    Boolean,
    /// A TOML local date such as `2026-11-29`.
    Date,
    /// A TOML date-time, with or without a UTC offset.
    DateTime,
    /// A URL or a site-relative link.
    Url,
    /// One string out of the field's `choices`.
    Select,
    /// Any number of distinct strings out of the field's `choices`.
    Checkboxes,
    /// A list of strings, such as tags.
    Strings,
    /// An ordered list of flow blocks, each with its own block model and
    /// template.
    Flow,
}

impl FieldType {
    /// Every field type with the name used for it in model files.
    pub const ALL: [(&'static str, Self); 14] = [
        ("string", Self::String),
        ("text", Self::Text),
        ("markdown", Self::Markdown),
        ("html", Self::Html),
        ("integer", Self::Integer),
        ("float", Self::Float),
        ("boolean", Self::Boolean),
        ("date", Self::Date),
        ("datetime", Self::DateTime),
        ("url", Self::Url),
        ("select", Self::Select),
        ("checkboxes", Self::Checkboxes),
        ("strings", Self::Strings),
        ("flow", Self::Flow),
    ];

    /// Looks a type up by its name in model files.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().find(|(n, _)| *n == name).map(|(_, t)| *t)
    }

    /// The name used for this type in model files.
    #[must_use]
    pub fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(_, t)| *t == self)
            .map_or("", |(n, _)| n)
    }

    /// Whether a field of this type may receive the Markdown body of a
    /// content file.
    #[must_use]
    pub fn can_be_body(self) -> bool {
        matches!(self, Self::Text | Self::Markdown | Self::Html)
    }

    /// Whether this type takes a `choices` list.
    #[must_use]
    pub fn has_choices(self) -> bool {
        matches!(self, Self::Select | Self::Checkboxes)
    }
}

impl fmt::Display for FieldType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A field declared by a model.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Field {
    /// The key used in front matter, such as `pub_date`.
    pub name: String,
    /// The label shown in the admin UI. Defaults to the humanised name.
    pub label: String,
    /// Optional help text for the admin UI.
    pub description: Option<String>,
    /// The field's type.
    pub ty: FieldType,
    /// Whether every record must set this field.
    pub required: bool,
    /// The value used when a record leaves the field out.
    pub default: Option<Value>,
    /// Whether the field receives the Markdown body of the content file.
    pub body: bool,
    /// The allowed values of a `select` or `checkboxes` field, in order.
    pub choices: Vec<String>,
    /// The block models a `flow` field allows. Empty means every one.
    pub blocks: Vec<String>,
}

/// A problem with a field value, not yet tied to a location.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Problem {
    pub code: &'static str,
    pub message: String,
    pub label: String,
}

impl Problem {
    fn new(code: &'static str, message: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            label: label.into(),
        }
    }

    fn with_label_suffix(mut self, suffix: &str) -> Self {
        self.label = format!("{}; {suffix}", self.label);
        self
    }

    fn wrong_type(field: &Field, expected: &str, found: &toml::Value) -> Self {
        Self::new(
            "motabhai::field::wrong_type",
            format!(
                "`{}` must be {expected}, found {}",
                field.name,
                article(found.type_str())
            ),
            format!("expected {expected}"),
        )
    }
}

fn article(type_name: &str) -> String {
    let an = type_name.starts_with(['a', 'e', 'i', 'o', 'u']);
    format!("{} {type_name}", if an { "an" } else { "a" })
}

impl Field {
    /// Checks a TOML value against this field's type and converts it.
    pub(crate) fn parse_value(&self, raw: &toml::Value) -> Result<Value, Problem> {
        match self.ty {
            FieldType::String => {
                let s = self.expect_str(raw, "a string")?;
                if s.contains('\n') {
                    return Err(Problem::new(
                        "motabhai::field::multiline",
                        format!("`{}` must be a single line", self.name),
                        "contains a line break",
                    ));
                }
                Ok(Value::String(s.to_owned()))
            }
            FieldType::Text => Ok(Value::String(self.expect_str(raw, "a string")?.to_owned())),
            FieldType::Markdown => Ok(Value::Markdown(
                self.expect_str(raw, "a string")?.to_owned(),
            )),
            FieldType::Html => Ok(Value::Html(self.expect_str(raw, "a string")?.to_owned())),
            FieldType::Integer => match raw {
                toml::Value::Integer(i) => Ok(Value::Integer(*i)),
                _ => Err(Problem::wrong_type(self, "an integer", raw)),
            },
            FieldType::Float => match raw {
                toml::Value::Float(f) => Ok(Value::Float(*f)),
                #[allow(clippy::cast_precision_loss)]
                toml::Value::Integer(i) => Ok(Value::Float(*i as f64)),
                _ => Err(Problem::wrong_type(self, "a number", raw)),
            },
            FieldType::Boolean => match raw {
                toml::Value::Boolean(b) => Ok(Value::Boolean(*b)),
                _ => Err(Problem::wrong_type(self, "`true` or `false`", raw)),
            },
            FieldType::Date => self.parse_date(raw),
            FieldType::DateTime => self.parse_datetime(raw),
            FieldType::Url => {
                let s = self.expect_str(raw, "a string")?;
                if s.trim().is_empty() || s.contains(char::is_whitespace) {
                    return Err(Problem::new(
                        "motabhai::field::invalid_url",
                        format!("`{}` is not a valid URL", self.name),
                        "URLs must be non-empty and contain no whitespace",
                    ));
                }
                Ok(Value::String(s.to_owned()))
            }
            FieldType::Select => {
                let s = self.expect_str(raw, "a string")?;
                self.check_choice(s)?;
                Ok(Value::String(s.to_owned()))
            }
            FieldType::Checkboxes => {
                let items = self.expect_strings(raw)?;
                for (i, item) in items.iter().enumerate() {
                    self.check_choice(item)?;
                    if items[..i].contains(item) {
                        return Err(Problem::new(
                            "motabhai::field::duplicate_choice",
                            format!("`{}` lists {item:?} more than once", self.name),
                            "duplicate choice",
                        ));
                    }
                }
                Ok(Value::List(items))
            }
            FieldType::Strings => Ok(Value::List(self.expect_strings(raw)?)),
            // Blocks are checked against their block models where content
            // is parsed; a flow field never has a plain value.
            FieldType::Flow => Err(Problem::new(
                "motabhai::field::wrong_type",
                format!("`{}` is a flow field, which holds blocks", self.name),
                "flow fields have no default",
            )),
        }
    }

    fn expect_str<'v>(&self, raw: &'v toml::Value, expected: &str) -> Result<&'v str, Problem> {
        raw.as_str()
            .ok_or_else(|| Problem::wrong_type(self, expected, raw))
    }

    fn expect_strings(&self, raw: &toml::Value) -> Result<Vec<String>, Problem> {
        let expected = "an array of strings";
        let array = raw
            .as_array()
            .ok_or_else(|| Problem::wrong_type(self, expected, raw))?;
        array
            .iter()
            .map(|item| {
                item.as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| Problem::wrong_type(self, expected, raw))
            })
            .collect()
    }

    fn check_choice(&self, value: &str) -> Result<(), Problem> {
        if self.choices.iter().any(|c| c == value) {
            return Ok(());
        }
        let choices: Vec<String> = self.choices.iter().map(|c| format!("{c:?}")).collect();
        Err(Problem::new(
            "motabhai::field::invalid_choice",
            format!("{value:?} is not a choice of `{}`", self.name),
            format!("expected one of {}", choices.join(", ")),
        ))
    }

    fn parse_date(&self, raw: &toml::Value) -> Result<Value, Problem> {
        let expected = "a date such as 2026-11-29";
        let toml::Value::Datetime(dt) = raw else {
            return Err(Problem::wrong_type(self, expected, raw));
        };
        match (dt.date, dt.time) {
            (Some(date), None) => Ok(Value::Date(convert_date(date).map_err(|()| {
                Problem::new(
                    "motabhai::field::invalid_date",
                    format!("`{}` is out of range", self.name),
                    "unsupported date",
                )
            })?)),
            _ => Err(Problem::new(
                "motabhai::field::wrong_type",
                format!("`{}` must be a date without a time", self.name),
                format!("expected {expected}"),
            )
            .with_label_suffix("use the `datetime` type to include a time")),
        }
    }

    fn parse_datetime(&self, raw: &toml::Value) -> Result<Value, Problem> {
        let expected = "a date-time such as 2026-11-29T09:30:00";
        let toml::Value::Datetime(dt) = raw else {
            return Err(Problem::wrong_type(self, expected, raw));
        };
        let (Some(date), Some(time)) = (dt.date, dt.time) else {
            return Err(Problem::new(
                "motabhai::field::wrong_type",
                format!("`{}` must have both a date and a time", self.name),
                format!("expected {expected}"),
            ));
        };
        let invalid = |()| {
            Problem::new(
                "motabhai::field::invalid_date",
                format!("`{}` is out of range", self.name),
                "unsupported date-time",
            )
        };
        let date = convert_date(date).map_err(invalid)?;
        let time = convert_time(time).map_err(invalid)?;
        let offset = dt.offset.map(convert_offset).transpose().map_err(invalid)?;
        Ok(Value::DateTime(DateTime {
            datetime: civil::DateTime::from_parts(date, time),
            offset,
        }))
    }
}

pub(crate) fn convert_date(date: toml::value::Date) -> Result<civil::Date, ()> {
    let year = i16::try_from(date.year).map_err(|_| ())?;
    let month = i8::try_from(date.month).map_err(|_| ())?;
    let day = i8::try_from(date.day).map_err(|_| ())?;
    civil::Date::new(year, month, day).map_err(|_| ())
}

fn convert_time(time: toml::value::Time) -> Result<civil::Time, ()> {
    let hour = i8::try_from(time.hour).map_err(|_| ())?;
    let minute = i8::try_from(time.minute).map_err(|_| ())?;
    let second = i8::try_from(time.second.unwrap_or(0)).map_err(|_| ())?;
    let nanos = i32::try_from(time.nanosecond.unwrap_or(0)).map_err(|_| ())?;
    civil::Time::new(hour, minute, second, nanos).map_err(|_| ())
}

fn convert_offset(offset: toml::value::Offset) -> Result<Offset, ()> {
    match offset {
        toml::value::Offset::Z => Ok(Offset::UTC),
        toml::value::Offset::Custom { minutes } => {
            Offset::from_seconds(i32::from(minutes) * 60).map_err(|_| ())
        }
    }
}

/// A date-time field value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct DateTime {
    /// The wall-clock date and time as written.
    pub datetime: civil::DateTime,
    /// The UTC offset, if the value had one.
    pub offset: Option<Offset>,
}

impl DateTime {
    /// Creates a date-time value.
    #[must_use]
    pub fn new(datetime: civil::DateTime, offset: Option<Offset>) -> Self {
        Self { datetime, offset }
    }

    /// Parses ISO 8601 text such as `2026-11-29T08:30:00`, with an optional
    /// offset (`Z` or `+01:00`). A space may replace the `T`, as in TOML.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let (civil, offset) = if let Some(rest) = text.strip_suffix(['Z', 'z']) {
            (rest, Some(Offset::UTC))
        } else {
            match split_offset(text) {
                Some((civil, offset)) => (civil, Some(offset)),
                None => (text, None),
            }
        };
        let datetime: civil::DateTime = civil.replacen(' ', "T", 1).parse().ok()?;
        Some(Self { datetime, offset })
    }

    fn compare(&self, other: &Self) -> Option<Ordering> {
        if let (Some(a), Some(b)) = (self.offset, other.offset) {
            let a = a.to_timestamp(self.datetime).ok()?;
            let b = b.to_timestamp(other.datetime).ok()?;
            return Some(a.cmp(&b));
        }
        Some(self.datetime.cmp(&other.datetime))
    }
}

/// Splits `2026-11-29T08:30:00+01:00` into the civil part and the offset.
fn split_offset(text: &str) -> Option<(&str, Offset)> {
    let time_start = text.find(['T', 't', ' '])?;
    let sign_at = time_start + text[time_start..].rfind(['+', '-'])?;
    let (civil, offset) = text.split_at(sign_at);
    let sign = if offset.starts_with('-') { -1 } else { 1 };
    let (hours, minutes) = offset[1..].split_once(':')?;
    let (hours, minutes): (i32, i32) = (hours.parse().ok()?, minutes.parse().ok()?);
    if hours.abs() > 25 || !(0..60).contains(&minutes) {
        return None;
    }
    Some((
        civil,
        Offset::from_seconds(sign * (hours * 3600 + minutes * 60)).ok()?,
    ))
}

impl fmt::Display for DateTime {
    /// ISO 8601: `2026-11-29T08:30:00`, then `Z` or `+01:00` if the value
    /// has an offset.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.datetime)?;
        match self.offset {
            None => Ok(()),
            Some(offset) if offset == Offset::UTC => f.write_str("Z"),
            Some(offset) => {
                let seconds = offset.seconds();
                let sign = if seconds < 0 { '-' } else { '+' };
                let minutes = seconds.abs() / 60;
                write!(f, "{sign}{:02}:{:02}", minutes / 60, minutes % 60)
            }
        }
    }
}

/// The value of a field on a record.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Value {
    /// Plain text: `string`, `text`, `url` and `select` fields.
    String(String),
    /// Markdown source from a `markdown` field.
    Markdown(String),
    /// Raw HTML from an `html` field.
    Html(String),
    /// An `integer` field.
    Integer(i64),
    /// A `float` field.
    Float(f64),
    /// A `boolean` field.
    Boolean(bool),
    /// A `date` field.
    Date(civil::Date),
    /// A `datetime` field.
    DateTime(DateTime),
    /// A `strings` or `checkboxes` field.
    List(Vec<String>),
    /// A `flow` field: its blocks, in order.
    Flow(Vec<Block>),
    /// The body of a record stored as a Jupyter notebook (`index.ipynb`):
    /// the whole notebook, whose cells are the body. Shared, since every
    /// language of a record without its own notebook holds the same one.
    Notebook(Arc<Notebook>),
}

/// One block of a `flow` field.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Block {
    /// The block model's id, such as `image`.
    pub kind: String,
    /// The block's field values, defaults included.
    pub fields: std::collections::BTreeMap<String, Value>,
}

impl Value {
    /// The text of a string-like value.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) | Self::Markdown(s) | Self::Html(s) => Some(s),
            _ => None,
        }
    }

    /// Jinja-style truthiness: empty strings and lists, zero and `false` are
    /// false; everything else is true.
    #[must_use]
    pub fn is_truthy(&self) -> bool {
        match self {
            Self::String(s) | Self::Markdown(s) | Self::Html(s) => !s.is_empty(),
            Self::Integer(i) => *i != 0,
            Self::Float(f) => *f != 0.0,
            Self::Boolean(b) => *b,
            Self::Date(_) | Self::DateTime(_) => true,
            Self::List(items) => !items.is_empty(),
            Self::Flow(blocks) => !blocks.is_empty(),
            Self::Notebook(notebook) => notebook.cell_count() > 0,
        }
    }

    /// Orders two values, or returns `None` when they are not comparable.
    ///
    /// The three string variants compare with each other, integers compare
    /// with floats, and two date-times with offsets compare as instants.
    /// Plain text compares with a date or date-time as the date it spells in
    /// ISO 8601 (templates pass dates as text), and a date compares with a
    /// date-time as its midnight.
    #[must_use]
    pub fn compare(&self, other: &Self) -> Option<Ordering> {
        if let (Some(a), Some(b)) = (self.as_str(), other.as_str()) {
            return Some(a.cmp(b));
        }
        match (self, other) {
            (Self::String(text), Self::Date(_) | Self::DateTime(_)) => {
                return Self::parse_date(text)?.compare(other);
            }
            (Self::Date(_) | Self::DateTime(_), Self::String(text)) => {
                return self.compare(&Self::parse_date(text)?);
            }
            (Self::Date(d), Self::DateTime(dt)) => {
                return Some(d.to_datetime(civil::Time::midnight()).cmp(&dt.datetime));
            }
            (Self::DateTime(dt), Self::Date(d)) => {
                return Some(dt.datetime.cmp(&d.to_datetime(civil::Time::midnight())));
            }
            _ => {}
        }
        #[allow(clippy::cast_precision_loss)]
        match (self, other) {
            (Self::Integer(a), Self::Integer(b)) => Some(a.cmp(b)),
            (Self::Integer(a), Self::Float(b)) => (*a as f64).partial_cmp(b),
            (Self::Float(a), Self::Integer(b)) => a.partial_cmp(&(*b as f64)),
            (Self::Float(a), Self::Float(b)) => a.partial_cmp(b),
            (Self::Boolean(a), Self::Boolean(b)) => Some(a.cmp(b)),
            (Self::Date(a), Self::Date(b)) => Some(a.cmp(b)),
            (Self::DateTime(a), Self::DateTime(b)) => a.compare(b),
            (Self::List(a), Self::List(b)) => Some(a.cmp(b)),
            _ => None,
        }
    }

    /// Parses ISO 8601 text as a date, or failing that a date-time.
    #[must_use]
    pub fn parse_date(text: &str) -> Option<Self> {
        let text = text.trim();
        // Checked first because jiff also reads a date out of a date-time.
        if !text.contains(['T', 't', ' ']) {
            return text.parse::<civil::Date>().ok().map(Self::Date);
        }
        DateTime::parse(text).map(Self::DateTime)
    }

    /// Whether a list contains `needle`, or a string contains it as a
    /// substring.
    #[must_use]
    pub fn contains(&self, needle: &Self) -> bool {
        match (self, needle.as_str()) {
            (Self::List(items), Some(n)) => items.iter().any(|i| i == n),
            (_, Some(n)) => self.as_str().is_some_and(|s| s.contains(n)),
            _ => false,
        }
    }
}

impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Self::String(s.to_owned())
    }
}

impl From<String> for Value {
    fn from(s: String) -> Self {
        Self::String(s)
    }
}

impl From<i64> for Value {
    fn from(i: i64) -> Self {
        Self::Integer(i)
    }
}

impl From<f64> for Value {
    fn from(f: f64) -> Self {
        Self::Float(f)
    }
}

impl From<bool> for Value {
    fn from(b: bool) -> Self {
        Self::Boolean(b)
    }
}

impl From<civil::Date> for Value {
    fn from(d: civil::Date) -> Self {
        Self::Date(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(ty: FieldType) -> Field {
        Field {
            name: "f".into(),
            label: "F".into(),
            description: None,
            ty,
            required: false,
            default: None,
            body: false,
            choices: vec!["a".into(), "b".into()],
            blocks: Vec::new(),
        }
    }

    fn parse(ty: FieldType, toml_value: &str) -> Result<Value, &'static str> {
        let doc: toml::Table = toml::from_str(&format!("v = {toml_value}")).unwrap();
        field(ty).parse_value(&doc["v"]).map_err(|p| p.code)
    }

    #[test]
    fn type_names_round_trip() {
        for (name, ty) in FieldType::ALL {
            assert_eq!(FieldType::from_name(name), Some(ty));
            assert_eq!(ty.name(), name);
        }
        assert_eq!(FieldType::from_name("strng"), None);
    }

    #[test]
    fn strings_and_text() {
        assert_eq!(parse(FieldType::String, "\"hi\""), Ok("hi".into()));
        assert_eq!(
            parse(FieldType::String, "\"a\\nb\""),
            Err("motabhai::field::multiline")
        );
        assert_eq!(
            parse(FieldType::Text, "\"a\\nb\""),
            Ok(Value::String("a\nb".into()))
        );
        assert_eq!(
            parse(FieldType::Markdown, "\"*x*\""),
            Ok(Value::Markdown("*x*".into()))
        );
        assert_eq!(
            parse(FieldType::Html, "\"<b>\""),
            Ok(Value::Html("<b>".into()))
        );
        assert_eq!(
            parse(FieldType::String, "1"),
            Err("motabhai::field::wrong_type")
        );
    }

    #[test]
    fn numbers_and_booleans() {
        assert_eq!(parse(FieldType::Integer, "42"), Ok(Value::Integer(42)));
        assert_eq!(
            parse(FieldType::Integer, "4.2"),
            Err("motabhai::field::wrong_type")
        );
        assert_eq!(parse(FieldType::Float, "4"), Ok(Value::Float(4.0)));
        assert_eq!(parse(FieldType::Float, "4.5"), Ok(Value::Float(4.5)));
        assert_eq!(parse(FieldType::Boolean, "true"), Ok(Value::Boolean(true)));
        assert_eq!(
            parse(FieldType::Boolean, "\"yes\""),
            Err("motabhai::field::wrong_type")
        );
    }

    #[test]
    fn dates_and_datetimes() {
        assert_eq!(
            parse(FieldType::Date, "2026-11-29"),
            Ok(Value::Date(civil::date(2026, 11, 29)))
        );
        assert_eq!(
            parse(FieldType::Date, "2026-11-29T10:00:00"),
            Err("motabhai::field::wrong_type")
        );
        assert_eq!(
            parse(FieldType::Date, "\"2026-11-29\""),
            Err("motabhai::field::wrong_type")
        );
        let Ok(Value::DateTime(local)) = parse(FieldType::DateTime, "2026-11-29T10:30:00") else {
            panic!()
        };
        assert_eq!(local.datetime, civil::date(2026, 11, 29).at(10, 30, 0, 0));
        assert_eq!(local.offset, None);
        let Ok(Value::DateTime(zoned)) = parse(FieldType::DateTime, "2026-11-29T10:30:00+02:00")
        else {
            panic!()
        };
        assert_eq!(zoned.offset, Some(Offset::constant(2)));
        assert_eq!(
            parse(FieldType::DateTime, "2026-11-29"),
            Err("motabhai::field::wrong_type")
        );
    }

    #[test]
    fn urls_and_choices() {
        assert!(parse(FieldType::Url, "\"https://example.com/\"").is_ok());
        assert!(parse(FieldType::Url, "\"/about/\"").is_ok());
        assert_eq!(
            parse(FieldType::Url, "\"a b\""),
            Err("motabhai::field::invalid_url")
        );
        assert_eq!(parse(FieldType::Select, "\"a\""), Ok("a".into()));
        assert_eq!(
            parse(FieldType::Select, "\"c\""),
            Err("motabhai::field::invalid_choice")
        );
        assert_eq!(
            parse(FieldType::Checkboxes, "[\"b\", \"a\"]"),
            Ok(Value::List(vec!["b".into(), "a".into()]))
        );
        assert_eq!(
            parse(FieldType::Checkboxes, "[\"a\", \"a\"]"),
            Err("motabhai::field::duplicate_choice")
        );
        assert_eq!(
            parse(FieldType::Strings, "[\"x\", 1]"),
            Err("motabhai::field::wrong_type")
        );
    }

    #[test]
    fn comparisons() {
        let a = Value::from("a");
        assert_eq!(
            a.compare(&Value::Markdown("b".into())),
            Some(Ordering::Less)
        );
        assert_eq!(
            Value::Integer(2).compare(&Value::Float(1.5)),
            Some(Ordering::Greater)
        );
        assert_eq!(a.compare(&Value::Integer(1)), None);
        let utc = DateTime::new(civil::date(2026, 1, 1).at(10, 0, 0, 0), Some(Offset::UTC));
        let plus2 = DateTime::new(
            civil::date(2026, 1, 1).at(11, 0, 0, 0),
            Some(Offset::constant(2)),
        );
        // 11:00+02:00 is 09:00Z, before 10:00Z.
        assert_eq!(
            Value::DateTime(plus2).compare(&Value::DateTime(utc)),
            Some(Ordering::Less)
        );
    }

    #[test]
    fn truthiness_and_contains() {
        assert!(!Value::from("").is_truthy());
        assert!(!Value::List(vec![]).is_truthy());
        assert!(Value::Integer(3).is_truthy());
        let tags = Value::List(vec!["rust".into(), "cms".into()]);
        assert!(tags.contains(&"rust".into()));
        assert!(!tags.contains(&"go".into()));
        assert!(Value::from("hello world").contains(&"lo w".into()));
    }
}
