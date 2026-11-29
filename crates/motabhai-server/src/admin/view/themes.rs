//! The themes page.

use minijinja::{Value as Context, context};

use crate::site::Site;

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
