// Live block formatting: headings sized by level, list bullets and numbers,
// quotes, horizontal rules and fenced code block lines, with heading and
// quote marks and code fences hidden until the cursor is on them. Line
// classes only change how lines look; the text is left as typed. Styled by
// css/46-live-blocks.css.
//
// Everything is drawn from the viewport (core.js decorateViewport), so no
// line break is hidden: a fence line's text is hidden and the line itself
// is collapsed to a thin strip by CSS (.cm-live-fence). The arrow keys
// step over the hidden text; arriving on a fence line puts the cursor
// beside it, which touches the block and shows the fences again.
//
// List items that hold a task ("- [ ]") belong to tasks.js: here they only
// lose their list mark, with no bullet drawn.

import { WidgetType } from "../../../vendor/codemirror.js";
import { decorateViewport } from "./core.js";

/** A bullet standing in for "-", "*" or "+" (and the space after it). */
class BulletWidget extends WidgetType {
  eq() {
    return true;
  }

  toDOM() {
    const el = document.createElement("span");
    el.className = "cm-live-bullet";
    el.setAttribute("aria-hidden", "true");
    return el;
  }
}

/** A horizontal rule standing in for "---". */
class RuleWidget extends WidgetType {
  eq() {
    return true;
  }

  toDOM() {
    const el = document.createElement("hr");
    el.className = "cm-live-rule";
    return el;
  }
}

const bullet = new BulletWidget();
const rule = new RuleWidget();

/** The end of `mark` and the one space after it, when there is one. */
function withSpace(state, mark) {
  return state.doc.sliceString(mark.to, mark.to + 1) === " " ? mark.to + 1 : mark.to;
}

/** Lines `first`..`last` (document positions' lines) get `className`. */
function lines(draw, from, to, className) {
  const { doc } = draw.state;
  for (let n = doc.lineAt(from).number; n <= doc.lineAt(to).number; n++) {
    draw.line(doc.line(n).from, className);
  }
}

function atx(level) {
  return (node, draw) => {
    draw.line(node.from, `cm-live-h${level}`);
    if (draw.touchesLine(node.from)) return;
    const { state } = draw;
    for (const mark of node.getChildren("HeaderMark")) {
      if (mark.from === node.from) {
        // The opening marks and the space after them, when text follows.
        const end = withSpace(state, mark);
        if (end < node.to) draw.hide(mark.from, end);
      } else {
        // A closing run of "#" and the space before it.
        let start = mark.from;
        while (start > node.from && /[ \t]/.test(state.doc.sliceString(start - 1, start))) start--;
        draw.hide(start, mark.to);
      }
    }
  };
}

function setext(level) {
  return (node, draw) => {
    const underline = node.getChild("HeaderMark");
    const last = underline ? underline.from - 1 : node.to;
    lines(draw, node.from, Math.max(node.from, last), `cm-live-h${level}`);
  };
}

function listItem(node, draw) {
  draw.line(node.from, "cm-live-list");
  const mark = node.getChild("ListMark");
  if (!mark || draw.touchesLine(mark.from)) return;
  const ordered = node.parent?.name === "OrderedList";
  if (ordered) {
    draw.mark(mark.from, mark.to, "cm-live-number");
    return;
  }
  const end = withSpace(draw.state, mark);
  if (node.getChild("Task")) {
    draw.hide(mark.from, end);
  } else {
    draw.replace(mark.from, end, bullet);
  }
}

function quoteMark(node, draw) {
  if (draw.touchesLine(node.from)) return;
  draw.hide(node.from, withSpace(draw.state, node));
}

function fenced(node, draw) {
  const { doc } = draw.state;
  lines(draw, node.from, node.to, "cm-live-code");
  if (draw.touches(node.from, node.to)) return false;
  const first = doc.lineAt(node.from);
  draw.line(first.from, "cm-live-fence");
  draw.hide(first.from, first.to);
  if (node.getChildren("CodeMark").length > 1) {
    const last = doc.lineAt(node.to);
    draw.line(last.from, "cm-live-fence");
    draw.hide(last.from, last.to);
  }
  return false;
}

/**
 * The live extensions for this module's constructs.
 * @returns {import("../../../vendor/codemirror.js").Extension}
 */
export function blocks() {
  return decorateViewport({
    ATXHeading1: atx(1),
    ATXHeading2: atx(2),
    ATXHeading3: atx(3),
    ATXHeading4: atx(4),
    ATXHeading5: atx(5),
    ATXHeading6: atx(6),
    SetextHeading1: setext(1),
    SetextHeading2: setext(2),
    ListItem: listItem,
    Blockquote(node, draw) {
      lines(draw, node.from, node.to, "cm-live-quote");
    },
    QuoteMark: quoteMark,
    HorizontalRule(node, draw) {
      if (!draw.touchesLine(node.from)) draw.replace(node.from, node.to, rule);
    },
    FencedCode: fenced,
  });
}
