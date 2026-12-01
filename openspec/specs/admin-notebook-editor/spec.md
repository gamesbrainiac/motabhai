# admin-notebook-editor Specification

## Purpose

Lets notebook posts be created and edited in the admin as a sequence of cells, with the same writing experience as Markdown posts for prose, while keeping the notebook file intact for Jupyter.

## Requirements

### Requirement: The format is chosen when a page is created
The "New page" form SHALL offer a "Format" choice of "Markdown" and "Notebook" when the chosen model allows both, defaulting to the first in the model's `formats`. A model allowing one format SHALL offer no choice and use it. Creating in the notebook format SHALL write `index.ipynb` as a version 4.5 notebook with the form's fields under `metadata.motabhai`, the site's default kernel recorded, and one empty Markdown cell. A request naming a format the model does not allow SHALL be refused.

#### Scenario: A blog post can start as a notebook
- **GIVEN** a model with `formats = ["markdown", "notebook"]`
- **WHEN** a page is created with the format "Notebook" and the title "Analysis"
- **THEN** the record's directory holds "index.ipynb" whose `metadata.motabhai.title` is "Analysis", and no "index.md"

#### Scenario: A Markdown-only model offers no choice
- **WHEN** the "New page" form is requested for a model without `formats`
- **THEN** the form has no "Format" control

#### Scenario: A forged format is refused
- **WHEN** the new-page form for a Markdown-only model is posted with the format "notebook"
- **THEN** the response is a refusal and no file is written

### Requirement: A post can be created from an uploaded notebook
With the notebook format chosen, the "New page" form SHALL accept an optional `.ipynb` file. The new record's notebook SHALL be that file with its cells, outputs and metadata kept, and the form's fields written to `metadata.motabhai` (replacing any already there for the same names). A file that is not a valid version 4 notebook, or larger than the admin's upload limit, SHALL be refused with the problem shown and nothing written.

#### Scenario: An uploaded notebook becomes a post
- **WHEN** a page is created with the format "Notebook", the title "From Jupyter" and an uploaded notebook with three cells and outputs
- **THEN** the record's "index.ipynb" has those three cells and outputs and `metadata.motabhai.title` is "From Jupyter"

#### Scenario: A file that is not a notebook is refused
- **WHEN** a text file named "notes.ipynb" that is not JSON is uploaded
- **THEN** the form is shown again with a problem naming the file and no record is created

### Requirement: A notebook post is edited as a document of cells
The edit page of a notebook record SHALL use the writing layout with the title and Properties as for Markdown posts, and, in place of the single body, the notebook's cells in order. The fields in Properties SHALL be the model's fields other than title and body, read from and saved to `metadata.motabhai`. The page SHALL show that the record is a notebook. Page settings, attachments, the view toggle, the live preview and Ctrl/Cmd+S SHALL work as for Markdown posts.

#### Scenario: The cells are on the page in order
- **GIVEN** a notebook with a Markdown cell "Intro", a code cell "x = 1" and a Markdown cell "Outro"
- **WHEN** its edit page is requested
- **THEN** the page has three cells in that order, of the kinds Markdown, code, Markdown

#### Scenario: Properties save to metadata
- **WHEN** the date is changed in Properties and the page is saved
- **THEN** the notebook's `metadata.motabhai.date` holds the new date

#### Scenario: The preview shows unsaved cells
- **WHEN** a Markdown cell is edited without saving
- **THEN** the preview frame soon shows the edited text

### Requirement: Markdown cells use the Markdown editor
Each Markdown cell SHALL be edited with the admin's Markdown editor, always in source mode: the text is shown as written, never drawn in place, and the cell's toolbar has no Source toggle. The toolbar, typing shortcuts and the slash menu SHALL behave as specified for Markdown fields. An empty Markdown cell SHALL show the empty-editor hint. Raw cells SHALL be shown as plain text editors without rendering. Markdown fields outside a notebook SHALL keep live mode.

#### Scenario: A Markdown cell shows its text as written
- **GIVEN** a Markdown cell "Some **bold** text" with the cursor in another cell
- **THEN** the cell shows "Some **bold** text" and its toolbar has no "Source" button

#### Scenario: The slash menu works in a cell
- **WHEN** "/" is typed on an empty line of a Markdown cell and "Heading 2" is chosen
- **THEN** that cell's text has "## " on that line

### Requirement: A Markdown cell can be previewed
Each Markdown cell SHALL have a "Preview" toggle button, which code and raw cells lack. Pressing it SHALL replace that cell's editor with its current text, saved or not, rendered as the site publishes it and sanitised so that nothing in it can run in the admin, without reloading or writing anything. Pressing it again, or double-clicking the preview, SHALL bring the editor back with the focus in it. Cells SHALL open for editing, and a toggle SHALL work on its cell alone.

#### Scenario: Preview shows the cell rendered
- **GIVEN** a Markdown cell "Some **bold** text"
- **WHEN** "Preview" is pressed on it
- **THEN** the cell shows "Some bold text" with "bold" in bold, its editor is hidden, and the page has not reloaded

#### Scenario: Back to editing
- **GIVEN** a Markdown cell being previewed
- **WHEN** "Preview" is pressed again
- **THEN** the editor is shown with the cell's text and the cursor in it

#### Scenario: Unsaved text is previewed
- **WHEN** "# Fresh words" is typed into a Markdown cell and "Preview" is pressed
- **THEN** the preview shows the heading "Fresh words" and the file is unchanged

#### Scenario: A script does not run
- **GIVEN** a Markdown cell holding a script that would change the page's title
- **WHEN** "Preview" is pressed on it
- **THEN** the title is unchanged

#### Scenario: An empty cell
- **WHEN** "Preview" is pressed on an empty Markdown cell
- **THEN** the preview says there is nothing to preview

### Requirement: Code cells use a code editor
Each code cell SHALL be edited in a monospace code editor with syntax colours for the notebook's language when it is one the editor supports, with no live preview, toolbar or slash menu. Tab SHALL indent, with Escape then Tab leaving the editor. The cell SHALL be visually distinct from Markdown cells and labelled as code for assistive technology.

#### Scenario: Python code is coloured
- **GIVEN** a Python notebook with the code cell "def f(): pass"
- **THEN** the word "def" in that cell is shown in the keyword colour

#### Scenario: A slash in code opens no menu
- **WHEN** "/" is typed on an empty line of a code cell
- **THEN** no menu opens

### Requirement: Stored outputs are shown under their cell
Under each code cell the edit page SHALL show the cell's stored outputs, rendered and sanitised exactly as the built site renders them, read-only, and not part of what the cell's editor edits. Output images SHALL be shown for hidden and unbuilt records too. A cell with no outputs SHALL show none.

#### Scenario: A stored result is shown
- **GIVEN** a code cell with the stream output "42\n"
- **WHEN** the edit page is opened
- **THEN** "42" is shown under that cell and is not editable

#### Scenario: A stored plot is shown
- **GIVEN** a code cell with an `image/png` output
- **WHEN** the edit page is opened
- **THEN** an image is shown under that cell

#### Scenario: A script in an output does not run in the admin
- **GIVEN** a code cell whose HTML output contains a script that would change the page's title
- **WHEN** the edit page is opened
- **THEN** the page's title is unchanged

### Requirement: Cells can be added, removed, moved and changed
Every cell SHALL offer, by named buttons and by keyboard: add a Markdown or a code cell below, move up, move down, delete, and switch kind. An empty notebook SHALL offer adding a first cell. In a Markdown cell the slash menu SHALL also list "Code cell", which adds a code cell below with the cursor in it. These actions SHALL not reload the page, SHALL keep every other cell's unsaved text, and SHALL write nothing until Save.

#### Scenario: Adding a code cell
- **WHEN** "Add code cell below" is used on the first of two cells
- **THEN** there are three cells, the second is an empty code cell with the cursor in it, and the page has not reloaded

#### Scenario: Moving a cell
- **GIVEN** cells "A", "B", "C"
- **WHEN** "Move up" is used on "C" and the page is saved
- **THEN** the notebook's cells are "A", "C", "B"

#### Scenario: Deleting a cell is not written until Save
- **WHEN** a cell is deleted and the page is reloaded without saving
- **THEN** the notebook file still has the cell

#### Scenario: Code cell from the slash menu
- **WHEN** "/code cell" is typed on an empty line of a Markdown cell and Enter is pressed
- **THEN** a code cell follows that cell, the cursor is in it, and the Markdown cell does not contain "/code"

#### Scenario: Unsaved text survives a cell action
- **WHEN** "kept" is typed into one cell and another cell is moved
- **THEN** the first cell still holds "kept"

### Requirement: Switching a cell's kind keeps its text
Switching a code cell to Markdown SHALL keep its source as the Markdown text and drop its outputs and execution count on save; switching a Markdown cell to code SHALL keep its source as code with no outputs. The switch SHALL ask for confirmation only when it would drop outputs.

#### Scenario: Code to Markdown drops outputs after confirming
- **GIVEN** a code cell "x" with a stored output
- **WHEN** it is switched to Markdown, the confirmation is accepted and the page is saved
- **THEN** the notebook's cell is a Markdown cell with the source "x" and no outputs

#### Scenario: Markdown to code asks nothing
- **WHEN** a Markdown cell is switched to code
- **THEN** it becomes a code cell with the same text without a confirmation

### Requirement: Editing code marks its output out of date
When a code cell that has stored outputs is saved with changed source, the outputs SHALL be kept and the cell recorded in the notebook as out of date. The edit page SHALL mark such a cell's outputs "Out of date", and SHALL mark them so at once while the source differs from what was loaded. The mark SHALL clear when the cell is next run, in the admin or in another Jupyter tool. A cell with source but no outputs SHALL be marked "Not run".

#### Scenario: Changing code marks the output at once
- **GIVEN** a code cell "print(1)" with the output "1"
- **WHEN** the code is changed to "print(2)"
- **THEN** the output "1" is still shown and is marked "Out of date"

#### Scenario: The mark is saved with the notebook
- **WHEN** that page is saved and opened again
- **THEN** the output is marked "Out of date"

#### Scenario: Running the cell elsewhere clears the mark
- **GIVEN** a cell saved as out of date
- **WHEN** the notebook file is replaced by one in which that cell has a new execution count and output, and the edit page is opened
- **THEN** the output is not marked "Out of date"

#### Scenario: A cell never run says so
- **GIVEN** a code cell "x = 1" with no outputs
- **THEN** the cell is marked "Not run"

### Requirement: Saving keeps the notebook intact
Saving SHALL change only what was edited: sources of edited cells, the order and set of cells, and `metadata.motabhai`. Everything else SHALL be preserved, including outputs, execution counts, cell ids, cell and notebook metadata, attachments, and keys motabhai does not know. New cells SHALL get unique ids when the notebook's version has them. A save in which nothing changed SHALL NOT write the file.

#### Scenario: Saving without changes writes nothing
- **WHEN** a notebook post's edit page is opened and saved without edits
- **THEN** the file's bytes and modification time are unchanged

#### Scenario: Editing one cell keeps the rest
- **GIVEN** a notebook with outputs, cell ids, a kernelspec and an unknown top-level metadata key
- **WHEN** one Markdown cell's text is changed and the page is saved
- **THEN** every other cell, every output, every id, the kernelspec and the unknown key are unchanged in the file

#### Scenario: A new cell gets an id
- **GIVEN** a version 4.5 notebook
- **WHEN** a cell is added and the page is saved
- **THEN** the new cell has an id that no other cell has

### Requirement: A notebook changed on disk is not overwritten
The edit page SHALL carry the revision of the notebook file its cells were read from. A save, a cell action, a restored draft or a preview whose cells were read from another revision than the file's now SHALL write nothing and say that the notebook changed on disk and the page needs reloading, keeping the typed text, and SHALL keep doing so until the page is reloaded. After a reload the save SHALL succeed.

#### Scenario: A save after Jupyter changed the file is refused
- **GIVEN** a notebook's edit page is open
- **WHEN** a cell is inserted at the top in Jupyter and saved, and then a cell is edited on the page and the page is saved
- **THEN** the file is as Jupyter wrote it, and the page says the notebook changed on disk and still holds the edited text

#### Scenario: Saving after a reload works
- **WHEN** the page is then reloaded, the cell edited again and the page saved
- **THEN** the file has Jupyter's new cell and the edit

### Requirement: A changed notebook is written as Jupyter writes it
A notebook that is written SHALL be valid version 4 JSON in Jupyter's own style: one-space indentation, each cell's source as a list of lines, non-ASCII characters unescaped, the order of keys as read, and a final newline. A notebook last written by Jupyter and then edited in one cell SHALL therefore differ from its previous text only in that cell and `metadata.motabhai`.

#### Scenario: The diff is limited to the edited cell
- **GIVEN** a notebook file as Jupyter wrote it
- **WHEN** one word is changed in one Markdown cell and the page is saved
- **THEN** the lines of the file that differ are all within that cell's source

#### Scenario: The saved file is still a notebook
- **WHEN** any edit is saved
- **THEN** the file loads again as a valid version 4 notebook with the same cells

### Requirement: Validation problems are shown as for Markdown posts
A save that the model's rules refuse SHALL write nothing and show each problem at its field, opening Properties when the field is inside it, with the cells keeping their unsaved text.

#### Scenario: A refused save keeps the cells
- **WHEN** a required title is emptied, a cell is edited, and the page is saved
- **THEN** the save is refused, the problem is under the title, and the cell holds the edited text

### Requirement: Drafts cover notebook posts
The unsaved indicator and draft recovery SHALL cover notebook posts: the draft holds the fields and every cell's kind, source and position, and Restore puts back added, removed, moved and switched cells. Stored outputs SHALL NOT be copied into the draft; after Restore a cell shows the outputs the file has for it.

#### Scenario: A draft restores cells
- **GIVEN** an unsaved edit that added a code cell "y = 2"
- **WHEN** the page is left, reopened and "Restore" is clicked
- **THEN** the page has that code cell holding "y = 2"

### Requirement: Notebook posts are recognisable in the admin's lists
The Pages table, the page tree and search results SHALL mark notebook records as notebooks, and the edit button on a built notebook page SHALL open its edit page as for any record.

#### Scenario: The Pages table marks a notebook
- **WHEN** the Pages table lists a notebook post
- **THEN** its row carries a "Notebook" mark
