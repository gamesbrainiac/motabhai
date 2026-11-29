//! The objects templates see: records, attachments, queries, the site and
//! the config.
//!
//! Each object holds the render's [`Ctx`] and a content path, not a borrowed
//! record, and reads from the database on every access. That keeps them
//! `'static` as MiniJinja requires, reads fields only when a template uses
//! them, and gives one place to record each dependency.

use std::cmp::Ordering;
use std::fmt;
use std::sync::Arc;

use minijinja::value::{Enumerator, Kwargs, Object, ObjectRepr, Value as TemplateValue};
use minijinja::{Error as TemplateError, State};
use motabhai_core::{Filter, OrderKey, Query, Record};

use crate::context::Ctx;
use crate::deps::Dependency;
use crate::values::{from_template, to_template};

const INVALID_QUERY: &str = "motabhai::template::invalid_query";

/// A record. Fields and system fields are attributes, as are `parent`,
/// `children`, `attachments`, `url_path`, `prev` and `next`. A field the
/// model declares but the record leaves empty is `none`; any other name is
/// undefined, which is an error.
#[derive(Debug)]
pub(crate) struct RecordObject {
    ctx: Arc<Ctx>,
    path: String,
}

impl RecordObject {
    pub fn value(ctx: &Arc<Ctx>, record: &Record) -> TemplateValue {
        TemplateValue::from_object(Self {
            ctx: ctx.clone(),
            path: record.path().to_owned(),
        })
    }

    fn value_or_none(ctx: &Arc<Ctx>, record: Option<&Record>) -> TemplateValue {
        record.map_or(TemplateValue::from(()), |r| Self::value(ctx, r))
    }

    /// The record, recording that the page read it.
    pub fn get(&self) -> Option<&Record> {
        self.ctx.record(Dependency::Record(self.path.clone()));
        self.ctx.db().get(&self.path)
    }
}

impl Object for RecordObject {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Plain
    }

    fn get_value(self: &Arc<Self>, key: &TemplateValue) -> Option<TemplateValue> {
        let key = key.as_str()?;
        let ctx = &self.ctx;
        let record = self.get()?;
        let db = ctx.db();
        let value = match key {
            "parent" => Self::value_or_none(ctx, db.parent(record)),
            "children" => QueryObject::value(ctx, record.children()),
            "url_path" => TemplateValue::from(record.url_path()),
            "attachments" => TemplateValue::from(
                (0..record.attachments().len())
                    .map(|index| AttachmentObject::value(ctx, record, index))
                    .collect::<Vec<_>>(),
            ),
            "prev" | "next" => {
                // Siblings come from the parent's children query.
                if let Some(parent) = db.parent(record) {
                    ctx.record(Dependency::Query(parent.children().key()));
                }
                let (prev, next) = db.siblings(record);
                Self::value_or_none(ctx, if key == "prev" { prev } else { next })
            }
            field => {
                if let Some(value) = record.get(field) {
                    to_template(ctx, record, &value)
                } else {
                    let declared = db
                        .model(record.model())
                        .is_some_and(|m| m.field(field).is_some());
                    if !declared {
                        return None;
                    }
                    TemplateValue::from(())
                }
            }
        };
        Some(value)
    }

    fn render(self: &Arc<Self>, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.path)
    }

    fn custom_cmp(self: &Arc<Self>, other: &minijinja::value::DynObject) -> Option<Ordering> {
        let other = other.downcast_ref::<Self>()?;
        Some(self.path.cmp(&other.path))
    }
}

/// A file beside a record: `id`, `path`, `url_path` and `record`.
#[derive(Debug)]
pub(crate) struct AttachmentObject {
    ctx: Arc<Ctx>,
    record: String,
    index: usize,
}

impl AttachmentObject {
    fn value(ctx: &Arc<Ctx>, record: &Record, index: usize) -> TemplateValue {
        TemplateValue::from_object(Self {
            ctx: ctx.clone(),
            record: record.path().to_owned(),
            index,
        })
    }

    /// The record and the attachment's URL path, recording that the page
    /// read the record.
    pub fn url_path(&self) -> Option<String> {
        self.ctx.record(Dependency::Record(self.record.clone()));
        let record = self.ctx.db().get(&self.record)?;
        Some(record.attachments().get(self.index)?.url_path.clone())
    }
}

impl Object for AttachmentObject {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Plain
    }

    fn get_value(self: &Arc<Self>, key: &TemplateValue) -> Option<TemplateValue> {
        self.ctx.record(Dependency::Record(self.record.clone()));
        let record = self.ctx.db().get(&self.record)?;
        let attachment = record.attachments().get(self.index)?;
        Some(match key.as_str()? {
            "id" => TemplateValue::from(attachment.id.as_str()),
            "path" => TemplateValue::from(attachment.path.as_str()),
            "url_path" => TemplateValue::from(attachment.url_path.as_str()),
            "record" => RecordObject::value(&self.ctx, record),
            _ => return None,
        })
    }

    fn render(self: &Arc<Self>, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let record = self.ctx.db().get(&self.record);
        let path = record.and_then(|r| r.attachments().get(self.index));
        f.write_str(path.map_or("", |a| a.path.as_str()))
    }
}

/// A query. Chained calls return new queries; iterating, `first()`,
/// `count()` and `all()` run it.
///
/// Filters are keyword arguments: `field=value` for equality, or
/// `field__op=value` with `op` one of `ne`, `lt`, `le`, `gt`, `ge` and
/// `contains`. Dates are compared with ISO 8601 text such as
/// `"2026-11-29"`.
#[derive(Debug)]
pub(crate) struct QueryObject {
    ctx: Arc<Ctx>,
    query: Query,
}

impl QueryObject {
    pub fn value(ctx: &Arc<Ctx>, query: Query) -> TemplateValue {
        TemplateValue::from_object(Self {
            ctx: ctx.clone(),
            query,
        })
    }

    fn run(&self, query: &Query) -> Vec<TemplateValue> {
        self.ctx.record(Dependency::Query(query.key()));
        query
            .all(self.ctx.db())
            .into_iter()
            .map(|r| RecordObject::value(&self.ctx, r))
            .collect()
    }

    fn chain(&self, method: &str, args: &[TemplateValue]) -> Result<TemplateValue, String> {
        let query = self.query.clone();
        let query = match method {
            "filter" => {
                let mut query = query;
                for filter in filters(args)? {
                    query = query.filter(filter);
                }
                query
            }
            "order_by" => {
                let keys = args
                    .iter()
                    .map(|arg| {
                        arg.as_str()
                            .filter(|_| arg.kind() == minijinja::value::ValueKind::String)
                            .map(OrderKey::parse)
                            .ok_or_else(|| format!("`order_by` takes field names, not {arg}"))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                query.order_by(keys)
            }
            "limit" => query.limit(count_arg(method, args)?),
            "offset" => query.offset(count_arg(method, args)?),
            "include_hidden" => query.include_hidden(flag_arg(method, args)?),
            "include_undiscoverable" => query.include_undiscoverable(flag_arg(method, args)?),
            "first" => {
                no_args(method, args)?;
                let first = self.run(&query.limit(1)).into_iter().next();
                return Ok(first.unwrap_or(TemplateValue::from(())));
            }
            "count" => {
                no_args(method, args)?;
                return Ok(TemplateValue::from(self.run(&query).len()));
            }
            "all" => {
                no_args(method, args)?;
                return Ok(TemplateValue::from(self.run(&query)));
            }
            _ => return Err(format!("queries have no method `{method}`")),
        };
        Ok(Self::value(&self.ctx, query))
    }
}

impl Object for QueryObject {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Iterable
    }

    fn enumerate(self: &Arc<Self>) -> Enumerator {
        Enumerator::Values(self.run(&self.query))
    }

    fn call_method(
        self: &Arc<Self>,
        _state: &mut State<'_, '_>,
        method: &str,
        args: &[TemplateValue],
    ) -> Result<TemplateValue, TemplateError> {
        self.chain(method, args)
            .map_err(|message| self.ctx.fail(INVALID_QUERY, message))
    }
}

/// Reads `filter()` arguments: keyword arguments only.
fn filters(args: &[TemplateValue]) -> Result<Vec<Filter>, String> {
    let [kwargs] = args else {
        return Err(
            "`filter` takes keyword arguments, such as `filter(tags__contains=\"rust\")`".into(),
        );
    };
    let kwargs = Kwargs::try_from(kwargs.clone()).map_err(|_| {
        "`filter` takes keyword arguments, such as `filter(featured=true)`".to_owned()
    })?;
    let mut filters = Vec::new();
    for key in kwargs.args() {
        let value: TemplateValue = kwargs.get(key).map_err(|e| e.to_string())?;
        let converted = from_template(&value).ok_or_else(|| {
            format!(
                "`{key}` must be compared with text, a number, a boolean or a list, not {value}"
            )
        })?;
        let (field, op) = match key.rsplit_once("__") {
            Some((field, op)) => (field, op),
            None => (key, "eq"),
        };
        filters.push(match op {
            "eq" => Filter::eq(field, converted),
            "ne" => Filter::ne(field, converted),
            "lt" => Filter::lt(field, converted),
            "le" => Filter::le(field, converted),
            "gt" => Filter::gt(field, converted),
            "ge" => Filter::ge(field, converted),
            "contains" => Filter::contains(field, converted),
            _ => {
                return Err(format!(
                    "unknown filter operator `{op}` in `{key}`; use one of eq, ne, lt, le, gt, ge, contains"
                ));
            }
        });
    }
    Ok(filters)
}

fn count_arg(method: &str, args: &[TemplateValue]) -> Result<usize, String> {
    match args {
        [n] => n
            .as_usize()
            .filter(|_| n.is_integer())
            .ok_or_else(|| format!("`{method}` takes a number that is 0 or more, not {n}")),
        _ => Err(format!("`{method}` takes one number")),
    }
}

fn flag_arg(method: &str, args: &[TemplateValue]) -> Result<bool, String> {
    match args {
        [] => Ok(true),
        [flag] if flag.kind() == minijinja::value::ValueKind::Bool => Ok(flag.is_true()),
        _ => Err(format!("`{method}` takes `true` or `false`, or nothing")),
    }
}

fn no_args(method: &str, args: &[TemplateValue]) -> Result<(), String> {
    if args.is_empty() {
        Ok(())
    } else {
        Err(format!("`{method}` takes no arguments"))
    }
}

/// The `site` global: `site.root`, `site.get(path)` and `site.query(path)`.
#[derive(Debug)]
pub(crate) struct SiteObject {
    pub ctx: Arc<Ctx>,
}

impl Object for SiteObject {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Plain
    }

    fn get_value(self: &Arc<Self>, key: &TemplateValue) -> Option<TemplateValue> {
        match key.as_str()? {
            "root" => Some(RecordObject::value(&self.ctx, self.ctx.db().root())),
            _ => None,
        }
    }

    fn call_method(
        self: &Arc<Self>,
        _state: &mut State<'_, '_>,
        method: &str,
        args: &[TemplateValue],
    ) -> Result<TemplateValue, TemplateError> {
        let path = match args {
            [path] if path.kind() == minijinja::value::ValueKind::String => {
                motabhai_core::query::normalize_path(path.as_str().unwrap_or_default())
            }
            _ => {
                return Err(self.ctx.fail(
                    INVALID_QUERY,
                    format!("`site.{method}` takes a content path such as \"/blog\""),
                ));
            }
        };
        match method {
            "get" => {
                self.ctx.record(Dependency::Record(path.clone()));
                Ok(RecordObject::value_or_none(
                    &self.ctx,
                    self.ctx.db().get(&path),
                ))
            }
            "query" => Ok(QueryObject::value(&self.ctx, Query::children(path))),
            _ => Err(self
                .ctx
                .fail(INVALID_QUERY, format!("`site` has no method `{method}`"))),
        }
    }
}

/// The `config` global: `name`, `url`, `language` and `base_path`.
#[derive(Debug)]
pub(crate) struct ConfigObject {
    pub ctx: Arc<Ctx>,
}

impl Object for ConfigObject {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Plain
    }

    fn get_value(self: &Arc<Self>, key: &TemplateValue) -> Option<TemplateValue> {
        self.ctx.record(Dependency::Config);
        let project = &self.ctx.db().config().project;
        Some(match key.as_str()? {
            "name" => TemplateValue::from(project.name.as_str()),
            "url" => project
                .url
                .as_deref()
                .map_or(TemplateValue::from(()), TemplateValue::from),
            "language" => TemplateValue::from(project.language.as_str()),
            "base_path" => TemplateValue::from(project.base_path()),
            _ => return None,
        })
    }
}
