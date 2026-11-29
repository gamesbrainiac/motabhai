// Attaching behaviour to markup.
//
// A feature registers a CSS selector, usually a data-* attribute, and a
// function that sets up one matching element. Each element is set up once:
// when the page loads, and when htmx swaps markup in (the flow block
// buttons replace #fields), only the new elements are.

const features = [];

/** Calls `attach(element)` once for every element matching `selector`. */
export function feature(selector, attach) {
  features.push({ selector, attach, done: new WeakSet() });
}

function attachWithin(root) {
  for (const { selector, attach, done } of features) {
    const found = [...root.querySelectorAll(selector)];
    if (root instanceof Element && root.matches(selector)) {
      found.unshift(root);
    }
    for (const element of found) {
      if (!done.has(element)) {
        done.add(element);
        attach(element);
      }
    }
  }
}

/** Attaches every registered feature now and after each htmx swap. */
export function start() {
  attachWithin(document);
  document.addEventListener("htmx:afterSwap", () => attachWithin(document));
}
