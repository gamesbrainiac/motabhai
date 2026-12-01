# Design

## Context

See `proposal.md` for the motivation. What shapes the approach:

- Markdown and HTML fields are CodeMirror 6 views over a hidden `<textarea>` that stays the form's value (`static/js/editor.js`, 296 lines, one file). Forms, htmx and the live preview read the textarea and know nothing of CodeMirror.
- CodeMirror is one vendored ES module, `static/vendor/codemirror.js` (549 KB), built by hand with `scripts/vendor-admin` and committed. CI never builds it.
- `build.rs` embeds every file under `static/` and joins `static/css/*.css` in name order, so a new script or stylesheet only needs its file.
- Behaviour that only exists in the browser is tested by `@browser` scenarios driving headless Chromium over the DevTools protocol (`crates/motabhai/tests/bdd/steps/browser.rs`); everything the server does is tested over HTTP in `features/admin.feature`. The runner uses `fail_on_skipped`, so a scenario with an undefined step fails the run.
- Any `_action` posted to `/admin/edit` re-renders the form from the posted values without saving; that is how the flow block buttons work.
- `editing.feature` guarantees that saving rewrites nothing that was not touched.

## Goals / Non-Goals

**Goals:**

- Live preview as a layer of decorations over the unchanged document, so the round-trip guarantee holds by construction.
- Small modules with one owner each, so tasks can be built in parallel without touching the same files.
- Every requirement backed by a Gherkin rule before its code is written.

**Non-Goals:**

- A second editor engine, a Markdown serialiser, or any change to how `motabhai-core` saves.
- Pixel-identical rendering to the built site; the split preview remains the truth for that.
- Editor rendering of footnotes, raw HTML blocks or motabhai's link resolution: they stay as highlighted source.

## Decisions

### D1. Live preview is decorations driven by the Markdown syntax tree

The editor switches from `markdown()` to `markdown({ base: markdownLanguage, codeLanguages })`, whose GFM grammar parses strikethrough, tables and task lists. Live mode walks `syntaxTree(state)` over the visible ranges and emits:

- `Decoration.replace` over mark nodes (`EmphasisMark`, `HeaderMark`, `QuoteMark`, `CodeMark`, `LinkMark`, `URL`, fence lines) when the selection does not touch the enclosing construct;
- `Decoration.line` classes for headings (per level), quotes, list items and code block lines;
- `Decoration.mark` classes for bold, italic, strikethrough, inline code and link text;
- widgets for bullets, rules, task checkboxes, images and tables.

"Touches" means: for inline constructs, the selection range intersects the construct's node; for line-level marks, the selection has a head on that line; for code blocks and tables, anywhere inside the node. Hidden ranges are also given to `EditorView.atomicRanges` so arrow keys step over them.

Inline and line decorations come from a `ViewPlugin` (viewport only). Images and tables change vertical layout, which CodeMirror only allows from a `StateField`, so those two come from state fields that scan the whole tree; `ensureSyntaxTree` is given a 50 ms budget and what is not parsed yet stays source.

*Alternatives:* ProseMirror/Tiptap or Milkdown (true WYSIWYG): rejected with the user, since re-serialising breaks the round-trip guarantee and adds a second engine. Rendering through the server's preview endpoint: rejected, a round trip per keystroke and no way to map the HTML back to cursor positions.

### D2. `editor.js` becomes a directory of extensions

```
static/js/editor.js            entry: feature() registration only (URL unchanged)
static/js/editor/core.js       attachEditor, keymap, textarea sync, count
static/js/editor/toolbar.js    the tools and the toolbar, plus the Source button
static/js/editor/mode.js       live/source Compartment, storage, cross-editor sync
static/js/editor/live/index.js composes the live extensions
static/js/editor/live/inline.js  blocks.js  tasks.js  images.js  tables.js
static/js/editor/slash.js      the slash menu and the empty-editor hint
static/js/editor/input.js      typing shortcuts
static/css/46-live-*.css  47-slash.css   one stylesheet per module
```

Each module exports one function returning a CodeMirror extension. The refactor task creates every file, the live modules as stubs exporting `[]`, already imported by `live/index.js`. Each later task then fills exactly one module and one stylesheet, so parallel tasks never edit the same file.

*Alternative:* keep one file. Rejected: it would force every editor task to run in sequence and grow to over a thousand lines.

### D3. Mode is one Compartment per editor, one choice per browser

`mode.js` holds `motabhai:editor-mode` (`"live"`, the default, or `"source"`) through `storage.js`, and keeps a set of live Markdown views. The Source button (`aria-pressed`) writes the choice and reconfigures every view's compartment; the document, selection and history are untouched because only the compartment changes. HTML and TOML editors never get the compartment.

### D4. Code block colours: a fixed language list in the bundle

`codeLanguages` maps info strings to parsers bundled in `codemirror.js`: `@codemirror/lang-javascript` (js, jsx, ts, tsx), `lang-json`, `lang-html` (already there), `lang-css`, `lang-python`, `lang-rust`, `lang-sql`, `lang-yaml`, and the legacy modes `shell` and `toml` (already there). Everything is in the one bundle, loaded as now. The bundle has a budget of 900 KB minified, checked by `scripts/check-vendor` together with its SHA-256 against `VENDOR.md`.

*Alternative:* `@codemirror/language-data` with lazy loading: rejected, it needs code splitting, which the single embedded bundle and the static file list do not have.

### D5. The slash menu is `@codemirror/autocomplete` with one source

A completion source that matches `/\w*` only when the text before it on the line is indentation and list or quote marks, and the position is not inside `FencedCode`, `CodeBlock` or `InlineCode`. Options carry a label, aliases (matched through a custom filter) and an `apply` function that dispatches the replacement and selection. `activateOnTyping` is on for this source only; the default keymap gives arrows, Enter, Escape, and Tab is added. The package provides the listbox ARIA, positioning and scroll handling.

The items are a registry in `slash.js` (`registerSlashItem({ label, aliases, when, apply })`, where `when(view)` decides whether the item is offered in that editor), holding the twelve of this change. `notebook-posts` adds a "Code cell" item through it without editing the module.

The empty-editor hint is the existing `placeholder()` extension given `"Type '/' for commands"` when the textarea has no placeholder.

*Alternative:* a hand-made tooltip. Rejected: more code to own for the same behaviour, and accessibility to get right again. Cost: about 30 KB in the bundle.

### D6. Typing shortcuts are an input handler and a key binding

`EditorView.inputHandler` turns `[]` + space at line start into `- [ ] ` as one transaction after the plain insertion, so one undo restores `[] `. Enter on an unclosed fence line is a high-precedence key binding that inserts `\n\n` + the fence; it decides "unclosed" from the syntax tree (a `FencedCode` node with one `CodeMark`). Everything else ("`# ` makes a heading") needs no code: it is Markdown, and live mode renders it.

### D7. Images resolve against the built page, same origin only

`view::edit` already computes the record's URL for the preview. The body textarea (and every Markdown textarea of the record) gets `data-image-base="<that URL>"`, absent for hidden records. `images.js` resolves an image address with `new URL(src, base)`; if the result's origin is not the admin's, or there is no base, it renders the placeholder without creating an `<img>`. Otherwise it renders `<img loading="lazy">` and swaps to the placeholder on `error`. An attachment uploaded a moment ago appears once the dev server has rebuilt; until then it is the placeholder, and the widget retries when the build status stream reports a finished build.

*Alternatives:* serve source files through a new admin endpoint (works for hidden records and before the build): deferred, since it is a new route with path-safety rules of its own, for a case the placeholder already handles honestly. Loading remote images: rejected, opening a page should not call other sites.

### D8. Tables: a block widget built from the source, click maps back

`tables.js` replaces a `Table` node with a block widget rendering `<table>` from the tree's `TableHeader`/`TableRow`/`TableCell` nodes, cell text rendered by reusing the inline renderer on the cell's substring (bold, italic, code, links only). Each `<td>` carries the document offset of its cell; `mousedown` on a cell dispatches a selection at that offset, which makes the selection touch the table and so reveals the source. The widget's `eq` compares the table's source text, so typing elsewhere does not rebuild it. The wrapper has `overflow-x: auto`.

### D9. The writing layout is chosen on the server, drawn by one template

`view::edit` adds `writing: bool` (model has a `string` field named `title` and a `markdown` field with `body = true`) and splits the field views into `title`, `properties`, `body` and `rest` (flow fields and anything after the body that is a flow field). `edit.html` branches on `writing`; the field macros in `fields.html` are reused unchanged, with a `bare` flag that hides the visible label (kept for assistive technology with the admin's existing visually-hidden class). The form, its `action`, the field names, `#fields`, the save bar and the panels are the same elements, so htmx swaps, the live preview and saving need no change. `.split` gets `data-writing`.

The body editor grows with its content: in the writing layout `.cm-scroller` has no max height and the toolbar is `position: sticky`.

Default view: `theme-init.js` puts any stored view on `<html>`, now including `"split"`; `view.js` stores `"split"` instead of deleting the key. With no attribute, CSS decides: `.split[data-view]` is split as now, `.split[data-view][data-writing]` hides the preview. `view.js`'s `current()` reads the default from `data-writing` the same way.

### D10. Drafts: `FormData` in `localStorage`, restored through the server

`js/draft.js` attaches to `form.editor[data-draft-key]`.

- **Key and revision.** The server renders `data-draft-key="<record key>\n<language code>"` and `data-revision`, a hex hash of the bytes of the record's source file for that language (the workspace's existing hash crate; the implementer picks the one `motabhai-server` already links). The key in storage is `motabhai:draft:` + the draft key.
- **Snapshot.** `[...new FormData(form)]` minus `_action` and `_add.*`, as a list of pairs. The baseline is the snapshot at page load; after a refused save (HTTP 422, which the template marks with `data-refused`) the form is dirty by definition.
- **Dirty.** On `input`, `change` and `htmx:afterSwap`, compare the snapshot with the baseline; set the indicator (`role="status"` in the save bar); after 500 ms without changes write `{ at, revision, pairs }` or remove the entry when clean.
- **Offer.** On load: prune entries older than 30 days; if an entry exists and differs from the baseline, show the banner (`role="region"`, labelled), adding the stale line when `revision` differs.
- **Restore.** POST the draft's pairs plus `_action=restore` to the form's action with `htmx.ajax`, targeting `#fields` with the same `hx-select`/`hx-swap` as the block buttons. The server's existing action path re-renders the form from the pairs; `form::apply_action` gets an explicit no-op `restore` arm so the action is named rather than accidental. After the swap the editors re-attach (existing behaviour), the form is dirty against the unchanged baseline, and `preview.js` already refreshes on `htmx:afterSwap`.
- **Clearing.** On submit with the save action, set `pending: true` on the entry; on the next load, an entry with `pending` is removed when the page is not marked `data-refused`. This avoids losing the draft when a save is refused or the request fails.

*Alternatives:* restoring by setting input values in the page: cannot recreate flow blocks. IndexedDB: unnecessary for a few kilobytes per page. Keeping drafts on the server: that is the drafts feature proper, out of scope.

### D11. BDD workflow and guardrails

- **Scenarios first.** Each task group starts with a task that writes the group's Gherkin (one `Rule:` per spec requirement, carrying a comment `# spec: <capability>/<requirement name>`), then a task for its step definitions, then implementation tasks that each name the scenarios they turn green. Because the runner fails on undefined steps, a group is committed once, when it is green; inside a group the working tree may be red.
- **Steps per area.** New steps go in new files, `steps/browser_editor.rs`, `steps/browser_layout.rs`, `steps/browser_drafts.rs`, registered once by the first harness task, so groups do not collide in `browser.rs`. Steps wait with the harness's existing "soon" polling; no fixed sleeps.
- **`scripts/check-specs`** (host or CI, needs Node): `npx @fission-ai/openspec@2.2.0 validate --all --strict` with telemetry off, then a coverage check: every `### Requirement:` under `openspec/specs/` and `openspec/changes/*/specs/` (archive excluded) must be named by a `# spec:` comment in some file under `features/`. A change may list requirements not yet covered in `openspec/changes/<name>/.coverage-pending`, which must be empty before archive; this lets specs land before their scenarios.
- **`scripts/check-vendor`** (POSIX sh, no Node): the SHA-256 of `codemirror.js` equals the one in `VENDOR.md`, and its size is within budget. Called from `scripts/run-checks`, so the container, the hook and CircleCI all run it.
- **CI.** CircleCI gets a `specs` job on `cimg/node` running `scripts/check-specs`, required beside `check`. The pre-commit hook runs `scripts/check-specs` when `npx` is on the PATH and says so when it is not.
- **Subagents.** Each task records a model tier: *haiku* for mechanical edits with an exact recipe, *sonnet* for ordinary implementation against written scenarios, *opus* for work that sets a pattern others copy or has subtle interaction (the editor refactor, live core, tables, draft restore, harness design). Parallel tasks run in separate git worktrees on disjoint files (D2); the coordinator merges, runs the task's named scenarios itself, and does not tick a task on a subagent's word. Each group ends with `scripts/check`; the change ends with an independent review.

## Risks / Trade-offs

- [Hidden marks make the cursor feel odd: clicks land beside hidden text, selections jump as marks appear] → Reveal on the whole construct, atomic ranges for arrows, scenarios for cursor crossing; Source toggle as the escape hatch.
- [Block widgets from a `StateField` scan the whole document on every change; slow on very long posts] → Incremental: map existing decorations through changes and rescan only changed ranges; a scenario types into a 2,000-line body and must stay within the harness's "soon" window.
- [Bundle grows by about 250 to 350 KB, all in the binary] → Budget enforced by `scripts/check-vendor`; language list fixed in D4.
- [`@browser` scenarios are slow, and this adds roughly 70 of them to a serial CI run] → Scenario outlines share a background; assertions that can be made over HTTP are; watch the `check` job's time and split browser scenarios into a parallel CircleCI job if it passes 15 minutes.
- [Lezer's Markdown differs from pulldown-cmark at the edges, so the editor may render something the site does not] → Live mode is an aid, the split preview is authoritative; documented in the admin docs.
- [A draft restored onto a page that changed on disk overwrites the newer text on save] → The banner says so before Restore; nothing is applied without a click.
- [`localStorage` holds post text in the clear] → Same machine and origin as the site's own files; drafts expire after 30 days and are removed on save or discard.
- [The vendored bundle can only be rebuilt on the maintainer's machine with network] → It is the first implementation task and blocks the rest; if the subagent cannot reach npm, the coordinator asks the user to run `scripts/vendor-admin`.

## Migration Plan

No data migration. The stored view `"split"` was previously represented by an absent key; an absent key now means "the layout's default", which changes nothing for form-layout pages and gives posts the Editor view. Rollback is reverting the branch; drafts left in browsers are ignored by the old scripts.

## Open Questions

- Whether hidden records should show images through a source-file endpoint (D7) can wait for feedback; the placeholder is correct behaviour meanwhile.
