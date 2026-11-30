// Bulk actions on the Pages screen: tick pages, then Hide, Unhide or Delete.
// "Select branch" ticks everything under the ticked pages. The server does
// each page on its own and answers with what was done and each refusal;
// the page then reloads and shows that as toasts.

import { ask } from "./confirm.js";
import { feature } from "./features.js";
import { toastAfterLoad } from "./moves.js";
import { reason, toast } from "./toast.js";

const plural = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;

feature("[data-pages-table]", (table) => {
  const bar = document.querySelector("[data-bulk-bar]");
  const count = bar.querySelector("[data-bulk-count]");
  const all = table.querySelector("[data-bulk-all]");
  const boxes = () => [...table.querySelectorAll("[data-bulk-select]")];
  const ticked = () => boxes().filter((box) => box.checked);
  const rowOf = (box) => box.closest("tr");

  function refresh() {
    const chosen = ticked();
    bar.hidden = chosen.length === 0;
    count.textContent = `${chosen.length} selected`;
    all.checked = chosen.length > 0 && chosen.length === boxes().length;
    all.indeterminate = chosen.length > 0 && !all.checked;
  }

  const under = (key) => boxes().filter((box) => box.value.startsWith(`${key}/`));

  table.addEventListener("change", (event) => {
    if (event.target === all) {
      for (const box of boxes()) box.checked = all.checked;
    }
    refresh();
  });
  // Shift-click ticks or clears a page with everything under it.
  table.addEventListener("click", (event) => {
    const box = event.target.closest("[data-bulk-select]");
    if (box && event.shiftKey) {
      for (const inner of under(box.value)) inner.checked = box.checked;
      refresh();
    }
  });
  bar.querySelector("[data-bulk-clear]").addEventListener("click", () => {
    for (const box of boxes()) box.checked = false;
    refresh();
  });
  bar.querySelector("[data-bulk-branch]").addEventListener("click", () => {
    for (const box of ticked()) for (const inner of under(box.value)) inner.checked = true;
    refresh();
  });

  /** The ticked pages with no ticked page above them, and what goes with them. */
  function topLevel() {
    const keys = ticked().map((box) => box.value);
    const top = ticked().filter((box) => !keys.some((key) => box.value.startsWith(`${key}/`)));
    let pages = 0;
    let attachments = 0;
    for (const box of top) {
      pages += Number(rowOf(box).dataset.pages);
      attachments += Number(rowOf(box).dataset.attachments);
    }
    return { top: top.length, pages, attachments };
  }

  async function run(action) {
    const keys = ticked().map((box) => box.value);
    if (!keys.length) return;
    if (action === "delete") {
      const { top, pages, attachments } = topLevel();
      let message = `Delete ${plural(top, "page")}`;
      if (pages > top) message += ` and ${plural(pages - top, "page")} under ${top === 1 ? "it" : "them"}`;
      if (attachments) message += `, with ${plural(attachments, "attachment")}`;
      if (!(await ask(`${message}? This cannot be undone here.`, "Delete"))) return;
    }
    const body = new URLSearchParams({ action });
    for (const key of keys) body.append("key", key);
    let response;
    try {
      response = await fetch("/admin/bulk", {
        method: "POST",
        headers: { "Content-Type": "application/x-www-form-urlencoded", Accept: "application/json" },
        body,
      });
    } catch {
      toast("The admin could not reach the server. Is motabhai serve still running?", "error");
      return;
    }
    if (!response.ok) {
      toast(reason(await response.text(), response.status), "error");
      return;
    }
    const outcome = await response.json();
    const verb = { delete: "Deleted", hide: "Hid", unhide: "Unhid" }[action];
    if (outcome.done.length) {
      toastAfterLoad(`${verb} ${plural(outcome.done.length, "page")}.`);
    }
    for (const refusal of outcome.refused) {
      toastAfterLoad(`${refusal.key}: ${refusal.message}`, "error");
    }
    if (!outcome.done.length && outcome.refused.length) {
      toastAfterLoad("Nothing was changed.", "error");
    }
    location.reload();
  }

  for (const button of bar.querySelectorAll("[data-bulk]")) {
    button.addEventListener("click", () => run(button.dataset.bulk));
  }
  refresh();
});
