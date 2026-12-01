# Tasks

## 1. The field

- [x] 1.1 Write `features/created_date.feature` with a rule per requirement and `# spec:` comments. Verify: the scenarios fail on assertions.
- [x] 1.2 Read `_created` in `record.rs` (a date; a string holding one in a notebook), keep it on `Record` (`created()`, `get("_created")`), add it to `SYSTEM_FIELDS`, and make `this._created` `none` when unset. Green: rule "A page can say the day it was created".

## 2. The admin

- [x] 2.1 `Creation::created` in `edit.rs`, written after `_model` in both formats and kept from an upload; `admin/pages.rs` passes today's local date, or `MOTABHAI_TODAY`. Green: rule "The admin records the day on every page it creates".
- [x] 2.2 The "Created" column: `view/tree.rs`, `templates/tree.html`, `css/70-pages.css`. Green: rule "The Pages screen shows when each page was created".
- [x] 2.4 Fall back to the content file's creation day in the column for pages without `_created`, marked `from-file` (design D7). Green: "A page without a creation date shows the day its file was made".
- [x] 2.5 List each page's children newest first on the Pages screen and in the sidebar tree (`view::children_newest_first`). Green: rule "The admin lists the newest pages first".
- [x] 2.3 The scenarios' server sets `MOTABHAI_TODAY=2026-11-30`; add the `_created` line to the scenarios that compare a created file byte for byte. Verify: the whole suite passes.

## 3. Close

- [x] 3.1 Document `_created` in the content and admin docs pages and in `CHANGELOG.md`. Verify: `scripts/check-specs` and `scripts/check` pass.

## Workflow follow-up

- Archive after `notebook-posts` and `notebook-execution`, on which this branch is stacked.
