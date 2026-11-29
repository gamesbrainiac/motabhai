# Changelog

## Unreleased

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
