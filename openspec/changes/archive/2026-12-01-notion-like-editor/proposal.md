# Proposal

## Why

Writing a post in the admin means typing raw Markdown into a code editor inside a form card, next to a preview frame. That suits people who know Markdown and puts off everyone else, who are the audience the admin (and the later desktop app) is for. A document-like page whose text looks formatted as it is typed, with a menu for inserting blocks, makes writing a post feel like writing, without giving up the plain Markdown files the rest of motabhai depends on.

This is the first of three changes. It delivers the editor for Markdown, the format of every page. `notebook-posts` then lets blog posts be Jupyter notebooks edited with the same editor cell by cell, and `notebook-execution` lets their cells be run.

## What Changes

- **Live preview in Markdown editors.** Every Markdown field (body, other fields, flow blocks) renders its text in place: headings, bold, italic, strikethrough, inline code, links, lists, quotes, rules, fenced code blocks with syntax colours, task-list checkboxes that can be clicked, images shown inline, and pipe tables shown as grids. The Markdown marks of a construct show only while the cursor is in it. The file still holds exactly the text that was typed; nothing is re-serialised.
- **Slash menu.** Typing `/` on an otherwise empty line opens a filterable menu of blocks to insert (text, headings 1 to 3, bulleted, numbered and to-do lists, quote, code block, divider, table, image). An empty editor shows the hint "Type '/' for commands".
- **Typing shortcuts.** Markdown typed at the start of a line formats at once through live preview; in addition `[] ` becomes a to-do item and Enter after an opening code fence adds the closing fence.
- **Source toggle.** The formatting toolbar stays as it is and gains a "Source" button that switches Markdown editors to today's raw view and back. The choice is remembered in the browser.
- **Writing layout.** For a record whose model has a `title` field and a Markdown body field, the edit page becomes a document: a large title, a collapsed "Properties" panel with the other fields, then the body. The Split / Editor / Preview toggle stays and defaults to Editor on this layout. Other models keep today's form.
- **Unsaved indicator and draft recovery.** Saving stays explicit. The save bar says when there are unsaved changes. The whole edit form is kept in the browser as it is edited, per page and language; on return a banner offers Restore or Discard, and says so when the page changed on disk since. Nothing is restored without a click.
- **Guardrails.** `openspec validate --strict` and a check that the vendored editor bundle matches its recorded checksum and size budget , plus a check that every spec requirement is covered by a Gherkin rule, run in the pre-commit hook and on CircleCI.

Not in this change: a floating selection toolbar, block drag handles and block menus, pasting or dropping images to upload them, autosave, a warning on leaving a page with unsaved changes (the draft makes leaving safe), a WYSIWYG editor that rewrites Markdown, changes to the "New page" form, and loading images from other sites inside the editor.

## Capabilities

### New Capabilities

- `admin-markdown-editor`: How Markdown fields are edited in the admin: live preview and what it renders, the source toggle, the slash menu, typing shortcuts, and the guarantee that the saved text is the typed text.
- `admin-writing-layout`: The document-like edit page: which records get it, where the title, properties, body and panels go, and the default view.
- `admin-draft-recovery`: The unsaved-changes indicator and drafts kept in the browser: what is kept, when a draft is offered, restoring, discarding and staleness.

### Modified Capabilities

None. There are no specs yet; existing behaviour stays described by the feature files in `features/`.

## Impact

- **Admin scripts and styles** (`crates/motabhai-server/src/admin/static/`): `js/editor.js` is split into modules under `js/editor/`; new `js/draft.js`; `js/view.js` and `theme-init.js` learn a per-layout default; new styles for live preview, the slash menu, the writing layout and the draft banner.
- **Vendored bundle**: `scripts/vendor-admin` adds `@codemirror/autocomplete` and language packs for code blocks; `static/vendor/codemirror.js` and `VENDOR.md` are rebuilt. The binary grows by the bundle's growth (budget: 900 KB minified, from 549 KB).
- **Server** (`motabhai-server`): `view::edit` and `edit.html` choose the layout and render a revision token and an image base; the edit POST gains a `restore` action that re-renders the form from posted values without saving. No change to `motabhai-core`'s saving, so `editing.feature` passes unchanged.
- **Scenarios**: new `features/browser/live_preview.feature`, `slash_menu.feature`, `writing_layout.feature`, `drafts.feature`; new rules in `admin.feature`; new browser steps in `tests/bdd/steps/browser.rs`. Existing `editor.feature` scenarios pass with two changes (one now expects the rendered text `Hello, world.` and checks that the field holds the Markdown; one opens the Properties panel before typing into a field inside it), and three scenarios in `preview.feature` now choose Split first.
- **Tooling and CI**: `openspec/` and the generated OpenSpec skills are committed; new `scripts/check-specs` (pinned `openspec validate`, spec-to-scenario coverage) and `scripts/check-vendor`; the pre-commit hook runs both, and CircleCI gains a `specs` job on a Node image beside `check`.
- **Docs**: `docs/content/admin/index.md` describes the editor, the layout and drafts; `features/README.md` lists the new feature files.
