// The view toggle of the edit screen: the form and the preview side by
// side ("split"), the form alone ("editor") or the preview alone
// ("preview"). The choice is kept in localStorage and put on <html> as
// data-edit-view by theme-init.js before the first paint; the styles in
// css/30-page.css do the showing and hiding.
//
// A screen too narrow for both shows one or the other: there the split
// choice is not offered, and a stored "split" shows the form.

import { feature } from "./features.js";
import { write } from "./storage.js";

const KEY = "motabhai:edit-view";
const narrow = window.matchMedia("(max-width: 1199.98px)");

/** The view on screen now. */
function current() {
  const chosen = document.documentElement.dataset.editView || "split";
  return chosen === "split" && narrow.matches ? "editor" : chosen;
}

function show() {
  for (const button of document.querySelectorAll("[data-view-choice]")) {
    button.setAttribute("aria-pressed", String(button.dataset.viewChoice === current()));
  }
}

function choose(view) {
  write(KEY, view);
  if (view === "split") delete document.documentElement.dataset.editView;
  else document.documentElement.dataset.editView = view;
  show();
}

feature("[data-view-choice]", (button) => {
  button.addEventListener("click", () => choose(button.dataset.viewChoice));
  show();
});

narrow.addEventListener("change", show);
