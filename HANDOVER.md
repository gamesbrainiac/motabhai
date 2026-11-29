# Handover: phase 5 done, phase 6 next

Written 2026-11-29 at the end of phase 5. Read `PLAN.md` first. This file
covers what phase 5 added, the decisions it made, and the known gaps. The
decisions of phases 2 to 4 (templates, escaping, links, errors, build
state, queries as dependencies, the dev server, the asset pipeline) all
still hold; they are pinned by scenarios. The phase 4 handover, with its
review of dead code, is in the git history of this file (`439fd7c`).

## State of the repo

```
crates/motabhai-core/src/
  config.rs    [alternatives.*] and [sitemap]; Config::primary/alternative
  model.rs     the flow field type's `blocks`, BlockModel (flowblocks/),
               [pagination], [tags], [feed], children.slug_format
  field.rs     FieldType::Flow, Value::Flow, Block
  record.rs    [[field]] blocks, _redirect_from, _alt, alternative files
               (Kind::Alternative), slugify, SlugFormat::apply
  db.rs        one record tree per language, record keys, redirects,
               page/tag/feed URL helpers
  query.rs     queries take record keys
crates/motabhai-render/src/
  content.rs   FlowObject, BlockObject, PaginationObject, PageLinkObject,
               TagObject, AlternativeObject
  feed.rs      Atom feeds
  lib.rs       render_page, render_tag, render_feed, render_not_found,
               site_url, absolute_url, environment()
crates/motabhai-build/src/lib.rs   PaginatedPage, TagPage, Feed, Redirect,
                                   NotFound and Sitemap artifacts
crates/motabhai-server/src/http.rs serves the site's own 404.html
features/flow_blocks.feature, alternatives.feature, pagination.feature,
  virtual_pages.feature            new
tests/fixtures/multilingual/       new fixture: the exit check
features/snapshots/multilingual/   its expected output
```

No new dependencies. `toml::de::DeTable` (already in `toml` 1.2) gives the
spans inside flow blocks.

Verified at handover on rustc 1.100.1 (macOS): fmt, clippy with
`-D warnings`, 48 core unit tests, 26 features with 556 scenarios and 4,864
steps, docs for the four library crates with `-D warnings`. `scripts/check`
(Linux, rustc 1.100.0, plus clippy for Windows) passed on the same tree.

## Decisions made in phase 5

### Record keys

- With several languages, a content path no longer names one record. A
  record's **key** is its content path in the primary language (`/blog`)
  and `<lang>:<path>` in the others (`de:/blog`). `Database::by_key`,
  `record_key`, `split_key`, `attachment_key` and `split_attachment_key`
  are the helpers. `Database::get(path)` still means the primary language.
- Everything that named a record by path now names it by key: queries
  (`Query::children("de:/blog")`), `Dependency::Record`, template objects,
  build sources and thumbnail specs. On a site with one language every key
  is a plain content path, so nothing a scenario or a build state recorded
  before changed meaning.

### Flow blocks

- Block models are `flowblocks/<id>.toml`: `[block]` (`label`,
  `template`, default `blocks/<id>.html`) and `[fields.*]`. A block has no
  body field (`motabhai::flowblock::body_field`) and no flow fields
  (`motabhai::flowblock::nested_flow`); reserved record names do not apply
  to block fields.
- A `flow` field may set `blocks = [...]` to limit the block models it
  takes. It has no default.
- Front matter writes blocks as an array of tables, `[[content]]` with
  `_block = "text"`, or inline tables. Errors point into the block: the
  `[[content]]` header for a missing `_block` or a missing required field,
  the key or value otherwise. Spans come from a second, spanned parse of
  the front matter with `DeTable`, done only when there are flow fields.
- A block model that fails to load is "broken": blocks using it are not
  validated, as with broken models.
- Templates: a flow field prints as every block rendered with its
  template, concatenated; `field.blocks` (or iterating the field) lists
  them; a block prints as itself rendered. In a block template `this` is
  the block (`_block` and its fields) and `record` the record. Block
  output is written raw by the formatter, since block templates escape
  their own output.
- Block templates render in a fresh environment sharing the page's
  render context, so their dependencies (templates, records) land on the
  page, and errors keep their location in the block template. A block
  template that renders its own record's flow field is stopped after 8
  levels (`motabhai::template::block`).
- Block models are part of the build fingerprint, like models: editing
  one rebuilds everything.

### Alternatives

- `[alternatives.<lang>]` tables declare languages, with `name` (default
  the code) and `url_prefix` (default `/` for the primary language,
  `/<lang>/` otherwise). `project.language` stays the primary language and
  may be listed too, to name it or move it under a prefix. `Config.
  alternatives` always starts with the primary language.
- Every record exists in every language. A record in another language
  reads `index.<lang>.md` if there is one; each field it sets replaces the
  primary's, and the rest fall back to `index.md`. Its body, if not empty,
  replaces the primary's body. It cannot set `_model`
  (`motabhai::content::alternative_model`) and has no required fields of
  its own. `_slug`, `_template`, `_hidden`, `_discoverable` and
  `_redirect_from` may differ per language; `_hidden` and `_discoverable`
  fall back to the primary's own setting, `_redirect_from` does not.
- An `index.<lang>.md` for a language the config does not have, or for the
  primary language, is `motabhai::content::unknown_alternative`. Before
  phase 5 such files were silently set aside; now they are errors.
- `_alt` is a read-only system field, and can be filtered and ordered on.
- Each language's tree is a separate set of records with their own
  parents, children and siblings, so `children`, `prev`, `next` and every
  query stay within one language. `Database::records()` and `len()` count
  every language; `motabhai check` counts records once and says how many
  languages there are.
- **Attachments are copied for every language** that serves the record,
  beside that language's page, so relative links in Markdown work in every
  language. Thumbnails likewise.
- Templates resolve content paths in the page's language: `site.get`,
  `site.query`, `site.root`, `url` on a content path and Markdown links.
  `site.get(path, "de")` reaches another language.
- The language switcher is `this.alternatives`: the record in each
  language it is not hidden in, in config order, each with `alt`, `name`,
  `record`, `url_path` and `is_current`, and `url` links to it.
  `config.alternatives` lists every language.
- A record's hash covers both `index.md` and its `index.<lang>.md`, so an
  edit to the primary rebuilds every language that may fall back to it.

### Pagination

- `[pagination]` on a model (`per_page`, default 10; `url_suffix`, default
  `page`). Page 1 is the record's page; page `n` is
  `<url><url_suffix>/<n>/`. A record with no children still has page 1.
- `this.pagination` exists only for such records (otherwise undefined):
  `page`, `pages`, `per_page`, `total`, `items` (the page's slice of
  `children`, a query) and `prev`/`next` (`page` and `url_path`, `none` at
  the ends; `url` links to them). Relative links on page `n` resolve
  against that page's URL.
- `items` records the sliced query, so a page rebuilds only when its own
  slice changes, but `pages` and `total` record the whole children query,
  so any change to the list rebuilds every page that shows them.
- How many pages to build is decided when the build is planned, from the
  children query, so pages appear and are pruned as children come and go.

### Virtual pages

- **Tag pages:** `[tags]` on a parent model (`field`, default `tags`;
  `template`, default `tag.html`; `url_suffix`, default `tag`). A page per
  distinct value of the field among the children the default `children`
  query lists (so not hidden or undiscoverable ones), at
  `<url><url_suffix>/<slug>/`, where the slug is `slugify(tag)`, or the tag
  itself if that is empty. Tags sort alphabetically, ignoring case. Only
  `strings` and `checkboxes` values count. The tag template's `this` is the
  parent record, and the global `tag` has `name`, `url_path` and `items`
  (children with the tag). `this.tag_pages` lists the parent's tags and
  `record.tag_page("rust")` gives one; `url` links to either.
- **Feeds:** `[feed]` on a parent model (`filename`, default `feed.xml`;
  `title`; `limit`, default 20; `item_title`, `item_body`, `item_date`,
  defaulting to `title`, `body`, `pub_date`). Atom, generated by motabhai,
  not a template. Entries are the children with a truthy `item_date`, in
  the `children` order, up to `limit`. A date is its midnight UTC and a
  date-time without an offset is taken as UTC; with no entries the feed's
  `updated` is 1970-01-01, so a feed never depends on the time of the
  build. Links are absolute, so a model with `[feed]` on a site without
  `project.url` is `motabhai::model::feed_without_url`. Each language gets
  its own feed.
- **Sitemap:** `sitemap.xml` at the root, for a site with `project.url`
  unless `[sitemap] enabled = false`. It lists every served, discoverable
  record in every language, then each one's tag pages, and on a
  multilingual site each URL carries `xhtml:link` alternates. No
  `lastmod`. Its input is `Dependency::Sitemap`, hashed by its own text, so
  it rebuilds only when what it lists changes. The fixture site and the
  Tailwind fixture have URLs, so both now build one.
- **404:** `templates/404.html`, if present, is built to `404.html` with
  the primary root record as `this`. `motabhai serve` answers a missing
  path with that file (status 404) when it exists.

### Slug formats and redirects

- `slug_format` in a parent's `[children]`, such as
  `{pub_date:%Y/%m}/{_id}`: text and fields in braces. A date or
  date-time takes a `strftime` format after `:`, and is ISO 8601 without
  one; text fields are slugified; `_id` is used as it is. Checked when the
  model loads (`motabhai::model::invalid_slug_format`) and when a record
  uses it (`motabhai::content::invalid_slug_format`, for a missing field or
  a result that is not a valid slug). A record's own `_slug` wins. In
  another language the format runs on that language's fields, so
  translated titles give translated slugs.
- `_redirect_from = ["/old/", "/old.html"]` on a record builds, at each
  old URL, an HTML page with a meta refresh and a canonical link to the
  record, since GitHub Pages has no server-side redirects. A path whose last
  segment ends in `.html` or `.htm` is that file; any other gets a
  trailing `/` and an `index.html`. Old URLs take part in the duplicate URL
  check and resolve with `Resolved::Redirect`. A redirect page depends on
  its record and the config, so it follows the record when it moves.

### Other changes

- `bag("menu.main.label")` and `bag("menu", "main", "label")` look into a
  databag; numbers index arrays; a missing key is `none`, not an error.
  The page still depends on the whole databag.
- `Counts` has `redirects`; feeds, tag pages, further pages, the 404 page
  and the sitemap count as pages. The CLI summary names redirects only when
  there are some.
- `flowblocks/` is an input directory: watched by `motabhai serve`, kept
  out of the output directory, and part of the fingerprint.
- New reserved field names: `alternatives`, `pagination`, `tag_pages`.
- `motabhai::model::invalid_url_segment` covers `url_suffix` and
  `feed.filename`; `motabhai::model::invalid_count` covers `per_page` and
  `limit`.

## Testing

New vocabulary:

- Records are named by key in every step: `the record "de:/about" has
  title = "Über uns"`, `When the record "de:/" is rendered with:`.
- `Then the languages are:` (a `| code | name | url_prefix |` table),
  `Then the URL "x" redirects to the record "y"`.

The multilingual exit check is in `features/cli/build.feature`: one
scenario builds it with the CLI and compares 16 outputs with snapshots,
another edits a German post, a tag list and a block model and compares
each incremental build with a clean one.

## Checks and hosting

Unchanged from phase 4. CI is **CircleCI** (`.circleci/config.yml`), which
runs `scripts/run-checks` (fmt, clippy, tests and docs, then clippy for
Windows) on every push; no GitHub Actions are to be added for the
repository. CircleCI repeats the toolchain of `container/Containerfile`, so
when the Rust version changes, change it in `Cargo.toml`, the
Containerfile and the CircleCI config, and bump the `v1` in the cache keys.

The pre-commit hook (`scripts/hooks/pre-commit`) runs `scripts/check`
(the same checks, in the Podman container) and blocks the commit if it
fails. Enable it once per clone with `git config core.hooksPath
scripts/hooks`.

## Known gaps

- **Tag pages** are not paginated, and their language switcher
  (`this.alternatives`) is the parent record's, so it links to the blog in
  each language rather than to the same tag. Two tags that slugify alike
  (`Rust` and `rust`) collide as `motabhai::build::output_conflict`. A
  string field (rather than a list) named as the tag field gives no tags.
- **Feeds** cannot show a flow field as content (entries with one get no
  `<content>`), have no per-entry author, and are Atom only.
- **Alternatives:** an edit to `index.md` rebuilds every language's page,
  even one whose alternative overrides every field it shows. A paginated
  page's language switcher links to page 1 in each language. The 404 page
  is built for the primary language only. Attachments cannot differ per
  language.
- **Pagination:** `pages` and `total` depend on the whole children list;
  the first page cannot be given its own template; no `pagination.pages`
  list of every page for numbered navigation.
- **Sitemap:** no `lastmod`, `changefreq` or `priority`, and further
  pages of paginated records are left out on purpose.
- **Slug formats** apply to direct children only, not to their
  descendants; a format cannot take a field of the parent.
- Flow blocks cannot nest, and a block cannot have attachments of its
  own; an image block names one of its record's attachments.
- `Database::resolve_url` still has no product caller (phase 6's edit
  button is to be the first), and does not resolve further pages, tag
  pages or feeds.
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
