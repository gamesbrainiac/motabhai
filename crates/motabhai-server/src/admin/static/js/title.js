// The title of the writing layout (templates/edit.html, `.doc-title`):
// Enter moves on to the body instead of submitting the form, as in a
// document. Focusing the body's textarea is enough, the editor focuses
// itself then (js/editor.js). Ctrl/Cmd+S and Ctrl/Cmd+Enter are untouched.

import { feature } from "./features.js";

feature("input.doc-title", (title) => {
  title.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" || event.isComposing) return;
    if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
    const body = title.form?.querySelector(".doc-body textarea[data-editor]");
    if (!body) return;
    event.preventDefault();
    body.focus();
  });
});
