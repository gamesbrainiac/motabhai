//! The databag screens: the list, the editor and the delete confirmation.

use minijinja::{Value as Context, context};
use motabhai_core::databags::{self, Problem};

use super::shell::{Section, shell};
use crate::site::Site;

fn problems(problem: Option<&Problem>) -> Vec<Context> {
    problem
        .into_iter()
        .map(|p| context! { code => p.code, message => p.message.clone() })
        .collect()
}

/// The list of databags. `problem` is a refused new name, and `typed` what
/// was typed for it.
pub(crate) fn databags(
    site: &Site,
    project: &motabhai_core::Project,
    db: Option<&motabhai_core::Database>,
    toast: Option<String>,
    problem: Option<&Problem>,
    typed: &str,
) -> Context {
    let bags: Vec<Context> = databags::list(project.root())
        .into_iter()
        .map(|bag| {
            context! {
                name => bag.name.clone(),
                keys => bag.keys,
                error => bag.error,
                edit => format!("/admin/databags/edit?name={}", super::query_value(&bag.name)),
                delete => format!("/admin/databags/delete?name={}", super::query_value(&bag.name)),
            }
        })
        .collect();
    context! {
        shell => shell(site, db, Section::Databags, None),
        toast => toast,
        bags => bags,
        problems => problems(problem),
        typed => typed,
    }
}

/// The editor of the databag `name` holding `text`. `problem` is why `text`
/// was refused, which the editor marks on its line.
pub(crate) fn databag_edit(
    site: &Site,
    project: &motabhai_core::Project,
    db: Option<&motabhai_core::Database>,
    name: &str,
    text: &str,
    toast: Option<String>,
    problem: Option<&Problem>,
) -> Context {
    let _ = project;
    let q = super::query_value(name);
    context! {
        shell => shell(site, db, Section::Databags, None),
        toast => toast,
        name => name,
        text => text,
        action => format!("/admin/databags/edit?name={q}"),
        delete => format!("/admin/databags/delete?name={q}"),
        problems => problems(problem),
        error_line => problem.and_then(|p| p.line),
        error_column => problem.and_then(|p| p.column),
        error_source => problem.and_then(|p| p.source_line.clone()),
        error_at => problem.map(ToString::to_string),
    }
}

/// The confirmation before deleting `name`, naming the `users` that call it.
pub(crate) fn databag_delete(
    site: &Site,
    db: Option<&motabhai_core::Database>,
    name: &str,
    users: &[String],
    problem: Option<&Problem>,
) -> Context {
    let q = super::query_value(name);
    context! {
        shell => shell(site, db, Section::Databags, None),
        name => name,
        users => users.to_vec(),
        action => format!("/admin/databags/delete?name={q}"),
        back => format!("/admin/databags/edit?name={q}"),
        problems => problems(problem),
    }
}
