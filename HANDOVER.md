# Handover: phase 3 done, phase 4 next

Written 2026-11-29 at the end of phase 3. Read `PLAN.md` first. This file
covers what phase 3 added, the decisions it made, and the known gaps. The
phase 2 handover's decisions (templates, escaping, links, errors, …) all
still hold; they are pinned by scenarios.

## State of the repo

```
crates/motabhai-core/src/query/key.rs   Query::key / Query::from_key (TOML text)
crates/motabhai-render/src/deps.rs      Dependency::Query replaces Children;
                                        kind(), key(), from_parts()
crates/motabhai-build/src/
  lib.rs     plan, staleness, render stale, prune, write, save state
  hash.rs    content hashes of inputs (BLAKE3), fingerprint
  state.rs   SQLite build state (rusqlite, bundled)
crates/motabhai-server/src/
  lib.rs     serve(): tokio runtime, bind, first build, axum
  site.rs    build status, dirty flag, the one place builds run
  watch.rs   notify watcher + 50 ms debounce
  http.rs    files under the base path, SSE, script + overlay injection
crates/motabhai/src/main.rs             `serve` implemented; `build` prints
                                        "(N rebuilt, M removed)"
crates/motabhai/tests/bdd/steps/serve.rs  runs the binary, raw HTTP
features/incremental.feature            new; features/cli/serve.feature new
```

Verified at handover on rustc 1.100.1 and in `scripts/check` (Linux,
rustc 1.100.0): fmt, clippy with `-D warnings`, 48 core unit tests, 19
features with 346 scenarios, docs for the four library crates. The full
suite takes about 10 s on the host. It was run five times in a row with no
flaky failures.

New dependencies: `rusqlite` 0.43 (`bundled`, so it needs a C compiler; the
container image has one), `blake3` 1.8, `axum` 0.8, `tokio` 1.54,
`tokio-stream` 0.1, `notify` 9.0, `miette` (fancy) in the server.

## Decisions made in phase 3

- **Queries are dependencies, hashed by their result.** A query that runs
  records `Dependency::Query(key)`, where the key is a TOML inline table
  (`query { children = "/blog", limit = 5 }` in scenarios). At check time
  the key is parsed back, run against the new database, and the ordered
  list of returned content paths is hashed. What a page reads from those
  records is separate `Record` dependencies. This is what makes the exit
  check work: with the phase 2 `Children` dependency, every post that uses
  `prev`/`next` depended on every sibling's content, so editing one post
  rebuilt all 1,000. Now it rebuilds the post, its two neighbours (they
  print its title) and the index.
- **What each input hashes** (`hash.rs`): a record hashes its content
  file, URL path, model, template, hidden/discoverable flags and attachment
  names and URLs, so a parent's slug or `_hidden` change reaches pages
  that link to its children. A template or databag hashes its source as
  loaded by the renderer. The config hashes the `Debug` form of the loaded
  config. Assets and attachments hash their bytes. Anything missing hashes
  to "missing".
- **Models and the motabhai version form a fingerprint.** A change to it
  rebuilds everything. Models are still not dependencies.
- **Copied files are hashed as written**, from the output file, so the
  stored hash is never newer than the output.
- **State:** `.motabhai/build-<16 hex of the resolved output path>.sqlite`,
  so `public/` and `dist/` each have their own. It is a cache: a missing,
  damaged or other-schema file (`PRAGMA user_version`) is recreated and the
  build is a full one. `.motabhai` is refused as an output directory and is
  in the starter `.gitignore`. `build_with_state()` takes an explicit state
  file; the BDD steps use it so read-only fixtures stay untouched.
- **An artifact is rebuilt** if it has no stored entry, its outputs
  changed, any output file is missing, or any input hash differs.
- **Still all-or-nothing.** Stale artifacts render in memory first. If any
  fails, nothing is written and the state is not saved, so undoing the
  change afterwards rebuilds nothing.
- **Pruning replaces emptying.** After a successful render, every file in
  the output directory that no artifact produces is deleted (dotfiles too,
  as before), then empty directories. The output always equals a clean
  build, and `the output is the same as a clean build` checks that in most
  incremental scenarios.
- **`clean`** removes the output directory and its state file, and
  `.motabhai/` if that leaves it empty. It returns `Cleaned { output, state }`.

### The dev server

- `motabhai serve [--port 5000] [--host 127.0.0.1] [--output DIR]`. It
  prints `serving at http://127.0.0.1:<port><base path>` once listening
  (`--port 0` picks a free port, which the scenarios use). Builds go into
  the same output directory and state as `motabhai build`.
- **"On demand" is coarser than the plan suggests.** A request waits for
  any pending or running incremental build, then serves from disk. It
  never renders one page alone. With incremental builds this fast it made
  no difference, and it keeps one code path. If huge sites need it, add
  "render this record now" in front of the queued build.
- Watching covers the project root. Only events under `INPUT_DIRS` or for
  `motabhai.toml` count, and access events are ignored, because builds read
  every input. The project is reopened on each build, so config and base
  path changes apply.
- A reload event is sent only when a build rebuilt or removed something,
  or the status changed between success and failure.
- Every `text/html` response gets the reload script (`EventSource` on
  `/__motabhai/events`) before `</body>`, or at the end. After a failed
  build it also gets a full-screen overlay with the plain-text miette
  report, over the last good output. 404 pages get the script too, so a
  page appears once it is built.
- Paths outside the base path return 404, and `/` redirects to the base
  path. A directory without a trailing slash gets a 307 redirect. `.` and
  `..` segments return 404. Responses are `Cache-Control: no-store`.

## Testing

New vocabulary:

- `When the site is built again`, `When the file "x" now contains:`,
  `When the file/directory "x" is removed`, `When the built file "x" is
  removed`, `When the build state is damaged`.
- `Then these outputs were rebuilt:`, `Then nothing was rebuilt`, `Then
  these files were removed from the output:`, `Then the output is the same
  as a clean build`.
- `Given a generated blog with <n> posts` (the exit check uses 1000; three
  debug builds take about 1.6 s).
- Server: `When the server is started in the site [with "<args>"]`, `When I
  request "/path"`, `Then the response status is / header "x" is /
  contains / does not contain / is a copy of "file"`, `When I listen for
  reload events`, `Then a reload event arrives`, `Then no reload event
  arrives within 1 second`, `Then the server [error] output says "x"`.
  Waits give up after 30 s. The server is killed when the scenario ends.

The old `serve is not implemented` scenario in `cli/check.feature` was
removed. It ran a real server in the fixture directory, which wrote
`public/` and `.motabhai/` into `tests/fixtures/site`. Never run the binary
in a fixture directory for a command that writes.

Mutations checked by hand: hashing queries without their result, dropping
the URL path from record hashes, and hashing files without their bytes each
make scenarios fail.

## Guidance for phase 4

- Fingerprinted assets and thumbnails are artifacts with more than one
  output, or outputs whose names depend on content. `Artifact::outputs` is
  already a list, and the state stores it. `write()` still writes only
  `outputs[0]`, so extend it.
- `asseturl` records `Dependency::Asset`, which hashes bytes. That is
  already the right dependency for a fingerprinted URL.
- Tailwind's output depends on all templates and content. It can be one
  artifact whose inputs are every `Template` and `Record` dependency, or a
  new dependency kind. Add the kind to `Dependency::kind/from_parts` and
  `hash.rs`, and bump `SCHEMA_VERSION` only if the tables change.
- Hashing reads every asset and attachment on each build. Add an
  (mtime, size) → hash cache in the state if large image sets make that
  slow.

## Known gaps

- Hand edits to output files are not detected. Only missing outputs are.
- Two builds of the same output directory at once (say `serve` and `build`)
  are not coordinated beyond SQLite's busy timeout.
- The server serves on one address, with no HTTPS and no `--open`.
- Nothing has been run on Windows. Path handling in pruning and the server
  assumes `/` in URLs but uses `Path` joins, so it should be fine.
- Gaps from phase 2 remain: no broken-link check, no heading ids,
  `prev`/`next` cost O(n² log n) per blog, no time zone database, and the
  phase 0–1 items listed there.
