// The editor's core: a CodeMirror 6 view in place of a Markdown, HTML,
// TOML or code textarea (data-editor="markdown", "html", "toml" or
// "code"), and the growing of text and strings textareas (data-autogrow).
//
// The textarea stays in the form and stays the value: it is only hidden,
// every change is copied into it and announced with an `input` event, so
// forms, htmx requests and the scripts of other features read it and know
// nothing of CodeMirror. Focusing the textarea (a click on its label)
// focuses the editor. After htmx swaps #fields in, the new textareas get
// editors from their own text, which is what the server rendered back, and
// the editors swapped out are destroyed.
//
// Markdown editors also get the toolbar (toolbar.js), the mode
// compartment (mode.js), the slash menu (slash.js) and the typing
// shortcuts (input.js). Those modules each export a function returning
// CodeMirror extensions, so work on one of them never touches this file.
//
// A code editor (a notebook's code cell, design D7) is plain source: the
// language named by data-language, through the same table as fenced code
// blocks (none for a language it does not know), and no toolbar, live
// mode, slash menu or empty-editor hint.

import {
  EditorState, EditorView, keymap, placeholder, history, historyKeymap,
  defaultKeymap, indentWithTab, markdown, markdownLanguage, html, search, searchKeymap, openSearchPanel,
  syntaxHighlighting, HighlightStyle, tags, indentOnInput, Prec,
  StreamLanguage, toml, highlightActiveLine, bracketMatching,
  LanguageDescription, LanguageSupport, javascript, json, css, python, rust, sql, yaml, shell,
} from "../../vendor/codemirror.js";
import { tools, toolbar, forgetToggles } from "./toolbar.js";
import { modeExtension, sourceOnly } from "./mode.js";
import { slash, hint } from "./slash.js";
import { input } from "./input.js";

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
  // Fenced-code languages (see `codeLanguages`): types and names in the
  // attribute colour, definitions in the heading colour (not bold),
  // regexps and escapes like strings. Operators and punctuation keep
  // the plain code colour.
  { tag: [tags.typeName, tags.className, tags.namespace, tags.labelName], color: "var(--syn-attr)" },
  { tag: [tags.definition(tags.variableName), tags.definition(tags.propertyName), tags.function(tags.variableName)], color: "var(--syn-heading)" },
  { tag: [tags.regexp, tags.escape, tags.special(tags.string)], color: "var(--syn-code)" },
]);

// Languages whose fenced code blocks get coloured: JavaScript, TypeScript,
// JSON, HTML, CSS, Python, Rust, shell, TOML, YAML and SQL. The list is
// fixed because the vendored bundle has a size budget (design D4); an
// unknown or missing info string gets no parser and stays plain code.
const codeLanguages = (() => {
  const legacy = (mode) => new LanguageSupport(StreamLanguage.define(mode));
  const entry = (name, alias, support) => LanguageDescription.of({ name, alias, support });
  const list = [
    entry("JavaScript", ["js", "jsx", "mjs", "cjs", "node"], javascript({ jsx: true })),
    entry("TypeScript", ["ts", "tsx"], javascript({ jsx: true, typescript: true })),
    entry("JSON", ["jsonc"], json()),
    entry("HTML", ["htm"], html()),
    entry("CSS", [], css()),
    entry("Python", ["py"], python()),
    entry("Rust", ["rs"], rust()),
    entry("Shell", ["sh", "bash", "zsh"], legacy(shell)),
    entry("TOML", [], legacy(toml)),
    entry("YAML", ["yml"], yaml()),
    entry("SQL", [], sql()),
  ];
  return (info) => {
    const word = (info || "").trim().split(/\s+/)[0].toLowerCase();
    return word ? list.find((d) => d.name.toLowerCase() === word || d.alias.includes(word)) || null : null;
  };
})();

function counts(text) {
  const lines = text === "" ? 0 : text.split("\n").length;
  const words = (text.match(/\S+/g) || []).length;
  const s = (n, one) => `${n} ${one}${n === 1 ? "" : "s"}`;
  return `${s(lines, "line")} · ${s(words, "word")}`;
}

/** The language, and what comes with it, for an editor of `kind`. A
 *  Markdown editor parses GitHub-flavoured Markdown (strikethrough,
 *  tables, task lists) and gets the mode, slash menu and typing
 *  shortcuts. */
function language(kind, textarea) {
  if (kind === "html") return html();
  if (kind === "code") {
    const description = codeLanguages(textarea.dataset.language);
    return [description?.support || [], bracketMatching()];
  }
  if (kind === "toml") return [StreamLanguage.define(toml), highlightActiveLine()];
  return [
    markdown({ base: markdownLanguage, codeLanguages }),
    modeExtension(textarea),
    slash(textarea),
    input(),
  ];
}

/** Every view attachEditor made that has not been destroyed. */
const views = new Set();

/**
 * Destroys the views htmx swapped out of the page (the flow block buttons
 * and a draft's Restore replace #fields, and with it the editors, without
 * telling them), so their listeners on the document and window go with
 * them, and drops the toolbar's buttons that left with them. Only views
 * whose element is no longer in the page are touched: destroying one
 * dispatches nothing and writes to no textarea, and the new textareas
 * have new views of their own.
 */
function sweep() {
  for (const view of views) {
    if (view.dom.isConnected) continue;
    views.delete(view);
    view.destroy();
  }
  forgetToggles();
}

document.addEventListener("htmx:afterSwap", sweep);

/**
 * Puts a CodeMirror view in place of `textarea` (data-editor="markdown",
 * "html", "toml" or "code"), with a toolbar for Markdown and a line and word count
 * below, keeping the textarea as the form's value.
 * @param {HTMLTextAreaElement} textarea
 */
export function attachEditor(textarea) {
  const kind = textarea.dataset.editor;
  const wrap = document.createElement("div");
  wrap.className = "code-editor";
  // A Markdown editor's mode is kept by mode.js; the others are source only.
  if (kind !== "markdown") wrap.dataset.mode = "source";
  if (kind === "code") wrap.classList.add("is-code");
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
  // Undo, redo and find likewise: Ctrl on every system (CodeMirror's own
  // Mod-z and Mod-f are Cmd on a Mac only), and Cmd on a Mac from the
  // history and search keymaps.
  const undo = historyKeymap.find((b) => b.key === "Mod-z").run;
  const redo = historyKeymap.find((b) => b.key === "Mod-y").run;
  const undoKeys = keymap.of([
    { key: "Ctrl-z", run: undo, preventDefault: true },
    { key: "Ctrl-y", run: redo, preventDefault: true },
    { key: "Ctrl-Shift-z", run: redo, preventDefault: true },
    { key: "Ctrl-f", run: openSearchPanel, scope: "editor search-panel", preventDefault: true },
  ]);

  const view = new EditorView({
    parent: wrap,
    state: EditorState.create({
      doc: textarea.value,
      extensions: [
        marks,
        keymap.of(keys),
        history(),
        undoKeys,
        indentOnInput(),
        search({ top: true }),
        keymap.of([...searchKeymap, ...historyKeymap, ...defaultKeymap]),
        language(kind, textarea),
        syntaxHighlighting(highlight),
        kind === "code" ? [] : EditorView.lineWrapping,
        EditorView.contentAttributes.of({
          "aria-label": textarea.labels?.[0]?.textContent.replace(/\s*\*\s*$/, "").trim() || "",
          "aria-multiline": "true",
        }),
        kind === "code" && !textarea.placeholder ? []
          : placeholder(kind === "markdown" ? hint(textarea) : textarea.placeholder || ""),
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

  views.add(view);
  if (kind === "markdown") wrap.prepend(toolbar(view, !sourceOnly(textarea)));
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
  // The hidden textarea gets the whole text on every change; laying that
  // text out again (in a box one pixel wide) cost more than everything
  // else a keystroke does in a long post. Its contents are never seen, so
  // the browser is told to skip them; it stays focusable and in the form.
  textarea.style.contentVisibility = "hidden";
  textarea.tabIndex = -1;
  textarea.after(wrap);
  // A click on the label, or anything else that focuses the textarea.
  textarea.addEventListener("focus", () => view.focus());
}

function grow(textarea) {
  textarea.style.height = "auto";
  textarea.style.height = `${textarea.scrollHeight + 2}px`;
}

/**
 * Makes a text or strings textarea (data-autogrow) as tall as its text,
 * now and on every input.
 * @param {HTMLTextAreaElement} textarea
 */
export function attachAutogrow(textarea) {
  textarea.style.overflowY = "hidden";
  textarea.addEventListener("input", () => grow(textarea));
  grow(textarea);
}
