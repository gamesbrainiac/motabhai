# Spec Delta

## MODIFIED Requirements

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
