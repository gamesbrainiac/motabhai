//! What the admin templates show, and rendering them.

use std::sync::LazyLock;

use minijinja::value::Serde;
use minijinja::{AutoEscape, Environment, Value as Context, context};
use motabhai_core::edit::{self, BlockInput, Changes, EditProblem, Input};
use motabhai_core::{Database, Field, FieldType, Models, Record, Value, record_key};
use serde::Serialize;

use super::{ADMIN_PATH, edit_url, query_value};
use crate::site::Site;

static TEMPLATES: LazyLock<Environment<'static>> = LazyLock::new(|| {
    let mut env = Environment::new();
    for (name, source) in [
        ("layout.html", include_str!("templates/layout.html")),
        ("fields.html", include_str!("templates/fields.html")),
        ("tree.html", include_str!("templates/tree.html")),
        ("edit.html", include_str!("templates/edit.html")),
        ("new.html", include_str!("templates/new.html")),
        ("choose.html", include_str!("templates/choose.html")),
        ("move.html", include_str!("templates/move.html")),
        ("delete.html", include_str!("templates/delete.html")),
        ("themes.html", include_str!("templates/themes.html")),
        ("slug.html", include_str!("templates/slug.html")),
        ("message.html", include_str!("templates/message.html")),
        ("broken.html", include_str!("templates/broken.html")),
    ] {
        env.add_template(name, source)
            .unwrap_or_else(|e| panic!("admin template {name}: {e:#}"));
    }
    env.add_filter("q", |text: &str| query_value(text));
    // Escapes what HTML needs, leaving `/` in URLs readable.
    env.set_formatter(|out, state, value| {
        if *state.auto_escape() == AutoEscape::Html
            && !value.is_safe()
            && let Some(text) = value.as_str()
        {
            return out.write_str(&escape(text)).map_err(minijinja::Error::from);
        }
        minijinja::escape_formatter(out, state, value)
    });
    env
});

pub(crate) fn render(name: &str, context: &Context) -> Result<String, minijinja::Error> {
    TEMPLATES.get_template(name)?.render(context)
}

pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

#[derive(Debug, Serialize)]
pub(crate) struct ProblemView {
    field: String,
    code: String,
    message: String,
}

pub(crate) fn problems(problems: &[EditProblem]) -> Vec<ProblemView> {
    problems
        .iter()
        .map(|p| ProblemView {
            field: p.field.clone(),
            code: p.code.clone(),
            message: p.message.clone(),
        })
        .collect()
}

/// A record as links and lists show it: its title, or its ID.
fn label(record: &Record) -> String {
    match record.get("title").as_deref().and_then(Value::as_str) {
        Some(title) if !title.trim().is_empty() => title.to_owned(),
        _ if record.is_root() => "Home".to_owned(),
        _ => record.id().to_owned(),
    }
}

/// A value as text in a form.
fn text(value: &Value) -> String {
    match value {
        Value::String(s) | Value::Markdown(s) | Value::Html(s) => s.clone(),
        Value::Integer(i) => i.to_string(),
        Value::Float(f) => f.to_string(),
        Value::Boolean(b) => b.to_string(),
        Value::Date(d) => d.to_string(),
        Value::DateTime(dt) => dt.to_string(),
        Value::List(items) => items.join("\n"),
        _ => String::new(),
    }
}

fn site_name(db: &Database) -> String {
    db.config().project.name.clone()
}

// The tree.

#[derive(Debug, Serialize)]
struct TreeNode {
    label: String,
    path: String,
    url: String,
    /// The page creating a child, when the record may have children.
    new_url: Option<String>,
    model: String,
    hidden: bool,
    languages: Vec<LanguageLink>,
    children: Vec<TreeNode>,
}

#[derive(Debug, Serialize)]
struct LanguageLink {
    code: String,
    name: String,
    url: String,
    exists: bool,
    current: bool,
}

fn languages(db: &Database, record: &Record) -> Vec<LanguageLink> {
    let config = db.config();
    if !config.is_multilingual() {
        return Vec::new();
    }
    let primary = &config.primary().code;
    config
        .alternatives
        .iter()
        .map(|alt| {
            let key = record_key(record.path(), &alt.code, primary);
            let exists = alt.primary || db.by_key(&key).is_some_and(|r| r.alt_source().is_some());
            LanguageLink {
                code: alt.code.clone(),
                name: alt.name.clone(),
                url: edit_url(&key),
                exists,
                current: alt.code == record.alt(),
            }
        })
        .collect()
}

fn node(db: &Database, record: &Record) -> TreeNode {
    TreeNode {
        label: label(record),
        path: record.path().to_owned(),
        url: edit_url(record.key()),
        new_url: db
            .model(record.model())
            .is_none_or(|m| m.children.enabled)
            .then(|| new_url(record.path())),
        model: record.model().to_owned(),
        hidden: record.is_hidden(),
        languages: languages(db, record),
        children: db.child_records(record).map(|c| node(db, c)).collect(),
    }
}

/// The admin page creating a record under `parent`.
fn new_url(parent: &str) -> String {
    format!("{ADMIN_PATH}new?parent={}", query_value(parent))
}

pub(crate) fn tree(site: &Site, db: &Database) -> Context {
    context! {
        site_name => site_name(db),
        view_url => site.base_path(),
        root => Context::from(Serde(node(db, db.root()))),
    }
}

// Themes.

/// The themes page: every installed theme, the one in use, and the site's
/// own templates and assets, which replace any theme's. `problem` is a
/// refused choice, as (code, message).
pub(crate) fn themes(
    site: &Site,
    project: &motabhai_core::Project,
    saved: bool,
    problem: Option<(&str, &str)>,
) -> Context {
    let problems: Vec<Context> = problem
        .into_iter()
        .map(|(code, message)| context! { code => code, message => message })
        .collect();
    context! {
        site_name => project.config().project.name.clone(),
        view_url => site.base_path(),
        themes => motabhai_core::installed_themes(project.root()),
        current => project.config().project.theme.clone(),
        saved => saved,
        own => motabhai_build::own_files(project),
        problems => problems,
    }
}

// Fields.

#[derive(Debug, Serialize, Default)]
struct FieldView {
    /// The input's name.
    name: String,
    label: String,
    description: Option<String>,
    ty: &'static str,
    required: bool,
    body: bool,
    value: String,
    values: Vec<String>,
    choices: Vec<String>,
    checked: bool,
    placeholder: String,
    problems: Vec<String>,
    blocks: Vec<BlockView>,
    kinds: Vec<KindView>,
}

#[derive(Debug, Serialize)]
struct BlockView {
    prefix: String,
    index: usize,
    kind: String,
    label: String,
    source: Option<usize>,
    first: bool,
    last: bool,
    fields: Vec<FieldView>,
}

#[derive(Debug, Serialize)]
struct KindView {
    id: String,
    label: String,
}

/// Builds the inputs of one field. `shown` is the value to show when the
/// input is empty: a default, or the primary language's value.
#[allow(clippy::too_many_arguments)]
fn field_view(
    field: &Field,
    name: String,
    values: &[String],
    blocks: Option<&[BlockInput]>,
    shown: Option<&Value>,
    required: bool,
    models: &Models,
    used: &mut Vec<String>,
    problems: &[EditProblem],
) -> FieldView {
    let own_problems: Vec<String> = problems
        .iter()
        .filter(|p| p.field == name)
        .map(|p| format!("{} ({})", p.message, p.code))
        .collect();
    used.push(name.clone());
    let checked = match values.first() {
        Some(_) => values.iter().any(|v| v == "true"),
        None => shown.is_some_and(Value::is_truthy),
    };
    let mut view = FieldView {
        label: field.label.clone(),
        description: field.description.clone(),
        ty: field.ty.name(),
        required,
        body: field.body,
        value: if field.ty == FieldType::Strings {
            values.join("\n")
        } else {
            values.first().cloned().unwrap_or_default()
        },
        values: values.to_vec(),
        choices: field.choices.clone(),
        checked,
        placeholder: shown.map_or_default(text),
        problems: own_problems,
        ..FieldView::default()
    };
    if field.ty == FieldType::Flow {
        let allowed: Vec<KindView> = models_for(field, models);
        let blocks = blocks.unwrap_or_default();
        view.blocks = blocks
            .iter()
            .enumerate()
            .map(|(i, block)| {
                let prefix = format!("{name}.{i}");
                let model = models.block(&block.kind);
                let fields = model.map_or_else(Vec::new, |m| {
                    m.fields
                        .iter()
                        .map(|f| {
                            let values = block.fields.get(&f.name).cloned().unwrap_or_default();
                            field_view(
                                f,
                                format!("{prefix}.{}", f.name),
                                &values,
                                None,
                                f.default.as_ref(),
                                f.required,
                                models,
                                used,
                                problems,
                            )
                        })
                        .collect()
                });
                used.push(format!("{prefix}._block"));
                BlockView {
                    prefix,
                    index: i,
                    kind: block.kind.clone(),
                    label: model.map_or_else(|| block.kind.clone(), |m| m.label.clone()),
                    source: block.source,
                    first: i == 0,
                    last: i + 1 == blocks.len(),
                    fields,
                }
            })
            .collect();
        view.kinds = allowed;
    }
    view.name = name;
    view
}

fn models_for(field: &Field, models: &Models) -> Vec<KindView> {
    let kinds: Vec<&motabhai_core::BlockModel> = if field.blocks.is_empty() {
        models.blocks().collect()
    } else {
        field
            .blocks
            .iter()
            .filter_map(|id| models.block(id))
            .collect()
    };
    kinds
        .into_iter()
        .map(|m| KindView {
            id: m.id.clone(),
            label: m.label.clone(),
        })
        .collect()
}

/// The inputs for every field of `model`, from `changes`.
fn field_views(
    db: &Database,
    model: &motabhai_core::Model,
    changes: &Changes,
    shown: &dyn Fn(&Field) -> Option<Value>,
    complete: bool,
    used: &mut Vec<String>,
    problems: &[EditProblem],
) -> Vec<FieldView> {
    model
        .fields
        .iter()
        .map(|field| {
            let (values, blocks) = match changes.fields.get(&field.name) {
                Some(Input::Values(values)) => (values.clone(), None),
                Some(Input::Blocks(blocks)) => (Vec::new(), Some(blocks.as_slice())),
                None => (Vec::new(), None),
            };
            field_view(
                field,
                field.name.clone(),
                &values,
                blocks,
                shown(field).as_ref(),
                complete && field.required,
                db.models(),
                used,
                problems,
            )
        })
        .collect()
}

#[derive(Debug, Serialize)]
struct SystemView {
    name: &'static str,
    label: &'static str,
    kind: &'static str,
    value: String,
    placeholder: String,
    problems: Vec<String>,
}

fn system_views(
    record: Option<&Record>,
    model: &motabhai_core::Model,
    changes: &Changes,
    used: &mut Vec<String>,
    problems: &[EditProblem],
) -> Vec<SystemView> {
    let is_root = record.is_some_and(Record::is_root);
    edit::EDITABLE_SYSTEM_FIELDS
        .iter()
        .filter(|name| !(is_root && matches!(**name, "_slug" | "_redirect_from")))
        .map(|&name| {
            let value = match changes.fields.get(name) {
                Some(Input::Values(values)) => values.join("\n"),
                _ => String::new(),
            };
            let (label, kind, placeholder) = match name {
                "_slug" => ("URL slug", "text", record.map(|r| r.slug().to_owned())),
                "_template" => ("Template", "text", Some(model.template.clone())),
                "_hidden" => ("Hidden", "tristate", None),
                "_discoverable" => ("Listed in queries", "tristate", None),
                _ => ("Redirect from", "lines", Some("/old-url/".to_owned())),
            };
            used.push(name.to_owned());
            SystemView {
                name,
                label,
                kind,
                value,
                placeholder: placeholder.unwrap_or_default(),
                problems: problems
                    .iter()
                    .filter(|p| p.field == name)
                    .map(|p| format!("{} ({})", p.message, p.code))
                    .collect(),
            }
        })
        .collect()
}

/// The problems no input shows.
fn other_problems(problems: &[EditProblem], used: &[String]) -> Vec<ProblemView> {
    let rest: Vec<EditProblem> = problems
        .iter()
        .filter(|p| !used.contains(&p.field))
        .cloned()
        .collect();
    self::problems(&rest)
}

#[derive(Debug, Serialize)]
struct Crumb {
    label: String,
    url: String,
}

fn breadcrumbs(db: &Database, record: &Record) -> Vec<Crumb> {
    let mut crumbs = Vec::new();
    let mut current = db.parent(record);
    while let Some(r) = current {
        crumbs.push(Crumb {
            label: label(r),
            url: edit_url(r.key()),
        });
        current = db.parent(r);
    }
    crumbs.reverse();
    crumbs
}

// Pages.

pub(crate) fn edit(
    site: &Site,
    db: &Database,
    key: &str,
    changes: &Changes,
    problems: &[EditProblem],
    saved: bool,
) -> Context {
    let Some(record) = db.by_key(key) else {
        return context! {};
    };
    let Some(model) = db.model(record.model()) else {
        return context! {};
    };
    let primary = record.alt() == db.config().primary().code;
    let primary_record = db.get(record.path());
    let shown = |field: &Field| -> Option<Value> {
        if primary {
            field.default.clone()
        } else {
            primary_record
                .and_then(|p| p.get(&field.name))
                .map(std::borrow::Cow::into_owned)
        }
    };
    let mut used = Vec::new();
    let fields = field_views(db, model, changes, &shown, primary, &mut used, problems);
    let system = system_views(Some(record), model, changes, &mut used, problems);
    used.push("file".to_owned());
    let attachment_problems: Vec<ProblemView> = self::problems(
        &problems
            .iter()
            .filter(|p| p.field == "file" || p.field == "name")
            .cloned()
            .collect::<Vec<_>>(),
    );
    used.push("name".to_owned());
    let base = site.base_path();
    let preview = (!record.is_hidden())
        .then(|| format!("{}{}", base.trim_end_matches('/'), record.url_path()));
    let language = db
        .config()
        .alternative(record.alt())
        .map_or_default(|a| a.name.clone());
    let attachments: Vec<Context> = record
        .attachments()
        .iter()
        .map(|a| {
            context! {
                name => a.id.as_str(),
                url => format!("{}{}", base.trim_end_matches('/'), a.url_path),
            }
        })
        .collect();
    context! {
        site_name => site_name(db),
        view_url => base,
        title => label(record),
        key => key,
        path => record.path(),
        model => model.label.as_str(),
        is_root => record.is_root(),
        translation => !primary,
        language => language,
        has_translation => record.alt_source().is_some(),
        hidden => record.is_hidden(),
        preview => preview,
        breadcrumbs => Context::from(Serde(breadcrumbs(db, record))),
        languages => Context::from(Serde(languages(db, record))),
        fields => Context::from(Serde(fields)),
        system => Context::from(Serde(system)),
        attachments => attachments,
        attachments_enabled => model.attachments.enabled,
        attachment_problems => Context::from(Serde(attachment_problems)),
        children_enabled => model.children.enabled,
        problems => Context::from(Serde(other_problems(problems, &used))),
        saved => saved,
        action => edit_url(key),
        upload => format!("{ADMIN_PATH}attachments?key={}", query_value(key)),
        remove => format!("{ADMIN_PATH}attachments/delete?key={}", query_value(key)),
        new => new_url(record.path()),
        move_url => format!("{ADMIN_PATH}move?key={}", query_value(record.path())),
        delete => format!("{ADMIN_PATH}delete?key={}", query_value(key)),
    }
}

pub(crate) fn new(
    db: &Database,
    parent_key: &str,
    model_id: Option<&str>,
    id: &str,
    changes: &Changes,
    problems: &[EditProblem],
) -> Option<Context> {
    let parent = db.by_key(parent_key)?;
    let (models, default) = edit::child_models(db, parent);
    let chosen = model_id.or(default)?;
    let model = db.model(chosen)?;
    let shown = |field: &Field| field.default.clone();
    let mut used = vec!["_id".to_owned(), "_model".to_owned()];
    let fields = field_views(db, model, changes, &shown, true, &mut used, problems);
    let id_problems: Vec<String> = problems
        .iter()
        .filter(|p| p.field == "_id")
        .map(|p| format!("{} ({})", p.message, p.code))
        .collect();
    let title = changes.text("title").unwrap_or_default();
    let model_list: Vec<Context> = models
        .iter()
        .map(|m| context! { id => m.id.as_str(), label => m.label.as_str(), selected => m.id == chosen })
        .collect();
    let mut crumbs = breadcrumbs(db, parent);
    crumbs.push(Crumb {
        label: label(parent),
        url: edit_url(parent.key()),
    });
    Some(context! {
        site_name => site_name(db),
        parent => context! {
            key => parent.key(),
            label => label(parent),
            url => edit_url(parent.key()),
        },
        breadcrumbs => Context::from(Serde(crumbs)),
        models => model_list,
        model => model.id.as_str(),
        model_label => model.label.as_str(),
        has_title => model.field("title").is_some(),
        id => id,
        suggestion => motabhai_core::slugify(title),
        id_problems => id_problems,
        fields => Context::from(Serde(fields)),
        problems => Context::from(Serde(other_problems(problems, &used))),
        action => format!(
            "{ADMIN_PATH}new?parent={}&model={}",
            query_value(parent.key()),
            query_value(&model.id)
        ),
        choose => format!("{ADMIN_PATH}new"),
    })
}

/// The page choosing where a new record goes: a shortcut for each record
/// whose model names its children's model, and every record that may have
/// children as a parent.
pub(crate) fn choose(db: &Database) -> Context {
    let targets = edit::creation_targets(db);
    let shortcuts: Vec<Context> = targets
        .iter()
        .filter(|t| t.named)
        .filter_map(|t| {
            let model = t.model?;
            Some(context! {
                url => new_url(t.parent.path()),
                model => model.label.as_str(),
                parent => label(t.parent),
                path => t.parent.path(),
            })
        })
        .collect();
    let parents: Vec<Context> = targets
        .iter()
        .map(|t| {
            context! {
                key => t.parent.key(),
                label => format!("{} ({})", label(t.parent), t.parent.path()),
                selected => t.parent.path() == "/",
            }
        })
        .collect();
    context! {
        site_name => site_name(db),
        shortcuts => shortcuts,
        parents => parents,
        action => format!("{ADMIN_PATH}new"),
    }
}

pub(crate) fn moving(
    db: &Database,
    key: &str,
    parent: Option<&str>,
    id: Option<&str>,
    problems: &[EditProblem],
) -> Option<Context> {
    let record = db.by_key(key)?;
    let current_parent = db.parent(record).map(|p| p.key().to_owned());
    let chosen = parent.map(str::to_owned).or(current_parent);
    let inside = format!("{}/", record.path());
    let primary = &db.config().primary().code;
    let parents: Vec<Context> = db
        .records()
        .filter(|r| r.alt() == primary)
        .filter(|r| r.path() != record.path() && !r.path().starts_with(&inside))
        .map(|r| {
            context! {
                key => r.key(),
                label => format!("{} ({})", label(r), r.path()),
                selected => chosen.as_deref() == Some(r.key()),
            }
        })
        .collect();
    Some(context! {
        site_name => site_name(db),
        title => label(record),
        key => key,
        path => record.path(),
        is_root => record.is_root(),
        breadcrumbs => Context::from(Serde(breadcrumbs(db, record))),
        back => edit_url(key),
        parents => parents,
        id => id.unwrap_or(record.id()),
        problems => Context::from(Serde(self::problems(problems))),
        action => format!("{ADMIN_PATH}move?key={}", query_value(key)),
    })
}

pub(crate) fn deleting(db: &Database, key: &str, problems: &[EditProblem]) -> Option<Context> {
    let record = db.by_key(key)?;
    let primary = record.alt() == db.config().primary().code;
    let mut descendants = 0;
    let mut stack: Vec<&Record> = db.child_records(record).collect();
    while let Some(r) = stack.pop() {
        descendants += 1;
        stack.extend(db.child_records(r));
    }
    let language = db
        .config()
        .alternative(record.alt())
        .map_or_default(|a| a.name.clone());
    Some(context! {
        site_name => site_name(db),
        title => label(record),
        key => key,
        path => record.path(),
        is_root => record.is_root(),
        translation => !primary,
        language => language,
        descendants => descendants,
        attachments => record.attachments().len(),
        breadcrumbs => Context::from(Serde(breadcrumbs(db, record))),
        back => edit_url(key),
        problems => Context::from(Serde(self::problems(problems))),
        action => format!("{ADMIN_PATH}delete?key={}", query_value(key)),
    })
}
