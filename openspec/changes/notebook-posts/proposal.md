# Proposal

## Why

Posts that explain something with code and its results (a data analysis, a tutorial) are written in Jupyter notebooks, and today publishing one means exporting it to Markdown by hand and pasting outputs in as images. Letting a blog post *be* a notebook file removes that step: the file Jupyter edits is the file motabhai publishes and the admin edits. This is the second of three changes: `notion-like-editor` (Markdown editing) is built and released, and `notebook-execution` (running cells) follows.

## What Changes

- **A second content format, by model opt-in.** A model may declare `formats = ["markdown", "notebook"]` under `[model]`. Records of such a model may be stored as `index.ipynb` in place of `index.md`. Every other model stays Markdown-only, and a notebook file under it is a reported error. Sites put the setting on their blog post model.
- **Fields in notebook metadata.** A notebook post's fields and page settings live under a `motabhai` key in the notebook's top-level `metadata`, which Jupyter tools keep when they save. The notebook's cells are the post's body.
- **Publishing.** The build renders a notebook post through the model's usual template: Markdown cells as Markdown, code cells as highlighted code, and the stored outputs of code cells as text, images (written as files beside the page) and sanitised HTML. Cell tags can hide a cell, its input or its output. Nothing is executed.
- **Editing in the admin.** A notebook post opens in the writing layout with its cells in place of the single body: Markdown cells use the live-preview editor and slash menu, code cells a code editor, and stored outputs show under their cell, read-only. Cells can be added, removed, moved and switched between Markdown and code. Editing a code cell marks its stored output as out of date until it is run again.
- **Creating.** The "New page" form offers the format when the model allows both, and can start a notebook post from an uploaded `.ipynb` file.
- **Saving keeps the notebook intact.** Outputs, cell ids, metadata and anything motabhai does not know are preserved; an unchanged post is not rewritten; a changed one is written the way Jupyter writes it.

Not in this change: running cells (the `notebook-execution` change), converting a post between formats, notebooks for anything but a record's own content (no notebook flow blocks or databags), flow fields on notebook posts, interactive JavaScript outputs, raw cells in the published page, and notebook formats older than version 4.

## Capabilities

### New Capabilities

- `notebook-content`: Notebook files as record content: which models allow them, the file's name and version, where fields live, translations, and the errors for misuse.
- `notebook-rendering`: How a notebook post is published: cells, outputs, images, sanitising, cell tags and what templates see.
- `admin-notebook-editor`: Editing and creating notebook posts in the admin: the cell editor, cell operations, stored outputs and their staleness, and what saving preserves.

### Modified Capabilities

- `admin-writing-layout`: "Which records get the writing layout" now covers notebook records, and no longer says the "New page" form is unchanged (it gains the format choice and upload of `admin-notebook-editor`); it keeps the form layout.

`admin-markdown-editor` is not modified: its slash menu requirement lists the items every Markdown editor has, and the "Code cell" item that a notebook's Markdown cells add is specified in `admin-notebook-editor` ("Cells can be added, removed, moved and changed"). `admin-draft-recovery` is not modified either: cells are values the form submits, so its requirements already cover them, and "Drafts cover notebook posts" in `admin-notebook-editor` states what that means for cells. This change builds on `notion-like-editor`, which is built and archived (`openspec/changes/archive/2026-12-01-notion-like-editor/`).

## Impact

- **`motabhai-core`**: `model.rs` (the `formats` setting), `db.rs` and `record.rs` (finding and reading `index.ipynb` and `index.<lang>.ipynb`), `edit.rs` (drafting and saving notebooks), new `notebook.rs` (the notebook document, reading and writing). New dependency: `serde_json` with `preserve_order`.
- **`motabhai-render`**: new `notebook.rs` rendering cells and outputs; `content.rs`/`objects.rs` so `this.body` is the rendered notebook and `this.format` exists. New dependency: `ammonia` for sanitising HTML and SVG outputs.
- **`motabhai-build`**: output images written beside the page and recorded as build outputs; a warning for posts with stale or missing outputs.
- **`motabhai-server`**: `form.rs`, `view/`, `pages.rs`, templates `edit.html`, `new.html`, a new `cells.html`; scripts `js/cells.js`, a `code` editor kind in `js/editor/core.js`; styles.
- **Scenarios**: new `features/notebooks.feature` (content, rendering, saving), rules in `features/admin.feature`, new `features/browser/notebook.feature`; fixture notebooks under `tests/fixtures/`.
- **Docs**: a "Notebook posts" page in `docs/content/`, and the models reference gains `formats`.
