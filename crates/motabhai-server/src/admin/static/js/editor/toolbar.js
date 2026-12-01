// The Markdown toolbar: the formatting tools (bold, italic, heading, quote,
// code, link, lists, rule), the Source toggle, and the row of buttons that
// runs them.
//
// Each formatting tool is a command over the view that edits the Markdown
// text itself, so what the toolbar does is always visible in the source
// and saved as typed. Tools with a `key` are also bound to Ctrl (and Cmd
// on a Mac) plus that key by editor/core.js.
//
// The Source toggle switches every Markdown editor on the page between
// live and source mode (mode.js). It is a toggle button (aria-pressed is
// "true" in source mode), and every Source button on the page, including
// those of editors attached later, shows the same state.

import { EditorSelection } from "../../vendor/codemirror.js";
import { getMode, setMode, onModeChange } from "./mode.js";

// Toolbar actions. Each takes the view and returns true.

/** Wraps every selection in `mark`, or takes the mark off when it is there. */
function inline(mark, empty = "") {
  return (view) => {
    const doc = view.state.doc;
    view.dispatch(view.state.changeByRange((range) => {
      const n = mark.length;
      const text = doc.sliceString(range.from, range.to);
      const before = doc.sliceString(Math.max(0, range.from - n), range.from);
      const after = doc.sliceString(range.to, Math.min(doc.length, range.to + n));
      if (before === mark && after === mark) {
        return {
          changes: [{ from: range.from - n, to: range.from }, { from: range.to, to: range.to + n }],
          range: EditorSelection.range(range.from - n, range.to - n),
        };
      }
      if (text.length >= 2 * n && text.startsWith(mark) && text.endsWith(mark)) {
        return {
          changes: { from: range.from, to: range.to, insert: text.slice(n, -n) },
          range: EditorSelection.range(range.from, range.to - 2 * n),
        };
      }
      const inner = text || empty;
      return {
        changes: { from: range.from, to: range.to, insert: mark + inner + mark },
        range: EditorSelection.range(range.from + n, range.from + n + inner.length),
      };
    }));
    return true;
  };
}

/** Adds `prefix(i)` to every line the selection touches, or takes it off
 *  when every one of those lines has it. `has` recognises a prefix. */
function linePrefix(prefix, has) {
  return (view) => {
    const { state } = view;
    const lines = [];
    for (const range of state.selection.ranges) {
      let at = state.doc.lineAt(range.from).number;
      const last = state.doc.lineAt(range.to).number;
      for (; at <= last; at++) {
        if (!lines.includes(at)) lines.push(at);
      }
    }
    const all = lines.map((n) => state.doc.line(n));
    const off = all.every((l) => has(l.text));
    view.dispatch({
      changes: all.map((line, i) => {
        if (off) {
          const match = has(line.text);
          return { from: line.from, to: line.from + match[0].length };
        }
        return { from: line.from, insert: prefix(i) };
      }),
    });
    return true;
  };
}

function link(view) {
  const range = view.state.selection.main;
  const text = view.state.doc.sliceString(range.from, range.to);
  const label = text || "text";
  const insert = `[${label}](url)`;
  const urlFrom = range.from + label.length + 3;
  view.dispatch({
    changes: { from: range.from, to: range.to, insert },
    selection: { anchor: urlFrom, head: urlFrom + 3 },
  });
  return true;
}

function codeBlock(view) {
  const { state } = view;
  const range = state.selection.main;
  const first = state.doc.lineAt(range.from);
  const last = state.doc.lineAt(range.to);
  view.dispatch({
    changes: [
      { from: first.from, insert: "```\n" },
      { from: last.to, insert: "\n```" },
    ],
    selection: { anchor: first.from + 4 },
  });
  return true;
}

function rule(view) {
  const line = view.state.doc.lineAt(view.state.selection.main.to);
  view.dispatch({
    changes: { from: line.to, insert: "\n\n---\n" },
    selection: { anchor: line.to + 6 },
  });
  return true;
}

/** Switches every Markdown editor between live and source mode. */
function toggleSource() {
  setMode(getMode() === "source" ? "live" : "source");
  return true;
}

const bold = inline("**", "bold");
const italic = inline("*", "italic");

/**
 * The toolbar's tools in order, with "sep" where a separator goes. Each
 * tool is `{ name, label, run, key?, pressed? }`: `name` is the button's
 * accessible name and title, `label` its text, `run(view)` the command,
 * `key` the letter bound with Ctrl and Cmd, and `pressed()`, for a toggle,
 * whether it is on (its button's aria-pressed, refreshed on every change
 * of mode).
 */
export const tools = [
  { name: "Bold", label: "B", run: bold, key: "b" },
  { name: "Italic", label: "I", run: italic, key: "i" },
  { name: "Heading", label: "H", run: linePrefix(() => "# ", (t) => t.match(/^#{1,6} /)) },
  { name: "Quote", label: "❝", run: linePrefix(() => "> ", (t) => t.match(/^> ?/)) },
  { name: "Inline code", label: "<>", run: inline("`", "code") },
  { name: "Code block", label: "{ }", run: codeBlock },
  "sep",
  { name: "Link", label: "🔗", run: link, key: "Shift-k" },
  { name: "Bulleted list", label: "•", run: linePrefix(() => "- ", (t) => t.match(/^[-*+] /)) },
  { name: "Numbered list", label: "1.", run: linePrefix((i) => `${i + 1}. `, (t) => t.match(/^\d+\. /)) },
  { name: "Horizontal rule", label: "―", run: rule },
  "sep",
  { name: "Source", label: "Source", run: toggleSource, pressed: () => getMode() === "source" },
];

/** Every toggle button on the page, with its tool. Buttons whose toolbar
 *  has left the page are dropped by forgetToggles. */
const toggles = new Map();

onModeChange(() => {
  forgetToggles();
  for (const [button, tool] of toggles) button.setAttribute("aria-pressed", String(tool.pressed()));
});

/** Drops the toggle buttons that have left the page (core.js calls this
 *  when htmx swaps editors out). */
export function forgetToggles() {
  for (const button of toggles.keys()) {
    if (!button.isConnected) toggles.delete(button);
  }
}

/**
 * Builds the toolbar element for a Markdown editor's `view`: one button
 * per tool, which runs it and gives the focus back to the editor (except
 * a toggle worked from the keyboard, which keeps the focus so it can be
 * pressed again). With `source` false there is no Source button, nor the
 * separator before it: for an editor that is always in source mode.
 * @returns {HTMLElement}
 */
export function toolbar(view, source = true) {
  const bar = document.createElement("div");
  bar.className = "editor-toolbar";
  bar.setAttribute("role", "toolbar");
  bar.setAttribute("aria-label", "Formatting");
  const shown = source ? tools : tools.slice(0, tools.findIndex((t) => t.name === "Source") - 1);
  for (const tool of shown) {
    if (tool === "sep") {
      const sep = document.createElement("span");
      sep.className = "sep";
      sep.setAttribute("aria-hidden", "true");
      bar.append(sep);
      continue;
    }
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = tool.label;
    button.title = tool.name;
    button.setAttribute("aria-label", tool.name);
    if (tool.pressed) {
      button.setAttribute("aria-pressed", String(tool.pressed()));
      toggles.set(button, tool);
    }
    // Keep the selection: a click must not take the focus from the editor.
    button.addEventListener("mousedown", (event) => event.preventDefault());
    button.addEventListener("click", (event) => {
      tool.run(view);
      // event.detail is 0 when Enter or Space pressed the button.
      if (!tool.pressed || event.detail !== 0) view.focus();
    });
    bar.append(button);
  }
  return bar;
}
