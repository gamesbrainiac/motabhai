# Behaviour specs

All testing in motabhai is behaviour-driven. Each behaviour is a Gherkin
scenario in this directory, and new work starts by writing its scenarios.
The step definitions live in `crates/motabhai/tests/bdd/`, and the runner is
[cucumber-rs](https://github.com/cucumber-rs/cucumber).

```sh
cargo test --test bdd                                  # every feature
cargo test --test bdd -- --name "slug"                 # scenarios by name (a regex)
UPDATE_SNAPSHOTS=1 cargo test --test bdd               # rewrite changed snapshots
```

cucumber-rs's `--input <glob>` does not find files outside the crate
directory, so pick scenarios with `--name` rather than by file.

`cargo test --workspace` runs the specs too, and so does `scripts/check`,
which runs every check (fmt, clippy, tests, docs) in a Linux container with
Podman.

## Layout

| File | Covers |
|---|---|
| `project.feature` | `motabhai.toml` validation (including `[deploy.*]`), project discovery |
| `models.feature` | model files: defaults, field declarations, model errors |
| `field_types.feature` | every field type, choices, defaults |
| `content_files.feature` | front matter, body, system fields, content errors |
| `record_tree.feature` | parents, children, siblings, attachments, hidden inheritance |
| `urls.feature` | URL paths, slugs, `slug_format`, `_redirect_from`, `resolve_url`, duplicate URLs |
| `queries.feature` | children queries: order, filters, visibility, slicing |
| `templates.feature` | template lookup, layouts, escaping, strict undefined, template errors |
| `template_objects.feature` | `this` and `site`: fields, the tree, queries in templates |
| `template_globals.feature` | `config`, `bag()` and its dotted lookups, dates and `dateformat` |
| `links.feature` | `url` and `asseturl`, base paths, encoding |
| `markdown.feature` | Markdown rendering, highlighting, link resolution |
| `build.feature` | what a build writes, output safety, recorded inputs |
| `css.feature` | stylesheets: bundling, partials, browsers, minifying, fingerprinting |
| `tailwind.feature` | `[tailwind]`: finding, downloading and running Tailwind CSS, and when it runs again |
| `images.feature` | image attachments: size, format, EXIF, thumbnails and their rebuilds |
| `flow_blocks.feature` | flow block models, `flow` fields, block templates, block errors |
| `alternatives.feature` | languages in the config, `index.<lang>.md`, fallback, URL prefixes, the language switcher |
| `pagination.feature` | `[pagination]`, `this.pagination`, pages appearing and disappearing |
| `virtual_pages.feature` | tag pages, Atom feeds, `sitemap.xml` and `404.html` |
| `notebooks.feature` | the notebook content format: `formats` in a model, `index.ipynb`, fields in `metadata.motabhai`, validation, translations, notebook records in the tree |
| `created_date.feature` | the `_created` system field: reading it, the admin writing it into new pages, and the Created column of the Pages screen |
| `notebook_rendering.feature` | publishing notebook posts: how cells and outputs are built into pages |
| `notebook_saving.feature` | saving a notebook post from the admin: cells, metadata, what is preserved, how the file is written, creating from a form or an uploaded notebook |
| `admin_notebooks.feature` | the admin over HTTP for notebook posts: the New page form's format choice and upload, the edit page's cells, outputs and stale marks, the cell buttons, the Markdown cell preview, validation, and the notebook mark in lists |
| `notebook_execution.feature` | running notebook cells from the admin: off unless `[notebook] execute = true`, refused off loopback and by the admin's guard, nothing run unasked, what the edit page and the status endpoint say about whether cells can run (the HTTP contract is in the file's header; `@jupyter` rules follow) |
| `editing.feature` | saving records as the admin does: form text to TOML, what is kept, what is refused, translations |
| `admin.feature` | the admin UI over HTTP: the shell and its page tree (branches, filter), the Pages table, forms, flow block editor, create/move/delete, attachments, edit button, preview, the live preview's endpoint (drafts), the writing layout, the draft revision and the restore action, image bases, the search behind the command palette, the media library, databags, safety |
| `dashboard.feature` | the admin's dashboard at `/admin/` (build status, counts, recent and hidden pages), the build status stream, the git changes panel (in a repository, outside one, without git), the deploy panel and deploying from the admin (rsync, GitHub Pages, S3, failures, one at a time, cross-site) |
| `themes.feature` | themes: `theme` in the config, a theme's templates and assets, the site's own files replacing them, rebuilds, the admin's themes page |
| `hooks.feature` | `[hooks]`: commands before and after `build` and `deploy`, not `serve` |
| `incremental.feature` | what a second build redoes, pruning, build state, the 1,000-post exit check |
| `browser/*.feature` | `@browser` scenarios: what the admin's scripts and htmx do, in a headless Chromium (`admin.feature`: saving and flow blocks; `shell.feature`: the tree, filter, theme toggle, toasts, dialogs, drawer; `editor.feature`: the code editor, its toolbar and shortcuts; `preview.feature`: the live preview, its badge and the view toggle; `palette.feature`: the command palette and the single-key shortcuts; `media.feature`: filtering and copying links in the media library; `databags.feature`: the TOML editor, saving, and a refused save marking its line; `dashboard.feature`: the build status indicator and the dashboard following builds, and a deploy's confirmation and streamed output; `live_preview.feature`: Markdown shown formatted in place, the Source toggle; `slash_menu.feature`: the slash menu, the empty-editor hint and typing shortcuts; `writing_layout.feature`: the document-like edit page and its default view; `drafts.feature`: the unsaved indicator and drafts kept in the browser; `notebook.feature`: the notebook cell editor: Markdown, code and raw cells, adding, moving, deleting and switching cells, outputs and the out-of-date mark, drafts; `notebook_run.feature`: running a notebook's cells from the edit page: the Run buttons and shortcuts, outputs arriving under their cell, run states and announcements, Run all, Interrupt, Restart, results held in the form until Save, and drafts leaving them out; `cycle.feature`: the whole admin cycle in one scenario) |
| `cli/*.feature` | the `motabhai` binary, one file per command (`serve.feature` runs the dev server over HTTP; `deploy.feature` deploys to git repositories, rsync and a stand-in S3 server; `build.feature` also builds the docs site) |
| `snapshots/` | expected build output, compared by `matches the snapshot` |

Add a feature file per new area.

## Specs

Requirements live in OpenSpec. What is built is in `openspec/specs/<capability>/spec.md`,
and work in progress is in `openspec/changes/<name>/specs/`. Each requirement
is covered by a `Rule:` in a feature file, with a comment line directly above
the rule that names it as `# spec: <capability>/<requirement name>`:

```gherkin
  # spec: admin-draft-recovery/Unsaved changes are indicated
  Rule: Unsaved changes are indicated
```

A change may list requirements whose scenarios are not written yet, one
`<capability>/<requirement name>` per line, in
`openspec/changes/<name>/.coverage-pending`. That file must be empty before
the change is archived.

`scripts/check-specs` validates the specs with the pinned OpenSpec version and
checks this coverage. It needs Node (`npx`). The pre-commit hook runs it when
`npx` is on the PATH, and CircleCI runs it in the `specs` job.

`scripts/check-vendor` checks the hash and size of the vendored editor bundle
and is part of `scripts/run-checks`.

## Browser scenarios

Behaviour that exists only in the browser (the admin's scripts, htmx
swapping markup in) is checked by scenarios tagged `@browser` in
`features/browser/`, which drive a headless Chromium over the DevTools
protocol (`tests/bdd/steps/browser.rs`) against the server that `When the
server is started in the site` starts. What the server does stays covered
over HTTP in the other features; a browser scenario checks only what the
page does with it.

- **Finding Chromium:** `MOTABHAI_CHROMIUM`, or else `chromium`,
  `chromium-browser`, `google-chrome`, `google-chrome-stable` or `chrome`
  on the PATH. On a Mac, set
  `MOTABHAI_CHROMIUM="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"`.
- **Without one**, the run prints `skipping @browser scenarios: ...` once
  and leaves them out. With `MOTABHAI_REQUIRE_BROWSER=1` they run and fail
  instead. The container of `scripts/check` and CircleCI install Chromium
  and set both variables, so CI never skips them.
- **Leaving them out:** `MOTABHAI_SKIP_BROWSER=1` runs every scenario but
  the `@browser` ones, even with a Chromium and with
  `MOTABHAI_REQUIRE_BROWSER=1`, and prints one line saying so.
- **In shards:** `MOTABHAI_BROWSER_SHARD=i/n` (`0/4`, with `i` from 0 to
  `n - 1`) runs only the `@browser` scenarios in slice `i` of `n`, and no
  others. A scenario's slice is an FNV-1a hash of its feature file (relative
  to `features/`), its name and, for a row of a scenario outline, its line,
  modulo `n`, so it is the same on every machine and whatever the order.
  Every `@browser` scenario is in exactly one slice, and the run prints
  `browser shard i/n: K scenarios` first (`--name` and `--tags` still
  narrow what runs, not that count). An invalid value fails the run.
  Setting both variables is an error. CircleCI sets
  `MOTABHAI_SKIP_BROWSER=1` in the `check` job and runs the browser
  scenarios in four shards, in a `browser` job of their own.
- **Many at once:** every `@browser` scenario in flight has its own
  Chromium, a dozen or more at once, with well over 2,000 processes and
  threads between them and their servers. `scripts/check` raises Podman's
  limit of 2,048 for that (`--pids-limit`); at the limit a run hangs
  rather than fails. `MOTABHAI_BROWSER_SERIAL=1` runs them one at a time
  after the other scenarios instead, so only one is open: CircleCI and `scripts/check` set
  it, the host does not.
- **Vocabulary:** `I open "<path>" in the browser`, `I click "<name>"`
  (a button or link by its text, `aria-label` or `title`), `I type "<text>"
  into "<label>"` (replacing what the input held), `I choose "<option>" in
  "<label>"`, `I type "<text>"` (into what has the focus), `I select all the text of "<label>"`, `I press "Control+S"` (also `Shift`, `Alt`, `Meta`, and keys
  such as `Enter`, `Escape`, `Tab`), `I drag "<text>" onto "<text>"`
  (HTML drag and drop events), `the page shows "<text>"`, `the frame
  "<name or title>" shows "<text>"`, `the input "<label>" holds "<value>"`,
  `the browser is soon at "<path?query>"`, `the page has not reloaded`
  (since it was opened, or since `the browser is soon at` saw it arrive),
  `I reload the page`, `the browser window is made <n> pixels wide` and
  `the page is dark` / `light` (from the page's background), and for code
  editors `the editor "<label>" soon shows|has a toolbar|has no toolbar|is dark`
  and `the page has an editor|has no editor "<label>"`. For frames also
  `the frame "<name>" is visible|is not visible`, `I scroll the frame
  "<name>" down by <n> pixels` and `the frame "<name>" is scrolled down by
  <n> pixels`. For the command palette `the palette soon shows results for
  "<query>"` (the search for what was typed has been answered, so a key
  pressed next acts on the final results). Over HTTP, `the response lists
  "<a>" before "<b>"` checks order, `requesting "<path>" soon gives
  "<text>"` polls for what the server does in the background (a build, a
  deploy), and `I listen for build status events` with `a build status
  event soon says "<text>"` follows `/admin/events`.
  For the notebook cell editor, a cell is named by its 1-based position on
  the page: `I put the cursor in cell <n>`, `I type "<text>" into cell <n>`,
  `I press "<keys>" in cell <n>`, `I click "<name>" on cell <n>` (a button
  of that cell), `there are <n> cells`, `cell <n> is a Markdown|code|raw
  cell`, `cell <n> holds "<text>"` (the form's value) and `cell <n> shows
  "<text>"` (what the editor shows), `cell <n> shows the hint "<text>"`,
  `cell <n> has no toolbar`, `cell <n> is a plain text area`, `cell <n> is
  marked "<text>"`, `the cursor is in cell <n>`, `the focus has left cell
  <n>`, `the text "<text>" in cell <n> is in the keyword colour`, `the first
  line of cell <n> starts with white space`, `the output of cell <n> shows
  "<text>"`, `... is not editable`, `... is marked "<text>"` / `is not
  marked "<text>"` and `... has an image that has loaded`, and `the page
  title is not "<text>"`.
  For running cells, `cell <n> is in the run state "<state>"` (`waiting`,
  `running`, `ok`, `error`, `interrupted`), `cell <n> has not run`, `cell <n>
  is not marked "<text>"`, `the output of cell <n> does not show "<text>"`,
  `the output of cell <n> has an image made in the page` (a loaded `blob:`
  image), `the run status soon says "<text>"` (the run bar's polite status),
  `every Run button is disabled` and `the button "<name>" is disabled|is
  enabled`. For drafts, `the draft of "<key>" does not contain "<text>"`,
  `the draft of "<key>" holds no run results` and `the browser keeps no draft
  of "<key>"`. The ones that check for absence hold for a moment rather than
  poll.
  `soon` versions (`the page soon shows`, `the page soon stops showing`,
  `the frame "<name>" soon shows`) wait for scripts and requests to finish.
- **Clicking is what a person can reach:** `I click` skips elements that
  are `aria-hidden` or not visible, and while a modal `<dialog>` is open it
  looks only inside it.
- **Text is what a person sees:** `shows` reads the page's `innerText`, so
  hidden elements and the values of inputs are not part of it; check inputs
  with `the input ... holds`.

## Jupyter scenarios

Behaviour that is about running cells (`notebook-execution`) is checked
against a real Jupyter by scenarios tagged `@jupyter`, which need `jupyter
server`, `jupyter nbconvert` and an `ipykernel` kernel named `python3`.
Behaviour about Jupyter being absent or going wrong, and about nothing being
started, uses a stand-in and needs no tag (see below).

- **Finding Jupyter:** `MOTABHAI_JUPYTER`, a path to the `jupyter` program,
  or else `jupyter` on the PATH. It counts only when `jupyter server
  --version` says 2.x, `jupyter nbconvert --version` works and `jupyter
  kernelspec list --json` has `python3`.
- **Without one**, the run prints `skipping @jupyter scenarios: ...` once
  and leaves them out. With `MOTABHAI_REQUIRE_JUPYTER=1` they run and fail
  instead, at the step `Given the site uses the test Jupyter` (every
  `@jupyter` scenario starts with it). A scenario tagged both `@browser`
  and `@jupyter` runs only when both are available (or required).
- **The step** `Given the site uses the test Jupyter` sets `jupyter = "<the
  program found>"` and `execute = true` under `[notebook]` in the site's
  `motabhai.toml`, keeping its other settings.
- **On the Mac,** where Jupyter is not installed system-wide, make one under
  `target/` (ignored by git) and point the variable at it:

  ```sh
  uv venv target/jupyter && uv pip install --python target/jupyter/bin/python \
      "jupyter-server>=2,<3" nbconvert ipykernel matplotlib
  export MOTABHAI_JUPYTER=$PWD/target/jupyter/bin/jupyter
  ```
- **The stand-in** `tests/fixtures/fake-jupyter/jupyter` is a shell script.
  `Given the site's Jupyter is a stand-in that <mode>` writes a wrapper into
  the site (`.jupyter-standin/jupyter`) that selects the mode and keeps its
  logs beside it, so scenarios running in parallel share nothing, and points
  `[notebook] jupyter` at the wrapper. The modes are `answers the probes and
  refuses anything else`, `has only the python3 kernel`, `exits with an error
  when started`, `never answers when started` and `has no nbconvert`; the
  script's header says what each does. It logs every call, and separately
  every call that is not a probe (`--version`, `kernelspec list`), which
  `Then Jupyter was not invoked at all` and `Then no Jupyter server or
  kernel was started` check. `jupyter.rs` lists the steps. The script
  refuses to run (status 2) without the wrapper's
  `MOTABHAI_FAKE_JUPYTER_DIR`, so it never leaves logs in the directory it
  happens to be started in.
- **The run key.** Requests that run, interrupt or restart need the key the
  edit page carries (`data-run-key`). The cell steps (`When the cell "..." is
  run in "<key>"`) read it from the record's edit page, as the page does,
  and remember it; a scenario posting to these endpoints itself sends it
  with `I post to "<path>" with the run key` (after `I remember the run key
  of the response` on an edit page, or a cell step).
- **What a browser cannot see** (the Jupyter token and port, for `Then no
  response so far contained the Jupyter token or port`) is learned from the
  process table: the port from the server's command line, the token from
  the private config file its `--config=` names (same user). Never from a
  response.
- **Limits for scenarios:** `MOTABHAI_KERNEL_IDLE_SECS`,
  `MOTABHAI_JUPYTER_IDLE_SECS`, `MOTABHAI_JUPYTER_START_SECS` and
  `MOTABHAI_JUPYTER_MESSAGE_LIMIT` (bytes) shorten what the dev server
  waits for or reads; the steps that set them come before the server
  starts.

## Conventions

- **Describe behaviour, not code.** Write scenarios in terms of sites, files,
  records and URLs. Avoid function names in step text where a plain phrase
  works. A scenario should still read correctly after a refactor.
- **One behaviour per scenario.** When a rule needs many examples (field
  types, URL spellings, invalid slugs), use a `Scenario Outline` with an
  `Examples` table instead of copying scenarios.
- **Group with `Rule:`** when a feature has several distinct rules.
- **Build the site in the scenario.** Start from `Given a new site` and add
  files with `Given the file "<path>":` and a doc string, so everything the
  scenario depends on is visible. Use `Given the fixture site "site"` only
  for behaviour of the shared fixture blog (or `"tailwind"` and
  `"multilingual"` for the phase 4 and 5 exit checks). Fixtures are
  read-only in steps.
- **Records are named by key.** Steps that name a record take its content
  path for the primary language (`"/about"`) and `<lang>:<path>` for
  another (`"de:/about"`), as in `When the record "de:/about" is rendered
  with:`.
- **Render templates in the scenario.** `When the record "/x" is rendered
  with:` and a doc string renders one record with that template (written
  to `templates/scenario.html`), so `Then the result is "..."` checks one
  behaviour without a full build. Use `When the site is built` and `Then the
  built file "..." is:` when the build itself matters.
- **Fingerprinted names.** `{hash}` in a built file's path or in expected
  text stands for the 8 hex digits of a content hash, as in
  `the built file "css/main.{hash}.css" contains ".card"`.
- **No network, no real Tailwind.** Tailwind steps install a shell stand-in
  (see `tests/bdd/steps/tailwind.rs`) in a per-scenario PATH and cache, and
  downloads go to a local server a step starts, or nowhere.
- **Deploys stay on this machine.** GitHub Pages scenarios push to bare
  repositories inside the site (`Given an empty git repository
  "remote.git"`), rsync copies to a directory in it, and S3 deploys go to
  an in-memory stand-in (see `tests/bdd/steps/deploy.rs`) that checks
  each request's access key, scope and payload hash, but not the
  signature (a unit test in `motabhai-deploy` checks that against AWS's
  example). `motabhai` runs with an empty git config, no git identity and
  no AWS variables from your environment. The deploy scenarios need `git`
  and `rsync` installed.
- **Built files and site files are different steps.** "Built file" paths
  are relative to the output directory (`public/` unless the scenario built
  elsewhere); "file" paths are relative to the site root.
- **Snapshots are for whole pages of the fixture sites.** A missing snapshot
  is written and the step fails until it has been reviewed. Prefer `is:` or
  `contains` for everything else.
- **Errors are asserted by code and location**, never by message text, with
  a `| code | location |` table where the location is `path:line:column`
  relative to the site root. `loading fails with these errors:` requires
  exactly the listed errors, in any order.
- **Values in steps are TOML literals**, as in front matter: `"text"`, `42`,
  `true`, `2026-11-29`, `["a", "b"]`.
- **Gherkin gotchas:**
  - Placeholder names in outlines cannot contain spaces (`<base_path>`).
  - A `{string}` argument cannot contain its own quote character. Use
    single quotes (`'url = "x"'`) when the text has double quotes.
  - Table cells unescape `\n`, `\|` and `\\`, so a TOML string with a
    literal `\n` escape is written `"Two\\nlines"` in a cell. Doc strings
    are not unescaped.
  - A doc string cannot contain a `"""` line. Use a `` ``` `` fence for
    content with TOML multi-line strings.
  - `And` and `But` take the keyword of the step before them, so a step
    used in a `Background` after `Given` must be a `given` step. An example
    is `Given the site has been loaded`.
- **Steps stay small and generic.** Before adding a step, check
  `tests/bdd/steps/` for one that already says it. Group new steps by what
  they act on (`site.rs`, `records.rs`, `queries.rs`, `cli.rs`, …).
  `fail_on_skipped` is on, so a step with no definition fails the run.

## Unit tests

The `#[cfg(test)]` modules in `motabhai-core` predate this convention. They
cover private helpers that scenarios cannot reach, such as the front matter
splitter, slug checks and TOML entry ordering. Keep them passing, but put new
behaviour in scenarios. A unit test is acceptable only for a private helper
that no scenario can reach, and even then, check first whether a scenario
would cover it.
