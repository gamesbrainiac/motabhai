// Typing shortcuts for Markdown editors (design D6).
//
// "[] " at the start of a line becomes a task item "- [ ] ", and Enter on
// a fence line that opens a code block nobody has closed yet closes it.
// Each is one transaction after the plain typing, so one undo gives back
// exactly what was typed. Everything else ("# " makes a heading) is just
// Markdown, which live mode draws without any code here.

import {
  EditorView, keymap, Prec, syntaxTree, Transaction,
} from "../../vendor/codemirror.js";

/** Whether `pos` is inside a fenced or indented code block or inline code. */
function inCode(state, pos) {
  for (let n = syntaxTree(state).resolveInner(pos, -1); n; n = n.parent) {
    if (n.name === "FencedCode" || n.name === "CodeBlock" || n.name === "InlineCode") return true;
  }
  return false;
}

/** "[]" then a space at the start of a line (indentation only before it).
 *  The plain space goes in first and the replacement follows as its own
 *  transaction, with a user event that history does not join to typing
 *  (only "input.type" and "delete" are joined), so one undo reverts the
 *  replacement and leaves "[] ". */
const bracketsToTask = EditorView.inputHandler.of((view, from, to, text) => {
  if (text !== " " || from !== to) return false;
  const { state } = view;
  const line = state.doc.lineAt(from);
  if (!/^\s*\[\]$/.test(state.sliceDoc(line.from, from)) || from !== line.to) return false;
  if (inCode(state, from - 1)) return false;
  const open = from - 2;
  view.dispatch({
    changes: { from, insert: " " },
    selection: { anchor: from + 1 },
    userEvent: "input.type",
  });
  view.dispatch({
    changes: { from: open, to: from + 1, insert: "- [ ] " },
    selection: { anchor: open + 6 },
    userEvent: "input.complete",
    annotations: Transaction.addToHistory.of(true),
  });
  return true;
});

/** Enter at the end of an opening fence line nobody has closed: add an
 *  empty line and the closing fence, cursor on the empty line. */
function closeFence(view) {
  const { state } = view;
  const sel = state.selection.main;
  if (!sel.empty || state.selection.ranges.length > 1) return false;
  const line = state.doc.lineAt(sel.head);
  if (sel.head !== line.to) return false;
  const m = /^(\s*)(`{3,}|~{3,})([^`]*)$/.exec(line.text);
  if (!m) return false;
  let node = syntaxTree(state).resolveInner(line.from + m[1].length, 1);
  while (node && node.name !== "FencedCode") node = node.parent;
  if (!node || state.doc.lineAt(node.from).number !== line.number) return false;
  let marks = 0;
  for (let c = node.firstChild; c; c = c.nextSibling) if (c.name === "CodeMark") marks++;
  if (marks !== 1) return false;
  const indent = m[1];
  view.dispatch({
    changes: { from: sel.head, insert: `\n${indent}\n${indent}${m[2]}` },
    selection: { anchor: sel.head + 1 + indent.length },
    userEvent: "input",
    scrollIntoView: true,
  });
  return true;
}

/**
 * The typing shortcuts' extensions (an input handler, and an Enter binding
 * at Prec.high so it runs before Markdown's list continuation).
 * @returns {import("../../vendor/codemirror.js").Extension}
 */
export function input() {
  return [
    bracketsToTask,
    Prec.high(keymap.of([{ key: "Enter", run: closeFence }])),
  ];
}
