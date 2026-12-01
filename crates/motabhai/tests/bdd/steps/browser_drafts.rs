//! Browser steps for `features/browser/drafts.feature`.
//!
//! Shared helpers (the page, evaluating scripts, finding fields and
//! editors by label, typing and pressing keys, polling with `wait_for`)
//! live in `browser.rs`.
//!
//! # What the steps expect of the page
//!
//! This is the contract the draft feature (design decision D10) must meet.
//!
//! - **Draft key.** The edit form, `form.editor`, carries `data-draft-key`
//!   (the record key, a newline, the language code) and `data-revision`
//!   (a hex hash of the record's source file). A draft is named in steps by
//!   the key of the edit URL (`/about`, or `de:/about` for a translation).
//!   The steps never work out the draft key from that name themselves. When
//!   the edit page of that key is open they read
//!   `document.querySelector("form.editor").dataset.draftKey`; otherwise
//!   they fetch `/admin/edit?key=<name>` from the site (same origin, so
//!   from any admin page) and read the same attribute from the HTML.
//! - **Storage.** A draft is the `localStorage` entry `motabhai:draft:` plus
//!   the draft key. Its value is JSON, written through the admin's storage
//!   helper (`static/js/storage.js`, which JSON-encodes):
//!   `{ "at": <milliseconds since the epoch>, "revision": "<data-revision>",
//!   "pairs": [[name, value], ...] }`, plus `"pending": true` after a save
//!   was submitted. An entry of any other shape is removed, not offered. `pairs` is `[...new FormData(form)]` without `_action`
//!   and the names starting with `_add.`.
//! - **Indicator.** An element `[data-unsaved]` with `role="status"` in the
//!   form's save bar. Once the script runs it stays rendered (a live region
//!   that appears with its text is not announced) and is empty while the
//!   form is clean, reading "Unsaved changes" while it is dirty. "The page
//!   is marked unsaved" means that element is shown with that text; the
//!   steps wait for it. "Not marked" waits until it is hidden or empty;
//!   "stays not marked" requires that for [`QUIET`].
//! - **Banner.** An element `[data-draft-banner]` above the form. It has the
//!   `hidden` attribute (or is absent) when no draft is offered, and is
//!   shown otherwise, containing its text ("Unsaved changes from ...", and
//!   "This page has changed on disk since." for a stale draft) and two
//!   buttons named "Restore" and "Discard".
//! - **Flow blocks.** The markup of `templates/fields.html`: `ol.blocks` in
//!   the `.field` whose label is the field's name, `li.block` in it, buttons
//!   titled "Move down" and "Remove", and the block's fields inside. A
//!   block "holds" the value of its first visible control.
//! - **Refused writes.** After `the browser's storage refuses writes`,
//!   `Storage.prototype.setItem` throws a `QuotaExceededError` in the open
//!   page and in every later page load of the tab.

use std::time::{Duration, Instant};

use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use headless_chrome::protocol::cdp::Page::AddScriptToEvaluateOnNewDocument;

use super::browser::{Browser, PATIENCE, browser, editor_of, js, labelled, middle, wait_for};
use super::docstring;
use crate::SiteWorld;

/// The prefix of the draft entries in `localStorage`.
const PREFIX: &str = "motabhai:draft:";

/// How long a "stays" or "keeps" step requires its condition to hold.
const QUIET: Duration = Duration::from_millis(600);

/// How soon after the last change a draft must exist: the spec says within
/// a second; the script waits 500 ms, and the rest is slack for the test.
const PROMPTLY: Duration = Duration::from_millis(1500);

/// Checks that `check` holds now and keeps holding for [`QUIET`], failing
/// with `what` otherwise.
fn stays(what: &str, mut check: impl FnMut() -> bool) {
    let start = Instant::now();
    loop {
        assert!(check(), "{what}");
        if start.elapsed() >= QUIET {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The `localStorage` key of the draft named `name`, an edit URL key such as
/// `/about` or `de:/about`, as a script that evaluates to it.
///
/// The edit form of the page open at that key says its own draft key;
/// anywhere else the page is fetched from the site and read the same way.
fn key_of(name: &str) -> String {
    format!(
        "(async () => {{
          const name = {name};
          const prefix = {prefix};
          const open = document.querySelector('form.editor');
          const here = new URLSearchParams(location.search).get('key');
          if (open && location.pathname.endsWith('/edit') && here === name) {{
            return open.dataset.draftKey ? prefix + open.dataset.draftKey : null;
          }}
          const reply = await fetch('/admin/edit?key=' + encodeURIComponent(name));
          if (!reply.ok) return null;
          const page = new DOMParser().parseFromString(await reply.text(), 'text/html');
          const form = page.querySelector('form.editor');
          return form && form.dataset.draftKey ? prefix + form.dataset.draftKey : null;
        }})()",
        name = js(name),
        prefix = js(PREFIX)
    )
}

/// The `localStorage` key of the draft named `name`; panics when the site
/// has no such edit page.
fn storage_key(browser: &Browser, name: &str) -> String {
    match browser.eval(&key_of(name)) {
        serde_json::Value::String(key) => key,
        _ => panic!(
            "could not learn the draft key of {name:?}: the page does not say it in \
             `data-draft-key` on `form.editor`"
        ),
    }
}

/// The stored draft under `key`, as the text in storage; `None` when there
/// is none, or while the page cannot say.
fn stored(browser: &Browser, key: &str) -> Option<String> {
    browser
        .try_eval(&format!("localStorage.getItem({})", js(key)))
        .and_then(|v| v.as_str().map(str::to_owned))
}

/// Every draft key in storage, sorted; `None` while the page cannot say.
fn all_keys(browser: &Browser) -> Option<Vec<String>> {
    let text = browser.try_eval(&format!(
        "JSON.stringify(Object.keys(localStorage).filter((k) => k.startsWith({})).sort())",
        js(PREFIX)
    ))?;
    serde_json::from_str(text.as_str()?).ok()
}

/// Waits until a draft exists under `key`.
fn wait_for_draft(browser: &Browser, key: &str, name: &str) {
    wait_for(&format!("a draft of {name:?} ({key:?}) in storage"), || {
        stored(browser, key).is_some()
    });
}

#[when(expr = "a draft of {string} is soon kept")]
fn draft_soon_kept(world: &mut SiteWorld, name: String) {
    let browser = browser(world);
    let key = storage_key(browser, &name);
    wait_for_draft(browser, &key, &name);
}

/// Writes a draft of the form now open, which must be the edit page of
/// `name`: the form's values, with `change` (a field label and a value)
/// applied, dated `days` days ago, and based on the page's revision or on
/// `other_revision`.
fn seed(
    world: &SiteWorld,
    name: &str,
    change: Option<(&str, &str)>,
    days: u32,
    other_revision: bool,
    pending: bool,
) {
    let browser = browser(world);
    let key = storage_key(browser, name);
    let (label, value) = change.unwrap_or_default();
    let done = browser.eval(&format!(
        "(() => {{
          const form = document.querySelector('form.editor');
          if (!form) return 'there is no edit form on the page';
          const label = {label};
          const value = {value};
          const pairs = [...new FormData(form)]
            .filter(([n]) => n !== '_action' && !n.startsWith('_add.'))
            .map(([n, v]) => [n, String(v)]);
          if (label) {{
            const control = {find};
            if (!control || !control.name) return 'no input labelled ' + label;
            const at = pairs.findIndex(([n]) => n === control.name);
            if (at < 0) pairs.push([control.name, value]);
            else pairs[at] = [control.name, value];
          }}
          const revision = {other} ? 'another-revision' : form.dataset.revision;
          if (!revision) return 'the form has no data-revision';
          const entry = {{ at: Date.now() - {days} * 86400000, revision, pairs }};
          if ({pending}) entry.pending = true;
          localStorage.setItem({key}, JSON.stringify(entry));
          return 'ok';
        }})()",
        label = js(label),
        value = js(value),
        find = labelled(label),
        other = other_revision,
        key = js(&key)
    ));
    assert_eq!(done, "ok", "could not keep a draft of {name:?}");
}

#[given(expr = "the browser keeps a draft of {string} with {string} set to {string}")]
fn keeps_draft(world: &mut SiteWorld, name: String, field: String, value: String) {
    seed(world, &name, Some((&field, &value)), 0, false, false);
}

#[given(
    expr = "the browser keeps a draft of {string} with {string} set to {string}, dated {int} days ago"
)]
fn keeps_old_draft(world: &mut SiteWorld, name: String, field: String, value: String, days: u32) {
    seed(world, &name, Some((&field, &value)), days, false, false);
}

#[given(
    expr = "the browser keeps a draft of {string} with {string} set to {string}, based on another revision"
)]
fn keeps_stale_draft(world: &mut SiteWorld, name: String, field: String, value: String) {
    seed(world, &name, Some((&field, &value)), 0, true, false);
}

#[given(expr = "the browser keeps a draft of {string} equal to the page")]
fn keeps_equal_draft(world: &mut SiteWorld, name: String) {
    seed(world, &name, None, 0, false, false);
}

/// A draft whose save was submitted (`pending`) but, as the page still shows
/// the file as it was, never reached the server.
#[given(
    expr = "the browser keeps a draft of {string} with {string} set to {string}, marked as being saved"
)]
fn keeps_pending_draft(world: &mut SiteWorld, name: String, field: String, value: String) {
    seed(world, &name, Some((&field, &value)), 0, false, true);
}

/// Adds the pair `name=value` to the end of the stored draft's pairs, as is.
#[given(expr = "the draft of {string} also holds the pair {string} = {string}")]
fn draft_also_holds_pair(world: &mut SiteWorld, draft: String, name: String, value: String) {
    let browser = browser(world);
    let key = storage_key(browser, &draft);
    let done = browser.eval(&format!(
        "(() => {{
          const key = {key};
          const text = localStorage.getItem(key);
          if (text === null) return 'there is no draft';
          const entry = JSON.parse(text);
          entry.pairs.push([{name}, {value}]);
          localStorage.setItem(key, JSON.stringify(entry));
          return 'ok';
        }})()",
        key = js(&key),
        name = js(&name),
        value = js(&value)
    ));
    assert_eq!(done, "ok", "could not add a pair to the draft of {draft:?}");
}

/// Stores the doc string as the draft's text, verbatim except that `NOW`
/// stands for the current time in milliseconds since the epoch and
/// `REVISION` for the open form's `data-revision` (as JSON strings are
/// written, so `"revision": "REVISION"`).
#[given(expr = "the browser's stored draft of {string} is replaced by:")]
fn draft_replaced(world: &mut SiteWorld, step: &Step, name: String) {
    let text = docstring(step);
    let browser = browser(world);
    let key = storage_key(browser, &name);
    let done = browser.eval(&format!(
        "(() => {{
          const form = document.querySelector('form.editor');
          const revision = form ? form.dataset.revision || '' : '';
          const text = {text}
            .replaceAll('NOW', String(Date.now()))
            .replaceAll('REVISION', revision);
          localStorage.setItem({key}, text);
          return 'ok';
        }})()",
        text = js(text.trim()),
        key = js(&key)
    ));
    assert_eq!(done, "ok", "could not replace the draft of {name:?}");
}

/// Adds a pair `field=x` to the stored draft, for a field the model does
/// not have.
#[given(expr = "the draft of {string} also holds a value for the field {string}")]
fn draft_also_holds(world: &mut SiteWorld, name: String, field: String) {
    let browser = browser(world);
    let key = storage_key(browser, &name);
    let done = browser.eval(&format!(
        "(() => {{
          const key = {key};
          const text = localStorage.getItem(key);
          if (text === null) return 'there is no draft';
          const entry = JSON.parse(text);
          entry.pairs.push([{field}, 'x']);
          localStorage.setItem(key, JSON.stringify(entry));
          return 'ok';
        }})()",
        key = js(&key),
        field = js(&field)
    ));
    assert_eq!(done, "ok", "could not add a value to the draft of {name:?}");
}

/// Makes `setItem` throw in the open page and in every page the tab loads
/// from now on.
#[given("the browser's storage refuses writes")]
fn storage_refuses_writes(world: &mut SiteWorld) {
    let browser = browser(world);
    let script = "Storage.prototype.setItem = function () {
      throw new DOMException('The quota has been exceeded.', 'QuotaExceededError');
    };";
    browser
        .tab
        .call_method(AddScriptToEvaluateOnNewDocument {
            source: script.to_owned(),
            world_name: None,
            include_command_line_api: None,
            run_immediately: None,
        })
        .unwrap_or_else(|e| panic!("could not install the storage script: {e:#}"));
    browser.eval(script);
}

/// The unsaved indicator is shown with its text.
const MARKED: &str = "(() => {
  const el = document.querySelector('form.editor [data-unsaved]');
  return !!el && !el.hidden && el.getClientRects().length > 0
    && el.innerText.includes('Unsaved changes');
})()";

#[then("the page is marked unsaved")]
fn marked_unsaved(world: &mut SiteWorld) {
    let browser = browser(world);
    wait_for(
        "the page to be marked unsaved: a visible `[data-unsaved]` reading \"Unsaved changes\" \
         in the form's save bar",
        || browser.try_eval(MARKED).is_some_and(|v| v == true),
    );
}

#[then("the page stays not marked unsaved")]
fn stays_not_marked_unsaved(world: &mut SiteWorld) {
    let browser = browser(world);
    browser.settle();
    stays("the page is marked unsaved (or cannot say)", || {
        browser.try_eval(MARKED).is_some_and(|v| v == false)
    });
}

/// The indicator is a polite live region that is in the page even while
/// it is empty, so its text is announced when it changes.
#[then("the unsaved changes mark is a status region kept in the page")]
fn unsaved_is_status(world: &mut SiteWorld) {
    let browser = browser(world);
    browser.settle();
    let found = browser.eval_str(
        "(() => {
          const el = document.querySelector('form.editor [data-unsaved]');
          if (!el) return 'there is no [data-unsaved]';
          if (el.getAttribute('role') !== 'status') return 'its role is ' + el.getAttribute('role');
          if (el.hidden) return 'it is hidden';
          if (getComputedStyle(el).display === 'none') return 'it is not displayed';
          return 'ok';
        })()",
    );
    assert_eq!(found, "ok", "the unsaved changes mark");
}

#[then(expr = "the editor {string} keeps showing {string}")]
fn editor_keeps_showing(world: &mut SiteWorld, name: String, text: String) {
    let browser = browser(world);
    let script = format!(
        "(() => {{ const e = {find}; const c = e && e.querySelector('.cm-content');
          return c ? c.innerText : null; }})()",
        find = editor_of(&name)
    );
    let shows = || {
        browser
            .try_eval(&script)
            .is_some_and(|shown| shown.as_str().is_some_and(|s| s.contains(&text)))
    };
    wait_for(&format!("the editor {name:?} to show {text:?}"), shows);
    stays(
        &format!("the editor {name:?} stopped showing {text:?}"),
        shows,
    );
}

/// The draft exists no later than [`PROMPTLY`] after the step starts, which
/// is just after the typing step before it ended.
#[then(expr = "a draft of {string} is kept promptly")]
fn draft_kept_promptly(world: &mut SiteWorld, name: String) {
    let start = Instant::now();
    let browser = browser(world);
    let key = storage_key(browser, &name);
    while stored(browser, &key).is_none() {
        assert!(
            start.elapsed() < PROMPTLY,
            "no draft of {name:?} {} ms after the last change",
            PROMPTLY.as_millis()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[then("the page is not marked unsaved")]
fn not_marked_unsaved(world: &mut SiteWorld) {
    let browser = browser(world);
    browser.settle();
    wait_for("the page to stop being marked unsaved", || {
        browser.try_eval(MARKED).is_some_and(|v| v == false)
    });
}

/// The draft banner when it is shown, or null.
const BANNER: &str = "(() => {
  const el = document.querySelector('[data-draft-banner]');
  return el && !el.hidden && el.getClientRects().length > 0 ? el : null;
})()";

/// The text of the banner, or `None` while there is none shown.
fn banner_text(browser: &Browser) -> Option<String> {
    browser
        .try_eval(&format!(
            "(() => {{ const b = {BANNER}; return b ? b.innerText : null; }})()"
        ))
        .and_then(|v| v.as_str().map(str::to_owned))
}

#[then("the draft banner is shown")]
fn banner_shown(world: &mut SiteWorld) {
    let browser = browser(world);
    wait_for("the draft banner `[data-draft-banner]` to be shown", || {
        banner_text(browser).is_some()
    });
}

#[then("no draft banner is shown")]
fn no_banner(world: &mut SiteWorld) {
    let browser = browser(world);
    browser.settle();
    let shown = banner_text(browser);
    assert!(
        shown.is_none(),
        "a draft banner is shown:\n{}",
        shown.unwrap()
    );
}

#[then("the draft banner is soon gone")]
fn banner_gone(world: &mut SiteWorld) {
    let browser = browser(world);
    wait_for("the draft banner to go", || {
        browser
            .try_eval(&format!("!{BANNER}"))
            .is_some_and(|v| v == true)
    });
}

#[then(expr = "the draft banner shows {string}")]
fn banner_shows(world: &mut SiteWorld, text: String) {
    let browser = browser(world);
    let mut last = None;
    let start = Instant::now();
    while !last.as_deref().is_some_and(|s: &str| s.contains(&text)) {
        assert!(
            start.elapsed() < PATIENCE,
            "timed out waiting for the draft banner to show {text:?}; the banner is {last:?}"
        );
        last = banner_text(browser);
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[then(expr = "the draft banner does not show {string}")]
fn banner_lacks(world: &mut SiteWorld, text: String) {
    let browser = browser(world);
    browser.settle();
    let shown = banner_text(browser).unwrap_or_default();
    assert!(
        !shown.contains(&text),
        "the draft banner shows {text:?}:\n{shown}"
    );
}

#[then(expr = "the browser soon keeps no draft of {string}")]
fn keeps_no_draft(world: &mut SiteWorld, name: String) {
    let browser = browser(world);
    let key = storage_key(browser, &name);
    wait_for(&format!("the draft of {name:?} to go from storage"), || {
        browser
            .try_eval(&format!("localStorage.getItem({})", js(&key)))
            .is_some_and(|v| v.is_null())
    });
}

#[then(expr = "the browser keeps exactly the drafts of {string}")]
fn keeps_exactly(world: &mut SiteWorld, name: String) {
    let browser = browser(world);
    let key = storage_key(browser, &name);
    let keys = all_keys(browser).expect("could not read the browser's storage");
    assert_eq!(keys, [key], "the drafts in storage");
}

#[then(expr = "the draft of {string} soon contains {string}")]
fn draft_contains(world: &mut SiteWorld, name: String, text: String) {
    let browser = browser(world);
    let key = storage_key(browser, &name);
    wait_for(
        &format!("the draft of {name:?} to contain {text:?}"),
        || {
            stored(browser, &key)
                .and_then(|found| serde_json::from_str::<serde_json::Value>(&found).ok())
                .and_then(|d| d["pairs"].as_array().cloned())
                .is_some_and(|pairs| {
                    pairs
                        .iter()
                        .any(|p| p[1].as_str().is_some_and(|v| v.contains(&text)))
                })
        },
    );
}

/// A polling `the input {string} holds {string}`.
#[then(expr = "the input {string} soon holds {string}")]
fn input_soon_holds(world: &mut SiteWorld, name: String, value: String) {
    let browser = browser(world);
    let script = format!(
        "(() => {{ const el = {find}; return el ? el.value : null; }})()",
        find = labelled(&name)
    );
    wait_for(&format!("the input {name:?} to hold {value:?}"), || {
        browser
            .try_eval(&script)
            .is_some_and(|held| held.as_str() == Some(value.as_str()))
    });
}

/// Script finding the `li.block` number `n` (from 1) of the flow field
/// labelled `field`, or null.
fn block(field: &str, n: u32) -> String {
    let index = n.saturating_sub(1);
    format!(
        "(() => {{
          const name = {name};
          const clean = (t) => (t || '').replace(/\\s+/g, ' ').trim();
          const label = [...document.querySelectorAll('label')]
            .find((l) => clean(l.textContent).replace(/ \\*$/, '') === name
              && l.closest('.field')?.querySelector('ol.blocks'));
          const list = label ? label.closest('.field').querySelector('ol.blocks') : null;
          return list ? list.querySelectorAll(':scope > li.block')[{index}] || null : null;
        }})()",
        name = js(field)
    )
}

/// Clicks the button titled `title` of block `n` of the flow field `field`.
fn click_block_button(world: &SiteWorld, field: &str, n: u32, title: &str) {
    let browser = browser(world);
    let find = format!(
        "(() => {{ const b = {block}; return b ? b.querySelector('button[title={title}]') : null; }})()",
        block = block(field, n),
        title = js(title)
    );
    let point = middle(
        browser,
        &find,
        &format!("the {title:?} button of block {n} of {field:?}"),
    );
    browser
        .tab
        .click_point(point)
        .unwrap_or_else(|e| panic!("could not click {title:?}: {e:#}"));
}

#[when(expr = "I move the block {int} of {string} down")]
fn move_block_down(world: &mut SiteWorld, n: u32, field: String) {
    click_block_button(world, &field, n, "Move down");
}

#[when(expr = "I remove the block {int} of {string}")]
fn remove_block(world: &mut SiteWorld, n: u32, field: String) {
    click_block_button(world, &field, n, "Remove");
}

#[then(expr = "the block {int} of {string} soon holds {string}")]
fn block_soon_holds(world: &mut SiteWorld, n: u32, field: String, value: String) {
    let browser = browser(world);
    let script = format!(
        "(() => {{
          const b = {block};
          if (!b) return null;
          const c = b.querySelector(
            '.field input:not([type=hidden]), .field textarea, .field select');
          return c ? c.value : null;
        }})()",
        block = block(&field, n)
    );
    wait_for(
        &format!("the block {n} of {field:?} to hold {value:?}"),
        || {
            browser
                .try_eval(&script)
                .is_some_and(|held| held.as_str() == Some(value.as_str()))
        },
    );
}

/// The frame named `name` (its `name` or `title`) does not show `text`.
/// Used by the preview scenarios; the frame must exist.
#[then(expr = "the frame {string} does not show {string}")]
fn frame_lacks(world: &mut SiteWorld, name: String, text: String) {
    let shown = browser(world).eval(&format!(
        "(() => {{
          const name = {name};
          const frame = [...document.querySelectorAll('iframe')]
            .find((f) => f.name === name || f.title === name);
          const doc = frame && frame.contentDocument;
          return doc && doc.body ? doc.body.innerText : null;
        }})()",
        name = js(&name)
    ));
    let shown = shown
        .as_str()
        .unwrap_or_else(|| panic!("there is no frame {name:?}"));
    assert!(
        !shown.contains(&text),
        "{text:?} is in the frame {name:?}:\n{shown}"
    );
}
