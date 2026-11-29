# Handover: phase 4 done, phase 5 next

Written 2026-11-29 at the end of phase 4, and revised the same day after a
review of the whole codebase against `PLAN.md` (see "Review after phase 4"
below). Read `PLAN.md` first. This file covers what phase 4 added, the
decisions it made, and the known gaps. The decisions of phases 2 and 3
(templates, escaping, links, errors, build state, queries as dependencies,
the dev server) all still hold; they are pinned by scenarios.

## State of the repo

```
crates/motabhai-core/src/config.rs        [css] and [tailwind] tables
crates/motabhai-core/src/error.rs         Tailwind errors (missing_input,
                                          unavailable, checksum, failed)
crates/motabhai-render/src/images.rs      ImageInfo, EXIF, ThumbnailSpec,
                                          Thumbnail (size and name maths)
crates/motabhai-render/src/objects.rs     attachment width/height/format/
                                          exif, thumbnail(), ThumbnailObject
crates/motabhai-render/src/deps.rs        AssetUrl, Directory, Tailwind,
                                          Thumbnail dependencies
crates/motabhai-build/src/
  lib.rs       three stages: stylesheets, pages, thumbnails; Options
  css.rs       Lightning CSS: bundling, partials, browsers, minifying
  tailwind.rs  find / cache / download / run / watch Tailwind CSS
  thumbs.rs    decoding, orienting, scaling, encoding thumbnails
crates/motabhai-server/src/site.rs        keeps `tailwindcss --watch` running
crates/motabhai/starter-tailwind/         files `new --tailwind` swaps in
scripts/hooks/pre-commit                  runs scripts/check before commits
crates/motabhai/tests/bdd/steps/
  images.rs    generated images, EXIF, built image checks
  tailwind.rs  the Tailwind stand-in, its cache and a download server
features/css.feature, images.feature, tailwind.feature    new
tests/fixtures/tailwind/                  new fixture
```

Verified at handover on rustc 1.100.1 (macOS): fmt, clippy with
`-D warnings`, 48 core unit tests, 22 features with 437 scenarios, docs for
the four library crates. The full suite was run three times in a row with
no flaky failures. `scripts/check` (Linux, rustc 1.100.0, plus clippy for
Windows) also passed then; see "Checks and hosting" below.

After the review's removals the same checks were rerun on macOS and pass
with the same counts (48 unit tests, 22 features, 437 scenarios, 3,550
steps), and `scripts/check` (Linux, plus clippy for Windows) passes too.

New dependencies: `lightningcss` 1.0.0-alpha.72 (`bundler`,
`browserslist`), `browserslist-rs` 0.19 in core (the version Lightning CSS
uses, for config validation), `image` 0.25 (PNG, JPEG, GIF, WebP only),
`kamadak-exif` 0.6, `ureq` 3.5 (rustls), `sha2` 0.11. `Cargo.lock` grew by
about 1,400 lines, mostly Lightning CSS and rustls.

## Decisions made in phase 4

### Stylesheets

- Every `.css` file in `assets/` is a stylesheet and goes through Lightning
  CSS. Files whose name starts with `_` are **partials**: never built alone,
  only bundled into what imports them, and `asseturl` refuses them. Any
  other file is copied as before. JavaScript is not processed or
  fingerprinted: fingerprinting one module breaks the relative imports of
  the others.
- `@import` of a relative or `/`-rooted path is inlined; it cannot leave
  `assets/` (`motabhai::css::import`). An import with a URL scheme or `//`
  is kept. The bundler reads only from stylesheets loaded up front (no
  `unsafe`, unlike Lightning CSS's `FileProvider`), and records each file
  it read, even a missing one, as an `Asset` dependency.
- `[css]`: `browsers` (Browserslist queries, default `["defaults"]`,
  validated when the config loads), `minify` (default true), `fingerprint`
  (default true). `defaults` lowers nesting and expands `system-ui`, as the
  fixture snapshot `site/main.css` shows.
- **Fingerprinted names** are `<stem>.<8 hex of BLAKE3>.<ext>`, of the
  built CSS, not the source. So a comment-only edit rebuilds the
  stylesheet but nothing that links to it, and an edit to a partial renames
  every stylesheet that imports it.
- Errors: `motabhai::css::syntax` at the line and column in the file
  (imported files included), `motabhai::css::import`, and
  `motabhai::css::invalid` for minify/print errors. Lightning CSS recovers
  from many mistakes on its own (an empty `@media screen and {}` is fine),
  so not every typo is an error.

### Asset URLs and the build stages

- Pages now depend on `asseturl <path>` (`Dependency::AssetUrl`), hashed by
  the URL the asset is built to, instead of the asset's bytes. Editing a
  plain asset or making a same-output stylesheet edit no longer rebuilds
  pages. `SCHEMA_VERSION` is 2 because of this, so old state files start
  afresh.
- A build now runs in **three stages**, because each needs what the one
  before made: stylesheets (their names), then pages, attachments and
  plain assets, then thumbnails (which the pages asked for). Each stage
  uses the same keep-or-make logic (`Stage::run`). Everything is still
  made in memory first and written only if all stages succeed.
- An artifact named by its content has empty `outputs` until made; a kept
  one takes its outputs from the state. Output conflicts are checked once,
  over everything, after all stages.
- `build_with(project, out, &Options)` is the entry point; `Options`
  carries the state file, a `Tailwind` and the watched Tailwind output.
  `build(project, out)` is the same with default options, and is what the
  CLI calls. (`build_with_state` was removed in the review: nothing called
  it, and `Options::with_state_file` does its job.)
- `Build::counts()` returns a `Counts` struct. The CLI summary names
  thumbnails only when there are some.

### Images

- An attachment is an image if its **content** is PNG, JPEG, GIF or WebP.
  `width`/`height`/`format`/`exif` are `none` otherwise; reading them makes
  the page depend on the attachment's bytes.
- Sizes are **as displayed**: EXIF orientations 5–8 swap width and height,
  and thumbnails are turned upright. Thumbnails carry no EXIF.
- `exif` is always a map with every name in `images::EXIF_FIELDS` (`none`
  where missing): camera and lens make and model, artist, copyright,
  description, `created_at` (ISO 8601, works with `dateformat`), `iso`,
  `f_num`, `aperture`, `focal_length` (mm, float), `exposure_time` (text
  such as `1/250`), signed decimal `latitude`/`longitude`, `altitude`,
  `orientation`.
- `thumbnail(width, height, mode)`, positional or keyword, each may be
  `none`. `fit` (default) never enlarges and rounds to the nearest pixel;
  `crop` and `stretch` need both sizes. A crop to the image's own aspect
  ratio is just a scale, so it gets no `_crop` suffix. Names:
  `hero@80x60.png`, `hero@48x48_crop.png`, beside the image's URL. Two
  requests that come to the same file share it. Same format as the source;
  JPEG at quality 85, Catmull-Rom filtering.
- A page records `thumbnail <mode> <w>x<h> <path>` (with `-` for a size
  left out), hashed by the resulting URL and size. A thumbnail artifact
  depends on its attachment's bytes. So a new image of the same shape
  rebuilds the thumbnails but not the page, and a new shape rebuilds both.
- Thumbnails of a hidden record's images are built if a page asks for them,
  though the image itself is not.

### Tailwind CSS

- `[tailwind]`: `version` (required, exact, 4.0.0 or later) and `input`
  (default `css/main.css`). The input is compiled by Tailwind instead of
  being bundled by Lightning CSS, then minified and fingerprinted like any
  stylesheet. Other stylesheets are unaffected.
- **Finding it** (`tailwind.rs` docs): `tailwindcss` on PATH if
  `--help` reports the pinned version (a mismatch is ignored, not an
  error), else `<cache>/tailwind/<version>/<asset>`, else a download.
  Cache: `MOTABHAI_CACHE_DIR`, else the platform cache dir. Mirror:
  `MOTABHAI_TAILWIND_MIRROR`, else GitHub releases.
- **Checksums** come from the release's own `sha256sums.txt`. That catches
  corrupt or truncated downloads and wrong files, not a compromised
  release; pinning a checksum in `motabhai.toml` would. The binary is
  streamed to a dot-file in the cache, hashed, and renamed into place only
  if it matches; a mismatch leaves nothing behind.
- **Sources**: Tailwind compiles `.motabhai/tailwind/input.css`, which
  imports the real input and adds `@source` for `templates/` and
  `content/`, with `--cwd .motabhai/tailwind` so its automatic detection
  finds nothing else (not `public/`, which would leak old classes into a
  build). Its output is a `tailwind` artifact depending on every CSS file
  in `assets/`, the config, and `directory templates` and `directory
  content` (every file's name and bytes), so any edit there reruns it.
- **Serve** keeps one `tailwindcss --watch --output
  .motabhai/tailwind/build-<hash>.css` running, restarts it if
  `[tailwind]` changes or it exits, and builds read that file. The watcher
  treats it as an input, and the artifact gets a `tailwind` dependency on
  its bytes, so a Tailwind rewrite after a template edit triggers a second,
  CSS-only rebuild and reload. Tailwind's stdin is a pipe it holds open;
  Tailwind exits when it closes, so it does not outlive `motabhai serve`.
  After serving, the next `motabhai build` reruns Tailwind once (that
  dependency hashes as missing outside serve).
- `motabhai new --tailwind` pins `starter::TAILWIND_VERSION` (4.3.5, the
  latest release on 2026-11-29) and swaps in four files from
  `starter-tailwind/`.

## Testing

New vocabulary:

- `{hash}` in built paths and expected text (see `features/README.md`).
  `the file "x" exists` also accepts it in the file name.
- `Given the image "x.png" of 40x30` (a gradient, so scaling shows),
  `When the image "x" is now 80x60`, `Given the image "x.jpg" of 40x30 with
  EXIF:` (a `| tag | value |` table; orientations 3, 6 and 8 store the
  pixels turned so the displayed image is upright), `Then the built image
  "x" is 20x15`, `Then the built image "x" is upright`.
- `Given Tailwind CSS 4.3.5 is on the PATH / is in the cache / can be
  downloaded [with the wrong checksum]`, `Then Tailwind CSS 4.3.5 is in the
  cache`, `Then the cache is empty`, `Then Tailwind CSS ran 2 times`.
- `Then building fails with the error "code"` for errors without a file,
  `Then nothing was removed from the output`, `Then the stylesheet linked
  from "/" soon contains "x"` (polls the server).

Every scenario gets its own tools directory: PATH is its `bin/` plus
`/usr/bin:/bin`, the cache is its own, and the mirror is
`http://127.0.0.1:9`, so nothing reaches the network or the real cache.
CLI and server scenarios get the same through environment variables; library
builds get it through `Options`. The Tailwind stand-in is a POSIX shell
script, so these scenarios need `sh`, `grep`, `sed`, `sort` and `tr`.

## Checks and hosting

The repository moved from Codeberg to GitHub at the end of phase 4, and
`.woodpecker.yaml` went with the move. CI is now **CircleCI**
(`.circleci/config.yml`), chosen on 2026-11-29 as an external CI; no
GitHub Actions are to be added for the repository. It runs
`scripts/run-checks` (fmt, clippy, tests and docs, then clippy for
Windows) on every push, and its first run on `main` passed.

CircleCI cannot build a job's image from a Containerfile, so the config
repeats the toolchain of `container/Containerfile`. When the Rust version
changes, change it in `Cargo.toml`, the Containerfile and the CircleCI
config, and bump the `v1` in the cache keys. The cache holds the cargo
registry and `target/`, saved once per `Cargo.lock`.

The pre-commit hook (`scripts/hooks/pre-commit`) stays: it runs
`scripts/check` (the same checks, in the Podman container) and blocks the
commit if it fails. Enable it once per clone with
`git config core.hooksPath scripts/hooks`; skip it for one commit with
`git commit --no-verify`. It checks the working tree, not just what is
staged.

The GitHub Pages deploy target and the Actions workflow `motabhai new` is to
generate for users' sites (phase 7) are product features, unaffected by
this.

## Review after phase 4

A review on 2026-11-29 checked the code for dead code and `PLAN.md` for
claims the code does not bear out.

**How dead code was looked for.** rustc and clippy already reject unused
private items, but not public ones that no other crate calls. So the four
library crates were compiled as modules of the binary in a throwaway copy,
which makes every item private to one crate and lets the compiler report
what the product never reaches. Each hit was then searched for in the unit
tests and step definitions. Every step definition was also matched against
every step line in `features/`, every fixture and snapshot against the
scenarios, and every dependency against its crate's source.

**Removed** (nothing referred to them, in the product or in any test):

- `Record::fields()` and `Models::iter()` in `motabhai-core`.
- `build_with_state()` and the `Build::output_dir` field in
  `motabhai-build`.
- The step `Then the built file "x" does not contain "y"`, which no
  scenario used.

**Kept, though the product does not call them.** These are reached only
from tests, and are listed so the next review need not rediscover them:

- Called by scenarios, as the way the steps drive or inspect the library:
  `Database::resolve_url` and `Resolved` (first product use: the phase 6
  edit button), `Query::first` and `Query::count` (templates go through
  `QueryObject`, which runs `Query::all` so it can record the dependency),
  `Filter::truthy` (templates have no syntax for it), `DateTime::new`,
  `SourceDiagnostic::line_col`, `Build::by_output`, `Built::inputs`,
  `Options::with_state_file` and `Options::with_tailwind`.
- Called only by the 48 legacy unit tests in `motabhai-core`:
  `Record::id`, `Record::slug`, `Record::is_root`, `OrderKey::asc` and
  `OrderKey::desc`. Templates read `_id` and `_slug` through
  `Record::get`. If those unit tests are ever retired in favour of
  scenarios, these five go with them.
- `Database::is_empty` and `Models::is_empty` have no callers; clippy's
  `len_without_is_empty` requires them beside `len`.

Nothing else was found: no unused dependency, fixture, snapshot or error
variant, no `#[allow(dead_code)]` or `#[allow(unused)]` (the ten `#[allow]`s
in the tree are for clippy style lints and one `unreachable_patterns`), and
no `todo!` or `TODO`.

**`PLAN.md` was corrected** where it disagreed with the code:

- Databags have worked since phase 2 (`bag('menu')`); phase 5 only adds
  dotted lookups. A record's own `_slug` has worked since phase 1; phase 5
  adds redirects and slug patterns on the model.
- The dev server does not build single pages on demand. A request waits
  for the incremental build and is answered from the output directory.
- The dependency list named 14 crates; 24 are in use. It is now listed by
  crate. The crate table says where image metadata and the asset pipeline
  live, and that the admin UI is not in `motabhai-server` yet.
- The project layout marks what is phase 5 (`flowblocks/`, `index.de.md`,
  `templates/blocks/`) and shows `.motabhai/` and `public/`.
- The phase 1 exit check said unit tests cover queries and URL
  resolution; scenarios do, and the unit tests are a leftover.

## Known gaps

- **The real Tailwind executable has not been run** by me or the suite.
  The command line (`--input`, `--output -`, `--cwd`, `--watch`), the
  `≈ tailwindcss vX` help line, `@source` with relative paths, and exiting
  when stdin closes are from Tailwind v4's documented CLI. Try
  `motabhai new --tailwind` against the real 4.3.5 before relying on it.
- No `checksum` key in `[tailwind]` to pin the binary's hash yourself.
- Windows on ARM has no Tailwind standalone build, so it gets
  `motabhai::tailwind::unavailable` unless `tailwindcss` is on PATH.
- `url()` references inside stylesheets are not rewritten or checked, and
  images and fonts in `assets/` are not fingerprinted (they keep their
  names, which keeps those `url()`s working).
- No source maps, no CSS modules, no JS bundling.
- Thumbnails: no AVIF output, no quality or format options, no upscaling
  in `fit`, animated GIFs keep only their first frame.
- Hashing still reads every asset, attachment and (with Tailwind) every
  content file on each build; the (mtime, size) cache suggested in the
  phase 3 handover is still not there.
- From phase 3: hand edits to output files are not detected (only missing
  outputs are); two builds of one output directory at once, say `serve`
  and `build`, are not coordinated beyond SQLite's busy timeout; the
  server serves on one address, with no HTTPS and no `--open`; nothing has
  been run on Windows, only compiled and linted for it.
- From phase 2: no broken-link check, no heading ids, `prev`/`next` cost
  O(n² log n) per blog, and no time zone database.
- Earlier handovers are in the git history of this file (`1f139d2` for
  phases 0 to 3).
