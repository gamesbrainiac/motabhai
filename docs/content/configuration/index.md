+++
title = "Project layout and motabhai.toml"
nav_title = "Project layout and config"
section = "guide"
order = 30
summary = "The directories of a motabhai project, and every table and key of its config file."
+++

## A project on disk

A project is a directory with a `motabhai.toml` file in it. Everything
else is optional, though a site needs at least a root page and a model for
it.

```
mysite/
  motabhai.toml          # the site config: this page
  models/                # one TOML file per page model
    page.toml
    blog-post.toml
  flowblocks/            # one TOML file per flow block model
    image.toml
  content/               # one directory per page
    index.md             # the root page
    blog/
      index.md
      first-post/
        index.md         # TOML front matter, then the Markdown body
        index.de.md      # the German translation
        hero.jpg         # an attachment
  templates/             # MiniJinja templates
    layout.html
    page.html
    blocks/image.html    # a flow block's template
    404.html             # built to 404.html, if present
  databags/              # data any template can read with bag()
    menu.toml
  assets/                # copied to the root of the output
    css/main.css         # stylesheets are bundled, minified and fingerprinted
  themes/                # installed themes
    plain/               # a theme: its own templates/ and assets/
  .motabhai/             # build state; not content
  public/                # the default output directory
```

| Directory | What it holds | Described in |
|---|---|---|
| `models/` | Page models: fields and how children behave | [Models and fields](/models) |
| `flowblocks/` | Flow block models | [Flow blocks](/flow-blocks) |
| `content/` | The pages, their translations and attachments | [Content files](/content) |
| `templates/` | Templates for pages, blocks, tag pages and the 404 page | [Templates](/templates) |
| `databags/` | TOML files read with `bag("name")` | [Templates](/templates) |
| `assets/` | Stylesheets, scripts, images and other static files | [Assets and images](/assets) |
| `themes/` | Themes: templates and assets the site's own are laid over | [Themes](/themes) |

Files and directories whose names start with a dot are ignored everywhere,
so editor and macOS leftovers such as `._page.toml` do no harm.

Build output goes to `public/` unless you pass `--output`. Build state, a
cache of what the last build made from what, goes to `.motabhai/`. Both
belong in `.gitignore`, and `motabhai new` adds them. The output directory
may not be the project root, a directory above it, or a source directory
such as `content/` or anything inside one
(`motabhai::build::unsafe_output`), because a build removes whatever in it
the build did not make.

### Finding the project

Every command looks for `motabhai.toml` in the current directory and then
in each parent, so you can run them from anywhere inside a project. To
name the project instead, pass `-p`/`--project` with its directory or its
`motabhai.toml`:

```sh
motabhai build --project docs
```

An explicit directory is not searched upward. Outside any project, commands
fail with `motabhai::project::not_found`.

## motabhai.toml

The config is TOML. Only `[project]` and its `name` are required. Unknown
tables and keys are errors (`motabhai::toml`), so a typo is reported rather
than silently ignored, and every problem is reported with its line and
column.

A complete example:

```toml
[project]
name = "My Site"
url = "https://user.github.io/my-site/"
language = "en"

[css]
browsers = ["defaults", "safari >= 15"]
minify = true
fingerprint = true

[tailwind]
version = "4.3.5"
input = "css/main.css"

[alternatives.en]
name = "English"

[alternatives.de]
name = "Deutsch"
url_prefix = "/de/"

[sitemap]
enabled = true

[deploy.github-pages]
type = "github-pages"

[hooks]
after_build = ["npx pagefind --site \"$MOTABHAI_OUTPUT\""]
```

### `[project]`

| Key | Type | Default | Meaning |
|---|---|---|---|
| `name` | string | required | The site name, shown in templates as `config.name`. Must not be empty. |
| `url` | string | none | The absolute `http` or `https` URL the site is published at. A trailing `/` is added if missing. It may not have a query or fragment. |
| `language` | string | `"en"` | The primary language of the content, as a language tag such as `en`, `pt-BR` or `zh-Hant-TW`. |
| `theme` | string | none | The [theme](/themes) in use: the name of a directory of `themes/`. Without it the site uses only its own `templates/` and `assets/`. |

`url` matters in three ways:

- **The base path.** Its path, such as `/my-site/` in
  `https://user.github.io/my-site/`, is the base path. Every link made with
  the `url` and `asseturl` filters, and every relative link in Markdown,
  starts with it, and `motabhai serve` serves the site under it. Without a
  `url` the base path is `/`.
- **Absolute links.** Atom feeds and the sitemap need absolute URLs, so a
  model with a `[feed]` table on a site without a `url` is an error
  (`motabhai::model::feed_without_url`), and no `sitemap.xml` is built.
- Templates can read it as `config.url` and `config.base_path`.

### `[css]`

How stylesheets in `assets/` are processed. See
[Assets and images](/assets).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `browsers` | list of strings | `["defaults"]` | [Browserslist](https://browsersl.ist) queries naming the browsers to support. Vendor prefixes are added, and newer syntax such as nesting is rewritten, for exactly these. The list must not be empty. |
| `minify` | boolean | `true` | Whether stylesheets are minified. |
| `fingerprint` | boolean | `true` | Whether built stylesheets get a hash of their content in their file name, such as `css/main.3f2a9c1b.css`. |

### `[tailwind]`

Present only for sites that use Tailwind CSS. See
[Assets and images](/assets).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `version` | string | required | The pinned Tailwind CSS version, an exact 4.x version such as `"4.3.5"`. Ranges, `latest` and version 3 are refused. |
| `input` | string | `"css/main.css"` | The stylesheet Tailwind compiles, as a `.css` path inside `assets/`. |

### `[alternatives.<code>]`

One table per language of the content. The table name is the language tag.
See [Translations](/translations).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `name` | string | the code | The language's name, for a language switcher, such as `"Deutsch"`. |
| `url_prefix` | string | `/` for the primary language, `/<code>/` otherwise | The URL path the language is served under. It starts and ends with `/`. Two languages cannot share one. |

The primary language is `project.language`. It may have a table too, to
give it a name or move it under a prefix.

### `[sitemap]`

| Key | Type | Default | Meaning |
|---|---|---|---|
| `enabled` | boolean | `true` | Whether to build `sitemap.xml`. It is only built for a site with a `project.url`. |

### `[deploy.<name>]`

One table per place the site is published to, with a `type` of
`github-pages`, `rsync` or `s3` and that type's settings. They are
described in [Deploying](/deploy).

### `[hooks]`

`before_build` and `after_build`, lists of shell commands run around
`motabhai build` and `motabhai deploy`. See [Build hooks](/hooks).
