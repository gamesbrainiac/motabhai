// Applies the scheme chosen with the theme toggle before the page is first
// painted, so a dark admin never flashes light, and likewise the view
// chosen on the edit screen (js/view.js), "split" included. No stored view
// leaves the attribute off, which means the layout's default
// (css/30-page.css). A classic, blocking script on purpose: modules are
// deferred. js/theme.js does the rest.
try {
  const scheme = localStorage.getItem("motabhai:theme");
  if (scheme === "light" || scheme === "dark") {
    document.documentElement.dataset.theme = scheme;
  }
} catch {
  // No storage (a private window, blocked site data): follow the system.
}
try {
  const view = JSON.parse(localStorage.getItem("motabhai:edit-view"));
  if (view === "split" || view === "editor" || view === "preview") {
    document.documentElement.dataset.editView = view;
  }
} catch {
  // No storage, or nothing sensible in it: the layout's default.
}
