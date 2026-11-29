// Keyboard shortcuts for buttons and links: data-shortcut="mod+s" clicks
// the element when that combination is pressed anywhere on the page. "mod"
// is Ctrl, or Cmd on a Mac; either works on every system.

function combination(event) {
  const parts = [];
  if (event.ctrlKey || event.metaKey) parts.push("mod");
  if (event.altKey) parts.push("alt");
  if (event.shiftKey) parts.push("shift");
  parts.push((event.key || "").toLowerCase());
  return parts.join("+");
}

document.addEventListener("keydown", (event) => {
  // A held key repeats, which would send a form more than once.
  if (event.repeat || event.isComposing) return;
  const pressed = combination(event);
  for (const element of document.querySelectorAll("[data-shortcut]")) {
    if (element.dataset.shortcut === pressed && !element.disabled) {
      event.preventDefault();
      element.click();
      return;
    }
  }
});
