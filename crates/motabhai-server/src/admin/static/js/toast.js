// Toasts: short messages in a corner that go away by themselves. The
// server renders one for a redirect such as ?saved; scripts show one with
// toast(), and every refused htmx request shows the server's reason.

import { feature } from "./features.js";

/** How long a toast stays, in milliseconds. Errors stay longer. */
const STAY = 6000;
const STAY_ERROR = 10000;

function region() {
  return document.querySelector("[data-toasts]");
}

function dismissLater(element, error) {
  if (element.hasAttribute("data-timed")) return;
  element.setAttribute("data-timed", "");
  let timer = setTimeout(() => dismiss(element), error ? STAY_ERROR : STAY);
  // Kept while the pointer or focus is on it, to give time to read.
  element.addEventListener("mouseenter", () => clearTimeout(timer));
  element.addEventListener("mouseleave", () => {
    timer = setTimeout(() => dismiss(element), STAY);
  });
  element.addEventListener("click", () => dismiss(element));
}

function dismiss(element) {
  element.classList.add("leaving");
  setTimeout(() => element.remove(), 200);
}

/** Shows `message`; `kind` is "info" or "error". */
export function toast(message, kind = "info") {
  const element = document.createElement("p");
  element.className = kind === "error" ? "toast error" : "toast";
  element.setAttribute("role", kind === "error" ? "alert" : "status");
  element.textContent = message;
  region()?.append(element);
  dismissLater(element, kind === "error");
  return element;
}

/**
 * What a refused request's answer says: the problems or message of an
 * admin page, or else its status.
 */
export function reason(html, status) {
  const doc = new DOMParser().parseFromString(html || "", "text/html");
  const parts = [...doc.querySelectorAll("main .message, main .problem")]
    .map((el) => el.textContent.replace(/\s+/g, " ").trim())
    .filter(Boolean);
  return parts.length ? parts.join(" ") : `The server answered ${status}.`;
}

// A toast the server rendered starts its time once the page has loaded,
// which waits for the preview frame (and so for a rebuild after a save).
feature(".toast", (element) => {
  const start = () => dismissLater(element, element.classList.contains("error"));
  if (document.readyState === "complete") start();
  else window.addEventListener("load", start, { once: true });
});

document.addEventListener("htmx:responseError", (event) => {
  const xhr = event.detail.xhr;
  toast(reason(xhr.responseText, xhr.status), "error");
});

document.addEventListener("htmx:sendError", () => {
  toast("The admin could not reach the server. Is motabhai serve still running?", "error");
});
