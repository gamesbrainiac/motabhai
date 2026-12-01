//! Steps for the slash menu, the empty-editor hint and typing shortcuts in the
//! Markdown editor: `features/browser/slash_menu.feature`. Shared helpers live
//! in `browser.rs`, and steps about the editor in general (the cursor, what
//! an editor shows) in `browser_editor.rs`.
//!
//! The steps rely on the standard DOM of the editor's own extensions, so the
//! editor needs no special hooks for them:
//!
//! - The slash menu is `@codemirror/autocomplete`'s tooltip,
//!   `.cm-tooltip.cm-tooltip-autocomplete`, holding a `ul[role=listbox]` of
//!   `li[role=option]` items. An item's name is the text of its
//!   `.cm-completionLabel` (a detail may follow in another span). The
//!   highlighted item has `aria-selected="true"`, and the editor's
//!   `.cm-content` has `aria-activedescendant` set to that item's `id`.
//! - The hint is `placeholder()`'s `.cm-placeholder` inside `.cm-content`.
//! - The selection is read from the editor view, reached through the
//!   `cmTile` back-reference that @codemirror/view 6.44 keeps on `.cm-content`
//!   (`.cm-content.cmTile.view`), falling back to the page's own selection.

use std::time::{Duration, Instant};

use cucumber::{then, when};

use super::browser::{Browser, PATIENCE, browser, editor_of, js, middle, wait_for};
use crate::SiteWorld;

/// How long a negative check keeps looking to be sure nothing appears.
const QUIET: Duration = Duration::from_millis(600);

/// Script evaluating to the open slash menu's tooltip, or null.
const MENU: &str = "document.querySelector('.cm-tooltip.cm-tooltip-autocomplete')";

/// Script evaluating to a function giving the visible name of an option.
const LABEL: &str = "((option) => {
  const label = option.querySelector('.cm-completionLabel') || option;
  return (label.textContent || '').replace(/\\s+/g, ' ').trim();
})";

/// Script finding the option of the open menu named `name`, or null.
fn option_named(name: &str) -> String {
    format!(
        "(() => {{
          const menu = {MENU};
          if (!menu) return null;
          const label = {LABEL};
          return [...menu.querySelectorAll('li[role=option]')]
            .find((o) => label(o) === {name}) || null;
        }})()",
        name = js(name)
    )
}

/// Whether the script `find` evaluates to something.
fn found(browser: &Browser, find: &str) -> bool {
    browser
        .try_eval(&format!("!!({find})"))
        .is_some_and(|v| v == true)
}

/// Checks that `check` holds now and keeps holding for [`QUIET`], for things
/// that must not happen, which cannot be waited for.
pub(super) fn stays(what: &str, mut check: impl FnMut() -> bool) {
    let start = Instant::now();
    loop {
        assert!(check(), "{what}");
        if start.elapsed() >= QUIET {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Runs `script`, which gives text, until it gives `expected`, failing with
/// `describe` of the last text after [`PATIENCE`].
fn soon_text(browser: &Browser, script: &str, expected: &str, describe: impl Fn(&str) -> String) {
    let mut last = String::new();
    let start = Instant::now();
    loop {
        if let Some(text) = browser
            .try_eval(script)
            .and_then(|v| v.as_str().map(str::to_owned))
        {
            last = text;
        }
        if last == expected {
            return;
        }
        assert!(start.elapsed() < PATIENCE, "{}", describe(&last));
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The names of the open menu's options, for failure messages.
fn menu_names(browser: &Browser) -> String {
    browser
        .try_eval(&format!(
            "(() => {{
              const menu = {MENU};
              if (!menu) return 'no menu is open';
              const label = {LABEL};
              return 'the menu shows ' + JSON.stringify(
                [...menu.querySelectorAll('li[role=option]')].map(label));
            }})()"
        ))
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// The slash menu is open, once the editor has had time to open it.
#[then("the slash menu is open")]
fn menu_open(world: &mut SiteWorld) {
    let browser = browser(world);
    wait_for("the slash menu to open", || found(browser, MENU));
}

/// No slash menu is open, and none opens a moment later.
#[then("no slash menu is open")]
fn no_menu(world: &mut SiteWorld) {
    let browser = browser(world);
    browser.settle();
    stays("a slash menu is open", || !found(browser, MENU));
}

/// The open menu has an item named `name`.
#[then(expr = "the slash menu shows {string}")]
fn menu_shows(world: &mut SiteWorld, name: String) {
    let browser = browser(world);
    let find = option_named(&name);
    let start = Instant::now();
    while !found(browser, &find) {
        assert!(
            start.elapsed() < PATIENCE,
            "the slash menu does not show {name:?}: {}",
            menu_names(browser)
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The open menu has no item named `name`. The menu must be open, or the
/// check would pass for the wrong reason, and the item must not turn up
/// a moment later either.
#[then(expr = "the slash menu does not show {string}")]
fn menu_lacks(world: &mut SiteWorld, name: String) {
    let browser = browser(world);
    wait_for("the slash menu to open", || found(browser, MENU));
    let find = option_named(&name);
    stays(&format!("the slash menu shows {name:?}"), || {
        !found(browser, &find)
    });
}

/// Clicks the item named `name` in the open menu, as a person would.
#[when(expr = "I choose {string} in the slash menu")]
fn choose_in_menu(world: &mut SiteWorld, name: String) {
    let browser = browser(world);
    wait_for("the slash menu to open", || found(browser, MENU));
    let point = middle(
        browser,
        &option_named(&name),
        &format!("the slash menu item {name:?} ({})", menu_names(browser)),
    );
    browser
        .tab
        .click_point(point)
        .unwrap_or_else(|e| panic!("could not click {name:?} in the slash menu: {e:#}"));
}

/// The highlighted item of the open menu is `name`.
#[then(expr = "the slash menu highlights {string}")]
fn menu_highlights(world: &mut SiteWorld, name: String) {
    let script = format!(
        "(() => {{
          const menu = {MENU};
          const label = {LABEL};
          const on = menu && menu.querySelector('li[role=option][aria-selected=true]');
          return on ? label(on) : '';
        }})()"
    );
    soon_text(browser(world), &script, &name, |last| {
        format!("the slash menu highlights {last:?}, not {name:?}")
    });
}

/// The menu is a listbox of options, which is how assistive technology
/// finds it.
#[then("the slash menu is a listbox")]
fn menu_is_listbox(world: &mut SiteWorld) {
    let browser = browser(world);
    let find = format!(
        "(() => {{ const m = {MENU};
          return m && m.querySelector('[role=listbox] [role=option]'); }})()"
    );
    wait_for("the slash menu to be a listbox of options", || {
        found(browser, &find)
    });
}

/// The editor points at the highlighted option with `aria-activedescendant`
/// and that option is `name`.
#[then(expr = "the slash menu announces {string} as the highlighted option")]
fn menu_announces(world: &mut SiteWorld, name: String) {
    let script = format!(
        "(() => {{
          const label = {LABEL};
          const content = document.querySelector('.cm-content[aria-activedescendant]');
          if (!content) return 'no editor has aria-activedescendant';
          const id = content.getAttribute('aria-activedescendant');
          const option = document.getElementById(id);
          if (!option) return 'aria-activedescendant ' + id + ' points at nothing';
          if (option.getAttribute('role') !== 'option') return 'it points at a ' + option.tagName;
          if (option.getAttribute('aria-selected') !== 'true') return 'it points at an unselected option';
          return label(option);
        }})()"
    );
    soon_text(browser(world), &script, &name, |last| {
        format!("the editor announces {last:?}, not {name:?}")
    });
}

/// The text selected in the editor `name` is `text` (empty for a plain
/// cursor).
#[then(expr = "the selected text of {string} is {string}")]
fn selected_text(world: &mut SiteWorld, name: String, text: String) {
    let script = format!(
        "(() => {{
          const editor = {editor};
          if (!editor) return 'no editor';
          const content = editor.querySelector('.cm-content');
          const view = content && content.cmTile && content.cmTile.view;
          if (view) {{
            const r = view.state.selection.main;
            return view.state.sliceDoc(r.from, r.to);
          }}
          return String(window.getSelection());
        }})()",
        editor = editor_of(&name)
    );
    soon_text(browser(world), &script, &text, |last| {
        format!("the selected text of {name:?} is {last:?}, not {text:?}")
    });
}

/// Script evaluating to the text of the hint of the editor `name`, `''` when
/// it has none, or `'no editor'`.
fn hint_of(name: &str) -> String {
    format!(
        "(() => {{
          const editor = {editor};
          if (!editor) return 'no editor';
          const hint = editor.querySelector('.cm-content .cm-placeholder');
          return hint ? hint.textContent.trim() : '';
        }})()",
        editor = editor_of(name)
    )
}

/// The empty editor `name` shows the hint `text`.
#[then(expr = "the editor {string} shows the hint {string}")]
fn shows_hint(world: &mut SiteWorld, name: String, text: String) {
    soon_text(browser(world), &hint_of(&name), &text, |last| {
        format!("the editor {name:?} shows the hint {last:?}, not {text:?}")
    });
}

/// The editor `name` shows no hint, and none comes back a moment later.
#[then(expr = "the editor {string} shows no hint")]
fn shows_no_hint(world: &mut SiteWorld, name: String) {
    let browser = browser(world);
    let script = hint_of(&name);
    wait_for(&format!("the editor {name:?} to be there"), || {
        browser.try_eval(&script).is_some_and(|v| v != "no editor")
    });
    stays(&format!("the editor {name:?} shows a hint"), || {
        browser.try_eval(&script).is_some_and(|v| v == "")
    });
}
