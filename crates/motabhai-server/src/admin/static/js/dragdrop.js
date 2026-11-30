// Dragging a page onto another in the sidebar tree or on the Pages screen
// moves it under that page (children have no manual order, so this never
// reorders). Rows carry data-drag-key and data-drag-id to be dragged and
// data-drop-key to be dropped on; every row has data-url, the page's URL.
// A dialog confirms first, and the server still decides: a refusal is a
// toast and nothing moves. "Move or rename" remains for the keyboard.

import { afterMove, confirmMove, lastSegment, parentOf, postMove, urlUnder } from "./moves.js";

let dragged = null;

const nameOf = (row) =>
  (row.dataset.label || row.querySelector(".label")?.textContent || row.dataset.dragKey).trim();

/** Whether the dragged page may be dropped on `row`, as far as is clear here. */
function accepts(row) {
  if (!dragged || !row) return false;
  const key = dragged.dataset.dragKey;
  const target = row.dataset.dropKey;
  if (!target || target === key || target.startsWith(`${key}/`)) return false;
  // Already there.
  return target !== parentOf(key);
}

function clear() {
  for (const row of document.querySelectorAll(".drop-target, .dragging")) {
    row.classList.remove("drop-target", "dragging");
  }
}

document.addEventListener("dragstart", (event) => {
  const row = event.target.closest?.("[data-drag-key]");
  if (!row) return;
  dragged = row;
  row.classList.add("dragging");
  if (event.dataTransfer) {
    event.dataTransfer.effectAllowed = "move";
    event.dataTransfer.setData("text/plain", row.dataset.dragKey);
  }
});

function over(event) {
  const row = event.target.closest?.("[data-drop-key]");
  if (!accepts(row)) return null;
  event.preventDefault();
  if (event.dataTransfer) event.dataTransfer.dropEffect = "move";
  return row;
}

document.addEventListener("dragover", (event) => {
  const row = over(event);
  for (const old of document.querySelectorAll(".drop-target")) {
    if (old !== row) old.classList.remove("drop-target");
  }
  row?.classList.add("drop-target");
});

document.addEventListener("dragleave", (event) => {
  const row = event.target.closest?.("[data-drop-key]");
  if (row && !row.contains(event.relatedTarget)) row.classList.remove("drop-target");
});

document.addEventListener("drop", async (event) => {
  const target = over(event);
  const source = dragged;
  clear();
  dragged = null;
  if (!target || !source) return;
  const key = source.dataset.dragKey;
  const id = source.dataset.dragId;
  const oldUrl = source.dataset.url;
  const confirmed = await confirmMove({
    label: nameOf(source),
    parentLabel: nameOf(target),
    oldUrl,
    // A page keeps its own slug, so its last segment goes with it.
    newUrl: urlUnder(target.dataset.url, lastSegment(oldUrl)),
  });
  if (!confirmed) return;
  const moved = await postMove(key, target.dataset.dropKey, id);
  if (moved) afterMove(key, moved, `Moved ${nameOf(source)} under ${nameOf(target)}.`);
});

document.addEventListener("dragend", () => {
  clear();
  dragged = null;
});
