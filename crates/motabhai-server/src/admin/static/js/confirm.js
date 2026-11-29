// Asks in a dialog before a button sends its form:
// <button type="button" data-confirm="Delete x?" data-confirm-button="Delete">.
// The button is not a submit button, so without this script nothing is sent.

import { feature } from "./features.js";

/** Asks `message` in the page's dialog; resolves to whether it was confirmed. */
export function ask(message, confirmLabel = "OK") {
  const dialog = document.querySelector("[data-confirm-dialog]");
  if (!dialog) return Promise.resolve(false);
  dialog.querySelector(".dialog-message").textContent = message;
  dialog.querySelector("[data-confirm-ok]").textContent = confirmLabel;
  dialog.returnValue = "";
  dialog.showModal();
  return new Promise((resolve) => {
    dialog.addEventListener("close", () => resolve(dialog.returnValue === "ok"), { once: true });
  });
}

feature("button[data-confirm]", (button) => {
  button.addEventListener("click", async () => {
    if (await ask(button.dataset.confirm, button.dataset.confirmButton)) {
      button.form.requestSubmit();
    }
  });
});
