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
