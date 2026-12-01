//! Driving a headless Chromium against the server `serve.rs` starts, for
//! the behaviour that exists only in the browser (scripts, htmx).
//!
//! Scenarios that use these steps are tagged `@browser` and live in
//! `features/browser/`. Chromium is found by [`chromium`]: without one they
//! are skipped (see `main.rs`), unless `MOTABHAI_REQUIRE_BROWSER=1` asks for
//! them to fail instead, as the container and CI do.
//!
//! Elements are named as a person would name them: buttons and links by
//! their text, `aria-label` or `title`; inputs by their label. Checks read
//! the page's visible text (`innerText`), and their "soon" forms wait for
//! it, since scripts and htmx change the page after a step returns.

use std::ffi::OsStr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use cucumber::{then, when};
use headless_chrome::browser::tab::point::Point;
use headless_chrome::browser::tab::{ModifierKey, Tab};
use headless_chrome::types::Bounds;
use headless_chrome::{Browser as Chrome, LaunchOptions};

use crate::SiteWorld;

/// How long a waiting step waits.
pub(super) const PATIENCE: Duration = Duration::from_secs(15);

/// The names Chromium goes by on the PATH.
const NAMES: &[&str] = &[
    "chromium",
    "chromium-browser",
    "google-chrome",
    "google-chrome-stable",
    "chrome",
];

/// The Chromium to drive: `MOTABHAI_CHROMIUM` when set, or else the first
/// of [`NAMES`] on the PATH.
pub fn chromium() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("MOTABHAI_CHROMIUM").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(path));
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .flat_map(|dir| {
            NAMES.iter().flat_map(move |name| {
                let file = dir.join(name);
                [file.with_extension("exe"), file]
            })
        })
        .find(|file| file.is_file())
}

/// Whether `@browser` scenarios must run, failing when there is no
/// Chromium rather than being skipped.
pub fn required() -> bool {
    std::env::var("MOTABHAI_REQUIRE_BROWSER").is_ok_and(|v| v == "1")
}

/// Whether `@browser` scenarios run one at a time, after the others, so
/// that only one Chromium is ever open: `MOTABHAI_BROWSER_SERIAL=1`, for
/// machines that cap processes and threads or are short of memory, such
/// as those of CI. Otherwise each scenario in flight has its own, a dozen
/// or more at once.
pub fn serial() -> bool {
    std::env::var("MOTABHAI_BROWSER_SERIAL").is_ok_and(|v| v == "1")
}

/// Whether `@browser` scenarios are left out altogether:
/// `MOTABHAI_SKIP_BROWSER=1`, for a CI job that runs everything else while
/// another job runs them. It wins over `MOTABHAI_REQUIRE_BROWSER`.
pub fn skip() -> bool {
    std::env::var("MOTABHAI_SKIP_BROWSER").is_ok_and(|v| v == "1")
}

/// One slice of the `@browser` scenarios, `MOTABHAI_BROWSER_SHARD=i/n`:
/// only the scenarios that [`Shard::holds`] says are in slice `i` of `n`.
#[derive(Clone, Copy)]
pub struct Shard {
    pub index: u64,
    pub total: u64,
}

impl Shard {
    /// The shard `MOTABHAI_BROWSER_SHARD` names, if it is set. A value that
    /// is not `i/n` with `i < n` ends the run with a message.
    pub fn from_env() -> Option<Self> {
        let value = std::env::var("MOTABHAI_BROWSER_SHARD").ok()?;
        let parsed = value.split_once('/').and_then(|(i, n)| {
            let (index, total) = (i.parse::<u64>().ok()?, n.parse::<u64>().ok()?);
            (index < total).then_some(Self { index, total })
        });
        parsed.or_else(|| {
            eprintln!(
                "invalid MOTABHAI_BROWSER_SHARD={value:?}: expected `i/n` with 0 <= i < n, such as `0/4`"
            );
            std::process::exit(2)
        })
    }

    /// Whether a scenario is in this shard. `key` is the scenario's feature
    /// file relative to `features/`, its name and, for a row of an outline,
    /// its line; the hash is FNV-1a, which does not change between
    /// machines, runs or the order the scenarios come in.
    pub fn holds(self, key: &[&str]) -> bool {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for part in key {
            for byte in part.bytes().chain([0]) {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        }
        hash % self.total == self.index
    }
}

/// A Chromium with one tab, closed when the scenario ends.
pub struct Browser {
    /// Kept so the browser lives as long as the tab.
    _chrome: Chrome,
    /// The tab, for steps that type or press keys.
    pub(super) tab: Arc<Tab>,
}

impl std::fmt::Debug for Browser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Browser")
    }
}

impl Browser {
    /// Starts a Chromium with one tab. `I open` does this when no step has
    /// yet; a step that must prepare the tab before the first page loads
    /// may do it earlier.
    pub(super) fn launch() -> Self {
        let path = chromium().unwrap_or_else(|| {
            panic!(
                "no Chromium found: set MOTABHAI_CHROMIUM to its path, or put chromium on the PATH"
            )
        });
        // The sandbox needs privileges a container does not have, and the
        // browser only ever opens the scenario's own server.
        let args = [
            OsStr::new("--disable-dev-shm-usage"),
            OsStr::new("--no-first-run"),
        ];
        let options = LaunchOptions::default_builder()
            .path(Some(path.clone()))
            .headless(true)
            .sandbox(false)
            .window_size(Some((1280, 900)))
            .idle_browser_timeout(Duration::from_secs(600))
            .args(args.to_vec())
            .build()
            .expect("invalid browser options");
        let chrome = Chrome::new(options)
            .unwrap_or_else(|e| panic!("could not start {}: {e:#}", path.display()));
        let tab = chrome.new_tab().expect("could not open a tab");
        tab.set_default_timeout(PATIENCE);
        Self {
            _chrome: chrome,
            tab,
        }
    }

    /// Runs `script` in the page and returns its value as JSON. Only
    /// strings, numbers, booleans and null come back; return anything else
    /// through `JSON.stringify`.
    pub(super) fn eval(&self, script: &str) -> serde_json::Value {
        let result = self
            .tab
            .evaluate(script, true)
            .unwrap_or_else(|e| panic!("the page could not run a script: {e:#}\n{script}"));
        result.value.unwrap_or(serde_json::Value::Null)
    }

    /// Like [`eval`](Self::eval), but `None` while the page cannot run it,
    /// as during a navigation.
    pub(super) fn try_eval(&self, script: &str) -> Option<serde_json::Value> {
        self.tab
            .evaluate(script, true)
            .ok()
            .map(|r| r.value.unwrap_or_default())
    }

    /// Like [`eval`](Self::eval), for a script that returns text.
    pub(super) fn eval_str(&self, script: &str) -> String {
        match self.eval(script) {
            serde_json::Value::String(s) => s,
            other => panic!("expected text from the page, got {other}"),
        }
    }

    /// Waits until the page has loaded and its scripts have run.
    pub(super) fn settle(&self) {
        wait_for("the page to load", || {
            self.try_eval("document.readyState")
                .is_some_and(|state| state == "complete")
        });
    }
}

/// Polls `check` until it holds, failing with `what` after [`PATIENCE`].
pub(super) fn wait_for(what: &str, mut check: impl FnMut() -> bool) {
    let start = Instant::now();
    while !check() {
        assert!(start.elapsed() < PATIENCE, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

pub(super) fn browser(world: &SiteWorld) -> &Browser {
    world
        .browser
        .as_ref()
        .expect("no step opened a page in the browser")
}

/// A JavaScript string literal.
pub(super) fn js(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

/// Script finding the control labelled `name`: by `<label>` (its whole
/// text, or its text before any child element such as a `<code>`), by
/// `aria-label`, or by `placeholder`. Evaluates to the element or null.
pub(super) fn labelled(name: &str) -> String {
    format!(
        "(() => {{
          const name = {name};
          const clean = (t) => (t || '').replace(/\\s+/g, ' ').trim();
          for (const label of document.querySelectorAll('label')) {{
            const own = [...label.childNodes]
              .filter((n) => n.nodeType === Node.TEXT_NODE)
              .map((n) => n.textContent).join(' ');
            if (clean(label.textContent) === name || clean(own) === name) {{
              const control = label.control;
              if (control) return control;
            }}
          }}
          return document.querySelector(`[aria-label=\"${{CSS.escape(name)}}\"]`)
            || document.querySelector(`[placeholder=\"${{CSS.escape(name)}}\"]`);
        }})()",
        name = js(name)
    )
}

/// Script finding the visible button or link named `name`, by its text,
/// `aria-label`, `title` or (for inputs) value. Elements hidden from
/// people (`aria-hidden`, `visibility: hidden`) are skipped, and while a
/// modal `<dialog>` is open only its contents are looked at.
pub(super) fn clickable(name: &str) -> String {
    format!(
        "(() => {{
          const name = {name};
          const clean = (t) => (t || '').replace(/\\s+/g, ' ').trim();
          // While a modal dialog is open, only what is in it can be reached.
          const within = document.querySelector('dialog[open]') || document;
          const all = within.querySelectorAll(
            'button, a, summary, [role=button], input[type=submit], input[type=button], input[type=checkbox]');
          for (const el of all) {{
            const names = [el.innerText, el.getAttribute('aria-label'), el.title, el.value];
            // checkVisibility: nothing inside a closed <details> can be reached.
            if (el.getClientRects().length && el.checkVisibility() && !el.disabled
                && !el.closest('[aria-hidden=true]')
                && getComputedStyle(el).visibility === 'visible'
                && names.some((n) => clean(n) === name)) return el;
          }}
          return null;
        }})()",
        name = js(name)
    )
}

/// Script finding the element whose own text is `text`: the innermost one
/// whose whole visible text it is.
pub(super) fn by_text(text: &str) -> String {
    format!(
        "(() => {{
          const text = {text};
          const clean = (t) => (t || '').replace(/\\s+/g, ' ').trim();
          let found = null;
          for (const el of document.body.querySelectorAll('*')) {{
            if (el.getClientRects().length && clean(el.innerText) === text) found = el;
          }}
          return found;
        }})()",
        text = js(text)
    )
}

/// The middle of the element `find` evaluates to, scrolled into view.
pub(super) fn middle(browser: &Browser, find: &str, what: &str) -> Point {
    let mut point = None;
    wait_for(what, || {
        let script = format!(
            "(() => {{
              const el = {find};
              if (!el) return null;
              el.scrollIntoView({{ block: 'center' }});
              const r = el.getBoundingClientRect();
              return JSON.stringify([r.left + r.width / 2, r.top + r.height / 2]);
            }})()"
        );
        // Only strings, numbers and booleans come back by value.
        let xy = browser
            .try_eval(&script)
            .and_then(|v| v.as_str().and_then(|s| serde_json::from_str(s).ok()));
        if let Some(serde_json::Value::Array(xy)) = xy {
            point = Some(Point {
                x: xy[0].as_f64().unwrap_or_default(),
                y: xy[1].as_f64().unwrap_or_default(),
            });
        }
        point.is_some()
    });
    point.unwrap()
}

// Steps.

#[when(expr = "I open {string} in the browser")]
fn open(world: &mut SiteWorld, path: String) {
    let address = world
        .server
        .as_ref()
        .expect("no server was started")
        .address()
        .to_owned();
    let browser = world.browser.get_or_insert_with(Browser::launch);
    browser
        .tab
        .navigate_to(&format!("http://{address}{path}"))
        .and_then(|tab| tab.wait_until_navigated())
        .unwrap_or_else(|e| panic!("could not open {path}: {e:#}"));
    browser.settle();
    // A mark that lasts until the page is replaced, for "has not reloaded".
    browser.eval("window.__scenarioMark = true");
}

/// Reloads the page, as the browser's reload button does.
#[when("I reload the page")]
fn reload(world: &mut SiteWorld) {
    let browser = browser(world);
    browser
        .tab
        .reload(false, None)
        .and_then(|tab| tab.wait_until_navigated())
        .unwrap_or_else(|e| panic!("could not reload: {e:#}"));
    browser.settle();
    browser.eval("window.__scenarioMark = true");
}

/// Resizes the window, keeping its height, and waits until the page has
/// the new width.
#[when(expr = "the browser window is made {int} pixels wide")]
fn window_width(world: &mut SiteWorld, width: u32) {
    let browser = browser(world);
    browser
        .tab
        .set_bounds(Bounds::Normal {
            left: None,
            top: None,
            width: Some(f64::from(width)),
            height: Some(900.0),
        })
        .unwrap_or_else(|e| panic!("could not resize the window: {e:#}"));
    wait_for(&format!("the page to be {width} pixels wide"), || {
        browser
            .try_eval("window.innerWidth")
            .and_then(|w| w.as_u64())
            .is_some_and(|w| w <= u64::from(width))
    });
}

#[when(expr = "I click {string}")]
fn click(world: &mut SiteWorld, name: String) {
    let browser = browser(world);
    let point = middle(
        browser,
        &clickable(&name),
        &format!("a button or link {name:?}"),
    );
    browser
        .tab
        .click_point(point)
        .unwrap_or_else(|e| panic!("could not click {name:?}: {e:#}"));
}

/// Focuses the input, selects what it holds and types over it, key by key.
#[when(expr = "I type {string} into {string}")]
fn type_into(world: &mut SiteWorld, text: String, name: String) {
    let browser = browser(world);
    let focused = browser.eval(&format!(
        "(() => {{
          const el = {find};
          if (!el) return false;
          el.focus();
          // A code editor takes the focus over from its textarea.
          if (typeof el.select === 'function' && document.activeElement === el) el.select();
          else document.execCommand('selectAll');
          return true;
        }})()",
        find = labelled(&name)
    ));
    assert_eq!(focused, true, "no input labelled {name:?}");
    browser
        .tab
        .type_str(&text)
        .unwrap_or_else(|e| panic!("could not type into {name:?}: {e:#}"));
}

/// Types into whatever has the focus, without selecting anything first.
#[when(expr = "I type {string}")]
fn type_focused(world: &mut SiteWorld, text: String) {
    browser(world)
        .tab
        .type_str(&text)
        .unwrap_or_else(|e| panic!("could not type {text:?}: {e:#}"));
}

/// Chooses a file of the site, named relative to its root, in the file
/// input labelled `name`, as the file picker would.
#[when(expr = "I choose the file {string} in {string}")]
fn choose_file(world: &mut SiteWorld, file: String, name: String) {
    let path = world.root().join(&file);
    assert!(path.is_file(), "no file {file:?} in the site");
    let path = path.to_string_lossy().into_owned();
    let selector = format!("input[type=file][aria-label={}]", js(&name));
    let tab = &browser(world).tab;
    tab.wait_for_element(&selector)
        .unwrap_or_else(|e| panic!("no file input labelled {name:?}: {e:#}"))
        .set_input_files(&[path.as_str()])
        .unwrap_or_else(|e| panic!("could not choose {file:?}: {e:#}"));
}

/// Focuses the control and selects everything in it.
#[when(expr = "I select all the text of {string}")]
fn select_all(world: &mut SiteWorld, name: String) {
    let done = browser(world).eval(&format!(
        "(() => {{
          const el = {find};
          if (!el) return false;
          el.focus();
          if (typeof el.select === 'function' && document.activeElement === el) el.select();
          else document.execCommand('selectAll');
          return true;
        }})()",
        find = labelled(&name)
    ));
    assert_eq!(done, true, "no input labelled {name:?}");
}

#[when(expr = "I choose {string} in {string}")]
fn choose(world: &mut SiteWorld, option: String, name: String) {
    let chosen = browser(world).eval(&format!(
        "(() => {{
          const el = {find};
          if (!el) return 'no select';
          const option = [...el.options].find((o) => o.text.trim() === {option});
          if (!option) return 'no option';
          el.value = option.value;
          el.dispatchEvent(new Event('input', {{ bubbles: true }}));
          el.dispatchEvent(new Event('change', {{ bubbles: true }}));
          return 'ok';
        }})()",
        find = labelled(&name),
        option = js(&option)
    ));
    assert_eq!(chosen, "ok", "could not choose {option:?} in {name:?}");
}

/// Presses a key, or a combination written as `Control+S`, `Shift+Tab` or
/// `Meta+K`, in whatever has the focus.
#[when(expr = "I press {string}")]
fn press(world: &mut SiteWorld, keys: String) {
    press_keys(browser(world), &keys);
}

/// Presses a key or combination such as `Control+S`, in whatever has the
/// focus.
pub(super) fn press_keys(browser: &Browser, keys: &str) {
    let mut parts: Vec<&str> = keys.split('+').collect();
    let key = parts.pop().expect("no key to press");
    let modifiers: Vec<ModifierKey> = parts
        .iter()
        .map(|m| match m.to_ascii_lowercase().as_str() {
            "control" | "ctrl" => ModifierKey::Ctrl,
            "alt" | "option" => ModifierKey::Alt,
            "meta" | "cmd" | "command" => ModifierKey::Meta,
            "shift" => ModifierKey::Shift,
            other => panic!("unknown modifier {other:?} in {keys:?}"),
        })
        .collect();
    // Single letters are named in lower case in the key table, and the
    // space bar by its character. With Shift a letter is sent in upper
    // case, as a keyboard sends it: scripts tell "K" from "k".
    let key =
        if key.chars().count() == 1 && modifiers.iter().any(|m| matches!(m, ModifierKey::Shift)) {
            key.to_ascii_uppercase()
        } else if key.chars().count() == 1 {
            key.to_ascii_lowercase()
        } else if key.eq_ignore_ascii_case("space") {
            " ".to_owned()
        } else {
            key.to_owned()
        };
    browser
        .tab
        .press_key_with_modifiers(&key, Some(&modifiers))
        .unwrap_or_else(|e| panic!("could not press {keys:?}: {e:#}"));
}

/// Drags the element showing `source` onto the one showing `target`, with
/// the HTML drag and drop events a browser sends (`dragstart`, `dragenter`,
/// `dragover`, `drop`, `dragend`) sharing one `DataTransfer`. Headless
/// Chromium does not start a native drag from synthetic mouse events.
#[when(expr = "I drag {string} onto {string}")]
fn drag(world: &mut SiteWorld, source: String, target: String) {
    let result = browser(world).eval(&format!(
        "(() => {{
          const found = {source};
          const target = {target};
          if (!found) return 'no source';
          if (!target) return 'no target';
          const source = found.closest('[draggable=true]') || found;
          const data = new DataTransfer();
          const fire = (el, type) => el.dispatchEvent(
            new DragEvent(type, {{ bubbles: true, cancelable: true, dataTransfer: data }}));
          fire(source, 'dragstart');
          fire(target, 'dragenter');
          fire(target, 'dragover');
          fire(target, 'drop');
          fire(source, 'dragend');
          return 'ok';
        }})()",
        source = by_text(&source),
        target = by_text(&target)
    ));
    assert_eq!(result, "ok", "could not drag {source:?} onto {target:?}");
}

const PAGE_TEXT: &str = "document.body ? document.body.innerText : ''";

/// The visible text of the frame named `name` (its `name` or `title`).
fn frame_text(name: &str) -> String {
    format!(
        "(() => {{
          const name = {name};
          const frame = [...document.querySelectorAll('iframe')]
            .find((f) => f.name === name || f.title === name);
          if (!frame) return null;
          const doc = frame.contentDocument;
          return doc && doc.body ? doc.body.innerText : '';
        }})()",
        name = js(name)
    )
}

#[then(expr = "the page shows {string}")]
fn page_shows(world: &mut SiteWorld, text: String) {
    let shown = browser(world).eval_str(PAGE_TEXT);
    assert!(shown.contains(&text), "{text:?} not on the page:\n{shown}");
}

#[then(expr = "the page does not show {string}")]
fn page_lacks(world: &mut SiteWorld, text: String) {
    let shown = browser(world).eval_str(PAGE_TEXT);
    assert!(!shown.contains(&text), "{text:?} is on the page:\n{shown}");
}

#[then(expr = "the page soon shows {string}")]
fn page_soon_shows(world: &mut SiteWorld, text: String) {
    let browser = browser(world);
    let mut last = String::new();
    let start = Instant::now();
    while !last.contains(&text) {
        assert!(
            start.elapsed() < PATIENCE,
            "timed out waiting for {text:?} on the page, which shows:\n{last}"
        );
        if let Some(shown) = browser
            .try_eval(PAGE_TEXT)
            .and_then(|v| v.as_str().map(str::to_owned))
        {
            last = shown;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[then(expr = "the page soon stops showing {string}")]
fn page_soon_lacks(world: &mut SiteWorld, text: String) {
    let browser = browser(world);
    wait_for(&format!("{text:?} to leave the page"), || {
        browser
            .try_eval(PAGE_TEXT)
            .is_some_and(|shown| shown.as_str().is_some_and(|s| !s.contains(&text)))
    });
}

#[then(expr = "the frame {string} shows {string}")]
fn frame_shows(world: &mut SiteWorld, name: String, text: String) {
    let shown = browser(world).eval(&frame_text(&name));
    let shown = shown
        .as_str()
        .unwrap_or_else(|| panic!("there is no frame {name:?}"));
    assert!(
        shown.contains(&text),
        "{text:?} not in the frame {name:?}:\n{shown}"
    );
}

#[then(expr = "the frame {string} soon shows {string}")]
fn frame_soon_shows(world: &mut SiteWorld, name: String, text: String) {
    let browser = browser(world);
    let script = frame_text(&name);
    wait_for(&format!("{text:?} in the frame {name:?}"), || {
        browser
            .try_eval(&script)
            .is_some_and(|shown| shown.as_str().is_some_and(|s| s.contains(&text)))
    });
}

/// Whether the frame named `name` takes up room on the page: `null`
/// without such a frame.
fn frame_visible(name: &str) -> String {
    format!(
        "(() => {{
          const name = {name};
          const frame = [...document.querySelectorAll('iframe')]
            .find((f) => f.name === name || f.title === name);
          if (!frame) return null;
          return frame.getClientRects().length > 0
            && getComputedStyle(frame).visibility === 'visible';
        }})()",
        name = js(name)
    )
}

/// Script running `body` with `frame` set to the frame named `name`;
/// `null` without such a frame.
fn in_frame(name: &str, body: &str) -> String {
    format!(
        "(() => {{
          const name = {name};
          const frame = [...document.querySelectorAll('iframe')]
            .find((f) => f.name === name || f.title === name);
          if (!frame || !frame.contentWindow) return null;
          {body}
        }})()",
        name = js(name)
    )
}

#[when(expr = "I scroll the frame {string} down by {int} pixels")]
fn scroll_frame(world: &mut SiteWorld, name: String, pixels: u32) {
    let done = browser(world).eval(&in_frame(
        &name,
        &format!("frame.contentWindow.scrollTo(0, {pixels}); return true;"),
    ));
    assert_eq!(done, true, "there is no frame {name:?}");
}

#[then(expr = "the frame {string} is scrolled down by {int} pixels")]
fn frame_scrolled(world: &mut SiteWorld, name: String, pixels: u32) {
    let at = browser(world).eval(&in_frame(
        &name,
        "return Math.round(frame.contentWindow.scrollY);",
    ));
    assert_eq!(at, pixels, "the frame {name:?} is scrolled to {at}");
}

#[then(expr = "the frame {string} is visible")]
fn frame_is_visible(world: &mut SiteWorld, name: String) {
    let visible = browser(world).eval(&frame_visible(&name));
    assert_eq!(visible, true, "the frame {name:?} is not visible");
}

#[then(expr = "the frame {string} is not visible")]
fn frame_is_not_visible(world: &mut SiteWorld, name: String) {
    let visible = browser(world).eval(&frame_visible(&name));
    assert_eq!(visible, false, "the frame {name:?} is visible, or missing");
}

/// The palette has finished searching for what was typed: its results say
/// which query they are for.
#[then(expr = "the palette soon shows results for {string}")]
fn palette_results(world: &mut SiteWorld, query: String) {
    let browser = browser(world);
    wait_for(&format!("the palette's results for {query:?}"), || {
        browser
            .try_eval(&format!(
                "(() => {{ const r = document.querySelector('[data-palette-results]'); \
                  return !!r && r.dataset.query === {}; }})()",
                js(&query)
            ))
            .is_some_and(|v| v == true)
    });
}

#[then(expr = "the input {string} holds {string}")]
fn input_holds(world: &mut SiteWorld, name: String, value: String) {
    let held = browser(world).eval(&format!(
        "(() => {{ const el = {find}; return el ? el.value : null; }})()",
        find = labelled(&name)
    ));
    assert_eq!(held, value.as_str(), "the input {name:?}");
}

/// The path and query of the page the browser shows.
const LOCATION: &str = "location.pathname + location.search";

#[then(expr = "the browser is soon at {string}")]
fn soon_at(world: &mut SiteWorld, path: String) {
    let browser = browser(world);
    let mut last = String::new();
    let start = Instant::now();
    loop {
        if let Some(serde_json::Value::String(at)) = browser.try_eval(LOCATION) {
            if at == path && browser.try_eval("document.readyState") == Some("complete".into()) {
                // "has not reloaded" from here on means since arriving.
                browser.eval("window.__scenarioMark = true");
                return;
            }
            last = at;
        }
        assert!(
            start.elapsed() < PATIENCE,
            "timed out waiting for the browser to be at {path:?}; it is at {last:?}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The page is the one `I open` loaded: no navigation or reload since.
#[then("the page has not reloaded")]
fn not_reloaded(world: &mut SiteWorld) {
    let mark = browser(world).eval("window.__scenarioMark === true");
    assert_eq!(mark, true, "the page was replaced since it was opened");
}

/// Whether the page's background is dark: its relative luminance below
/// one half.
const DARK: &str = "(() => {
  const [r, g, b] = getComputedStyle(document.body).backgroundColor
    .match(/[\\d.]+/g).slice(0, 3).map(Number);
  return (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255 < 0.5;
})()";

#[then("the page is dark")]
fn page_dark(world: &mut SiteWorld) {
    assert_eq!(browser(world).eval(DARK), true, "the page is light");
}

#[then("the page is light")]
fn page_light(world: &mut SiteWorld) {
    assert_eq!(browser(world).eval(DARK), false, "the page is dark");
}

/// Script finding the code editor that replaced the field labelled `name`
/// (the `.code-editor` right after its textarea), or null.
pub(super) fn editor_of(name: &str) -> String {
    format!(
        "(() => {{
          const field = {find};
          const next = field && field.nextElementSibling;
          return next && next.classList.contains('code-editor') ? next : null;
        }})()",
        find = labelled(name)
    )
}

#[then(expr = "the editor {string} soon shows {string}")]
fn editor_soon_shows(world: &mut SiteWorld, name: String, text: String) {
    let browser = browser(world);
    wait_for(&format!("the editor {name:?} to show {text:?}"), || {
        browser
            .try_eval(&format!(
                "(() => {{ const e = {find}; const c = e && e.querySelector('.cm-content');
                  return c ? c.innerText : null; }})()",
                find = editor_of(&name)
            ))
            .is_some_and(|shown| shown.as_str().is_some_and(|s| s.contains(&text)))
    });
}

#[then(expr = "the editor {string} soon marks line {int} as the error")]
fn editor_marks_error(world: &mut SiteWorld, name: String, line: u32) {
    let browser = browser(world);
    wait_for(&format!("the editor {name:?} to mark line {line}"), || {
        browser
            .try_eval(&format!(
                "(() => {{ const e = {find};
                  if (!e || !e.classList.contains('has-error')) return false;
                  const active = e.querySelector('.cm-activeLine');
                  const all = [...e.querySelectorAll('.cm-line')];
                  return !!active && all.indexOf(active) + 1 === {line}; }})()",
                find = editor_of(&name)
            ))
            .is_some_and(|v| v == true)
    });
}

#[then(expr = "the page has an editor {string}")]
fn has_editor(world: &mut SiteWorld, name: String) {
    let browser = browser(world);
    wait_for(&format!("an editor {name:?}"), || {
        browser
            .try_eval(&format!("!!{}", editor_of(&name)))
            .is_some_and(|v| v == true)
    });
}

#[then(expr = "the page has no editor {string}")]
fn has_no_editor(world: &mut SiteWorld, name: String) {
    let b = browser(world);
    // Give the scripts time to (wrongly) make one before concluding.
    b.settle();
    assert_eq!(
        b.eval(&format!("!!{}", editor_of(&name))),
        false,
        "the field {name:?} has an editor"
    );
}

#[then(expr = "the editor {string} has a toolbar")]
fn editor_toolbar(world: &mut SiteWorld, name: String) {
    let b = browser(world);
    wait_for(&format!("the editor {name:?} to have a toolbar"), || {
        b.try_eval(&format!(
            "(() => {{ const e = {}; return !!(e && e.querySelector('.editor-toolbar')); }})()",
            editor_of(&name)
        ))
        .is_some_and(|v| v == true)
    });
}

#[then(expr = "the editor {string} has no toolbar")]
fn editor_no_toolbar(world: &mut SiteWorld, name: String) {
    let b = browser(world);
    wait_for(&format!("an editor {name:?}"), || {
        b.try_eval(&format!("!!{}", editor_of(&name)))
            .is_some_and(|v| v == true)
    });
    assert_eq!(
        b.eval(&format!(
            "(() => {{ const e = {}; return !!e.querySelector('.editor-toolbar'); }})()",
            editor_of(&name)
        )),
        false,
        "the editor {name:?} has a toolbar"
    );
}

#[then(expr = "the editor {string} is dark")]
fn editor_dark(world: &mut SiteWorld, name: String) {
    let b = browser(world);
    wait_for(&format!("an editor {name:?}"), || {
        b.try_eval(&format!("!!{}", editor_of(&name)))
            .is_some_and(|v| v == true)
    });
    let dark = b.eval(&format!(
        "(() => {{
          const e = {find}.querySelector('.cm-editor');
          const [r, g, b] = getComputedStyle(e).backgroundColor
            .match(/[\\d.]+/g).slice(0, 3).map(Number);
          return (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255 < 0.5;
        }})()",
        find = editor_of(&name)
    ));
    assert_eq!(dark, true, "the editor {name:?} is light");
}
