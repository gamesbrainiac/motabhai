// Applies the scheme chosen with the theme toggle before the page is first
// painted, so a dark admin never flashes light. A classic, blocking script
// on purpose: modules are deferred. js/theme.js does the rest.
try {
  const scheme = localStorage.getItem("motabhai:theme");
  if (scheme === "light" || scheme === "dark") {
    document.documentElement.dataset.theme = scheme;
  }
} catch {
  // No storage (a private window, blocked site data): follow the system.
}
