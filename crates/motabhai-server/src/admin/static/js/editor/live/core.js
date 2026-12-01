// The core every live renderer is built on (design D1): the syntax tree
// walk, the rule for when the selection "touches" a construct, and the
// bookkeeping CodeMirror's decorations need. Renderers (inline.js,
// blocks.js, tasks.js, images.js, tables.js) import from here, never from
// index.js, which only composes them.
//
// A renderer names the syntax nodes it draws and gets, for each one met, a
// `draw` object to hide text, add classes and place widgets with. The core
// does the rest: it walks the tree (the visible ranges, or for block
// widgets the whole parsed document), collects what every handler drew,
// sorts it as CodeMirror requires, drops hidden ranges that overlap one
// already hidden, gives every hidden or replaced range to
// EditorView.atomicRanges so the arrow keys step over it, recomputes when
// the document, viewport, selection or syntax tree changes and only then
// (for the whole document, on a selection change only where the renderer
// says the selection matters: see decorateDocument), and leaves things as
// they are while an IME composition is under way.
//
// Nothing here changes the document: live mode only decorates it, so what
// is saved is always exactly what was typed.

import {
  Decoration, EditorSelection, EditorView, Prec, RangeSet, StateField, ViewPlugin, keymap,
  syntaxTree, ensureSyntaxTree,
} from "../../../vendor/codemirror.js";

/** @typedef {import("../../../vendor/codemirror.js").EditorState} EditorState */
/** @typedef {import("../../../vendor/codemirror.js").Extension} Extension */
/** @typedef {import("../../../vendor/codemirror.js").WidgetType} WidgetType */
/** @typedef {import("../../../vendor/codemirror.js").Range<Decoration>} DecorationRange */

/**
 * A handler for one syntax node name. `node` is a stable SyntaxNode of
 * the Markdown tree (`node.name`, `node.from`, `node.to`,
 * `node.getChildren("EmphasisMark")`, `node.parent`...); `draw` is where
 * the decorations go. Return `false` to skip the node's children (its
 * other handlers then do not run for them); return nothing otherwise.
 * @typedef {(node: import("../../../vendor/codemirror.js").SyntaxNode, draw: Draw) => (boolean | void)} Handler
 */

/**
 * Handlers by syntax node name, for example
 * `{ StrongEmphasis(node, draw) { ... }, InlineCode(node, draw) { ... } }`.
 * The names are those of @lezer/markdown with GFM: ATXHeading1..6,
 * HeaderMark, Emphasis, StrongEmphasis, EmphasisMark, Strikethrough,
 * StrikethroughMark, InlineCode, CodeMark, Link, Image, LinkMark, URL,
 * Blockquote, QuoteMark, BulletList, OrderedList, ListItem, ListMark,
 * Task, TaskMarker, HorizontalRule, FencedCode, CodeInfo, CodeText,
 * Table, TableHeader, TableRow, TableCell, TableDelimiter...
 * @typedef {Object<string, Handler>} Handlers
 */

/**
 * Whether the selection touches the range `from`..`to`: some selection
 * range intersects it, a bare cursor at either edge included. This is the
 * rule for inline constructs (pass the construct's node, not its marks:
 * the cursor anywhere in "**bold**" reveals both "**") and for blocks
 * such as fenced code and tables (pass the whole block's node).
 * @param {EditorState} state
 * @param {number} from
 * @param {number} to
 * @returns {boolean}
 */
export function touches(state, from, to) {
  return state.selection.ranges.some((range) => range.from <= to && range.to >= from);
}

/**
 * Whether a selection head (a cursor, or the moving end of a selection)
 * is on the line holding `pos`. This is the rule for line-level marks:
 * a heading's "#", a quote's ">", a list item's "-".
 * @param {EditorState} state
 * @param {number} pos
 * @returns {boolean}
 */
export function touchesLine(state, pos) {
  const line = state.doc.lineAt(pos);
  return state.selection.ranges.some((range) => range.head >= line.from && range.head <= line.to);
}

/** Decorations are values; one per class is enough. */
const hidden = Decoration.replace({});
const marks = new Map();
const lineClasses = new Map();

function cached(map, className, make) {
  let deco = map.get(className);
  if (!deco) map.set(className, deco = make(className));
  return deco;
}

/**
 * What a handler draws with, one per recomputation. Positions are document
 * offsets; empty ranges are ignored. Order does not matter: the core
 * sorts. Every method returns nothing.
 */
class Draw {
  /**
   * @param {EditorState} state
   * @param {boolean} document Whether this draws the whole document from a
   *   StateField (decorateDocument), where block widgets and ranges over
   *   line breaks are allowed.
   */
  constructor(state, document) {
    /** The editor state being drawn. @type {EditorState} */
    this.state = state;
    this.document = document;
    /** @type {DecorationRange[]} */
    this.ranges = [];
    this.lines = new Set();
  }

  /** {@link touches} for this state: the inline and block rule. */
  touches(from, to) {
    return touches(this.state, from, to);
  }

  /** {@link touchesLine} for this state: the line-level rule. */
  touchesLine(pos) {
    return touchesLine(this.state, pos);
  }

  /** Hides `from`..`to` (a mark such as "**" or "# "); the arrow keys
   *  step over it. */
  hide(from, to) {
    if (from >= to) return;
    this.allowed(from, to, false, "hide");
    this.ranges.push(hidden.range(from, to));
  }

  /** Puts `from`..`to` in a span with the class `className`. */
  mark(from, to, className) {
    if (from >= to) return;
    this.ranges.push(cached(marks, className, (c) => Decoration.mark({ class: c })).range(from, to));
  }

  /** Adds `className` to the line holding `pos` (once, however often it
   *  is asked for). */
  line(pos, className) {
    const at = this.state.doc.lineAt(pos).from;
    const key = `${at} ${className}`;
    if (this.lines.has(key)) return;
    this.lines.add(key);
    this.ranges.push(cached(lineClasses, className, (c) => Decoration.line({ class: c })).range(at));
  }

  /**
   * Shows `widget` instead of `from`..`to` (a bullet for "- ", a checkbox
   * for "[ ]", a grid for a table); the arrow keys step over it. With
   * `block`, the widget is a block of its own (document drawing only, and
   * `from`..`to` must then cover whole lines).
   * @param {number} from
   * @param {number} to
   * @param {WidgetType} widget
   * @param {{ block?: boolean }} [options]
   */
  replace(from, to, widget, { block = false } = {}) {
    if (from >= to) return;
    this.allowed(from, to, block, "replace");
    this.ranges.push(Decoration.replace({ widget, block }).range(from, to));
  }

  /**
   * Inserts `widget` at `pos`, hiding nothing. `side` above zero draws it
   * after a cursor at `pos`, below zero before. With `block`, it is a
   * block of its own above (side < 0) or below (side > 0) the line
   * (document drawing only; pass the line's start or end).
   * @param {number} pos
   * @param {WidgetType} widget
   * @param {{ side?: number, block?: boolean }} [options]
   */
  widget(pos, widget, { side = 1, block = false } = {}) {
    this.allowed(pos, pos, block, "widget");
    this.ranges.push(Decoration.widget({ widget, side, block }).range(pos));
  }

  /** CodeMirror only takes block widgets and ranges over line breaks from
   *  a StateField; say so plainly instead of its own error. */
  allowed(from, to, block, what) {
    if (this.document) return;
    if (block || this.state.doc.lineAt(from).to < to) {
      throw new Error(`live: ${what}(${from}, ${to}) is a block or spans a line break;`
        + " draw it from decorateDocument, not decorateViewport");
    }
  }

  /**
   * Everything drawn, sorted, with the replacing ranges also as the atomic
   * ranges. Of two replacing ranges that overlap, the one starting first
   * (the longer, when they start together) is kept and the other dropped.
   * @returns {{ decorations: RangeSet, atomic: RangeSet }}
   */
  finish() {
    const sorted = this.ranges.sort((a, b) => a.from - b.from
      || a.value.startSide - b.value.startSide
      || b.to - a.to);
    const kept = [];
    const replaced = [];
    let end = -1;
    for (const range of sorted) {
      // A point decoration with a length is a replacing one.
      if (range.from < range.to && range.value.point) {
        if (range.from < end) continue;
        end = range.to;
        replaced.push(range);
      }
      kept.push(range);
    }
    return { decorations: Decoration.set(kept), atomic: Decoration.set(replaced) };
  }
}

/** Calls `handlers` for the nodes of `tree` in `from`..`to`. `seen` keeps
 *  a node met in two ranges from being drawn twice (and remembers whether
 *  its handler skipped its children). */
function walk(tree, from, to, handlers, draw, seen) {
  tree.iterate({
    from,
    to,
    enter(ref) {
      if (!Object.hasOwn(handlers, ref.name)) return undefined;
      const key = `${ref.name} ${ref.from} ${ref.to}`;
      if (!seen.has(key)) seen.set(key, handlers[ref.name](ref.node, draw) === false);
      return seen.get(key) ? false : undefined;
    },
  });
}

const empty = { decorations: Decoration.none, atomic: RangeSet.empty };

function mapped(value, changes) {
  return { decorations: value.decorations.map(changes), atomic: value.atomic.map(changes) };
}

/**
 * Live decorations for what is on screen, from a ViewPlugin: for inline
 * marks and classes, line classes and small inline widgets (bullets,
 * checkboxes). Cheap on long documents, since only the visible ranges are
 * walked. It may not draw block widgets or hide line breaks (that would
 * change the editor's height after layout); `draw` throws if asked to.
 * @param {Handlers} handlers
 * @returns {Extension}
 */
export function decorateViewport(handlers) {
  const plugin = ViewPlugin.fromClass(class {
    constructor(view) {
      this.stale = false;
      this.dead = false;
      this.build(view);
    }

    update(update) {
      // Never redraw under an IME composition: keep what was drawn,
      // moved along with the text, and redraw once it ends.
      if (update.view.composing) {
        if (update.docChanged) this.value = mapped(this.value, update.changes);
        this.stale = true;
        return;
      }
      if (this.stale || update.docChanged || update.viewportChanged || update.selectionSet
        || syntaxTree(update.startState) !== syntaxTree(update.state)) {
        this.build(update.view);
      }
    }

    build(view) {
      this.stale = false;
      const draw = new Draw(view.state, false);
      const tree = syntaxTree(view.state);
      const seen = new Map();
      for (const { from, to } of view.visibleRanges) walk(tree, from, to, handlers, draw, seen);
      this.value = draw.finish();
    }

    destroy() {
      this.dead = true;
    }
  }, {
    decorations: (p) => p.value.decorations,
    eventHandlers: {
      // A composition that ends without changing the text brings no
      // update of its own: ask for one.
      compositionend(_event, view) {
        setTimeout(() => {
          if (this.stale && !this.dead && !view.composing) view.dispatch({});
        });
      },
    },
  });
  return [
    plugin,
    EditorView.atomicRanges.of((view) => (view.plugin(plugin)?.value ?? empty).atomic),
  ];
}

/** Whether a transaction is IME composition input. */
function composing(tr) {
  return tr.isUserEvent("input.type.compose");
}

/**
 * Whether the selection of `state` touches (see {@link touches}) a range
 * of `decorations` or a node named in `names`.
 * @param {EditorState} state
 * @param {RangeSet} decorations
 * @param {string[]} names
 * @returns {boolean}
 */
function selectionMeets(state, decorations, names) {
  const tree = syntaxTree(state);
  return state.selection.ranges.some((range) => {
    let met = false;
    // Both visit what touches from..to, edges included.
    decorations.between(range.from, range.to, () => {
      met = true;
      return false;
    });
    if (met) return true;
    tree.iterate({
      from: range.from,
      to: range.to,
      enter(ref) {
        if (met) return false;
        if (names.includes(ref.name)) met = true;
        return !met;
      },
    });
    return met;
  });
}

/**
 * Live decorations for the whole document, from a StateField: for block
 * widgets that change the editor's height (images below their line,
 * tables as grids) and anything hiding line breaks. The tree is parsed
 * with `ensureSyntaxTree` for at most 50 ms; text not parsed yet stays
 * source and is drawn when the parser catches up.
 *
 * When it redraws: the whole document is walked again on every change
 * of the document and whenever the parser has moved on (a new syntax
 * tree), since one typed line can change what blocks far below it are (an
 * opened fence swallows the rest). A transaction that only moves the
 * selection redraws nothing unless the renderer's drawing depends on the
 * selection, as `selection` says:
 *
 * - `true` (the default): every selection change redraws;
 * - `false`: none does (images: drawn wherever the cursor is);
 * - a list of node names, for example `["Table"]`: a selection change
 *   redraws only when the old or the new selection touches (the
 *   {@link touches} rule, edges included) a range this field decorates
 *   now or a node so named. A construct the cursor is about to enter is
 *   decorated, and one it is leaving is such a node, so both are redrawn
 *   at once; moves elsewhere keep the decorations as they are.
 *
 * Use it only when you must, keep handlers cheap and return false from
 * nodes whose children you do not need.
 * @param {Handlers} handlers
 * @param {{ selection?: boolean | string[] }} [options]
 * @returns {Extension}
 */
export function decorateDocument(handlers, { selection = true } = {}) {
  const build = (state) => {
    const draw = new Draw(state, true);
    const tree = ensureSyntaxTree(state, state.doc.length, 50) ?? syntaxTree(state);
    walk(tree, 0, state.doc.length, handlers, draw, new Map());
    return draw.finish();
  };
  /** Whether a selection-only transaction changes what is drawn. */
  const selectionMatters = (value, tr) => {
    if (selection === true) return true;
    if (selection === false) return false;
    return selectionMeets(tr.startState, value.decorations, selection)
      || selectionMeets(tr.state, value.decorations, selection);
  };
  return StateField.define({
    create: build,
    update(value, tr) {
      if (composing(tr)) return tr.docChanged ? mapped(value, tr.changes) : value;
      if (tr.docChanged || syntaxTree(tr.startState) !== syntaxTree(tr.state)) return build(tr.state);
      if (tr.selection && selectionMatters(value, tr)) return build(tr.state);
      return value;
    },
    provide: (field) => [
      EditorView.decorations.from(field, (value) => value.decorations),
      EditorView.atomicRanges.of((view) => (view.state.field(field, false) ?? empty).atomic),
    ],
  });
}

/** `pos` moved over every hidden (atomic) range next to it, forward
 *  (`forward`) or backward, stopping at `limit`. */
function pastHidden(view, pos, limit, forward = true) {
  const sets = view.state.facet(EditorView.atomicRanges).map((f) => f(view));
  const more = () => (forward ? pos < limit : pos > limit);
  for (let moved = true; moved && more();) {
    moved = false;
    for (const set of sets) {
      set.between(pos, pos, (from, to) => {
        if (forward && from <= pos && to > pos && to <= limit) {
          pos = to;
          moved = true;
          return false;
        }
        if (!forward && to >= pos && from < pos && from >= limit) {
          pos = from;
          moved = true;
          return false;
        }
        return undefined;
      });
    }
  }
  return pos;
}

/** End (and Cmd+ArrowRight on a Mac), moving or, with `extend`, extending
 *  the selection: CodeMirror's own move to the line's end finds it by the
 *  drawn text, which stops before marks hidden at the end of the line
 *  ("**bold**"), so typing would go inside them. This goes past them. */
function lineEnd(extend) {
  return (view) => {
    const selection = EditorSelection.create(view.state.selection.ranges.map((range) => {
      const moved = view.moveToLineBoundary(range, true);
      const head = pastHidden(view, moved.head, view.state.doc.lineAt(moved.head).to);
      return extend ? EditorSelection.range(range.anchor, head) : EditorSelection.cursor(head, -1);
    }), view.state.selection.mainIndex);
    view.dispatch({ selection, scrollIntoView: true, userEvent: "select" });
    return true;
  };
}

/** Home (and Cmd+ArrowLeft on a Mac), the mirror of lineEnd: goes before
 *  marks hidden at the start of the line ("**Bold** start"), so typing
 *  goes before them, not inside. As CodeMirror's own Home, a line
 *  indented with spaces goes to the end of the indentation first. */
function lineStart(extend) {
  return (view) => {
    const { doc } = view.state;
    const selection = EditorSelection.create(view.state.selection.ranges.map((range) => {
      const moved = view.moveToLineBoundary(range, false);
      const line = doc.lineAt(moved.head);
      let head = pastHidden(view, moved.head, line.from, false);
      if (head === line.from) {
        const space = /^\s*/.exec(doc.sliceString(line.from, Math.min(line.from + 100, line.to)))[0].length;
        if (space && range.head !== line.from + space) head = line.from + space;
      }
      return extend ? EditorSelection.range(range.anchor, head) : EditorSelection.cursor(head, 1);
    }), view.state.selection.mainIndex);
    view.dispatch({ selection, scrollIntoView: true, userEvent: "select" });
    return true;
  };
}

/**
 * The keys live mode moves the cursor with differently because of hidden
 * marks: End goes past marks hidden at the end of the line, Home before
 * those hidden at its start.
 * @returns {Extension}
 */
export function liveKeys() {
  return Prec.high(keymap.of([
    { key: "End", run: lineEnd(false), shift: lineEnd(true), preventDefault: true },
    { mac: "Cmd-ArrowRight", run: lineEnd(false), shift: lineEnd(true), preventDefault: true },
    { key: "Home", run: lineStart(false), shift: lineStart(true), preventDefault: true },
    { mac: "Cmd-ArrowLeft", run: lineStart(false), shift: lineStart(true), preventDefault: true },
  ]));
}
