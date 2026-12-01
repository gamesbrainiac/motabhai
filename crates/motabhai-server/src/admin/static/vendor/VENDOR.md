# Vendored files

Third-party files the admin serves, committed as their maintainers publish
them and embedded in the binary. Nothing here is built in this repository
or on CI. When adding or updating one, record its version, where it came
from and its SHA-256 (`shasum -a 256 <file>`).

New vendored files go in this directory. htmx predates it and stays at
`static/htmx.min.js`, so its URL `/admin/static/htmx.min.js` keeps working.

| File | Version | Source | SHA-256 |
|---|---|---|---|
| `../htmx.min.js` | htmx 2.0.4 | `dist/htmx.min.js` of the npm package `htmx.org@2.0.4` | `e209dda5c8235479f3166defc7750e1dbcd5a5c1808b7792fc2e6733768fb447` |
| `codemirror.js` | CodeMirror 6: state 6.7.6, view 6.44.2, commands 6.11.2, language 6.13.1, lang-markdown 6.5.3, lang-html 6.4.12, autocomplete 6.20.4, lang-javascript 6.2.5, lang-json 6.0.2, lang-css 6.3.1, lang-python 6.2.1, lang-rust 6.0.2, lang-sql 6.10.0, lang-yaml 6.1.3, legacy-modes 6.5.5 (TOML, shell), search 6.7.3, lezer highlight 1.2.5 | Built by `scripts/vendor-admin` with esbuild 0.28.2 (`--minify`, ES2020 module) from those npm packages; the file is committed, CI never builds it | `6fa2bda7a42fec2c368e074d49933123e96dfcefb3ca9febbc332e28d8906bd0` |
