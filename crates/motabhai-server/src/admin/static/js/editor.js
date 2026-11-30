// The code editor: Markdown and HTML textareas (data-editor="markdown" or
// "html") are replaced on screen by a CodeMirror 6 view, and text and
// strings textareas (data-autogrow) grow with what they hold.
//
// The textarea stays in the form and stays the value: it is only hidden,
// every change is copied into it and announced with an `input` event, so
// forms, htmx requests and the scripts of other features read it and know
// nothing of CodeMirror. Focusing the textarea (a click on its label)
// focuses the editor. After htmx swaps #fields in, the new textareas get
// editors from their own text, which is what the server rendered back.

import { feature } from "./features.js";
import {
  EditorState, EditorSelection, EditorView, keymap, placeholder, history, historyKeymap,
  defaultKeymap, indentWithTab, markdown, html, search, searchKeymap,
  syntaxHighlighting, HighlightStyle, tags, indentOnInput, Prec,
  StreamLanguage, toml, highlightActiveLine,
} from "../vendor/codemirror.js";

const highlight = HighlightStyle.define([
  { tag: tags.heading, color: "var(--syn-heading)", fontWeight: "bold" },
  { tag: tags.strong, fontWeight: "bold" },
  { tag: tags.emphasis, fontStyle: "italic" },
  { tag: tags.strikethrough, textDecoration: "line-through" },
  { tag: [tags.link, tags.url], color: "var(--syn-link)" },
  { tag: tags.monospace, color: "var(--syn-code)" },
  { tag: tags.quote, color: "var(--syn-comment)" },
  { tag: [tags.processingInstruction, tags.contentSeparator], color: "var(--syn-comment)" },
  { tag: [tags.tagName, tags.angleBracket], color: "var(--syn-tag)" },
  { tag: tags.attributeName, color: "var(--syn-attr)" },
  { tag: [tags.attributeValue, tags.string], color: "var(--syn-code)" },
  { tag: [tags.comment, tags.meta], color: "var(--syn-comment)" },
  { tag: [tags.number, tags.bool, tags.atom], color: "var(--syn-link)" },
  { tag: tags.propertyName, color: "var(--syn-attr)" },
  { tag: tags.keyword, color: "var(--syn-tag)" },
]);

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

const bold = inline("**", "bold");
const italic = inline("*", "italic");

const tools = [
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
];

function toolbar(view) {
  const bar = document.createElement("div");
  bar.className = "editor-toolbar";
  bar.setAttribute("role", "toolbar");
  bar.setAttribute("aria-label", "Formatting");
  for (const tool of tools) {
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
    // Keep the selection: a click must not take the focus from the editor.
    button.addEventListener("mousedown", (event) => event.preventDefault());
    button.addEventListener("click", () => {
      tool.run(view);
      view.focus();
    });
    bar.append(button);
  }
  return bar;
}

function counts(text) {
  const lines = text === "" ? 0 : text.split("\n").length;
  const words = (text.match(/\S+/g) || []).length;
  const s = (n, one) => `${n} ${one}${n === 1 ? "" : "s"}`;
  return `${s(lines, "line")} · ${s(words, "word")}`;
}

function attachEditor(textarea) {
  const kind = textarea.dataset.editor;
  const wrap = document.createElement("div");
  wrap.className = "code-editor";
  const count = document.createElement("div");
  count.className = "editor-count";
  count.setAttribute("aria-live", "off");
  count.textContent = counts(textarea.value);

  // Escape, then Tab, leaves the editor instead of indenting.
  let leaving = false;
  const keys = [
    {
      key: "Escape",
      run: () => { leaving = true; return true; },
    },
    {
      key: "Tab",
      run: (view) => {
        if (leaving) { leaving = false; return false; }
        return indentWithTab.run(view);
      },
      shift: (view) => {
        if (leaving) { leaving = false; return false; }
        return indentWithTab.shift(view);
      },
    },
  ];
  const marks = kind === "markdown"
    ? Prec.highest(keymap.of(tools.filter((t) => t.key).flatMap((t) => [
      // Ctrl on every system, and Cmd on a Mac.
      { key: `Ctrl-${t.key}`, run: t.run, preventDefault: true },
      { key: `Meta-${t.key}`, run: t.run, preventDefault: true },
    ])))
    : [];

  const view = new EditorView({
    parent: wrap,
    state: EditorState.create({
      doc: textarea.value,
      extensions: [
        marks,
        keymap.of(keys),
        history(),
        indentOnInput(),
        search({ top: true }),
        keymap.of([...searchKeymap, ...historyKeymap, ...defaultKeymap]),
        kind === "html" ? html() : kind === "toml" ? StreamLanguage.define(toml) : markdown(),
        kind === "toml" ? highlightActiveLine() : [],
        syntaxHighlighting(highlight),
        EditorView.lineWrapping,
        EditorView.contentAttributes.of({
          "aria-label": textarea.labels?.[0]?.textContent.replace(/\s*\*\s*$/, "").trim() || "",
          "aria-multiline": "true",
        }),
        placeholder(textarea.placeholder || ""),
        EditorView.updateListener.of((update) => {
          if (!update.docChanged) return;
          const text = update.state.doc.toString();
          textarea.value = text;
          textarea.dispatchEvent(new Event("input", { bubbles: true }));
          count.textContent = counts(text);
          wrap.classList.remove("has-error");
        }),
        EditorView.domEventHandlers({
          keydown: (event) => {
            if (event.key !== "Escape" && event.key !== "Tab") leaving = false;
          },
          blur: () => { leaving = false; },
        }),
      ],
    }),
  });

  if (kind === "markdown") wrap.prepend(toolbar(view));
  // A refused TOML text comes back with the position of its error: mark
  // that line (the active line, tinted) and put the cursor there.
  const errorLine = Number(textarea.dataset.errorLine);
  if (kind === "toml" && errorLine >= 1 && errorLine <= view.state.doc.lines) {
    const line = view.state.doc.line(errorLine);
    const column = Math.max(1, Number(textarea.dataset.errorColumn) || 1);
    wrap.classList.add("has-error");
    wrap.dataset.errorLine = String(errorLine);
    view.dispatch({
      selection: { anchor: Math.min(line.to, line.from + column - 1) },
      effects: EditorView.scrollIntoView(line.from, { y: "center" }),
    });
  }
  wrap.append(count);
  textarea.classList.add("editor-source");
  textarea.tabIndex = -1;
  textarea.after(wrap);
  // A click on the label, or anything else that focuses the textarea.
  textarea.addEventListener("focus", () => view.focus());
}

feature("textarea[data-editor]", attachEditor);

function grow(textarea) {
  textarea.style.height = "auto";
  textarea.style.height = `${textarea.scrollHeight + 2}px`;
}

feature("textarea[data-autogrow]", (textarea) => {
  textarea.style.overflowY = "hidden";
  textarea.addEventListener("input", () => grow(textarea));
  grow(textarea);
});
