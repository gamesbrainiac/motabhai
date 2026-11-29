# Handover: phase 7 done, 0.1.0 released

Written 2026-11-29 at the end of phase 7. Read `PLAN.md` first. The
decisions of phases 2 to 6 still hold and are pinned by scenarios; the
phase 6 handover (writing records back, the admin UI) is in the git history
of this file (`a811c70`), and phase 5's in `efca259`.

**Since this was written** (2026-11-29, after 0.1.0; see "Unreleased" in
`CHANGELOG.md`): themes (`themes/`, `theme` in `[project]`,
`crates/motabhai/themes/` with `plain` and `engineering-fantasy`,
`motabhai new --theme`, the admin's "Themes" and "New" pages,
`features/themes.feature`), and a projects page and tag pages in the
starter, whose templates and stylesheet moved into the plain theme. The
suite is now 31 features with 780 scenarios; the unit tests are unchanged.

## State of the repo

```
crates/motabhai-core/src/
  config.rs    [deploy.<name>] (DeployTarget, DeployKind) and [hooks]
  error.rs     deploy and hook errors
  media.rs     new: content types, shared by the server and S3 deploys
crates/motabhai-build/src/hooks.rs   new: running one hook
crates/motabhai-deploy/              new crate: lib.rs, git.rs, rsync.rs, s3.rs
crates/motabhai/src/main.rs          `deploy`; hooks around `build`
crates/motabhai/starter/github/workflows/deploy.yml   new
crates/motabhai/README.md            for crates.io
docs/                                the documentation site, a motabhai project
features/cli/deploy.feature, features/hooks.feature   new
scripts/package, homebrew-formula, bench               new
CHANGELOG.md, RELEASING.md                              new
```

The version is 0.1.0, and every crate has crates.io metadata and is
publishable. New dependencies: `md-5` 0.11.0 (deploy, and the scenarios),
`tempfile` 3.27.0 (deploy). The container and CircleCI install `git` and
`rsync` for the deploy scenarios.

Verified at handover on rustc 1.100.1 (macOS): fmt, clippy with
`-D warnings`, the unit tests (48 core, 2 deploy), 30 features with 733
scenarios, and `cargo package --workspace` building each crate from its
tarball.

## Decisions made in phase 7

### Deploy targets

- `[deploy.<name>]` tables, kept in file order, each with a `type` of
  `github-pages`, `rsync` or `s3`. Each type takes only its own keys
  (`motabhai::config::invalid_deploy_key` otherwise); `rsync` needs
  `target` and `s3` needs `bucket` (`missing_deploy_key`, at the table
  name); bad values are `invalid_deploy_value`.
- `motabhai deploy [NAME]` picks the only target when no name is given
  (`motabhai::deploy::no_target` otherwise), refuses unknown names before
  building (`unknown_target`), checks S3 credentials before building
  (`credentials`), then builds with hooks and deploys. Failures are
  `motabhai::deploy::failed` with what git, rsync or S3 said, or
  `missing_tool` when `git` or `rsync` is not on the PATH. It prints
  `deployed to <name>: <what happened>`.

### GitHub Pages

- Plumbing only (`git add` into a private index with `--work-tree` set to
  the output, `hash-object`, `update-index`, `write-tree`, `commit-tree`,
  `push <commit>:refs/heads/<branch>`), so the project's working tree,
  index and branches are untouched. Inside a repository it writes objects
  there (so `remote = "origin"` and its credentials work, including those
  `actions/checkout` stores); elsewhere it uses a temporary bare
  repository and `remote` must be a URL or path. Relative paths are made
  absolute against the project root.
- The new commit's parent is the remote branch's tip (fetched), so
  history is kept and a branch that moved is never overwritten. The
  output is added with `--force` (the project's `.gitignore` ignores
  `public/`). `.nojekyll` is always added; `CNAME` with `cname`. An
  unchanged tree pushes nothing. `core.autocrlf` is off for these
  commands.
- With no `user.name` or `user.email` configured (as on CI), commits are
  by `motabhai <motabhai@localhost>`. The message is `Deploy <site name>`,
  plus `Built from <short sha>.` when the project's repository has a HEAD.

### rsync and S3

- rsync runs `rsync -rltz [--delete] <args> <output>/ <target>` in the
  project root.
- S3: `ListObjectsV2` (paginated) under the prefix, `PutObject` when the
  MD5 differs from the ETag (with a `Content-Type` from `media.rs`),
  `DeleteObject` for the rest when `delete` is on. Signature Version 4 and
  HMAC-SHA256 are written by hand (`s3.rs`), checked by unit tests against
  AWS's GET Object example and RFC 4231. Virtual-hosted URLs for AWS
  (path style for names with dots), path style with `endpoint`.
  Credentials: `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`,
  `AWS_SESSION_TOKEN`.

### Hooks (the extension mechanism)

- `[hooks]` `before_build` and `after_build`, lists of strings, run by
  `motabhai build` and `motabhai deploy` (in the CLI, not in
  `motabhai_build::build`), never by `serve`, to avoid rebuild loops.
  Through `sh -c` (`cmd /C` on Windows) in the project root, with
  `MOTABHAI_ROOT` and `MOTABHAI_OUTPUT`; output goes straight through.
  Non-zero exit: `motabhai::hook::failed`, and the rest do not run.

### New sites and releases

- `motabhai new` adds `[deploy.github-pages]` and
  `.github/workflows/deploy.yml` (stored as `starter/github/`), which
  downloads `motabhai-x86_64-unknown-linux-musl.tar.gz` of this version
  from GitHub releases and runs `motabhai deploy github-pages`.
- Release archives are `motabhai-<target>.tar.gz` (`.zip` for Windows)
  holding just the executable. Linux builds are static musl builds.
- The Homebrew tap is this repository (`Formula/motabhai.rb`, committed
  after each release), so it needs
  `brew tap gamesbrainiac/motabhai https://github.com/gamesbrainiac/motabhai`.

## Testing

New vocabulary: `Given an empty git repository "r.git"`, `Given the site is
a git repository whose remote "origin" is "r.git"`, `the branch "b" of
"r.git" has the files:` / `has N commits`, `the file "f" on the branch "b"
of "r.git" contains "…"`, `there is no branch "b" in "r.git"`, `someone
else pushes the file "f" to the branch "b" of "r.git"`, `rsync is not on
the PATH`, the S3 steps (`a local S3 server with the bucket "b"`, `the
deploy target "t" uses the bucket "b" on the local S3 server [with:]`,
`the S3 credentials are set / not set / wrong`, `the bucket "b" has the
objects:`), `Given a copy of the documentation site`, `the file "f"
contains this motabhai's version`.

## Checks and hosting

CI is CircleCI: the `check` workflow on every push, and the `release`
workflow on `v*` tags (see `RELEASING.md`). No GitHub Actions in this
repository; the workflow in the starter is for users' sites. The
pre-commit hook runs `scripts/check` in the Podman container.

## Known gaps

- **The 0.1.0 release** (2026-11-29) went through the `release`
  workflow, except the `motabhai` crate: crates.io's limit on new crates
  stopped it after the five library crates, and it was published by hand
  from the tagged commit. `publish` can now be rerun after a partial
  failure. The Homebrew formula and the starter's GitHub Actions workflow
  have not been tried by anyone yet, and binaries are not code-signed.
- **The docs** are served at <http://nafiulis.me/motabhai/>, the custom
  domain of the owner's user site, which GitHub applies to project sites
  too. HTTPS does not work on that domain at the moment, so `url` uses
  `http://`; switch it to `https://` once it does. The crates' 0.1.0
  pages still link to the old github.io address.
- **Benchmark:** one run each of 1,000 posts (numbers in `PLAN.md`); Zola
  builds faster from clean, motabhai rebuilds faster. `scripts/bench`
  needs Zola 0.23 or later (the highlighting setting changed then).
- **Deploy:** no `--dry-run`; S3 uploads are sequential, have no
  `Cache-Control`, and compare by MD5, so multipart objects are uploaded
  once more; `delete` removes everything under the prefix the output lacks;
  no FTP target; GitHub Pages fetches the whole branch history and leaves
  `FETCH_HEAD` pointing at it; credentials only from the environment, not
  `~/.aws`.
- **Hooks** are shell strings; there is no plugin API, and `serve` never
  runs them.
- **Docs highlighting:** syntect's default set has no TOML or Jinja
  grammar, so those code blocks are plain.

- **The admin needs a site that loads.** One broken content or model file
  makes every admin page show the report, so it cannot be used to fix the
  file. A lenient loader would fix this.
- **`/admin/` shadows** a record served at `/admin/` when the base path is
  `/`. There is no way to move the admin, and no way to turn it on for a
  non-loopback address.
- **Not run in a browser by the suite**: the block buttons and the ID
  suggestion rely on htmx 2 including the form in `hx-post` from a button
  and the input's value in `hx-get`. Worth a manual check in each browser.
- **Forms:** no Markdown preview or toolbar; date-times are text (no
  picker, since `datetime-local` has no offset); `_model` cannot be
  changed; `checkboxes` are written in the order the form sends them
  (the choices' order in the admin, but not enforced by `edit`).
- **Writes:** comments inside a value that changes are lost (they belong
  to the value); a changed inline array of blocks is rewritten one inline
  table per block on one line; upload replaces an attachment of the same
  name silently; there is no undo, and deleting is immediate after the
  confirmation page.
- **Moves** do not rewrite links to the old URL or add `_redirect_from`.
- **Translations:** a flow field in a translation is all or nothing (its
  blocks replace the primary's), as in phase 5; the form starts empty
  rather than from the primary's blocks.
- **Concurrency:** two tabs saving the same record overwrite each other;
  there is no check that the file is unchanged since the form was opened.
- From phase 5: tag pages are not paginated and their language switcher is
  the parent's; feeds cannot show flow fields; an edit to `index.md`
  rebuilds every language; `pagination.pages` is missing; the sitemap has
  no `lastmod`; slug formats apply to direct children only; flow blocks do
  not nest; `resolve_url` does not resolve further pages, tag pages or
  feeds (the edit button works around it).
- From phase 4: the real Tailwind executable has not been run by the
  suite; no `checksum` key in `[tailwind]`; `url()` in stylesheets is not
  rewritten; no source maps or JS bundling; thumbnails have no AVIF or
  quality options; every asset, attachment and (with Tailwind) content file
  is hashed on each build.
- From phase 3: hand edits to output files are not detected; two builds of
  one output directory at once are not coordinated beyond SQLite's busy
  timeout; no HTTPS or `--open`; nothing has been run on Windows, only
  compiled and linted for it.
- From phase 2: no broken-link check, no heading ids, `prev`/`next` cost
  O(n² log n) per blog, and no time zone database.
