// Ctrl+S or Cmd+S saves the form being edited.
document.addEventListener("keydown", (event) => {
  if ((event.ctrlKey || event.metaKey) && event.key === "s") {
    const save = document.querySelector("form.editor .save button.primary");
    if (save) {
      event.preventDefault();
      save.click();
    }
  }
});
