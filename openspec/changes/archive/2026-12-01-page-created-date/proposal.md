# Proposal

## Why

The Pages screen lists every page with its title, path and model, but not when it was made, so a site with many posts gives no way to see what is new. Nothing in a content file records it either: a `date` field is the publication date, set by hand, and file times do not survive a clone. A creation date the admin writes without being asked answers both.

## What Changes

- **A `_created` system field.** A page's content file may say the day it was created: `_created = 2026-11-29` in front matter, `"_created": "2026-11-29"` in a notebook's `metadata.motabhai`. Templates read it as `this._created` and queries can order and filter by it. A page that does not say has none.
- **The admin records it.** Every page created in the admin, Markdown or notebook, blank or from an uploaded notebook, gets today's date as `_created`. Saving a page keeps it.
- **A "Created" column on the Pages screen**, showing each page's `_created`, or, for a page that records none, the day its file was made on this machine.
- **Newest first in the admin.** The Pages screen and the sidebar tree list each page's children by that day, newest first.

Not in this change: editing `_created` in the admin's forms, a time of day, filling in the date for pages that already exist (from file times or git history), a modification date, choosing another order for the Pages screen, and any change to the order of pages on the site.

## Capabilities

### New Capabilities

- `page-created-date`: The `_created` system field, when the admin writes it, and where the admin shows it.

### Modified Capabilities

None.

## Impact

- `motabhai-core`: `record.rs`, `db.rs` (`Record::created`), `model.rs` (`SYSTEM_FIELDS`), `edit.rs` (`Creation::created`); `jiff` gains the features that read the system time zone.
- `motabhai-render`: `this._created` is `none` rather than undefined when unset.
- `motabhai-server`: `admin/pages.rs` passes today's date, `view/tree.rs` and `templates/tree.html` show the column.
- Content files made by the admin gain one line. Existing files and sites are untouched and need no migration.
- Scenarios that compare a created file byte for byte gain the `_created` line; the scenarios' server takes its day from `MOTABHAI_TODAY`.
