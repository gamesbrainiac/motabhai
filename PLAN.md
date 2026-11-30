# motabhai: implementation plan

A static CMS in the spirit of [Lektor](https://www.getlektor.com/), written in Rust. It ships as a single binary containing the build engine, a dev server and a browser-based admin UI.

"motabhai" is the working name, taken from the project directory.

**Status (2026-11-29):** phases 0 to 7 are done; version 0.1.0 is released. `HANDOVER.md` has the current state and known gaps. 
## Decisions

| Area | Choice | Status |
|---|---|---|
| Templating | MiniJinja (runtime, Jinja2-compatible) | Confirmed |
| Styling pipeline | Lightning CSS built in; Tailwind CSS v4 as an opt-in | Confirmed |
| Hosting target | GitHub Pages first; rsync and S3-compatible storage too | Confirmed |
| Extensibility | Build hooks (`[hooks]`: shell commands before and after a build); no plugin API yet | Confirmed in phase 7 |
| Admin UI | Server-rendered with Axum + MiniJinja + htmx, under `/admin/` of `motabhai serve`. Needs JavaScript (htmx and the admin's own ES modules, with no build step); every write is still a plain form POST. See `PLAN-admin.md` | Confirmed |
| Project format | Lektor-inspired but new: TOML config and models, Markdown content with TOML front matter | Confirmed |
| Lektor compatibility | None, and no importer: there are no existing Lektor sites to migrate | Confirmed |
| Testing | Behaviour-driven: Gherkin features in `features/`, run with cucumber-rs. Every behaviour gets a scenario first. | Confirmed |

The first user is a single developer editing their own content. That is why the admin UI favours simplicity over rich editing, and why it runs only locally with no accounts or permissions.

## What is carried over from Lektor

- **Models**: every page has a model declaring its fields, their types and how its children behave.
- **Content as a file tree**: one directory per record; the directory path is the URL path by default.
- **Attachments**: files that live beside a record and belong to it.
- **Flow blocks**: a field made of an ordered list of typed blocks, each with its own model and template.
- **Databags**: structured data files available to every template.
- **Alternatives**: per-language variants of a record.
- **Query API in templates**: `site.get('/blog').children.filter(...).order_by(...).limit(5)`.
- **Dependency-tracked incremental builds**: only artifacts whose inputs changed are rebuilt.
- **Admin UI**: edit forms generated from the models, with live preview.

## Project layout on disk

```
mysite/
  motabhai.toml            # site config: [project], [css], [tailwind], [alternatives.*], [sitemap], [deploy.*], [hooks]
  models/
    page.toml              # fields, child config, [pagination], [tags], [feed]
    blog-post.toml
  flowblocks/              # flow block models
    image.toml
  content/
    index.md               # the root record
    blog/
      index.md
      first-post/
        index.md
        index.de.md        # alternative: the German page, falling back to index.md
        hero.jpg           # attachment
  templates/
    layout.html
    page.html
    blocks/image.html      # a flow block's template
    404.html               # built to 404.html, if present
  databags/
    menu.toml
  assets/
    css/main.css
  themes/                  # installed themes, each with templates/ and assets/; `theme` in [project] names the one in use
    plain/
  .motabhai/               # build state and Tailwind's working files; not content
  public/                  # the default output directory
```

A content file is TOML front matter followed by a Markdown body. The body maps to the model field marked `body = true`; every other field lives in the front matter.

```
+++
_model = "blog-post"
title = "First post"
pub_date = 2026-11-29
tags = ["rust", "cms"]
+++

Markdown body goes here.
```

## Testing

All testing is behaviour-driven. Each phase's work starts with Gherkin
scenarios in `features/`, and is done when they pass. The step definitions
live in `crates/motabhai/tests/bdd/`. Conventions are in `features/README.md`.
Wherever an exit check below says "tests", read it as "scenarios". Snapshot
comparisons of build output belong inside scenarios too, for example
`Then the file "public/index.html" matches the snapshot "index"`.

## Crate layout

A Cargo workspace, so the engine can be tested and reused without the server.

| Crate | Responsibility |
|---|---|
| `motabhai-core` | Config, models, field types, content database, query API, writing records back (`edit`) |
| `motabhai-render` | MiniJinja environment, Markdown, template globals and filters, the dependencies a render records, image metadata and thumbnail naming |
| `motabhai-build` | Artifacts, dependency hashing, build state, asset pipeline (CSS, Tailwind, thumbnails) |
| `motabhai-server` | Dev server and live reload, and the admin UI |
| `motabhai-deploy` | `motabhai deploy`: GitHub Pages (git plumbing), rsync, S3 (Signature Version 4 by hand) |
| `motabhai` | The CLI binary and the starter site |

Dependencies in use after phase 7, by crate:

- core: `serde`, `toml`, `toml_edit`, `miette`, `thiserror`, `jiff`, `browserslist-rs`
- render: `minijinja`, `pulldown-cmark`, `syntect`, `image`, `kamadak-exif`, `indexmap`, `percent-encoding`, `toml`
- build: `rayon`, `rusqlite`, `blake3`, `lightningcss`, `image`, `sha2`, `ureq`
- server: `axum` (with `multipart`), `tokio`, `tokio-stream`, `notify`, `miette`, `percent-encoding`, `minijinja` (with `serde`), `serde`; htmx 2.0.4 is vendored as a file, not a crate
- deploy: `ureq`, `sha2`, `md-5`, `tempfile`; it runs the `git` and `rsync` executables
- CLI: `clap`, `miette`; for the scenarios only, `cucumber`, `futures`, `tempfile`, `toml`, `image`, `kamadak-exif`, `sha2`, `md-5`

Versions are pinned when each is first added.

## Phases

Each phase ends with something usable, and later phases do not require rewriting earlier ones.

### Phase 0: foundations

Goal: a workspace that builds, tests and reports errors well.

- [x] Set up the Cargo workspace, the five crates, `rustfmt`, `clippy` and CI. (The checks are in `scripts/run-checks`. CircleCI runs them on every push, and a pre-commit hook runs them locally in a Podman container through `scripts/check`.)
- [x] Build the CLI skeleton with `clap`: `build`, `serve`, `new`, `check`, `clean`.
- [x] Load and validate `motabhai.toml`, discovering the project root by walking up from the current directory.
- [x] Establish the error type using `miette`, so every user-facing error shows file, line and a source snippet.
- [x] Create a fixture site under `tests/fixtures/` that later phases extend.

- [x] **Exit check:** `motabhai check` loads the fixture's config and reports a deliberately broken config with a precise location.

### Phase 1: content model and database

Goal: load a project into memory and query it. No HTML yet.

- [x] Parse models: fields, labels, defaults, required flags, child model constraints, ordering, `body` marker.
- [x] Implement the field types: `string`, `text`, `markdown`, `html`, `integer`, `float`, `boolean`, `date`, `datetime`, `url`, `select`, `checkboxes`, `strings`.
- [x] Parse content files, validate them against their model, and collect all errors rather than stopping at the first.
- [x] Implement system fields: `_model`, `_template`, `_slug`, `_hidden`, `_discoverable`, `_id`, `_path`.
- [x] Build the record tree with parent, children, siblings and attachments.
- [x] Resolve URLs in both directions: record to URL path, and URL path to record. (URL to record, `Database::resolve_url`, is what the phase 6 edit button uses.)
- [x] Implement the query API: `get`, `children`, `filter`, `order_by`, `limit`, `offset`, `first`, `count`, `all`, `include_hidden`, `include_undiscoverable`.

- [x] **Exit check:** `motabhai check` validates the whole fixture site, and scenarios cover queries and URL resolution. (The 48 unit tests in `motabhai-core` date from before the move to BDD; they still run, and no more are to be added.)

### Phase 2: rendering and full builds

Goal: `motabhai build` produces a working site.

- [x] Configure the MiniJinja environment with a template loader, auto-escaping and strict undefined handling.
- [x] Expose records to templates as MiniJinja objects, so fields are read lazily and queries chain naturally.
- [x] Add the globals `this`, `site`, `config`, `bag()` and the filters `url`, `asseturl`, `markdown`, `dateformat`. `bag('menu')` returns a whole TOML databag from `databags/`.
- [x] Make `url` and `asseturl` honour a configurable base path, because a GitHub Pages project site is served from `username.github.io/repo/` rather than the domain root.
- [x] Render Markdown with `pulldown-cmark`, with syntax highlighting via `syntect` and correct rewriting of relative links.
- [x] Define the artifact abstraction: each source produces one or more output files.
- [x] Record every input a render touches (records, templates, databags, config) from the start, even though only phase 3 consumes it.
- [x] Copy attachments and `assets/` to the output directory.
- [x] Render pages in parallel with `rayon`.
- [x] Add `motabhai new` to scaffold a starter site.

- [x] **Exit check:** the fixture blog builds to static HTML, and snapshot tests cover the output. `features/cli/build.feature` builds it and compares every page with `features/snapshots/site/`.

Recording dependencies here rather than in phase 3 is the most important sequencing decision in the plan. Retrofitting it means touching every template global.

### Phase 3: dev server and incremental builds

Goal: edit a file and see the browser update almost instantly.

- [x] Persist build state in SQLite: each artifact, its inputs and a content hash for each input. One file per output directory under `.motabhai/`.
- [x] Rebuild only artifacts with a changed input, and prune output for deleted sources.
- [x] Handle query dependencies: a page listing `children` must rebuild when a child is added or removed, not just edited. Queries are recorded as themselves and hashed by their ordered result, so `prev`/`next` and listings rebuild only when what they return changes.
- [x] Serve the output directory with Axum. Pages are not rendered one at a time on demand: a request waits for any pending or running incremental build, then is answered from the output directory.
- [x] Watch the project with `notify`, debounce events and trigger incremental rebuilds.
- [x] Push live reload over server-sent events via a small injected script.
- [x] Show build errors as an overlay in the browser as well as in the terminal.

- [x] **Exit check:** editing one post in a 1,000-page generated fixture rebuilds only the affected pages, and the browser reloads on its own. Covered by `features/incremental.feature` (the post, its two neighbours and the blog index, compared with a clean build) and `features/cli/serve.feature`.

### Phase 4: asset pipeline

Goal: modern CSS and images with no external tools by default, and Tailwind for sites that ask for it.

- [x] Bundle and minify CSS with Lightning CSS: `@import` resolution, nesting, vendor prefixing and browser targets set in `motabhai.toml`.
- [x] Fingerprint assets and resolve the hashed names through `asseturl`.
- [x] Add the opt-in Tailwind integration, enabled by a `[tailwind]` section in `motabhai.toml` that names the input stylesheet and a pinned Tailwind version.
- [x] Locate the Tailwind standalone executable on `PATH`, or download the pinned version into a per-user cache and verify its checksum. This also covers CI runners with no extra workflow steps.
- [x] Run Tailwind once during `build` and in watch mode during `serve`, scanning `templates/` and `content/` so classes typed into content fields still produce CSS.
- [x] Treat the Tailwind output as a single artifact that depends on all templates and content, then pass it through the same fingerprinting as other stylesheets.
- [x] Add a `--tailwind` flag to `motabhai new` that scaffolds the starter site with Tailwind enabled.
- [x] Add image attachment support: dimensions and format exposed to templates, plus a `thumbnail(width, height, mode)` method.
- [x] Generate thumbnails as build artifacts, so they are cached and tracked like pages.
- [x] Read EXIF data for image attachments.

- [x] **Exit check:** the fixture site ships one minified, fingerprinted stylesheet and responsive images, all rebuilt incrementally, and a second fixture builds the same way with Tailwind enabled. Covered by `features/cli/build.feature` (the fixture blog, its incremental rebuilds, and `tests/fixtures/tailwind/`), with `css.feature`, `images.feature` and `tailwind.feature` for the details. Tailwind is exercised with a stand-in executable; the real one has not been run by the test suite.

### Phase 5: rich content features

Goal: reach feature parity with Lektor's content model.

- [x] Add flow blocks: block models, the `flow` field type, a template per block and nested front matter syntax. (Block models are `flowblocks/<id>.toml`; blocks are `[[field]]` tables with `_block`.)
- [x] Add dotted-path lookup to databags, such as `bag('menu.main')`. (Databags themselves have worked since phase 2.)
- [x] Add alternatives: `index.<lang>.md` files, fallback to the primary language, per-language URL prefixes and a language switcher helper (`this.alternatives`).
- [x] Add pagination configured on the model, with a `pagination` object in templates.
- [x] Add virtual sources, which are pages with no content file: tag pages, Atom feed, sitemap and a 404 page.
- [x] Add redirects and slug patterns set on the model, including date-based ones. (Slug patterns are `slug_format` in the parent's `[children]`; redirects are a record's `_redirect_from`, built as HTML pages since GitHub Pages has no server-side redirects.)

- [x] **Exit check:** a multilingual fixture site with flow blocks, tag pages and a feed builds correctly and incrementally. Covered by `features/cli/build.feature` (`tests/fixtures/multilingual/`, compared with `features/snapshots/multilingual/` and rebuilt after edits), with `flow_blocks.feature`, `alternatives.feature`, `pagination.feature` and `virtual_pages.feature` for the details.

### Phase 6: admin UI

Goal: manage content in the browser instead of editing files by hand.

- [x] Add the admin routes under `/admin`, served only by `motabhai serve` and bound to localhost by default. (The admin is off when the server listens on a non-loopback address, answers only `Host` names of this machine, and refuses writes a browser marks as cross-site.)
- [x] Build a tree browser for navigating records.
- [x] Generate edit forms from models, with one widget per field type.
- [x] Write changes back to content files while preserving field order and formatting where possible. (`motabhai_core::edit`; `features/editing.feature` holds the round-trip scenarios.)
- [x] Support creating, moving, renaming and deleting records, with slug suggestions.
- [x] Support attachment upload and deletion.
- [x] Add a flow block editor: add, remove and reorder blocks.
- [x] Add a side-by-side preview that reuses the phase 3 live reload.
- [x] Add an edit button on served pages that jumps to that page's admin form.
- [x] Embed all admin templates and static files in the binary.

- [x] **Exit check:** a full create, edit, upload, preview and delete cycle works in the browser with no manual file editing. Covered over HTTP by the last scenario of `features/admin.feature`, with the rest of that file and `editing.feature` for the details; `features/browser/cycle.feature` walks the same cycle in a browser (palette, editor, preview, upload, drag, deploy, delete). The admin plan's phase 0 added `@browser` scenarios (`features/browser/`) that drive headless Chromium, and they check Ctrl+S and a block button updating the form in place; the ID suggestion is still checked as markup only.

Front matter round-tripping is the main risk in this phase. Use `toml_edit` rather than `toml` for writes, so comments and ordering survive.

### Phase 7: deploy, extensibility and release

Goal: a tool other people can adopt.

- [x] Add `motabhai deploy` with named targets, starting with GitHub Pages: push the output to the `gh-pages` branch and include a `.nojekyll` file so GitHub does not skip paths that start with an underscore. (Targets are `[deploy.<name>]`; the output is committed on top of the branch with git plumbing, never force-pushed.)
- [x] Provide a GitHub Actions workflow template that builds and deploys on push, generated by `motabhai new`.
- [x] Add rsync and S3-compatible storage as further deploy targets.
- [x] Decide the plugin mechanism. The options are WASM plugins, an embedded scripting language, or build hooks that run external commands. Hooks are the cheapest starting point. (Decided: hooks, `[hooks]` with `before_build` and `after_build`. A plugin API waits until the internals settle.)
- [x] Write the documentation site, built with motabhai itself. (`docs/`; `features/cli/build.feature` builds it.)
- [x] Publish release binaries for macOS, Linux and Windows, plus `cargo install` and a Homebrew formula. (CircleCI's `release` workflow, `scripts/package`, `scripts/homebrew-formula`, `RELEASING.md`. 0.1.0 went out through it, except the `motabhai` crate, which crates.io's limit on new crates held back; it was published by hand.)
- [x] Benchmark against Zola and Lektor on a large generated site. (`scripts/bench`: the same blog of 1,000 posts for all three, one run each on an Apple Silicon Mac, 2026-11-29. motabhai 0.1.0: 0.21 s clean, 0.11 s unchanged, 0.12 s after one edit. Zola 0.23.6: 0.16 s, 0.29 s, 0.28 s; it rebuilds everything each time. Lektor 3.3.14: 1.96 s, 0.68 s, 0.79 s, without syntax highlighting, which it needs a plugin for. Zola is faster from clean; motabhai is faster on every rebuild after that.)

- [x] **Exit check:** version 0.1.0 is published and the documentation site is deployed by the tool. (Released 2026-11-29: binaries on GitHub, six crates on crates.io, `Formula/motabhai.rb`. The docs were deployed with the released binary to `gh-pages`, served at <http://nafiulis.me/motabhai/>.)

## Risks

- **Dependency tracking for queries** is the hardest correctness problem. A missed dependency produces stale pages that only a clean build fixes. `features/incremental.feature` compares incremental builds against clean ones; every phase that adds a kind of input must add its own such scenarios, as phase 5 did for flow blocks, alternatives, pagination and virtual pages.
- **Admin writes clobbering hand edits** would destroy trust in the tool. Phase 6 needs round-trip tests on real content files.
- **Scope**: phases 0 to 3 give a usable Zola-like generator. Phases 5 and 6 are what make it a CMS, and each is as large as the first four combined. Phase 6's flow block editor and alternatives support need `toml_edit` to write `[[field]]` tables and `index.<lang>.md` files back without disturbing them.
- **Tailwind is an external executable.** The download, version pinning and checksum handling are the only part of the build that depends on the network, so a build with Tailwind enabled must fail clearly when the executable is unavailable offline.
- **Plugins** are deliberately late. Committing to a plugin API before the internals settle would freeze them.
