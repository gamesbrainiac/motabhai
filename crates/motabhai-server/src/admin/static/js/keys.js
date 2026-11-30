// Single-key shortcuts: "/" focuses the sidebar's filter, "g" then "d"
// goes to the dashboard and "g" then "p" to Pages, "n" to New and "?"
// lists them. None fires while a person
// types (in a field or the code editor), with a dialog open, or with Ctrl,
// Cmd or Alt held; Ctrl+K and Ctrl+S are handled where they belong
// (js/palette.js, js/shortcuts.js).

/** Shows the list of shortcuts. */
export function showShortcuts() {
  const dialog = document.querySelector("[data-shortcuts-dialog]");
  if (dialog && !dialog.open) dialog.showModal();
}

function typing(target) {
  return (
    target instanceof Element &&
    (target.closest("input, textarea, select, [contenteditable]") !== null ||
      target.closest(".cm-editor") !== null)
  );
}

function focusFilter() {
  const filter = document.querySelector("[data-tree-filter]");
  if (!filter) return false;
  // On a narrow screen the sidebar is a drawer; open it first.
  if (filter.getClientRects().length === 0) {
    document.querySelector("[data-drawer-toggle]")?.click();
  }
  filter.focus();
  return true;
}

// Whether "g" was the last key. Any other key or a click forgets it; there
// is no time limit, so a slow machine cannot lose the "p" that follows.
let pending = false;

function forget() {
  pending = false;
}

document.addEventListener("mousedown", forget);

document.addEventListener("keydown", (event) => {
  if (event.defaultPrevented || event.isComposing || event.repeat) return;
  if (event.ctrlKey || event.metaKey || event.altKey) return;
  if (typing(event.target) || document.querySelector("dialog[open]")) return;

  if (pending) {
    forget();
    const to = { d: "/admin/", p: "/admin/pages" }[event.key];
    if (to) {
      event.preventDefault();
      location.assign(to);
      return;
    }
  }
  switch (event.key) {
    case "/":
      if (focusFilter()) event.preventDefault();
      break;
    case "g":
      pending = true;
      break;
    case "n":
      event.preventDefault();
      location.assign("/admin/new");
      break;
    case "?":
      event.preventDefault();
      showShortcuts();
      break;
    default:
  }
});
