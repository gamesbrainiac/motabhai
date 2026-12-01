# Design

## Context

System fields (`_model`, `_slug`, `_hidden`, ...) are read in `record.rs`, kept on `Record` and exposed through `Record::get`, which templates and queries use. Pages are created by `edit::create`, called only by the admin's "New page" form. `motabhai-core` reads no clock.

## Goals / Non-Goals

**Goals:** a creation date that lives in the content file, is written without the author doing anything, and is shown on the Pages screen.

**Non-Goals:** dates for existing pages, times of day, editing the date in the admin.

## Decisions

### D1. A system field in the file, not file times

`_created` is stored in the content file. File creation times are lost by git and by copying a site, and differ between machines; the file is the only place that travels with the page. Existing pages simply have no date.

### D2. A date, not a date-time

The value is a calendar day. That is what the column shows and what authors mean by "created", it reads well in front matter, and it avoids recording a time zone. Only a date is accepted: a date-time or anything else is `motabhai::field::wrong_type`. A notebook's metadata is JSON, which has no dates, so there it is a string holding a date; in front matter a string is refused, as for `date` fields.

### D3. The caller gives the day

`edit::create` takes the day in `Creation::created` instead of reading a clock, so the core stays free of time and the editing scenarios stay exact. The admin passes today in the machine's time zone (`jiff::ZonedDateTime::now().date()`), for which `jiff` gains its `tz-system` and `tzdb-zoneinfo` features. The environment variable `MOTABHAI_TODAY` replaces it; the scenarios' server sets it so that created files can be compared byte for byte.

### D4. Written first, kept from an upload

In front matter `_created` goes after `_model` and before the fields. In a notebook it goes in the same place in `metadata.motabhai`. An uploaded notebook that already has `_created` keeps it: the page was created when its author says.

### D5. Unset is `none` in templates

Every other system field always has a value. `_created` may not, and a strict-undefined error for `{{ this._created }}` on an old page would break themes that show it, so it reads as `none`, like a declared field left empty.

### D6. A translation shares the page's date

An alternative's file may set `_created` itself; otherwise the record in that language has the primary file's.

### D7. The column falls back to the file's day

Pages made before this change, or by hand, have no `_created`, and a column that is empty for every existing page is of no use. For those the Pages screen shows the day the content file was created on this machine (its modification time where the file system keeps no creation time), in italics with a tooltip saying so. It is only shown: it is not written to the file, and `this._created` stays `none`, because a file's time differs between clones and a build must not depend on it.

### D8. The admin lists children newest first

The admin listed a page's children by `_id`. With a day for every page, the Pages screen and the sidebar tree list them by that day, newest first, and by `_id` within a day, so a site made in one go looks as before and new posts come to the top. The site's own order is the model's `order_by` and is not touched; `order_by = ["-_created"]` asks for the same there, counting only recorded dates.

## Risks / Trade-offs

- The fallback day is the day of the clone or copy on another machine, not the day the page was written. Accepted, and marked as the file's day; adding `_created` by hand fixes a page for good.
- The date is the dev server's local day, so two people in different time zones can record different days for pages made at the same moment. Accepted for a single-author tool.

## Migration Plan

None. Old files stay valid.

## Open Questions

None.
