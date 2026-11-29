//! motabhai's template filters, functions and output formatter.

use std::sync::Arc;

use minijinja::value::{Value as TemplateValue, ValueKind};
use minijinja::{AutoEscape, Environment, Error as TemplateError};
use motabhai_core::Value;
use motabhai_core::jiff::fmt::strtime::BrokenDownTime;

use crate::content::{AlternativeObject, BlockObject, FlowObject, PageLinkObject, TagObject};
use crate::context::{Ctx, Shared};
use crate::deps::Dependency;
use crate::links;
use crate::markdown;
use crate::objects::{AttachmentObject, RecordObject, ThumbnailObject};

/// The directory `asseturl` looks in, relative to the project root.
pub const ASSETS_DIR: &str = "assets";

/// The default `dateformat` format.
const DEFAULT_DATE_FORMAT: &str = "%Y-%m-%d";

pub(crate) fn register(env: &mut Environment<'_>, ctx: &Arc<Ctx>) {
    let c = ctx.clone();
    env.add_filter("url", move |value: TemplateValue| url(&c, &value));
    let c = ctx.clone();
    env.add_filter("asseturl", move |path: &str| asset_url(&c, path));
    let c = ctx.clone();
    env.add_filter("markdown", move |text: &str| {
        let page = c.page_url.clone();
        TemplateValue::from_safe_string(markdown::to_html(text, &|target| {
            links::resolve(&c, target, &page)
        }))
    });
    let c = ctx.clone();
    env.add_filter(
        "dateformat",
        move |value: TemplateValue, format: Option<&str>| {
            dateformat(&c, &value, format.unwrap_or(DEFAULT_DATE_FORMAT))
        },
    );
    let c = ctx.clone();
    env.add_function(
        "bag",
        move |name: &str, keys: minijinja::value::Rest<TemplateValue>| bag(&c, name, &keys),
    );
    env.set_formatter(format);
}

fn url(ctx: &Ctx, value: &TemplateValue) -> Result<String, TemplateError> {
    if let Some(record) = value.downcast_object_ref::<RecordObject>() {
        let url_path = record.get().map(|r| links::encode(r.url_path()));
        return Ok(links::under_base(ctx, &url_path.unwrap_or_default()));
    }
    if let Some(thumbnail) = value.downcast_object_ref::<ThumbnailObject>() {
        return Ok(thumbnail.url());
    }
    if let Some(attachment) = value.downcast_object_ref::<AttachmentObject>() {
        let url_path = attachment.url_path().map(|u| links::encode(&u));
        return Ok(links::under_base(ctx, &url_path.unwrap_or_default()));
    }
    if let Some(page) = value.downcast_object_ref::<PageLinkObject>() {
        return Ok(links::under_base(ctx, &links::encode(&page.url_path)));
    }
    if let Some(tag) = value.downcast_object_ref::<TagObject>() {
        return Ok(links::under_base(ctx, &links::encode(&tag.url_path)));
    }
    if let Some(alternative) = value.downcast_object_ref::<AlternativeObject>() {
        ctx.record(Dependency::Record(alternative.key.clone()));
        let url_path = ctx
            .db()
            .by_key(&alternative.key)
            .map(|r| links::encode(r.url_path()));
        return Ok(links::under_base(ctx, &url_path.unwrap_or_default()));
    }
    match value.as_str() {
        Some(target) if value.kind() == ValueKind::String => {
            Ok(links::resolve(ctx, target, &ctx.page_url))
        }
        _ => Err(ctx.fail(
            "motabhai::template::invalid_url",
            format!(
                "`url` takes a record, an attachment, a thumbnail, a page, a tag, a language or a path, not {value}"
            ),
        )),
    }
}

fn asset_url(ctx: &Ctx, path: &str) -> Result<String, TemplateError> {
    let relative = path.trim_start_matches('/');
    ctx.record(Dependency::AssetUrl(relative.to_owned()));
    match asset_output(&ctx.shared, relative) {
        Some(output) => Ok(links::under_base(ctx, &links::encode(&output))),
        None if ctx.shared.root.join(ASSETS_DIR).join(relative).is_file() => Err(ctx.fail(
            "motabhai::template::missing_asset",
            format!(
                "`{ASSETS_DIR}/{relative}` is not built on its own: stylesheets whose name starts with `_` are only imported into others"
            ),
        )),
        None => Err(ctx.fail(
            "motabhai::template::missing_asset",
            format!("there is no file `{ASSETS_DIR}/{relative}`"),
        )),
    }
}

/// Where the file `path` of `assets/` is built to, if it is built.
pub(crate) fn asset_output(shared: &Shared, path: &str) -> Option<String> {
    let path = path.trim_start_matches('/');
    match shared.assets.get() {
        Some(outputs) => outputs.get(path).cloned(),
        None => shared
            .root
            .join(ASSETS_DIR)
            .join(path)
            .is_file()
            .then(|| path.to_owned()),
    }
}

/// `bag("menu")` is the whole databag; `bag("menu.main.items")` and
/// `bag("menu", "main", "items")` look keys up in it, with numbers
/// indexing arrays. A key that is not there gives `none`.
fn bag(ctx: &Ctx, path: &str, keys: &[TemplateValue]) -> Result<TemplateValue, TemplateError> {
    let mut parts = path.split('.');
    let name = parts.next().unwrap_or_default();
    ctx.record(Dependency::Databag(name.to_owned()));
    let mut value = ctx
        .shared
        .databags
        .get(name)
        .map(|(_, value)| value.clone())
        .ok_or_else(|| {
            ctx.fail(
                "motabhai::template::unknown_databag",
                format!("there is no databag `{name}`; create `databags/{name}.toml`"),
            )
        })?;
    let keys = parts
        .map(|part| match part.parse::<usize>() {
            Ok(index) => TemplateValue::from(index),
            Err(_) => TemplateValue::from(part),
        })
        .chain(keys.iter().cloned());
    for key in keys {
        let next = if key.is_number() && value.kind() == ValueKind::Seq {
            value.get_item(&key).ok()
        } else {
            key.as_str().and_then(|k| value.get_attr(k).ok())
        };
        value = match next.filter(|v| !v.is_undefined()) {
            Some(next) => next,
            None => return Ok(TemplateValue::from(())),
        };
    }
    Ok(value)
}

fn dateformat(ctx: &Ctx, value: &TemplateValue, format: &str) -> Result<String, TemplateError> {
    const CODE: &str = "motabhai::template::invalid_date";
    let parsed = value
        .as_str()
        .filter(|_| value.kind() == ValueKind::String)
        .and_then(Value::parse_date);
    let time = match parsed {
        Some(Value::Date(date)) => BrokenDownTime::from(date),
        Some(Value::DateTime(datetime)) => {
            let mut time = BrokenDownTime::from(datetime.datetime);
            time.set_offset(datetime.offset);
            time
        }
        _ => {
            return Err(ctx.fail(
                CODE,
                format!("`dateformat` takes a date such as \"2026-11-29\", not {value}"),
            ));
        }
    };
    time.to_string(format)
        .map_err(|e| ctx.fail(CODE, format!("cannot format {value} with {format:?}: {e}")))
}

/// Writes values into the output. `none` writes nothing. HTML escaping
/// leaves `/` alone (MiniJinja's default escapes it), so URLs read normally.
fn format(
    out: &mut minijinja::Output<'_>,
    state: &mut minijinja::State<'_, '_>,
    value: &TemplateValue,
) -> Result<(), TemplateError> {
    if value.is_none() {
        return Ok(());
    }
    // Blocks render as HTML from their own templates, already escaped.
    if let Some(flow) = value.downcast_object_ref::<FlowObject>() {
        return out.write_str(&flow.html()?).map_err(TemplateError::from);
    }
    if let Some(block) = value.downcast_object_ref::<BlockObject>() {
        return out.write_str(&block.html()?).map_err(TemplateError::from);
    }
    if value.is_safe() || *state.auto_escape() != AutoEscape::Html {
        return minijinja::escape_formatter(out, state, value);
    }
    out.write_str(&escape_html(&value.to_string()))
        .map_err(TemplateError::from)
}

/// Escapes `&`, `<`, `>`, `"` and `'`, for HTML and XML.
#[must_use]
pub fn escape_html(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#x27;"),
            c => escaped.push(c),
        }
    }
    escaped
}
