// Sends a form again with an action, as soon as a choice is made:
// <input type="radio" data-submit-action="format"> posts `_action=format`,
// which shows the form for the choice with what was typed kept.

import { feature } from "./features.js";

feature("[data-submit-action]", (input) => {
  input.addEventListener("change", () => {
    const action = document.createElement("input");
    action.type = "hidden";
    action.name = "_action";
    action.value = input.dataset.submitAction;
    input.form.append(action);
    input.form.submit();
  });
});
