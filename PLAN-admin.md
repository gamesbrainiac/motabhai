# Admin modernisation: implementation plan

Written 2026-11-29. This plans the next version of the admin UI and the
editing experience. `PLAN.md` is the plan of the project as a whole, and its
phase 6 built the admin this one replaces. Read `HANDOVER.md`,
`features/README.md` and `docs/content/admin/index.md` before starting
any phase.

Each phase below is written to be carried out by one agent that has read
only this file and the repository. A phase ends with the checks passing and
its box ticked here, with a short "Decisions" note under it for the next
agent.

## What was decided

| Question | Decision |
|---|---|
| Architecture | Stay server-rendered (Axum, MiniJinja, htmx). JavaScript may be required. No JS build step in the repo or CI: libraries are vendored as prebuilt files and embedded in the binary. |
| Markdown editing | CodeMirror 6: highlighting, a toolbar, shortcuts. The file stays the Markdown that was typed. No WYSIWYG. |
| Editing features | Live preview while typing, with a view toggle. |
| Panel features | Sidebar tree with search and a command palette; drag-and-drop tree with rename and bulk actions; a media library; a databag editor; a build and deploy panel. |
| Testing | Scenarios first, as always. JS behaviour is pinned by `@browser` scenarios that drive headless Chromium from cucumber-rs. Endpoints stay covered over HTTP. |
| Deploy and git | The admin can run a configured deploy target after a confirmation. Git is read-only (status only, no commits). |
| Databags | Edited as raw TOML in the code editor, refused when it does not parse. |
| Look | A new app shell: sidebar, top bar, content. Hand-written CSS, light/dark/system toggle, usable on narrow screens. |

### The Electron constraint

motabhai is meant to become a standalone desktop app later, for people who
have neither git nor a terminal. Nothing in this plan builds that, but
every phase keeps to these rules so it stays possible:

- **Git is optional.** Where git is not installed, or the site is not a
  repository, the git parts of the UI are simply absent. Nothing else
  depends on git.
- **Nothing needs the terminal.** Whatever `motabhai serve` prints that a
  user needs (build errors, build times, deploy output) is also visible in
  the admin.
- **Deploy targets are generic.** The deploy panel is generated from
  `[deploy.*]`, whatever the `type`. A future "upload my site to this
  space" target is then a new `DeployKind` in `motabhai-deploy`, not a
  change to the admin.
- **The server stays the whole backend.** The UI is pages served over
  HTTP on loopback, so a desktop shell only has to start `motabhai serve`
  and open a window on it.

### Not in this plan

Asked about and not chosen, so do not build them: unsaved-change warnings
and draft recovery, conflict detection between tabs, pasting or dragging
images into the editor, new field widgets (tag inputs, date-time pickers,
link pickers), collapsible or draggable flow blocks, committing from the
admin, a generated form for databags, and the Electron app itself.

## Rules for every phase

1. **Scenarios first.** Write the Gherkin scenarios before the code
   (`features/README.md`). Server behaviour goes in HTTP-level scenarios;
   behaviour that only exists in the browser goes in `@browser` scenarios.
   No new unit tests for behaviour.
2. **Writes stay plain form POSTs.** Every change to the site is a POST
   endpoint that works with a form body and answers with a redirect or a
   422 page, as now. JavaScript calls the same endpoints. This keeps
   `admin.feature` meaningful and the server the source of truth.
3. **Change an existing scenario only when its behaviour is meant to
   change**, and list those in the phase's Decisions note. Markup-only
   assertions that the redesign breaks may be reworded.
4. **All new routes sit behind the existing `guard`** (local `Host`,
   same-origin writes). Anything that takes a name or path from the
   request validates it against the loaded site, never the file system
   directly.
5. **No new runtime dependencies on Node.** Vendored files are committed,
   with their versions and SHA-256 recorded in
   `crates/motabhai-server/src/admin/static/vendor/VENDOR.md`.
6. **Finish properly:** `scripts/check` passes; `docs/content/dev-server/`
   (split into more pages if it grows), `CHANGELOG.md` ("Unreleased") and
   the table in `features/README.md` are updated; the phase's box here is
   ticked.
7. **One branch per phase**, merged before a dependent phase starts.

## Order and dependencies

```
0 Foundations
└─ 1 App shell
   ├─ 2 Code editor ──┬─ 3 Live preview
   │                  └─ 7 Databags
   ├─ 4 Search and command palette
   ├─ 5 Tree: drag and drop, rename, bulk actions
   ├─ 6 Media library
   └─ 8 Dashboard, build status and deploy
9 Docs, screenshots and the exit check (last)
```

Phases 2, 4, 5, 6 and 8 need only phase 1 and can run in parallel in
separate worktrees. Phase 0 arranges the code so that they mostly add files
rather than edit shared ones; the shared files they all touch are the
route table, `layout.html` and the navigation, so expect small merge
conflicts there.

## Which model for which phase

Advice, not a rule. The level is the least capable class of model that
should be trusted with the whole phase unsupervised; a stronger one is
never wrong, only dearer. What decides it is how much the phase has to
design rather than follow, and how costly a quiet mistake would be.

| Phase | Recommended | Why |
|---|---|---|
| 0 Foundations | Opus-like | Sets the conventions every later phase copies: the browser harness, how scripts and styles are organised, the module split. A large refactor that must leave 780 scenarios passing, plus CI and container changes that are slow to debug. |
| 1 App shell | Opus-like | The widest phase, and the one where taste matters: a design system, every screen restyled, accessibility, lazy tree loading. Weak judgement here shows on every page afterwards. |
| 2 Code editor | Sonnet-like | Well specified and self-contained. The fiddly parts (vendoring, keeping editors alive across htmx swaps) are named above. Step up to Opus-like if the vendoring script or the swap handling goes round in circles. |
| 3 Live preview | Fable-like | The hardest phase. It changes how `motabhai-core` saves and loads, reuses build knowledge in the server, and has a performance target and a named risk that calls for stopping and weighing options. A mistake in the save split could damage the round-trip guarantees of `editing.feature`. |
| 4 Search and palette | Sonnet-like | One endpoint and one dialog, with clear behaviour and no core changes. |
| 5 Tree management | Sonnet-like | Reuses the move endpoint; the new server work is one bulk endpoint. Drag and drop in a headless browser is fiddly rather than hard. |
| 6 Media library | Sonnet-like | Mostly listing and filtering. Reading "used by" from the build state is the one part that needs care; step up to Opus-like if that turns into changes inside `motabhai-build`. |
| 7 Databags | Sonnet-like | The smallest phase: file operations, TOML validation and one editor that phase 2 already provides. |
| 8 Dashboard and deploy | Opus-like | Runs a child process that publishes the site, streams its output, and must not collide with dev-server rebuilds. It also carries the security-sensitive parts (a write that leaves the machine, not leaking credentials) and the "absent without git" behaviour. |
| 9 Docs and exit check | Sonnet-like | Writing and screenshots against finished behaviour. The whole-cycle browser scenario only combines steps that already exist. |

No phase is recommended for a Haiku-like model as a whole: each one
includes writing scenarios first and making design choices this file
leaves open. A Haiku-like model suits delegated pieces inside a phase,
where the answer can be checked at a glance: rewording markup assertions
in `admin.feature` after the redesign, the rows of `features/README.md`
and the changelog entry, retaking screenshots, and searching the code for
where something is used.

Whatever runs a phase, have the diff of phases 0, 3 and 8 reviewed by an
Opus-like or Fable-like model before merging, since later phases build on
0 and the other two can lose or publish a user's work.

---

## Phase 0: foundations

Goal: later phases can add a screen, a script or a browser scenario
without first inventing how. No visible change to the admin.

- [x] **Browser scenarios.** Add steps that drive headless Chromium over
  the DevTools protocol (a Rust crate such as `chromiumoxide` or
  `headless_chrome`; pick the one that fits cucumber-rs's step functions
  best) against the server `steps/serve.rs` already starts. Vocabulary to
  provide: open a path, click, type into a labelled input, press a key
  combination, drag one element onto another, "the page shows", "the
  frame {name} shows", and waiting versions of the assertions. Scenarios
  are tagged `@browser` and live in `features/browser/`.
- [x] **Finding Chromium.** Look at `MOTABHAI_CHROMIUM`, then the PATH.
  Without one, `@browser` scenarios are skipped with one clear line of
  output; with `MOTABHAI_REQUIRE_BROWSER=1` they fail instead. Install
  Chromium in `container/Containerfile` and `.circleci/config.yml` and set
  that variable in both, so CI can never skip them silently.
- [x] **One `@browser` scenario for something that exists**: Ctrl+S saves
  the form, and an htmx flow block button changes the form in place. This
  proves the harness and closes the gap `PLAN.md` phase 6 notes.
- [x] **Split `admin/mod.rs`** (660 lines) by area: `guard`, `respond`,
  `pages` (tree, edit, new, move, delete), `attachments`, `themes`,
  `assets`. Each area exposes its routes; `mod.rs` only merges them. Do the
  same for `view.rs`.
- [x] **Static files as a table**, not a `match`: every file under
  `admin/static/` embedded with its content type (from
  `motabhai_core::media`), served with a long cache lifetime under a URL
  that carries a content hash or the version, so the admin stops
  refetching 50 kB of htmx on every page.
- [x] **Scripts as ES modules without a bundler.** `admin.js` becomes an
  entry module that imports one module per feature from `static/js/`.
  Features attach to `data-*` attributes and re-attach after
  `htmx:afterSwap`. Styles are split into one file per area and joined at
  compile time into the single `admin.css`.
- [x] **Say so in the docs:** the admin now needs JavaScript. Remove "Its
  forms work without JavaScript" from the docs, `PLAN.md`'s decision row
  and the module comment.

Exit check: every existing scenario passes unchanged, and the two
`@browser` scenarios pass in the container and on CircleCI.

### Decisions (phase 0, 2026-11-29)

- **Browser driver:** `headless_chrome` 1.0.22 (dev-dependency of
  `motabhai`). It is synchronous, like the HTTP steps of `serve.rs`, so it
  needs no async runtime inside cucumber's `futures` executor.
  `chromiumoxide` would have needed tokio. One Chromium per scenario, in
  `SiteWorld::browser`, killed when the scenario ends; launched with
  `--no-sandbox` (containers lack the privileges) and a 1280x900 window.
- **Steps:** `crates/motabhai/tests/bdd/steps/browser.rs`; the vocabulary
  is listed in `features/README.md` ("Browser scenarios"). Elements are
  found by what a person sees (text, label, `aria-label`, `title`), never
  by CSS selector, so markup changes in phase 1 should not break them.
  `I type ... into` replaces what the input held. `I drag ... onto`
  fires HTML5 drag events from script with one `DataTransfer`, because
  headless Chromium does not start native drags from synthetic mouse
  events; phase 5 should listen for `dragstart`/`dragover`/`drop`.
- **Skipping:** `main.rs` filters out `@browser` scenarios (feature, rule
  or scenario tag) when no Chromium is found and prints one line. With
  `MOTABHAI_REQUIRE_BROWSER=1` they are kept and fail at their first
  browser step. The container and CircleCI install Debian's `chromium`
  and set `MOTABHAI_CHROMIUM=/usr/bin/chromium` and the variable.
- **Module split:** `admin/{guard,respond,pages,attachments,themes,assets}.rs`,
  each with `routes()`; `mod.rs` merges them. `view/` has
  `{tree,pages,fields,themes}.rs`, with shared helpers (labels,
  breadcrumbs, languages) in `view/mod.rs`. A new screen adds an area
  module, a view module and a template, plus one `.merge()` line.
- **Embedding:** `crates/motabhai-server/build.rs` generates the static
  file table and the template list from the directories, so new files need
  no Rust change. Markdown files and `css/` are not served; `css/*.css`
  are joined in name order (numeric prefixes) into `admin.css`.
  Content types come from `motabhai_core::media`.
- **Versioned URLs:** pages link to `/admin/static/@<hash>/<path>` via the
  `static` template global, where the hash is FNV-1a over all embedded
  files. Those are `immutable` for a year. The same files without the
  prefix (and with a stale hash) are served with `no-cache`, so the old
  URLs and pages open across an upgrade keep working. Relative imports
  between modules inherit the prefix.
- **Scripts:** `static/admin.js` is the entry module; `js/features.js`
  has `feature(selector, attach)`, run on load and after every
  `htmx:afterSwap`, once per element. Ctrl/Cmd+S is now generic:
  `data-shortcut="mod+s"` on a button clicks it (`js/shortcuts.js`). The
  inline `onsubmit` confirm and `onchange` submit became `data-confirm`
  and `data-submit-on-change`, and the `<noscript>` "Choose" button of
  the new form went, since the admin now needs JavaScript.
- **htmx** stays at `static/htmx.min.js` (so its URL and the existing
  scenario are unchanged) and is recorded in `static/vendor/VENDOR.md`;
  new vendored files go in `static/vendor/`.
- **Scenarios:** no existing scenario changed. New: five in
  `admin.feature` (versioned and unversioned static files, modules, the
  joined stylesheet, a missing file) and two in
  `features/browser/admin.feature`.

## Phase 1: app shell and redesign

Goal: every admin page lives in one modern shell, and the page tree is
always at hand.

- [x] **Shell.** `layout.html` becomes sidebar + top bar + content. The
  top bar holds the breadcrumbs, the page's actions, "View site" and the
  theme toggle. The sidebar holds the site name, the navigation (Pages,
  New, Themes, and slots later phases fill: Media, Databags, Dashboard)
  and the page tree.
- [x] **Sidebar tree.** Collapsible, with the current page highlighted and
  its ancestors open. Open/closed state is remembered per site in
  `localStorage`. Children of a closed branch are fetched when it opens
  (`GET /admin/tree/children?key=`), so a blog of 1,000 posts does not
  put 1,000 rows on every page. A filter box above it narrows the tree as
  you type (`GET /admin/tree/filter?q=`, matching title, ID and path, and
  showing matches with their ancestors). Hidden pages, languages and the
  "+" for a new child keep working as on today's tree.
- [x] **The Pages screen** stays at `/admin/` for now (phase 8 moves it to
  `/admin/pages`), as a full-width table of the same tree: title, path,
  model, hidden, languages.
- [x] **Design system.** Rework the tokens in `admin.css` (type scale,
  spacing, radii, elevation, focus rings), then restyle every existing
  screen: edit, new, chooser, move, delete, themes, messages, the broken
  site page. Buttons, inputs, selects, tags, tables and dialogs are
  defined once. Meet WCAG AA contrast in both schemes.
- [x] **Theme toggle:** light, dark or system, remembered in
  `localStorage`, applied before first paint so nothing flashes.
- [x] **Toasts** replace the "Saved." paragraph and report refusals from
  background requests. The `?saved` redirect stays; the toast is how it is
  shown. Delete confirmations move from `confirm()` to a `<dialog>`.
- [x] **Narrow screens:** below about 900 px the sidebar becomes a drawer
  behind a menu button, and the editor and preview stack.
- [x] **Edit page layout:** fields in the main column, a sticky Save,
  "Page settings" and attachments as collapsible panels, the preview
  beside the form on wide screens as now.

Scenarios: HTTP ones for the two tree endpoints (laziness, filtering,
hidden and translated pages) and that every page carries the shell;
`@browser` ones for collapsing and remembering a branch, filtering, the
theme toggle surviving a reload, the save toast and the drawer.

Exit check: every screen of the old admin exists in the new shell, and the
whole-cycle scenario at the end of `admin.feature` still passes.

### Decisions (phase 1, 2026-11-29)

- **Shell context:** every page's context has `shell` (site name, a site
  id, the view URL, the current `section`, and the sidebar `tree`), built
  by `view::shell(site, db, Section, current_path)` in `view/shell.rs`.
  A screen passes the content path it is about, and the tree opens that
  page's ancestors and marks it. `not_found` and `problem_page` now take
  the site (and the database when the handler has it) to draw the shell;
  the broken-site page draws it without a tree. Later phases add a
  `Section` variant and a nav link in `layout.html` (a comment marks the
  place).
- **Tree endpoints** live in the new area module `admin/tree.rs`, with
  `/admin/` (the Pages screen) moved there from `pages.rs`.
  `GET /admin/tree/children?key=&from=` answers `<li>` rows (fragment,
  no shell), at most 100, then a `<li class="more">` button carrying the
  next URL. A translation's key opens its primary record's branch; an
  unknown key is 404. `GET /admin/tree/filter?q=` matches title (any
  language), ID and path, case-insensitively, shows at most 200 matches
  inside their ancestors (all open), marks matches with `row match`, and
  answers the starting tree for an empty query. The same macro
  (`templates/sidebar.html`) draws the sidebar and both fragments, so a
  row looks the same wherever it came from.
- **What the sidebar starts with:** the root open with its children, and
  each ancestor of the current page open; everything else closed and
  empty. The current page is kept in its parent's rows even when it falls
  beyond the first hundred (after the "Show more" button; the script
  skips it when the rest arrive). The current page's own branch stays
  closed.
- **Remembered state:** `localStorage["motabhai:tree:<site id>"]` maps a
  content path to `true`/`false` for branches the person toggled. It is
  applied on every page (fetching branches as needed), except that the
  current page's ancestors are never closed by it. The site id is FNV-1a
  of the project root, because every site served on one port shares the
  origin. Toggles inside filter results are not remembered.
- **The Pages screen** is the whole tree as one table (not lazy), as the
  old tree was. Phase 5 adds its checkboxes and rename there; if 1,000-row
  tables become a problem, page it the same way as the sidebar.
- **Design system:** tokens in `css/00-tokens.css` (surfaces, text,
  lines, a 1.2 type scale, 4 px spacing, radii, three shadows, the focus
  ring), dark values under `prefers-color-scheme` guarded by
  `:root:not([data-theme="light"])` and again under
  `:root[data-theme="dark"]`. Controls are defined once in
  `css/15-controls.css`: `button`/`.button` with `primary`, `danger`,
  `ghost`, `small`, `icon-button`; inputs; `.tag`; `.count`; `.card`;
  `.form-actions`; `.problem`; tables; `.dialog`; `.toast`. Every text
  colour was checked for 4.5:1 on each surface it sits on, in both
  schemes, and control borders for 3:1. Icons are inline SVG from the
  `icon(name)` macro in `templates/icons.html`.
- **Theme toggle:** three buttons with `aria-pressed` (Light theme, Dark
  theme, System theme). The choice is `localStorage["motabhai:theme"]`
  (absent for system), applied by `static/theme-init.js`, a classic
  blocking script in `<head>`, so there is no flash; `js/theme.js` handles
  clicks. It is global, not per site.
- **Toasts:** `js/toast.js` exports `toast(message, kind)` and
  `reason(html, status)`, which reads `.message` and `.problem` out of an
  admin error page. A server-rendered toast (`toast` in a page's context;
  the edit page sets "Saved." for `?saved`, the themes page its notice)
  starts its six seconds only once the page has loaded, which waits for
  the preview frame; with four seconds counted from module start, the
  browser scenario failed under the suite's parallel load. Every
  `htmx:responseError` and `htmx:sendError` becomes an error toast.
- **Dialogs:** one `<dialog data-confirm-dialog>` in the layout, and
  `ask(message, button)` in `js/confirm.js`. A button with `data-confirm`
  is `type="button"`, so nothing is sent unless the dialog is confirmed
  (it fails closed, which answers the phase 0 review's concern). The
  record delete page stays a page of its own; only the attachment delete
  used `confirm()`.
- **Drawer:** below 900 px the sidebar is fixed, off-screen and
  `visibility: hidden` (so neither tabbable nor in `innerText`) until the
  menu button sets `data-drawer-open` on the shell. Escape, the backdrop
  and following a link close it.
- **Edit layout:** page actions (View, Add child, Move or rename, Delete)
  moved to the top bar; the form is a card with a sticky save bar; "Page
  settings" and "Attachments" are `<details class="panel">`, Attachments
  open when there are any (and `js/panels.js` opens a panel the URL's
  hash names, for the upload's `#attachments`). The preview sits beside
  the form from 1200 px, below it otherwise.
- **Harness:** new steps `I reload the page`, `the browser window is made
  <n> pixels wide` and `the page is dark` / `light`. `I click` now skips
  `aria-hidden` and invisible elements and, while a modal dialog is open,
  looks only inside it.
- **Scenarios changed:** two markup assertions on nav links
  (`'<a href="/admin/new">New</a>'` in `admin.feature`'s whole-cycle
  scenario and `'<a href="/admin/themes">Themes</a>'` in
  `themes.feature`) became `'href="/admin/new"><svg'` and
  `'href="/admin/themes"><svg'`, since the links now carry an icon. No
  behaviour changed. New: 30 HTTP scenarios (with outline rows) in a
  "shell" rule of `admin.feature`, and 8 `@browser` scenarios in
  `features/browser/shell.feature`.

## Phase 2: code editor

Goal: Markdown and HTML fields are edited in CodeMirror 6.

- [x] **Vendoring.** CodeMirror 6 ships only as modules, so add
  `scripts/vendor-admin`, which builds one ES module from pinned package
  versions with esbuild (through `npx`, on the maintainer's machine only)
  and writes it to `static/vendor/codemirror.js` with its entry in
  `VENDOR.md`. The bundle includes the Markdown, HTML and TOML languages
  (TOML is for phase 7), the search panel and history. The built file is
  committed; CI never runs the script.
- [x] **The textarea stays the form's value.** The editor replaces the
  textarea on screen, copies every change back into it and fires `input`
  on it. Forms, htmx requests and later phases read the textarea and need
  to know nothing about CodeMirror. Editors are rebuilt after htmx swaps
  `#fields` (the flow block buttons), keeping each one's text.
- [x] **Where:** `markdown` and `html` fields, at the top level and inside
  flow blocks, on the edit and new forms. `text` and `strings` fields stay
  textareas, now growing with their content.
- [x] **Editing:** syntax highlighting, soft wrap, list and quote
  continuation, indent with Tab (Escape then Tab leaves the editor, for
  keyboard users), undo history, find and replace, and a line and word
  count. Colours follow the theme toggle.
- [x] **Toolbar and shortcuts** for Markdown fields: bold (Ctrl/Cmd+B),
  italic (Ctrl/Cmd+I), link (Ctrl/Cmd+Shift+K; Ctrl/Cmd+K belongs to the
  palette of phase 4), heading, quote, inline code, code block, bulleted
  and numbered list, horizontal rule. Each wraps the selection or toggles
  the line prefix. Ctrl/Cmd+S still saves from inside the editor.
- [x] **Labels and problems** stay tied to the editor: the label focuses
  it, and a refused field shows its problem under it as now.

Scenarios: HTTP ones that the markup marks the right fields; `@browser`
ones for typing and saving writing exactly the typed text, each toolbar
action, a shortcut, editors surviving a flow block being added, and Ctrl+S
inside the editor.

Exit check: saving a record edited in the editor passes the round-trip
scenarios of `editing.feature` unchanged (what was not touched is not
rewritten).

### Decisions (phase 2, 2026-11-29)

- **Vendoring:** `scripts/vendor-admin` installs the pinned packages in a
  temp directory and bundles `static/vendor/codemirror.js` (about 550 KB
  minified, ES2020). Its entry file lists what is exported (state, view,
  commands, language, Markdown, HTML, TOML via `StreamLanguage`, search,
  highlight tags, `Prec`); add exports there when a phase needs more.
  Versions and SHA-256 are in `VENDOR.md`. TOML is bundled and unused
  until phase 7.
- **Markup contract:** `textarea[data-editor="markdown|html"]` gets an
  editor; `textarea[data-autogrow]` (`text`, `strings`) grows. The
  editor is `div.code-editor` right after the (visually hidden,
  `.editor-source`) textarea. The textarea gets every change and an
  `input` event; focusing it focuses the editor. Phase 7: put
  `data-editor="toml"` on the databag textarea and extend `attachEditor`
  in `js/editor.js` (a `toml` branch next to `html`; the toolbar is
  Markdown only).
- **Shortcuts** are bound as both `Ctrl-` and `Meta-` (B, I, Shift-K)
  because CodeMirror's `Mod` is Cmd only on a Mac; on a Mac this shadows
  Ctrl+B/I emacs cursor keys inside Markdown editors. Ctrl/Cmd+S is the
  page's generic shortcut, which bubbles up from the editor.
- **Colours:** `--syn-*` tokens in `00-tokens.css` (both dark blocks too);
  the highlight style uses them, so there is no theme script.
  `css/45-editor.css`. The old `.editor` class on forms became
  `form.editor`.
- **Harness:** steps `I type "<text>"` (into the focus), `I select all the
  text of`, `the editor ... soon shows / has a toolbar / has no toolbar /
  is dark`, `the page has an editor / no editor`, and the file step `does
  not contain`. `I type ... into` now selects through the editor when
  focus moved there.
- **Scenarios changed:** none in meaning. One fix: the
  Ctrl+S browser scenario in `features/browser/admin.feature` no longer
  asserts the "Saved." toast (under the full parallel run it was gone before
  the step looked; `shell.feature` still covers the toast). New: 6 HTTP scenarios in
  `admin.feature` and `features/browser/editor.feature`.


## Phase 3: live preview while typing

Goal: the preview shows the page as it would be if saved now, without
writing anything. Needs phase 2 only for the `input` events it listens to.

- [x] **Core: the text a save would write.** Split `edit::save` into
  computing the new file text (with the same validation) and writing it,
  and expose the first half.
- [x] **Core: a database with one file replaced.** Let the database load
  with an in-memory replacement for one content file, so the draft record
  is seen by everything that reads it: its own page, flow blocks,
  fallbacks of translations.
- [x] **Server: `POST /admin/preview?key=`** takes the same form body as
  a save, and answers with the rendered page: the draft through
  `motabhai_render::Renderer`, with the asset URLs of the last build (the
  `Site` has to keep them), a `<base href>` of the page's real URL so
  links and images resolve, and without the reload script or Edit button.
  Refused input answers 422 with the problems as JSON. Nothing is written
  and the site is not marked dirty.
- [x] **Client.** A debounced (about 300 ms) request on every `input`
  within the form, including flow block changes; requests that are
  overtaken are dropped. The result is shown in the preview frame without
  a flash and with the scroll position kept (two stacked frames, swapped
  when the new one has loaded, is one way). While input is refused the
  last good preview stays, with a quiet badge naming the problem.
- [x] **View toggle:** split, editor only, preview only, remembered in
  `localStorage`; on narrow screens it switches between the two.
- [x] **After a save** the preview is the built page again, as now. Hidden
  records still have no preview, and the new record form has none.
- [x] **Speed.** The admin already loads the site on every request; this
  does it on every pause in typing. Measure on the 1,000-post fixture of
  `incremental.feature`. If one preview takes more than about 150 ms,
  cache the loaded database between previews and invalidate it from the
  file watcher, rather than raising the debounce.

Scenarios: HTTP ones for the endpoint (draft title appears in the answer,
the file is untouched, a translation falls back, invalid input is 422, a
hidden record has none, links are based on the page's URL); `@browser`
ones for typing updating the frame, the badge on invalid input, the toggle.

Main risk: rendering needs what a build knows (fingerprinted stylesheet
names, thumbnails). If the last build's asset map cannot be reused
cleanly, stop and write up the options instead of rendering unstyled.

### Decisions (phase 3, 2026-11-29)

- **The main risk did not bite.** A `Build` already knows where every
  asset went, so `Build::asset_urls()` gives the map `asseturl` used and
  `Site` keeps the one from the last build that worked. A preview hands
  it to a fresh `Renderer` with `set_asset_urls`, and its stylesheet
  links are the fingerprinted files in the output directory. Thumbnails
  need no map (their URLs follow from the spec), but one a draft newly
  asks for is not made until a build: a broken image until the save.
- **Core.** `edit::prepare(db, key, changes) -> Pending { path, text,
  changed }` is the first half of `save`, which is now `prepare` and a
  write. `Database::load_with(project, path, text)` is the ordinary
  loader with one content file read from memory (a translation's file
  need not exist), so slugs, children's URLs, hidden inheritance, the
  duplicate URL check and translations' fallbacks all see the draft.
  `EditProblem::from_error` turns a load or render error into problems.
  `editing.feature` is untouched and passes.
- **Endpoint.** `POST /admin/preview?key=` (`admin/preview.rs`): 200 and
  the page; 422 and `{"problems": [{"field", "code", "message"}]}` when a
  save would refuse the input, the site would not load or render with
  it, or it hides the record (`motabhai::admin::no_preview`); 404 for no
  such record or a hidden one; 503 `motabhai::admin::not_built` before
  any build has worked; 500 when the site on disk does not load. Block
  buttons (`_action`) are ignored. It first waits for a pending build,
  as a page request does, so the asset URLs are current; it never marks
  the site dirty. The `<base href>` goes first in `<head>`, else after
  `<html>` or the doctype, else at the start.
- **Client.** `js/preview.js` on `form[data-preview]`: 300 ms after the
  last `input`, `change` or htmx swap it posts the form, aborting the
  request before it. The answer goes into a second, hidden iframe as
  `srcdoc`, is scrolled to where the shown one was on `load`, and then
  takes its place and its name (`preview`). The badge is
  `[data-preview-badge]` inside `.preview-frames`.
- **View toggle.** `js/view.js`; the choice is `motabhai:edit-view` in
  `localStorage` (`"split"`, `"editor"`, `"preview"`), put on `<html>` as
  `data-edit-view` by `theme-init.js` before the first paint. Below
  1200 px the split choice is hidden and a stored split shows the form.
  Before this phase a narrow screen had the preview under the form; now
  it has one or the other. Only a record with a preview has the toggle
  (`.split[data-view]`), so a stored "preview" cannot hide the form of a
  hidden record.
- **Speed: no cache.** On the 1,000-post blog of `incremental.feature`
  (release build, an M-series Mac) one preview of a post takes about
  110 ms, the blog's index the same, against about 55 ms for the edit
  page itself. Nearly all of it is loading the site twice (as saved, for
  `prepare`, and with the draft). That is under the 150 ms line, so the
  database is not cached. If it is ever needed, caching the saved
  `Database` in `Site` and dropping it in `mark_dirty` would halve it.
- **Not sandboxed.** The draft runs in a `srcdoc` frame of the admin's
  origin, as the built page in the old frame already did (the site and
  the admin share an origin), and the scroll hand-over needs that.
- **New dependencies:** none new to the lock file's set of crates;
  `motabhai-server` now names `motabhai-render` and `serde_json` (which
  axum already pulled in).
- **Scenarios changed:** none. New: a rule of 23 HTTP scenarios in
  `admin.feature` and `features/browser/preview.feature` (11). New
  steps: `the response links to the stylesheet that "<page>" links to`,
  `the frame "<name>" is visible|is not visible`, `I scroll the frame
  "<name>" down by <n> pixels`, `the frame "<name>" is scrolled down by
  <n> pixels`.


## Phase 4: search and command palette

Goal: reach any page or action from the keyboard.

- [x] **`GET /admin/search?q=`** answers ranked matches as an HTML
  fragment: pages (by title, ID, path, with model and language), and
  actions (New page and each "New <model>" shortcut, Pages, Themes, View
  site, toggle theme, and whatever screens exist: Media, Databags,
  Dashboard, Deploy). Actions are registered in one list that later
  phases append to.
- [x] **Palette.** Ctrl/Cmd+K opens a dialog with an input and the
  results; arrows move, Enter goes, Escape closes. With an empty query it
  lists recent pages (kept in `localStorage`) and the actions. On an edit
  page it also offers that page's actions: View, Add child, Move or
  rename, Delete.
- [x] **Shortcuts:** `/` focuses the sidebar filter, `g p` goes to Pages,
  `n` opens New, `?` lists the shortcuts. None fire while typing in an
  input or the editor.

Scenarios: HTTP ones for search (ranking of exact over partial matches,
hidden pages marked, translations, no match); `@browser` ones for opening
the palette, going to a page by keyboard alone, running an action.

### Decisions (phase 4, 2026-11-30)

- **Endpoint.** `GET /admin/search?q=&page=` (`admin/search.rs`,
  `view/search.rs`, `templates/search.html`) answers a fragment of up to
  three groups: "On this page" (only with `page=` naming a record),
  "Pages" (only with a query) and "Actions". A match is on the title (a
  translation by its own title only; one that repeats the primary's title
  is skipped), ID or path. Rank: 0 same, 1 prefix, 2 a word starts with
  it, 3 contains; a path match counts 4. Ties by lower-case title, then
  key. At most 20 pages, with "Showing 20 of N pages". A site that does not
  load answers 500 (the broken page); the palette says so.
- **Actions are one list**, `actions()` in `view/search.rs`, with a doc
  comment saying where later screens add theirs. An `Item` is a link
  (`url`) or a command (`command`, a name `js/palette.js` maps to a
  function). Page actions: `page_actions()` in the same file.
- **Palette** (`js/palette.js`, `css/55-palette.css`, markup at the end of
  `layout.html`): Ctrl/Cmd+K is caught in the *capture* phase on
  `document`, so CodeMirror cannot take it (it binds Ctrl-K on a Mac).
  Results are fetched 80 ms after the last input, an older request being
  aborted, and `data-query` on `[data-palette-results]` says which query
  they answer. Recent pages: `motabhai:recent:<site id>` in localStorage,
  written by any page with `[data-page-key]` (the edit page's
  `.page-head`, which also has the title and path), shown for an empty
  query, nine kept, the current one left out.
- **Shortcuts** (`js/keys.js`): `/`, `g p`, `n`, `?`. Not fired while
  typing (input, textarea, select, contenteditable, `.cm-editor`), with a
  dialog open, or with Ctrl/Cmd/Alt. The "g" has no timeout: any other key
  or a click forgets it (a 1 s timeout failed under a parallel run). The
  shortcuts dialog is `[data-shortcuts-dialog]`; "Keyboard shortcuts" in
  the palette opens it too.
- **Theme.** `theme.js` now exports `toggle()` (light <-> dark by what is
  on screen).
- **Scenarios changed:** none. New: a rule of 26 HTTP scenarios (outlines counted once) in
  `admin.feature` and `features/browser/palette.feature` (22). New steps:
  `the response lists "<a>" before "<b>"`, `the palette soon shows results
  for "<q>"`.
- **New dependencies:** none.


## Phase 5: tree drag and drop, rename and bulk actions

Goal: reorganise the site from the tree. Uses the tree of phase 1.

Note: children have no manual order (queries order them by a field), so
dragging **moves a page under another parent**; it does not reorder.

- [x] **Drag and drop** in the sidebar and on the Pages screen. Dropping a
  page on another posts the existing `/admin/move` with the new parent and
  the same ID. Rows that cannot take children are not drop targets; the
  server still decides, and a refused move is a toast with the problem and
  nothing moved. A dialog confirms first, showing the old and new URL,
  because a move changes URLs. Keyboard users keep "Move or rename".
- [x] **Inline rename** on the Pages screen (F2 or a rename button): edits
  the page's **ID**, which is its directory and the end of its URL,
  through the same endpoint, with the same URL warning. Titles are fields
  and are changed in the form.
- [x] **Bulk actions** on the Pages screen: checkboxes, select all in a
  branch, then Delete, Hide or Unhide. `POST /admin/bulk` takes an action
  and keys. A page whose ancestor is also selected is skipped for Delete.
  Hide and Unhide write only `_hidden`. Each page succeeds or fails on its
  own; the answer lists what was done and each refusal. Delete confirms
  with the count of pages, children and attachments that will go.

Scenarios: HTTP ones for `/admin/bulk` (each action, nested selections,
the root refused, partial failure, only `_hidden` changing in the file);
`@browser` ones for a drag that moves, a drag that is refused, a rename,
and a bulk hide.

### Decisions (phase 5, 2026-11-30)

- **Moves.** `js/moves.js` posts to the existing `/admin/move` (also for
  the inline rename) after a dialog with the old and new URL; the server
  decides. `js/dragdrop.js` listens for `dragstart`/`dragover`/`drop` on
  rows with `data-drag-key`/`data-drop-key`, set in `tree.html` and the
  Pages table; a refusal is a toast shown after the reload
  (`toastAfterLoad`, kept in localStorage). A page is not a target for
  itself, its descendants or its current parent.
- **Rename** (`js/rename.js`) edits the ID in place; Enter asks, Escape
  gives up.
- **`POST /admin/bulk`** (`admin/tree.rs`): `action` and repeated `key`;
  each page is done on its own and the answer is JSON with `done`,
  `skipped` (pages under a deleted one) and `refused`. Hide and unhide
  write only `_hidden`. The home page is refused but does not stop the
  rest. `js/bulk.js` confirms Delete with the page and attachment counts
  (`data-pages`, `data-attachments` on each row).
- **Scenarios:** a rule in `admin.feature` ("Several pages are deleted,
  hidden or unhidden at once") and `features/browser/pages.feature` (16).
- **New dependencies:** none.

## Phase 6: media library

Goal: see and manage every attachment of the site in one place.

- [x] **`/admin/media`**: every attachment of every page, as a grid or a
  list, with thumbnail, name, owning page (linked), type, size, and for
  images the dimensions. Filter by name and by kind (images, documents,
  other); sort by name, size or page.
- [x] **Thumbnails** at `GET /admin/media/thumb?key=`, made on demand with
  the image code `motabhai-build` already has and cached under
  `.motabhai/`, keyed by the file's content. SVGs are served as they are;
  other kinds get an icon by type.
- [x] **Used by.** For each attachment, the pages that reference it. The
  build state already records `attachment` dependencies per page; use
  that where there is a build, and say "not referenced by any built page"
  rather than "unused".
- [x] **Actions:** upload to a chosen page (a picker of pages whose model
  allows attachments, then the existing upload endpoint), delete (the
  existing endpoint, with a warning when it is used), and copy a Markdown
  link or image tag for use in that page's body.
- [x] **The edit page's attachments panel** uses the same component, so
  it gains thumbnails, sizes and the copy button.

Scenarios: HTTP ones for the listing, filters, thumbnails (an image, an
SVG, a text file, a name that is not an attachment), used-by, and uploads
refused as today; `@browser` ones for filtering and copying a link.

### Decisions (phase 6, 2026-11-30)

- **Endpoints.** `GET /admin/media?q=&kind=&sort=&view=` (`admin/media.rs`,
  `view/media.rs`, `templates/media.html`) lists the attachments of
  primary-language records; `kind` is `image`, `document` or `other` (by
  extension), `sort` is `name`, `size` (largest first) or `page`, `view` is
  `grid` or `list`. Filtering is a plain GET form, so it works by URL.
  `GET /admin/media/thumb?key=` takes an attachment key (`<record key>` +
  `/` + name, as `attachment_key`), answers 404 for anything that is not an
  attachment or not an image.
- **Thumbnails** are PNGs of at most 240 px, made by
  `motabhai_build::preview` (not the template `thumbnail` machinery, which
  is tied to the build's artifacts) and cached as
  `.motabhai/previews/<blake3 of version + bytes>.png`, so a changed file
  gets a new one. Old ones are never pruned. SVGs are sent as they are with a
  `sandbox` CSP.
- **Used by** comes from `motabhai_build::attachment_users`, which reads the
  `attachment` inputs of `page` sources in the build state; `None` (no
  state) shows "Not built yet". A page that links a file only in Markdown
  text is not recorded, hence "Not referenced by any built page".
- **Actions.** Upload and delete reuse the existing endpoints with
  `&back=media` (`KeyQuery::back`), which only changes where the success
  redirect goes; refusals still show the edit page. The upload picker is a
  `<select>` whose chosen option's `data-action` js/media.js puts on the form.
- **Shared component.** `templates/attachment.html` has the macros
  `preview`, `facts` and `copy`, used by the library and the edit panel.
  The edit panel does not show "used by".
- **Palette and nav:** "Media" is in `actions()` and the sidebar.
- **Scenarios:** a rule of HTTP scenarios in `admin.feature` and
  `features/browser/media.feature` (5). New step: `the directory "<path>"
  holds <n> file(s)`.
- **New dependencies:** none.

## Phase 7: databag editor

Goal: edit `databags/*.toml` without leaving the admin. Needs phase 2.

- [x] **Core:** list, read, write, create and delete databags by name,
  refusing names that are not plain file names and text that is not valid
  TOML, with the parse error's line, column and message as a problem
  (`motabhai::admin::invalid_databag`).
- [x] **`/admin/databags`** lists them with their top-level keys;
  **`/admin/databags/edit?name=`** is one CodeMirror editor in TOML mode
  with Save. A refused save shows the text again with the error marked on
  its line. What is written is exactly what was typed, with line endings
  normalised and a final newline. Saving marks the site dirty, so pages
  that use the bag rebuild.
- [x] **Create and delete**, the latter after a confirmation that names
  the templates that call `bag("<name>")` (a text search of `templates/`
  and the theme's).

Scenarios: HTTP ones for each operation and refusal, comments surviving a
save, and a page that uses the bag rebuilding; one `@browser` scenario for
the error being marked in the editor.

### Decisions (phase 7, 2026-11-30)

- **Core:** `motabhai_core::databags` (`list`, `read`, `write`, `create`,
  `delete`, `users`, `normalise`). A name is letters, digits, `-` and `_`
  (no `.`, since `bag("a.b")` is a key lookup); anything else is a refused
  `Problem` on create and a 404 on read, save and delete. `write` validates
  with `toml::Table` and gives line and column (from 1) and the line's
  text. Saving needs the file to exist; creating writes an empty file.
- **Endpoints:** `GET`/`POST /admin/databags` (list; create from `name`,
  a trailing `.toml` is dropped), `GET`/`POST /admin/databags/edit?name=`
  (field `text`), `GET`/`POST /admin/databags/delete?name=` (the GET is the
  confirmation page, so deleting works without scripts). All answer as
  the other screens do: 303 on success, 422 with the form shown again.
- **Error marking** needed no new vendored export: the editor's
  `data-error-line`/`-column` put the cursor there and `.has-error` tints
  CodeMirror's active line until the text changes. `data-editor="toml"` uses
  the bundled `StreamLanguage` TOML mode, with no toolbar.
- **Used by** is a text search for `bag(` followed by the quoted name
  ending at the quote or a `.`, in `templates/` and the theme in use's
  templates; a `bag(name_variable)` call is not found.
- **Scenarios:** a rule of 20 HTTP scenarios in `admin.feature` and
  `features/browser/databags.feature` (4); new step `the editor "<name>"
  soon marks line <n> as the error`. Not covered: CRLF input (a Gherkin
  table cannot hold `\r`); `normalise` is a plain replace.
- **New dependencies:** none.

## Phase 8: dashboard, build status and deploy

Goal: the admin shows what the terminal shows, and can publish the site.

- [x] **Build status everywhere.** The `Site` keeps the last build's
  outcome: when, how long, rebuilt/unchanged/removed counts, or the error
  report. `GET /admin/events` streams status changes; an indicator in the
  top bar shows building, built or failed, and opens the report.
- [x] **Dashboard at `/admin/`**; the Pages screen moves to
  `/admin/pages`. It shows the build status and any error, counts (pages,
  hidden pages, translations missing per language), recently changed
  pages (by file time), hidden pages, and the two panels below.
- [x] **Changes panel (git, read-only).** In a repository with git
  installed: the branch, the last commit, and the content, model,
  template and config files with uncommitted changes, each linked to its
  form where it has one. Otherwise the panel is absent, with no error.
  The admin never runs a git command that writes.
- [x] **Deploy panel.** One row per `[deploy.*]` target: name, type,
  destination, and a Deploy button. The button opens a dialog naming the
  target and destination; confirming posts `POST /admin/deploy?target=`.
  The server runs `motabhai deploy <name>` (its own executable, in the
  project root), so hooks, checks and the build are exactly the CLI's, and
  streams its output to the page until it ends with success or the error.
  One deploy at a time; dev-server rebuilds wait for it, and the site is
  marked dirty afterwards. With no targets, the panel explains how to add
  one and links to the docs.
- [x] **Do not read secrets into the page**: show a target's destination,
  never credentials or environment values. A missing credential is
  reported by the deploy's own error.

Scenarios: HTTP ones for the dashboard's lists, the status stream after a
failing and a fixed build, the changes panel in a repository, outside one
and without git on the PATH, and deploys with the existing stand-ins of
`cli/deploy.feature` (a local git remote, rsync to a directory, the S3
stand-in): success, a failing target, an unknown target, a second deploy
while one runs, a cross-site POST. One `@browser` scenario for confirm,
stream, done.

### Decisions (phase 8, 2026-11-30)

- **Status:** `Site`'s status is a `tokio::sync::watch` channel of
  `Status { outcome: Outcome, building, finished, millis }`, `Outcome` being
  `Pending`, `Built { rebuilt, unchanged, removed }` or `Failed(report)`.
  `GET /admin/events` sends a `status` event (JSON from
  `view::build_status`: `state` = pending/building/built/failed, `label`,
  `summary`, `finished` in RFC 3339 UTC, `report`) on connect and on every
  change. The indicator (`[data-build-status]` in `layout.html`) and the
  dashboard's build card follow it (`js/build-status.js`); times are shown
  in local time by `js/local-time.js` (`time[data-local-time]`). The
  dashboard does not wait for a build, so HTTP scenarios poll with
  `requesting "<path>" soon gives "<text>"`.
- **Routes:** `/admin/` is the dashboard (`admin/dashboard.rs`,
  `view/dashboard.rs`, `dashboard.html`), Pages is `/admin/pages`,
  `Section::Dashboard` is new. `jump` to a URL that is no page still goes
  to `/admin/`, now the dashboard. The palette has Dashboard, Pages
  (`/admin/pages`) and Deploy (`/admin/#deploy`); `g d` goes to the
  dashboard.
- **Changes panel:** `admin/changes.rs` runs `git --no-optional-locks`
  (and `GIT_OPTIONAL_LOCKS=0`) `rev-parse --show-prefix`, `symbolic-ref`,
  `log -1` and `status --porcelain=v1 -z --untracked-files=all -- .`;
  any failure (no git, not a repository) means no panel. Listed: `content/`,
  `models/`, `templates/`, `databags/` and `motabhai.toml`, paths relative
  to the project root (the site may be a subdirectory of the repository).
  Links come from the loaded records' files and attachments, and from
  databags that still exist.
- **Deploys:** `crate::deploy` (`Deploys` in the `Site`). `POST
  /admin/deploy?target=` validates the name against the config (404),
  refuses while one runs (409, `message.html`), else answers 303 to
  `/admin/deploy`. A thread runs `current_exe() deploy <name> --output
  <served dir>` in the project root with `NO_COLOR=1`, inside
  `Site::exclusive` (the build lock), then marks the site dirty and
  rebuilds. Output lines (stdout and stderr, `\r` made `\n`) go into a
  watch channel; `GET /admin/deploy/events?from=<bytes>` sends `progress`
  events (JSON `state`, `title`, `output` since the last one), and
  `js/deploy.js` appends them and closes the stream when it ends. Only the
  last deploy is kept, in memory.
- **Secrets:** the destination shown is built from the config only, with
  any `user:password@` dropped from a URL (`without_credentials`); the
  child inherits the environment, and nothing reads it.
- **Changed scenarios:** in `admin.feature` the scenarios about the Pages
  table request `/admin/pages` (the tree's labels, the table, drag data,
  the whole cycle's last check) and the palette's `pages` row expects
  `href="/admin/pages"`; `browser/pages.feature` opens `/admin/pages`. `the
  browser is soon at` now sets the "has not reloaded" mark on arrival.
- **Scenarios:** `features/dashboard.feature` (24 HTTP) and
  `features/browser/dashboard.feature` (3), plus `g then d` in
  `browser/palette.feature`. A deploy is held open with a `before_build`
  hook that waits for a file `go`. Not covered: a dev-server rebuild
  waiting for a deploy (it holds the same lock as builds), a repository
  without commits, and the site in a subdirectory of a repository.
- **New dependencies:** none (`jiff` through `motabhai_core::jiff`).

## Phase 9: docs, screenshots and exit check

- [x] Rewrite the admin documentation around the new screens, split from
  the dev server page: the shell and navigation, editing and preview,
  media, databags, the dashboard and deploying, shortcuts. Retake every
  screenshot, including the quickstart's.
- [x] A final `@browser` scenario for the whole cycle: create a page from
  the palette, write its body in the editor, watch the preview follow,
  upload an image, save, move it by dragging, deploy to a local target,
  delete it.
- [x] Update `PLAN.md`, `HANDOVER.md`, `README.md` and the changelog, and
  review the binary's size (the vendored editor is the main addition).

### Decisions (phase 9, 2026-11-30)

- The admin text moved from `docs/content/dev-server/` to
  `docs/content/admin/` (one page with a heading per area, rather than six
  pages, so the search and the "Limits" stay in one place); links to
  `/dev-server` that meant the admin now point at `/admin`.
- Screenshots were taken with Chrome's `--headless=new --screenshot` against
  a fresh `motabhai new` site, in the system's dark theme: Pages, the edit
  form, the post, and a new dashboard picture. `--virtual-time-budget`
  hangs on the dev server's event stream; do not use it.
- The cycle scenario needed one new step, `I choose the file {string} in
  {string}`, which sets a file input from a file of the site. Uploading
  reloads the form, so the scenario uploads before typing the body.

