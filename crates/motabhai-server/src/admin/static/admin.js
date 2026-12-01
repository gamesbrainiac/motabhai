// The admin's entry module, loaded by every admin page as
// <script type="module">. It imports one module per feature from js/ and
// starts them. There is no bundler: the browser follows the imports, and
// every file is served from the binary under the same versioned URL.
//
// A feature is attached to the elements that carry its data-* attribute,
// on load and again after htmx swaps new markup in (see js/features.js).
// To add one, write js/<feature>.js and import it here.
//
// theme-init.js is not imported here: it is a classic script in <head>,
// so the scheme applies before the first paint.

import { start } from "./js/features.js";
import "./js/shortcuts.js";
import "./js/confirm.js";
import "./js/submit-on-change.js";
import "./js/submit-action.js";
import "./js/toast.js";
import "./js/theme.js";
import "./js/tree.js";
import "./js/drawer.js";
import "./js/panels.js";
import "./js/editor.js";
import "./js/title.js";
import "./js/preview.js";
import "./js/draft.js";
import "./js/cells.js";
import "./js/run.js";
import "./js/view.js";
import "./js/palette.js";
import "./js/keys.js";
import "./js/dragdrop.js";
import "./js/rename.js";
import "./js/bulk.js";
import "./js/media.js";
import "./js/local-time.js";
import "./js/build-status.js";
import "./js/deploy.js";

start();
