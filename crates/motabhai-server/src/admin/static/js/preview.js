// The live preview: while a record's form is edited, the frame beside it
// shows the page as it would be if saved now.
//
// <form data-preview="/admin/preview?key=..."> names the endpoint, which
// takes the form as a save does and answers with the rendered page, or
// with 422 and the problems as JSON while the input would be refused.
// Nothing is saved by it.
//
// - Every `input` or `change` in the form, and every htmx swap of its
//   fields (the flow block buttons), asks for a preview once typing has
//   paused for DEBOUNCE. A request that is overtaken is aborted and its
//   answer dropped.
// - The answer is loaded into a second frame under the one on show
//   (`srcdoc`, with the `<base href>` the server put in), scrolled to
//   where the first was, and only then swapped in: no flash, and the
//   scroll position is kept.
// - While the input is refused the last good preview stays, and a badge
//   names the problem.
//
// After a save the server sends the edit page again, whose frame is the
// built page, as before.

import { feature } from "./features.js";

/** How long typing must pause before a preview is asked for. */
const DEBOUNCE = 300;

function attach(form) {
  const side = form.closest(".split")?.querySelector(".preview");
  const frames = side?.querySelector("[data-preview-frames]");
  const badge = side?.querySelector("[data-preview-badge]");
  if (!frames || !badge) return;

  let timer = null;
  let request = null;
  let incoming = null;

  function say(message) {
    badge.textContent = message;
    badge.hidden = message === "";
  }

  /** Puts `html` on show once it has loaded, where the old page was. */
  function swapIn(html) {
    incoming?.remove();
    const shown = frames.querySelector("iframe:not(.incoming)");
    const next = document.createElement("iframe");
    next.className = "incoming";
    next.title = shown?.title || "Preview";
    next.addEventListener(
      "load",
      () => {
        if (incoming !== next) return;
        incoming = null;
        try {
          const from = shown?.contentWindow;
          if (from) next.contentWindow.scrollTo(from.scrollX, from.scrollY);
        } catch {
          // The old page went somewhere this one may not read: start at the top.
        }
        shown?.remove();
        next.name = "preview";
        next.classList.remove("incoming");
      },
      { once: true },
    );
    next.srcdoc = html;
    incoming = next;
    frames.append(next);
  }

  async function refresh() {
    request?.abort();
    const mine = new AbortController();
    request = mine;
    try {
      const response = await fetch(form.dataset.preview, {
        method: "POST",
        body: new URLSearchParams(new FormData(form)),
        signal: mine.signal,
      });
      if (response.ok) {
        const html = await response.text();
        if (request !== mine) return;
        say("");
        swapIn(html);
        return;
      }
      const answer = await response.json().catch(() => null);
      if (request !== mine) return;
      const problems = answer?.problems ?? [];
      const first = problems[0]?.message ?? `the server answered ${response.status}`;
      const more = problems.length > 1 ? ` (and ${problems.length - 1} more)` : "";
      say(`Preview not updated: ${first}${more}`);
    } catch (error) {
      if (error.name === "AbortError" || request !== mine) return;
      say("Preview not updated: the server did not answer");
    }
  }

  function later() {
    clearTimeout(timer);
    timer = setTimeout(refresh, DEBOUNCE);
  }

  form.addEventListener("input", later);
  form.addEventListener("change", later);
  // The flow block buttons replace #fields inside the form.
  document.addEventListener("htmx:afterSwap", () => {
    if (form.isConnected) later();
  });
}

feature("form[data-preview]", attach);
