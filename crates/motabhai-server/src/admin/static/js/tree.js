// The sidebar's page tree: opening and closing branches, fetching the
// children of a branch the first time it opens, "Show more" in long
// branches, remembering what is open, and the filter box.
//
// The server renders the root's children and the ancestors of the page
// being edited. Which branches people opened or closed is kept per site in
// localStorage as { "<content path>": true | false } and applied again on
// every page, fetching branches as needed. The ancestors of the current
// page stay open whatever was stored.

import { feature } from "./features.js";
import { read, write } from "./storage.js";
import { reason, toast } from "./toast.js";

/** How long typing pauses before the filter asks the server. */
const FILTER_DELAY = 150;

/** The rows an admin URL answers, as a fragment; throws with the reason. */
async function fragment(url) {
  let response;
  try {
    response = await fetch(url, { headers: { Accept: "text/html" } });
  } catch {
    throw new Error("The admin could not reach the server. Is motabhai serve still running?");
  }
  const text = await response.text();
  if (!response.ok) throw new Error(reason(text, response.status));
  const template = document.createElement("template");
  template.innerHTML = text;
  return template.content;
}

const toggleOf = (node) => node.querySelector(":scope > .row > [data-tree-toggle]");
const branchOf = (node) => node.querySelector(":scope > .branch");
const isOpen = (node) => toggleOf(node)?.getAttribute("aria-expanded") === "true";

feature("[data-tree]", (box) => {
  const storageKey = `motabhai:tree:${box.dataset.site}`;
  const state = read(storageKey, {}) || {};
  const root = box.querySelector("[data-tree-root]");
  const results = box.querySelector("[data-tree-results]");
  const input = box.querySelector("[data-tree-filter]");

  async function setOpen(node, open, remember) {
    const toggle = toggleOf(node);
    const branch = branchOf(node);
    if (!toggle || !branch) return;
    if (open && !branch.hasAttribute("data-loaded")) {
      toggle.setAttribute("aria-busy", "true");
      try {
        branch.replaceChildren(await fragment(branch.dataset.children));
        branch.setAttribute("data-loaded", "");
      } catch (error) {
        toast(error.message, "error");
        return;
      } finally {
        toggle.removeAttribute("aria-busy");
      }
      if (root.contains(node)) restore(branch);
    }
    branch.hidden = !open;
    toggle.setAttribute("aria-expanded", String(open));
    // Only the tree itself is remembered, not the filter's results.
    if (remember && root.contains(node)) {
      state[node.dataset.key] = open;
      write(storageKey, state);
    }
  }

  // Applies what was stored to the rows within `container`.
  function restore(container) {
    for (const node of container.querySelectorAll("li.node")) {
      const wanted = state[node.dataset.key];
      if (wanted === undefined || !toggleOf(node) || wanted === isOpen(node)) continue;
      if (!wanted && node.querySelector('[aria-current="page"]')) continue;
      setOpen(node, wanted, false);
    }
  }

  async function more(button) {
    const item = button.closest("li");
    const list = item.parentElement;
    button.disabled = true;
    let rows;
    try {
      rows = await fragment(button.dataset.more);
    } catch (error) {
      toast(error.message, "error");
      button.disabled = false;
      return;
    }
    for (const row of [...rows.children]) {
      const key = row.dataset.key;
      // The page being edited may already be shown after the button.
      if (key && list.querySelector(`:scope > li.node[data-key="${CSS.escape(key)}"]`)) continue;
      list.insertBefore(row, item);
    }
    item.remove();
    if (root.contains(list)) restore(list);
  }

  box.addEventListener("click", (event) => {
    const toggle = event.target.closest("[data-tree-toggle]");
    if (toggle) {
      setOpen(toggle.closest("li.node"), !isOpen(toggle.closest("li.node")), true);
      return;
    }
    const button = event.target.closest("[data-more]");
    if (button) more(button);
  });

  // The filter: the server narrows the whole tree, so pages in branches
  // that were never opened are found too.
  let timer;
  let asked = 0;
  async function filter() {
    const query = input.value.trim();
    const mine = ++asked;
    if (!query) {
      results.hidden = true;
      results.replaceChildren();
      root.hidden = false;
      return;
    }
    let found;
    try {
      found = await fragment(`/admin/tree/filter?q=${encodeURIComponent(query)}`);
    } catch (error) {
      toast(error.message, "error");
      return;
    }
    // An answer overtaken by later typing is dropped.
    if (mine !== asked) return;
    results.replaceChildren(found);
    results.hidden = false;
    root.hidden = true;
  }
  input?.addEventListener("input", () => {
    clearTimeout(timer);
    timer = setTimeout(filter, FILTER_DELAY);
  });
  input?.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && input.value) {
      event.preventDefault();
      input.value = "";
      clearTimeout(timer);
      filter();
    } else if (event.key === "Enter") {
      // Enter goes to the first match.
      event.preventDefault();
      const first = results.querySelector(".row.match .label") || results.querySelector(".label");
      if (!results.hidden && first) first.click();
    }
  });

  restore(root);
});
