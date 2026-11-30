// The theme toggle: light, dark, or following the system. The choice is
// kept in localStorage as "light" or "dark" (nothing for the system), and
// theme-init.js applies it before the first paint of every page.

import { feature } from "./features.js";

const KEY = "motabhai:theme";

function current() {
  return document.documentElement.dataset.theme || "system";
}

function show() {
  for (const button of document.querySelectorAll("[data-theme-choice]")) {
    button.setAttribute("aria-pressed", String(button.dataset.themeChoice === current()));
  }
}

function choose(scheme) {
  try {
    if (scheme === "system") localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, scheme);
  } catch {
    // Applies to this page only.
  }
  if (scheme === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = scheme;
  show();
}

feature("[data-theme-choice]", (button) => {
  button.addEventListener("click", () => choose(button.dataset.themeChoice));
  show();
});

/** Switches between light and dark, whichever is on screen now. */
export function toggle() {
  const dark = window.matchMedia("(prefers-color-scheme: dark)").matches;
  choose((document.documentElement.dataset.theme || (dark ? "dark" : "light")) === "dark" ? "light" : "dark");
}
