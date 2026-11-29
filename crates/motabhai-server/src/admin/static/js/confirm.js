// Asks before a form is sent: <form data-confirm="Delete x?">.

import { feature } from "./features.js";

feature("form[data-confirm]", (form) => {
  form.addEventListener("submit", (event) => {
    if (!window.confirm(form.dataset.confirm)) {
      event.preventDefault();
    }
  });
});
