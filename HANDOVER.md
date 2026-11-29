# Handover: admin plan phase 1 done

Written 2026-11-29 at the end of phase 1 of `PLAN-admin.md` (app shell and
redesign), on the branch `admin-shell`.
Phase 1's boxes are ticked and its "Decisions" note in `PLAN-admin.md` is
the detailed record; this is the short version for whoever starts phases
2, 4, 5, 6 or 8 (all of which can now start, in parallel worktrees).

## What phase 1 changed

```
crates/motabhai-server/src/admin/
  tree.rs              new area: /admin/ (Pages, moved from pages.rs),
                       /admin/tree/children, /admin/tree/filter
  respond.rs           not_found/problem_page take the site (+ db) to draw the shell; fragment()
  view/shell.rs        new: the shell context, the sidebar tree, branch pages, the filter
  view/tree.rs         the Pages screen as table rows with a depth
  templates/layout.html   the shell: sidebar, top bar, toasts region, confirm dialog
  templates/sidebar.html  the tree-row macro, used by the sidebar and both fragments
  templates/icons.html    icon(name): inline SVG icons
  templates/tree_children.html, tree_filter.html   the fragments
  static/theme-init.js    blocking script in <head>: applies the stored scheme
  static/js/              new: storage, theme, toast, tree, drawer, panels; confirm rewritten
  static/css/             rewritten: 00-tokens 10-base 15-controls 20-shell 25-tree
                          30-page 40-forms 50-attachments 60-new 70-pages 80-messages 90-themes
crates/motabhai/tests/bdd/steps/browser.rs   reload, window width, dark/light, modal-aware click
features/admin.feature            new rule "Every admin page sits in one shell..." (30 scenarios)
features/browser/shell.feature    new: 8 @browser scenarios
```

No new dependencies.

## How to do the common things now

- **A new screen** (Media, Databags, Dashboard): add a `Section` variant
  in `view/shell.rs`, a nav link in `layout.html` where the comment says,
  and put `shell => shell(site, Some(db), Section::X, None)` in the
  screen's context. Give the template a `{% block crumbs %}` (a
  `<nav class="crumbs">`) and, if it has actions, `{% block actions %}`
  with `.button` links; the main block starts with
  `<div class="page-head"><h1>…</h1><p class="meta">…</p></div>`.
- **Styles:** use the tokens and the controls in `15-controls.css`
  (`button`/`.button` + `primary` `danger` `ghost` `small`, `.card`,
  `.tag`, `.count`, `.form-actions`, `.problem`, `.dialog`, `.toast`)
  rather than new one-off colours. Any new colour needs a dark value in
  both dark blocks of `00-tokens.css` and a contrast check.
- **Messages from scripts:** `import { toast, reason } from "./toast.js"`;
  `toast(text, "error")` for refusals, `reason(html, status)` to read an
  admin error page. Confirmations: `import { ask } from "./confirm.js"`,
  or `data-confirm` on a `type="button"` inside the form.
- **Phase 4 (palette):** the sidebar filter is `[data-tree-filter]`
  (its `/` shortcut belongs to phase 4); Escape inside it clears it and
  calls `preventDefault`, which the drawer respects.
- **Phase 5 (drag and drop):** sidebar rows are `li.node[data-key=<path>]`
  with `.row > a.label`; the Pages table rows are plain `<tr>`s with
  `--depth`. After a move, the sidebar's remembered state is keyed by path,
  so a moved branch simply starts closed.

## Checks at handover

On the host (macOS, Google Chrome through `MOTABHAI_CHROMIUM`,
`MOTABHAI_REQUIRE_BROWSER=1`): `cargo fmt`, `cargo clippy --workspace
--all-targets -D warnings`, and `cargo test --workspace --locked` passed
with 829 of 829 scenarios (the 791 before this phase, two of them reworded
as listed in the Decisions note, plus 38 new) and the unit tests (48 core,
2 deploy). The `@browser` set alone was run three times in a row without a
failure.

`scripts/check` then passed in full in the Podman container (Debian's
`chromium`, so the `@browser` scenarios ran, not skipped): fmt, clippy
with `-D warnings` for Linux and Windows, the unit tests, `cargo doc`, and
829 of 829 scenarios. The branch is pushed for CircleCI.

## Pitfalls met in this phase

- **A directory without `index.md` is still a record**, so removing only
  the file does not make a page "not found"; the refusal-toast scenario
  removes the directory.
- **The headless Chrome follows the Mac's dark mode**, so a browser
  scenario that checks the scheme must choose one first.
- **Timers vs. parallel load:** the suite runs many Chromes at once, and a
  page's `load` waits for its preview frame, which waits for the rebuild a
  save started. Anything timed in the page (toasts) should count from
  `load`, and waiting steps should be preferred over fixed expectations.
- **Specificity:** `input[type="search"]` in the controls beats a bare
  class; scope component rules (`.tree-box .tree-filter`).
- `the page shows` reads `innerText`, which includes the off-screen
  `default-submit` button's "Save"; it is harmless, but do not assert that
  "Save" is absent.

## Left for later phases

- The Pages table is not lazy; phase 5 adds bulk actions there.
- The record delete is still its own page (with counts), not a dialog;
  phase 5's bulk delete may want a shared dialog that shows counts.
- The ID suggestion of the new record form still has no `@browser`
  scenario (noted after phase 0).
- Merge `admin-shell` into `main` before the dependent phases start. The
  maintainer has looked at the new admin in a browser and approved it.

---

# Handover: admin plan phase 0 done

Written 2026-11-29 at the end of phase 0 of `PLAN-admin.md` (foundations),
on the branch `admin-foundations`. The project as a whole is still as
described in "Phase 7 done" below. For the admin work, read
`PLAN-admin.md` first: phase 0's boxes are ticked and its "Decisions" note
is the detailed record; this section is the short version for whoever
starts phase 1.

## What phase 0 changed

```
crates/motabhai-server/build.rs           new: embeds static/ and templates/ as tables
crates/motabhai-server/src/admin/
  mod.rs          only the module list, shared URL helpers and router()
  guard.rs        Host and same-origin checks (unchanged logic)
  respond.rs      page(), see_other(), not_found(), load(), open(), REFUSED
  pages.rs        tree, edit, new, slug, move, delete, jump
  attachments.rs  upload and delete
  themes.rs       the themes page
  assets.rs       static files: table lookup, versioned URLs, caching
  view/           mod.rs (template env, shared helpers), tree, pages, fields, themes
  static/admin.js         the entry ES module
  static/js/              one module per feature (features, shortcuts, confirm, submit-on-change)
  static/css/NN-area.css  joined in name order into admin.css by build.rs
  static/vendor/VENDOR.md versions and SHA-256 of vendored files (htmx so far)
crates/motabhai/tests/bdd/steps/browser.rs  new: headless Chromium steps
features/browser/admin.feature              new: the two @browser scenarios
container/Containerfile, .circleci/config.yml   Chromium, MOTABHAI_CHROMIUM, MOTABHAI_REQUIRE_BROWSER
```

New dev-dependencies of `motabhai`: `headless_chrome` 1.0.22 and
`serde_json` 1.0.154 (already in the lock file through other crates).
The workspace `Cargo.toml` turns off debug info for `headless_chrome`;
see "Pitfalls".

## How to do the common things now

- **A new screen:** an area module in `admin/` with `routes()`, merged in
  `admin/mod.rs`; its context builder in `admin/view/`; its template in
  `templates/` (picked up by `build.rs`, no list to edit). Link static
  files with `{{ static }}/<path>` in templates.
- **A new script:** `static/js/<feature>.js`, imported from `admin.js`.
  Use `feature("[data-x]", (el) => ...)` from `js/features.js` so it
  re-attaches after htmx swaps. Shortcuts on a button: `data-shortcut="mod+k"`.
- **New styles:** `static/css/NN-area.css`; the number orders the cascade.
- **A vendored library:** `static/vendor/`, with a row in `VENDOR.md`.
- **A browser scenario:** tag it `@browser`, put it in `features/browser/`,
  start the server with the usual step, then `I open "..." in the browser`.
  The vocabulary is in `features/README.md` ("Browser scenarios"). Name
  things by visible text or label, not selectors.

## Running the browser scenarios

Google Chrome is installed on the maintainer's Mac but is not on the PATH,
so a plain `cargo test --test bdd` there still skips the `@browser`
scenarios with one line. To run them on the host:

```sh
export MOTABHAI_CHROMIUM="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
MOTABHAI_REQUIRE_BROWSER=1 cargo test --test bdd -- --tags @browser   # only the browser ones
MOTABHAI_REQUIRE_BROWSER=1 cargo test --workspace                     # everything
```

`--tags @browser` is cucumber-rs's tag filter and is the quickest loop when
working on a browser scenario. Set `MOTABHAI_REQUIRE_BROWSER=1` whenever
you mean to run them, so a wrong path fails loudly instead of skipping.
They always run in `scripts/check` (Debian's `chromium`) and on CircleCI.
Both setups pass, so a scenario that passes on one and not the other is
a real difference between Chrome on macOS and Chromium on Linux, not a
quirk of the harness.

## Pitfalls

- **Memory.** `headless_chrome` is mostly generated DevTools protocol code;
  with debug info its rustc took about 2 GB, and the first container run
  was killed (SIGKILL) compiling it alongside other crates in the 3.7 GB
  Podman VM. `[profile.dev.package.headless_chrome] debug = false` (and
  the same for `test`) in the workspace `Cargo.toml` is the fix. If CI's
  4 GB medium machine still runs out, lower `CARGO_BUILD_JOBS` in the
  check job before reaching for a bigger `resource_class`.
- **Synthetic drags.** `I drag ... onto` dispatches HTML5 drag events from
  script; native drags do not start from CDP mouse events in headless
  Chromium. Phase 5's drag and drop must use `dragstart`/`dragover`/`drop`.
- **innerText.** `the page shows` does not see input values or closed
  `<details>`; use `the input ... holds`.
- **Static URLs.** Never hard-code `/admin/static/...` in templates; use
  `{{ static }}` so the file is cached for good under the versioned URL.

## Checks at handover

`scripts/check` passed in full in the Podman container (rustc 1.100.0,
Debian trixie with its `chromium`): fmt, clippy with `-D warnings` for
Linux and Windows, the unit tests (48 core, 2 deploy), `cargo doc`, and 32
features with 790 scenarios. That is the 781 existing scenarios, unchanged,
plus 7 new HTTP ones for the static files and the 2 `@browser` ones, which
ran rather than being skipped.

Then again on the host (macOS, Google Chrome through `MOTABHAI_CHROMIUM`,
`MOTABHAI_REQUIRE_BROWSER=1`): `cargo test --workspace --locked` passed,
with 790 of 790 scenarios and the unit tests, so the browser scenarios run
alongside the rest of the suite without trouble. Nothing needed fixing.

CircleCI has not run this branch yet: it is not pushed, and nothing is
committed.

## Review of phase 0

After the merge, `c4a4e61` was reviewed at high effort as `PLAN-admin.md`
advises. Fixed on the branch `admin-review-fixes`:

- **`--name` and `--tags` broke the browser skip.** cucumber applies
  either CLI filter *instead of* a custom filter, so without Chromium,
  `cargo test --test bdd -- --name x` ran the `@browser` scenarios and
  failed. `main.rs` now takes both filters out of the parsed options and
  applies them together with the browser check. (cucumber itself refuses
  `--tags` together with `--name`; that is not ours.)
- **Templates:** `build.rs` embeds only `.html` files from `templates/`,
  so a stray `edit.html.orig` cannot poison the template environment.
- **Shortcuts:** `js/shortcuts.js` ignores repeated keydowns and IME
  composition, so holding Ctrl/Cmd+S sends the form once.
- **Static files:** every answer carries `ETag: "<version>"` and a
  matching `If-None-Match` gets a `304` (new scenario in `admin.feature`).
  Extensions are lower-cased before looking up the content type.
- **The version hash** prefixes each name and content with its length.
- **The flow block browser scenario** now looks for "Attribution" (a field
  label), checks it is absent before the click, and so cannot pass by
  accident on a short substring like "By".

Considered and left as they are:

- **`MOTABHAI_CHROMIUM` is not checked for existence.** On purpose: a path
  someone set and got wrong should fail loudly, not quietly skip.
- **`data-confirm` fails open** if the module graph does not load, where
  the old inline `confirm()` did not. Phase 1 replaces these confirmations
  with a `<dialog>`; make sure that version cannot delete without one.
- **`features.js` rescans the whole document on every htmx swap.** Cheap
  with four features; switch to `htmx.onLoad(el => attachWithin(el))` if
  later phases add many.

## Left for phase 1 and later

- The ID suggestion of the new record form (htmx) is still checked only as
  markup; a `@browser` scenario for it would be cheap now.
- `PLAN-admin.md` was untracked when phase 0 started; commit it with this
  branch.
- Have an Opus-like or Fable-like model review phase 0's diff before
  merging, as `PLAN-admin.md` advises.

---

# Handover: phase 7 done, 0.1.0 released

Written 2026-11-29 at the end of phase 7. Read `PLAN.md` first. The
decisions of phases 2 to 6 still hold and are pinned by scenarios; the
phase 6 handover (writing records back, the admin UI) is in the git history
of this file (`a811c70`), and phase 5's in `efca259`.

**Since this was written** (2026-11-29, after 0.1.0; see "Unreleased" in
`CHANGELOG.md`): themes (`themes/`, `theme` in `[project]`,
`crates/motabhai/themes/` with `plain` and `engineering-fantasy`,
`motabhai new --theme`, the admin's "Themes" and "New" pages,
`features/themes.feature`), and a projects page and tag pages in the
starter, whose templates and stylesheet moved into the plain theme. The
suite is now 31 features with 780 scenarios; the unit tests are unchanged.

## State of the repo

```
crates/motabhai-core/src/
  config.rs    [deploy.<name>] (DeployTarget, DeployKind) and [hooks]
  error.rs     deploy and hook errors
  media.rs     new: content types, shared by the server and S3 deploys
crates/motabhai-build/src/hooks.rs   new: running one hook
crates/motabhai-deploy/              new crate: lib.rs, git.rs, rsync.rs, s3.rs
crates/motabhai/src/main.rs          `deploy`; hooks around `build`
crates/motabhai/starter/github/workflows/deploy.yml   new
crates/motabhai/README.md            for crates.io
docs/                                the documentation site, a motabhai project
features/cli/deploy.feature, features/hooks.feature   new
scripts/package, homebrew-formula, bench               new
CHANGELOG.md, RELEASING.md                              new
```

The version is 0.1.0, and every crate has crates.io metadata and is
publishable. New dependencies: `md-5` 0.11.0 (deploy, and the scenarios),
`tempfile` 3.27.0 (deploy). The container and CircleCI install `git` and
`rsync` for the deploy scenarios.

Verified at handover on rustc 1.100.1 (macOS): fmt, clippy with
`-D warnings`, the unit tests (48 core, 2 deploy), 30 features with 733
scenarios, and `cargo package --workspace` building each crate from its
tarball.

## Decisions made in phase 7

### Deploy targets

- `[deploy.<name>]` tables, kept in file order, each with a `type` of
  `github-pages`, `rsync` or `s3`. Each type takes only its own keys
  (`motabhai::config::invalid_deploy_key` otherwise); `rsync` needs
  `target` and `s3` needs `bucket` (`missing_deploy_key`, at the table
  name); bad values are `invalid_deploy_value`.
- `motabhai deploy [NAME]` picks the only target when no name is given
  (`motabhai::deploy::no_target` otherwise), refuses unknown names before
  building (`unknown_target`), checks S3 credentials before building
  (`credentials`), then builds with hooks and deploys. Failures are
  `motabhai::deploy::failed` with what git, rsync or S3 said, or
  `missing_tool` when `git` or `rsync` is not on the PATH. It prints
  `deployed to <name>: <what happened>`.

### GitHub Pages

- Plumbing only (`git add` into a private index with `--work-tree` set to
  the output, `hash-object`, `update-index`, `write-tree`, `commit-tree`,
  `push <commit>:refs/heads/<branch>`), so the project's working tree,
  index and branches are untouched. Inside a repository it writes objects
  there (so `remote = "origin"` and its credentials work, including those
  `actions/checkout` stores); elsewhere it uses a temporary bare
  repository and `remote` must be a URL or path. Relative paths are made
  absolute against the project root.
- The new commit's parent is the remote branch's tip (fetched), so
  history is kept and a branch that moved is never overwritten. The
  output is added with `--force` (the project's `.gitignore` ignores
  `public/`). `.nojekyll` is always added; `CNAME` with `cname`. An
  unchanged tree pushes nothing. `core.autocrlf` is off for these
  commands.
- With no `user.name` or `user.email` configured (as on CI), commits are
  by `motabhai <motabhai@localhost>`. The message is `Deploy <site name>`,
  plus `Built from <short sha>.` when the project's repository has a HEAD.

### rsync and S3

- rsync runs `rsync -rltz [--delete] <args> <output>/ <target>` in the
  project root.
- S3: `ListObjectsV2` (paginated) under the prefix, `PutObject` when the
  MD5 differs from the ETag (with a `Content-Type` from `media.rs`),
  `DeleteObject` for the rest when `delete` is on. Signature Version 4 and
  HMAC-SHA256 are written by hand (`s3.rs`), checked by unit tests against
  AWS's GET Object example and RFC 4231. Virtual-hosted URLs for AWS
  (path style for names with dots), path style with `endpoint`.
  Credentials: `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`,
  `AWS_SESSION_TOKEN`.

### Hooks (the extension mechanism)

- `[hooks]` `before_build` and `after_build`, lists of strings, run by
  `motabhai build` and `motabhai deploy` (in the CLI, not in
  `motabhai_build::build`), never by `serve`, to avoid rebuild loops.
  Through `sh -c` (`cmd /C` on Windows) in the project root, with
  `MOTABHAI_ROOT` and `MOTABHAI_OUTPUT`; output goes straight through.
  Non-zero exit: `motabhai::hook::failed`, and the rest do not run.

### New sites and releases

- `motabhai new` adds `[deploy.github-pages]` and
  `.github/workflows/deploy.yml` (stored as `starter/github/`), which
  downloads `motabhai-x86_64-unknown-linux-musl.tar.gz` of this version
  from GitHub releases and runs `motabhai deploy github-pages`.
- Release archives are `motabhai-<target>.tar.gz` (`.zip` for Windows)
  holding just the executable. Linux builds are static musl builds.
- The Homebrew tap is this repository (`Formula/motabhai.rb`, committed
  after each release), so it needs
  `brew tap gamesbrainiac/motabhai https://github.com/gamesbrainiac/motabhai`.

## Testing

New vocabulary: `Given an empty git repository "r.git"`, `Given the site is
a git repository whose remote "origin" is "r.git"`, `the branch "b" of
"r.git" has the files:` / `has N commits`, `the file "f" on the branch "b"
of "r.git" contains "…"`, `there is no branch "b" in "r.git"`, `someone
else pushes the file "f" to the branch "b" of "r.git"`, `rsync is not on
the PATH`, the S3 steps (`a local S3 server with the bucket "b"`, `the
deploy target "t" uses the bucket "b" on the local S3 server [with:]`,
`the S3 credentials are set / not set / wrong`, `the bucket "b" has the
objects:`), `Given a copy of the documentation site`, `the file "f"
contains this motabhai's version`.

## Checks and hosting

CI is CircleCI: the `check` workflow on every push, and the `release`
workflow on `v*` tags (see `RELEASING.md`). No GitHub Actions in this
repository; the workflow in the starter is for users' sites. The
pre-commit hook runs `scripts/check` in the Podman container.

## Known gaps

- **The 0.1.0 release** (2026-11-29) went through the `release`
  workflow, except the `motabhai` crate: crates.io's limit on new crates
  stopped it after the five library crates, and it was published by hand
  from the tagged commit. `publish` can now be rerun after a partial
  failure. The Homebrew formula and the starter's GitHub Actions workflow
  have not been tried by anyone yet, and binaries are not code-signed.
- **The docs** are served at <http://nafiulis.me/motabhai/>, the custom
  domain of the owner's user site, which GitHub applies to project sites
  too. HTTPS does not work on that domain at the moment, so `url` uses
  `http://`; switch it to `https://` once it does. The crates' 0.1.0
  pages still link to the old github.io address.
- **Benchmark:** one run each of 1,000 posts (numbers in `PLAN.md`); Zola
  builds faster from clean, motabhai rebuilds faster. `scripts/bench`
  needs Zola 0.23 or later (the highlighting setting changed then).
- **Deploy:** no `--dry-run`; S3 uploads are sequential, have no
  `Cache-Control`, and compare by MD5, so multipart objects are uploaded
  once more; `delete` removes everything under the prefix the output lacks;
  no FTP target; GitHub Pages fetches the whole branch history and leaves
  `FETCH_HEAD` pointing at it; credentials only from the environment, not
  `~/.aws`.
- **Hooks** are shell strings; there is no plugin API, and `serve` never
  runs them.
- **Docs highlighting:** syntect's default set has no TOML or Jinja
  grammar, so those code blocks are plain.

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
