//! Converting between field values, TOML and template values.

use std::sync::Arc;

use minijinja::value::{Value as TemplateValue, ValueKind};
use motabhai_core::{Record, Value};

use crate::context::Ctx;
use crate::links;
use crate::markdown;

/// A field value as templates see it. Markdown renders to HTML (resolving
/// links against `record`, the record it belongs to), a notebook to the
/// HTML of its cells (see [`crate::notebook`]), HTML is marked safe,
/// dates become ISO 8601 text, and a flow field becomes its blocks.
pub(crate) fn to_template(
    ctx: &Arc<Ctx>,
    record: &Record,
    field: &str,
    value: &Value,
) -> TemplateValue {
    match value {
        Value::String(s) => TemplateValue::from(s.as_str()),
        Value::Markdown(source) => {
            let page = record.url_path();
            let html = markdown::to_html(source, &|target| links::resolve(ctx, target, page));
            TemplateValue::from_safe_string(html)
        }
        Value::Html(html) => TemplateValue::from_safe_string(html.clone()),
        Value::Integer(i) => TemplateValue::from(*i),
        Value::Float(f) => TemplateValue::from(*f),
        Value::Boolean(b) => TemplateValue::from(*b),
        Value::Date(date) => TemplateValue::from(date.to_string()),
        Value::DateTime(datetime) => TemplateValue::from(datetime.to_string()),
        Value::List(items) => TemplateValue::from(items.clone()),
        Value::Flow(_) => crate::content::FlowObject::value(ctx, record, field),
        Value::Notebook(notebook) => {
            TemplateValue::from_safe_string(crate::notebook::page_html(ctx, record, notebook, None))
        }
        // `Value` is non-exhaustive; a new kind of value shows as text until
        // it gets its own conversion.
        #[allow(unreachable_patterns)]
        other => TemplateValue::from(format!("{other:?}")),
    }
}

/// A template value as a field value, for query filters. Text, numbers,
/// booleans and lists of text convert; anything else does not.
pub(crate) fn from_template(value: &TemplateValue) -> Option<Value> {
    match value.kind() {
        ValueKind::String => value.as_str().map(Value::from),
        ValueKind::Bool => Some(Value::Boolean(value.is_true())),
        ValueKind::Number if value.is_integer() => value.as_i64().map(Value::Integer),
        ValueKind::Number => f64::try_from(value.clone()).ok().map(Value::Float),
        ValueKind::Seq => {
            let items = value.try_iter().ok()?;
            items
                .map(|item| item.as_str().map(str::to_owned))
                .collect::<Option<Vec<_>>>()
                .map(Value::List)
        }
        _ => None,
    }
}

/// A databag value: tables keep their key order, and dates become text.
pub(crate) fn from_toml(value: &toml::Value) -> TemplateValue {
    match value {
        toml::Value::String(s) => TemplateValue::from(s.as_str()),
        toml::Value::Integer(i) => TemplateValue::from(*i),
        toml::Value::Float(f) => TemplateValue::from(*f),
        toml::Value::Boolean(b) => TemplateValue::from(*b),
        toml::Value::Datetime(dt) => TemplateValue::from(dt.to_string()),
        toml::Value::Array(items) => {
            TemplateValue::from(items.iter().map(from_toml).collect::<Vec<_>>())
        }
        toml::Value::Table(table) => from_table(table),
    }
}

pub(crate) fn from_table(table: &toml::Table) -> TemplateValue {
    let map: indexmap::IndexMap<TemplateValue, TemplateValue> = table
        .iter()
        .map(|(key, value)| (TemplateValue::from(key.as_str()), from_toml(value)))
        .collect();
    TemplateValue::from_object(map)
}
