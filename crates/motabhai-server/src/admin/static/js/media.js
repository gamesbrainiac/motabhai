// The media library: copying a Markdown link or image tag, and pointing the
// upload form at the page picked.

import { feature } from "./features.js";
import { toast } from "./toast.js";

/** Puts `text` on the clipboard, with a fallback for pages without access. */
async function copyText(text) {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    const area = document.createElement("textarea");
    area.value = text;
    area.setAttribute("readonly", "");
    area.style.position = "fixed";
    area.style.opacity = "0";
    document.body.append(area);
    area.select();
    let done = false;
    try {
      done = document.execCommand("copy");
    } catch {
      done = false;
    }
    area.remove();
    return done;
  }
}

feature("[data-copy]", (button) => {
  button.addEventListener("click", async () => {
    const text = button.dataset.copy;
    if (await copyText(text)) toast(`Copied ${text}`);
    else toast(`Could not copy. Select this instead: ${text}`, "error");
  });
});

feature("[data-media-upload]", (form) => {
  const picker = form.querySelector("select");
  const point = () => {
    const option = picker.selectedOptions[0];
    if (option) form.action = option.dataset.action;
  };
  picker.addEventListener("change", point);
  point();
});
