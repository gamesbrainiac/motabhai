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
| `codemirror.js` | CodeMirror 6: state 6.7.6, view 6.44.2, commands 6.11.2, language 6.13.1, lang-markdown 6.5.3, lang-html 6.4.12, legacy-modes 6.5.5 (TOML), search 6.7.3, lezer highlight 1.2.5 | Built by `scripts/vendor-admin` with esbuild 0.28.2 (`--minify`, ES2020 module) from those npm packages; the file is committed, CI never builds it | `6ecd15b5b0a39f123cf412b3d964216641bfae6df3ecd32d06b5e9c38eeb5302` |
