# Releasing

Releases are made by CircleCI's `release` workflow (`.circleci/config.yml`),
which runs for tags of the form `v0.1.0` only.

## Once

- In CircleCI, create a context named `motabhai-release` with:
  - `GH_TOKEN`: a GitHub token that may create releases in
    `gamesbrainiac/motabhai` (a fine-grained token with "Contents: read and
    write").
  - `CARGO_REGISTRY_TOKEN`: a crates.io API token with the
    `publish-new` and `publish-update` scopes.
- In the repository's Settings > Pages, set the source to "Deploy from a
  branch" and choose `gh-pages`, for the documentation site.

## Each release

1. Set `version` in the root `Cargo.toml` (and the `version` of each
   `motabhai-*` entry under `[workspace.dependencies]`), run `cargo build`
   so `Cargo.lock` follows, and move the `CHANGELOG.md` entry from
   "unreleased" to today's date. Commit.
2. Tag and push: `git tag v0.1.0 && git push origin main v0.1.0`.
3. The workflow runs the checks, then builds with `scripts/package`:
   - `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`
     (static, so they run on any Linux),
   - `x86_64-pc-windows-gnu` (cross-compiled with MinGW-w64),
   - `aarch64-apple-darwin` and `x86_64-apple-darwin`.
   It then creates the GitHub release with those archives, `SHA256SUMS`
   and `motabhai.rb`, and publishes the six crates to crates.io.
4. Commit the release's `motabhai.rb` as `Formula/motabhai.rb`, so
   `brew tap gamesbrainiac/motabhai https://github.com/gamesbrainiac/motabhai`
   and `brew install motabhai` install it. `scripts/homebrew-formula
   <version> <dir>` makes the same file from downloaded archives.
5. Deploy the documentation: `motabhai deploy --project docs` from a clone
   whose `origin` is this repository.

Sites made by `motabhai new` install the release named in their
`.github/workflows/deploy.yml`, so a release must have the
`motabhai-x86_64-unknown-linux-musl.tar.gz` archive.
