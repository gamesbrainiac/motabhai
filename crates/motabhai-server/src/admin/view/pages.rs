//! The pages acting on one record: edit, new, choose (where a new record
//! goes), move and delete.

use minijinja::value::Serde;
use minijinja::{Value as Context, context};
use motabhai_core::edit::{self, Changes, EditProblem};
use motabhai_core::{Database, Field, Record, Value};

use super::fields::{
    FieldView, WritingSplit, field_views, other_problems, split_writing, system_views,
};
use super::shell::{Section, shell};
use super::{
    ADMIN_PATH, Crumb, ProblemView, breadcrumbs, edit_url, label, languages, new_url, query_value,
};
use crate::site::Site;

/// A fingerprint of the bytes of a record's own content file, so a browser
/// can tell whether the file changed since it kept a draft. A file that does
/// not exist (a translation not yet written) or cannot be read counts as
/// empty. See [`fingerprint`](motabhai_core::notebook::fingerprint).
fn revision(file: &std::path::Path) -> String {
    motabhai_core::notebook::fingerprint(&std::fs::read(file).unwrap_or_default())
}

/// The edit page of `key` showing `changes` and `problems`. `saved` says
/// the page follows a successful save; `refused` that it answers a refused
/// save of this form, so the browser keeps the shown values as unsaved
/// (`data-refused`). Other refusals shown on the page (an attachment upload
/// or deletion) are not a refused save: the form shows the file.
pub(crate) fn edit(
    site: &Site,
    db: &Database,
    key: &str,
    changes: &Changes,
    problems: &[EditProblem],
    saved: bool,
    refused: bool,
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
    let base = site.base_path();
    let preview = (!record.is_hidden())
        .then(|| format!("{}{}", base.trim_end_matches('/'), record.url_path()));
    let fields = field_views(
        db,
        model,
        changes,
        &shown,
        primary,
        preview.as_deref(),
        &mut used,
        problems,
    );
    let split = split_writing(fields);
    // A notebook record's body is its cells.
    let cells = super::cells::of_record(
        db,
        record,
        model,
        key,
        changes,
        preview.as_deref(),
        &mut used,
        problems,
    );
    let cells = cells.map(|cells| cells.with_run(site, db, key));
    let system = system_views(Some(record), model, changes, &mut used, problems);
    used.push("file".to_owned());
    let attachment_problems: Vec<ProblemView> = super::problems(
        &problems
            .iter()
            .filter(|p| p.field == "file" || p.field == "name")
            .cloned()
            .collect::<Vec<_>>(),
    );
    used.push("name".to_owned());
    let language = db
        .config()
        .alternative(record.alt())
        .map_or_default(|a| a.name.clone());
    let attachments = Context::from(Serde(super::of_record(site, db, record)));
    let (writing, fields, doc) = layout(split, cells.is_some());
    let notebook = cells.is_some();
    let cells = cells.unwrap_or_default();
    context! {
        writing => writing,
        doc => doc,
        shell => shell(site, Some(db), Section::Pages, Some(record.path())),
        toast => saved.then_some("Saved."),
        title => label(record),
        key => key,
        path => record.path(),
        alt => record.alt(),
        revision => revision(&edit::record_file(db, record)),
        refused => refused,
        model => model.label.as_str(),
        is_root => record.is_root(),
        translation => !primary,
        language => language,
        has_translation => record.alt_source().is_some(),
        hidden => record.is_hidden(),
        preview => preview,
        preview_action => crate::admin::preview::preview_url(key),
        breadcrumbs => Context::from(Serde(breadcrumbs(db, record))),
        languages => Context::from(Serde(languages(db, record))),
        fields => fields,
        notebook => notebook,
        cells => Context::from(Serde(cells)),
        system => Context::from(Serde(system)),
        attachments => attachments,
        attachments_enabled => model.attachments.enabled,
        attachment_problems => Context::from(Serde(attachment_problems)),
        children_enabled => model.children.enabled,
        problems => Context::from(Serde(other_problems(problems, &used))),
        action => edit_url(key),
        upload => format!("{ADMIN_PATH}attachments?key={}", query_value(key)),
        remove => format!("{ADMIN_PATH}attachments/delete?key={}", query_value(key)),
        new => new_url(record.path()),
        move_url => format!("{ADMIN_PATH}move?key={}", query_value(record.path())),
        delete => format!("{ADMIN_PATH}delete?key={}", query_value(key)),
    }
}

#[allow(clippy::too_many_arguments)] // The form's state: where, what, and how it was left.
/// The edit form's layout: whether it is the writing layout, the fields
/// of the plain form, and the parts of the writing layout. A notebook
/// record's body field is not shown either way: its cells are.
fn layout(split: Result<WritingSplit, Vec<FieldView>>, notebook: bool) -> (bool, Context, Context) {
    match split {
        Ok(w) => {
            let open = w.properties.iter().any(FieldView::has_problems);
            let count = w.properties.len();
            let doc = context! {
                title => Context::from(Serde(w.title)),
                properties => Context::from(Serde(w.properties)),
                properties_count => count,
                properties_open => open,
                body => Context::from(Serde(w.body)),
                rest => Context::from(Serde(w.rest)),
            };
            (true, Context::from(Serde(Vec::<FieldView>::new())), doc)
        }
        Err(mut all) => {
            if notebook {
                all.retain(|f| !f.is_body());
            }
            (false, Context::from(Serde(all)), context! {})
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn new(
    site: &Site,
    db: &Database,
    parent_key: &str,
    model_id: Option<&str>,
    id: &str,
    changes: &Changes,
    problems: &[EditProblem],
    format: Option<motabhai_core::Format>,
) -> Option<Context> {
    let parent = db.by_key(parent_key)?;
    let (models, default) = edit::child_models(db, parent);
    let chosen = model_id.or(default)?;
    let model = db.model(chosen)?;
    let shown = |field: &Field| field.default.clone();
    let mut used = vec!["_id".to_owned(), "_model".to_owned()];
    // The Format control is offered when the model allows both formats; the
    // chosen one is the requested one if allowed, else the model's first.
    let first = model
        .formats
        .first()
        .copied()
        .unwrap_or(motabhai_core::Format::Markdown);
    let chosen_format = format
        .filter(|f| model.formats.contains(f))
        .unwrap_or(first);
    let formats: Vec<Context> = if model.formats.len() > 1 {
        model
            .formats
            .iter()
            .map(|f| context! { value => f.name(), label => format_label(*f), checked => *f == chosen_format })
            .collect()
    } else {
        Vec::new()
    };
    let mut fields = field_views(db, model, changes, &shown, true, None, &mut used, problems);
    // A notebook's body is its cells, which the New page does not edit:
    // text typed into a body field would go nowhere.
    if chosen_format == motabhai_core::Format::Notebook {
        fields.retain(|f| !f.is_body());
    }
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
        shell => shell(site, Some(db), Section::New, Some(parent.path())),
        parent => context! {
            key => parent.key(),
            label => label(parent),
            url => edit_url(parent.key()),
        },
        breadcrumbs => Context::from(Serde(crumbs)),
        models => model_list,
        model => model.id.as_str(),
        model_label => model.label.as_str(),
        formats => formats,
        notebook => chosen_format == motabhai_core::Format::Notebook,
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

fn format_label(format: motabhai_core::Format) -> &'static str {
    match format {
        motabhai_core::Format::Markdown => "Markdown",
        motabhai_core::Format::Notebook => "Notebook",
    }
}

/// The page choosing where a new record goes: a shortcut for each record
/// whose model names its children's model, and every record that may have
/// children as a parent.
pub(crate) fn choose(site: &Site, db: &Database) -> Context {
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
        shell => shell(site, Some(db), Section::New, None),
        shortcuts => shortcuts,
        parents => parents,
        action => format!("{ADMIN_PATH}new"),
    }
}

pub(crate) fn moving(
    site: &Site,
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
        shell => shell(site, Some(db), Section::Pages, Some(record.path())),
        title => label(record),
        key => key,
        path => record.path(),
        is_root => record.is_root(),
        breadcrumbs => Context::from(Serde(breadcrumbs(db, record))),
        back => edit_url(key),
        parents => parents,
        id => id.unwrap_or(record.id()),
        problems => Context::from(Serde(super::problems(problems))),
        action => format!("{ADMIN_PATH}move?key={}", query_value(key)),
    })
}

pub(crate) fn deleting(
    site: &Site,
    db: &Database,
    key: &str,
    problems: &[EditProblem],
) -> Option<Context> {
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
        shell => shell(site, Some(db), Section::Pages, Some(record.path())),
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
        problems => Context::from(Serde(super::problems(problems))),
        action => format!("{ADMIN_PATH}delete?key={}", query_value(key)),
    })
}
