//! Browser steps for the Markdown editor's live preview
//! (`features/browser/live_preview.feature`), and the cursor and toggle
//! button steps `slash_menu.feature` and `writing_layout.feature` share.
//!
//! Shared helpers (the page, evaluating scripts, finding fields and
//! editors by label, typing and pressing keys, polling with `wait_for`)
//! live in `browser.rs`.
//!
//! # What the steps expect of the editor's markup
//!
//! The steps look at what a person sees (rendered text, computed styles,
//! roles and names) wherever that is enough, so class names are only
//! required where nothing else tells constructs apart.
//!
//! - **The editor.** The `.code-editor` element right after the field's
//!   textarea (as today), holding one `CodeMirror` view. The steps reach the
//!   view with `CodeMirror`'s own `EditorView.findFromDOM`, imported from the
//!   vendored bundle at `<static>/vendor/codemirror.js` (the URL `core.js`
//!   imports it by, so the module and its classes are the page's own):
//!   nothing needs exposing. The view's document must equal the
//!   textarea's value.
//! - **Mode.** The `.code-editor` of a Markdown field carries
//!   `data-mode="live"` or `data-mode="source"`, kept up to date when the
//!   mode changes. An HTML field's editor carries `data-mode="source"` and
//!   has no button named "Source".
//! - **Buttons.** The Source button is a `<button>` in the editor's
//!   `.editor-toolbar`, named "Source" by its text, `aria-label` or
//!   `title`, with `aria-pressed="true"` in source mode and
//!   `aria-pressed="false"` in live mode. "The button X is pressed" (or not)
//!   applies to every visible button so named on the page, so all Source
//!   buttons must agree.
//! - **Shown text.** What an editor shows is the `innerText` of its
//!   `.cm-content`, with runs of white space (and no-break spaces) made one
//!   space and zero-width characters removed. Hidden marks must therefore
//!   be absent from the DOM or `display: none` (a `Decoration.replace`
//!   does this); widgets' text counts as shown.
//! - **Inline formatting** is read from the computed style of the element
//!   directly holding the text (the parent of the text node whose text it
//!   is, or else the first that contains it), never from class names:
//!   bold is `font-weight` 600 or more; italic is `font-style` italic or
//!   oblique; struck through is `text-decoration-line` including
//!   `line-through` on that element or an ancestor inside `.cm-content`;
//!   monospace is a `font-family` naming a monospace font (`monospace`,
//!   `ui-monospace`, SF Mono, Menlo, Consolas or Courier); a link is inside
//!   an `a[href]` or has the colour of `var(--syn-link)`.
//! - **Code colours.** A keyword is in the colour `var(--syn-tag)` resolves
//!   to in the editor (the highlight style in `core.js` gives
//!   `tags.keyword` that colour). "In one colour" means every non-blank
//!   text node on the line showing the code has the same computed colour.
//! - **Headings.** The `.cm-line` of a heading carries `cm-live-h1` to
//!   `cm-live-h6` by level and shows only the heading's text; for levels 1
//!   to 3 the text's computed `font-size` is larger than that of
//!   `.cm-content`.
//! - **Lists.** The `.cm-line` of a list item carries `cm-live-list`. A
//!   bullet item has a visible element (width above zero) with class
//!   `cm-live-bullet` in that line, before the item's text. A numbered
//!   item's line shows its number (optionally followed by `.` or `)`) then
//!   the item's text.
//! - **Quotes.** The `.cm-line` of a quote carries `cm-live-quote` and
//!   draws a bar: a left border, a box shadow, or a `::before` with content.
//! - **Rules.** A visible `<hr>` or `[role=separator]` inside `.cm-content`.
//! - **Code blocks.** Each `.cm-line` of a fenced code block carries
//!   `cm-live-code`, and its text is monospace. In the dark theme the
//!   background behind those lines (the first non-transparent one up the
//!   tree) is dark.
//! - **Task checkboxes.** An `input[type=checkbox]` inside the `.cm-line`
//!   of its item, `checked` when the item is `[x]`, focusable, flipping
//!   the item on click and on Space, with an accessible name
//!   (`aria-label`, `aria-labelledby`, a `<label>` or `title`) that is the
//!   item's text as shown, its inline marks left out.
//! - **Images.** An `<img>` inside `.cm-content` whose `alt` (or
//!   `aria-label`) is the image's alt text and which loads (`complete`,
//!   `naturalWidth` above zero). An image that cannot or may not be shown
//!   is an element with class `cm-live-image-missing` whose visible text
//!   contains both the alt text and the address as written. An image on
//!   another site creates no element that loads it (no `img`, `source`,
//!   `link`, `script` or `iframe` pointing there) and no request to it.
//! - **Tables.** A real `<table>` inside `.cm-content`, header cells as
//!   `<th>` and body cells as `<td>`, each showing the cell's text with its
//!   inline formatting; a column's alignment is the computed `text-align`
//!   of its cells (`left` or `start`, `right` or `end`, `center`). A table
//!   wider than the editor scrolls inside an element between the table
//!   (included) and `.cm-content` (excluded) with `overflow-x` auto or
//!   scroll, while neither the editor's `.cm-scroller` nor the page
//!   scrolls sideways. Dark theme: as for code blocks, for every cell.
//! - **Errors.** An editor reports an error when its `.code-editor` has
//!   the class `has-error` or holds a `[role=alert]` or a `CodeMirror` error
//!   diagnostic, or when the page has thrown an uncaught exception since
//!   it loaded (read through the `DevTools` protocol).

use std::fmt::Write as _;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use headless_chrome::browser::tab::EventListener;
use headless_chrome::protocol::cdp::types::Event;
use headless_chrome::protocol::cdp::{Page, Runtime};

use super::browser::{
    Browser, PATIENCE, browser, clickable, editor_of, js, labelled, middle, press_keys, wait_for,
};
use super::docstring;
use super::site::write;
use crate::SiteWorld;

/// How long a check that is not "soon" waits for the editor to draw what
/// it describes: drawing follows a change within a frame or two, so this
/// only absorbs scheduling.
const BRIEFLY: Duration = Duration::from_secs(3);

/// How many times `I press … until …` presses before giving up.
const MOST_PRESSES: usize = 40;

/// Functions the editor scripts share, defined once `wrap` (the
/// `.code-editor`) is known. See the module documentation for what they
/// look for.
const HELPERS: &str = r#"
  const clean = (t) => String(t ?? '').replace(/\u00a0/g, ' ')
    .replace(/[\u200b\u200c\u200d\ufeff]/g, '').replace(/\s+/g, ' ').trim();
  const content = wrap.querySelector('.cm-content');
  const visible = (el) => !!el && el.getClientRects().length > 0
    && getComputedStyle(el).visibility !== 'hidden';
  const shown = () => content ? clean(content.innerText) : '';
  const brief = (t) => t.length > 400 ? t.slice(0, 400) + '...' : t;
  const showing = () => 'it shows ' + JSON.stringify(brief(shown()));
  const lines = () => content ? [...content.querySelectorAll('.cm-line')] : [];
  const lineWith = (text) =>
    lines().find((l) => visible(l) && clean(l.innerText).includes(text)) || null;
  // The text node showing `text` under `root`: one whose whole text it
  // is if there is one, or else the first that contains it.
  const textNode = (root, text) => {
    if (!root) return null;
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    let partial = null;
    for (let n = walker.nextNode(); n; n = walker.nextNode()) {
      if (!visible(n.parentElement)) continue;
      const t = clean(n.data);
      if (t === text) return n;
      if (!partial && t.includes(text)) partial = n;
    }
    return partial;
  };
  const holder = (text) => textNode(content, text)?.parentElement ?? null;
  const label = (el) => el
    ? el.tagName.toLowerCase() + [...el.classList].map((c) => '.' + c).join('')
    : 'nothing';
  const monospace = (el) =>
    /mono|menlo|consolas|courier/i.test(getComputedStyle(el).fontFamily);
  // The colour a CSS custom property resolves to inside the editor.
  const token = (name) => {
    const probe = document.createElement('span');
    probe.style.color = `var(${name})`;
    wrap.append(probe);
    const colour = getComputedStyle(probe).color;
    probe.remove();
    return colour;
  };
  // The background behind `el`: the first non-transparent one up the tree.
  const dark = (el) => {
    for (let e = el; e; e = e.parentElement) {
      const c = getComputedStyle(e).backgroundColor;
      const n = (c.match(/[\d.]+/g) || []).map(Number);
      if (n.length < 3 || (n.length > 3 && n[3] === 0)) continue;
      const k = c.startsWith('color(') ? 255 : 1;
      return (0.2126 * n[0] + 0.7152 * n[1] + 0.0722 * n[2]) * k / 255 < 0.5;
    }
    return false;
  };
  const checkbox = (item) => {
    for (const l of lines()) {
      const box = l.querySelector('input[type=checkbox]');
      if (box && clean(l.innerText).includes(item)) return box;
    }
    return null;
  };
  // Lets the editor finish drawing: two frames, or a moment when the page
  // has no frames to give.
  const frames = () => new Promise((done) => {
    const late = setTimeout(done, 250);
    requestAnimationFrame(() => requestAnimationFrame(() => { clearTimeout(late); done(); }));
  });
  // The editor's CodeMirror view, through CodeMirror's own lookup in the
  // module the page loaded.
  const editorView = async () => {
    const entry = document.querySelector('script[type=module][src*="/admin.js"]');
    if (!entry) throw new Error('the page loads no admin.js');
    const cm = await import(new URL('vendor/codemirror.js', entry.src).href);
    const view = cm.EditorView.findFromDOM(wrap.querySelector('.cm-editor') || wrap);
    if (!view) throw new Error('CodeMirror finds no view in the editor');
    return view;
  };
"#;

/// A script running `body` against the editor of the field labelled
/// `name`, with `vars` defined as JavaScript constants and [`HELPERS`] in
/// scope. It evaluates to what `body` returns: by convention `true` when
/// the check holds and otherwise a description of what is there. A
/// missing editor gives a description; an exception gives text starting
/// with `error: `.
fn in_editor(name: &str, vars: &[(&str, String)], body: &str) -> String {
    let mut consts = String::new();
    for (k, v) in vars {
        writeln!(consts, "const {k} = {v};").unwrap();
    }
    format!(
        "(async () => {{
          const wrap = {find};
          if (!wrap) return {missing};
          {consts}
          {HELPERS}
          try {{
            {body}
          }} catch (e) {{
            return 'error: ' + (e && e.stack || e);
          }}
        }})()",
        find = editor_of(name),
        missing = js(&format!("there is no editor {name:?}")),
    )
}

/// What a check script gave: `Ok(true)` when it holds, `Ok(false)` with a
/// description, or `Err` when the script itself failed.
fn outcome(browser: &Browser, script: &str, last: &mut String) -> Result<bool, String> {
    match browser.tab.evaluate(script, true) {
        Ok(result) => match result.value.unwrap_or_default() {
            serde_json::Value::Bool(true) => Ok(true),
            serde_json::Value::String(s) if s.starts_with("error: ") => Err(s),
            serde_json::Value::String(s) => {
                *last = s;
                Ok(false)
            }
            other => {
                *last = format!("the check gave {other}");
                Ok(false)
            }
        },
        // As during a navigation: try again.
        Err(e) => {
            *last = format!("the page could not run the check: {e:#}");
            Ok(false)
        }
    }
}

/// Polls `script` (see [`in_editor`]) until it holds, failing after
/// `patience` with `what` and the script's last description.
fn holds_within(browser: &Browser, patience: Duration, what: &str, script: &str) {
    let start = Instant::now();
    let mut last = String::from("nothing was checked");
    loop {
        match outcome(browser, script, &mut last) {
            Ok(true) => return,
            Ok(false) => {}
            Err(e) => panic!("{what}: the check failed in the page: {e}"),
        }
        assert!(start.elapsed() < patience, "{what}: {last}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Like [`holds_within`], for drawing that follows a change at once.
fn holds_briefly(browser: &Browser, what: &str, script: &str) {
    holds_within(browser, BRIEFLY, what, script);
}

/// Waits for the editor of `name` to exist, then runs `script` once and
/// fails with `what` unless it holds. For checks that something is absent,
/// whose script waits for the editor to draw first.
fn holds_now(browser: &Browser, name: &str, what: &str, script: &str) {
    wait_for_editor(browser, name);
    let mut last = String::new();
    match outcome(browser, script, &mut last) {
        Ok(true) => {}
        Ok(false) => panic!("{what}: {last}"),
        Err(e) => panic!("{what}: the check failed in the page: {e}"),
    }
}

/// Waits for the field labelled `name` to have its code editor.
fn wait_for_editor(browser: &Browser, name: &str) {
    let script = format!("!!{}", editor_of(name));
    wait_for(&format!("an editor {name:?}"), || {
        browser.try_eval(&script).is_some_and(|v| v == true)
    });
}

/// A step's text with each `\n` written in it made a line break.
fn unescape(text: &str) -> String {
    text.replace("\\n", "\n")
}

// Given.

/// Writes a page whose body is `lines` lines under front matter with a
/// title: short numbered lines, and every hundred lines a table, an image
/// line and a fenced code block, so that every live renderer (the
/// document-wide ones for tables and images included) has work to do.
#[given(expr = "the file {string} has a body of {int} lines")]
fn long_body(world: &mut SiteWorld, path: String, lines: usize) {
    const BLOCK: [&str; 12] = [
        "",
        "| a | b |",
        "|---|---|",
        "| **1** | `2` |",
        "",
        "![A picture](missing.png)",
        "",
        "```rust",
        "fn main() {}",
        "```",
        "",
        "Some **bold** text",
    ];
    let mut body = String::new();
    let mut n = 1;
    while n <= lines {
        if n % 100 == 50 && n + BLOCK.len() <= lines {
            for line in BLOCK {
                writeln!(body, "{line}").unwrap();
            }
            n += BLOCK.len();
        } else {
            writeln!(body, "Line {n}").unwrap();
            n += 1;
        }
    }
    write(
        world,
        &path,
        &format!("+++\ntitle = \"Long page\"\n+++\n\n{body}"),
    );
}

/// Makes `localStorage` and `sessionStorage` throw on every read and
/// write, as a browser blocking site data does, from the next page loaded
/// on. Starts the browser if no step has yet.
#[given("browser storage is unavailable")]
fn storage_unavailable(world: &mut SiteWorld) {
    let browser = world.browser.get_or_insert_with(Browser::launch);
    let source = "(() => {
      const refuse = () => { throw new DOMException('storage is unavailable', 'SecurityError'); };
      for (const name of ['getItem', 'setItem', 'removeItem', 'clear', 'key']) {
        Object.defineProperty(Storage.prototype, name, { configurable: true, value: refuse });
      }
    })();";
    browser
        .tab
        .call_method(Page::AddScriptToEvaluateOnNewDocument {
            source: source.to_owned(),
            world_name: None,
            include_command_line_api: None,
            run_immediately: None,
        })
        .unwrap_or_else(|e| panic!("could not make storage unavailable: {e:#}"));
}

// When.

/// Puts the cursor at the start of line `line` (from 1) of the editor and
/// focuses it, through the `CodeMirror` view.
#[when(expr = "I put the cursor in {string} at line {int}")]
fn cursor_at_line(world: &mut SiteWorld, name: String, line: usize) {
    let script = in_editor(
        &name,
        &[("n", line.to_string())],
        r"
          const view = await editorView();
          const doc = view.state.doc;
          if (n < 1 || n > doc.lines) return `the editor has ${doc.lines} lines`;
          view.dispatch({ selection: { anchor: doc.line(n).from }, scrollIntoView: true });
          view.focus();
          return true;
        ",
    );
    holds_now(
        browser(world),
        &name,
        &format!("could not put the cursor in {name:?} at line {line}"),
        &script,
    );
}

/// Puts the cursor right after the first occurrence of `text` (where `\n`
/// stands for a line break) in the editor's document and focuses it.
#[when(expr = "I put the cursor in {string} after {string}")]
fn cursor_after(world: &mut SiteWorld, name: String, text: String) {
    let script = in_editor(
        &name,
        &[("text", js(&unescape(&text)))],
        r"
          const view = await editorView();
          const at = view.state.doc.toString().indexOf(text);
          if (at < 0) return 'the editor holds ' + JSON.stringify(brief(view.state.doc.toString()));
          view.dispatch({ selection: { anchor: at + text.length }, scrollIntoView: true });
          view.focus();
          return true;
        ",
    );
    holds_now(
        browser(world),
        &name,
        &format!("could not put the cursor in {name:?} after {text:?}"),
        &script,
    );
}

/// Gives the keyboard focus to the visible button named `name`, as Tab
/// would.
#[when(expr = "I focus the button {string}")]
fn focus_button(world: &mut SiteWorld, name: String) {
    let script = format!(
        "(() => {{
          const el = {find};
          if (!el) return 'there is no such button';
          el.focus();
          return document.activeElement === el || 'it did not take the focus';
        }})()",
        find = clickable(&name)
    );
    holds_briefly(
        browser(world),
        &format!("could not focus the button {name:?}"),
        &script,
    );
}

/// Whether the editor's cursor is a bare cursor at the end of line `line`.
fn cursor_at_end(name: &str, line: usize) -> String {
    in_editor(
        name,
        &[("n", line.to_string())],
        r"
          const view = await editorView();
          const { doc, selection } = view.state;
          if (n < 1 || n > doc.lines) return `the editor has ${doc.lines} lines`;
          const end = doc.line(n).to;
          const head = selection.main.head;
          const at = doc.lineAt(head);
          return (selection.main.empty && head === end)
            || `the cursor is at line ${at.number}, column ${head - at.from + 1}`
              + (selection.main.empty ? '' : ' with a selection')
              + `; line ${n} ends at column ${end - doc.line(n).from + 1}`;
        ",
    )
}

/// Presses `key` until the cursor reaches the end of line `line`, at most
/// forty times.
#[when(expr = "I press {string} until the cursor of {string} is at the end of line {int}")]
fn press_until(world: &mut SiteWorld, key: String, name: String, line: usize) {
    let browser = browser(world);
    let script = cursor_at_end(&name, line);
    let mut last = String::new();
    for _ in 0..=MOST_PRESSES {
        match outcome(browser, &script, &mut last) {
            Ok(true) => return,
            Ok(false) => press_keys(browser, &key),
            Err(e) => panic!("could not read the cursor of {name:?}: {e}"),
        }
    }
    panic!(
        "after pressing {key:?} {MOST_PRESSES} times the cursor of {name:?} is not at the end \
         of line {line}: {last}"
    );
}

/// Script evaluating to the checkbox of the task `item` in the editor of
/// `name`, or null.
fn checkbox_of(name: &str, item: &str) -> String {
    format!(
        "(() => {{
          const wrap = {find};
          if (!wrap) return null;
          const item = {item};
          {HELPERS}
          return checkbox(item);
        }})()",
        find = editor_of(name),
        item = js(item)
    )
}

/// Waits briefly for the checkbox of the task `item` to be drawn.
fn wait_for_checkbox(browser: &Browser, name: &str, item: &str) {
    let script = in_editor(
        name,
        &[("item", js(item))],
        "return !!checkbox(item) || 'no line showing it has a checkbox; ' + showing();",
    );
    holds_briefly(
        browser,
        &format!("the checkbox of {item:?} in {name:?}"),
        &script,
    );
}

/// Clicks the checkbox drawn for the task `item`.
#[when(expr = "I click the checkbox of {string} in {string}")]
fn click_checkbox(world: &mut SiteWorld, item: String, name: String) {
    let browser = browser(world);
    wait_for_checkbox(browser, &name, &item);
    let what = format!("the checkbox of {item:?} in {name:?}");
    let point = middle(browser, &checkbox_of(&name, &item), &what);
    browser
        .tab
        .click_point(point)
        .unwrap_or_else(|e| panic!("could not click {what}: {e:#}"));
}

/// Focuses the checkbox drawn for the task `item` and presses Space.
#[when(expr = "I press Space on the checkbox of {string} in {string}")]
fn space_on_checkbox(world: &mut SiteWorld, item: String, name: String) {
    let browser = browser(world);
    wait_for_checkbox(browser, &name, &item);
    let script = in_editor(
        &name,
        &[("item", js(&item))],
        "const box = checkbox(item);
         box.focus();
         return document.activeElement === box
           || 'it did not take the focus, which is on ' + label(document.activeElement);",
    );
    holds_now(
        browser,
        &name,
        &format!("could not focus the checkbox of {item:?} in {name:?}"),
        &script,
    );
    press_keys(browser, "Space");
}

/// Clicks the table cell (header or body) whose text is `text`.
#[when(expr = "I click the table cell {string} in {string}")]
fn click_cell(world: &mut SiteWorld, text: String, name: String) {
    let browser = browser(world);
    let find = "[...(content ? content.querySelectorAll('table th, table td') : [])]
        .find((c) => visible(c) && clean(c.innerText) === text)";
    let what = format!("the table cell {text:?} in {name:?}");
    holds_briefly(
        browser,
        &what,
        &in_editor(
            &name,
            &[("text", js(&text))],
            &format!("return !!{find} || 'no table cell shows it; ' + showing();"),
        ),
    );
    let element = format!(
        "(() => {{
          const wrap = {editor};
          if (!wrap) return null;
          const text = {text};
          {HELPERS}
          return {find} || null;
        }})()",
        editor = editor_of(&name),
        text = js(&text)
    );
    let point = middle(browser, &element, &what);
    browser
        .tab
        .click_point(point)
        .unwrap_or_else(|e| panic!("could not click {what}: {e:#}"));
}

// Then: what the editor shows.

/// The editor's rendered text contains `text` (see the module
/// documentation), within a moment.
#[then(expr = "the editor {string} shows {string}")]
fn shows(world: &mut SiteWorld, name: String, text: String) {
    let script = in_editor(
        &name,
        &[("text", js(&text))],
        "return shown().includes(clean(text)) || showing();",
    );
    holds_briefly(
        browser(world),
        &format!("the editor {name:?} does not show {text:?}"),
        &script,
    );
}

/// Once the editor has drawn, its rendered text does not contain `text`.
#[then(expr = "the editor {string} does not show {string}")]
fn does_not_show(world: &mut SiteWorld, name: String, text: String) {
    let script = in_editor(
        &name,
        &[("text", js(&text))],
        "await frames();
         return !shown().includes(clean(text)) || showing();",
    );
    holds_now(
        browser(world),
        &name,
        &format!("the editor {name:?} shows {text:?}"),
        &script,
    );
}

/// The editor's `data-mode` becomes `mode`.
fn in_mode(world: &SiteWorld, name: &str, mode: &str) {
    let browser = browser(world);
    wait_for_editor(browser, name);
    let script = in_editor(
        name,
        &[("mode", js(mode))],
        "return wrap.dataset.mode === mode
           || 'its data-mode is ' + JSON.stringify(wrap.dataset.mode ?? null);",
    );
    holds_briefly(
        browser,
        &format!("the editor {name:?} is not in {mode} mode"),
        &script,
    );
}

/// The editor's `data-mode` is `live`.
#[then(expr = "the editor {string} is in live mode")]
fn live_mode(world: &mut SiteWorld, name: String) {
    in_mode(world, &name, "live");
}

/// The editor's `data-mode` is `source`.
#[then(expr = "the editor {string} is in source mode")]
fn source_mode(world: &mut SiteWorld, name: String) {
    in_mode(world, &name, "source");
}

/// No button in the editor (its toolbar included) is named `button`.
#[then(expr = "the editor {string} has no button {string}")]
fn no_button(world: &mut SiteWorld, name: String, button: String) {
    let script = in_editor(
        &name,
        &[("button", js(&button))],
        "await frames();
         const found = [...wrap.querySelectorAll('button, [role=button]')].find((b) =>
           [b.innerText, b.getAttribute('aria-label'), b.title].some((n) => clean(n) === button));
         return !found || 'it has ' + label(found);",
    );
    holds_now(
        browser(world),
        &name,
        &format!("the editor {name:?} has a button {button:?}"),
        &script,
    );
}

/// Script checking that every visible button named `name` has
/// `aria-pressed` set to `state`.
fn pressed(name: &str, state: &str) -> String {
    format!(
        "(() => {{
          const name = {name};
          const clean = (t) => (t || '').replace(/\\s+/g, ' ').trim();
          const all = [...document.querySelectorAll('button, [role=button]')].filter((b) =>
            b.getClientRects().length
            && [b.innerText, b.getAttribute('aria-label'), b.title].some((n) => clean(n) === name));
          if (!all.length) return 'there is no such button';
          const states = all.map((b) => b.getAttribute('aria-pressed'));
          return states.every((s) => s === {state})
            || 'its aria-pressed is ' + states.map((s) => JSON.stringify(s)).join(', ');
        }})()",
        name = js(name),
        state = js(state)
    )
}

/// Every visible button named `name` has `aria-pressed="true"`.
#[then(expr = "the button {string} is pressed")]
fn button_pressed(world: &mut SiteWorld, name: String) {
    holds_briefly(
        browser(world),
        &format!("the button {name:?} is not pressed"),
        &pressed(&name, "true"),
    );
}

/// Every visible button named `name` has `aria-pressed="false"`: it is a
/// toggle, and off.
#[then(expr = "the button {string} is not pressed")]
fn button_not_pressed(world: &mut SiteWorld, name: String) {
    holds_briefly(
        browser(world),
        &format!("the button {name:?} is not a toggle that is off"),
        &pressed(&name, "false"),
    );
}

/// Checks the computed style of the element showing `text`, with `check`
/// a script returning `true` or a description, given `el` and `style`.
fn text_styled(world: &SiteWorld, text: &str, name: &str, quality: &str, check: &str) {
    let script = in_editor(
        name,
        &[("text", js(text))],
        &format!(
            "const el = holder(clean(text));
             if (!el) return 'the text is not shown; ' + showing();
             const style = getComputedStyle(el);
             {check}"
        ),
    );
    holds_briefly(
        browser(world),
        &format!("the text {text:?} in the editor {name:?} is not {quality}"),
        &script,
    );
}

/// The text is drawn with a font weight of 600 or more.
#[then(expr = "the text {string} in the editor {string} is bold")]
fn is_bold(world: &mut SiteWorld, text: String, name: String) {
    text_styled(
        world,
        &text,
        &name,
        "bold",
        "return parseInt(style.fontWeight, 10) >= 600
           || `it is in ${label(el)} of weight ${style.fontWeight}`;",
    );
}

/// The text is drawn in an italic or oblique style.
#[then(expr = "the text {string} in the editor {string} is italic")]
fn is_italic(world: &mut SiteWorld, text: String, name: String) {
    text_styled(
        world,
        &text,
        &name,
        "italic",
        "return /italic|oblique/.test(style.fontStyle)
           || `it is in ${label(el)} of style ${style.fontStyle}`;",
    );
}

/// The text, or what holds it, has a line-through decoration.
#[then(expr = "the text {string} in the editor {string} is struck through")]
fn is_struck(world: &mut SiteWorld, text: String, name: String) {
    text_styled(
        world,
        &text,
        &name,
        "struck through",
        "for (let e = el; e && e !== content.parentElement; e = e.parentElement) {
           if (getComputedStyle(e).textDecorationLine.includes('line-through')) return true;
         }
         return `neither ${label(el)} nor what holds it has a line-through`;",
    );
}

/// The text is drawn in a monospace font.
#[then(expr = "the text {string} in the editor {string} is monospace")]
fn is_monospace(world: &mut SiteWorld, text: String, name: String) {
    text_styled(
        world,
        &text,
        &name,
        "monospace",
        "return monospace(el) || `it is in ${label(el)} in ${style.fontFamily}`;",
    );
}

/// The text is inside a link or in the link colour (`--syn-link`).
#[then(expr = "the text {string} in the editor {string} is a link")]
fn is_link(world: &mut SiteWorld, text: String, name: String) {
    text_styled(
        world,
        &text,
        &name,
        "a link",
        "return !!el.closest('a[href]') || style.color === token('--syn-link')
           || `it is in ${label(el)} in ${style.color}, not in a link nor in the link colour `
             + token('--syn-link');",
    );
}

/// The text is in the keyword colour (`--syn-tag`).
#[then(expr = "the text {string} in the editor {string} is in the keyword colour")]
fn is_keyword(world: &mut SiteWorld, text: String, name: String) {
    text_styled(
        world,
        &text,
        &name,
        "in the keyword colour",
        "return style.color === token('--syn-tag')
           || `it is in ${label(el)} in ${style.color}, not the keyword colour `
             + token('--syn-tag');",
    );
}

/// Every non-blank piece of text on the line showing `code` has the same
/// colour.
#[then(expr = "the code {string} in the editor {string} is in one colour")]
fn one_colour(world: &mut SiteWorld, code: String, name: String) {
    let script = in_editor(
        &name,
        &[("code", js(&code))],
        "await frames();
         const line = lineWith(clean(code));
         if (!line) return 'no line shows it; ' + showing();
         const colours = new Map();
         const walker = document.createTreeWalker(line, NodeFilter.SHOW_TEXT);
         for (let n = walker.nextNode(); n; n = walker.nextNode()) {
           if (n.data.trim()) colours.set(getComputedStyle(n.parentElement).color, n.data.trim());
         }
         return colours.size === 1 || 'its colours are '
           + [...colours].map(([c, t]) => `${c} (as on ${JSON.stringify(t)})`).join(', ');",
    );
    holds_now(
        browser(world),
        &name,
        &format!("the code {code:?} in the editor {name:?} is in several colours"),
        &script,
    );
}

/// The messages of the exceptions the page has thrown and not caught
/// since it loaded. Enabling the `DevTools` runtime replays them; a console
/// message logged afterwards marks the end of the replay.
fn page_exceptions(browser: &Browser) -> Vec<String> {
    let marker = format!("motabhai:end-of-replay:{}", std::process::id());
    let seen = Arc::new(Mutex::new((Vec::<String>::new(), false)));
    let sink = Arc::clone(&seen);
    let wanted = marker.clone();
    let listener: Arc<dyn EventListener<Event> + Send + Sync> =
        Arc::new(move |event: &Event| match event {
            Event::RuntimeExceptionThrown(e) => {
                let details = &e.params.exception_details;
                let text = details
                    .exception
                    .as_ref()
                    .and_then(|x| x.description.clone())
                    .unwrap_or_else(|| details.text.clone());
                sink.lock().unwrap().0.push(text);
            }
            Event::RuntimeConsoleAPICalled(c)
                if c.params.args.first().and_then(|a| a.value.as_ref())
                    == Some(&serde_json::Value::from(wanted.as_str())) =>
            {
                sink.lock().unwrap().1 = true;
            }
            _ => {}
        });
    let registered = browser
        .tab
        .add_event_listener(listener)
        .expect("could not listen to the page");
    browser
        .tab
        .call_method(Runtime::Enable(None))
        .expect("could not read the page's errors");
    browser.eval(&format!("console.debug({})", js(&marker)));
    wait_for("the page's past errors", || seen.lock().unwrap().1);
    let _ = browser.tab.call_method(Runtime::Disable(None));
    let _ = browser.tab.remove_event_listener(&registered);
    let mut guard = seen.lock().unwrap();
    std::mem::take(&mut guard.0)
}

/// The editor shows no error and the page has thrown none.
#[then(expr = "the editor {string} reports no error")]
fn no_error(world: &mut SiteWorld, name: String) {
    let browser = browser(world);
    let script = in_editor(
        &name,
        &[],
        "await frames();
         if (wrap.classList.contains('has-error')) return 'it is marked has-error';
         const alert = wrap.querySelector('[role=alert], .cm-diagnostic-error, .cm-lintRange-error');
         if (alert) return 'it shows ' + label(alert) + ': ' + clean(alert.textContent);
         await editorView();
         return true;",
    );
    holds_now(
        browser,
        &name,
        &format!("the editor {name:?} reports an error"),
        &script,
    );
    let errors = page_exceptions(browser);
    assert!(
        errors.is_empty(),
        "the page threw since it loaded:\n{}",
        errors.join("\n")
    );
}

// Then: blocks.

/// A line shows only `text`, marked as a heading of `level` and, for
/// levels 1 to 3, larger than the body text.
#[then(expr = "the editor {string} shows a heading {string} of level {int}")]
fn heading(world: &mut SiteWorld, name: String, text: String, level: u8) {
    let script = in_editor(
        &name,
        &[("text", js(&text)), ("level", level.to_string())],
        "const line = lineWith(text);
         if (!line) return 'no line shows it; ' + showing();
         if (!line.classList.contains('cm-live-h' + level))
           return `its line is ${label(line)}, without cm-live-h${level}`;
         if (clean(line.innerText) !== text)
           return 'its line shows ' + JSON.stringify(clean(line.innerText));
         const size = parseFloat(getComputedStyle(holder(text) || line).fontSize);
         const body = parseFloat(getComputedStyle(content).fontSize);
         return level > 3 || size > body
           || `its text is ${size}px, no larger than the editor's ${body}px`;",
    );
    holds_briefly(
        browser(world),
        &format!("the editor {name:?} shows no heading {text:?} of level {level}"),
        &script,
    );
}

/// The list item's line draws a bullet before its text.
#[then(expr = "the editor {string} shows a bullet before {string}")]
fn bullet(world: &mut SiteWorld, name: String, item: String) {
    let script = in_editor(
        &name,
        &[("item", js(&item))],
        "const line = lineWith(item);
         if (!line) return 'no line shows it; ' + showing();
         if (!line.classList.contains('cm-live-list'))
           return `its line is ${label(line)}, without cm-live-list`;
         const mark = line.querySelector('.cm-live-bullet');
         if (!mark || !(mark.getBoundingClientRect().width > 0))
           return 'its line has no visible .cm-live-bullet';
         const text = textNode(line, item);
         return !!(text && mark.compareDocumentPosition(text) & Node.DOCUMENT_POSITION_FOLLOWING)
           || 'the bullet is not before the text';",
    );
    holds_briefly(
        browser(world),
        &format!("the editor {name:?} shows no bullet before {item:?}"),
        &script,
    );
}

/// The list item's line shows `number` right before its text.
#[then(expr = "the editor {string} shows the number {string} before {string}")]
fn numbered(world: &mut SiteWorld, name: String, number: String, item: String) {
    let script = in_editor(
        &name,
        &[("number", js(&number)), ("item", js(&item))],
        "const line = lineWith(item);
         if (!line) return 'no line shows it; ' + showing();
         if (!line.classList.contains('cm-live-list'))
           return `its line is ${label(line)}, without cm-live-list`;
         const t = clean(line.innerText);
         const at = t.indexOf(item);
         const before = clean(t.slice(0, at));
         return before === number || before === number + '.' || before === number + ')'
           || 'its line shows ' + JSON.stringify(t);",
    );
    holds_briefly(
        browser(world),
        &format!("the editor {name:?} shows no number {number:?} before {item:?}"),
        &script,
    );
}

/// The quote's line is marked as a quote and draws a bar.
#[then(expr = "the editor {string} shows a quote bar before {string}")]
fn quote_bar(world: &mut SiteWorld, name: String, text: String) {
    let script = in_editor(
        &name,
        &[("text", js(&text))],
        "const line = lineWith(text);
         if (!line) return 'no line shows it; ' + showing();
         if (!line.classList.contains('cm-live-quote'))
           return `its line is ${label(line)}, without cm-live-quote`;
         const s = getComputedStyle(line);
         const before = getComputedStyle(line, '::before').content;
         return (parseFloat(s.borderLeftWidth) > 0 && s.borderLeftStyle !== 'none')
           || s.boxShadow !== 'none'
           || (before !== 'none' && before !== 'normal')
           || 'its line has no left border, box shadow or ::before';",
    );
    holds_briefly(
        browser(world),
        &format!("the editor {name:?} shows no quote bar before {text:?}"),
        &script,
    );
}

/// A horizontal rule is drawn as a visible separator.
#[then(expr = "the editor {string} shows a rule")]
fn rule(world: &mut SiteWorld, name: String) {
    let script = in_editor(
        &name,
        &[],
        "const rule = [...content.querySelectorAll('hr, [role=separator]')]
           .find((r) => r.getBoundingClientRect().width > 0);
         return !!rule || 'there is no visible hr or separator; ' + showing();",
    );
    holds_briefly(
        browser(world),
        &format!("the editor {name:?} shows no rule"),
        &script,
    );
}

/// The line showing `code` is a code block line in a monospace font.
#[then(expr = "the editor {string} shows a code block with {string}")]
fn code_block(world: &mut SiteWorld, name: String, code: String) {
    let script = in_editor(
        &name,
        &[("code", js(&code))],
        "const line = lineWith(code);
         if (!line) return 'no line shows it; ' + showing();
         if (!line.classList.contains('cm-live-code'))
           return `its line is ${label(line)}, without cm-live-code`;
         const el = textNode(line, code)?.parentElement || line;
         return monospace(el) || `it is in ${getComputedStyle(el).fontFamily}`;",
    );
    holds_briefly(
        browser(world),
        &format!("the editor {name:?} shows no code block with {code:?}"),
        &script,
    );
}

// Then: task checkboxes.

/// The checkbox of `item` is drawn and passes `test` (given `box`).
fn checkbox_is(world: &SiteWorld, item: &str, name: &str, what: &str, test: &str) {
    let script = in_editor(
        name,
        &[("item", js(item))],
        &format!(
            "const box = checkbox(item);
             if (!box) return 'no line showing it has a checkbox; ' + showing();
             {test}"
        ),
    );
    holds_briefly(
        browser(world),
        &format!("the checkbox of {item:?} in {name:?} {what}"),
        &script,
    );
}

/// The task's checkbox is checked.
#[then(expr = "the checkbox of {string} in {string} is ticked")]
fn ticked(world: &mut SiteWorld, item: String, name: String) {
    checkbox_is(
        world,
        &item,
        &name,
        "is not ticked",
        "return box.checked || 'it is not checked';",
    );
}

/// The task's checkbox is not checked.
#[then(expr = "the checkbox of {string} in {string} is not ticked")]
fn not_ticked(world: &mut SiteWorld, item: String, name: String) {
    checkbox_is(
        world,
        &item,
        &name,
        "is ticked",
        "return !box.checked || 'it is checked';",
    );
}

/// The checkbox's accessible name is `expected`, white space aside.
#[then(expr = "the checkbox of {string} in {string} is named {string}")]
fn checkbox_named(world: &mut SiteWorld, item: String, name: String, expected: String) {
    checkbox_is(
        world,
        &item,
        &name,
        &format!("is not named {expected:?}"),
        &format!(
            "const byIds = (box.getAttribute('aria-labelledby') || '').split(/\\s+/)
               .map((id) => document.getElementById(id)?.textContent || '').join(' ');
             const named = clean(box.getAttribute('aria-label')) || clean(byIds)
               || clean([...(box.labels || [])].map((l) => l.textContent).join(' '))
               || clean(box.title);
             return named === {} || 'its name is ' + JSON.stringify(named);",
            js(&expected)
        ),
    );
}

// Then: images.

/// An image with the alt text `alt` is drawn and loads.
#[then(expr = "the editor {string} soon shows an image named {string}")]
fn image(world: &mut SiteWorld, name: String, alt: String) {
    let script = in_editor(
        &name,
        &[("alt", js(&alt))],
        "const all = content ? [...content.querySelectorAll('img')] : [];
         const img = all.find((i) => (i.getAttribute('alt') || i.getAttribute('aria-label')) === alt);
         if (!img) return 'its images are named '
           + JSON.stringify(all.map((i) => i.getAttribute('alt'))) + '; ' + showing();
         return (img.complete && img.naturalWidth > 0) || 'it has not loaded ' + img.src;",
    );
    holds_within(
        browser(world),
        PATIENCE,
        &format!("the editor {name:?} shows no image named {alt:?}"),
        &script,
    );
}

/// A missing-image placeholder shows both the alt text and the address.
#[then(expr = "the editor {string} soon shows a placeholder naming {string} and {string}")]
fn image_placeholder(world: &mut SiteWorld, name: String, alt: String, address: String) {
    let script = in_editor(
        &name,
        &[("alt", js(&alt)), ("address", js(&address))],
        "const all = content ? [...content.querySelectorAll('.cm-live-image-missing')] : [];
         if (!all.length) return 'there is no .cm-live-image-missing; ' + showing();
         return all.some((p) => clean(p.innerText).includes(alt)
             && clean(p.innerText).includes(address))
           || 'its placeholders show ' + JSON.stringify(all.map((p) => clean(p.innerText)));",
    );
    holds_within(
        browser(world),
        PATIENCE,
        &format!("the editor {name:?} shows no placeholder naming {alt:?} and {address:?}"),
        &script,
    );
}

/// Neither the page's resource timings nor its elements show a request
/// to `host` or a subdomain of it.
#[then(expr = "the browser made no request to {string}")]
fn no_request(world: &mut SiteWorld, host: String) {
    let browser = browser(world);
    browser.settle();
    let script = format!(
        "(async () => {{
          const host = {host};
          await new Promise((done) => {{
            const late = setTimeout(done, 250);
            requestAnimationFrame(() => requestAnimationFrame(() => {{ clearTimeout(late); done(); }}));
          }});
          const to = (u) => {{
            try {{
              const h = new URL(u, location.href).hostname;
              return h === host || h.endsWith('.' + host);
            }} catch {{ return false; }}
          }};
          const hits = performance.getEntriesByType('resource').map((e) => e.name).filter(to);
          for (const el of document.querySelectorAll(
              'img[src], source[src], source[srcset], link[href], script[src], iframe[src]')) {{
            const u = el.currentSrc || el.src || el.href || el.srcset;
            if (u && to(u)) hits.push(`${{u}} (an ${{el.tagName.toLowerCase()}})`);
          }}
          return hits.length === 0 || 'it asked for ' + hits.join(', ');
        }})()",
        host = js(&host)
    );
    let mut last = String::new();
    match outcome(browser, &script, &mut last) {
        Ok(true) => {}
        Ok(false) => panic!("the browser made a request to {host:?}: {last}"),
        Err(e) => panic!("could not list the page's requests: {e}"),
    }
}

// Then: tables.

/// A drawn table has the two header cells, in that order.
#[then(expr = "the editor {string} shows a table with the header cells {string} and {string}")]
fn table_header(world: &mut SiteWorld, name: String, first: String, second: String) {
    let script = in_editor(
        &name,
        &[("a", js(&first)), ("b", js(&second))],
        "const tables = content ? [...content.querySelectorAll('table')] : [];
         if (!tables.length) return 'there is no table; ' + showing();
         const heads = tables.map((t) => [...t.querySelectorAll('th')].map((c) => clean(c.innerText)));
         return heads.some((h) => h.indexOf(a) >= 0 && h.indexOf(b, h.indexOf(a) + 1) > 0)
           || 'its header cells are ' + JSON.stringify(heads);",
    );
    holds_briefly(
        browser(world),
        &format!("the editor {name:?} shows no table headed {first:?} and {second:?}"),
        &script,
    );
}

/// A drawn table has a row with the two body cells, in that order.
#[then(expr = "the editor {string} shows a table row {string} and {string}")]
fn table_row(world: &mut SiteWorld, name: String, first: String, second: String) {
    let script = in_editor(
        &name,
        &[("a", js(&first)), ("b", js(&second))],
        "const rows = content ? [...content.querySelectorAll('table tr')] : [];
         if (!rows.length) return 'there is no table; ' + showing();
         const cells = rows.map((r) => [...r.querySelectorAll('td')].map((c) => clean(c.innerText)));
         return cells.some((c) => c.indexOf(a) >= 0 && c.indexOf(b, c.indexOf(a) + 1) > 0)
           || 'its rows are ' + JSON.stringify(cells);",
    );
    holds_briefly(
        browser(world),
        &format!("the editor {name:?} shows no table row {first:?} and {second:?}"),
        &script,
    );
}

/// Every cell of column `column` (from 1) of the editor's table has the
/// computed `text-align` of `align`.
#[then(expr = "the column {int} of the table in {string} is aligned {string}")]
fn column_aligned(world: &mut SiteWorld, column: usize, name: String, align: String) {
    let script = in_editor(
        &name,
        &[("column", column.to_string()), ("align", js(&align))],
        "const table = content && content.querySelector('table');
         if (!table) return 'there is no table; ' + showing();
         const same = { left: ['left', 'start'], right: ['right', 'end'],
           center: ['center', '-webkit-center'] }[align] || [align];
         const found = [...table.rows].map((r) => r.cells[column - 1])
           .map((c) => c ? getComputedStyle(c).textAlign : 'no cell');
         return found.every((a) => same.includes(a)) || 'its cells are aligned ' + found.join(', ');",
    );
    holds_briefly(
        browser(world),
        &format!("the column {column} of the table in {name:?} is not aligned {align}"),
        &script,
    );
}

/// The table scrolls inside an element of its own, and neither the
/// editor nor the page scrolls sideways.
#[then(expr = "the table in {string} scrolls sideways")]
fn table_scrolls(world: &mut SiteWorld, name: String) {
    let script = in_editor(
        &name,
        &[],
        "const table = content && content.querySelector('table');
         if (!table) return 'there is no table; ' + showing();
         let box = table;
         while (box && box !== content) {
           const o = getComputedStyle(box).overflowX;
           if ((o === 'auto' || o === 'scroll') && box.scrollWidth > box.clientWidth + 1) break;
           box = box.parentElement;
         }
         if (!box || box === content)
           return `nothing between the table (${table.scrollWidth}px wide) and the editor scrolls`;
         const scroller = wrap.querySelector('.cm-scroller');
         if (scroller && scroller.scrollWidth > scroller.clientWidth + 1)
           return 'the editor itself scrolls sideways';
         const page = document.documentElement;
         return page.scrollWidth <= page.clientWidth + 1 || 'the page scrolls sideways';",
    );
    holds_briefly(
        browser(world),
        &format!("the table in {name:?} does not scroll sideways on its own"),
        &script,
    );
}

// Then: the field's value, the theme, the cursor.

/// The field's value is one of two texts, where `\n` stands for a line
/// break.
#[then(expr = "the input {string} holds either {string} or {string}")]
fn input_holds_either(world: &mut SiteWorld, name: String, first: String, second: String) {
    let held = browser(world).eval(&format!(
        "(() => {{ const el = {find}; return el ? el.value : null; }})()",
        find = labelled(&name)
    ));
    let (first, second) = (unescape(&first), unescape(&second));
    assert!(
        held == first.as_str() || held == second.as_str(),
        "the input {name:?} holds {held}, neither {first:?} nor {second:?}"
    );
}

/// The field's value is exactly the doc string, without the line break
/// that ends the doc string's last line.
#[then(expr = "the input {string} holds:")]
fn input_holds_text(world: &mut SiteWorld, step: &Step, name: String) {
    let text = docstring(step);
    let expected = text.strip_suffix('\n').unwrap_or(&text);
    let held = browser(world).eval(&format!(
        "(() => {{ const el = {find}; return el ? el.value : null; }})()",
        find = labelled(&name)
    ));
    assert_eq!(held, expected, "the input {name:?}");
}

/// The keyboard focus has left the editor of `name`: it is somewhere
/// else on the page, or nowhere.
#[then(expr = "the focus is not in the editor {string}")]
fn focus_not_in_editor(world: &mut SiteWorld, name: String) {
    let script = in_editor(
        &name,
        &[],
        "const a = document.activeElement;
         return !wrap.contains(a) || 'the focus is still in it, on '
           + a.tagName.toLowerCase() + [...a.classList].map((c) => '.' + c).join('');",
    );
    holds_briefly(
        browser(world),
        &format!("the focus is in the editor {name:?}"),
        &script,
    );
}

/// The editor of `name` shows `CodeMirror`'s find and replace panel.
#[then(expr = "the editor {string} shows its search panel")]
fn search_panel(world: &mut SiteWorld, name: String) {
    let script = in_editor(
        &name,
        &[],
        "const panel = wrap.querySelector('.cm-search');
         return visible(panel) || 'there is no visible .cm-search; ' + showing();",
    );
    holds_briefly(
        browser(world),
        &format!("the editor {name:?} shows no search panel"),
        &script,
    );
}

/// Every code block line and every table cell has a dark background.
#[then(expr = "the code blocks and tables in the editor {string} are dark")]
fn blocks_dark(world: &mut SiteWorld, name: String) {
    let script = in_editor(
        &name,
        &[],
        "const code = content ? [...content.querySelectorAll('.cm-live-code')] : [];
         const cells = content ? [...content.querySelectorAll('table th, table td')] : [];
         if (!code.length) return 'no line is .cm-live-code';
         if (!cells.length) return 'there is no table';
         const light = [...code, ...cells].filter((e) => !dark(e));
         return !light.length || 'these are light: '
           + light.map((e) => label(e) + ' ' + JSON.stringify(clean(e.innerText))).join(', ');",
    );
    holds_briefly(
        browser(world),
        &format!("the code blocks and tables in the editor {name:?} are not all dark"),
        &script,
    );
}

/// The editor's cursor is a bare cursor at the end of line `line`.
#[then(expr = "the cursor of {string} is at the end of line {int}")]
fn cursor_at_end_of_line(world: &mut SiteWorld, name: String, line: usize) {
    holds_now(
        browser(world),
        &name,
        &format!("the cursor of {name:?} is not at the end of line {line}"),
        &cursor_at_end(&name, line),
    );
}

// Then: speed.

/// Absolute floor, in milliseconds, under which a long document's
/// average transaction time never fails a ratio check: below it the
/// measurement is noise.
const SPEED_FLOOR_MS: f64 = 0.5;

/// Runs `measure` (the body of an async function, see [`in_editor`]) in
/// the editor of `name` twice: first with the document cut down to its
/// first `short_lines` lines, then with the whole document back. `measure`
/// receives `view` and must return the average time of the transactions
/// it timed, in milliseconds. The long average must be at most `ratio`
/// times the short one (or under [`SPEED_FLOOR_MS`]), so the cost of a
/// transaction does not grow with the length of the document.
fn average_ratio(
    world: &SiteWorld,
    name: &str,
    what: &str,
    short_lines: usize,
    ratio: f64,
    measure: &str,
) {
    let browser = browser(world);
    wait_for_editor(browser, name);
    let body = format!(
        "const view = await editorView();
         const measure = async (view) => {{ {measure} }};
         const full = view.state.doc.toString();
         const lines = view.state.doc.lines;
         if (lines <= {short_lines}) return `the editor has only ${{lines}} lines`;
         const cut = view.state.doc.line({short_lines}).to;
         view.dispatch({{ changes: {{ from: cut, to: view.state.doc.length }} }});
         const short = await measure(view);
         view.dispatch({{ changes: {{ from: 0, to: view.state.doc.length, insert: full }} }});
         const long = await measure(view);
         return JSON.stringify({{ short, long, lines }});"
    );
    let script = in_editor(name, &[], &body);
    let value = browser
        .tab
        .evaluate(&script, true)
        .unwrap_or_else(|e| panic!("{what}: the page could not run the check: {e:#}"))
        .value
        .unwrap_or_default();
    let Some(text) = value.as_str() else {
        panic!("{what}: the check gave {value}");
    };
    let Ok(times) = serde_json::from_str::<serde_json::Value>(text) else {
        panic!("{what}: {text}");
    };
    let (short, long) = (
        times["short"].as_f64().unwrap(),
        times["long"].as_f64().unwrap(),
    );
    let lines = times["lines"].as_u64().unwrap();
    println!(
        "{what}: {short:.3} ms on average in {short_lines} lines, {long:.3} ms in {lines} lines"
    );
    assert!(
        long < SPEED_FLOOR_MS || long <= short * ratio,
        "{what}: {long:.3} ms on average in {lines} lines, more than {ratio} times the \
         {short:.3} ms in {short_lines} lines (and over {SPEED_FLOOR_MS} ms)"
    );
}

/// Moves the cursor of `name` from the start of line 1 down `count`
/// lines, one selection-only transaction per line dispatched through the
/// `CodeMirror` view, and compares the average time of a transaction in
/// the whole document with that in its first `short_lines` lines.
#[then(
    expr = "moving the cursor of {string} down {int} lines one at a time costs no more than {float} times as much as in its first {int} lines"
)]
fn cursor_moves_quick(
    world: &mut SiteWorld,
    name: String,
    count: usize,
    ratio: f64,
    short_lines: usize,
) {
    let measure = format!(
        "const n = {count};
         if (view.state.doc.lines <= n) return `the editor has only ${{view.state.doc.lines}} lines`;
         view.dispatch({{ selection: {{ anchor: 0 }} }});
         const start = performance.now();
         for (let i = 2; i <= n + 1; i += 1) {{
           view.dispatch({{ selection: {{ anchor: view.state.doc.line(i).from }} }});
         }}
         return (performance.now() - start) / n;"
    );
    average_ratio(
        world,
        &name,
        &format!("moving the cursor of {name:?} down {count} lines"),
        short_lines,
        ratio,
        &measure,
    );
}

/// Inserts `count` characters at the start of line `line` of `name`, one
/// transaction per character, each at the same position, through the
/// `CodeMirror` view, and compares the average time of a transaction in
/// the whole document with that in its first `short_lines` lines.
#[then(
    expr = "typing {int} characters at line {int} of {string} one at a time costs no more than {float} times as much as in its first {int} lines"
)]
fn typing_quick(
    world: &mut SiteWorld,
    count: usize,
    line: usize,
    name: String,
    ratio: f64,
    short_lines: usize,
) {
    let measure = format!(
        "const n = {count};
         const at = view.state.doc.line({line}).from;
         view.dispatch({{ selection: {{ anchor: at }} }});
         const start = performance.now();
         for (let i = 0; i < n; i += 1) {{
           view.dispatch({{ changes: {{ from: at, insert: 'x' }}, selection: {{ anchor: at + 1 }},
             userEvent: 'input.type' }});
         }}
         return (performance.now() - start) / n;"
    );
    average_ratio(
        world,
        &name,
        &format!("typing {count} characters into {name:?}"),
        short_lines,
        ratio,
        &measure,
    );
}

// Editors swapped out of the page.

/// Notes, in the page, every `CodeMirror` editor element it holds now, for
/// [`noted_editors_gone`].
#[when("I note the editors on the page")]
fn note_editors(world: &mut SiteWorld) {
    let noted = browser(world).eval(
        "(() => {
           window.motabhaiNotedEditors = [...document.querySelectorAll('.cm-editor')];
           return window.motabhaiNotedEditors.length;
         })()",
    );
    assert!(
        noted.as_u64().is_some_and(|n| n > 0),
        "the page has no editor to note: {noted}"
    );
}

/// Every editor noted by [`note_editors`] that has left the page has been
/// destroyed. `CodeMirror`'s `destroy()` removes the view's element from
/// its parent, so a swapped-out editor that still sits in its old (now
/// detached) wrapper was left alive, its listeners still registered.
#[then("the editors swapped out of the page have been destroyed")]
fn noted_editors_gone(world: &mut SiteWorld) {
    let script = "(() => {
           const noted = window.motabhaiNotedEditors;
           if (!noted) return 'no editors were noted';
           const gone = noted.filter((e) => !e.isConnected);
           if (!gone.length) return 'no noted editor has left the page';
           const alive = gone.filter((e) => e.parentNode);
           return !alive.length || `${alive.length} of the ${gone.length} editors swapped out`
             + ' are not destroyed';
         })()";
    holds_briefly(browser(world), "the swapped-out editors", script);
}
