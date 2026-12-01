// Running a notebook's code cells from its edit page (design D2, D3 and D5
// of the notebook-execution change; templates/cells.html renders the
// controls, admin/execute.rs answers the requests).
//
// Nothing runs unless the person asks: Run on a cell, Ctrl/Cmd+Enter in a
// code cell (Shift+Enter also moves the focus to the next cell), Run all.
// Nothing here runs on load, on a swap, on Restore or on Save.
//
// - A run is `POST /admin/notebook/run?key=<key>` with the cell's text as
//   `code` and its token as `cell`, and the run bar's `data-run-key` in
//   the `X-Motabhai-Run` header (as are interrupt and restart; the key is
//   read from the bar each time, never stored). The answer is an event
//   stream, read with `fetch` and a stream reader (frames may be split
//   anywhere): `status` running (the cell's previous outputs go),
//   `output` (an index seen before replaces that output; with `append`,
//   text added to the end of a stream output, put in as text), `clear`,
//   the final `status` (ok, error or interrupted), or `problem`, which
//   ends it. A refusal is JSON (`reason`, `message`); the page's own error
//   pages are read with toast.js's `reason`.
// - `html` of an output is the server's sanitised rendering and the only
//   markup inserted; everything else (messages, error names) goes in as
//   text. Its images are `src="nb-<hash>.png|jpg"`, file names that exist
//   nowhere yet: they become `blob:` addresses made from the output's own
//   base64 data, revoked when the output is replaced or cleared.
// - When a run ends with a final status its outputs, in index
//   order, go as JSON into the cell's hidden `_cells.<n>.outputs`, its
//   execution count into `.execution_count` and the code that ran into
//   `.ran_source`, each with an `input` event; the textarea's
//   `data-original` becomes that code, so the "Out of date" mark of
//   cells.js comes back when the text is edited afterwards (and a save
//   records it, through `ran_source`). The form gets `data-ran`, which
//   draft.js counts as unsaved changes without keeping a draft of it. A
//   run ended by a `problem` (Jupyter or the kernel failed, not the code)
//   stores nothing: with no output yet the cell is put back as it was
//   before the run (its outputs, marks and hidden inputs), and outputs
//   that did arrive are shown but not kept, which the status says.
// - States are `data-run-state` on the cell's section (`waiting`,
//   `running`, `ok`, `error`, `interrupted`) and a visible mark in its head
//   ("Waiting", "Running", "Finished", "Failed", "Interrupted"), with the
//   execution count as `[n]`. Endings are announced in the run bar's
//   `role="status"` element ("Cell 2 finished", "Cell 2 failed:
//   ZeroDivisionError", "Run all stopped at cell 2", "The kernel was
//   restarted"); problems and refusals are shown, as text, in its
//   `.run-message`.
// - Run all queues every code cell with text, top to bottom, the later ones
//   `waiting`; it stops at the first that does not finish, leaving the
//   later cells as they were. Interrupt (enabled only while something runs
//   or waits) interrupts the running cell and drops the queue. Restart asks
//   first in the admin's dialog (confirm.js), drops the queue and restarts
//   the kernel; outputs on the page stay.
// - Cell actions and Restore replace #fields, and every cell with it, so
//   nothing is kept on elements: runs are kept by the cell's token, the
//   hidden `_cells.<n>.token` that every re-render carries as posted (a new
//   cell gets one here). After a swap a cell finds its run again by token:
//   a run in progress paints its outputs (and images) back, a finished one
//   keeps the outputs the server re-rendered from the hidden inputs and
//   gets its state back.
// - Output arriving never moves the focus or the selection.
//
// Styled by css/49-run.css.

import { EditorView } from "../vendor/codemirror.js";
import { feature } from "./features.js";
import { ask } from "./confirm.js";
import { reason } from "./toast.js";
import { markStale } from "./cells.js";

const LABELS = {
  waiting: "Waiting",
  running: "Running",
  ok: "Finished",
  error: "Failed",
  interrupted: "Interrupted",
};

/** What the page knows of each cell's run, by token: `{ state, previous,
 *  started, source, outputs: [{ raw, html, urls }], count }`. */
const runs = new Map();
/** Tokens waiting to run, in order. */
let queue = [];
/** The token of the cell running now, or null. */
let current = null;
/** Whether the queue is a Run all, which stops at the first failure. */
let all = false;
/** The status and message last shown, put back when the run bar is
 *  rendered again. */
let lastStatus = "";
let lastMessage = null;

function bar() {
  return document.querySelector("#fields .run-bar");
}

function canRun() {
  return bar()?.dataset.canRun === "true";
}

/** The headers of a request to a run endpoint: the run key of the page. */
function keyHeaders() {
  const key = bar()?.dataset.runKey;
  return key ? { "X-Motabhai-Run": key } : {};
}

/** The run endpoint `name` for the record the edit form is for. */
function endpoint(name) {
  const form = bar()?.closest("form");
  const action = new URL(form?.getAttribute("action") || location.href, location.href);
  const url = new URL(`notebook/${name}`, action);
  url.search = "";
  url.searchParams.set("key", action.searchParams.get("key") || "");
  return url;
}

function freshToken() {
  if (globalThis.crypto?.randomUUID) return crypto.randomUUID();
  return `${Date.now().toString(36)}-${Math.random().toString(36).slice(2)}`;
}

function tokenInput(cell) {
  return cell.querySelector(":scope > input[name$='.token']");
}

/** The cell's token, giving it one when it has none. */
function tokenOf(cell) {
  const input = tokenInput(cell);
  if (!input) return null;
  if (!input.value) input.value = freshToken();
  return input.value;
}

function cellOf(token) {
  for (const input of document.querySelectorAll("#fields section.cell > input[name$='.token']")) {
    if (input.value === token) return input.closest("section.cell");
  }
  return null;
}

/** The cell's position as people count. */
function numberOf(cell) {
  return [...document.querySelectorAll("#fields section.cell")].indexOf(cell) + 1;
}

function sourceArea(cell) {
  return cell.querySelector("textarea[name$='.source']");
}

function record(token) {
  let run = runs.get(token);
  if (!run) {
    run = { state: null, previous: null, started: false, source: "", outputs: [], count: null };
    runs.set(token, run);
  }
  return run;
}

// What the page shows.

function announce(text) {
  lastStatus = text;
  const status = bar()?.querySelector(".run-status");
  if (status) status.textContent = text;
}

/** Shows `text` under the run bar; `kind` is "problem" or "note"; null
 *  hides it. */
function say(text, kind = "problem") {
  lastMessage = text === null ? null : { text, kind };
  const element = bar()?.querySelector(".run-message");
  if (!element) return;
  element.hidden = text === null;
  element.textContent = text ?? "";
  element.className = `run-message ${kind}`;
}

function syncControls() {
  const interrupt = bar()?.querySelector(".run-interrupt");
  if (interrupt) interrupt.disabled = !canRun() || (current === null && queue.length === 0);
}

/** Shows the state of `run` on `cell`. */
function paintState(cell, run) {
  const head = cell.querySelector(".cell-head");
  let mark = head?.querySelector(".run-state");
  let count = head?.querySelector(".run-count");
  if (run.state) cell.dataset.runState = run.state;
  else delete cell.dataset.runState;
  if (!head) return;
  if (!run.state) {
    mark?.remove();
  } else {
    if (!mark) {
      mark = document.createElement("span");
      mark.className = "tag run-state";
      head.querySelector(".cell-run")?.after(mark);
    }
    mark.textContent = LABELS[run.state];
  }
  const shown = run.started && run.count !== null && run.count !== undefined;
  if (!shown) {
    count?.remove();
  } else {
    if (!count) {
      count = document.createElement("span");
      count.className = "run-count";
      (mark || head.querySelector(".cell-run"))?.after(count);
    }
    count.textContent = `[${run.count}]`;
    count.title = "Execution count";
  }
  const output = cell.querySelector(".cell-output");
  if (output) output.setAttribute("aria-busy", String(run.state === "running"));
}

/** The base64 data of `raw` for an image of the extension `ext`. */
function imageData(raw, ext) {
  const mime = ext === "png" ? "image/png" : "image/jpeg";
  const value = raw?.data?.[mime];
  const text = Array.isArray(value) ? value.join("") : value;
  return typeof text === "string" ? [mime, text.replace(/\s+/g, "")] : null;
}

/** The nodes of one output: its sanitised `html`, with its image files
 *  turned into `blob:` addresses (kept in `output.urls`). */
function outputNodes(output) {
  const template = document.createElement("template");
  template.innerHTML = output.html || "";
  // Text appended to a stream output since its HTML was sent.
  if (output.extra) template.content.querySelector("pre")?.append(output.extra);
  output.urls = output.urls || [];
  for (const image of template.content.querySelectorAll("img[src]")) {
    const match = /^nb-[0-9a-f]+\.(png|jpe?g)$/i.exec(image.getAttribute("src"));
    if (!match) continue;
    const found = imageData(output.raw, match[1].toLowerCase() === "png" ? "png" : "jpg");
    if (!found) continue;
    try {
      const bytes = Uint8Array.from(atob(found[1]), (c) => c.charCodeAt(0));
      const url = URL.createObjectURL(new Blob([bytes], { type: found[0] }));
      output.urls.push(url);
      image.src = url;
    } catch {
      // Not base64: the image stays broken, as the stored one would.
    }
  }
  return template.content;
}

function revoke(output) {
  for (const url of output?.urls || []) URL.revokeObjectURL(url);
  if (output) output.urls = [];
}

/** The output element of `cell`, made in the shape the server renders when
 *  the cell has none. */
function outputElement(cell, make) {
  let output = cell.querySelector(".cell-output");
  if (!output && make) {
    output = document.createElement("div");
    output.className = "cell-output";
    output.setAttribute("role", "region");
    const after = cell.querySelector(":scope > .cell-state, :scope > .problem");
    cell.insertBefore(output, after);
  }
  if (output) {
    output.setAttribute("aria-label", `Output of cell ${numberOf(cell)}`);
    output.setAttribute("aria-live", "off");
  }
  return output;
}

/** Paints output `index` of `run` into `cell`, or every output when
 *  `index` is null. */
function paintOutputs(cell, run, index = null) {
  const has = run.outputs.some((o) => o && o.html);
  let output = outputElement(cell, has);
  if (!output) return;
  output.removeAttribute("data-stale");
  if (index === null) {
    output.replaceChildren();
    run.outputs.forEach((o, i) => {
      if (o) {
        revoke(o);
        output.append(wrapper(i, o));
      }
    });
  } else {
    const old = output.querySelector(`:scope > .run-output[data-index="${index}"]`);
    const fresh = wrapper(index, run.outputs[index]);
    if (old) old.replaceWith(fresh);
    else output.append(fresh);
  }
  if (!output.querySelector(":scope > .run-output > *")) {
    output.remove();
    return;
  }
  markStale(cell);
}

function wrapper(index, output) {
  const element = document.createElement("div");
  element.className = "run-output";
  element.dataset.index = String(index);
  element.append(outputNodes(output));
  return element;
}

/** Shows `run` on its cell again (after a swap made the cell anew). */
function paint(token) {
  const run = runs.get(token);
  const cell = cellOf(token);
  if (!run || !cell) return;
  paintState(cell, run);
  if (run.started && (run.state === "running" || run.inFlight)) {
    cell.querySelector(":scope > .cell-state")?.remove();
    const area = sourceArea(cell);
    if (area) area.dataset.original = run.source;
    paintOutputs(cell, run);
  }
}

// Running.

/** Queues the cells of `tokens`, skipping any already queued or running. */
function enqueue(tokens, asAll) {
  if (!canRun()) return;
  if (current === null && queue.length === 0) {
    all = asAll;
    say(null);
  } else if (asAll) {
    all = true;
  }
  for (const token of tokens) {
    const run = record(token);
    if (token === current || queue.includes(token)) continue;
    run.previous = run.state;
    run.state = "waiting";
    queue.push(token);
    const cell = cellOf(token);
    if (cell) paintState(cell, run);
  }
  syncControls();
  pump();
}

/** Drops the queue, putting the waiting cells back as they were. */
function dropQueue() {
  for (const token of queue) {
    const run = runs.get(token);
    if (!run) continue;
    run.state = run.previous;
    const cell = cellOf(token);
    if (cell) paintState(cell, run);
  }
  queue = [];
  all = false;
  syncControls();
}

async function pump() {
  if (current !== null) return;
  while (queue.length) {
    const token = queue.shift();
    current = token;
    syncControls();
    let ended;
    try {
      ended = await runOne(token);
    } catch {
      ended = { state: "error", text: "the run could not be read" };
    }
    current = null;
    if (ended.state !== "ok" && all) {
      const cell = cellOf(token);
      const where = cell ? ` Run all stopped at cell ${numberOf(cell)}.` : " Run all stopped.";
      dropQueue();
      announce(`${ended.text}.${where}`);
    } else if (all && queue.length === 0) {
      all = false;
      announce("Run all finished");
    } else if (ended.text) {
      announce(ended.text);
    }
  }
  syncControls();
}

/** Reads the event stream of `response`, giving `{ name, data }` frames. */
async function* frames(response) {
  const reader = response.body.pipeThrough(new TextDecoderStream()).getReader();
  let buffer = "";
  let name = "";
  let data = [];
  for (;;) {
    const { value, done } = await reader.read();
    if (done) break;
    buffer += value;
    for (;;) {
      const at = buffer.search(/[\r\n]/);
      if (at < 0) break;
      // A "\r" at the very end may be the first half of "\r\n".
      if (buffer[at] === "\r" && at + 1 === buffer.length) break;
      const line = buffer.slice(0, at);
      buffer = buffer.slice(at + (buffer[at] === "\r" && buffer[at + 1] === "\n" ? 2 : 1));
      if (line === "") {
        if (data.length) yield { name: name || "message", data: data.join("\n") };
        name = "";
        data = [];
        continue;
      }
      if (line.startsWith(":")) continue;
      const colon = line.indexOf(":");
      const field = colon < 0 ? line : line.slice(0, colon);
      let text = colon < 0 ? "" : line.slice(colon + 1);
      if (text.startsWith(" ")) text = text.slice(1);
      if (field === "event") name = text;
      else if (field === "data") data.push(text);
    }
  }
}

/** Runs the cell of `token`; resolves to how it ended, `{ state, text }`
 *  with `text` the announcement. */
async function runOne(token) {
  const run = record(token);
  const cell = cellOf(token);
  const area = cell && sourceArea(cell);
  const code = area?.value ?? "";
  if (!cell || !code.trim()) {
    run.state = run.previous;
    if (cell) paintState(cell, run);
    return { state: "ok", text: "" };
  }
  const name = () => {
    const now = cellOf(token);
    return now ? `Cell ${numberOf(now)}` : "A cell";
  };
  run.state = "running";
  run.inFlight = true;
  paintState(cell, run);
  let response;
  try {
    response = await fetch(endpoint("run"), {
      method: "POST",
      headers: keyHeaders(),
      body: new URLSearchParams({ code, cell: token }),
    });
  } catch {
    return refuse(token, "The admin could not reach the server. Is motabhai serve still running?", name);
  }
  const type = response.headers.get("content-type") || "";
  if (!response.ok || !type.startsWith("text/event-stream")) {
    const body = await response.text().catch(() => "");
    let message;
    try {
      message = JSON.parse(body).message;
    } catch {
      message = null;
    }
    return refuse(token, message || reason(body, response.status), name);
  }
  let ending = null;
  for await (const frame of frames(response)) {
    let data;
    try {
      data = JSON.parse(frame.data);
    } catch {
      continue;
    }
    ending = handle(token, code, frame.name, data, name);
    if (ending) break;
  }
  if (!ending) ending = problem(token, "The run ended without a result.", name);
  return ending;
}

/** A run refused before it started: nothing ran, the outputs stay. */
function refuse(token, message, name) {
  const run = record(token);
  run.state = "error";
  run.inFlight = false;
  const cell = cellOf(token);
  if (cell) paintState(cell, run);
  say(message, "problem");
  return { state: "error", text: `${name()} did not run: ${message}` };
}

/** A run that ended with a problem: nothing is stored. With no output,
 *  the cell is put back as it was before the run; outputs that arrived
 *  stay on show, not kept. */
function problem(token, message, name) {
  say(message, "problem");
  const run = record(token);
  const before = run.before;
  const got = run.outputs.some(Boolean);
  run.state = "error";
  run.inFlight = false;
  run.before = null;
  const cell = cellOf(token);
  if (!got && before) {
    run.outputs = before.outputs;
    run.count = before.count;
    run.started = before.started;
    run.source = before.source;
    if (cell) {
      cell.querySelector(".cell-output")?.remove();
      cell.querySelector(":scope > .cell-state")?.remove();
      // Where the page puts them: last, before the cell's problems.
      const anchor = cell.querySelector(":scope > .problem");
      if (before.state) cell.insertBefore(before.state, anchor);
      if (before.output) cell.insertBefore(before.output, before.state ?? anchor);
      const area = sourceArea(cell);
      if (area) {
        if (before.original === undefined) delete area.dataset.original;
        else area.dataset.original = before.original;
      }
      markStale(cell);
    }
  } else if (before) {
    for (const output of before.outputs) revoke(output);
  }
  if (cell) paintState(cell, run);
  if (got) {
    return {
      state: "error",
      text: `${name()} failed: ${message} What it printed is shown but not kept: run it again to keep its outputs`,
    };
  }
  return { state: "error", text: `${name()} failed: ${message}` };
}

/** Handles one event of the run of `token`; gives how the run ended when
 *  this event ends it. */
function handle(token, code, event, data, name) {
  const run = record(token);
  if (event === "status" && data.state === "running") {
    const cell = cellOf(token);
    // What to put back if the run ends with a problem.
    run.before = {
      outputs: run.outputs,
      count: run.count,
      started: run.started,
      source: run.source,
      output: cell?.querySelector(".cell-output")?.cloneNode(true) ?? null,
      state: cell?.querySelector(":scope > .cell-state")?.cloneNode(true) ?? null,
      original: cell ? sourceArea(cell)?.dataset.original : undefined,
    };
    run.outputs = [];
    run.count = null;
    run.started = true;
    run.source = code;
    if (data.restarted) say("The kernel was restarted: what earlier runs defined is gone.", "note");
    if (cell) {
      cell.querySelector(":scope > .cell-state")?.remove();
      const area = sourceArea(cell);
      if (area) area.dataset.original = code;
      paintOutputs(cell, run);
      paintState(cell, run);
    }
    return null;
  }
  if (event === "output" && Number.isInteger(data.index) && typeof data.append === "string") {
    const output = run.outputs[data.index];
    if (!output || output.raw?.output_type !== "stream") return null;
    const text = output.raw.text;
    output.raw.text = (Array.isArray(text) ? text.join("") : text || "") + data.append;
    output.extra = (output.extra || "") + data.append;
    const pre = cellOf(token)?.querySelector(
      `.cell-output > .run-output[data-index="${data.index}"] pre`,
    );
    if (pre) pre.append(data.append);
    return null;
  }
  if (event === "output" && Number.isInteger(data.index) && data.index >= 0) {
    revoke(run.outputs[data.index]);
    run.outputs[data.index] = { raw: data.raw, html: typeof data.html === "string" ? data.html : "" };
    const cell = cellOf(token);
    if (cell) paintOutputs(cell, run, data.index);
    return null;
  }
  if (event === "clear") {
    for (const output of run.outputs) revoke(output);
    run.outputs = [];
    const cell = cellOf(token);
    if (cell) paintOutputs(cell, run);
    return null;
  }
  if (event === "status" && ["ok", "error", "interrupted"].includes(data.state)) {
    const count = Number.isInteger(data.execution_count) ? data.execution_count : null;
    finish(token, data.state, count);
    if (data.state === "ok") return { state: "ok", text: `${name()} finished` };
    if (data.state === "error") {
      const error = run.outputs.find((o) => o?.raw?.output_type === "error");
      const ename = typeof error?.raw?.ename === "string" ? error.raw.ename : "";
      return { state: "error", text: ename ? `${name()} failed: ${ename}` : `${name()} failed` };
    }
    if (data.reason === "restarted") {
      return { state: "interrupted", text: `${name()} was stopped: the kernel was restarted` };
    }
    return { state: "interrupted", text: `${name()} was interrupted` };
  }
  if (event === "problem") {
    const message = typeof data.message === "string" ? data.message : "The run failed.";
    return problem(token, message, name);
  }
  return null;
}

/** Ends the run of `token` in `state`, putting its results in the form. */
function finish(token, state, count) {
  const run = record(token);
  run.state = state;
  run.count = count;
  run.inFlight = false;
  for (const output of run.before?.outputs || []) revoke(output);
  run.before = null;
  const cell = cellOf(token);
  if (!cell) return;
  paintState(cell, run);
  if (!run.started) return;
  const outputs = run.outputs.filter(Boolean).map((o) => o.raw);
  const set = (sub, value) => {
    const input = cell.querySelector(`:scope > input[name$='.${sub}']`);
    if (!input) return;
    input.value = value;
    input.dispatchEvent(new Event("input", { bubbles: true }));
  };
  const form = cell.closest("form");
  form?.setAttribute("data-ran", "");
  set("outputs", JSON.stringify(outputs));
  set("execution_count", count === null ? "" : String(count));
  set("ran_source", run.source);
  const area = sourceArea(cell);
  if (area) area.dataset.original = run.source;
  markStale(cell);
}

async function post(name) {
  try {
    const response = await fetch(endpoint(name), { method: "POST", headers: keyHeaders() });
    if (response.ok) return true;
    const body = await response.text().catch(() => "");
    let message;
    try {
      message = JSON.parse(body).message;
    } catch {
      message = null;
    }
    say(message || reason(body, response.status), "problem");
  } catch {
    say("The admin could not reach the server. Is motabhai serve still running?", "problem");
  }
  return false;
}

/** Moves the focus into the editor of the cell after `cell`. */
function focusNext(cell) {
  const cells = [...document.querySelectorAll("#fields section.cell")];
  const next = cells[cells.indexOf(cell) + 1];
  if (!next) return;
  const editor = next.querySelector(".cm-editor");
  const view = editor && EditorView.findFromDOM(editor);
  if (view) view.focus();
  else next.querySelector("textarea")?.focus();
}

// Attaching.

feature("#fields .run-bar", (element) => {
  // Put back what the bar said before a swap made it anew.
  if (lastStatus) announce(lastStatus);
  if (lastMessage) say(lastMessage.text, lastMessage.kind);
  syncControls();
  if (element.dataset.canRun !== "true") return;
  element.querySelector(".run-all")?.addEventListener("click", () => {
    const tokens = [...document.querySelectorAll("#fields section.cell[data-kind='code']")]
      .filter((cell) => sourceArea(cell)?.value.trim())
      .map(tokenOf)
      .filter(Boolean);
    enqueue(tokens, true);
  });
  element.querySelector(".run-interrupt")?.addEventListener("click", async () => {
    dropQueue();
    await post("interrupt");
  });
  element.querySelector(".run-restart")?.addEventListener("click", async (event) => {
    const button = event.currentTarget;
    const yes = await ask(
      "Restart the kernel? Everything the cells defined is forgotten, and a running cell is stopped. Outputs on the page stay.",
      "Restart",
    );
    if (!yes) {
      if (button.isConnected) button.focus();
      return;
    }
    dropQueue();
    if (await post("restart")) {
      say(null);
      announce("The kernel was restarted");
    }
    if (button.isConnected) button.focus();
  });
});

feature("#fields section.cell[data-kind='code']", (cell) => {
  const token = tokenOf(cell);
  if (!token) return;
  if (runs.has(token)) paint(token);
  cell.querySelector(".cell-run")?.addEventListener("click", () => {
    const now = tokenOf(cell);
    if (now) enqueue([now], false);
  });
  // Ctrl/Cmd+Enter runs the cell; Shift+Enter runs it and moves on. Both
  // Ctrl and Cmd are bound, on every system.
  cell.addEventListener(
    "keydown",
    (event) => {
      if (event.key !== "Enter" || event.altKey || event.isComposing) return;
      const mod = event.ctrlKey || event.metaKey;
      if (mod === event.shiftKey) return;
      if (!event.target.closest?.(".code-editor")) return;
      if (!canRun()) return;
      event.preventDefault();
      event.stopPropagation();
      if (event.repeat) return;
      const now = tokenOf(cell);
      if (now) enqueue([now], false);
      if (event.shiftKey) focusNext(cell);
    },
    true,
  );
});

// After a swap, runs that ended keep the outputs the server rendered from
// the hidden inputs (as `data:` images): their `blob:` addresses can go.
document.addEventListener("htmx:afterSwap", (event) => {
  if (event.detail?.target?.id !== "fields") return;
  for (const run of runs.values()) {
    if (!run.inFlight) for (const output of run.outputs) revoke(output);
  }
});
