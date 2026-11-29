+++
title = "Introduction"
nav_title = "Introduction"
section = "start"
order = 0
summary = "A static CMS in the spirit of Lektor, written in Rust: a build engine, a dev server and a browser-based admin UI in one binary."
_template = "home.html"
+++

motabhai builds websites from a directory of plain files: TOML models that
describe your pages, Markdown content with TOML front matter, and
[Jinja2-style](https://github.com/mitsuhiko/minijinja) templates. The
result is a folder of static HTML you can host anywhere.

It borrows its ideas from [Lektor](https://www.getlektor.com/) but not its
file formats, so Lektor sites do not run on it unchanged.

## One binary

Everything ships in a single executable. There is no runtime to install, no
`node_modules` and no plugin packages to keep in step:

- `motabhai build` renders the site, redoing only what changed since the
  last build.
- `motabhai serve` runs a dev server that rebuilds on every change, reloads
  the browser and shows build errors over the page.
- The same dev server hosts an **admin UI** at `/admin/`, with edit forms
  generated from your models and a live preview, so pages can be written
  and rearranged in the browser.
- `motabhai deploy` builds the site and publishes it to GitHub Pages, a
  server over rsync, or S3-compatible storage.

## What it does

- **Models and content.** Each page has a model, a TOML file listing its
  fields and their types. Content lives in one directory per page, as an
  `index.md` file. Other files in that directory are the page's
  attachments.
- **Templates and queries.** Templates see the page as `this`, the whole
  site as `site`, the config as `config` and data files through `bag()`.
  Queries chain, as in
  `this.children.filter(tags__contains="rust").order_by("-pub_date").limit(5)`.
- **Markdown** with tables, footnotes, task lists and highlighted code
  that follows light and dark mode.
  Relative links resolve to the right URLs.
- **Base paths.** A site served from a subdirectory, such as a GitHub Pages
  project site at `https://user.github.io/repo/`, links correctly, because
  the base path comes from the configured `url`. This site is one.
- **Incremental builds.** Every output records the inputs it read, so the
  next build redoes only what is affected and removes what is gone. The
  result always matches a clean build.
- **Stylesheets.** [Lightning CSS](https://lightningcss.dev) is built in: it
  bundles `@import`s, adds vendor prefixes, rewrites newer syntax for the
  browsers you name, minifies, and fingerprints the file name.
  [Tailwind CSS](https://tailwindcss.com) is an opt-in.
- **Images.** Image attachments expose their size, format and EXIF data,
  and `thumbnail()` makes resized copies during the build.
- **Flow blocks**, **translations**, **pagination**, **tag pages**, **Atom
  feeds**, a **sitemap**, a **404 page**, date-based URLs and redirects.
- **Themes.** A theme is a directory of templates and assets in
  `themes/`, and `theme` in `motabhai.toml` names the one in use. The
  site's own templates and assets replace the theme's file by file. New
  sites come with two, and the admin changes between them.
- **Build hooks.** Shell commands run before and after a build, such as a
  search indexer over the output.
- **Errors you can act on.** Every error has a code such as
  `motabhai::content::unknown_field`, names its file, line and column, and
  shows the source around it. A build reports all of them at once.

## Build times

The same generated blog of 1,000 posts, each a few paragraphs of Markdown
with a code block, built by each tool (one run each, on an Apple Silicon
Mac):

| Tool | Clean build | No changes | One post edited |
|---|---|---|---|
| motabhai 0.1.0 | 0.21 s | 0.11 s | 0.12 s |
| [Zola](https://www.getzola.org/) 0.23.6 | 0.16 s | 0.29 s | 0.28 s |
| [Lektor](https://www.getlektor.com/) 3.3.14 | 1.96 s | 0.68 s | 0.79 s |

Zola is fastest from clean, but it has no incremental builds, so every
build is a full one. motabhai redoes only the pages whose inputs changed.
Lektor's times are without syntax highlighting, which it needs a plugin
for. `scripts/bench` in the
[repository](https://github.com/gamesbrainiac/motabhai) measures them on
your machine.

## Where to go next

- [Install motabhai](/installation), then follow the
  [quickstart](/quickstart) to make and preview a site.
- [Project layout and configuration](/configuration) describes the files of
  a site, and the guide pages after it go through each part in turn,
  from [models](/models) and [content](/content) to [themes](/themes).
- [Deploying](/deploy) covers publishing, and the
  [command-line reference](/cli) lists every command and option.

> motabhai is young. Version 0.1.0 is its first release, and file formats
> may still change between releases.
