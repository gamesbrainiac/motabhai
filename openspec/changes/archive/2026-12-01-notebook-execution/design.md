# Design

## Context

See `proposal.md` for the motivation. What shapes the approach:

- After `notebook-posts`, a cell's outputs are data on the cell in `motabhai-core`'s `Notebook`, rendered by `motabhai_render::notebook` (`render`, `render_outputs(cell, ctx)`, `render_outputs_json(list, ctx)` and `render_output(json, ctx)` for one raw nbformat output, all through the same sanitiser; `Context::with_images` chooses image addresses), shown read-only under the cell on the edit page (`view/cells.rs`, `templates/cells.html`, `.cell-output`), and never part of the edit form. Cells are form inputs (`_cells`, `_cells.rev`, `_cells.<n>.kind|source|_source`, decoded in `form.rs` into `Changes.cells: Vec<CellInput { kind, source, from }>`) and cell actions re-render `#fields` through htmx. `static/js/cells.js` owns cell behaviour in the page; `.cell-output` is contained by CSS so output markup cannot overlay the admin.
- A save is refused when `_cells.rev` is not the revision of the file (`motabhai::admin::notebook_changed`), so results can only be saved onto the notebook they were run against.
- A cell is out of date when its `metadata.motabhai.stale_at` equals its execution count and `stale_outputs` matches a fingerprint of its outputs; `Notebook::clear_leftover_stale` removes both keys.
- The build collects `Build::unfinished` (one entry per notebook file with stale or never-run cells) and the CLI prints the warnings.
- `GET /admin/notebook/output` serves the image files of the notebook on disk, from a small cache in `Site`.
- The admin already streams from server to browser with server-sent events (the build status and the deploy output, `deploy.rs` running child processes and `tokio-stream`), and its scripts already consume them (`js/deploy.js`).
- The admin is served only on loopback, and `admin/guard.rs` refuses foreign `Host`s and cross-site writes.
- `motabhai-server` runs on tokio with axum; the workspace has no WebSocket client. The build crate is synchronous (rayon) and has `ureq`.
- The BDD suite skips `@browser` scenarios without Chromium unless `MOTABHAI_REQUIRE_BROWSER=1`; CI and the container set it. CircleCI runs the non-browser scenarios in the `check` job and the browser ones in a `browser` job of four shards (`MOTABHAI_BROWSER_SHARD=i/n`), so `@browser @jupyter` scenarios need Jupyter in both jobs. `features/cli/deploy.feature` uses a stand-in server for S3.
- The checks also compile and lint for Windows without running.

## Goals / Non-Goals

**Goals:**

- The browser never talks to Jupyter. Everything the page can cause is one of four narrow, guarded, POST-only actions.
- No Jupyter process exists until the user runs something on a site that turned running on.
- Reuse: one renderer and sanitiser for stored, streamed and build-time outputs; the existing SSE pattern for streaming.

**Non-Goals:**

- Being a Jupyter front end: no completion, inspection, widgets or `input()`.
- Speaking ZeroMQ. Jupyter Server is the only thing that talks to kernels.

## Decisions

### D1. Jupyter Server as a private child; motabhai is its only client

`motabhai-server/src/jupyter.rs` owns a `Jupyter` handle in `Site`'s state:

- **Find.** `[notebook] jupyter` (default `jupyter`) resolved by `NotebookConfig::program` in `motabhai-core`, which `build --execute` uses too: a bare name is looked up on the PATH, a path with a directory in it is relative to the project root and made absolute. Availability is `jupyter server --version` answering 2.x and `jupyter nbconvert --version` succeeding; kernels are `jupyter kernelspec list --json`. A program found is remembered with its kernels for 30 s, then probed again; one not found is not remembered, so installing Jupyter or a kernel needs no restart. (Asking a running server's `GET /api/kernelspecs` was the first plan; re-probing on a short timer is simpler and also covers the time before a server runs.)
- **Start.** On first use: bind a listener to `127.0.0.1:0` to pick a port, drop it, then spawn `jupyter server --no-browser --ServerApp.ip=127.0.0.1 --ServerApp.port=<port> --ServerApp.port_retries=0 --ServerApp.root_dir=<site>/content --ServerApp.allow_origin='' --ServerApp.disable_check_xsrf=False --config=<private dir>/motabhai_config.py`. The token (32 random bytes, hex) is in that config file as `c.IdentityProvider.token` (the Jupyter Server 2 name; `ServerApp.token` is deprecated since 2.0), the file created anew with mode 0600 in a directory made with mode 0700: not on the command line, where other users could read it, and not in the server's environment, which kernels inherit, so a cell printing `os.environ` does not show it. `JUPYTER_TOKEN` and `JUPYTER_TOKEN_FILE` are removed from the child's environment. `JUPYTER_RUNTIME_DIR` (the same private directory) stays in the environment, as Jupyter reads that setting from nowhere else; it names a directory, not a secret. Wait for `GET /api/status` to answer with the token, up to 30 s; stderr is kept in a ring buffer for error reports, scrubbed of the token, the port and the private directory.
- **Stop.** On drop, on the server's shutdown path, when idle (D4), and when the site no longer wants it: any admin page or `status` that loads the site and finds `execute` off, or `jupyter` naming another program than the running one, stops it in the background (stopping runs nothing, so no run key is needed); a run started with another program stops the old server first. Stopping deletes each session through the API (which stops its kernel), then `POST /api/shutdown`, then kills the child's process group after 5 s (Unix: `setsid` at spawn and `killpg`; Windows: the child alone). Kernels are not in that process group (`jupyter_client` starts each in a new session); they exit through the API, or by themselves when the server is gone (ipykernel polls its parent, `JPY_PARENT_PID`). A `kill_on_drop` guard covers panics.
- **Sessions.** One Jupyter session per record key and language, created with `path` set to the record's content file relative to `content/`, so the kernel's working directory is the record's directory. A map of key to session id, kernel id, last-used time and a run lock. The map's lock is held only briefly; making a session (which can take up to a minute while a kernel starts) holds a lock of that notebook's own, so interrupting or restarting another notebook never waits for it. There is no cap on the number of kernels: one per notebook run, until idle.

The loopback HTTP calls use `hyper`'s client, already in the tree under axum; the kernel channel uses `tokio-tungstenite` (new dependency) on `/api/kernels/<id>/channels`.

*Alternatives:* ZeroMQ directly (rejected with the user: a native dependency and all kernel management ours). A transparent proxy of Jupyter's API to the browser (rejected: it would expose the contents API, which writes files, and terminals, which are shells, to any script in the admin's pages; the narrow endpoints expose only "run this code in this notebook's kernel").

### D2. Four endpoints, one event stream

All under the guard, POST only, each taking `key` (and `lang`). `run`, `interrupt` and `restart` also require the **run key**: 32 random bytes in hex, made when the dev server starts (`getrandom`), never logged, rendered as `data-run-key` on the run bar of a notebook's edit page while running is on, and sent back by `run.js` in the `X-Motabhai-Run` header, compared in constant time. A custom header cannot be sent cross-site without a CORS preflight, which the admin never answers with `Access-Control-Allow-*`, and the edit page is same-origin only, so a page of another site (or a request that omits `Origin`, which the guard lets through as a same-origin navigation would be) cannot run code; nor can a local program that has not first read an edit page. Missing or wrong: 403 `not_authorised`, checked right after `execute` (with running off the answer is `not_enabled` without a key, as nothing can run; with running off and a Jupyter still running, `interrupt` and `restart` with the key stop it and answer 204, so a running cell can always be stopped). The key is never kept in drafts or browser storage.

| Endpoint | Body | Answer |
|---|---|---|
| `/admin/notebook/run` | `code`, `cell` (a client-chosen token) | SSE stream until the cell is idle |
| `/admin/notebook/interrupt` | | 204 |
| `/admin/notebook/restart` | | 204 |
| `/admin/notebook/status` (GET) | | JSON: `can_run`, else `reason` and its details |

`run` checks, in order: admin on loopback, `execute = true`, the record exists and is a notebook, Jupyter found, kernel installed; each failure is a JSON problem with a `reason` code the page turns into the spec's messages. It then takes the notebook's run lock (so cells run one at a time per kernel), sends an `execute_request`, and relays the kernel's `iopub` messages for that request as events:

- `output`: `{ index, html, raw }`, where `raw` is the nbformat output object and `html` is `motabhai_render::notebook::render_output(raw, ctx)`, the same sanitised rendering as stored outputs (the function exists since `notebook-posts`); or `{ index, append }`, text added to the end of a stream output sent before;
- `clear` (for `clear_output`), `status` (`running`, then `ok`, `error` or `interrupted` with the execution count), `problem` (kernel died, Jupyter exited, an output too large).

Stream chunks are merged into the previous stream output of the same name, as nbformat stores them, and are not sent one by one: the run collects them and sends what was added at most every 100 ms (and before any other event, and at the end). While all of a stream output's text is plain (no carriage return or control character but `\n` and `\t`) the addition goes as `append`, which the page adds as a text node to the output's `<pre>` and to its raw `text`, so it shows exactly what the stored-output renderer will; otherwise the whole output is sent again, rendered as stored outputs are (so `\r` progress bars show their last state). Sending the whole output on every chunk made a cell printing 3 MB in 3000 lines send 2.26 GB. A stream output keeps at most 1 MiB of text, a run 4 MiB (counted afresh after a `clear`); what is dropped is counted in a last line `… output truncated (N more bytes)`, which is stored with the output. The kernel channel reads messages of at most 32 MiB (tungstenite's `max_message_size` and `max_frame_size`; `MOTABHAI_JUPYTER_MESSAGE_LIMIT` lowers it for scenarios): a larger one ends the run with `problem` `output_too_large`, interrupts the cell and keeps the session and its state. Input prompts are refused by sending `allow_stdin: false`: `input()` raises `StdinNotImplementedError`, an ordinary error output.

A run is `interrupted` only when the kernel's reply says so (`KeyboardInterrupt`, or `abort`), or when a restart or a stop ended it; a cell that finished as Interrupt was pressed is reported as it ended. An Interrupt that arrives after the run took its lock but before its `execute_request` went out is remembered and sent again once the request is out.

Run all is the page calling `run` per cell in order and stopping on `error`; the server needs no queue beyond the lock. Interrupt calls Jupyter's interrupt and the page drops its queue.

### D3. Results live in the form until Save

The page keeps each run's `raw` outputs and execution count and writes them, as JSON, into two hidden inputs the cell template already carries empty: `_cells.<n>.outputs` and `_cells.<n>.execution_count`. `form::decode` puts them on `CellInput { outputs: Option<Vec<Json>>, execution_count }`; `edit::save` replaces the cell's outputs when present, validates their shape (the four nbformat output types, bounded total size of 20 MB per notebook), and removes `stale_at` and `stale_outputs`. `view/cells.rs` shows a cell's posted outputs when the form carries them, in place of the file's, and then neither "Out of date" nor "Not run"; the mark `cells.js` adds while the source differs from `data-original` is cleared by a run and returns when the source is edited after it. Cell actions and the preview carry the inputs along like any other, so a moved cell keeps its fresh outputs and the preview shows them.

Because run-time images are not in the file yet, the admin serves them from the form's own data: `html` references `blob:` URLs the page makes from `raw` for PNG and JPEG, so nothing new is stored on the server between run and save.

`draft.js` excludes `_cells.*.outputs` and `_cells.*.execution_count` from its snapshot (a one-line filter beside the existing `_action` one). So running alone does not make a draft, and the dirty indicator needs an explicit nudge: `run.js` sets a `data-ran` flag the indicator treats as dirty.

*Alternative:* writing outputs to the file as they arrive: contradicts explicit save, and a half-run notebook would be published by the next build.

### D4. Lifetimes

A reaper task wakes each minute: sessions idle for 30 minutes are deleted through Jupyter's API; when none remain for 5 minutes the child is stopped. A kernel that Jupyter reports dead or restarting during a run ends the stream with `problem`; the session is dropped and the next run makes a new one, with a `restarted` note in its first `status` event that the page shows. The times are constants read through one function so scenarios can shorten them with an environment variable (`MOTABHAI_KERNEL_IDLE_SECS`), as the browser harness does for its own timing.

### D5. The page: `run.js`

Attaches to code cells of a form with `data-can-run`. Buttons and shortcuts (Ctrl/Cmd+Enter, Shift+Enter) call `run` with `fetch`, sending the run bar's `data-run-key` in the `X-Motabhai-Run` header (the bar is inside `#fields` and is re-rendered with the key by every swap), and read the SSE body with a stream reader (POST rules out `EventSource`), appending `html` into the cell's output element, which has `aria-live="off"`; a separate status element with `role="status"` announces completion. States are a `data-run-state` attribute on the cell (`waiting`, `running`, `ok`, `error`, `interrupted`), styled in `css/49-run.css`. Output insertion never touches focus or selection. When `can_run` is false the server renders the controls disabled with the reason, so there is no flash of enabled buttons.

After an htmx swap of `#fields` (a cell action), cells are new elements: `run.js` keeps run state keyed by the cell token in the hidden inputs, not by element.

A run that ends with a `problem` (an infrastructure failure, not the code's) stores nothing in the hidden inputs: with no output received the cell is put back as it was before the run (its output element, marks, `data-original`), so a save keeps the file's outputs; outputs that did arrive stay on show but are not stored, and the status says so. Storing whatever had arrived (often nothing) would make the next save erase the cell's outputs.

### D6. `build --execute` uses `nbconvert`, into the cache

For each notebook record to build: `jupyter nbconvert --to notebook --execute --stdout --ExecutePreprocessor.timeout=<timeout> --ExecutePreprocessor.kernel_name=<name> [--allow-errors is not used] <file>`, with the working directory set to the record's directory, capturing stdout as the executed notebook. Cells tagged `raises-exception` are honoured by nbconvert itself. The executed notebook replaces the record's `Value::Notebook` in memory for this build only; the source file is never opened for writing. Executions run in parallel across notebooks with the build's rayon pool, bounded to 4, since each is a Python process.

A non-zero exit is parsed for `CellExecutionError` to find the cell and error name; when parsing fails the whole stderr tail is the message. All notebooks are attempted, problems collected, and the build fails before rendering if any failed. Presence of `jupyter`, `nbconvert` and each needed kernel is checked first.

Executed notebooks are not cached between builds: `--execute` means "run them", and a stale cache would defeat its purpose. Incremental state is keyed on the executed content, so pages whose outputs did not change are not rewritten.

*Alternative:* driving the admin's Jupyter Server path from the build: the build crate is synchronous and has no reason to hold kernels open; nbconvert is the tool for batch execution.

### D7. Testing with and without Jupyter

- **Real Jupyter** for behaviour that is about running: scenarios tagged `@jupyter`, which need `jupyter server`, `nbconvert` and `ipykernel`. Like `@browser`: skipped with one printed line when Jupyter is not found, failing instead when `MOTABHAI_REQUIRE_JUPYTER=1`, which the container and CircleCI (the `check` and `browser` jobs) set after installing Debian's `python3-ipykernel`, `python3-jupyter-server` and `jupyter-nbconvert` (or `pip` in a virtual environment if a package is missing in trixie; the task verifies).
- **On the maintainer's Mac** Jupyter is not installed system-wide: the scenarios find it through `MOTABHAI_JUPYTER`, pointing at a virtual environment made with `uv` under `target/` (task 1.1 records the command in `features/README.md`).
- **A stand-in `jupyter`** for behaviour that is about Jupyter going wrong (`tests/fixtures/fake-jupyter/`: a POSIX shell script selected by `[notebook] jupyter`, which can exit with a message, never answer, or report no kernels), so those scenarios need no Python. Not run on Windows, like the rest of the suite.
- **No Jupyter at all** for the refusals: not enabled, not loopback, foreign origin, wrong method, Markdown record. These assert that no process was started by pointing `jupyter` at a stand-in that writes a marker file when invoked.
- Timing-sensitive scenarios (streaming order, interrupt, idle reaping) use cells that wait on a file the scenario creates rather than on sleeps, where the kernel language allows.

### D8. BDD and guardrails

As the earlier changes: scenarios first with `# spec:` comments, `.coverage-pending`, `scripts/check-specs`; steps in a new file per area; every task's scenarios run by the coordinator before it is ticked; an independent report-only review before the final gate (the review of `notebook-posts` found two high-severity defects every per-task check had missed). Added here: a dedicated security review task over D1 to D3 before merge, and a scenario group that is the security requirements verbatim (the refusals of D7), which must stay green on every later change.

## Risks / Trade-offs

- [The admin can execute code: a flaw in the guard or the enablement checks is remote code execution from a web page] → Checks at the top of every endpoint in one function, refusals as scenarios that also assert no process started, token never leaves the server, POST only, loopback only, per-site opt-in, security review task, and no generic proxy.
- [Orphaned Jupyter or kernel processes after a crash] → Process group kill on drop and on shutdown, `kill_on_drop`, and Jupyter's own `shutdown_no_activity_timeout` set as a backstop so an orphan exits by itself.
- [`build --execute` stopped by SIGTERM to `motabhai` alone left `nbconvert` and its kernel running (Ctrl-C reaches the whole process group)] → Each `nbconvert` is started through `/bin/sh`, which runs it in the background with its standard input closed and holds a pipe from `motabhai` (its standard input) that only `motabhai` writes to: when `motabhai` ends in any way, SIGTERM or SIGKILL included, the pipe closes and the shell sends `nbconvert` SIGTERM; its kernel exits by itself when its parent is gone. No signal handler and no new dependency (the workspace forbids `unsafe`, and the build crate has no async runtime). Unix only; on Windows the children are not watched (untested, like the rest).
- [Code in a cell runs as the user] → It can do anything the user can, including reading Jupyter's private files (the token is in them) and talking to that Jupyter. Keeping the token out of the environment only keeps it out of outputs printed by accident; it is not a boundary, and none is claimed.
- [Other local users] → Jupyter listens on a loopback TCP port, so other users of the machine can reach it, though not without the token. A follow-up could serve Jupyter on a Unix socket in the private directory (`ServerApp.sock`) and remove the port altogether; not done here (the port is still chosen by binding `127.0.0.1:0` and letting it go).
- [Many notebooks run in one session] → There is no cap on the number of kernels: each notebook run gets one, until it has been idle for 30 minutes. Noted; not capped.
- [Jupyter Server's startup options or API differ across versions] → Supported: Jupyter Server 2.x; the version is read at startup and an older one is reported as "not found: needs Jupyter Server 2". The options used are in one function.
- [Debian's Jupyter packages are old, missing, or pull a large tree into the CI image] → Task 1.2 measures the image size and time; the fallback is a pinned `pip install` into a virtual environment in the image.
- [Large outputs in hidden form inputs make saves and htmx swaps heavy] → Bounded at 20 MB per notebook with a clear problem; images stay base64 only until save, as they are in the file anyway.
- [`build --execute` makes builds slow and environment-dependent] → It is a flag, off by default, and the docs say when to use it; CI for a site decides for itself.
- [Windows: process groups, signals for interrupt, and no test run] → Interrupt goes through Jupyter's API, not signals; process cleanup is behind `cfg` with a job object; the Windows clippy check must pass; behaviour on Windows is documented as untested in this change.
- [Results that are run but not saved are lost on leaving, and drafts do not keep them] → The unsaved indicator covers runs; the docs say so; re-running is the recovery.

## Migration Plan

Additive and off by default. A site turns it on with `[notebook] execute = true`. Rollback is reverting the branch; notebooks saved with fresh outputs remain valid notebooks.

## Open Questions

- Whether to show elapsed time per cell and keep it in cell metadata (as JupyterLab's `execution` timing does) can be decided after first use.
