// Live or source mode for Markdown editors (design D3).
//
// Live mode (the default) draws the Markdown in place; source mode shows
// it raw, highlighted. The choice is one per browser, remembered under
// "motabhai:editor-mode" through storage.js; when storage is unavailable
// nothing is remembered and the editors are in live mode.
//
// Each Markdown editor holds its mode-dependent extensions in its own
// CodeMirror Compartment, so switching mode reconfigures only that
// compartment: the document, the selection and the undo history are left
// as they are. The Markdown views on the page are kept in a registry so a
// switch applies to all of them at once, and an editor attached later (a
// flow block added by htmx) opens in the current mode. A view leaves the
// registry when it is destroyed (core.js destroys the editors htmx swaps
// out of the page) or, should it be found first, when its DOM is no
// longer in the page.
//
// A Markdown editor whose textarea has data-mode="source" is always in
// source mode, whatever the page's mode: a notebook's Markdown cells,
// which have their own Preview button instead (cells.js). Its toolbar has
// no Source button.
//
// Each Markdown editor's .code-editor carries data-mode="live" or
// "source", kept current; css/46-live-core.css and the browser scenarios
// read it. HTML and TOML editors never get the compartment, and core.js
// marks their .code-editor data-mode="source".

import { Compartment, ViewPlugin } from "../../vendor/codemirror.js";
import { read, write } from "../storage.js";
import { live } from "./live/index.js";

/** @typedef {"live" | "source"} Mode */

const KEY = "motabhai:editor-mode";

/** @type {Mode} */
let current = read(KEY, "live") === "source" ? "source" : "live";

/** Every registered Markdown view, with its compartment and textarea. */
const views = new Map();

/** Called with the new mode after every switch. */
const listeners = new Set();

/** The extensions the Markdown editor over `textarea` has in `mode`. */
function extensionsFor(mode, textarea) {
  return mode === "live" && !sourceOnly(textarea) ? live(textarea) : [];
}

/**
 * Whether the Markdown editor over `textarea` is always in source mode.
 * @param {HTMLTextAreaElement} textarea
 */
export function sourceOnly(textarea) {
  return textarea.dataset.mode === "source";
}

/** Marks the view's .code-editor with the mode it is in. */
function label(view, textarea) {
  const wrap = view.dom.closest(".code-editor");
  if (wrap) wrap.dataset.mode = sourceOnly(textarea) ? "source" : current;
}

/** Drops the views whose DOM has left the page. */
function prune() {
  for (const view of views.keys()) {
    if (!view.dom.isConnected) views.delete(view);
  }
}

document.addEventListener("htmx:afterSwap", prune);

/**
 * The mode the Markdown editors are in.
 * @returns {Mode}
 */
export function getMode() {
  return current;
}

/**
 * Puts every Markdown editor on the page in `mode` (anything but "source"
 * means "live"), makes it the mode of editors attached from now on,
 * remembers it in this browser and tells the listeners.
 * @param {Mode} mode
 */
export function setMode(mode) {
  current = mode === "source" ? "source" : "live";
  write(KEY, current);
  prune();
  for (const [view, { compartment, textarea }] of views) {
    view.dispatch({ effects: compartment.reconfigure(extensionsFor(current, textarea)) });
    label(view, textarea);
  }
  for (const listener of listeners) listener(current);
}

/**
 * Calls `listener(mode)` after every switch of mode, for as long as the
 * page lives (toolbar.js keeps its Source buttons current this way).
 * @param {(mode: Mode) => void} listener
 */
export function onModeChange(listener) {
  listeners.add(listener);
}

/**
 * The extension a Markdown editor over `textarea` gets for its mode: a
 * fresh compartment holding the current mode's extensions, and a plugin
 * that registers the view while it exists and marks its .code-editor.
 * core.js puts it in every Markdown editor, and only Markdown editors.
 * @param {HTMLTextAreaElement} textarea
 * @returns {import("../../vendor/codemirror.js").Extension}
 */
export function modeExtension(textarea) {
  const compartment = new Compartment();
  return [
    compartment.of(extensionsFor(current, textarea)),
    ViewPlugin.define((view) => {
      views.set(view, { compartment, textarea });
      label(view, textarea);
      return { destroy: () => views.delete(view) };
    }),
  ];
}
