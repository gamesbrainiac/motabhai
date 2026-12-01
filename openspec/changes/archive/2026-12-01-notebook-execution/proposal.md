# Proposal

## Why

With `notebook-posts`, a notebook post can be written and arranged in the admin, but fixing one line of code means switching to Jupyter to run it, saving there and coming back, or publishing an out-of-date result. Running cells where the post is edited closes that loop, and an optional executing build guarantees that what is published matches the code. This is the third of three changes, after `notion-like-editor` and `notebook-posts`.

## What Changes

- **Run cells in the admin.** Code cells get Run; the page gets Run all, Interrupt and Restart. Outputs stream in under the cell as they are produced, rendered and sanitised as stored outputs are. Results become part of the unsaved post and are written on Save, like any other edit.
- **Opt-in per site, loopback only.** Running is off unless `motabhai.toml` has `[notebook] execute = true`, and only when `motabhai serve` listens on a loopback address. Otherwise the controls are disabled with the reason. Nothing ever runs without a click: not on opening, previewing or saving a post.
- **Jupyter does the running.** On the first Run, `motabhai serve` starts `jupyter server` as a child process on a loopback port with a random token and talks to it itself. The browser only ever talks to the admin, through a few narrow endpoints behind the admin's existing guard. Without Jupyter installed, the controls are disabled with an explanation and everything else works.
- **`motabhai build --execute`.** Re-runs every notebook post before building and publishes the fresh outputs, failing the build with the post, cell and error when a cell fails. Without the flag, builds run nothing, as before. Source files are not modified.
- **CI and container.** Jupyter is added to the check container and to CircleCI's `check` and `browser` jobs so the execution scenarios run there.

Not in this change: choosing or installing kernels from the admin, variable inspectors, completion or documentation lookup from the kernel, interactive widgets, input prompts (`input()`), collaborative sessions, remote Jupyter servers, running cells on a non-loopback dev server, and writing executed outputs back to source files during a build.

## Capabilities

### New Capabilities

- `admin-notebook-execution`: Running notebook cells from the admin: when it is allowed, how Jupyter is found and started, running, interrupting and restarting, how outputs arrive and are saved, and the lifetime of kernels.
- `notebook-build-execution`: `motabhai build --execute`: what is run, with what, how failures are reported, and what it leaves untouched.

### Modified Capabilities

- `admin-draft-recovery`: "The form is kept as a draft while it is edited" excepts the results of running cells from the draft.

The capabilities of `notebook-posts` (`notebook-content`, `notebook-rendering`, `admin-notebook-editor`) are not modified: they already say that stored outputs are data a run may replace, that the out-of-date mark clears when a cell is run "in the admin or in another Jupyter tool", and that only a build without `--execute` runs nothing. This change depends on `notebook-posts`, which is built.

## Impact

- **`motabhai-core`**: `config.rs` gains `execute`, `jupyter` and `timeout` under `[notebook]`; `edit.rs` accepts replaced outputs for a cell on save.
- **`motabhai-server`**: new `jupyter.rs` (finding, starting and stopping the Jupyter server, sessions and kernels, the WebSocket client), `admin/execute.rs` (the endpoints and the event stream), `form.rs` (outputs in the form), `static/js/run.js`, templates and styles. New dependency: `tokio-tungstenite` (WebSocket client) and an HTTP client for loopback (the workspace's `ureq`, or `hyper` already under `axum`).
- **`motabhai-build` and the CLI**: `build --execute` through `jupyter nbconvert`, into the build's cache.
- **Scenarios**: new `features/notebook_execution.feature` and `features/browser/notebook_run.feature`, tagged `@jupyter`; `features/notebook_saving.feature` gains the saved side of run results; `features/cli/build.feature` gains the flag; a stand-in `jupyter` program under `tests/fixtures/` for the failure paths.
- **CI**: `container/Containerfile` and the `check` and `browser` jobs of `.circleci/config.yml` install Python, `jupyter-server`, `nbconvert` and `ipykernel`, and set `MOTABHAI_REQUIRE_JUPYTER=1`.
- **Security surface**: the admin can now execute code. This is the reason for the opt-in, the loopback rule, the narrow endpoints and the review task dedicated to it.
- **Docs**: the "Notebook posts" page gains running and the executing build; the configuration reference gains the `[notebook]` keys.
