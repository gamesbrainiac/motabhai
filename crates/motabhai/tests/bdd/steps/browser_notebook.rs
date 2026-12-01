//! Browser steps for the notebook cell editor
//! (`features/browser/notebook.feature`).
//!
//! Shared helpers (the page, evaluating scripts, clicking at a point,
//! pressing keys, polling with `wait_for`) live in `browser.rs`, and the
//! checks that something stays absent in `browser_slash.rs`.
//!
//! # Vocabulary
//!
//! A cell is named by its 1-based position on the page, in document order
//! (not by `data-cell`, which counts from 0 and is renumbered by actions).
//!
//! - `I put the cursor in cell <n>`: focuses the cell's editor, cursor at
//!   the end of its text.
//! - `I type "<text>" into cell <n>`: focuses the cell's editor, selects
//!   what it holds and types over it, key by key.
//! - `I press "<keys>" in cell <n>`: as `I press`, after putting the
//!   cursor in the cell unless the focus is already in it.
//! - `I click "<name>" on cell <n>`: clicks the visible button of that
//!   cell named `<name>` (its `aria-label`, `title` or text).
//! - `there are <n> cells` (polls).
//! - `cell <n> is a Markdown|code|raw cell` (polls).
//! - `cell <n> holds "<text>"` (polls; the hidden textarea's value).
//! - `cell <n> shows "<text>"` (polls; what the editor shows, as people
//!   see it, so live Markdown is rendered).
//! - `cell <n> shows the hint "<text>"`.
//! - `cell <n> has no toolbar` (holds for a moment).
//! - `the text "<text>" in cell <n> is in the keyword colour`.
//! - `the cursor is in cell <n>` (polls; the focus is inside the cell).
//! - `the output of cell <n> shows "<text>"` (polls).
//! - `the output of cell <n> is not editable`.
//! - `the output of cell <n> is marked "<text>"` / `is not marked "<text>"`
//!   (the second holds for a moment).
//! - `cell <n> is marked "<text>"` (a tag anywhere in the cell).
//! - `the output of cell <n> has an image that has loaded`.
//! - `cell <n> is a plain text area` (no editor, a visible textarea).
//! - `the focus has left cell <n>`.
//! - `the first line of cell <n> starts with white space`.
//! - `I choose the format "<name>"`: clicks the radio of that label in the
//!   New page form's Format fieldset (the form posts again to re-render).
//! - `I choose the notebook file "<file>"`: a file of the site in the
//!   New page form's Notebook file input.
//! - `the page title is not "<text>"`, which also fails when a dialog is
//!   blocking the page.
//!
//! # What the steps expect of the page
//!
//! The markup contract of the notebook edit page (design D5, D6):
//!
//! - **Cells.** Each cell is a `section.cell` with `data-kind` of
//!   `markdown`, `code` or `raw` and an `aria-label` of `Markdown cell N`,
//!   `Code cell N` or `Raw cell N`, where N is its position from 1 (kept
//!   up to date when cells move). It holds a textarea named
//!   `_cells.n.source`, the form's value, and, for the kinds with an
//!   editor (`data-editor="markdown"` or `"code"`), a `.code-editor`
//!   as the textarea's next sibling, as for every other editor. A raw
//!   cell's textarea has no `data-editor` and stays a visible plain textarea.
//! - **The editors** are the admin's `CodeMirror` editors. The Markdown
//!   editor has a toolbar (`.editor-toolbar`), live preview, the slash
//!   menu and the hint (`.cm-placeholder`) as everywhere. The code editor
//!   has none of these; its text is coloured by `var(--syn-tag)` for
//!   keywords. The view is reached by `EditorView.findFromDOM`, as in
//!   `browser_editor.rs`.
//! - **Outputs.** `div.cell-output` inside the cell's section, holding the
//!   rendered outputs (no form controls, no `contenteditable`). A stale
//!   mark is `<span class="tag stale">Out of date</span>` inside it, and
//!   shows as soon as the editor's text differs from the source of the
//!   file's cell (the textarea's `data-original`, so it holds across cell
//!   actions, which re-render the form from unsaved text); a
//!   cell with source and no outputs has `<span class="tag
//!   not-run">Not run</span>`. The marks are visible text.
//! - **Buttons.** In each cell, `button`s with an `aria-label`: "Add
//!   Markdown cell below", "Add code cell below", "Move up", "Move down",
//!   "Delete", "Switch to Markdown" (code and raw cells), "Switch to code"
//!   (Markdown cells). An empty notebook has "Add Markdown cell" and "Add
//!   code cell" outside any cell, reached with the plain `I click`.
//! - **Keyboard.** With the focus in a cell's editor, Ctrl/Cmd+Shift+`ArrowUp`
//!   and `ArrowDown` move the cell (both Ctrl and Cmd are bound).

use std::time::{Duration, Instant};

use cucumber::{then, when};

use super::browser::{Browser, PATIENCE, browser, js, middle, press_keys, wait_for};
use super::browser_slash::stays;
use crate::SiteWorld;

/// Script prelude defining `cell`, the section of cell `n` (1-based), or
/// returning a description from the enclosing function when it is missing.
fn prelude(n: usize) -> String {
    format!(
        "const sections = [...document.querySelectorAll('section.cell')];
         const cell = sections[{n} - 1];
         if (!cell) return 'there is no cell {n}: the page has ' + sections.length + ' cells';
         // The cell's editor element: the code editor after the textarea, or
         // the textarea itself for a raw cell.
         const area = cell.querySelector('textarea');
         const editor = area && area.nextElementSibling
           && area.nextElementSibling.classList.contains('code-editor')
           ? area.nextElementSibling : null;
         const clean = (t) => String(t ?? '').replace(/\\u00a0/g, ' ')
           .replace(/[\\u200b\\u200c\\u200d\\ufeff]/g, '').replace(/\\s+/g, ' ').trim();
         const visible = (el) => !!el && el.getClientRects().length > 0
           && getComputedStyle(el).visibility !== 'hidden';"
    )
}

/// A script running `body` for cell `n` (see [`prelude`]); `body` returns
/// `true` when the check holds and otherwise a description.
fn on_cell(n: usize, body: &str) -> String {
    format!(
        "(async () => {{ {} try {{ {body} }} catch (e) {{ return 'error: ' + (e && e.stack || e); }} }})()",
        prelude(n)
    )
}

/// Script that puts the cursor at the end of cell `n`'s editor and
/// focuses it, unless `only_if_outside` and the focus is already in it.
fn focus_cell(n: usize, only_if_outside: bool) -> String {
    on_cell(
        n,
        &format!(
            "if ({only_if_outside} && cell.contains(document.activeElement)) return true;
             if (!editor) {{
               area.focus();
               area.setSelectionRange(area.value.length, area.value.length);
               return document.activeElement === area || 'the textarea did not take the focus';
             }}
             const entry = document.querySelector('script[type=module][src*=\"/admin.js\"]');
             if (!entry) return 'the page loads no admin.js';
             const cm = await import(new URL('vendor/codemirror.js', entry.src).href);
             const view = cm.EditorView.findFromDOM(editor.querySelector('.cm-editor') || editor);
             if (!view) return 'cell {n} has no editor';
             view.dispatch({{ selection: {{ anchor: view.state.doc.length }}, scrollIntoView: true }});
             view.focus();
             return cell.contains(document.activeElement) || 'the editor did not take the focus';"
        ),
    )
}

/// Runs a check script until it gives `true`, failing after [`PATIENCE`]
/// with `what` and the last description.
fn soon(browser: &Browser, what: &str, script: &str) {
    let start = Instant::now();
    loop {
        let last = match browser.try_eval(script) {
            Some(serde_json::Value::Bool(true)) => return,
            Some(serde_json::Value::String(s)) if s.starts_with("error: ") => {
                panic!("{what}: the check failed in the page: {s}")
            }
            Some(serde_json::Value::String(s)) => s,
            Some(other) => format!("the check gave {other}"),
            None => "the page could not run the check".into(),
        };
        assert!(start.elapsed() < PATIENCE, "{what}: {last}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Waits for cell `n`'s editor to exist, then focuses it.
fn put_cursor(browser: &Browser, n: usize, only_if_outside: bool) {
    soon(
        browser,
        &format!("could not put the cursor in cell {n}"),
        &focus_cell(n, only_if_outside),
    );
}

// When.

#[when(expr = "I put the cursor in cell {int}")]
fn cursor_in_cell(world: &mut SiteWorld, n: usize) {
    put_cursor(browser(world), n, false);
}

#[when(expr = "I type {string} into cell {int}")]
fn type_into_cell(world: &mut SiteWorld, text: String, n: usize) {
    let browser = browser(world);
    put_cursor(browser, n, false);
    // Selected through the editor's own state: the browser's "select all"
    // over several lines is not reliable.
    let selected = browser.eval(&on_cell(
        n,
        "if (!editor) { area.select(); return true; }
         const entry = document.querySelector('script[type=module][src*=\"/admin.js\"]');
         const cm = await import(new URL('vendor/codemirror.js', entry.src).href);
         const view = cm.EditorView.findFromDOM(editor.querySelector('.cm-editor') || editor);
         if (!view) return 'cell ' + 'has no editor';
         view.dispatch({ selection: { anchor: 0, head: view.state.doc.length } });
         return true;",
    ));
    assert_eq!(selected, true, "could not select the text of cell {n}");
    // Deleted first: typed over a selection that spans lines, the first key
    // leaves a stray line break in the headless browser.
    press_keys(browser, "Backspace");
    browser
        .tab
        .type_str(&text)
        .unwrap_or_else(|e| panic!("could not type into cell {n}: {e:#}"));
}

#[when(expr = "I press {string} in cell {int}")]
fn press_in_cell(world: &mut SiteWorld, keys: String, n: usize) {
    let browser = browser(world);
    put_cursor(browser, n, true);
    press_keys(browser, &keys);
}

#[when(expr = "I click {string} on cell {int}")]
fn click_on_cell(world: &mut SiteWorld, name: String, n: usize) {
    let browser = browser(world);
    let find = format!(
        "(() => {{
          const cell = [...document.querySelectorAll('section.cell')][{n} - 1];
          if (!cell) return null;
          const clean = (t) => (t || '').replace(/\\s+/g, ' ').trim();
          return [...cell.querySelectorAll('button, [role=button]')].find((b) =>
            b.getClientRects().length && b.checkVisibility() && !b.disabled
            && [b.innerText, b.getAttribute('aria-label'), b.title].some((t) => clean(t) === {name})
          ) || null;
        }})()",
        name = js(&name)
    );
    let point = middle(browser, &find, &format!("a button {name:?} on cell {n}"));
    browser
        .tab
        .click_point(point)
        .unwrap_or_else(|e| panic!("could not click {name:?} on cell {n}: {e:#}"));
}

// Then.

#[then(expr = "there are {int} cells")]
fn cell_count(world: &mut SiteWorld, count: usize) {
    soon(
        browser(world),
        &format!("the page does not have {count} cells"),
        &format!(
            "(() => {{ const k = document.querySelectorAll('section.cell').length;
              return k === {count} || 'it has ' + k; }})()"
        ),
    );
}

#[then(expr = "cell {int} is a {word} cell")]
fn cell_kind(world: &mut SiteWorld, n: usize, kind: String) {
    let kind = kind.to_lowercase();
    let label = match kind.as_str() {
        "markdown" => "Markdown",
        "code" => "Code",
        "raw" => "Raw",
        other => panic!("unknown kind of cell {other:?}"),
    };
    soon(
        browser(world),
        &format!("cell {n} is not a {kind} cell"),
        &on_cell(
            n,
            &format!(
                "const aria = cell.getAttribute('aria-label');
                 return (cell.dataset.kind === {kind} && aria === '{label} cell {n}')
                   || 'it has data-kind ' + cell.dataset.kind + ' and the label ' + aria;",
                kind = js(&kind)
            ),
        ),
    );
}

#[then(expr = "cell {int} holds {string}")]
fn cell_holds(world: &mut SiteWorld, n: usize, text: String) {
    soon(
        browser(world),
        &format!("cell {n} does not hold {text:?}"),
        &on_cell(
            n,
            &format!(
                "return area.value === {text} || 'it holds ' + JSON.stringify(area.value);",
                text = js(&text)
            ),
        ),
    );
}

#[then(expr = "cell {int} shows {string}")]
fn cell_shows(world: &mut SiteWorld, n: usize, text: String) {
    soon(
        browser(world),
        &format!("cell {n} does not show {text:?}"),
        &on_cell(
            n,
            &format!(
                "const content = editor && editor.querySelector('.cm-content');
                 if (!content) return 'it has no editor yet';
                 return clean(content.innerText).includes(clean({text}))
                   || 'it shows ' + JSON.stringify(clean(content.innerText));",
                text = js(&text)
            ),
        ),
    );
}

#[then(expr = "cell {int} shows the hint {string}")]
fn cell_hint(world: &mut SiteWorld, n: usize, text: String) {
    soon(
        browser(world),
        &format!("cell {n} does not show the hint {text:?}"),
        &on_cell(
            n,
            &format!(
                "const hint = editor && editor.querySelector('.cm-content .cm-placeholder');
                 return (hint && clean(hint.textContent) === {text})
                   || 'its hint is ' + JSON.stringify(hint ? clean(hint.textContent) : null);",
                text = js(&text)
            ),
        ),
    );
}

#[then(expr = "cell {int} has no toolbar")]
fn cell_no_toolbar(world: &mut SiteWorld, n: usize) {
    let browser = browser(world);
    soon(
        browser,
        &format!("cell {n} has no editor"),
        &on_cell(
            n,
            "return (editor && editor.querySelector('.cm-content')) ? true : 'it has no editor yet';",
        ),
    );
    let script = on_cell(
        n,
        "return !cell.querySelector('.editor-toolbar') || 'it has a toolbar';",
    );
    stays(&format!("cell {n} has a toolbar"), || {
        browser.try_eval(&script).is_some_and(|v| v == true)
    });
}

#[then(expr = "the text {string} in cell {int} is in the keyword colour")]
fn keyword_colour(world: &mut SiteWorld, text: String, n: usize) {
    soon(
        browser(world),
        &format!("{text:?} in cell {n} is not in the keyword colour"),
        &on_cell(
            n,
            &format!(
                "const content = editor && editor.querySelector('.cm-content');
                 if (!content) return 'it has no editor yet';
                 const walker = document.createTreeWalker(content, NodeFilter.SHOW_TEXT);
                 let holder = null;
                 for (let t = walker.nextNode(); t; t = walker.nextNode()) {{
                   if (clean(t.data) === {text}) {{ holder = t.parentElement; break; }}
                 }}
                 if (!holder) return 'the editor shows ' + JSON.stringify(clean(content.innerText));
                 const probe = document.createElement('span');
                 probe.style.color = 'var(--syn-tag)';
                 editor.append(probe);
                 const keyword = getComputedStyle(probe).color;
                 probe.remove();
                 const colour = getComputedStyle(holder).color;
                 return colour === keyword || 'it is in ' + colour + ', not ' + keyword;",
                text = js(&text)
            ),
        ),
    );
}

#[then(expr = "the cursor is in cell {int}")]
fn cursor_is_in_cell(world: &mut SiteWorld, n: usize) {
    soon(
        browser(world),
        &format!("the cursor is not in cell {n}"),
        &on_cell(
            n,
            "const a = document.activeElement;
             if (cell.contains(a)) return true;
             const at = sections.findIndex((s) => s.contains(a));
             return at < 0 ? 'the focus is on ' + (a ? a.tagName.toLowerCase() : 'nothing')
               : 'the focus is in cell ' + (at + 1);",
        ),
    );
}

#[then(expr = "the output of cell {int} shows {string}")]
fn output_shows(world: &mut SiteWorld, n: usize, text: String) {
    soon(
        browser(world),
        &format!("the output of cell {n} does not show {text:?}"),
        &on_cell(
            n,
            &format!(
                "const out = cell.querySelector('.cell-output');
                 if (!out) return 'the cell has no output';
                 return clean(out.innerText).includes(clean({text}))
                   || 'it shows ' + JSON.stringify(clean(out.innerText));",
                text = js(&text)
            ),
        ),
    );
}

#[then(expr = "the output of cell {int} is not editable")]
fn output_not_editable(world: &mut SiteWorld, n: usize) {
    let browser = browser(world);
    soon(
        browser,
        &format!("the output of cell {n} is there"),
        &on_cell(
            n,
            "return !!cell.querySelector('.cell-output') || 'no output';",
        ),
    );
    let script = on_cell(
        n,
        "const out = cell.querySelector('.cell-output');
         const control = out.querySelector('input, textarea, select, [contenteditable]');
         return !control || 'it holds a ' + control.tagName.toLowerCase();",
    );
    assert_eq!(
        browser.eval(&script),
        true,
        "the output of cell {n} is editable"
    );
}

/// Script finding the marks (`.tag`) of `scope` of cell `n` and checking
/// whether one reads `text`.
fn marked(n: usize, scope: &str, text: &str) -> String {
    on_cell(
        n,
        &format!(
            "const root = {scope};
             if (!root) return 'there is no such part of the cell';
             const tags = [...root.querySelectorAll('.tag')].filter(visible)
               .map((t) => clean(t.innerText));
             return tags.includes({text}) || 'its marks are ' + JSON.stringify(tags);",
            text = js(text)
        ),
    )
}

#[then(expr = "the output of cell {int} is marked {string}")]
fn output_marked(world: &mut SiteWorld, n: usize, text: String) {
    soon(
        browser(world),
        &format!("the output of cell {n} is not marked {text:?}"),
        &marked(n, "cell.querySelector('.cell-output')", &text),
    );
}

#[then(expr = "the output of cell {int} is not marked {string}")]
fn output_not_marked(world: &mut SiteWorld, n: usize, text: String) {
    let browser = browser(world);
    // The output must be there, or the check would pass for no reason.
    soon(
        browser,
        &format!("the output of cell {n} is there"),
        &on_cell(
            n,
            "return !!cell.querySelector('.cell-output') || 'no output';",
        ),
    );
    let script = marked(n, "cell.querySelector('.cell-output')", &text);
    stays(
        &format!("the output of cell {n} is marked {text:?}"),
        || browser.try_eval(&script).is_some_and(|v| v != true),
    );
}

#[then(expr = "cell {int} is marked {string}")]
fn cell_marked(world: &mut SiteWorld, n: usize, text: String) {
    soon(
        browser(world),
        &format!("cell {n} is not marked {text:?}"),
        &marked(n, "cell", &text),
    );
}

#[then(expr = "the output of cell {int} has an image that has loaded")]
fn output_image(world: &mut SiteWorld, n: usize) {
    soon(
        browser(world),
        &format!("the output of cell {n} has no loaded image"),
        &on_cell(
            n,
            "const images = [...cell.querySelectorAll('.cell-output img')];
             if (!images.length) return 'it has no image';
             return images.some((i) => i.complete && i.naturalWidth > 0)
               || 'its images have not loaded: ' + JSON.stringify(images.map((i) => i.src));",
        ),
    );
}

#[then(expr = "the page title is not {string}")]
fn page_title_is_not(world: &mut SiteWorld, title: String) {
    let browser = browser(world);
    browser.settle();
    // Output scripts that would run have run by now; a dialog they opened
    // would have blocked the script below until it timed out.
    wait_for("the page to answer", || browser.try_eval("1").is_some());
    stays(&format!("the page title is {title:?}"), || {
        browser
            .try_eval("document.title")
            .is_some_and(|t| t.as_str().is_some_and(|t| t != title))
    });
}

#[then(expr = "cell {int} is a plain text area")]
fn plain_text_area(world: &mut SiteWorld, n: usize) {
    let browser = browser(world);
    let script = on_cell(
        n,
        "if (!area || !visible(area)) return 'its textarea is not shown';
         return (!editor && !cell.querySelector('.cm-editor, .editor-toolbar'))
           || 'it has an editor';",
    );
    soon(
        browser,
        &format!("cell {n} is not a plain text area"),
        &script,
    );
    stays(&format!("cell {n} gets an editor"), || {
        browser.try_eval(&script).is_some_and(|v| v == true)
    });
}

#[then(expr = "the focus has left cell {int}")]
fn focus_left(world: &mut SiteWorld, n: usize) {
    soon(
        browser(world),
        &format!("the focus is still in cell {n}"),
        &on_cell(
            n,
            "return !cell.contains(document.activeElement) || 'it is still there';",
        ),
    );
}

#[then(expr = "the first line of cell {int} starts with white space")]
fn first_line_indented(world: &mut SiteWorld, n: usize) {
    soon(
        browser(world),
        &format!("the first line of cell {n} is not indented"),
        &on_cell(
            n,
            "return /^[ \\t]+\\S/.test(area.value) || 'it holds ' + JSON.stringify(area.value);",
        ),
    );
}

#[when(expr = "I choose the format {string}")]
fn choose_format(world: &mut SiteWorld, name: String) {
    let done = browser(world).eval(&format!(
        "(() => {{
          const radio = [...document.querySelectorAll('input[type=radio][name=_format]')]
            .find((r) => r.parentElement.textContent.trim() === {name});
          if (!radio) return false;
          radio.click();
          return true;
        }})()",
        name = js(&name)
    ));
    assert_eq!(done, true, "no format {name:?} in the form");
}

#[when(expr = "I choose the notebook file {string}")]
fn choose_notebook_file(world: &mut SiteWorld, file: String) {
    let path = world.root().join(&file);
    assert!(path.is_file(), "no file {file:?} in the site");
    let path = path.to_string_lossy().into_owned();
    browser(world)
        .tab
        .wait_for_element("input[type=file][name=_notebook]")
        .unwrap_or_else(|e| panic!("no notebook file input: {e:#}"))
        .set_input_files(&[path.as_str()])
        .unwrap_or_else(|e| panic!("could not choose {file:?}: {e:#}"));
}
