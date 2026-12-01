# Test fixtures

- `site/`: the main fixture site. Every phase extends this one site, so it
  grows into the blog described in `PLAN.md`. Since phase 1 it has three
  models (`page`, `blog`, `blog-post`) and seven records, chosen so queries
  have something to sort, filter and hide:
  - `/about` sets `_slug` and `_template`;
  - `/blog/first-post` has an attachment (`hero.png`, a 1×1 PNG);
  - `/blog/second-post` omits `_model`, inheriting it from the blog model;
  - `/blog/draft` is `_hidden`, `/blog/unlisted` is not `_discoverable`.

  Since phase 2 it builds: `templates/` has a layout and a template per
  model (plus `about.html`), `databags/menu.toml` drives the navigation, and
  `assets/css/main.css` is the one asset. The site URL has a `/fixture/`
  path, so every link in the output shows the base path at work.

  Scenarios in `features/` (and unit tests in `motabhai-core/src/db.rs`)
  assert on this content, and `features/snapshots/site/` holds the expected
  HTML of every page. Update them when changing the fixture; run
  `UPDATE_SNAPSHOTS=1 cargo test --test bdd` and review the diff.
  Scenarios build a copy of the fixture, so it never gets a `public/`.
- `broken-config/`: a config with one error per validation rule.
  `features/cli/check.feature` asserts the reported line and column of each.
- `broken-content/`: valid models, and one content error per content and
  field rule, one directory per rule (named after it).
  `features/cli/check.feature` asserts each code and location, and the total
  count, so adding a file here means adding a row there.

- `tailwind/`: a small site with `[tailwind]` in its config, two pages, and
  class names in both templates and content. Scenarios build it with a
  stand-in for the Tailwind executable, so they never need the network.

- `multilingual/`: the phase 5 exit check. English and German (`de`), with
  pages made of flow blocks (`text` and `image`), a blog whose model
  paginates two posts per page, builds tag pages and an Atom feed, and
  gives posts `{pub_date:%Y}/{_id}` URLs, a German post and a German
  `_slug` for `/about`, a `_redirect_from`, a `404.html` template, and a
  databag of interface text per language. `features/cli/build.feature`
  builds it, compares pages with `features/snapshots/multilingual/`, and
  rebuilds it after edits.

Since phase 4, the main fixture's stylesheet imports a partial
(`_typography.css`) and uses nesting, and `hero.png` is a 160×120 image
that the blog post template shows through thumbnails in a `srcset`.

Most scenarios build a throwaway site in the scenario itself (`Given a new
site`), so add a new fixture only when many scenarios share it, or when it
must be read by the CLI as a whole, as the broken fixtures are.

- `notebook/`: one post that is a Jupyter notebook (`basic.ipynb` from
  `notebooks/`, plus a `metadata.motabhai` title), under a model that allows
  the `notebook` format. `features/cli/build.feature` builds it and compares
  the page with `features/snapshots/notebook/analysis.html`; the plot is the
  file `nb-321c86c8f4457722.png` beside the page.
