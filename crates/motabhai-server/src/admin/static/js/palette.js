// The command palette: Ctrl+K (Cmd+K on a Mac) opens a dialog that
// searches pages and actions through /admin/search as you type. Arrows
// move, Enter goes, Escape closes. With nothing typed it also offers the
// pages visited most recently, which are kept in localStorage per site.
//
// A result is a link, or a button with data-command for something only the
// browser can do; the commands are listed in `commands` below.

import { feature } from "./features.js";
import { read, write } from "./storage.js";
import { showShortcuts } from "./keys.js";
import { toggle as toggleTheme } from "./theme.js";

const RECENT = 8;
const DELAY = 80;

const commands = {
  "toggle-theme": toggleTheme,
  shortcuts: showShortcuts,
};

/** The page being edited, if this is an edit page. */
function currentPage() {
  const head = document.querySelector("[data-page-key]");
  return head
    ? { key: head.dataset.pageKey, title: head.dataset.pageTitle, path: head.dataset.pagePath }
    : null;
}

function editUrl(key) {
  return `/admin/edit?key=${encodeURIComponent(key).replaceAll("%2F", "/").replaceAll("%3A", ":")}`;
}

feature("[data-palette]", (dialog) => {
  const input = dialog.querySelector("[data-palette-input]");
  const results = dialog.querySelector("[data-palette-results]");
  const storeKey = `motabhai:recent:${dialog.dataset.site}`;
  const page = currentPage();
  let selected = -1;
  let timer = null;
  let request = null;

  // Remember this page as visited.
  if (page) {
    const others = read(storeKey, []).filter((p) => p.key !== page.key);
    write(storeKey, [page, ...others].slice(0, RECENT + 1));
  }

  const items = () => [...results.querySelectorAll("[data-result]")];

  function select(at) {
    const all = items();
    for (const item of all) item.closest("li")?.removeAttribute("aria-selected");
    if (all.length === 0) {
      selected = -1;
      input.removeAttribute("aria-activedescendant");
      return;
    }
    selected = (at + all.length) % all.length;
    const item = all[selected];
    const row = item.closest("li");
    if (!row.id) row.id = `result-${selected}`;
    row.setAttribute("aria-selected", "true");
    input.setAttribute("aria-activedescendant", row.id);
    item.scrollIntoView({ block: "nearest" });
  }

  /** The pages visited lately, other than this one, as a group of results. */
  function recent() {
    const visited = read(storeKey, []).filter((p) => !page || p.key !== page.key).slice(0, RECENT);
    if (visited.length === 0) return null;
    const group = document.createElement("ul");
    group.className = "result-group";
    group.setAttribute("role", "presentation");
    group.dataset.group = "recent";
    const heading = document.createElement("li");
    heading.className = "result-heading";
    heading.setAttribute("role", "presentation");
    heading.textContent = "Recent";
    group.append(heading);
    for (const visit of visited) {
      const row = document.createElement("li");
      row.className = "result";
      row.setAttribute("role", "option");
      const link = document.createElement("a");
      link.className = "result-link";
      link.setAttribute("data-result", "");
      link.href = editUrl(visit.key);
      const title = document.createElement("span");
      title.className = "result-title";
      title.textContent = visit.title;
      const meta = document.createElement("span");
      meta.className = "result-meta";
      const code = document.createElement("code");
      code.textContent = visit.path;
      meta.append(code);
      link.append(title, " ", meta);
      row.append(link);
      group.append(row);
    }
    return group;
  }

  async function search(query) {
    request?.abort();
    request = new AbortController();
    const url = new URL(dialog.dataset.search, location.href);
    url.searchParams.set("q", query);
    if (page) url.searchParams.set("page", page.key);
    let html;
    try {
      const response = await fetch(url, { signal: request.signal, headers: { Accept: "text/html" } });
      html = response.ok
        ? await response.text()
        : '<p class="result-note">The site does not load, so nothing can be searched. The page behind this shows why.</p>';
    } catch (error) {
      if (error.name === "AbortError") return;
      html = '<p class="result-note">The search failed.</p>';
    }
    results.innerHTML = html;
    if (query.trim() === "") {
      const group = recent();
      if (group) {
        const before = results.querySelector('[data-group="actions"]');
        if (before) before.before(group);
        else results.append(group);
      }
    }
    results.dataset.query = query;
    select(0);
  }

  function open() {
    if (dialog.open) return;
    input.value = "";
    dialog.showModal();
    delete results.dataset.query;
    search("");
    input.focus();
  }

  function run(item) {
    const name = item.dataset.command;
    if (!name) return;
    dialog.close();
    commands[name]?.();
  }

  input.addEventListener("input", () => {
    clearTimeout(timer);
    timer = setTimeout(() => search(input.value), DELAY);
  });

  input.addEventListener("keydown", (event) => {
    if (event.isComposing) return;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      select(selected + 1);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      select(selected - 1);
    } else if (event.key === "Enter") {
      event.preventDefault();
      items()[selected]?.click();
    }
  });

  results.addEventListener("click", (event) => {
    const item = event.target.closest("[data-result]");
    if (item) run(item);
  });
  results.addEventListener("mousemove", (event) => {
    const item = event.target.closest("[data-result]");
    const at = item ? items().indexOf(item) : -1;
    if (at >= 0 && at !== selected) select(at);
  });

  // A click on the backdrop closes it.
  dialog.addEventListener("click", (event) => {
    if (event.target === dialog) dialog.close();
  });
  dialog.addEventListener("close", () => {
    clearTimeout(timer);
    request?.abort();
  });

  for (const button of document.querySelectorAll("[data-palette-open]")) {
    button.addEventListener("click", open);
  }
  // In the capture phase, so the code editor's own keys do not get there first.
  document.addEventListener(
    "keydown",
    (event) => {
      // Not with Shift: Ctrl/Cmd+Shift+K is the editor's link shortcut.
      if ((event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && event.key.toLowerCase() === "k") {
        event.preventDefault();
        event.stopPropagation();
        open();
      }
    },
    true,
  );
});
