# admin-draft-recovery Specification

## Purpose

Protects unsaved edits in the admin's edit form: the page says when there are unsaved changes, keeps them in the browser, and offers them back after a crash, a closed tab or a navigation.

## Requirements

### Requirement: Unsaved changes are indicated
The edit page SHALL show "Unsaved changes" beside the Save button whenever the form's values differ from those the page was loaded with, and SHALL stop showing it when they are equal again. A page shown after a refused save SHALL show it. The indicator SHALL be announced politely to assistive technology.

#### Scenario: Typing marks the page unsaved
- **WHEN** a character is typed into any field of the edit form
- **THEN** the page shows "Unsaved changes"

#### Scenario: Undoing the edit clears the mark
- **WHEN** a character is typed into the title and then deleted
- **THEN** the page does not show "Unsaved changes"

#### Scenario: A saved page is clean
- **WHEN** the page is saved successfully
- **THEN** the page shown afterwards does not show "Unsaved changes"

#### Scenario: A refused save stays unsaved
- **WHEN** a save is refused
- **THEN** the page shows "Unsaved changes"

### Requirement: The form is kept as a draft while it is edited
While the edit form has unsaved changes, the browser SHALL keep a draft of every value the form would submit (fields, page settings, flow blocks and cells, but not run results), together with the time and the revision of the page it was based on, within one second of the last change. Drafts SHALL be kept separately per record and per language. When the form returns to its loaded values the draft SHALL be removed. Drafts SHALL never be sent anywhere except back to this site on Restore.

#### Scenario: A draft is offered after leaving without saving
- **WHEN** "unsaved words" is typed into the body, the browser goes to another admin page and comes back
- **THEN** the page shows a draft banner

#### Scenario: Languages have separate drafts
- **GIVEN** an unsaved edit of a page's English text
- **WHEN** the page's German translation is opened
- **THEN** no draft banner is shown

#### Scenario: A reverted form leaves no draft
- **WHEN** a character is typed and deleted, and the page is reloaded
- **THEN** no draft banner is shown

#### Scenario: Run results are not in the draft
- **GIVEN** a notebook post whose cell was run without saving
- **WHEN** the page is left and reopened
- **THEN** the draft offered holds the cell's source and not the outputs of the run

### Requirement: A draft is offered, never applied by itself
When an edit page is opened and a draft exists for that record and language whose values differ from the page's, the page SHALL show a banner above the form reading "Unsaved changes from <local date and time>" with "Restore" and "Discard" buttons, and SHALL show the page as it is on disk. The form SHALL not take any value from the draft unless Restore is chosen. A draft equal to the page's values SHALL be removed without a banner.

#### Scenario: The page shows what is on disk until Restore
- **GIVEN** a draft whose body is "draft text" for a page whose file says "disk text"
- **WHEN** the edit page is opened
- **THEN** the banner is shown and the body holds "disk text"

#### Scenario: A draft matching the page is dropped
- **GIVEN** a draft whose values equal the page's
- **WHEN** the edit page is opened
- **THEN** no banner is shown and the draft is gone

### Requirement: Restore puts the whole draft back
Choosing Restore SHALL replace the form's values with the draft's, including added, removed and reordered flow blocks, without saving and without reloading the page, then remove the banner, show "Unsaved changes" and update the live preview. Saving afterwards SHALL write the restored values. Values of fields the model no longer has SHALL be ignored.

#### Scenario: Restore brings back the text
- **GIVEN** a draft whose body is "draft text"
- **WHEN** "Restore" is clicked
- **THEN** the body holds "draft text", the page shows "Unsaved changes" and the file is unchanged

#### Scenario: Restore brings back an added flow block
- **GIVEN** a draft made after adding a Text block holding "in a block"
- **WHEN** "Restore" is clicked
- **THEN** the page has an editor "Text" holding "in a block"

#### Scenario: A restored draft can be saved
- **WHEN** "Restore" is clicked and the page is saved
- **THEN** the file contains the draft's text and no draft banner is shown afterwards

### Requirement: Discard and saving remove the draft
Choosing Discard SHALL remove the draft and the banner and leave the form as loaded. A successful save SHALL remove the record's draft for that language. A refused save SHALL keep it. Editing the form while the banner is shown SHALL replace the old draft with the new edits and remove the banner.

#### Scenario: Discard forgets the draft
- **WHEN** "Discard" is clicked and the page is reloaded
- **THEN** no banner is shown and the body holds the file's text

#### Scenario: Saving forgets the draft
- **WHEN** an edited page is saved and opened again
- **THEN** no banner is shown

#### Scenario: Typing past the banner replaces the draft
- **GIVEN** a banner is shown for an old draft
- **WHEN** "newer" is typed into the body and the page is reloaded
- **THEN** the banner is shown and Restore puts back text containing "newer"

### Requirement: A stale draft is flagged
Each edit page SHALL carry a revision that changes whenever the record's source file changes. When the offered draft's revision differs from the page's, the banner SHALL additionally say "This page has changed on disk since." Restore and Discard SHALL work the same.

#### Scenario: A page changed on disk warns
- **GIVEN** a draft for a page
- **WHEN** the page's file is changed outside the admin and the edit page is opened
- **THEN** the banner shows "This page has changed on disk since."

#### Scenario: An unchanged page does not warn
- **GIVEN** a draft for a page whose file has not changed
- **WHEN** the edit page is opened
- **THEN** the banner does not show "changed on disk"

#### Scenario: The revision follows the file
- **WHEN** the edit page is requested, the record's file is changed, and the page is requested again
- **THEN** the two pages carry different revisions, and two requests without a change carry the same one

### Requirement: Drafts are bounded and optional
Drafts older than 30 days SHALL be removed when any edit page is opened. When browser storage is unavailable or full, editing and saving SHALL work as without drafts and no error SHALL be shown. Drafts SHALL be kept only for the edit form, not the "New page" form or databags.

#### Scenario: An old draft is not offered
- **GIVEN** a draft dated 31 days ago
- **WHEN** the edit page is opened
- **THEN** no banner is shown and the draft is gone

#### Scenario: Editing works without storage
- **GIVEN** a browser whose storage refuses writes
- **WHEN** a page is edited and saved
- **THEN** the save succeeds and no error is shown

### Requirement: Restoring re-renders the form without saving
The edit endpoint SHALL accept the form's values with the action `restore` and answer with the edit page rendered from those values, as it does for the flow block actions, without writing the record and without starting a build.

#### Scenario: Restore over HTTP changes nothing on disk
- **WHEN** the edit form is posted with the action "restore" and a changed body
- **THEN** the response is the edit page holding the changed body and the record's file is unchanged
