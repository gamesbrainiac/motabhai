// Live tables: a GFM table drawn as a grid built from its syntax tree, cells
// rendered inline, scrolling sideways when wide; a click on a cell puts the
// cursor in that cell's source, which shows the table as text again. Tables
// change line heights, so they come from a StateField (design D8). Styled
// by css/46-live-tables.css.
//
// The grid is a block widget over the whole Table node, drawn only while the
// selection does not touch the table. Its model is read from the tree, never
// by splitting lines on "|", so an escaped "\|" stays inside its cell. Each
// cell remembers where its text is, relative to the table's start: the
// widget is compared by its source text alone, so text typed above a table
// moves it without rebuilding it, and a click adds the table's position at
// that moment (from posAtDOM) to the cell's offset.
//
// The grid is atomic, as every replaced range is, so the arrow keys would
// step over it. A small keymap makes ArrowDown on the line just above a
// grid, and ArrowUp on the line just below one, move into the table's
// first or last line instead, which reveals its source.

import { decorateDocument } from "./core.js";
import { renderInline } from "./inline.js";
import { Prec, StateField, WidgetType, keymap } from "../../../vendor/codemirror.js";

/**
 * One cell: its text as written (marks and escapes included) and the
 * offset, from the table's start, of the end of that text (for an empty
 * cell, of where its text would go).
 * @typedef {{ text: string, at: number }} Cell
 */

/**
 * The cells of a header or body row, from its TableCell and TableDelimiter
 * children: the segments between pipes, without the empty ones outside a
 * leading or trailing pipe. Empty cells have no TableCell node; they are
 * still a cell, so columns stay in place.
 * @returns {Cell[]}
 */
function rowCells(row, table, doc) {
  const pipes = row.getChildren("TableDelimiter");
  const nodes = row.getChildren("TableCell");
  const segments = [];
  let start = row.from;
  for (const pipe of pipes) {
    segments.push([start, pipe.from]);
    start = pipe.to;
  }
  segments.push([start, row.to]);
  const blank = ([from, to]) => !doc.sliceString(from, to).trim();
  if (pipes.length && segments.length && blank(segments[0])) segments.shift();
  if (pipes.length && segments.length && blank(segments[segments.length - 1])) segments.pop();
  return segments.map(([from, to]) => {
    const node = nodes.find((n) => n.from >= from && n.to <= to);
    if (node) return { text: doc.sliceString(node.from, node.to), at: node.to - table.from };
    return { text: "", at: Math.min(from + 1, to) - table.from };
  });
}

/** Column alignments from the delimiter row ("|:--|--:|:-:|"), as CSS
 *  text-align values, "" for none. */
function alignments(text) {
  let line = text.trim();
  if (line.startsWith("|")) line = line.slice(1);
  if (line.endsWith("|")) line = line.slice(0, -1);
  return line.split("|").map((part) => {
    const spec = part.trim();
    const left = spec.startsWith(":");
    const right = spec.endsWith(":") && spec.length > 1;
    if (left && right) return "center";
    if (right) return "right";
    if (left) return "left";
    return "";
  });
}

/** The grid of one table. `rows[0]` is the header row. */
class TableWidget extends WidgetType {
  /**
   * @param {string} text The table's source.
   * @param {Cell[][]} rows
   * @param {string[]} aligns
   */
  constructor(text, rows, aligns) {
    super();
    this.text = text;
    this.rows = rows;
    this.aligns = aligns;
  }

  /** Same source, same grid: offsets are relative, so the table's
   *  position does not matter. */
  eq(other) {
    return other.text === this.text;
  }

  get estimatedHeight() {
    return this.rows.length * 34 + 16;
  }

  toDOM(view) {
    const wrap = document.createElement("div");
    wrap.className = "live-table";
    const table = document.createElement("table");
    const columns = Math.max(...this.rows.map((r) => r.length));
    const headEnd = this.text.indexOf("\n") < 0 ? this.text.length : this.text.indexOf("\n");
    this.rows.forEach((cells, index) => {
      const tr = document.createElement("tr");
      for (let column = 0; column < columns; column += 1) {
        const cell = document.createElement(index === 0 ? "th" : "td");
        // A padded cell, missing from its row, goes to that row's end.
        const { text, at } = cells[column] ?? { text: "", at: cells.length ? cells[cells.length - 1].at : headEnd };
        cell.dataset.at = String(at);
        if (this.aligns[column]) cell.style.textAlign = this.aligns[column];
        cell.append(renderInline(text));
        tr.append(cell);
      }
      if (index === 0) {
        const thead = document.createElement("thead");
        thead.append(tr);
        table.append(thead);
      } else {
        if (!table.tBodies.length) table.append(document.createElement("tbody"));
        table.tBodies[0].append(tr);
      }
    });
    wrap.append(table);
    wrap.addEventListener("mousedown", (event) => {
      if (event.button !== 0) return;
      event.preventDefault();
      const cell = event.target instanceof Element ? event.target.closest("th, td") : null;
      const offset = cell && wrap.contains(cell) ? Number(cell.dataset.at) : 0;
      const start = view.posAtDOM(wrap);
      const anchor = Math.max(0, Math.min(start + offset, view.state.doc.length));
      view.dispatch({ selection: { anchor }, userEvent: "select.pointer" });
      view.focus();
    });
    // A link in a cell is not followed: the click is for editing.
    wrap.addEventListener("click", (event) => event.preventDefault());
    return wrap;
  }

  /** The editor leaves every event in the grid to the handlers above. */
  ignoreEvent() {
    return true;
  }
}

/** Draws a Table node as a grid, unless touched, not on whole lines, or
 *  missing its header or delimiter row. */
function table(node, draw) {
  if (draw.touches(node.from, node.to)) return false;
  const { doc } = draw.state;
  if (doc.lineAt(node.from).from !== node.from || doc.lineAt(node.to).to !== node.to) return false;
  const header = node.getChild("TableHeader");
  const delimiter = node.getChild("TableDelimiter");
  if (!header || !delimiter || delimiter.from < header.to) return false;
  const rows = [rowCells(header, node, doc)];
  for (const row of node.getChildren("TableRow")) rows.push(rowCells(row, node, doc));
  if (!rows[0].length) return false;
  const aligns = alignments(doc.sliceString(delimiter.from, delimiter.to));
  draw.replace(node.from, node.to, new TableWidget(doc.sliceString(node.from, node.to), rows, aligns),
    { block: true });
  return false;
}

const skip = () => false;

/**
 * The drawn table starting at `pos` (forward) or ending at `pos`
 * (backward), as { from, to }, or null.
 */
function drawnTable(state, field, pos, forward) {
  if (!(field instanceof StateField)) return null;
  const value = state.field(field, false);
  if (!value) return null;
  let found = null;
  value.decorations.between(pos, pos, (from, to, deco) => {
    if (!(deco.spec.widget instanceof TableWidget)) return undefined;
    if (forward ? from === pos : to === pos) {
      found = { from, to };
      return false;
    }
    return undefined;
  });
  return found;
}

/** ArrowDown (forward) or ArrowUp into an adjacent drawn table, keeping
 *  the column where the line allows. Only for a single bare cursor whose
 *  vertical move would leave its line. */
function enterTable(field, forward) {
  return (view) => {
    const { state } = view;
    if (state.selection.ranges.length > 1) return false;
    const range = state.selection.main;
    if (!range.empty) return false;
    const line = state.doc.lineAt(range.head);
    const pos = forward ? line.to + 1 : line.from - 1;
    if (pos < 0 || pos > state.doc.length) return false;
    const found = drawnTable(state, field, pos, forward);
    if (!found) return false;
    // A wrapped line moves within itself first.
    const moved = view.moveVertically(range, forward);
    if (moved.head >= line.from && moved.head <= line.to && moved.head !== range.head) return false;
    const target = state.doc.lineAt(forward ? found.from : found.to);
    const anchor = target.from + Math.min(range.head - line.from, target.length);
    view.dispatch({ selection: { anchor }, scrollIntoView: true, userEvent: "select" });
    return true;
  };
}

/**
 * The live extensions for this module's constructs.
 * @returns {import("../../../vendor/codemirror.js").Extension}
 */
export function tables() {
  const field = decorateDocument({
    Table: table,
    // Nothing of a table lies inside these: skip their children.
    Paragraph: skip,
    FencedCode: skip,
    CodeBlock: skip,
    HTMLBlock: skip,
    CommentBlock: skip,
    ATXHeading1: skip,
    ATXHeading2: skip,
    ATXHeading3: skip,
    ATXHeading4: skip,
    ATXHeading5: skip,
    ATXHeading6: skip,
    SetextHeading1: skip,
    SetextHeading2: skip,
    // A grid hides while the selection touches its table: only a move
    // into or out of a table redraws.
  }, { selection: ["Table"] });
  return [
    field,
    Prec.high(keymap.of([
      { key: "ArrowDown", run: enterTable(field, true) },
      { key: "ArrowUp", run: enterTable(field, false) },
    ])),
  ];
}
