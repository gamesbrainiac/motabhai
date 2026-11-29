//! The inputs of the edit and new forms: one per field of the model, the
//! blocks of flow fields, and the system fields under "Page settings".

use motabhai_core::edit::{self, BlockInput, Changes, EditProblem, Input};
use motabhai_core::{Database, Field, FieldType, Models, Record, Value};
use serde::Serialize;

use super::{ProblemView, problems as problem_views, text};

#[derive(Debug, Serialize, Default)]
pub(super) struct FieldView {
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
pub(super) fn field_views(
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
pub(super) struct SystemView {
    name: &'static str,
    label: &'static str,
    kind: &'static str,
    value: String,
    placeholder: String,
    problems: Vec<String>,
}

pub(super) fn system_views(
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
pub(super) fn other_problems(problems: &[EditProblem], used: &[String]) -> Vec<ProblemView> {
    let rest: Vec<EditProblem> = problems
        .iter()
        .filter(|p| !used.contains(&p.field))
        .cloned()
        .collect();
    problem_views(&rest)
}
