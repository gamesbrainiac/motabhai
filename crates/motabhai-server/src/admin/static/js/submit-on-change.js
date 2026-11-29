// Sends a select's form as soon as a choice is made:
// <select data-submit-on-change>.

import { feature } from "./features.js";

feature("[data-submit-on-change]", (input) => {
  input.addEventListener("change", () => input.form.submit());
});
