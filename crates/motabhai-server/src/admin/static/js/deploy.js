// The deploy page ([data-deploy]): while the deploy runs, what it prints
// is appended to the log as the server streams it, and the heading changes
// when it ends. The page was rendered with the output so far; the stream
// starts after it (?from= in data-events).

import { feature } from "./features.js";

feature("[data-deploy]", (page) => {
  if (page.dataset.deployState !== "running" || !("EventSource" in window)) return;
  const log = page.querySelector("[data-deploy-log]");
  const title = page.querySelector("[data-deploy-title]");
  const events = new EventSource(page.dataset.events);
  events.addEventListener("progress", (event) => {
    const progress = JSON.parse(event.data);
    if (progress.output) {
      const follow = log.scrollTop + log.clientHeight >= log.scrollHeight - 4;
      log.append(progress.output);
      if (follow) log.scrollTop = log.scrollHeight;
    }
    page.dataset.deployState = progress.state;
    title.textContent = progress.title;
    if (progress.state !== "running") events.close();
  });
  window.addEventListener("pagehide", () => events.close());
});
