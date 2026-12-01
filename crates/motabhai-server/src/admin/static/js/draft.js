// Unsaved changes, and drafts kept in the browser.
//
// <form class="editor" data-draft-key="<record key>\n<language>"
// data-revision="<hex>"> is the edit form; the server also renders a hidden
// `[data-unsaved]` indicator (role="status") in its save bar and a hidden
// `[data-draft-banner]` above it. The form has `data-refused` only when it
// answers a refused save of itself, not a refused attachment upload.
//
// - The form's values are its "snapshot": the pairs of `new FormData(form)`
//   (strings only) without `_action` and the `_add.*` flow block pickers.
//   Nor does it hold a notebook code cell's run results
//   (`_cells.<n>.outputs`, `.execution_count`, `.ran_source`) or its
//   `.token`: drafts never keep outputs (see `RUN_INPUT`).
//   The snapshot at attach time is the baseline. The form is edited when its
//   snapshot differs from the baseline other than in a notebook's
//   `_cells.rev` (see `sameEdits`), or when the page is the answer to a
//   refused save (`data-refused`); it is dirty when edited or when a cell
//   was run (`data-ran` on the form, set by js/run.js and gone with the
//   page after a save), so a run alone says "Unsaved changes" but makes no
//   draft. `[data-unsaved]` is unhidden on attach
//   and stays rendered, a live region whose text changes: "Unsaved changes"
//   while dirty, empty while clean (one appearing with its text is not
//   announced).
// - 500 ms after the last change an edited form is written to localStorage
//   under `motabhai:draft:<draft key>` as
//   `{ at, revision, pairs, pending?, saved? }` (`at` in ms since the
//   epoch, `revision` the page's `data-revision`, `pairs` string pairs,
//   `pending` set by a submitted save, `saved` the pairs that save sent when
//   they were not the draft's); an unedited form removes its entry. When an
//   entry cannot be written (storage full), the entry is removed, so an
//   older draft is never offered as if it were the latest.
// - On load, entries older than 30 days, and entries not of that shape, are
//   removed. A `pending` entry is removed if its save evidently landed: the
//   page's revision differs from the entry's (the file changed), or the
//   page shows the values the save sent; otherwise (the save never reached
//   the server) its flag is cleared and it is treated as any other draft.
//   This form's entry is then dropped if it equals the page, and otherwise
//   offered in the banner. Nothing is applied
//   without a click: Restore (see `restore` below) re-renders `#fields` from
//   the draft through the server without saving and leaves the form dirty;
//   Discard removes the entry (focus then moves as after Restore). Editing while the banner shows replaces the
//   old draft with the new edits and removes the banner.
// - A save (the `save` submit button, which Ctrl/Cmd+S clicks) marks the
//   entry `pending`; the page that follows clears it. After a refused save
//   the entry is kept, its flag cleared, and the page is dirty.
//
// Storage may be missing or refuse writes; every access swallows errors and
// the form works as it always did.

import { feature } from "./features.js";
import { read, write } from "./storage.js";
import { toast, reason } from "./toast.js";

const PREFIX = "motabhai:draft:";
/** How long editing must pause before the draft is written. */
const DEBOUNCE = 500;
/** Drafts older than this are forgotten. */
const MAX_AGE = 30 * 24 * 60 * 60 * 1000;

/** The inputs a notebook's code cell carries for the results of a run and
 * the page's name for the cell (js/run.js): not something typed, and never
 * in a draft, so a restored draft shows the file's outputs. */
const RUN_INPUT = /^_cells\.\d+\.(outputs|execution_count|ran_source|token)$/;

/** Whether the pair named `name` belongs in a draft: not the form's action,
 * the flow block pickers, nor a notebook cell's run results. */
function kept(name) {
  return name !== "_action" && !name.startsWith("_add.") && !RUN_INPUT.test(name);
}

/** The values the form would submit, as `[name, value]` string pairs. */
function snapshot(form) {
  return [...new FormData(form)].filter(
    ([name, value]) => typeof value === "string" && kept(name),
  );
}

/** Whether `pairs` is an array of `[name, value]` string pairs. */
function isPairs(pairs) {
  return (
    Array.isArray(pairs) &&
    pairs.every(
      (pair) =>
        Array.isArray(pair) &&
        pair.length === 2 &&
        typeof pair[0] === "string" &&
        typeof pair[1] === "string",
    )
  );
}

/** Whether `entry` is a draft this script can use. */
function isDraft(entry) {
  return (
    entry !== null &&
    typeof entry === "object" &&
    typeof entry.at === "number" &&
    typeof entry.revision === "string" &&
    isPairs(entry.pairs) &&
    (entry.saved === undefined || isPairs(entry.saved))
  );
}

function same(a, b) {
  return JSON.stringify(a) === JSON.stringify(b);
}

/** The name of a notebook form's revision input: which file its cells were
 * read from. It is kept in drafts, so a restored draft is saved against the
 * file it was made from (and refused if that changed), but it is not
 * something the person typed: two snapshots that differ only in it hold the
 * same edits. */
const REVISION_INPUT = "_cells.rev";

/** Whether two snapshots hold the same edits: equal but for the revision
 * input. */
function sameEdits(a, b) {
  const edits = (pairs) => pairs.filter(([name]) => name !== REVISION_INPUT);
  return same(edits(a), edits(b));
}

function forget(key) {
  try {
    localStorage.removeItem(key);
  } catch {
    // Nothing to forget.
  }
}

/** Removes every draft older than MAX_AGE, and every unusable one. */
function prune() {
  try {
    const keys = [];
    for (let i = 0; i < localStorage.length; i++) {
      const key = localStorage.key(i);
      if (key?.startsWith(PREFIX)) keys.push(key);
    }
    for (const key of keys) {
      const entry = read(key);
      if (!isDraft(entry) || Date.now() - entry.at > MAX_AGE) forget(key);
    }
  } catch {
    // Storage is not readable: nothing to prune.
  }
}

function attach(form) {
  const key = PREFIX + form.dataset.draftKey;
  const indicator = form.querySelector("[data-unsaved]");
  const banner = document.querySelector("[data-draft-banner]");
  const refused = form.hasAttribute("data-refused");
  const baseline = snapshot(form);
  let timer = null;

  // What the Restore step needs: `state.offered` is the stored entry the
  // banner offers (null when none), `state.baseline` the page's ORIGINAL
  // snapshot (never changed, so a restored form is dirty), and the two
  // functions below.
  const state = { form, baseline, offered: null, restoring: false, hideBanner, refresh };

  /** Whether the form holds edits a draft keeps. */
  function edited() {
    return refused || !sameEdits(snapshot(form), baseline);
  }

  /** Whether the page has unsaved changes: edits, or the results of a run
   * (`data-ran`, set by js/run.js), which no draft keeps. */
  function dirty() {
    return edited() || form.hasAttribute("data-ran");
  }

  function hideBanner() {
    state.offered = null;
    if (banner) banner.hidden = true;
  }

  /** Writes `entry`, or removes the stale one it was to replace. */
  function keep(entry) {
    if (!write(key, entry)) forget(key);
  }

  function store(pending = false) {
    clearTimeout(timer);
    timer = null;
    const pairs = snapshot(form);
    if (edited()) {
      const entry = { at: Date.now(), revision: form.dataset.revision, pairs };
      if (pending) entry.pending = true;
      keep(entry);
    } else if (state.offered) {
      // An untouched form under the banner must not erase the offer; a save
      // of it says what it sent, so the next page can tell it landed.
      if (pending) keep({ ...state.offered, pending: true, saved: pairs });
    } else {
      forget(key);
    }
  }

  function mark(isDirty) {
    if (indicator) indicator.textContent = isDirty ? "Unsaved changes" : "";
  }

  /** Recomputes the indicator and schedules the draft to be written. */
  function refresh() {
    mark(dirty());
    if (edited() && state.offered) hideBanner();
    clearTimeout(timer);
    timer = setTimeout(store, DEBOUNCE);
  }

  function offer(entry) {
    if (!banner) return;
    state.offered = entry;
    const text = banner.querySelector("[data-draft-text]");
    if (text) {
      const when = new Date(entry.at).toLocaleString(undefined, {
        dateStyle: "medium",
        timeStyle: "short",
      });
      text.textContent = `Unsaved changes from ${when}`;
    }
    const stale = banner.querySelector("[data-draft-stale]");
    if (stale) stale.hidden = entry.revision === form.dataset.revision;
    banner.hidden = false;
    banner
      .querySelector("[data-draft-restore]")
      ?.addEventListener("click", () => restore(state, entry));
    banner.querySelector("[data-draft-discard]")?.addEventListener("click", () => {
      forget(key);
      hideBanner();
      // The Discard button just went with the banner.
      focusForm(form);
    });
  }

  /** The entry stored for this form once a pending save is settled, or null. */
  function settled(entry) {
    if (!entry?.pending) return entry;
    const landed =
      entry.revision !== form.dataset.revision ||
      sameEdits(entry.pairs, baseline) ||
      (entry.saved !== undefined && sameEdits(entry.saved, baseline));
    if (landed) {
      forget(key);
      return null;
    }
    // The save never reached the server: an ordinary draft again.
    const { pending: _pending, saved: _saved, ...draft } = entry;
    keep(draft);
    return draft;
  }

  // On load.
  prune();
  if (indicator) indicator.hidden = false;
  mark(dirty());
  if (refused) {
    // The refused save's draft stays, no longer pending, never offered.
    store();
  } else {
    // prune() removed an unusable entry; check again in case it could not.
    const entry = read(key);
    if (entry !== null && !isDraft(entry)) forget(key);
    const stored = settled(isDraft(entry) ? entry : null);
    if (stored && sameEdits(stored.pairs, baseline)) forget(key);
    else if (stored) offer(stored);
  }

  form.addEventListener("input", refresh);
  form.addEventListener("change", refresh);
  form.addEventListener("submit", (event) => {
    const submitter = event.submitter;
    if (submitter?.name === "_action" && submitter.value === "save") store(true);
  });
  window.addEventListener("pagehide", () => {
    if (timer !== null) store();
  });
  // The flow block buttons replace #fields inside the form.
  document.addEventListener("htmx:afterSwap", () => {
    if (form.isConnected) refresh();
  });
}

// Restore: put the offered draft back into the form, called when Restore
// is clicked with `state` (the module state of this form) and the offered
// `entry` ({ at, revision, pairs }).
//
// The draft's pairs, in their stored order and with their repeated names
// (a checkboxes field sends one pair per value, after its hidden empty
// one), go to the form's action after `_action=restore`, which comes
// first since the server takes the first `_action`; pairs a draft never
// holds (`_action`, `_add.*`) are dropped, so Restore can never save. The server
// re-renders the edit page from them without saving, as it does for the
// flow block buttons, and ignores fields its model no longer has. The
// request is a `fetch` with a URLSearchParams body, since `htmx.ajax`'s
// `values` is an object and cannot say how pairs are ordered; the answer's
// `#fields` then replaces the form's with `htmx.swap`, as the block
// buttons' `hx-select="#fields" hx-swap="outerHTML"` do, so htmx processes
// the new markup and fires `htmx:afterSwap`: features attach to the new
// elements, editors are rebuilt from the new textareas, the preview asks
// for a new render and this form's `refresh` runs.
//
// The baseline stays the page's original snapshot, so the restored form is
// dirty: "Unsaved changes" shows and the draft is stored again with a fresh
// time and the page's current revision (`data-revision` is on the form,
// outside `#fields`): restoring over a stale page is the choice the banner
// warned about, so the draft is now based on the page it was put onto.
// The banner goes and focus moves to the body editor, or else the first
// field, instead of falling to <body> with the vanished Restore button.
//
// One request at a time: further clicks are ignored while one is out, and
// the button is enabled again however the attempt ends. If
// the request fails, or the form was edited while it was out, nothing is
// swapped; a failure leaves the form and the banner as they were and says
// why in a toast.
async function restore(state, entry) {
  const { form } = state;
  if (state.restoring) return;
  const fields = form.querySelector("#fields");
  if (!fields || typeof htmx === "undefined") {
    toast("The draft could not be restored: the page is not ready.", "error");
    return;
  }
  state.restoring = true;
  const button = document.querySelector("[data-draft-restore]");
  if (button) button.disabled = true;
  try {
    const before = snapshot(form);
    // The action goes first and the draft's own `_action` or `_add.*`
    // pairs, which a draft never holds, are dropped: Restore never saves.
    const body = new URLSearchParams([["_action", "restore"]]);
    for (const [name, value] of entry.pairs) {
      if (kept(String(name))) body.append(String(name), String(value));
    }
    let response;
    let html;
    try {
      response = await fetch(form.action, { method: "POST", body });
      html = await response.text();
    } catch {
      toast("The admin could not reach the server. Is motabhai serve still running?", "error");
      return;
    }
    if (!response.ok) {
      toast(reason(html, response.status), "error");
      return;
    }
    const restored = new DOMParser().parseFromString(html, "text/html").getElementById("fields");
    if (!restored) {
      toast("The draft could not be restored: the server's answer has no form.", "error");
      return;
    }
    // Typing while the request was out wins over the older draft.
    if (!form.isConnected || !same(snapshot(form), before)) return;
    htmx.swap(fields, restored.outerHTML, { swapStyle: "outerHTML", ignoreTitle: true });
    state.hideBanner();
    state.refresh();
    focusForm(form);
  } catch {
    toast("The draft could not be restored.", "error");
  } finally {
    state.restoring = false;
    if (button) button.disabled = false;
  }
}

/** Focuses the body editor (a notebook's first cell), or else the first
 *  field of the form. */
function focusForm(form) {
  const target =
    form.querySelector("#fields .doc-body textarea[data-editor], #fields section.cell textarea") ||
    [...form.querySelectorAll("#fields input, #fields select, #fields textarea")].find(
      (el) => el.type !== "hidden" && !el.disabled && el.getClientRects().length > 0,
    );
  target?.focus();
}

feature("form.editor[data-draft-key]", attach);
