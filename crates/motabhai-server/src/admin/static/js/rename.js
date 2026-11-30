// Inline rename on the Pages screen: the rename button, or F2 with focus in
// a row, turns the title into an input holding the page's ID, which is its
// directory and the end of its URL. Enter asks (a rename changes the URL),
// Escape gives up. The title itself is a field, changed in the form.

import { feature } from "./features.js";
import { afterMove, confirmMove, lastSegment, parentOf, postMove } from "./moves.js";

feature("[data-pages-table]", (table) => {
  function start(row) {
    const cell = row.querySelector(".title");
    if (!row.dataset.dragKey || !cell || cell.querySelector("input")) return;
    const key = row.dataset.dragKey;
    const oldId = row.dataset.dragId;
    const link = cell.querySelector(".label");
    const input = document.createElement("input");
    input.type = "text";
    input.value = oldId;
    input.className = "rename-input";
    input.setAttribute("aria-label", `ID of ${row.dataset.label}`);
    const buttons = [...cell.querySelectorAll("[data-rename]")];
    link.hidden = true;
    for (const button of buttons) button.hidden = true;
    cell.prepend(input);
    input.focus();
    input.select();

    let busy = false;
    function stop() {
      input.remove();
      link.hidden = false;
      for (const button of buttons) button.hidden = false;
    }
    async function commit() {
      const id = input.value.trim();
      if (busy) return;
      if (!id || id === oldId) return stop();
      busy = true;
      const oldUrl = row.dataset.url;
      // The URL ends with the ID unless the page has a slug of its own.
      const oldSegment = lastSegment(oldUrl);
      const newUrl =
        oldSegment === oldId ? `${oldUrl.replace(/[^/]+\/?$/, "")}${id}/` : oldUrl;
      const confirmed = await confirmMove({
        label: row.dataset.label,
        oldUrl,
        newUrl,
        rename: true,
      });
      if (!confirmed) {
        busy = false;
        input.focus();
        return;
      }
      const moved = await postMove(key, parentOf(key), id);
      if (moved) afterMove(key, moved, `Renamed ${row.dataset.label} to ${id}.`);
      else {
        busy = false;
        input.focus();
      }
    }
    input.addEventListener("keydown", (event) => {
      if (event.key === "Enter") {
        event.preventDefault();
        commit();
      } else if (event.key === "Escape") {
        event.preventDefault();
        stop();
      }
    });
    input.addEventListener("blur", () => {
      // Leaving the input without asking gives up, unless the dialog is up.
      if (!busy && !document.querySelector("dialog[open]")) stop();
    });
  }

  table.addEventListener("click", (event) => {
    const button = event.target.closest("[data-rename]");
    if (button) start(button.closest("tr"));
  });
  table.addEventListener("keydown", (event) => {
    if (event.key !== "F2" || event.target.matches("input[type=text]")) return;
    const row = event.target.closest("tr");
    if (row) {
      event.preventDefault();
      start(row);
    }
  });
});
