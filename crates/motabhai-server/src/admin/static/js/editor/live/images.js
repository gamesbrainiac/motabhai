// Live images: an image's Markdown shown with the picture below its line,
// resolved against the built page (the textarea's data-image-base) and loaded
// only from the admin's own origin; anything else, or a picture that fails to
// load, shows a placeholder naming the alt text and the address as written.
// Images change line heights, so they come from a StateField (design D7).
// Styled by css/46-live-images.css.
//
// A placeholder caused by a load error tries again when a build finishes: the
// build status indicator (js/build-status.js) sets data-state on
// [data-build-status] as the status stream reports, and this module observes
// that attribute, so build-status.js needs no change. It also tries again
// when the window regains focus.

import { WidgetType } from "../../../vendor/codemirror.js";
import { decorateDocument } from "./core.js";

/** Callbacks of the placeholders waiting for a build; see retryAll. */
const waiting = new Set();
let watching = false;

function retryAll() {
  for (const retry of [...waiting]) retry();
}

/** Starts, once, the two signals that a failed image may load now. */
function watch() {
  if (watching) return;
  watching = true;
  window.addEventListener("focus", retryAll);
  const observer = new MutationObserver((records) => {
    // A build ended: the indicator leaves "building" for another state.
    if (records.some((r) => r.target.dataset.state && r.target.dataset.state !== "building"
      && r.oldValue === "building")) retryAll();
  });
  for (const indicator of document.querySelectorAll("[data-build-status]")) {
    observer.observe(indicator, { attributes: true, attributeFilter: ["data-state"], attributeOldValue: true });
  }
}

/**
 * Where an image address leads: the URL to load, or why it may not be.
 * @param {string} src The address as written.
 * @param {string | null} base The built page's path, or null.
 * @returns {{ url: string | null, reason: string }}
 */
function resolve(src, base) {
  if (!base) return { url: null, reason: "this page is not built" };
  if (!src) return { url: null, reason: "no address" };
  try {
    const url = new URL(src, new URL(base, location.origin));
    if (url.origin !== location.origin) return { url: null, reason: "on another site" };
    return { url: url.href, reason: "" };
  } catch {
    return { url: null, reason: "not an address" };
  }
}

function placeholder(alt, src, reason) {
  const box = document.createElement("span");
  box.className = "cm-live-image-missing";
  box.setAttribute("role", "img");
  box.setAttribute("aria-label", `${alt || "image"}: ${src}${reason ? ` (${reason})` : ""}`);
  for (const [className, text] of [["cm-live-image-alt", alt], ["cm-live-image-src", src], ["cm-live-image-why", reason]]) {
    if (!text) continue;
    const part = document.createElement("span");
    part.className = className;
    part.textContent = text;
    box.append(part, " ");
  }
  return box;
}

class ImageWidget extends WidgetType {
  constructor(src, alt, base) {
    super();
    this.src = src;
    this.alt = alt;
    this.base = base;
    this.target = resolve(src, base);
  }

  eq(other) {
    return other.src === this.src && other.alt === this.alt && other.target.url === this.target.url
      && other.target.reason === this.target.reason;
  }

  toDOM(view) {
    const wrap = document.createElement("div");
    wrap.className = "cm-live-image";
    wrap.addEventListener("mousedown", (event) => {
      event.preventDefault();
      view.dispatch({ selection: { anchor: view.posAtDOM(wrap) }, scrollIntoView: true });
      view.focus();
    });
    this.show(wrap, view);
    return wrap;
  }

  show(wrap, view) {
    const { url, reason } = this.target;
    if (!url) {
      wrap.replaceChildren(placeholder(this.alt, this.src, reason));
      return;
    }
    const img = document.createElement("img");
    img.loading = "lazy";
    img.alt = this.alt;
    img.draggable = false;
    img.addEventListener("error", () => {
      const retry = () => {
        if (!wrap.isConnected) {
          waiting.delete(retry);
          return;
        }
        waiting.delete(retry);
        this.show(wrap, view);
      };
      waiting.add(retry);
      wrap.replaceChildren(placeholder(this.alt, this.src, "not found"));
    });
    img.src = url;
    wrap.replaceChildren(img);
  }

  ignoreEvent() {
    return true;
  }
}

/**
 * The live extensions for this module's constructs.
 * @param {string | null} [base] The built page's path that relative image
 *   addresses resolve against, or null (hidden record, new page).
 * @returns {import("../../../vendor/codemirror.js").Extension}
 */
export function images(base = null) {
  watch();
  return decorateDocument({
    // An image in a table cell stays text in the grid (tables.js): a
    // picture below the row would land inside the grid or under it.
    Table: () => false,
    // Nothing in these is an image: skip them.
    FencedCode: () => false,
    CodeBlock: () => false,
    HTMLBlock: () => false,
    Image(node, draw) {
      const { doc } = draw.state;
      const marks = node.getChildren("LinkMark");
      const url = node.getChild("URL");
      const alt = marks.length > 1 ? doc.sliceString(marks[0].to, marks[1].from) : "";
      let src = url ? doc.sliceString(url.from, url.to).trim() : "";
      if (src.startsWith("<") && src.endsWith(">")) src = src.slice(1, -1);
      draw.widget(doc.lineAt(node.to).to, new ImageWidget(src, alt, base), { block: true, side: 1 });
      return false;
    },
    // Drawn wherever the cursor is: moving it redraws nothing.
  }, { selection: false });
}
