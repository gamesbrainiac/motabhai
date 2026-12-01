# page-created-date Specification

## Purpose

Lets a page say the day it was created, has the admin record it on every page it creates, and shows it on the Pages screen.

## Requirements

### Requirement: A page can say the day it was created
A content file MAY set the system field `_created` to a date: a TOML date without a time in front matter, or a string holding such a date in a notebook's `metadata.motabhai`. Templates SHALL read it as `this._created`, which SHALL be `none` for a page that does not set it, and queries SHALL be able to order and filter by `_created`. Any other value SHALL be refused with `motabhai::field::wrong_type`.

#### Scenario: A date in front matter
- **GIVEN** a page whose front matter has `_created = 2026-11-29`
- **WHEN** a template renders `{{ this._created }}` for it
- **THEN** the result is "2026-11-29"

#### Scenario: A page that does not say
- **GIVEN** a page without `_created`
- **WHEN** a template renders `{{ this._created }}` for it
- **THEN** the build succeeds and the result is empty

#### Scenario: A notebook says it as text
- **GIVEN** a notebook whose `metadata.motabhai` has `"_created": "2026-11-28"`
- **THEN** the record's `_created` is 2026-11-28

#### Scenario: A date-time is refused
- **GIVEN** a page whose front matter has `_created = 2026-11-29T10:00:00`
- **WHEN** the site is loaded
- **THEN** loading fails with `motabhai::field::wrong_type` at that value

#### Scenario: Ordering by creation date
- **GIVEN** three pages created on different days
- **WHEN** their parent's children are ordered by `-_created`
- **THEN** the newest comes first

### Requirement: The admin records the day on every page it creates
A page created in the admin SHALL have today's date, in the time zone of the machine running `motabhai serve`, as `_created` in its content file, in either format. An uploaded notebook that already sets `_created` SHALL keep its own. Saving a page in the admin SHALL keep its `_created` unchanged.

#### Scenario: A new Markdown page
- **WHEN** a page is created in the admin on 2026-11-30
- **THEN** its front matter has `_created = 2026-11-30`

#### Scenario: A new notebook page
- **WHEN** a page is created in the notebook format on 2026-11-30
- **THEN** its `metadata.motabhai._created` is "2026-11-30"

#### Scenario: Saving keeps the date
- **GIVEN** a page with `_created = 2026-11-29`
- **WHEN** its title is changed and saved in the admin on a later day
- **THEN** the file still has `_created = 2026-11-29`

### Requirement: The Pages screen shows when each page was created
The Pages screen SHALL have a "Created" column showing each page's `_created` as a date. For a page that has none it SHALL show the day the page's content file was made on this machine, marked as the file's day; that day SHALL NOT become the page's `_created` in templates, queries or the file.

#### Scenario: A page with a date
- **GIVEN** a page with `_created = 2026-11-29`
- **WHEN** the Pages screen is requested
- **THEN** its row shows "2026-11-29" in the "Created" column

#### Scenario: A page without a date
- **GIVEN** a page without `_created`
- **WHEN** the Pages screen is requested
- **THEN** its "Created" cell shows the day its content file was made, marked as coming from the file

### Requirement: The admin lists the newest pages first
The Pages screen and the sidebar's page tree SHALL list the children of each page by the day the "Created" column shows, newest first, with children of the same day in `_id` order. This SHALL NOT change the order of `children` on the site, which the model's `order_by` decides.

#### Scenario: Children newest first
- **GIVEN** a blog whose posts were created on 2026-01-05, 2026-06-01 and 2026-11-29
- **WHEN** the Pages screen is requested
- **THEN** the posts are listed 2026-11-29, 2026-06-01, 2026-01-05

#### Scenario: A page created now comes first
- **WHEN** a post is created in the admin under that blog
- **THEN** it is the first post listed on the Pages screen
