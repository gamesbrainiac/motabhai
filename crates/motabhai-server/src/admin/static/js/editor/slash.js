// The slash menu and the empty-editor hint for Markdown editors.
//
// Typing "/" at the start of a line (after indentation and list or quote
// marks, and not inside code) offers blocks to insert: headings, lists, a
// quote, a code block, a table and so on, filtered as you type and chosen
// with the arrows, Enter or Tab. It is @codemirror/autocomplete with one
// completion source (design D5), and the items are a registry so other
// changes can add their own. An empty editor says how to open the menu.
// Styled by css/47-slash.css.
//
// core.js puts slash() in every Markdown editor and takes the placeholder
// text from hint().

import {
  autocompletion, acceptCompletion, completionStatus, keymap, Prec, syntaxTree,
} from "../../vendor/codemirror.js";

/**
 * @typedef {object} SlashItem
 * @property {string} label Shown in the menu and matched against the filter.
 * @property {string[]} [aliases] Other names matched by the filter.
 * @property {(view: import("../../vendor/codemirror.js").EditorView) => boolean} [when]
 *   Whether the item is offered in this editor; offered everywhere if absent.
 * @property {(view: import("../../vendor/codemirror.js").EditorView, from: number, to: number) => void} apply
 *   Replaces from..to (the "/" and the filter text) and sets the selection.
 */

/** @type {SlashItem[]} */
const items = [];

/**
 * Adds an item to the slash menu of every Markdown editor, after the ones
 * already there.
 * @param {SlashItem} item
 */
export function registerSlashItem(item) {
  items.push({ aliases: [], ...item });
}

/** Replaces from..to with `insert` and puts the selection at `anchor`..`head`. */
function put(view, from, to, insert, anchor = insert.length, head = anchor) {
  view.dispatch({
    changes: { from, to, insert },
    selection: { anchor: from + anchor, head: from + head },
    userEvent: "input.complete",
  });
}

/** An item that inserts `text` and leaves the cursor after `cursor` characters. */
function simple(label, aliases, text, cursor = text.length) {
  registerSlashItem({
    label, aliases,
    apply: (view, from, to) => put(view, from, to, text, cursor),
  });
}

simple("Text", [], "");
simple("Heading 1", ["h1"], "# ");
simple("Heading 2", ["h2"], "## ");
simple("Heading 3", ["h3"], "### ");
simple("Bulleted list", ["ul"], "- ");
simple("Numbered list", ["ol"], "1. ");
simple("To-do list", ["todo"], "- [ ] ");
simple("Quote", [], "> ");
simple("Code block", ["code"], "```\n\n```", 4);
simple("Divider", ["hr"], "---\n");
registerSlashItem({
  label: "Table",
  apply: (view, from, to) => put(
    view, from, to,
    "| Column 1 | Column 2 |\n| --- | --- |\n|  |  |", 2, 10,
  ),
});
registerSlashItem({
  label: "Image",
  aliases: ["img"],
  apply: (view, from, to) => put(view, from, to, "![description](address)", 15, 22),
});

/** What may come before the "/" on its line: indentation, list and quote marks. */
const BEFORE = /^\s*(?:(?:[-*+>]|\d+[.)]|\[[ xX]\])\s+)*$/;

/** Node names of the Markdown syntax tree that hold code. */
const CODE = new Set(["FencedCode", "CodeBlock", "InlineCode"]);

/** Whether the syntax tree puts `pos` inside code. */
function inCode(state, pos) {
  for (let node = syntaxTree(state).resolveInner(pos, -1); node; node = node.parent) {
    if (CODE.has(node.name)) return true;
  }
  return false;
}

/** Whether `item` matches the filter text `query`, already lower case. */
function matches(item, query) {
  if (!query) return true;
  return item.label.toLowerCase().includes(query)
    || item.aliases.some((alias) => alias.startsWith(query));
}

/** The completion source: "/" at the start of a block, outside code. The
 *  filter text may have spaces after its first character, so an item of
 *  two words ("Code cell") can be typed out in full. */
function source(context) {
  const word = context.matchBefore(/\/(?:\w[\w ]*)?/);
  if (!word) return null;
  const line = context.state.doc.lineAt(word.from);
  if (!BEFORE.test(line.text.slice(0, word.from - line.from))) return null;
  if (inCode(context.state, word.from)) return null;
  const query = word.text.slice(1).toLowerCase();
  const options = items
    .filter((item) => (!item.when || item.when(context.view)) && matches(item, query))
    .map((item) => ({
      label: item.label,
      apply: (view, _completion, from, to) => item.apply(view, from, to),
    }));
  if (!options.length) return null;
  return { from: word.from, options, filter: false };
}

/**
 * The slash menu's extensions for a Markdown editor over `textarea`.
 * @param {HTMLTextAreaElement} textarea
 * @returns {import("../../vendor/codemirror.js").Extension}
 */
export function slash(textarea) {
  return [
    autocompletion({
      override: [source],
      activateOnTyping: true,
      defaultKeymap: true,
      icons: false,
      aria: true,
      tooltipClass: () => "slash-menu",
    }),
    // Tab chooses while the menu is open; otherwise it falls through to the
    // editor's own Tab (indent, or leaving the editor).
    Prec.highest(keymap.of([{
      key: "Tab",
      run: (view) => completionStatus(view.state) === "active" && acceptCompletion(view),
    }])),
  ];
}

/**
 * The placeholder a Markdown editor over `textarea` shows while it is empty.
 * @param {HTMLTextAreaElement} textarea
 * @returns {string}
 */
export function hint(textarea) {
  return textarea.placeholder || "Type '/' for commands";
}
