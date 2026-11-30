// Moving and renaming pages, for dragging in the tree and the inline
// rename. Both post to /admin/move, the endpoint behind "Move or rename",
// and the server decides whether the move is allowed. Because a move
// changes URLs, a dialog shows the old and the new one first.

import { ask } from "./confirm.js";
import { read, write } from "./storage.js";
import { reason, toast } from "./toast.js";

const PENDING = "motabhai:toasts";

/** Shows `message` on the next page that loads (the one reloaded to). */
export function toastAfterLoad(message, kind = "info") {
  write(PENDING, [...(read(PENDING, []) || []), { message, kind }]);
}

/** The toasts waiting from before a reload, shown now. */
export function showPending() {
  const waiting = read(PENDING, []) || [];
  if (!waiting.length) return;
  write(PENDING, []);
  for (const { message, kind } of waiting) toast(message, kind);
}

/** The last segment of a URL path: `/a/b/` gives `b`. */
export const lastSegment = (url) => url.split("/").filter(Boolean).pop() || "";

/** The path above a content path: `/a/b` gives `/a`, and `/a` gives `/`. */
export const parentOf = (key) => key.slice(0, key.lastIndexOf("/")) || "/";

/** The URL a page would have under the page at `parentUrl`. */
export function urlUnder(parentUrl, segment) {
  return `${parentUrl.replace(/\/+$/, "")}/${segment}/`;
}

/**
 * Asks whether to move the page `key` under `parent` with `id`, showing
 * the URL change. Resolves to whether it was confirmed.
 */
export function confirmMove({ label, parentLabel, oldUrl, newUrl, rename }) {
  const what = rename ? `Rename "${label}"` : `Move "${label}" under "${parentLabel}"`;
  const effect =
    oldUrl === newUrl
      ? "Its URL stays the same."
      : `Its URL changes from ${oldUrl} to ${newUrl}. Links to the old URL will no longer work.`;
  return ask(`${what}? ${effect}`, rename ? "Rename" : "Move");
}

/**
 * Posts the move. On success resolves to the page's new content path; on
 * refusal shows the server's reason as a toast and resolves to null, with
 * nothing moved.
 */
export async function postMove(key, parent, id) {
  let response;
  try {
    response = await fetch(`/admin/move?key=${encodeURIComponent(key)}`, {
      method: "POST",
      headers: { "Content-Type": "application/x-www-form-urlencoded" },
      body: new URLSearchParams({ parent, _id: id }),
    });
  } catch {
    toast("The admin could not reach the server. Is motabhai serve still running?", "error");
    return null;
  }
  if (!response.ok) {
    toast(reason(await response.text(), response.status), "error");
    return null;
  }
  return new URL(response.url).searchParams.get("key") || key;
}

/**
 * Goes where the person should be after `key` became `moved`: to the new
 * place of the page being edited if it was this one or one inside it, and
 * otherwise a reload to show the new tree.
 */
export function afterMove(key, moved, message) {
  toastAfterLoad(message);
  const here = new URL(location.href);
  const current = here.pathname.endsWith("/admin/edit") ? here.searchParams.get("key") : null;
  if (current) {
    const colon = current.startsWith("/") ? -1 : current.indexOf(":");
    const prefix = colon > 0 ? current.slice(0, colon + 1) : "";
    const path = current.slice(prefix.length);
    if (path === key || path.startsWith(`${key}/`)) {
      location.href = `/admin/edit?key=${encodeURIComponent(prefix + moved + path.slice(key.length))}`;
      return;
    }
  }
  location.reload();
}

showPending();
