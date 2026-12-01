# Design

## Context

See `proposal.md` for the motivation. What shapes the approach:

- A record is a directory under `content/` with `index.md` (`db::INDEX_FILE`), TOML front matter and a body; translations are `index.<lang>.md`. This is assumed in `db.rs` (listing, the "no index.md" error), `record.rs` (parsing) and `edit.rs` (drafting, saving with `toml_edit` so untouched text is kept).
- `motabhai-core` has no JSON dependency; `motabhai-server` uses `serde_json`.
- Rendering is in `motabhai-render` (`markdown.rs` with pulldown-cmark and syntect); the build writes files and records inputs and outputs for incremental builds and pruning.
- The admin edits flow blocks with a form protocol: indexed input names, a `_source` index tying a block to the one in the file, and `_action` buttons that re-render `#fields` from the posted values through htmx without saving. `notion-like-editor` adds the writing layout, the Markdown editor modules, the slash menu's item list, drafts, and a `restore` action on the same path.
- The admin answers only on loopback and refuses cross-site writes (`admin/guard.rs`).

## Goals / Non-Goals

**Goals:**

- One record abstraction with two storage formats, decided in `motabhai-core`, so the tree, queries, URLs and templates do not learn about notebooks.
- One renderer for notebooks, used by the build, the live preview and the admin's output display.
- The notebook file stays a file Jupyter is happy with, and a diff after an admin edit is as small as one after a Jupyter edit.

**Non-Goals:**

- Running code (next change). This design only leaves the seams for it: outputs are data on a cell that something may replace.
- A general "content format" plug-in system. Two formats are an enum, not a trait object registry.

## Decisions

### D1. The format is a property of the record's source, parsed into the same `Record`

`motabhai-core` gets `Format { Markdown, Notebook }`. Directory listing in `db.rs` looks for `index.md` or `index.ipynb` (and `index.<lang>.md` / `.ipynb`), reports `two_content_files` when both exist, and hands the file to a parser chosen by extension. Both parsers produce the same `Record`: fields and system fields as `Value`s, plus the body. For a notebook, the body field's value is a new `Value::Notebook(Arc<Notebook>)`; everything that matches on `Value` exhaustively will fail to compile until it handles it, which is the checklist for the change. `Model` gains `formats: Vec<Format>`; the allowed-format and translation-format checks run where a record's model is resolved.

*Alternatives:* a sidecar `index.md` with the notebook as an attachment (rejected with the user: two files per post). Converting the notebook to a Markdown string at load time and reusing `Value::Markdown` (rejected: outputs need files written beside the page and sanitising, which a Markdown string cannot carry, and saving needs the original structure).

### D2. `notebook.rs`: a lossless document model

`Notebook` wraps the parsed `serde_json::Value` (with `preserve_order`) and exposes typed views over it: `cells()`, a cell's kind, source, outputs, tags, id, and `motabhai_metadata()`. Mutations (`set_source`, `insert_cell`, `remove_cell`, `move_cell`, `set_kind`, `set_motabhai_metadata`) edit the JSON tree in place, so unknown keys survive without motabhai modelling them. `to_string()` writes Jupyter's style with a small custom `serde_json` formatter: one-space indent, `ensure_ascii` off, trailing newline; `source` and text outputs written as lists of lines split after `\n`.

Mapping metadata to fields reuses the field types' existing "from text" and validation code by converting JSON scalars and arrays to the same intermediate the TOML reader produces, so the rules are written once. Problems are reported with the file and, for JSON syntax errors, `serde_json`'s line and column; field problems name the field (no span inside JSON in this change).

*Alternative:* typed structs for the whole nbformat schema with `#[serde(flatten)]` catch-alls: more code, and key order is lost at every flatten.

### D3. Out-of-date outputs are a cell metadata record compared with the execution count

When a save changes the source of a code cell that has outputs, the cell gets `metadata.motabhai.stale_at = <its execution_count, or null>`. A cell is out of date when `stale_at` is present and equals its current `execution_count`. Any tool that runs the cell changes the count, which clears the state without that tool knowing about motabhai; the next motabhai save removes the leftover key. "Not run" is a code cell with non-empty source and no outputs. `Notebook::unfinished_cells()` counts both for the build warning.

*Alternative:* a hash of the source at execution time: needs every executor to write it, which Jupyter will not.

### D4. One renderer in `motabhai-render`, returning HTML and files

`notebook::render(notebook, context) -> Rendered { html, files }`, where `files` are `(name, bytes)` for PNG and JPEG outputs and cell attachments, named `nb-<first 16 hex of BLAKE3>.<ext>`. Markdown cells go through the existing `markdown::render` with the record's link context, after rewriting `attachment:` addresses to the file names. Code goes through the existing syntect highlighter with the notebook's language. Output selection, ANSI stripping and tags follow the spec. The HTML structure is:

```
<div class="nb-cell nb-markdown">…</div>
<div class="nb-cell nb-code"><div class="nb-input">…</div><div class="nb-output [nb-stderr|nb-error]">…</div></div>
```

HTML and SVG outputs pass through `ammonia` with an explicit allow-list (tables, inline formatting, lists, links with `http`/`https`/`mailto`/relative addresses, images with the same plus `data:` for PNG and JPEG only, `class`, `colspan`/`rowspan`, and a fixed list of SVG drawing elements and presentation attributes). Everything else is dropped. The allow-list is one constant with a scenario outline over the dangerous cases.

The template value for the body renders lazily like a Markdown body; the build collects `files` and writes them into the page's directory, registering them as outputs of the page so pruning and incremental checks cover them. The starter theme and docs get a small default stylesheet for the `nb-*` classes.

*Alternatives:* shelling out to `nbconvert` (needs Python for every build, which the user ruled out for normal builds). `data:` addresses for images (bloats pages and feeds).

### D5. The admin shows outputs with the same renderer, images through an endpoint

The edit page calls `notebook::render` per code cell for its outputs only and puts the HTML under the cell. Because a hidden or unbuilt record has no page directory, image `src`s in the admin are rewritten to `/admin/notebook/output?key=<record>&name=nb-<hash>.png`, a GET route that re-derives the files from the notebook on disk and answers the one named (404 otherwise; no path from the request touches the file system). The sanitiser is the same call, so what cannot reach the site cannot reach the admin.

### D6. Cells use the flow block form protocol

Inputs: `_cells` (a marker, so zero cells is expressible), `_cells.<n>.kind`, `_cells.<n>.source` (a textarea with `data-editor="markdown"`, or `data-editor="code"` and `data-language`), `_cells.<n>._source` (index of the cell in the file it came from; absent for new cells). Actions on `_action`: `cell-add:<n>:<kind>` (after cell n, `-1` for first), `cell-remove:<n>`, `cell-up:<n>`, `cell-down:<n>`, `cell-kind:<n>:<kind>`. `form::decode` collects them into `Changes.cells: Option<Vec<CellInput>>`; `form::apply_action` reorders that list. The server re-renders `#fields`, and the existing htmx attributes, editor re-attachment, live preview and the `restore` action all work unchanged, which is also what makes drafts cover notebooks (outputs are never form inputs, so they are never in a draft).

`edit::save` for a notebook record: load the `Notebook`, build the new cell list by taking each input's original cell by `_source` (so outputs, ids and metadata ride along) or creating a new one, apply kind switches and `stale_at`, set `metadata.motabhai` from the field changes, and compare the serialised result with the file's bytes: equal means no write.

*Alternative:* a client-side notebook model posting JSON: a second form path through decode, validation, preview and drafts.

### D7. Code cells are a third editor kind; cell behaviour is one script

`editor/core.js` learns `data-editor="code"`: the language from `data-language` through the same `codeLanguages` table as fenced code blocks, no toolbar, no live compartment, no slash source. `static/js/cells.js` owns what is specific to cells: keyboard shortcuts for the cell actions, moving focus into a newly added cell after the swap, the confirmation before dropping outputs, and the immediate "Out of date" mark (compare the textarea with `defaultValue`). The slash menu's "Code cell" item is registered by `cells.js` through the item registry `notion-like-editor` task 6.3 provides, only for editors inside a cell.

### D8. Creation: format choice, default kernel, upload

`new.html` gets a "Format" radio group when the model allows both (re-rendering the form on change like the model chooser) and, for notebooks, a file input; the form becomes `multipart/form-data` in that case, parsed with the multipart support the attachments upload already uses and its size limit. `edit::create` gains the format; a blank notebook is `nbformat` 4, `nbformat_minor` 5, with `metadata.kernelspec` and `language_info` from a new `[notebook]` table in `motabhai.toml`: `kernel = "python3"`, `language = "python"` by default (validated in `config.rs`: both non-empty strings).

### D9. BDD and guardrails

As `notion-like-editor` D11: scenarios first with `# spec:` comments, steps in new files (`steps/notebooks.rs`, `steps/browser_notebook.rs`), `.coverage-pending` for requirements not yet covered, `scripts/check-specs` in the hook and CI. Fixture notebooks live in `tests/fixtures/notebooks/` as real Jupyter-written files (with outputs, ids, attachments, unknown metadata) so byte-level scenarios test against the real style; scenarios that need small notebooks build them inline with a `Given the notebook "path" with the cells:` step. Byte-for-byte assertions use a new `the file "x" is unchanged` step that compares bytes and modification time.

## Risks / Trade-offs

- [`Value::Notebook` touches every exhaustive match across four crates] → That is intended as the checklist; task 2.3 is one opus task that lands the variant with every match arm stubbed sensibly, before parallel work starts.
- [The custom JSON writer differs from Jupyter's in some corner (float formatting, escapes)] → Round-trip scenarios over the real fixtures; floats are written through `serde_json` unchanged from their parsed form and never recomputed.
- [Sanitiser allow-list too strict, so a library's output loses its look] → Tables and classes are kept; the default `nb-*` stylesheet styles `table.dataframe`; widening the list later is additive.
- [Sanitiser too loose] → Allow-list, not block-list; the dangerous cases are scenarios; outputs in the admin pass through the same call.
- [Large notebooks: megabytes of base64 images parsed on every load and edit-page render] → Images are decoded only when rendering; the incremental build skips unchanged notebooks; the admin endpoint for images sends them with a content-hash URL and long cache lifetime.
- [Translation fallback and notebooks interact oddly] → Fields fall back; cells never do. Stated in the spec and tested.
- [Multipart on the new-page form changes a form every site uses] → Only when the notebook format is selected; the Markdown path keeps its encoding and its scenarios unchanged.

## Migration Plan

Additive. Sites without `formats` behave exactly as before, and `editing.feature` and the snapshots pass unchanged. A site enables notebooks by adding `formats` to a model. Rollback is reverting the branch; `index.ipynb` files would then be reported as directories without `index.md`.

## Open Questions

- Whether the admin should offer "Download .ipynb" on the edit page is a convenience that can be added without changing anything here.
