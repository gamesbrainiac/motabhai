<p align="center">
  <img src="docs/images/mascot.svg" width="200" alt="Motabhai, a chubby, smiling big brother in a kurta who waves and holds a letter in front of him">
</p>

# motabhai

A static CMS in the spirit of [Lektor](https://www.getlektor.com/), written
in Rust. It is one binary with a build engine, a dev server and a
browser-based admin UI.

> **Status:** version 0.1.0, the first release, is out; every phase of
> [`PLAN.md`](PLAN.md) is built. Themes and `motabhai new --theme` are
> newer than 0.1.0 (see [`CHANGELOG.md`](CHANGELOG.md)), so they need a
> build from this repository until the next release. Formats may still
> change before 1.0. The documentation is at
> <http://nafiulis.me/motabhai/> (and in [`docs/`](docs/),
> itself a motabhai site).

## What it does today

- **Models and content.** TOML models declare each page's fields. Content
  is Markdown with TOML front matter, one directory per page. Files beside
  a page are its attachments.
- **Templates.** [MiniJinja](https://github.com/mitsuhiko/minijinja)
  (Jinja2 syntax) templates use the globals `this`, `site`, `config` and
  `bag()`. Queries chain, as in
  `this.children.filter(tags__contains="rust").order_by("-pub_date").limit(5)`.
- **Markdown.** Rendering uses pulldown-cmark, with syntax highlighting and
  relative links that resolve to the right URLs. Highlighted code has a
  light and a dark colour for each token and follows the page's
  `color-scheme`, with no stylesheet needed.
- **Base paths.** A site served from a subdirectory such as `/repo/` links
  correctly, because the base path comes from the configured `url`.
- **Incremental builds.** Each output records what it read. The next build
  redoes only outputs whose inputs changed and removes outputs whose source
  is gone, so the output always matches a clean build.
- **Dev server.** `motabhai serve` rebuilds when files change and reloads
  the browser. Build errors appear in the terminal and over the page.
- **Stylesheets.** [Lightning CSS](https://lightningcss.dev) bundles
  `@import`s, adds vendor prefixes and rewrites newer syntax for the
  browsers you name, minifies, and puts a content hash in each stylesheet's
  name. `asseturl` links to the hashed name.
- **Tailwind CSS, if you want it.** A `[tailwind]` table pins a version.
  motabhai finds `tailwindcss` on your PATH or downloads the pinned
  standalone executable once, checks its checksum, and runs it in watch
  mode under `motabhai serve`.
- **Images.** Image attachments expose their size, format and EXIF data,
  and `image.thumbnail(320)` makes a resized copy as part of the build.
- **Flow blocks.** A `flow` field holds an ordered list of typed blocks,
  each with its own model in `flowblocks/` and its own template.
- **Translations.** `[alternatives.de]` adds a language. `index.de.md`
  translates a page field by field, and every language is served under its
  own prefix, with `this.alternatives` for a language switcher.
- **Listings.** Models can paginate their children, build a page per tag,
  write an Atom feed, and give children date-based URLs with
  `slug_format = "{pub_date:%Y/%m}/{_id}"`. Sites with a URL get
  `sitemap.xml`, `templates/404.html` becomes `404.html`, and
  `_redirect_from` keeps old URLs working.
- **Themes.** A theme is a directory of templates and assets in
  `themes/`, and `theme` in `motabhai.toml` names the one in use. The
  site's own templates and assets replace the theme's file by file. New
  sites come with two, `plain` and `engineering-fantasy`, and the admin
  changes between the installed ones.
- **Admin UI.** `motabhai serve` also serves `/admin/`: a dashboard with
  the build status, a tree of every page, forms generated from the models
  with a code editor (Markdown, HTML, TOML) and a live preview that follows
  what you type, a flow block editor, a media library, a databag editor,
  search and a command palette (Ctrl/Cmd+K), drag and drop to move pages,
  and deploying to a configured target. Every served page gets an edit
  button. Saving rewrites only what changed, so comments and formatting in
  the front matter survive. See [the admin docs](docs/content/admin/index.md).
- **Deploying.** `motabhai deploy` builds the site and publishes it to a
  target in `motabhai.toml`: the `gh-pages` branch for GitHub Pages (with
  a `.nojekyll` file, never force-pushed), a directory over rsync, or an
  S3-compatible bucket, uploading only what changed. Every new site comes
  with a GitHub Actions workflow that deploys on each push.
- **Build hooks.** `[hooks]` runs shell commands before and after a build,
  as with a search indexer over the output.
- **Errors.** Every error names its file, line and column and shows the
  source around it, and a build reports all of them at once.

## Compared with Lektor

motabhai borrows Lektor's ideas but not its file formats, so Lektor sites
do not run on it unchanged.

| Feature | Lektor | motabhai |
|---|---|---|
| Distribution | Python package | ✅ One binary for macOS, Linux and Windows; `cargo install`, Homebrew |
| Templates | Jinja2 | ✅ MiniJinja, with Jinja2 syntax |
| Models and content | INI models, `contents.lr` files | ✅ TOML models, Markdown with TOML front matter |
| Attachments and the template query API | ✅ | ✅ |
| Databags | ✅ INI or JSON | ✅ TOML, with dotted lookups |
| Incremental builds | ✅ | ✅ |
| Dev server | ✅ Rebuilds on changes | ✅ Rebuilds, reloads the browser, shows build errors over the page |
| Flow blocks | ✅ | ✅ |
| Alternatives (translations) | ✅ | ✅ Field-by-field fallback to the primary language |
| Pagination | ✅ | ✅ |
| Feeds, sitemap and tag pages | Not built in; the docs show a hand-made sitemap | ✅ Atom feeds, a multilingual sitemap and tag pages, all built in |
| URL formats and redirects | ✅ `_slug` and `slug_format` | ✅ `_slug`, `slug_format` and `_redirect_from` |
| Image thumbnails and EXIF | ✅ | ✅ Fit, crop or stretch; EXIF orientation applied |
| CSS pipeline | Through the webpack plugin | ✅ Lightning CSS built in, fingerprinted names, Tailwind optional |
| Browser admin UI | ✅ | ✅ Dashboard, forms from the models, code editor, live preview, media library, databags, search, deploy from the browser |
| Deploy command | ✅ rsync, FTP, GitHub Pages | ✅ GitHub Pages, rsync and S3-compatible storage |
| Plugins | ✅ Python packages | Build hooks that run shell commands; no plugin API yet |

## Build times

The same generated blog of 1,000 posts, each a few paragraphs of Markdown
with a code block, built by each tool (one run each, on an Apple Silicon
Mac):

| Tool | Clean build | No changes | One post edited |
|---|---|---|---|
| motabhai 0.1.0 | 0.21 s | 0.11 s | 0.12 s |
| [Zola](https://www.getzola.org/) 0.23.6 | 0.16 s | 0.29 s | 0.28 s |
| Lektor 3.3.14 | 1.96 s | 0.68 s | 0.79 s |

Zola is fastest from clean, but it has no incremental builds, so every
build is a full one. motabhai redoes only the pages whose inputs changed.
Lektor's times are without syntax highlighting, which it needs a plugin
for. Run [`scripts/bench`](scripts/bench) to measure on your machine.

## Quickstart

Download a binary from the
[releases](https://github.com/gamesbrainiac/motabhai/releases), or install
with Cargo (Rust 1.100 or later) or Homebrew:

```sh
cargo install motabhai
# or
brew tap gamesbrainiac/motabhai https://github.com/gamesbrainiac/motabhai
brew install motabhai
```

From a clone of this repository, `cargo install --path crates/motabhai`
builds the version you have.

**1. Create a site and start the dev server.**

```sh
motabhai new mysite     # or: --theme engineering-fantasy, or --tailwind
cd mysite
motabhai serve          # http://127.0.0.1:5000/
```

**2. Open <http://127.0.0.1:5000/>.** The starter site has a home page, an
about page, a blog with one post and a projects page with one project.
Every page the dev server serves has an Edit button in the corner.

![The starter site's first blog post, with the Edit button in the bottom right corner](docs/images/quickstart-site.png)

**3. Open the admin at <http://127.0.0.1:5000/admin/>** and choose
**Pages**. It lists every page of the site, with its path and model, beside
the page tree.

![The admin's Pages screen, beside the tree: Welcome, About, Blog with the post Hello, world, and Projects with An example project](docs/images/quickstart-admin-tree.png)

**4. Edit a page.** Click a page in the tree, or the Edit button on the
page itself. A post opens as a document: its title, a "Properties" panel
with its other fields, and its text, shown formatted as you type. "Split"
shows a live preview of the page beside it. Save with the button below or
with Ctrl+S (Cmd+S on a Mac). "New" in the bar at the top, then "New Blog
post", creates a new post, and "Themes" changes the site to the other
theme.

![The edit page for the post Hello, world: a large title, a closed Properties panel, and the text with its code block shown formatted](docs/images/quickstart-admin-edit.png)

Saving writes `content/blog/hello-world/index.md`. You can edit that file,
a template or a stylesheet in your editor instead, and the browser reloads
in the same way.

**5. Build the site.**

```sh
motabhai build          # writes the finished site to public/
```

**6. Deploy it.** Push the site to a GitHub repository and turn on GitHub
Pages for its `gh-pages` branch. The starter's
`.github/workflows/deploy.yml` then runs `motabhai deploy github-pages` on
every push to `main`, or run it yourself.

## Commands

| Command | What it does |
|---|---|
| `motabhai new <dir> [--theme <name> \| --tailwind]` | Creates a site from the starter template, with the shipped themes installed and one in use, or styled with Tailwind CSS |
| `motabhai check` | Loads and validates the project without building it |
| `motabhai build [-o DIR]` | Builds into `public/` or `DIR`, redoing only what changed |
| `motabhai serve [--port N] [--host ADDR] [-o DIR]` | Builds, serves on localhost, rebuilds and reloads on changes, and serves the admin UI at `/admin/` (only on a loopback address) |
| `motabhai deploy [TARGET] [-o DIR]` | Builds, runs the hooks, and publishes to a `[deploy.<target>]` (GitHub Pages, rsync or S3) |
| `motabhai clean [-o DIR]` | Removes the output directory and its build state |

Each command finds the project by searching upward from the current
directory for `motabhai.toml`, or takes `--project <path>`.

## A site on disk

```
mysite/
  motabhai.toml          # name, url, language, theme; [css], [tailwind], [deploy.*] and [hooks]
  models/page.toml       # fields and child settings for each model
  content/
    index.md             # the root page
    blog/
      index.md
      hello-world/
        index.md         # TOML front matter, then the Markdown body
        photo.jpg        # an attachment
  databags/menu.toml     # data any template can read with bag("menu")
  themes/plain/          # the theme in use: one of the installed themes
    templates/layout.html
    assets/css/main.css  # bundled, minified and fingerprinted; other assets are copied as-is
  templates/, assets/    # the site's own files, which replace the theme's
```

A content file looks like this:

```
+++
title = "Hello, world"
pub_date = 2026-11-29
tags = ["meta"]
+++

Markdown body goes here.
```

Build output goes to `public/`. Build state, a cache of what the last
build made from what, goes to `.motabhai/`. Both belong in `.gitignore`, and
the starter adds them.

## Developing motabhai

The workspace has six crates:

| Crate | Responsibility |
|---|---|
| `motabhai-core` | Config, models, field types, content database, queries, writing records back |
| `motabhai-render` | MiniJinja environment, Markdown, template objects and filters |
| `motabhai-build` | Artifacts, incremental builds, build state, stylesheets, Tailwind, thumbnails |
| `motabhai-server` | Dev server, file watching, live reload, the admin UI |
| `motabhai-deploy` | Deploy targets: GitHub Pages, rsync, S3 |
| `motabhai` | The command-line binary, the starter site and the themes it ships with |

All behaviour is specified as Gherkin scenarios in [`features/`](features/)
and run with [cucumber-rs](https://github.com/cucumber-rs/cucumber). New
behaviour starts with a scenario. See
[`features/README.md`](features/README.md) for the conventions.

```sh
cargo test --workspace                    # unit tests and every scenario
cargo test --test bdd -- --name "slug"    # scenarios whose name matches a regex
scripts/check                             # fmt, clippy, tests and docs in a Linux container (Podman)
```

[CircleCI](.circleci/config.yml) runs the same checks on every push. A
pre-commit hook also runs `scripts/check` before every commit. Enable it
once per clone:

```sh
git config core.hooksPath scripts/hooks
```

[`PLAN.md`](PLAN.md) has the roadmap and the design decisions.
[`HANDOVER.md`](HANDOVER.md) describes the current state of the code for
whoever works on it next, and [`RELEASING.md`](RELEASING.md) how to make a
release. `scripts/bench` compares build times with Zola and Lektor.

## Licence

Licensed under the [MIT licence](LICENSE).
