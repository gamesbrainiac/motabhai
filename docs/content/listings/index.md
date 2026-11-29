+++
title = "Listings, feeds and URLs"
nav_title = "Listings, feeds and URLs"
section = "guide"
order = 90
summary = "Pagination, tag pages and Atom feeds come from tables on a model. A site with a URL gets a sitemap; templates/404.html becomes 404.html. Slug formats and redirects shape URLs."
+++

The examples on this page use a blog: a page `/blog` with the model `blog`,
whose children are posts.

```toml
# models/blog.toml
[children]
model = "post"
order_by = ["-pub_date"]

[pagination]
per_page = 10

[tags]
field = "tags"

[feed]
limit = 20

[fields.title]
type = "string"
```

```toml
# models/post.toml
[fields.title]
type = "string"

[fields.pub_date]
type = "date"

[fields.tags]
type = "strings"
default = []

[fields.body]
type = "markdown"
body = true
```

## Pagination

A model with a `[pagination]` table lists its children over several pages.

| Key | Default | Meaning |
|---|---|---|
| `per_page` | `10` | How many children each page lists. At least 1 (`motabhai::model::invalid_count`). |
| `url_suffix` | `"page"` | The URL segment before the page number (`motabhai::model::invalid_url_segment` if it is not one clean segment). |

Page 1 is the page itself, `/blog/`. Page 2 and on are at
`/blog/page/2/`, `/blog/page/3/` and so on, all rendered with the page's
template. A page with no children still has page 1. Pages appear and
disappear as children come and go.

On these pages `this.pagination` has:

| Attribute | Value |
|---|---|
| `page` | This page's number, from 1. |
| `pages` | How many pages there are. |
| `per_page` | The `per_page` setting. |
| `total` | How many children there are in all. |
| `items` | This page's children, as a query. |
| `prev`, `next` | The previous and next page, each with `page` and `url_path`, or `none` at the ends. |

`this.pagination` is undefined on pages whose model has no
`[pagination]`.

```jinja
{% for post in this.pagination.items %}
  <h2><a href="{{ post|url }}">{{ post.title }}</a></h2>
{% endfor %}

<nav>
  {% if this.pagination.prev %}<a href="{{ this.pagination.prev|url }}">Newer</a>{% endif %}
  Page {{ this.pagination.page }} of {{ this.pagination.pages }}
  {% if this.pagination.next %}<a href="{{ this.pagination.next|url }}">Older</a>{% endif %}
</nav>
```

Relative links on page `n` resolve against that page's URL. There is no
list of every page for numbered navigation yet; build one from `pages` if
you need it.

## Tag pages

A model with a `[tags]` table gets a page for each tag its children use.

| Key | Default | Meaning |
|---|---|---|
| `field` | `"tags"` | The children's field holding their tags: a `strings` or `checkboxes` field. |
| `template` | `"tag.html"` | The template of each tag page. |
| `url_suffix` | `"tag"` | The URL segment before the tag. |

Each tag page is at `<page URL><url_suffix>/<tag>/`, with the tag made into
a slug: the tag `Static Sites` of `/blog` is at `/blog/tag/static-sites/`.
Only children that the default `children` query lists count, so hidden and
undiscoverable posts add no tags. A tag no child has any more loses its
page.

In the tag template, `this` is the parent page (the blog), and `tag` has
`name`, `url_path` and `items`, a query of the children with the tag:

```jinja
{# templates/tag.html #}
{% extends "layout.html" %}
{% block body %}
<h1>Posts tagged “{{ tag.name }}”</h1>
{% for post in tag.items %}
  <a href="{{ post|url }}">{{ post.title }}</a>
{% endfor %}
{% endblock %}
```

The parent lists its tags as `this.tag_pages`, sorted alphabetically
ignoring case, and `tag_page("rust")` finds one. `url` links to either:

```jinja
{# on the blog #}
{% for tag in this.tag_pages %}<a href="{{ tag|url }}">{{ tag.name }}</a>{% endfor %}

{# on a post #}
{% for tag in this.tags %}<a href="{{ this.parent.tag_page(tag)|url }}">{{ tag }}</a>{% endfor %}
```

Calling `tag_page` on a page whose model has no `[tags]` is
`motabhai::template::no_tag_pages`. Tag pages are not paginated, and two
tags that make the same slug, such as `Rust` and `rust`, collide as
`motabhai::build::output_conflict`.

## Atom feeds

A model with a `[feed]` table gets an Atom feed of its children, written by
motabhai rather than a template.

| Key | Default | Meaning |
|---|---|---|
| `filename` | `"feed.xml"` | The file name, beside the page: `/blog/feed.xml`. |
| `title` | the page's `title` field, else the site name | The feed title. |
| `limit` | `20` | The most entries the feed holds. |
| `item_title` | `"title"` | The children's field holding each entry's title. |
| `item_body` | `"body"` | The children's field holding each entry's content. |
| `item_date` | `"pub_date"` | The children's `date` or `datetime` field giving each entry's date. |

Entries are the children that have a date, in the `children` order, up to
`limit`. A date counts as midnight UTC, and a date-time without an offset
as UTC. Links in the feed are absolute, so the site needs a `project.url`
(`motabhai::model::feed_without_url`). Each language gets its own feed.

Link to it from your layout:

```jinja
<link rel="alternate" type="application/atom+xml" href="{{ '/blog/feed.xml'|url }}">
```

## Sitemap

A site with a `project.url` gets `sitemap.xml` at its root. It lists every
built, discoverable page in every language, then each one's tag pages; on a
multilingual site each URL carries links to its translations. Further
pages of paginated lists are left out. Turn it off with:

```toml
[sitemap]
enabled = false
```

## The 404 page

If `templates/404.html` exists, it is built to `404.html` at the root of
the output, with the root page as `this`. GitHub Pages, and most static
hosts, serve that file for missing pages, and so does `motabhai serve`.

```jinja
{% extends "layout.html" %}
{% block body %}
<h1>Page not found</h1>
<p><a href="{{ site.root|url }}">Back to the home page</a></p>
{% endblock %}
```

## Slug formats

A parent model's `children.slug_format` gives its children their URLs, for
example by date:

```toml
# models/blog.toml
[children]
model = "post"
slug_format = "{pub_date:%Y/%m}/{_id}"
```

The post `content/blog/hello/index.md` with `pub_date = 2026-11-29` is
then served at `/blog/2026/11/hello/`.

A format is text with fields of the child in braces:

- A `date` or `datetime` field takes a strftime format after `:`;
  without one it is ISO 8601: `{pub_date}` gives `2026-11-29`.
- Text fields are made into slugs: `{title}` with the title
  `Hello, World!` gives `hello-world`.
- `_id` is used as it is.

| Format | URL of the post `first` |
|---|---|
| `{_id}` | `/blog/first/` |
| `{pub_date}-{_id}` | `/blog/2026-03-04-first/` |
| `{pub_date:%Y}/{_id}` | `/blog/2026/first/` |
| `post-{title}` | `/blog/post-grüße-aus-köln/` for the title `Grüße aus Köln` |

A format needs at least one field and balanced braces
(`motabhai::model::invalid_slug_format`). A child without a field its
format needs, or whose result is not a valid slug, is
`motabhai::content::invalid_slug_format`. A child's own `_slug` wins over
the format. Formats apply to direct children only.

## Redirects

When a page moves, list its old URLs in `_redirect_from`, and each gets a
page that redirects to the new one:

```toml
_redirect_from = ["/about-us/", "/old/about.html"]
```

See [Content files](/content) for the rules. Moving a page in the admin UI
does not add these for you.
