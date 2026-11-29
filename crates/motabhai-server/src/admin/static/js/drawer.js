// On narrow screens the sidebar is a drawer behind the menu button. It
// closes on Escape, on the backdrop, and when a link in it is followed.

import { feature } from "./features.js";

feature("[data-drawer-toggle]", (button) => {
  const shell = document.querySelector("[data-shell]");
  const sidebar = document.getElementById(button.getAttribute("aria-controls"));
  if (!shell || !sidebar) return;

  const set = (open) => {
    shell.toggleAttribute("data-drawer-open", open);
    button.setAttribute("aria-expanded", String(open));
    if (open) {
      sidebar.querySelector("a, button, input")?.focus();
    } else if (sidebar.contains(document.activeElement)) {
      button.focus();
    }
  };

  button.addEventListener("click", () => set(!shell.hasAttribute("data-drawer-open")));
  document.querySelector("[data-drawer-close]")?.addEventListener("click", () => set(false));
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && !event.defaultPrevented && shell.hasAttribute("data-drawer-open")) {
      set(false);
    }
  });
  sidebar.addEventListener("click", (event) => {
    if (event.target.closest("a[href]")) set(false);
  });
});
