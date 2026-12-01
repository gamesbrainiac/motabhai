# admin-writing-layout Specification

## Purpose

The document-like edit page of the admin: which records are edited as a document, and where the title, the other fields, the body and the page's panels are placed on it.

## Requirements

### Requirement: Which records get the writing layout
The edit page SHALL use the writing layout when the record's model has a field named `title` of type `string` and a `markdown` field marked `body = true`. Every other record SHALL keep the form layout unchanged. The choice SHALL apply to translations as to the primary language, and to notebook records as to Markdown records. The "New page" form SHALL keep the form layout.

#### Scenario: A post is edited as a document
- **GIVEN** a model with a string `title` and a Markdown `body = true` field
- **WHEN** the edit page of one of its records is requested
- **THEN** the page is marked as the writing layout

#### Scenario: A model without a body keeps the form
- **GIVEN** a model with a `title` but no body field
- **WHEN** the edit page of one of its records is requested
- **THEN** the page is the form layout as before

#### Scenario: A model whose title is not a string keeps the form
- **GIVEN** a model whose `title` field is of type `markdown`
- **WHEN** the edit page of one of its records is requested
- **THEN** the page is the form layout as before

#### Scenario: A notebook post is edited as a document
- **GIVEN** a model with a string `title`, a Markdown `body = true` field and `formats` allowing notebooks
- **WHEN** the edit page of one of its notebook records is requested
- **THEN** the page is marked as the writing layout

#### Scenario: The New page form keeps the form layout
- **WHEN** the "New page" form is requested for a model that gets the writing layout
- **THEN** the form is not marked as the writing layout

### Requirement: The title is edited as a heading
In the writing layout the `title` field SHALL be a single-line input at the top of the page, at heading size with no card or visible label. It SHALL keep an accessible label, its placeholder ("Untitled" when the model sets none), its required mark and its description, shown under the input. It SHALL be submitted under its form-layout name. Enter in it SHALL move focus to the body and SHALL NOT submit the form.

#### Scenario: The title is saved like any field
- **WHEN** the title is changed to "A new name" in the writing layout and the page is saved
- **THEN** the file's `title` is "A new name"

#### Scenario: The title's description is shown
- **GIVEN** a model whose `title` field has a description
- **WHEN** the edit page is requested
- **THEN** the description is shown after the title input and the input refers to it

#### Scenario: Enter goes to the body
- **WHEN** Enter is pressed in the title
- **THEN** focus is in the body editor and the page has not been saved

#### Scenario: A refused title shows its problem
- **WHEN** a required title is emptied and the page is saved
- **THEN** the save is refused and the problem is shown under the title

### Requirement: Other fields live in a Properties panel
In the writing layout every field other than the title, the body and flow fields SHALL be inside a "Properties" panel placed between the title and the body, showing the number of fields in its heading. The panel SHALL be collapsed by default and SHALL be open when any field in it has a problem. A model with no such fields SHALL have no Properties panel. Fields in a collapsed panel SHALL still be submitted.

#### Scenario: Properties are collapsed by default
- **GIVEN** a post model with `date` and `tags` fields besides title and body
- **WHEN** the edit page is requested
- **THEN** there is a closed "Properties" panel with the count 2 holding the date and tags fields

#### Scenario: A refused property opens the panel
- **WHEN** the page is saved with an invalid date
- **THEN** the save is refused and the Properties panel is open with the problem under the date

#### Scenario: Collapsed properties are kept on save
- **WHEN** only the body is edited and the page is saved with Properties collapsed
- **THEN** the file's other fields are unchanged

#### Scenario: A model with only title and body has no panel
- **GIVEN** a model with only `title` and a body field
- **WHEN** the edit page is requested
- **THEN** there is no Properties panel

### Requirement: The body is the page
In the writing layout the body field SHALL follow the Properties panel, shown without a card border or visible label, growing with its content rather than scrolling inside a fixed box, with its toolbar staying in view while the page scrolls. Flow fields SHALL follow the body in the form's order, then "Page settings" as a panel and the save bar, then "Attachments" as a panel.

#### Scenario: The parts are in order
- **WHEN** the edit page of a post with a flow field is requested
- **THEN** the page has, in this order, the title, Properties, the body, the flow field, Page settings, the save bar, Attachments

#### Scenario: A long body grows the page
- **WHEN** 200 lines are typed into the body
- **THEN** the body editor has no scrollbar of its own and the page scrolls

### Requirement: The view defaults to Editor on the writing layout
The Split / Editor / Preview toggle SHALL remain on the writing layout. When no view has been chosen in this browser, the writing layout SHALL show the editor alone and the form layout SHALL show the split view as before. A view chosen with the toggle, including Split, SHALL be remembered and apply to both layouts.

#### Scenario: A post opens without the preview
- **WHEN** a post's edit page is opened in a browser with no stored view
- **THEN** the preview frame is not visible and "Editor" is pressed

#### Scenario: A form-layout page still opens split
- **WHEN** the edit page of a record without the writing layout is opened in a wide browser with no stored view
- **THEN** the preview frame is visible

#### Scenario: Choosing Split is remembered
- **WHEN** "Split" is clicked on a post's edit page and the page is reloaded
- **THEN** the preview frame is visible

### Requirement: The writing layout works on narrow screens and for assistive technology
At widths below the admin's drawer breakpoint the writing layout SHALL remain a single column with nothing cut off or scrolling sideways (tables aside). The page SHALL have exactly one level-one heading or heading-equivalent naming the record, and the title input, Properties panel and body SHALL be reachable in that order by Tab.

#### Scenario: A narrow window shows one column
- **WHEN** the browser window is made 500 pixels wide on a post's edit page
- **THEN** the title, Properties and body are each as wide as the page and the page does not scroll sideways
