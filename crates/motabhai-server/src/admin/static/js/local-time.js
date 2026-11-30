// Times the server writes in UTC (<time datetime="..." data-local-time>)
// shown in the browser's own time zone and language.

import { feature } from "./features.js";

/** Writes `element`'s datetime as a local date and time. */
export function localTime(element) {
  const at = new Date(element.getAttribute("datetime"));
  if (Number.isNaN(at.getTime())) return;
  const today = new Date().toDateString() === at.toDateString();
  element.textContent = today
    ? at.toLocaleTimeString()
    : at.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
  element.title = at.toString();
}

feature("time[data-local-time]", localTime);
