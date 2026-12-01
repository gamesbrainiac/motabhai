// The cells of a notebook record's edit page (templates/cells.html,
// design D7): what is specific to cells on top of the editors.
//
// Every cell action is the cell's own submit button, which htmx posts to
// re-render #fields without saving (hx-post, hx-select="#fields"). This
// script never posts anything itself; it only clicks those buttons, asks
// before one of them drops outputs, and looks after the focus and the
// "Out of date" mark:
//
// - Keyboard. With the focus in a cell's editor, Ctrl/Cmd+Shift+ArrowUp and
//   Ctrl/Cmd+Shift+ArrowDown click the cell's "Move up" and "Move down"
//   buttons (Ctrl and Cmd both, on every system).
// - Focus. A cell action replaces every cell, and with them the focused
//   button or editor, so the action is remembered when its request starts
//   and the focus put back after the swap: into the new cell's editor
//   after an add, into the moved cell after a move (onto its button again
//   when a button was used, into its editor when the keyboard was, with
//   the cursor where it was), into the next cell after a delete, and into
//   the switched cell's editor after a kind switch.
// - Confirmation. "Switch to Markdown" on a code cell that shows outputs
//   asks first in the admin's confirm dialog (js/confirm.js), through
//   htmx's `htmx:confirm` event, since saving the switch drops them. Without
//   this script the switch happens unasked, which is safe: nothing is
//   written until Save.
// - "Out of date". While a code cell's text differs from the source of the
//   file's cell whose outputs it shows (`data-original` on its textarea,
//   rendered by view/cells.rs; after a run, the source that was run, set
//   by js/run.js), its `.cell-output` carries `<span class="tag
//   stale">Out of date</span>`; typing the original back removes it. The server renders the mark too when the form it re-renders
//   already differs from the file (after a cell action or a Restore), and
//   marks `.cell-output[data-stale]` when the file itself says the outputs
//   are out of date: that mark stays whatever is typed.
// - The slash menu of a Markdown cell offers "Code cell": it removes the
//   typed "/code cell" and adds a code cell below, with the cursor in it.
//   Markdown fields outside a notebook do not offer it.
//
// Styled by css/48-cells.css.

import { EditorView } from "../vendor/codemirror.js";
import { feature } from "./features.js";
import { ask } from "./confirm.js";
import { registerSlashItem } from "./editor/slash.js";

/** The cell action a button posts: `{ op, index, kind }` or null. */
function action(button) {
  const match = /^cell-(add|up|down|remove|kind):(-?\d+)(?::(\w+))?$/.exec(button?.value || "");
  return match ? { op: match[1], index: Number(match[2]), kind: match[3] || "" } : null;
}

/** The CodeMirror view of a cell, or null for a raw cell or before it has one. */
function viewOf(cell) {
  const editor = cell?.querySelector(".cm-editor");
  return editor ? EditorView.findFromDOM(editor) : null;
}

/** Focuses the editor of `cell` (its textarea for a raw cell), with the
 *  selection `selection` when given. */
function focusEditor(cell, selection) {
  const view = viewOf(cell);
  if (view) {
    if (selection) {
      const length = view.state.doc.length;
      view.dispatch({
        selection: { anchor: Math.min(selection.anchor, length), head: Math.min(selection.head, length) },
        scrollIntoView: true,
      });
    }
    view.focus();
    return;
  }
  const area = cell?.querySelector("textarea");
  if (area) area.focus();
}

/** Set when a cell's keyboard shortcut clicks its button, so the focus
 *  goes back to the editor rather than the button. */
let byKeyboard = null;

/** Where the focus goes after the swap that answers the request out now. */
let intent = null;

document.addEventListener("htmx:beforeRequest", (event) => {
  const button = event.detail?.elt;
  const act = action(button);
  if (!act || !button.closest("#fields")) return;
  const cell = button.closest("section.cell");
  const keyboard = byKeyboard === button ? byKeyboard : null;
  byKeyboard = null;
  const count = document.querySelectorAll("#fields section.cell").length;
  let target = act.index;
  if (act.op === "add") target = act.index + 1;
  else if (act.op === "up") target = act.index - 1;
  else if (act.op === "down") target = act.index + 1;
  else if (act.op === "remove") target = Math.min(act.index, count - 2);
  const view = viewOf(cell);
  intent = {
    target,
    // A move by button keeps the focus on the same button, which is what
    // someone pressing it again wants; anything else goes to the editor.
    button: (act.op === "up" || act.op === "down") && !keyboard ? `cell-${act.op}:` : null,
    selection: (act.op === "up" || act.op === "down" || act.op === "kind") && view
      ? { anchor: view.state.selection.main.anchor, head: view.state.selection.main.head }
      : null,
  };
});

document.addEventListener("htmx:afterRequest", (event) => {
  if (!event.detail?.successful) intent = null;
});

document.addEventListener("htmx:afterSwap", () => {
  const wanted = intent;
  intent = null;
  if (!wanted) return;
  // The editors of the new cells are attached by the features' own
  // afterSwap listener, which runs after this one.
  setTimeout(() => {
    const cells = [...document.querySelectorAll("#fields section.cell")];
    if (!cells.length) {
      document.querySelector("#fields .cells-empty button")?.focus();
      return;
    }
    const cell = cells[Math.max(0, Math.min(wanted.target, cells.length - 1))];
    const button = wanted.button && cell.querySelector(`button[value^="${wanted.button}"]`);
    if (button && !button.disabled) button.focus();
    else focusEditor(cell, wanted.selection);
  }, 0);
});

// The confirmation before a switch to Markdown drops a code cell's outputs.
document.addEventListener("htmx:confirm", (event) => {
  const button = event.detail?.elt;
  const act = action(button);
  if (!act || act.op !== "kind" || act.kind !== "markdown") return;
  const cell = button.closest("section.cell");
  if (!cell || cell.dataset.kind !== "code" || !cell.querySelector(".cell-output")) return;
  event.preventDefault();
  ask(`Switch cell ${act.index + 1} to Markdown? Its output will be removed.`, "Switch").then((yes) => {
    if (yes && button.isConnected) event.detail.issueRequest(true);
    else if (button.isConnected) button.focus();
  });
});

feature("#fields section.cell", (cell) => {
  // The shortcuts that move a cell, from inside its editor.
  cell.addEventListener("keydown", (event) => {
    if (!(event.ctrlKey || event.metaKey) || !event.shiftKey || event.altKey) return;
    if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
    if (!event.target.closest?.(".code-editor, textarea")) return;
    event.preventDefault();
    event.stopPropagation();
    if (event.repeat) return;
    const button = cell.querySelector(`button[value^="cell-${event.key === "ArrowUp" ? "up" : "down"}:"]`);
    if (!button || button.disabled) return;
    byKeyboard = button;
    button.click();
  }, true);

  // The immediate "Out of date" mark.
  const area = cell.querySelector("textarea[data-editor='code']");
  if (!area || cell.dataset.kind !== "code") return;
  area.addEventListener("input", () => markStale(cell));
  markStale(cell);
});

/** Puts the "Out of date" mark on the output of a code cell while its text
 *  differs from the source that produced the output (`data-original` on
 *  its textarea, which js/run.js changes after a run), and takes it off
 *  otherwise. Nothing happens for a cell without an output, or whose output
 *  the file marks out of date (`data-stale`). */
export function markStale(cell) {
  const output = cell.querySelector(".cell-output");
  const area = cell.querySelector("textarea[data-editor='code']");
  if (!output || !area || cell.dataset.kind !== "code") return;
  if (output.hasAttribute("data-stale")) return;
  const original = area.dataset.original ?? area.defaultValue;
  let mark = output.querySelector(":scope > .tag.stale");
  if (area.value !== original && !mark) {
    mark = document.createElement("span");
    mark.className = "tag stale";
    mark.textContent = "Out of date";
    output.prepend(mark);
  } else if (area.value === original && mark) {
    mark.remove();
  }
}

// "Code cell" in the slash menu of a notebook's Markdown cells.
registerSlashItem({
  label: "Code cell",
  aliases: [],
  when: (view) => !!view.dom.closest("section.cell[data-kind='markdown']"),
  apply: (view, from, to) => {
    // The command goes, and with it its line when it was alone on it.
    const line = view.state.doc.lineAt(from);
    let start = from;
    let end = to;
    if (from === line.from && to === line.to) {
      if (line.number > 1) start = line.from - 1;
      else if (line.to < view.state.doc.length) end = line.to + 1;
    }
    view.dispatch({
      changes: { from: start, to: end, insert: "" },
      selection: { anchor: start },
      userEvent: "input.complete",
    });
    const button = view.dom.closest("section.cell")?.querySelector("button[value^='cell-add:'][value$=':code']");
    button?.click();
  },
});
