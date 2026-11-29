//! Template objects for the content features of phase 5: flow blocks,
//! pagination, tag pages and the language switcher.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use minijinja::Error as TemplateError;
use minijinja::value::{Enumerator, Object, ObjectRepr, Value as TemplateValue};
use motabhai_core::{Block, Filter, Record, Value};

use crate::context::Ctx;
use crate::deps::Dependency;
use crate::objects::{QueryObject, RecordObject};
use crate::values::to_template;

/// How deeply block templates may render other flow fields.
const MAX_DEPTH: usize = 8;

/// A `flow` field. It prints as each block rendered with its template, one
/// after another; `blocks` lists the blocks, and so does iterating it.
#[derive(Debug)]
pub(crate) struct FlowObject {
    ctx: Arc<Ctx>,
    record: String,
    field: String,
}

impl FlowObject {
    pub fn value(ctx: &Arc<Ctx>, record: &Record, field: &str) -> TemplateValue {
        TemplateValue::from_object(Self {
            ctx: ctx.clone(),
            record: record.key().to_owned(),
            field: field.to_owned(),
        })
    }

    fn blocks(&self) -> Vec<TemplateValue> {
        let count = read_blocks(&self.ctx, &self.record, &self.field).map_or(0, |b| b.len());
        (0..count)
            .map(|index| {
                TemplateValue::from_object(BlockObject {
                    ctx: self.ctx.clone(),
                    record: self.record.clone(),
                    field: self.field.clone(),
                    index,
                })
            })
            .collect()
    }

    /// Every block rendered with its template.
    pub fn html(&self) -> Result<String, TemplateError> {
        let mut html = String::new();
        for block in self.blocks() {
            if let Some(block) = block.downcast_object_ref::<BlockObject>() {
                html.push_str(&block.html()?);
            }
        }
        Ok(html)
    }
}

/// The blocks of a record's flow field, recording that the page read the
/// record.
fn read_blocks(ctx: &Ctx, key: &str, field: &str) -> Option<Vec<Block>> {
    ctx.record(Dependency::Record(key.to_owned()));
    let record = ctx.db().by_key(key)?;
    match record.get(field).as_deref() {
        Some(Value::Flow(blocks)) => Some(blocks.clone()),
        _ => None,
    }
}

impl Object for FlowObject {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Iterable
    }

    fn enumerate(self: &Arc<Self>) -> Enumerator {
        Enumerator::Values(self.blocks())
    }

    fn enumerator_len(self: &Arc<Self>) -> Option<usize> {
        Some(self.blocks().len())
    }

    fn get_value(self: &Arc<Self>, key: &TemplateValue) -> Option<TemplateValue> {
        match key.as_str()? {
            "blocks" => Some(TemplateValue::from(self.blocks())),
            _ => None,
        }
    }

    fn is_true(self: &Arc<Self>) -> bool {
        !self.blocks().is_empty()
    }

    fn render(self: &Arc<Self>, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.html().map_err(|_| fmt::Error)?)
    }
}

/// One block of a flow field. Its fields are attributes, as is `_block`,
/// its block model's id. It prints as itself rendered with its block
/// model's template, where `this` is the block and `record` the record.
#[derive(Debug)]
pub(crate) struct BlockObject {
    ctx: Arc<Ctx>,
    record: String,
    field: String,
    index: usize,
}

impl BlockObject {
    fn block(&self) -> Option<Block> {
        read_blocks(&self.ctx, &self.record, &self.field)?
            .into_iter()
            .nth(self.index)
    }

    /// The block rendered with its template.
    pub fn html(&self) -> Result<String, TemplateError> {
        const CODE: &str = "motabhai::template::block";
        let Some(block) = self.block() else {
            return Ok(String::new());
        };
        let db = self.ctx.db();
        let Some(model) = db.models().block(&block.kind) else {
            return Err(self.ctx.fail(
                CODE,
                format!("there is no flow block model `{}`", block.kind),
            ));
        };
        let Some(record) = db.by_key(&self.record) else {
            return Ok(String::new());
        };
        let depth = self.ctx.depth.fetch_add(1, Ordering::SeqCst);
        let result = if depth >= MAX_DEPTH {
            Err(self.ctx.fail(
                CODE,
                format!(
                    "block templates are nested more than {MAX_DEPTH} deep; does `{}` render its own record's flow field?",
                    model.template
                ),
            ))
        } else {
            let mut env = crate::environment(&self.ctx);
            env.add_global(
                "this",
                TemplateValue::from_object(Self {
                    ctx: self.ctx.clone(),
                    record: self.record.clone(),
                    field: self.field.clone(),
                    index: self.index,
                }),
            );
            env.add_global("record", RecordObject::value(&self.ctx, record));
            env.get_template(&model.template)
                .and_then(|template| template.render(()))
        };
        self.ctx.depth.fetch_sub(1, Ordering::SeqCst);
        result
    }
}

impl Object for BlockObject {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Plain
    }

    fn get_value(self: &Arc<Self>, key: &TemplateValue) -> Option<TemplateValue> {
        let key = key.as_str()?;
        let block = self.block()?;
        if key == "_block" {
            return Some(TemplateValue::from(block.kind));
        }
        let record = self.ctx.db().by_key(&self.record)?;
        if let Some(value) = block.fields.get(key) {
            return Some(to_template(&self.ctx, record, key, value));
        }
        let declared = self
            .ctx
            .db()
            .models()
            .block(&block.kind)
            .is_some_and(|m| m.field(key).is_some());
        declared.then(|| TemplateValue::from(()))
    }

    fn render(self: &Arc<Self>, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.html().map_err(|_| fmt::Error)?)
    }
}

/// `this.pagination` on a record whose model has `[pagination]`: `page`
/// (from 1), `pages`, `per_page`, `total`, `items` (this page's children,
/// a query), and `prev` and `next` (the neighbouring pages, or `none`).
#[derive(Debug)]
pub(crate) struct PaginationObject {
    ctx: Arc<Ctx>,
    record: String,
    page: usize,
    per_page: usize,
}

impl PaginationObject {
    /// `None` for a record whose model has no `[pagination]`, which makes
    /// `this.pagination` undefined.
    pub fn value(ctx: &Arc<Ctx>, record: &Record, page: usize) -> Option<TemplateValue> {
        let pagination = ctx.db().model(record.model())?.pagination.as_ref()?;
        Some(TemplateValue::from_object(Self {
            ctx: ctx.clone(),
            record: record.key().to_owned(),
            page,
            per_page: pagination.per_page,
        }))
    }

    fn link(&self, record: &Record, page: usize) -> TemplateValue {
        TemplateValue::from_object(PageLinkObject {
            page,
            url_path: self.ctx.db().page_url_path(record, page),
        })
    }
}

impl Object for PaginationObject {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Plain
    }

    fn get_value(self: &Arc<Self>, key: &TemplateValue) -> Option<TemplateValue> {
        self.ctx.record(Dependency::Record(self.record.clone()));
        let db = self.ctx.db();
        let record = db.by_key(&self.record)?;
        let children = record.children();
        let total = || {
            self.ctx.record(Dependency::Query(children.key()));
            children.count(db)
        };
        let pages = || total().div_ceil(self.per_page).max(1);
        Some(match key.as_str()? {
            "page" => TemplateValue::from(self.page),
            "per_page" => TemplateValue::from(self.per_page),
            "total" => TemplateValue::from(total()),
            "pages" => TemplateValue::from(pages()),
            "items" => QueryObject::value(
                &self.ctx,
                children
                    .clone()
                    .offset((self.page - 1) * self.per_page)
                    .limit(self.per_page),
            ),
            "prev" if self.page > 1 => self.link(record, self.page - 1),
            "next" if self.page < pages() => self.link(record, self.page + 1),
            "prev" | "next" => TemplateValue::from(()),
            _ => return None,
        })
    }
}

/// A page of a paginated record: `page` and `url_path`. It prints as its
/// URL path, and `url` links to it.
#[derive(Debug)]
pub(crate) struct PageLinkObject {
    page: usize,
    pub url_path: String,
}

impl Object for PageLinkObject {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Plain
    }

    fn get_value(self: &Arc<Self>, key: &TemplateValue) -> Option<TemplateValue> {
        Some(match key.as_str()? {
            "page" => TemplateValue::from(self.page),
            "url_path" => TemplateValue::from(self.url_path.as_str()),
            _ => return None,
        })
    }

    fn render(self: &Arc<Self>, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.url_path)
    }
}

/// `this.tag_pages`: a tag object for each tag of the children, or `None`
/// (undefined) if the record's model has no `[tags]`.
pub(crate) fn tag_pages(ctx: &Arc<Ctx>, record: &Record) -> Option<TemplateValue> {
    ctx.db().model(record.model())?.tags.as_ref()?;
    // The tags are read from the children's fields.
    let children = record.children();
    ctx.record(Dependency::Query(children.key()));
    for child in children.all(ctx.db()) {
        ctx.record(Dependency::Record(child.key().to_owned()));
    }
    Some(TemplateValue::from(
        ctx.db()
            .tags(record)
            .iter()
            .filter_map(|tag| TagObject::value(ctx, record, tag))
            .collect::<Vec<_>>(),
    ))
}

/// One tag of a record whose model has `[tags]`: `name`, `url_path`, and
/// `items`, a query of the children with that tag. It prints as its name,
/// and `url` links to its page.
#[derive(Debug)]
pub(crate) struct TagObject {
    ctx: Arc<Ctx>,
    record: String,
    pub tag: String,
    field: String,
    pub url_path: String,
}

impl TagObject {
    pub fn value(ctx: &Arc<Ctx>, record: &Record, tag: &str) -> Option<TemplateValue> {
        let tags = ctx.db().model(record.model())?.tags.as_ref()?;
        Some(TemplateValue::from_object(Self {
            ctx: ctx.clone(),
            record: record.key().to_owned(),
            tag: tag.to_owned(),
            field: tags.field.clone(),
            url_path: ctx.db().tag_url_path(record, tag)?,
        }))
    }
}

impl Object for TagObject {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Plain
    }

    fn get_value(self: &Arc<Self>, key: &TemplateValue) -> Option<TemplateValue> {
        self.ctx.record(Dependency::Record(self.record.clone()));
        Some(match key.as_str()? {
            "name" => TemplateValue::from(self.tag.as_str()),
            "url_path" => TemplateValue::from(self.url_path.as_str()),
            "items" => QueryObject::value(
                &self.ctx,
                motabhai_core::Query::children(self.record.clone())
                    .filter(Filter::contains(self.field.clone(), self.tag.as_str())),
            ),
            _ => return None,
        })
    }

    fn render(self: &Arc<Self>, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.tag)
    }
}

/// `this.alternatives`: the record in each language of the site, in the
/// order of the config, leaving out languages it is hidden in.
pub(crate) fn alternatives(ctx: &Arc<Ctx>, record: &Record) -> TemplateValue {
    ctx.record(Dependency::Config);
    let db = ctx.db();
    let items: Vec<TemplateValue> = db
        .alternatives_of(record)
        .filter(|alt| {
            ctx.record(Dependency::Record(alt.key().to_owned()));
            !alt.is_hidden()
        })
        .map(|alt| {
            TemplateValue::from_object(AlternativeObject {
                ctx: ctx.clone(),
                key: alt.key().to_owned(),
                current: alt.key() == record.key(),
            })
        })
        .collect();
    TemplateValue::from(items)
}

/// One language of a record, for a language switcher: `alt` (the code),
/// `name`, `record`, `url_path` and `is_current`. `url` links to it.
#[derive(Debug)]
pub(crate) struct AlternativeObject {
    ctx: Arc<Ctx>,
    pub key: String,
    current: bool,
}

impl Object for AlternativeObject {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Plain
    }

    fn get_value(self: &Arc<Self>, key: &TemplateValue) -> Option<TemplateValue> {
        let db = self.ctx.db();
        let record = db.by_key(&self.key)?;
        Some(match key.as_str()? {
            "alt" => TemplateValue::from(record.alt()),
            "name" => {
                let name = db
                    .config()
                    .alternative(record.alt())
                    .map(|a| a.name.as_str());
                TemplateValue::from(name.unwrap_or(record.alt()))
            }
            "record" => RecordObject::value(&self.ctx, record),
            "url_path" => TemplateValue::from(record.url_path()),
            "is_current" => TemplateValue::from(self.current),
            _ => return None,
        })
    }

    fn render(self: &Arc<Self>, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.key)
    }
}
