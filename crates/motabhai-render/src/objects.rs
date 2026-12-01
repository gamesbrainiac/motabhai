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
use crate::images::{Mode, Thumbnail, ThumbnailSpec};
use crate::links;
use crate::values::{from_template, to_template};

const INVALID_QUERY: &str = "motabhai::template::invalid_query";

/// A record. Fields and system fields are attributes, as are `parent`,
/// `children`, `attachments`, `url_path`, `prev`, `next`, `alternatives`,
/// `format` (`"markdown"` or `"notebook"`, unless the model has a field of
/// that name), and, where its model has them, `pagination` and `tag_pages`. A field the
/// model declares but the record leaves empty is `none`, as is `_created`
/// for a record that does not say; any other name is undefined, which is
/// an error.
#[derive(Debug)]
pub(crate) struct RecordObject {
    pub(crate) ctx: Arc<Ctx>,
    /// The record's key: its content path, with its language if it is not
    /// the primary one.
    pub(crate) key: String,
    /// The page of its children this object shows, for `pagination`.
    pub(crate) page: usize,
}

impl RecordObject {
    pub fn value(ctx: &Arc<Ctx>, record: &Record) -> TemplateValue {
        Self::page_value(ctx, record, 1)
    }

    pub fn page_value(ctx: &Arc<Ctx>, record: &Record, page: usize) -> TemplateValue {
        TemplateValue::from_object(Self {
            ctx: ctx.clone(),
            key: record.key().to_owned(),
            page,
        })
    }

    pub fn value_or_none(ctx: &Arc<Ctx>, record: Option<&Record>) -> TemplateValue {
        record.map_or(TemplateValue::from(()), |r| Self::value(ctx, r))
    }

    /// The record, recording that the page read it.
    pub fn get(&self) -> Option<&Record> {
        self.ctx.record(Dependency::Record(self.key.clone()));
        self.ctx.db().by_key(&self.key)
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
            "alternatives" => crate::content::alternatives(ctx, record),
            "pagination" => crate::content::PaginationObject::value(ctx, record, self.page)?,
            "tag_pages" => crate::content::tag_pages(ctx, record)?,
            field => {
                if let Some(value) = record.get(field) {
                    to_template(ctx, record, field, &value)
                } else {
                    let declared = db
                        .model(record.model())
                        .is_some_and(|m| m.field(field).is_some());
                    // `_created` is the one system field a record can be
                    // without.
                    if declared || field == "_created" {
                        TemplateValue::from(())
                    } else if field == "format" {
                        // A field of that name wins over this.
                        TemplateValue::from(record.format().name())
                    } else {
                        return None;
                    }
                }
            }
        };
        Some(value)
    }

    fn call_method(
        self: &Arc<Self>,
        _state: &mut State<'_, '_>,
        method: &str,
        args: &[TemplateValue],
    ) -> Result<TemplateValue, TemplateError> {
        let Some(record) = self.get() else {
            return Err(self.ctx.fail(INVALID_QUERY, "the record no longer exists"));
        };
        match (method, args) {
            ("tag_page", [tag]) if tag.kind() == minijinja::value::ValueKind::String => {
                crate::content::TagObject::value(
                    &self.ctx,
                    record,
                    tag.as_str().unwrap_or_default(),
                )
                .ok_or_else(|| {
                    self.ctx.fail(
                        "motabhai::template::no_tag_pages",
                        format!(
                            "the `{}` model has no `[tags]` table, so `{}` has no tag pages",
                            record.model(),
                            record.path()
                        ),
                    )
                })
            }
            ("tag_page", _) => Err(self.ctx.fail(
                INVALID_QUERY,
                "`tag_page` takes one tag, such as `tag_page(\"rust\")`",
            )),
            _ => Err(self
                .ctx
                .fail(INVALID_QUERY, format!("records have no method `{method}`"))),
        }
    }

    fn render(self: &Arc<Self>, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.key)
    }

    fn custom_cmp(self: &Arc<Self>, other: &minijinja::value::DynObject) -> Option<Ordering> {
        let other = other.downcast_ref::<Self>()?;
        Some(self.key.cmp(&other.key))
    }
}

/// A file beside a record: `id`, `path`, `url_path` and `record`, plus
/// `width`, `height`, `format` and `exif` (all `none` unless it is an
/// image) and the method `thumbnail(width, height, mode)`.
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
            record: record.key().to_owned(),
            index,
        })
    }

    /// The record and the attachment's URL path, recording that the page
    /// read the record.
    pub fn url_path(&self) -> Option<String> {
        self.ctx.record(Dependency::Record(self.record.clone()));
        let record = self.ctx.db().by_key(&self.record)?;
        Some(record.attachments().get(self.index)?.url_path.clone())
    }
}

impl Object for AttachmentObject {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Plain
    }

    fn get_value(self: &Arc<Self>, key: &TemplateValue) -> Option<TemplateValue> {
        self.ctx.record(Dependency::Record(self.record.clone()));
        let record = self.ctx.db().by_key(&self.record)?;
        let attachment = record.attachments().get(self.index)?;
        let key = key.as_str()?;
        Some(match key {
            "id" => TemplateValue::from(attachment.id.as_str()),
            "path" => TemplateValue::from(attachment.path.as_str()),
            "url_path" => TemplateValue::from(attachment.url_path.as_str()),
            "record" => RecordObject::value(&self.ctx, record),
            "width" | "height" | "format" | "exif" => {
                // What the file holds, so its bytes are the dependency.
                self.ctx
                    .record(Dependency::Attachment(attachment.path.clone()));
                let Some(info) = self.ctx.shared.image(&attachment.file) else {
                    return Some(TemplateValue::from(()));
                };
                match key {
                    "width" => TemplateValue::from(info.width),
                    "height" => TemplateValue::from(info.height),
                    "format" => TemplateValue::from(info.format),
                    _ => info.exif.clone().unwrap_or_default().to_template(),
                }
            }
            _ => return None,
        })
    }

    fn call_method(
        self: &Arc<Self>,
        _state: &mut State<'_, '_>,
        method: &str,
        args: &[TemplateValue],
    ) -> Result<TemplateValue, TemplateError> {
        const CODE: &str = "motabhai::template::invalid_thumbnail";
        if method != "thumbnail" {
            return Err(self
                .ctx
                .fail(CODE, format!("attachments have no method `{method}`")));
        }
        self.ctx.record(Dependency::Record(self.record.clone()));
        let record = self.ctx.db().by_key(&self.record);
        let Some(attachment) = record.and_then(|r| r.attachments().get(self.index)) else {
            return Err(self.ctx.fail(CODE, "the attachment no longer exists"));
        };
        let key = motabhai_core::attachment_key(&self.record, &attachment.id);
        let spec = thumbnail_spec(&key, args).map_err(|m| self.ctx.fail(CODE, m))?;
        if let Some(problem) = spec.problem() {
            return Err(self.ctx.fail(CODE, problem));
        }
        self.ctx.record(Dependency::Thumbnail(spec.key()));
        let Some(info) = self.ctx.shared.image(&attachment.file) else {
            return Err(self.ctx.fail(
                CODE,
                format!(
                    "`{}` is not a PNG, JPEG, GIF or WebP image, so it has no thumbnails",
                    attachment.path
                ),
            ));
        };
        let thumbnail = spec
            .resolve(&info, &attachment.url_path)
            .ok_or_else(|| self.ctx.fail(CODE, "this thumbnail cannot be made"))?;
        Ok(TemplateValue::from_object(ThumbnailObject {
            ctx: self.ctx.clone(),
            thumbnail,
        }))
    }

    fn render(self: &Arc<Self>, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let record = self.ctx.db().by_key(&self.record);
        let path = record.and_then(|r| r.attachments().get(self.index));
        f.write_str(path.map_or("", |a| a.path.as_str()))
    }
}

/// Reads `thumbnail(width, height, mode)`: positional or keyword
/// arguments, each of which may be left out or `none`.
fn thumbnail_spec(attachment: &str, args: &[TemplateValue]) -> Result<ThumbnailSpec, String> {
    const NAMES: [&str; 3] = ["width", "height", "mode"];
    let (positional, kwargs) = match args.split_last() {
        Some((last, rest)) if last.is_kwargs() => (
            rest,
            Some(Kwargs::try_from(last.clone()).map_err(|e| e.to_string())?),
        ),
        _ => (args, None),
    };
    if positional.len() > NAMES.len() {
        return Err("`thumbnail` takes a width, a height and a mode".into());
    }
    let mut values: [Option<TemplateValue>; 3] = [None, None, None];
    for (slot, value) in values.iter_mut().zip(positional) {
        *slot = Some(value.clone());
    }
    if let Some(kwargs) = &kwargs {
        for key in kwargs.args() {
            let index = NAMES
                .iter()
                .position(|n| *n == key)
                .ok_or_else(|| format!("`thumbnail` has no argument `{key}`"))?;
            if values[index].is_some() {
                return Err(format!("`{key}` is given twice"));
            }
            values[index] = Some(kwargs.get(key).map_err(|e| e.to_string())?);
        }
    }
    let [width, height, mode] = values.map(|v| v.filter(|v| !v.is_none()));
    let size = |name: &str, value: Option<TemplateValue>| match value {
        None => Ok(None),
        Some(v) => v
            .as_i64()
            .filter(|_| v.is_integer())
            .and_then(|n| u32::try_from(n).ok())
            .map(Some)
            .ok_or_else(|| {
                format!("the thumbnail {name} must be a whole number of pixels, not {v}")
            }),
    };
    let mode = match mode {
        None => Mode::Fit,
        Some(m) => m.as_str().and_then(Mode::parse).ok_or_else(|| {
            format!("unknown thumbnail mode {m}; use \"fit\", \"crop\" or \"stretch\"")
        })?,
    };
    Ok(ThumbnailSpec {
        attachment: attachment.to_owned(),
        width: size("width", width)?,
        height: size("height", height)?,
        mode,
    })
}

/// A thumbnail of an image attachment: `url_path`, `width` and `height`.
/// It prints as its URL, so `<img src="{{ image.thumbnail(320) }}">` works.
#[derive(Debug)]
pub(crate) struct ThumbnailObject {
    ctx: Arc<Ctx>,
    thumbnail: Thumbnail,
}

impl ThumbnailObject {
    /// The thumbnail's URL, under the base path.
    pub fn url(&self) -> String {
        links::under_base(&self.ctx, &links::encode(&self.thumbnail.url_path))
    }
}

impl Object for ThumbnailObject {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Plain
    }

    fn get_value(self: &Arc<Self>, key: &TemplateValue) -> Option<TemplateValue> {
        Some(match key.as_str()? {
            "url_path" => TemplateValue::from(self.thumbnail.url_path.as_str()),
            "width" => TemplateValue::from(self.thumbnail.width),
            "height" => TemplateValue::from(self.thumbnail.height),
            _ => return None,
        })
    }

    fn render(self: &Arc<Self>, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.url())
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
    pub(crate) query: Query,
}

impl QueryObject {
    pub fn value(ctx: &Arc<Ctx>, query: Query) -> TemplateValue {
        TemplateValue::from_object(Self {
            ctx: ctx.clone(),
            query,
        })
    }

    pub(crate) fn run(&self, query: &Query) -> Vec<TemplateValue> {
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

/// The `site` global: `site.root`, `site.get(path)` and `site.query(path)`,
/// all in the language of the page. `site.get(path, alt)` gets a record in
/// another language.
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
            "root" => {
                let key = self.ctx.key_for("/");
                self.ctx.record(Dependency::Record(key.clone()));
                Some(RecordObject::value_or_none(
                    &self.ctx,
                    self.ctx.db().by_key(&key),
                ))
            }
            _ => None,
        }
    }

    fn call_method(
        self: &Arc<Self>,
        _state: &mut State<'_, '_>,
        method: &str,
        args: &[TemplateValue],
    ) -> Result<TemplateValue, TemplateError> {
        use minijinja::value::ValueKind;
        let text = |v: &TemplateValue| {
            (v.kind() == ValueKind::String).then(|| v.as_str().unwrap_or_default().to_owned())
        };
        let primary = self.ctx.db().config().primary().code.clone();
        let key = match args {
            [path] if text(path).is_some() => self.ctx.key_for(&text(path).unwrap_or_default()),
            [path, alt] if method == "get" && text(path).is_some() && text(alt).is_some() => {
                let alt = text(alt).unwrap_or_default();
                if self.ctx.db().config().alternative(&alt).is_none() {
                    return Err(self.ctx.fail(
                        INVALID_QUERY,
                        format!("the site has no alternative language `{alt}`"),
                    ));
                }
                motabhai_core::record_key(&text(path).unwrap_or_default(), &alt, &primary)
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
                self.ctx.record(Dependency::Record(key.clone()));
                Ok(RecordObject::value_or_none(
                    &self.ctx,
                    self.ctx.db().by_key(&key),
                ))
            }
            "query" => Ok(QueryObject::value(&self.ctx, Query::children(key))),
            _ => Err(self
                .ctx
                .fail(INVALID_QUERY, format!("`site` has no method `{method}`"))),
        }
    }
}

/// The `config` global: `name`, `url`, `language` (the primary one),
/// `base_path` and `alternatives` (each language's `code`, `name` and
/// `url_prefix`).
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
            "alternatives" => TemplateValue::from(
                self.ctx
                    .db()
                    .config()
                    .alternatives
                    .iter()
                    .map(|a| {
                        let map: indexmap::IndexMap<TemplateValue, TemplateValue> = [
                            (
                                TemplateValue::from("code"),
                                TemplateValue::from(a.code.as_str()),
                            ),
                            (
                                TemplateValue::from("name"),
                                TemplateValue::from(a.name.as_str()),
                            ),
                            (
                                TemplateValue::from("url_prefix"),
                                TemplateValue::from(a.url_prefix.as_str()),
                            ),
                            (
                                TemplateValue::from("primary"),
                                TemplateValue::from(a.primary),
                            ),
                        ]
                        .into_iter()
                        .collect();
                        TemplateValue::from_object(map)
                    })
                    .collect::<Vec<_>>(),
            ),
            _ => return None,
        })
    }
}
