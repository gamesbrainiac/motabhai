# Handover: phase 6 done, phase 7 next

Written 2026-11-29 at the end of phase 6. Read `PLAN.md` first. This file
covers what phase 6 added, the decisions it made, and the known gaps. The
decisions of phases 2 to 5 all still hold; they are pinned by scenarios.
The phase 5 handover, with its record keys, flow blocks, alternatives,
pagination and virtual pages, is in the git history of this file
(`efca259`).

## State of the repo

```
crates/motabhai-core/src/
  edit.rs      new: writing records back (save, draft, create,
               move_record, delete, add_attachment, remove_attachment,
               child_models), with toml_edit
  model.rs     Models::blocks()
crates/motabhai-server/src/
  admin/mod.rs     routes, the safety guard, handlers
  admin/form.rs    decoding the edit form, the flow block buttons
  admin/view.rs    template contexts, the embedded MiniJinja environment
  admin/templates/ layout, tree, edit, new, move, delete, slug, message,
                   broken, fields (macros)
  admin/static/    admin.css, admin.js, htmx.min.js (2.0.4, vendored)
  http.rs          merges the admin router; the edit button
  site.rs          Site::admin; plain_report is crate-visible
  lib.rs           ADMIN_PATH; the admin is on only on loopback addresses
features/editing.feature, admin.feature   new
```

New dependencies: `toml_edit` 0.25.21 (core); `minijinja` 3.1.0 with
`serde`, `serde` 1.0.229 and axum's `multipart` feature (server). htmx is
`crates/motabhai-server/src/admin/static/htmx.min.js`, from
`https://unpkg.com/htmx.org@2.0.4/dist/htmx.min.js` (sha256
`e209dda5c8235479f3166defc7750e1dbcd5a5c1808b7792fc2e6733768fb447`, 0BSD
licence); replace the file to upgrade it.

Verified at handover on rustc 1.100.1 (macOS): fmt, clippy with
`-D warnings`, 48 core unit tests, 28 features with 676 scenarios, docs
for the four library crates with `-D warnings`. `scripts/check` (Linux,
in the container, plus clippy for Windows) passed on the same tree.

A review after phase 6 removed the one public item nothing referred to
(`edit::content_dir`) and brought the README's crate table, the crate
docs and `features/README.md` in line with the code. Every step
definition is used by a scenario. `OrderKey::asc` and `OrderKey::desc`
are used only by the unit tests in `motabhai-core`.

## Decisions made in phase 6

### Writing records back (`motabhai_core::edit`)

- Input is form text: `Changes` maps a field name to
  `Input::Values(Vec<String>)` (most types take the first value;
  `checkboxes` one value per ticked choice; `strings` one item per line of
  every value; a `boolean` is true if any value is `true`) or
  `Input::Blocks` for a flow field. Fields not in `Changes` are left alone.
  System fields are `_slug`, `_template`, `_hidden`, `_discoverable`
  (`""`, `true`, `false`) and `_redirect_from` (one URL per line);
  `_model` is never edited.
- Text loses `\r`, trailing whitespace and leading blank lines; single-line
  types are trimmed. An empty input removes the key, so the default (or,
  in a translation, the primary language) applies again.
- The front matter is parsed with `toml_edit`. A value that parses to the
  same field value as the file's is not touched (so `0x10`, `'Home'` and
  odd array spacing survive); a changed value takes over the old one's
  comments and spacing. A key the file leaves out stays out while its
  input equals what the record shows (its default, the primary's value in
  a translation, or `false` for a boolean).
- New keys go after the existing key whose model field comes last before
  them; new system fields go first. Existing keys never move.
- The body is kept byte for byte unless it changed (compared trimmed); a
  new body is written after one blank line. A file without front matter
  gets some only when a key is set.
- Flow blocks: each `BlockInput` names the block it `source`d from, so a
  reordered block keeps its table as written (key order, comments). New
  blocks are fresh `[[field]]` tables; a field that was an inline array
  stays one. Reordering renumbers the table positions so `toml_edit`
  writes them in the new order. No blocks removes the field.
- Before writing, every value is checked with the field's own parser
  (same codes as loading, such as `motabhai::field::wrong_type`), required
  fields of `index.md` and of blocks are checked
  (`motabhai::content::missing_field`), and the new text is parsed as the
  loader would, including the parent's `slug_format`. Problems come back as
  `EditProblem { field, code, message }`, where `field` is the input name
  (`price`, `content.1.text`, or empty). Nothing is written then.
- Translations save to `index.<lang>.md`, creating it on first save; their
  required fields may be empty. Saving with nothing to say writes no file.

### Records and attachments

- `create` makes `<parent>/<id>/index.md`. An empty ID is `slugify(title)`.
  IDs must be valid single slugs not starting with `.`
  (`motabhai::admin::invalid_id`) and free (`motabhai::admin::exists`).
  `_model` is written only when it is not what the parent infers.
  `child_models` lists the models a parent allows and the one it infers.
- `move_record` renames the directory (children, translations and
  attachments go with it). It refuses moving the root, under itself, or
  under a parent that forbids children or the record's model
  (`motabhai::admin::invalid_move`). A record that inherited its model
  from its old parent gets an explicit `_model` first, so it keeps it.
  Links to the old URL are not updated and no `_redirect_from` is added.
- `delete` removes the record's directory, or only `index.<lang>.md` for a
  translation. The root cannot be deleted (`motabhai::admin::root`).
- `add_attachment` stores a file under its last path component, refusing
  empty names, names starting with `.`, `index.md` and `index.<lang>.md`
  (`motabhai::admin::invalid_attachment`), and models with attachments
  off. An attachment of the same name is replaced without asking.
  `remove_attachment` deletes only files the record lists as attachments.

### The admin UI

- Routes under `/admin/`: the tree (`/admin/`), `edit?key=`, `new?parent=
  &model=`, `slug?title=&_id=` (the ID input with a suggestion, for
  htmx), `move?key=`, `delete?key=`, `attachments?key=` (multipart, up to
  256 MiB), `attachments/delete?key=`, `jump?url=` and `static/<file>`.
  Keys go in queries with `/` and `:` left readable (`admin::query_value`).
  Writes answer `303 See Other`; refused input re-renders the page with
  status 422 and every problem's message and code.
- Every request loads the site afresh, so hand edits show at once. A site
  that does not load shows its report (status 500) instead of any page.
  After a write the handler marks the site dirty, so the next page request
  (the preview, or a scenario) waits for the rebuild rather than racing the
  watcher.
- Edit forms are generated from the model: one widget per type (text,
  textarea, number, checkbox with a hidden `false`, date, a text input for
  date-times, select, checkbox group with a hidden empty value, a textarea
  for `strings`). Placeholders show the default, or the primary language's
  value in a translation. "Page settings" holds the system fields.
- The flow editor: inputs are `<field>.<n>.<name>` plus `_block` and
  `_source`, and a marker input named after the field. The ↑, ↓, ✕ and
  "Add block" buttons send `_action` (`up:content:1`, `add:content` with
  `_add.content`), which re-renders the form from what was sent without
  writing. With htmx they swap `#fields` in place (they also send
  `_action` with `hx-vals`); without JavaScript they are ordinary submit
  buttons. A hidden first submit button makes Enter save, not move a
  block. Ctrl/Cmd+S saves (`admin.js`).
- The preview is an iframe of the record's page under the base path,
  beside the form on wide screens. The served page carries the phase 3
  live reload script, so it reloads after each save's rebuild. Hidden
  records have no preview.
- The edit button is injected into every HTML page served from the output
  directory (not the 404 page), linking to `jump?url=<path below the base
  path>`, and removes itself inside an iframe. `jump` resolves the URL with
  `Database::resolve_url`, then each URL above it, so tag pages and further
  pages lead to their record, and anything else to the root.
- Safety: the admin router is merged only when the server listens on a
  loopback address (the default `127.0.0.1`); otherwise the server says so
  and `/admin/` is the site's 404. Every admin request must have a `Host`
  of `localhost` or a loopback IP (any port) against DNS rebinding. Writes
  are refused (403) when `Sec-Fetch-Site` is anything but `same-origin` or
  `none`, or `Origin` is not `http://<Host>`. There is no CSRF token;
  requests carrying neither header (non-browser clients) are allowed.
- Templates are MiniJinja, `include_str!`ed into one environment. Its
  formatter escapes `& < > " '` only, so URLs keep their `/`.

## Testing

New vocabulary:

- `When the record "/x" is saved with:` (`| field | value |`, one row per
  value as typed), `Then saving succeeds`, `Then saving fails with the
  error "code" on "field"` (`""` for the edit as a whole).
- `Then the file "path" is:` compares a site file, ignoring trailing
  newlines.
- HTTP: `When I post to "url" with:` (`| name | value |`, sent in order
  with this server's `Origin`), `When I post to "url"`, `When I post to
  "url" from the origin "o" with:`, `When I request "url" with the host
  "h"`, `When I upload a file named "n" containing "text" to "url"`.
- Table cells cannot hold `\"`; the cucumber parser rejects the file.

The exit check is the last scenario of `features/admin.feature`: create,
preview, upload, edit with a link to the upload, check the served pages,
delete. It runs over HTTP; no scenario drives a browser, so htmx behaviour
is checked as markup only.

## Checks and hosting

Unchanged. CI is **CircleCI** (`.circleci/config.yml`), running
`scripts/run-checks` on every push; no GitHub Actions. The pre-commit hook
(`scripts/hooks/pre-commit`) runs `scripts/check` in the Podman container.
Enable it once per clone with `git config core.hooksPath scripts/hooks`.

## Known gaps

- **The admin needs a site that loads.** One broken content or model file
  makes every admin page show the report, so it cannot be used to fix the
  file. A lenient loader would fix this.
- **`/admin/` shadows** a record served at `/admin/` when the base path is
  `/`. There is no way to move the admin, and no way to turn it on for a
  non-loopback address.
- **Not run in a browser by the suite**: the block buttons and the ID
  suggestion rely on htmx 2 including the form in `hx-post` from a button
  and the input's value in `hx-get`. Worth a manual check in each browser.
- **Forms:** no Markdown preview or toolbar; date-times are text (no
  picker, since `datetime-local` has no offset); `_model` cannot be
  changed; `checkboxes` are written in the order the form sends them
  (the choices' order in the admin, but not enforced by `edit`).
- **Writes:** comments inside a value that changes are lost (they belong
  to the value); a changed inline array of blocks is rewritten one inline
  table per block on one line; upload replaces an attachment of the same
  name silently; there is no undo, and deleting is immediate after the
  confirmation page.
- **Moves** do not rewrite links to the old URL or add `_redirect_from`.
- **Translations:** a flow field in a translation is all or nothing (its
  blocks replace the primary's), as in phase 5; the form starts empty
  rather than from the primary's blocks.
- **Concurrency:** two tabs saving the same record overwrite each other;
  there is no check that the file is unchanged since the form was opened.
- From phase 5: tag pages are not paginated and their language switcher is
  the parent's; feeds cannot show flow fields; an edit to `index.md`
  rebuilds every language; `pagination.pages` is missing; the sitemap has
  no `lastmod`; slug formats apply to direct children only; flow blocks do
  not nest; `resolve_url` does not resolve further pages, tag pages or
  feeds (the edit button works around it).
- From phase 4: the real Tailwind executable has not been run by the
  suite; no `checksum` key in `[tailwind]`; `url()` in stylesheets is not
  rewritten; no source maps or JS bundling; thumbnails have no AVIF or
  quality options; every asset, attachment and (with Tailwind) content file
  is hashed on each build.
- From phase 3: hand edits to output files are not detected; two builds of
  one output directory at once are not coordinated beyond SQLite's busy
  timeout; no HTTPS or `--open`; nothing has been run on Windows, only
  compiled and linted for it.
- From phase 2: no broken-link check, no heading ids, `prev`/`next` cost
  O(n² log n) per blog, and no time zone database.
