// Live task lists: "- [ ]" and "- [x]" drawn as checkboxes that a click or
// Space flips by changing the one character between the brackets, named for
// assistive technology by the item's text. Styled by css/46-live-tasks.css.
//
// The checkbox is always shown, the cursor on the item's line or not: a
// widget that gave way to the raw "[ ]" under the cursor would vanish
// from under a click on the first item of a document, where the cursor
// starts. The raw marker stays reachable in Source mode. Rendering never
// changes the document; only the person's click or Space does, as one
// change of one character (one undo step) that leaves the selection where
// it was.
//
// From the keyboard, Ctrl+Enter (or Cmd+Enter) with the cursor in a task
// item flips that item the same way, so the checkboxes need no mouse and
// no Tab stop of their own. Elsewhere the key is left to the editor
// (CodeMirror's own Mod-Enter inserts a blank line below).

import { Prec, WidgetType, keymap, syntaxTree } from "../../../vendor/codemirror.js";
import { decorateViewport } from "./core.js";
import { renderInline } from "./inline.js";

/** The checkbox standing for a `[ ]` or `[x]` marker. */
class TaskBox extends WidgetType {
  /**
   * @param {boolean} checked
   * @param {string} label The item's text without its inline marks, for
   *   the accessible name.
   */
  constructor(checked, label) {
    super();
    this.checked = checked;
    this.label = label;
  }

  eq(other) {
    return other.checked === this.checked && other.label === this.label;
  }

  toDOM(view) {
    const box = document.createElement("input");
    box.type = "checkbox";
    box.className = "cm-live-task";
    box.tabIndex = 0;
    this.updateDOM(box);
    // The mouse must not move the cursor into the hidden marker.
    box.addEventListener("mousedown", (event) => event.preventDefault());
    box.addEventListener("click", (event) => {
      // The browser's own flip is undone by the redraw from the document.
      event.preventDefault();
      // A click made by Space (detail 0) was already handled on keydown.
      if (event.detail > 0) toggle(view, box);
      else box.checked = this.checked;
    });
    box.addEventListener("keydown", (event) => {
      if (event.key !== " ") return;
      event.preventDefault();
      event.stopPropagation();
      toggle(view, box);
    });
    box.addEventListener("keyup", (event) => {
      if (event.key === " ") event.preventDefault();
    });
    return box;
  }

  /** Keeps the same input, and so its focus, when only its state moves. */
  updateDOM(dom) {
    dom.checked = this.checked;
    dom.setAttribute("aria-label", this.label);
    return true;
  }

  ignoreEvent() {
    return true;
  }
}

/** The change flipping the task marker at `from`, or null when no marker
 *  is there. */
function flip(state, from) {
  const marker = state.sliceDoc(from, from + 3);
  if (!/^\[[ xX]\]$/.test(marker)) return null;
  return { from: from + 1, to: from + 2, insert: marker[1] === " " ? "x" : " " };
}

/** Flips the item `box` stands for: one change, the selection untouched. */
function toggle(view, box) {
  const change = flip(view.state, view.posAtDOM(box));
  if (change) view.dispatch({ changes: change, userEvent: "input.toggle.task" });
}

/** The innermost list item holding `pos`, or null. */
function itemAt(state, pos) {
  const tree = syntaxTree(state);
  for (const side of [1, -1]) {
    for (let node = tree.resolveInner(pos, side); node; node = node.parent) {
      if (node.name === "ListItem") return node;
    }
  }
  return null;
}

/** Ctrl/Cmd+Enter: flips the task item of every cursor that is in one, as
 *  one change (one undo step) that leaves the selection where it was.
 *  False, so the key goes on to the editor, when no cursor is in one. */
function toggleAtCursor(view) {
  const { state } = view;
  const changes = [];
  const done = new Set();
  for (const range of state.selection.ranges) {
    const marker = itemAt(state, range.head)?.getChild("Task")?.getChild("TaskMarker");
    if (!marker || done.has(marker.from)) continue;
    done.add(marker.from);
    const change = flip(state, marker.from);
    if (change) changes.push(change);
  }
  if (!changes.length) return false;
  view.dispatch({ changes, userEvent: "input.toggle.task" });
  return true;
}

/**
 * The live extensions for task items.
 * @returns {import("../../../vendor/codemirror.js").Extension}
 */
export function tasks() {
  return [
    decorateViewport({
      TaskMarker(node, draw) {
        const text = draw.state.sliceDoc(node.from, node.to);
        const line = draw.state.doc.lineAt(node.to);
        // Named by the item's text as shown, its inline marks left out.
        const label = renderInline(draw.state.sliceDoc(node.to, line.to)).textContent
          .replace(/\s+/g, " ").trim();
        const checked = text.toLowerCase() === "[x]";
        draw.replace(node.from, node.to, new TaskBox(checked, label));
        if (checked) draw.line(node.from, "cm-live-task-done");
      },
    }),
    // Ctrl on every system and Cmd on a Mac, both bound explicitly as for
    // the toolbar's shortcuts (editor/core.js), and above CodeMirror's own
    // Mod-Enter.
    Prec.high(keymap.of([
      { key: "Ctrl-Enter", run: toggleAtCursor },
      { key: "Meta-Enter", run: toggleAtCursor },
    ])),
  ];
}
