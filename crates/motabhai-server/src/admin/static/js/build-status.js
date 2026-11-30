// The build status: the indicator in the top bar ([data-build-status]) and
// the dashboard's build card ([data-build-card]) follow the server's
// /admin/events stream, which sends the status as JSON when the page
// connects and after every change. The text comes from the server, so the
// page says what the first render said.

import { localTime } from "./local-time.js";

const EVENTS = "/admin/events";

function show(status) {
  for (const indicator of document.querySelectorAll("[data-build-status]")) {
    indicator.dataset.state = status.state;
    indicator.title = status.summary;
    const label = indicator.querySelector("[data-build-label]");
    if (label) label.textContent = status.label;
  }
  const card = document.querySelector("[data-build-card]");
  if (!card) return;
  card.dataset.buildState = status.state;
  card.querySelector("[data-build-label]").textContent = status.label;
  card.querySelector("[data-build-summary]").textContent = status.summary;
  const finished = card.querySelector("[data-build-finished]");
  const line = card.querySelector("[data-build-finished-line]");
  if (finished && line) {
    line.hidden = !status.finished;
    if (status.finished) {
      finished.setAttribute("datetime", status.finished);
      localTime(finished);
    }
  }
  const report = card.querySelector("[data-build-report]");
  // A build that runs keeps the last report until it ends.
  if (status.state !== "building") {
    report.textContent = status.report ?? "";
    report.hidden = !status.report;
  }
}

if (document.querySelector("[data-build-status]") && "EventSource" in window) {
  const events = new EventSource(EVENTS);
  events.addEventListener("status", (event) => show(JSON.parse(event.data)));
  // Leaving the page closes it at once, so the browser never keeps a
  // connection the next page has to wait for.
  window.addEventListener("pagehide", () => events.close());
}
