// Live inline formatting: bold, italic, strikethrough, inline code and links
// drawn in place, with their marks (**, *, ~~, `, [](url)) hidden until the
// selection touches the construct, so the text reads as written prose while
// the Markdown stays in the document. Styled by css/46-live-inline.css.
//
// Bold, italic and struck text already look right from the syntax highlight
// style (editor/core.js), so only inline code and links get a class here.
// Each construct follows its own touch rule, so in "**[a](u)**" with the
// cursor inside the link text both are touched, while a cursor just after
// the bold span reveals only that span's marks... and so on for any nesting:
// a hidden range inside an already hidden one is dropped by the core.
//
// renderInline() draws the same constructs into DOM nodes for the table
// renderer (design D8), whose cells are widgets, not editor text.

import { decorateViewport } from "./core.js";
import { markdownLanguage } from "../../../vendor/codemirror.js";

/** The marks of an emphasis-like node: all its direct children named `name`. */
function markChildren(node, name) {
  return node.getChildren(name);
}

/** Hides the marks of `node` unless the selection touches the whole node. */
function hideMarks(node, draw, markName) {
  if (draw.touches(node.from, node.to)) return;
  for (const mark of markChildren(node, markName)) draw.hide(mark.from, mark.to);
}

/** Emphasis, strong emphasis and strikethrough: marks only. */
function emphasis(markName) {
  return (node, draw) => hideMarks(node, draw, markName);
}

/** `[text](url "title")`: only a link with a destination (not a reference
 *  or shortcut one, which stay source). The text is marked as a link; the
 *  brackets, parentheses, URL and title are hidden until touched. */
function link(node, draw) {
  const marks = markChildren(node, "LinkMark");
  if (marks.length < 3 || !node.getChild("URL")) return;
  const [open, close] = marks;
  draw.mark(open.to, close.from, "cm-live-link");
  if (draw.touches(node.from, node.to)) return;
  draw.hide(open.from, open.to);
  draw.hide(close.from, node.to);
}

/** `code`: monospace with a background; its backticks hidden until touched. */
function code(node, draw) {
  const marks = markChildren(node, "CodeMark");
  if (marks.length < 2) return;
  draw.mark(marks[0].to, marks[marks.length - 1].from, "cm-live-code-inline");
  hideMarks(node, draw, "CodeMark");
}

/**
 * The live extensions for this module's constructs.
 * @returns {import("../../../vendor/codemirror.js").Extension}
 */
export function inline() {
  return decorateViewport({
    StrongEmphasis: emphasis("EmphasisMark"),
    Emphasis: emphasis("EmphasisMark"),
    Strikethrough: emphasis("StrikethroughMark"),
    InlineCode: code,
    Link: link,
    // Images belong to images.js: leave everything inside them alone.
    Image: () => false,
  });
}

const MARKS = new Set(["EmphasisMark", "StrikethroughMark", "CodeMark", "LinkMark", "URL", "LinkTitle"]);
const CONTAINERS = new Set(["Document", "Paragraph"]);
const SAFE_HREF = /^(https?:|mailto:|\/|#|\.{0,2}\/|[^:]*$)/i;

/**
 * Renders a short Markdown string's inline constructs (bold, italic,
 * strikethrough, inline code, links) to DOM nodes, for the table renderer.
 * Everything is built with text nodes and `textContent`, never `innerHTML`,
 * so the text cannot inject markup; anything else (images, autolinks,
 * reference links, HTML) stays as the source text. Elements are
 * `<strong>`, `<em>`, `<del>`, `<code class="cm-live-code-inline">` and
 * `<a class="cm-live-link" href>` (the href only for http, https, mailto
 * and relative addresses; other links get no href).
 * @param {string} text
 * @returns {DocumentFragment}
 */
export function renderInline(text) {
  const out = document.createDocumentFragment();
  const tree = markdownLanguage.parser.parse(text);

  const add = (parent, from, to) => {
    if (from < to) parent.append(document.createTextNode(text.slice(from, to)));
  };

  // Renders the children of `node` lying within from..to into `parent`.
  const render = (node, from, to, parent) => {
    let pos = from;
    for (let child = node.firstChild; child; child = child.nextSibling) {
      if (child.from < from || child.to > to) continue;
      add(parent, pos, child.from);
      pos = child.to;
      if (MARKS.has(child.name)) continue;
      one(child, parent);
    }
    add(parent, pos, to);
  };

  const wrap = (node, tag, markName, parent) => {
    const marks = node.getChildren(markName);
    if (marks.length < 2) return add(parent, node.from, node.to);
    const el = document.createElement(tag);
    render(node, marks[0].to, marks[marks.length - 1].from, el);
    parent.append(el);
    return undefined;
  };

  const one = (node, parent) => {
    switch (node.name) {
      case "StrongEmphasis": return wrap(node, "strong", "EmphasisMark", parent);
      case "Emphasis": return wrap(node, "em", "EmphasisMark", parent);
      case "Strikethrough": return wrap(node, "del", "StrikethroughMark", parent);
      case "InlineCode": {
        const marks = node.getChildren("CodeMark");
        if (marks.length < 2) return add(parent, node.from, node.to);
        const el = document.createElement("code");
        el.className = "cm-live-code-inline";
        el.textContent = text.slice(marks[0].to, marks[marks.length - 1].from);
        parent.append(el);
        return undefined;
      }
      case "Link": {
        const marks = node.getChildren("LinkMark");
        const url = node.getChild("URL");
        if (marks.length < 3 || !url) return add(parent, node.from, node.to);
        const el = document.createElement("a");
        el.className = "cm-live-link";
        const href = text.slice(url.from, url.to);
        if (SAFE_HREF.test(href)) {
          el.setAttribute("href", href);
          el.setAttribute("rel", "noopener noreferrer");
        }
        render(node, marks[0].to, marks[1].from, el);
        parent.append(el);
        return undefined;
      }
      case "Escape": return add(parent, node.from + 1, node.to);
      default:
        if (CONTAINERS.has(node.name)) render(node, node.from, node.to, parent);
        else add(parent, node.from, node.to);
        return undefined;
    }
  };

  render(tree.topNode, 0, text.length, out);
  return out;
}
