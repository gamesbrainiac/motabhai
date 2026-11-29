# Changelog

## Unreleased

- The admin has a new look and layout. Every page has a sidebar with the
  navigation and the page tree, and a top bar with where you are, the
  page's actions, "View site" and a light, dark or system theme toggle.
  The sidebar's tree opens the branches leading to the page being edited,
  fetches other branches as they open (a hundred pages at a time), and
  remembers which ones were open. A filter box above it searches the whole
  tree by title, ID and path. "Pages" is now a table. Saving shows
  "Saved." in a toast, and so do refused background requests; deleting
  an attachment asks in a dialog. Below about 900 pixels the sidebar is a
  drawer behind a menu button. New endpoints: `/admin/tree/children` and
  `/admin/tree/filter`.
- The admin needs JavaScript. Its scripts are ES modules loaded without a
  bundler, and its scripts and styles are served under a URL that carries
  a hash of their contents, so browsers cache them until motabhai changes
  instead of fetching them on every page. Nothing else about the admin
  changes.
- Highlighted code follows the light and dark colour scheme. Each token's
  inline colour is `light-dark(light, dark)`, from syntect's InspiredGitHub
  and base16-ocean.dark themes, and the page's `color-scheme` picks one.
  The `plain` theme, the Tailwind starter and the documentation set
  `color-scheme: light dark`; `engineering-fantasy` already sets it from
  its light bulb.
- Themes. A theme is a directory of `themes/` with `templates/` and
  `assets/`, and `theme` in `[project]` names the one in use. The site's
  own templates and assets replace the theme's file by file.
  `motabhai::config::unknown_theme` and `invalid_theme` are the new errors.
  Tailwind CSS scans the theme's templates too, and compiles the theme's
  stylesheet when the site has none of its own at `tailwind.input`.
- motabhai ships with two themes, `plain` and `engineering-fantasy`.
  `motabhai new` installs both in the new site's `themes/` and uses
  `plain`, or the one `--theme` names. A new site no longer has its own
  `templates/` and `assets/`, except with `--tailwind`, whose templates
  and stylesheet replace the plain theme's.
- The admin has "Themes": it lists the installed themes and changes the
  one in use, rewriting only `theme` in `motabhai.toml`. It also lists
  the site's own templates and assets, which replace any theme's.
- The `engineering-fantasy` theme has a sidebar with the menu and an icon
  beside each item, post and project cards, the latest posts on the home
  page, a light bulb that switches between light and dark, and line
  numbers and a copy button on blocks of code.
- The starter site has a projects page with a page for each project, and
  a page for each tag of the blog, such as `/blog/tag/meta/`.
- The admin bar has "New": a page with a shortcut for each page whose model
  names its children's model ("New Blog post" in a blog), and a choice of
  parent for a page anywhere else. Each row of the tree has a "+" that adds
  a page under it.

## 0.1.0 (2026-11-29)

The first release. Everything in phases 0 to 7 of `PLAN.md`:

- TOML models, Markdown content with TOML front matter, attachments, and a
  chainable query API in MiniJinja templates.
- Dependency-tracked incremental builds, and a dev server with live reload
  and build errors over the page.
- Lightning CSS, optional Tailwind CSS, image thumbnails and EXIF.
- Flow blocks, translations, pagination, tag pages, Atom feeds, sitemaps,
  slug formats and redirects.
- The admin UI under `/admin/` of `motabhai serve`.
- `motabhai deploy` to GitHub Pages, rsync or S3-compatible storage, and a
  GitHub Actions workflow in every new site.
- Build hooks: `[hooks]` with `before_build` and `after_build` commands.
- Release binaries for macOS, Linux and Windows, `cargo install motabhai`
  and a Homebrew formula.
