//! Browser steps for `features/browser/writing_layout.feature`.
//!
//! Shared helpers (the page, evaluating scripts, finding fields and
//! editors by label, typing and pressing keys, polling with `wait_for`)
//! live in `browser.rs`.

use cucumber::{then, when};

use super::browser::{PATIENCE, browser, editor_of, js, labelled, press_keys, wait_for};
use crate::SiteWorld;

// The admin page scrolls as a document: the shell only has a
// `min-height: 100vh` grid, and the sidebar and top bar are `sticky`, so
// the scroller is `document.scrollingElement` (the root element), not an
// inner container. The steps below use it throughout.

/// Script evaluating to `true` while the page's scrolling element is
/// taller than the window.
const PAGE_TALLER: &str = "(() => { const s = document.scrollingElement;
  return s.scrollHeight > window.innerHeight + 1; })()";

/// Script evaluating to the code editor of the field labelled `name`, or
/// null.
fn editor(name: &str) -> String {
    editor_of(name)
}

/// Polls `script`, which evaluates to a boolean, until it is true.
fn wait_true(browser: &super::browser::Browser, what: &str, script: &str) {
    wait_for(what, || browser.try_eval(script).is_some_and(|v| v == true));
}

/// Fails the scenario unless `script` (evaluating to a boolean) is true
/// soon, saying `what` is the case and the page's `detail` when it is not.
fn expect_soon(browser: &super::browser::Browser, what: &str, script: &str, detail: &str) {
    let start = std::time::Instant::now();
    loop {
        if browser.try_eval(script).is_some_and(|v| v == true) {
            return;
        }
        assert!(
            start.elapsed() < PATIENCE,
            "expected {what}, but {}",
            browser.eval_str(detail)
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// The code editor labelled `name` holds the keyboard focus: the focused
/// element is inside its `.code-editor`.
#[then(expr = "the focus is in the editor {string}")]
fn focus_in_editor(world: &mut SiteWorld, name: String) {
    let b = browser(world);
    let inside = format!(
        "(() => {{ const e = {}; return !!e && e.contains(document.activeElement); }})()",
        editor(&name)
    );
    let detail = format!(
        "(() => {{ const a = document.activeElement; const e = {};
          return 'the focus is on ' + (a ? a.tagName + '.' + a.className : 'nothing')
            + (e ? '' : ' and there is no editor {name}'); }})()",
        editor(&name),
        name = name.replace('\'', "")
    );
    expect_soon(
        b,
        &format!("the focus in the editor {name:?}"),
        &inside,
        &detail,
    );
}

/// The text of the code editor labelled `name` (its `.cm-content`) holds
/// the keyboard focus, not one of its toolbar buttons.
#[then(expr = "the focus is in the text of the editor {string}")]
fn focus_in_editor_text(world: &mut SiteWorld, name: String) {
    let b = browser(world);
    let script = format!(
        "(() => {{ const e = {}; const c = e && e.querySelector('.cm-content');
          return !!c && c.contains(document.activeElement); }})()",
        editor(&name)
    );
    let detail = "(() => { const a = document.activeElement;
      return 'the focus is on ' + (a ? a.tagName + '.' + a.className + ' '
        + JSON.stringify((a.getAttribute('aria-label') || '').slice(0, 40)) : 'nothing'); })()";
    expect_soon(
        b,
        &format!("the focus in the text of the editor {name:?}"),
        &script,
        detail,
    );
}

/// Presses Tab, at most `limit` times, until the focus is in the text of
/// the editor labelled `name`. Fails if it is not there after that many.
#[when(
    expr = "I press {string} up to {int} times until the focus is in the text of the editor {string}"
)]
fn tab_to_editor_text(world: &mut SiteWorld, keys: String, limit: u32, name: String) {
    let b = browser(world);
    let script = format!(
        "(() => {{ const e = {}; const c = e && e.querySelector('.cm-content');
          return !!c && c.contains(document.activeElement); }})()",
        editor(&name)
    );
    for _ in 0..limit {
        press_keys(b, &keys);
        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_millis(150) {
            if b.try_eval(&script).is_some_and(|v| v == true) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        if b.try_eval(&script).is_some_and(|v| v == true) {
            return;
        }
    }
    panic!("the focus is not in the text of the editor {name:?} after {limit} presses of {keys:?}");
}

/// The browser stays at `path` (path and query) for 600 ms: it neither
/// navigates nor reloads in that time, as a saving form would.
#[then(expr = "the browser stays at {string}")]
fn browser_stays_at(world: &mut SiteWorld, path: String) {
    let b = browser(world);
    let start = std::time::Instant::now();
    loop {
        let at = b.try_eval("location.pathname + location.search");
        assert!(
            at.as_ref().and_then(|v| v.as_str()) == Some(path.as_str()),
            "expected the browser to stay at {path:?}, but it is at {at:?}"
        );
        if start.elapsed() >= std::time::Duration::from_millis(600) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// The input (or textarea) labelled `name` holds the keyboard focus.
#[then(expr = "the focus is in the input {string}")]
fn focus_in_input(world: &mut SiteWorld, name: String) {
    let b = browser(world);
    let is = format!(
        "(() => {{ const e = {}; return !!e && e === document.activeElement; }})()",
        labelled(&name)
    );
    let detail = "(() => { const a = document.activeElement;
      return 'the focus is on ' + (a ? a.tagName + '.' + a.className : 'nothing'); })()";
    expect_soon(b, &format!("the focus in the input {name:?}"), &is, detail);
}

/// The focused element is named `name`, soon (for the Tab order). Its
/// accessible name is, in turn: its `aria-label`, the text of its label,
/// or, for a `<summary>`, its text without a count badge (`.count`). It
/// matches when that name equals or starts with `name`, or when the focus
/// is inside the code editor labelled `name`.
#[then(expr = "the focus is soon on {string}")]
fn focus_soon_on(world: &mut SiteWorld, name: String) {
    let b = browser(world);
    let script = format!(
        "(() => {{
          const name = {name};
          const clean = (t) => (t || '').replace(/\\s+/g, ' ').trim();
          const a = document.activeElement;
          if (!a) return false;
          const editor = {editor};
          if (editor && editor.contains(a)) return true;
          let own = a.getAttribute('aria-label');
          if (!own && a.labels && a.labels.length) own = a.labels[0].textContent;
          if (!own && a.tagName === 'SUMMARY') {{
            const copy = a.cloneNode(true);
            copy.querySelectorAll('.count').forEach((c) => c.remove());
            own = copy.textContent;
          }}
          if (!own) own = a.innerText || a.title;
          own = clean(own);
          return own === name || own.startsWith(name);
        }})()",
        name = js(&name),
        editor = editor(&name)
    );
    let detail = "(() => { const a = document.activeElement;
      return 'the focus is on ' + (a ? a.tagName + '.' + a.className + ' '
        + JSON.stringify((a.getAttribute('aria-label') || a.innerText || '').slice(0, 40)) : 'nothing'); })()";
    expect_soon(b, &format!("the focus soon on {name:?}"), &script, detail);
}

/// The editor's scroller (`.cm-scroller`) has no scrollbar of its own: its
/// content is no taller than it (within a pixel), so it grows with the
/// text and the page scrolls instead.
#[then(expr = "the editor {string} has no scrollbar of its own")]
fn editor_no_scrollbar(world: &mut SiteWorld, name: String) {
    let b = browser(world);
    let script = format!(
        "(() => {{ const e = {}; const s = e && e.querySelector('.cm-scroller');
          return !!s && s.scrollHeight <= s.clientHeight + 1; }})()",
        editor(&name)
    );
    let detail = format!(
        "(() => {{ const e = {}; const s = e && e.querySelector('.cm-scroller');
          return s ? 'its scroller is ' + s.clientHeight + 'px high for ' + s.scrollHeight
            + 'px of content' : 'there is no editor'; }})()",
        editor(&name)
    );
    expect_soon(
        b,
        &format!("the editor {name:?} to have no scrollbar of its own"),
        &script,
        &detail,
    );
}

/// The page scrolls: its scrolling element (the document) is taller than
/// the window.
#[then("the page scrolls")]
fn page_scrolls(world: &mut SiteWorld) {
    let b = browser(world);
    expect_soon(
        b,
        "the page to scroll",
        PAGE_TALLER,
        "(() => { const s = document.scrollingElement;
          return 'the page is ' + s.scrollHeight + 'px high in a window ' + innerHeight + 'px high'; })()",
    );
}

/// The page does not scroll sideways: the document is no wider than the
/// window (within a pixel).
#[then("the page does not scroll sideways")]
fn page_not_sideways(world: &mut SiteWorld) {
    let b = browser(world);
    expect_soon(
        b,
        "the page not to scroll sideways",
        "(() => { const s = document.scrollingElement;
          return s.scrollWidth <= s.clientWidth + 1; })()",
        "(() => { const s = document.scrollingElement;
          return 'the page is ' + s.scrollWidth + 'px wide in a window ' + s.clientWidth + 'px wide'; })()",
    );
}

/// Scrolls the document down, as the mouse wheel would, and waits until it
/// has moved (the page must be tall enough to scroll that far, or to its
/// end).
#[when(expr = "I scroll the page down by {int} pixels")]
fn scroll_page(world: &mut SiteWorld, pixels: u32) {
    let b = browser(world);
    wait_true(b, "the page to be tall enough to scroll", PAGE_TALLER);
    b.eval(&format!("window.scrollBy(0, {pixels}); true"));
    wait_true(
        b,
        &format!("the page to scroll down by {pixels} pixels"),
        "document.scrollingElement.scrollTop > 0",
    );
}

/// The toolbar of the editor labelled `name` (`.editor-toolbar`) is in the
/// window: its top is at or below the window's top and above its bottom.
#[then(expr = "the toolbar of {string} is in view")]
fn toolbar_in_view(world: &mut SiteWorld, name: String) {
    let b = browser(world);
    let find = format!(
        "(() => {{ const e = {}; return e && e.querySelector('.editor-toolbar'); }})()",
        editor(&name)
    );
    let script = format!(
        "(() => {{ const t = {find}; if (!t) return false; const r = t.getBoundingClientRect();
          return r.top >= 0 && r.top < window.innerHeight; }})()"
    );
    let detail = format!(
        "(() => {{ const t = {find};
          return t ? 'the toolbar is at ' + Math.round(t.getBoundingClientRect().top)
            + 'px in a window ' + innerHeight + 'px high' : 'there is no toolbar'; }})()"
    );
    expect_soon(
        b,
        &format!("the toolbar of {name:?} in view"),
        &script,
        &detail,
    );
}

/// The element for `name` fills the page's column. The element is the
/// panel (`details.properties`) for "Properties", else the code editor of
/// the field labelled `name`, else its `.field` wrapper, else the control
/// itself. The column is `.main` (the shell's column beside the sidebar,
/// or the body without one). It fills the column when it is at least 90%
/// as wide as the column and lies within it: its left edge not before the
/// column's and its right edge not past it (a pixel's leeway).
#[then(expr = "{string} is as wide as the page")]
fn as_wide_as_page(world: &mut SiteWorld, name: String) {
    let b = browser(world);
    let script = format!(
        "(() => {{
          const name = {name};
          const el = name === 'Properties' ? document.querySelector('details.properties')
            : ({editor} || ({find} && ({find}.closest('.field') || {find})));
          if (!el) return JSON.stringify({{ ok: false, why: 'there is nothing named ' + name }});
          const col = (document.querySelector('.main') || document.body).getBoundingClientRect();
          const r = el.getBoundingClientRect();
          const ok = r.width >= 0.9 * col.width && r.left >= col.left - 1 && r.right <= col.right + 1;
          return JSON.stringify({{ ok, why: name + ' spans ' + Math.round(r.left) + '..'
            + Math.round(r.right) + ' (' + Math.round(r.width) + 'px) in a column '
            + Math.round(col.left) + '..' + Math.round(col.right) + ' (' + Math.round(col.width) + 'px)' }});
        }})()",
        name = js(&name),
        editor = editor(&name),
        find = labelled(&name)
    );
    let check = |s: &str| -> Option<(bool, String)> {
        let v: serde_json::Value = serde_json::from_str(b.try_eval(s)?.as_str()?).ok()?;
        Some((v["ok"].as_bool()?, v["why"].as_str()?.to_owned()))
    };
    let start = std::time::Instant::now();
    loop {
        let (ok, why) = check(&script).unwrap_or((false, "the page could not be read".into()));
        if ok {
            return;
        }
        assert!(
            start.elapsed() < PATIENCE,
            "{name:?} is not as wide as the page: {why}"
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// The page names its record by exactly `count` level-one headings. A
/// level-one heading is a visible element (rendered, not
/// `visibility: hidden`, not inside `aria-hidden`) matching
/// `h1, [role=heading][aria-level="1"]`. "Visible" includes text that is
/// visually hidden for sighted people only (the writing layout keeps such
/// an `<h1>` naming the record, since its visible title is an input).
#[then(expr = "the page has {int} level-one heading(s)")]
fn level_one_headings(world: &mut SiteWorld, count: u32) {
    let b = browser(world);
    b.settle();
    let found = b.eval_str(
        "JSON.stringify([...document.querySelectorAll('h1, [role=heading][aria-level=\"1\"]')]
          .filter((e) => e.getClientRects().length > 0
            && getComputedStyle(e).visibility === 'visible'
            && !e.closest('[aria-hidden=true]'))
          .map((e) => e.tagName.toLowerCase() + ' ' + JSON.stringify((e.textContent || '').trim().slice(0, 40))))",
    );
    let found: Vec<String> = serde_json::from_str(&found).expect("the page's headings");
    assert_eq!(
        found.len(),
        count as usize,
        "level-one headings on the page: {found:?}"
    );
}

/// The page's one level-one heading names `title`: its text, trimmed and
/// with runs of white space collapsed, equals `title`. (`{int}` count of
/// such headings is checked by "the page has {int} level-one heading(s)".)
#[then(expr = "the page's level-one heading is {string}")]
fn level_one_heading_is(world: &mut SiteWorld, title: String) {
    let b = browser(world);
    b.settle();
    let found = b.eval_str(
        "JSON.stringify([...document.querySelectorAll('h1, [role=heading][aria-level=\"1\"]')]
          .filter((e) => e.getClientRects().length > 0
            && getComputedStyle(e).visibility === 'visible'
            && !e.closest('[aria-hidden=true]'))
          .map((e) => (e.textContent || '').replace(/\\s+/g, ' ').trim()))",
    );
    let found: Vec<String> = serde_json::from_str(&found).expect("the page's headings");
    assert_eq!(found, vec![title], "level-one headings on the page");
}

/// The element named `first` is no wider than the one named `second`, to
/// within a pixel. A name is an element of the page: "Attachments" is the
/// Attachments panel, any other is the code editor or the control
/// labelled so.
#[then(expr = "{string} is no wider than {string}")]
fn no_wider_than(world: &mut SiteWorld, first: String, second: String) {
    let b = browser(world);
    let element = |name: &str| {
        if name == "Attachments" {
            "document.querySelector('#attachments')".to_owned()
        } else {
            format!("({} || {})", editor(name), labelled(name))
        }
    };
    let script = format!(
        "(() => {{
          const a = {a}; const b = {b};
          if (!a || !b) return JSON.stringify({{ ok: false, why: 'an element is missing' }});
          const wa = a.getBoundingClientRect().width, wb = b.getBoundingClientRect().width;
          return JSON.stringify({{ ok: wa <= wb + 1, why: {first} + ' is ' + Math.round(wa)
            + 'px wide and ' + {second} + ' is ' + Math.round(wb) + 'px' }});
        }})()",
        a = element(&first),
        b = element(&second),
        first = js(&first),
        second = js(&second)
    );
    let start = std::time::Instant::now();
    loop {
        let read = b
            .try_eval(&script)
            .and_then(|v| serde_json::from_str::<serde_json::Value>(v.as_str()?).ok());
        let (ok, why) = match read {
            Some(v) => (
                v["ok"].as_bool().unwrap_or(false),
                v["why"].as_str().unwrap_or("").to_owned(),
            ),
            None => (false, "the page could not be read".to_owned()),
        };
        if ok {
            return;
        }
        assert!(
            start.elapsed() < PATIENCE,
            "{first:?} is wider than {second:?}: {why}"
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// Puts `count` short lines ("Line 1", "Line 2", ...) in the editor
/// labelled `name`, in place of what it holds, as a paste does: the
/// editor takes them through its own update path (so its hidden textarea
/// follows), and waits until the textarea holds the last line. Typing
/// that many lines key by key would be slow.
#[when(expr = "I type {int} lines into {string}")]
fn type_lines(world: &mut SiteWorld, count: u32, name: String) {
    let b = browser(world);
    wait_true(
        b,
        &format!("an editor {name:?}"),
        &format!("!!{}", editor(&name)),
    );
    let text = (1..=count)
        .map(|n| format!("Line {n}"))
        .collect::<Vec<_>>()
        .join("\n");
    let done = b.eval(&format!(
        "(() => {{
          const content = {editor}.querySelector('.cm-content');
          if (!content) return false;
          content.focus();
          document.execCommand('selectAll');
          const data = new DataTransfer();
          data.setData('text/plain', {text});
          content.dispatchEvent(new ClipboardEvent('paste',
            {{ clipboardData: data, bubbles: true, cancelable: true }}));
          return true;
        }})()",
        editor = editor(&name),
        text = js(&text)
    ));
    assert_eq!(done, true, "no editor {name:?} to type into");
    let last = format!("Line {count}");
    wait_true(
        b,
        &format!("the field {name:?} to hold {last:?}"),
        &format!(
            "(() => {{ const f = {}; return !!f && f.value.trim().endsWith({}); }})()",
            labelled(&name),
            js(&last)
        ),
    );
}
