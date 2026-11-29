# motabhai

A static CMS in the spirit of [Lektor](https://www.getlektor.com/), written
in Rust. One binary holds the build engine, a dev server with live reload
and a browser-based admin UI.

- TOML models, Markdown content with TOML front matter, attachments
- MiniJinja (Jinja2 syntax) templates with a chainable query API
- Dependency-tracked incremental builds
- Flow blocks, translations, pagination, tag pages, Atom feeds, sitemaps
- Lightning CSS built in, Tailwind CSS optional, image thumbnails
- Themes: templates and assets in `themes/`, which the site's own files
  replace one by one
- `motabhai deploy` to GitHub Pages, rsync or S3, with build hooks

```sh
cargo install motabhai
motabhai new mysite
cd mysite
motabhai serve      # http://127.0.0.1:5000/ and /admin/
```

Documentation: <http://nafiulis.me/motabhai/>.
Source: <https://github.com/gamesbrainiac/motabhai>. MIT licensed.
