// The code editor: Markdown, HTML and TOML textareas (data-editor) are
// replaced on screen by a CodeMirror 6 view, and text and strings
// textareas (data-autogrow) grow with what they hold.
//
// This file only registers the two features. The editor itself lives in
// js/editor/, one module per concern, so that work on one part (the
// toolbar, live preview, the slash menu, typing shortcuts) touches one
// file:
//
//   editor/core.js      attaching a view to a textarea, keys, sync, count
//   editor/toolbar.js   the formatting tools and the toolbar
//   editor/mode.js      live or source mode for Markdown editors
//   editor/live/*.js    what live mode draws, one module per construct
//   editor/slash.js     the slash menu and the empty-editor hint
//   editor/input.js     typing shortcuts

import { feature } from "./features.js";
import { attachEditor, attachAutogrow } from "./editor/core.js";

feature("textarea[data-editor]", attachEditor);
feature("textarea[data-autogrow]", attachAutogrow);
