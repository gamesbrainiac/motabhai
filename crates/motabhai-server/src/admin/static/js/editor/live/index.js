// Live mode: Markdown drawn in place while it stays Markdown underneath.
//
// Live mode is a layer of decorations over the unchanged document (design
// D1), so what is saved is always exactly what was typed. Each construct
// has its own module, and this one composes them into the extensions
// editor/mode.js puts in a Markdown editor's compartment when the mode is
// live; in source mode that compartment is empty, so none of this runs.
//
// What the modules share (the syntax tree walk, the rule for when the
// selection "touches" a construct, sorting, atomic ranges, composition
// safety) is in live/core.js: a module imports decorateViewport or
// decorateDocument from there, and touches or touchesLine when it needs
// the rule outside a handler, and never from this file. The core also
// gives live mode's own cursor keys (liveKeys), composed here.

import { inline } from "./inline.js";
import { blocks } from "./blocks.js";
import { tasks } from "./tasks.js";
import { images } from "./images.js";
import { tables } from "./tables.js";
import { liveKeys } from "./core.js";

/**
 * The extensions of live mode for the Markdown editor over `textarea`, one
 * group per module. images() is given the textarea's data-image-base (the
 * built page's URL that relative image addresses resolve against, design
 * D7), or null when it has none, as on a hidden record.
 * @param {HTMLTextAreaElement} textarea
 * @returns {import("../../../vendor/codemirror.js").Extension}
 */
export function live(textarea) {
  return [
    inline(), blocks(), tasks(), images(textarea.dataset.imageBase || null), tables(), liveKeys(),
  ];
}
