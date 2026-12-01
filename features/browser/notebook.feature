@browser
Feature: The notebook cell editor in a browser
  A notebook post is edited as a column of cells: Markdown cells in the
  Markdown editor (as source, with a Preview button), code cells in a code editor, with the stored outputs shown
  under them. These scenarios check what only a browser shows: the editors,
  the cell buttons and shortcuts that change the page without reloading it,
  the marks on outputs, and drafts. What the server sends and writes is in
  `admin_notebooks.feature`.

  # New steps (defined in crates/motabhai/tests/bdd/steps/browser_notebook.rs;
  # a cell is named by its 1-based position on the page):
  #   When I put the cursor in cell {int}
  #   When I type {string} into cell {int}
  #   When I press {string} in cell {int}
  #   When I click {string} on cell {int}
  #   Then there are {int} cells
  #   Then cell {int} is a {word} cell                     (Markdown, code or raw)
  #   Then cell {int} holds {string}
  #   Then cell {int} shows {string}
  #   Then cell {int} shows the hint {string}
  #   Then cell {int} has no toolbar
  #   Then cell {int} is a plain text area
  #   Then the text {string} in cell {int} is in the keyword colour
  #   Then the first line of cell {int} starts with white space
  #   Then the cursor is in cell {int}
  #   Then the focus has left cell {int}
  #   Then the output of cell {int} shows {string}
  #   Then the output of cell {int} is not editable
  #   Then the output of cell {int} is marked {string}
  #   Then the output of cell {int} is not marked {string}
  #   Then cell {int} is marked {string}
  #   Then the output of cell {int} has an image that has loaded
  #   Then the page title is not {string}
  #   When I double-click the preview of cell {int}
  #   Then the preview of cell {int} shows {string}
  #   Then the preview of cell {int} has the element {string}       (a CSS selector)
  #   Then the preview of cell {int} has an image that has loaded
  #   Then cell {int} is being edited|previewed
  #   Then the editor of cell {int} is in source mode
  #   Then the toolbar of cell {int} has no {string} button
  #   Then cell {int} has no {string} button
  # Reused: the slash menu, draft banner and unsaved-mark steps of
  # browser_slash.rs and browser_drafts.rs, the notebook steps of notebooks.rs
  # and notebook_save.rs.
  #
  # Meanings. "Cell N holds" is the value of the cell's hidden textarea, which
  # the editor keeps equal to its document. "Cell N shows" is what the editor
  # shows: a Markdown cell's text as written, since its editor is always in
  # source mode. "The preview of cell N" is the `.cell-preview` its Preview
  # button fills. "Is marked" looks at the `.tag`
  # elements of the cell (of its output, for "the output of"). Cell actions
  # are the cell's buttons, named by aria-label.
  #
  # Decisions for the script (cells.js): with the focus in a cell,
  # Ctrl/Cmd+Shift+ArrowUp and Ctrl/Cmd+Shift+ArrowDown move the cell up and
  # down, and the focus stays in it (both Ctrl and Cmd are bound, so the
  # `Control+...` steps pass on a Mac and on Linux). After "Add code cell
  # below" or the slash menu's "Code cell", the new cell's editor has the
  # focus. Switching a code cell with outputs to Markdown opens the admin's
  # confirm dialog: 'Switch cell N to Markdown? Its output will be removed.',
  # buttons "Switch" and "Cancel"; with no outputs, or to code, it asks
  # nothing. A cell's aria-label and the buttons' targets follow its position
  # again after every action.

  Background:
    Given a new site
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"
      required = true
      """
    And the file "models/blog.toml":
      """
      [children]
      model = "blog-post"
      """
    And the file "models/blog-post.toml":
      """
      [model]
      formats = ["markdown", "notebook"]

      [fields.title]
      type = "string"

      [fields.body]
      type = "markdown"
      body = true
      """
    And the file "templates/page.html":
      """
      <h1>{{ this.title }}</h1>
      """
    And the file "templates/blog.html":
      """
      Blog
      """
    And the file "templates/blog-post.html":
      """
      <h1>{{ this.title }}</h1><main>{{ this.body }}</main>
      """
    And the file "content/index.md":
      """
      +++
      title = "Home"
      +++
      """
    And the file "content/blog/index.md":
      """
      +++
      _model = "blog"
      +++
      """
    And the file "content/blog/plain/index.md":
      """
      +++
      title = "Plain"
      +++

      Just a post.
      """

  # spec: admin-notebook-editor/Markdown cells use the Markdown editor
  Rule: Markdown cells use the Markdown editor

    Scenario: A Markdown cell shows its text as written
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind     | source             |
        | markdown | Some **bold** text |
        | markdown | Another            |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I put the cursor in cell 2
      Then cell 1 shows "Some **bold** text"
      And cell 1 holds "Some **bold** text"
      And the editor of cell 1 is in source mode
      And cell 1 is being edited

    Scenario: A cell's toolbar has no Source button
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind     | source |
        | markdown | Text   |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      Then the toolbar of cell 1 has no "Source" button

    Scenario: A Markdown post's body is still drawn in place
      When the server is started in the site
      And I open "/admin/edit?key=/blog/plain" in the browser
      Then the editor "Body" is in live mode

    Scenario: The slash menu works in a cell
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind     | source |
        | markdown | First  |
        | markdown |        |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I put the cursor in cell 2
      And I type "/"
      Then the slash menu is open
      When I choose "Heading 2" in the slash menu
      Then cell 2 holds "## "
      And cell 1 holds "First"

    Scenario: An empty Markdown cell hints at the slash menu
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind     | source |
        | markdown |        |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      Then cell 1 shows the hint "Type '/' for commands"

    Scenario: A raw cell is a plain text editor
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source  |
        | raw  | **raw** |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      Then cell 1 is a raw cell
      And cell 1 is a plain text area
      When I type "still *plain*" into cell 1
      Then cell 1 holds "still *plain*"

    Scenario: A Markdown post's slash menu has no code cell
      When the server is started in the site
      And I open "/admin/edit?key=/blog/plain" in the browser
      And I type "/" into "Body"
      Then the slash menu is open
      And the slash menu shows "Heading 2"
      And the slash menu does not show "Code cell"

    Scenario: A notebook's Markdown cell offers a code cell in the slash menu
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind     | source |
        | markdown |        |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I put the cursor in cell 1
      And I type "/"
      Then the slash menu is open
      And the slash menu shows "Code cell"

  # spec: admin-notebook-editor/A Markdown cell can be previewed
  Rule: A Markdown cell can be previewed

    Scenario: Preview shows the cell as the site publishes it
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind     | source             |
        | markdown | Some **bold** text |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Preview" on cell 1
      Then cell 1 is being previewed
      And the preview of cell 1 shows "Some bold text"
      And the preview of cell 1 has the element "strong"
      And cell 1 holds "Some **bold** text"
      And the page has not reloaded

    Scenario: Pressing Preview again goes back to editing
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind     | source             |
        | markdown | Some **bold** text |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Preview" on cell 1
      Then cell 1 is being previewed
      When I click "Preview" on cell 1
      Then cell 1 is being edited
      And the cursor is in cell 1
      And cell 1 shows "Some **bold** text"

    Scenario: A double click on the preview goes back to editing
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind     | source |
        | markdown | Words  |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Preview" on cell 1
      Then the preview of cell 1 shows "Words"
      When I double-click the preview of cell 1
      Then cell 1 is being edited
      And the cursor is in cell 1

    Scenario: The preview shows text that is not saved
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind     | source |
        | markdown | Old    |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I type "# Fresh words" into cell 1
      And I click "Preview" on cell 1
      Then the preview of cell 1 shows "Fresh words"
      And the preview of cell 1 has the element "h1"
      And the file "content/blog/n/index.ipynb" does not contain "Fresh words"

    Scenario: One cell is previewed while another is edited
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind     | source |
        | markdown | First  |
        | markdown | Second |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Preview" on cell 1
      Then cell 1 is being previewed
      And cell 2 is being edited
      When I type "Changed" into cell 2
      Then cell 2 holds "Changed"
      And the preview of cell 1 shows "First"

    Scenario: An empty cell has nothing to preview
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind     | source |
        | markdown |        |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Preview" on cell 1
      Then the preview of cell 1 shows "Nothing to preview."

    Scenario: A script in a Markdown cell does not run in the preview
      Given the file "content/blog/n/index.ipynb":
        """
        {
         "cells": [
          {"cell_type": "markdown", "metadata": {}, "source": "Text<img src=x onerror=\"document.title='pwned'\"><script>document.title='pwned'</script>"}
         ],
         "metadata": {"motabhai": {"title": "N"}},
         "nbformat": 4,
         "nbformat_minor": 5
        }
        """
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Preview" on cell 1
      Then the preview of cell 1 shows "Text"
      And the page title is not "pwned"

    Scenario: A code cell has no Preview button
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source |
        | code | x = 1  |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      Then cell 1 is a code cell
      And cell 1 has no "Preview" button

  # spec: admin-notebook-editor/Code cells use a code editor
  Rule: Code cells use a code editor

    Scenario: Python code is coloured
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source        |
        | code | def f(): pass |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      Then cell 1 is a code cell
      And the text "def" in cell 1 is in the keyword colour

    Scenario: A slash in code opens no menu
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source |
        | code |        |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I put the cursor in cell 1
      And I type "/"
      Then cell 1 holds "/"
      And no slash menu is open

    Scenario: A code cell has no toolbar
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind     | source |
        | markdown | Text   |
        | code     | x = 1  |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      Then cell 2 has no toolbar

    Scenario: Tab indents and Escape then Tab leaves the editor
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source |
        | code | x = 1  |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I press "Tab" in cell 1
      Then the first line of cell 1 starts with white space
      And the cursor is in cell 1
      When I press "Escape" in cell 1
      And I press "Tab" in cell 1
      Then the focus has left cell 1

  Rule: Cells are added, moved and removed without reloading

    Scenario: Adding a code cell below
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind     | source |
        | markdown | First  |
        | markdown | Second |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Add code cell below" on cell 1
      Then there are 3 cells
      And cell 2 is a code cell
      And cell 2 holds ""
      And the cursor is in cell 2
      And cell 3 holds "Second"
      And the page has not reloaded

    Scenario: A code cell from the slash menu
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind     | source |
        | markdown | Intro  |
        | markdown | Outro  |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I put the cursor in cell 1
      And I press "Enter"
      And I type "/code cell"
      Then the slash menu is open
      When I press "Enter"
      Then there are 3 cells
      And cell 2 is a code cell
      And the cursor is in cell 2
      And cell 1 holds "Intro"
      And cell 3 holds "Outro"
      And the page has not reloaded

    Scenario: Unsaved text survives another cell's move
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind     | source |
        | markdown | A      |
        | markdown | B      |
        | markdown | C      |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I type "kept" into cell 1
      And I click "Move up" on cell 3
      Then cell 1 holds "kept"
      And cell 2 holds "C"
      And cell 3 holds "B"
      And the page has not reloaded

    Scenario: Moving a cell up is written when the page is saved
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind     | source |
        | markdown | A      |
        | markdown | B      |
        | markdown | C      |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Move up" on cell 3
      Then cell 2 holds "C"
      And the notebook "content/blog/n/index.ipynb" has the cells:
        | kind     | source |
        | markdown | A      |
        | markdown | B      |
        | markdown | C      |
      When I click "Save"
      Then the browser is soon at "/admin/edit?key=/blog/n&saved"
      And the notebook "content/blog/n/index.ipynb" has the cells:
        | kind     | source |
        | markdown | A      |
        | markdown | C      |
        | markdown | B      |

    Scenario: A deleted cell is still in the file until the page is saved
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind     | source |
        | markdown | A      |
        | markdown | B      |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Delete" on cell 2
      Then there are 1 cells
      When I open "/admin/edit?key=/blog/n" in the browser
      Then there are 2 cells
      And the notebook "content/blog/n/index.ipynb" has the cells:
        | kind     | source |
        | markdown | A      |
        | markdown | B      |

    Scenario: A cell moves with the keyboard
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind     | source |
        | markdown | A      |
        | markdown | B      |
        | markdown | C      |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I press "Control+Shift+ArrowDown" in cell 1
      Then cell 1 holds "B"
      And cell 2 holds "A"
      And the cursor is in cell 2
      When I press "Control+Shift+ArrowUp" in cell 2
      Then cell 1 holds "A"
      And the page has not reloaded

  Rule: A kind switch asks before dropping outputs

    Scenario: Code to Markdown drops the output after a confirmation
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source | output |
        | code | x      | 1      |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Switch to Markdown" on cell 1
      Then the page soon shows "Its output will be removed."
      When I click "Switch"
      Then cell 1 is a Markdown cell
      And cell 1 holds "x"
      When I click "Save"
      Then the browser is soon at "/admin/edit?key=/blog/n&saved"
      And the notebook "content/blog/n/index.ipynb" has the cells:
        | kind     | source |
        | markdown | x      |
      And the notebook "content/blog/n/index.ipynb" has "/cells/0/outputs" equal to '(absent)'

    Scenario: Cancelling the switch keeps the code cell and its output
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source | output |
        | code | x      | 1      |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Switch to Markdown" on cell 1
      Then the page soon shows "Its output will be removed."
      When I click "Cancel"
      Then the page soon stops showing "Its output will be removed."
      And cell 1 is a code cell
      And the output of cell 1 shows "1"

    Scenario: Markdown to code asks nothing
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind     | source |
        | markdown | x = 1  |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Switch to code" on cell 1
      Then cell 1 is a code cell
      And cell 1 holds "x = 1"
      And the page does not show "Its output will be removed."

  Rule: Outputs are marked out of date as soon as the code changes

    Background:
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source   | output |
        | code | print(1) | 1      |
        | code | x = 1    |        |

    Scenario: Changing the code marks the output at once
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      Then the output of cell 1 is not marked "Out of date"
      When I type "print(2)" into cell 1
      Then the output of cell 1 shows "1"
      And the output of cell 1 is marked "Out of date"
      And the page has not reloaded

    Scenario: Typing the original code back removes the mark
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I type "print(2)" into cell 1
      Then the output of cell 1 is marked "Out of date"
      When I type "print(1)" into cell 1
      Then the output of cell 1 is not marked "Out of date"

    Scenario: The mark is still there after saving and reopening
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I type "print(2)" into cell 1
      And I click "Save"
      Then the browser is soon at "/admin/edit?key=/blog/n&saved"
      When I open "/admin/edit?key=/blog/n" in the browser
      Then the output of cell 1 is marked "Out of date"

    Scenario: A cell never run says so
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      Then cell 2 is marked "Not run"

  Rule: Stored outputs are shown, not edited

    Scenario: A stored result is shown under its cell and cannot be edited
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source   | output |
        | code | print(42) | 42     |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      Then the output of cell 1 shows "42"
      And the output of cell 1 is not editable

    Scenario: A stored plot is shown as an image that loads
      Given the fixture notebook "basic.ipynb" as "content/blog/basic/index.ipynb"
      When the server is started in the site
      And I open "/admin/edit?key=/blog/basic" in the browser
      Then the output of cell 3 has an image that has loaded

  Rule: Outputs cannot run scripts in the admin

    Scenario: A script in an output does not change the page
      Given the fixture notebook "unsafe.ipynb" as "content/blog/unsafe/index.ipynb"
      When the server is started in the site
      And I open "/admin/edit?key=/blog/unsafe" in the browser
      Then the output of cell 8 shows "KEEP-ME"
      And the page title is not "pwned"

  # spec: admin-notebook-editor/Drafts cover notebook posts
  Rule: Drafts cover notebook posts

    Background:
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source | output |
        | code | x = 1  | 42     |

    Scenario: A draft restores an added cell
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Add code cell below" on cell 1
      And I type "y = 2" into cell 2
      And a draft of "/blog/n" is soon kept
      And I open "/admin/edit?key=/blog/n" in the browser
      Then the draft banner is shown
      When I click "Restore"
      Then there are 2 cells
      And cell 2 is a code cell
      And cell 2 holds "y = 2"

    Scenario: A cell action alone marks the page unsaved
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      Then the page is not marked unsaved
      When I click "Add Markdown cell below" on cell 1
      Then the page is marked unsaved

    Scenario: A restored cell shows the outputs the file has
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Add Markdown cell below" on cell 1
      And a draft of "/blog/n" is soon kept
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Restore"
      Then there are 2 cells
      And cell 1 holds "x = 1"
      And the output of cell 1 shows "42"

  Rule: Saving and previewing work as for Markdown posts

    Scenario: Ctrl+S saves a notebook post
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind     | source |
        | markdown | Old    |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I type "New text" into cell 1
      And I press "Control+S"
      Then the browser is soon at "/admin/edit?key=/blog/n&saved"
      And the notebook "content/blog/n/index.ipynb" has the cells:
        | kind     | source   |
        | markdown | New text |

    Scenario: The preview shows an edited Markdown cell soon
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind     | source |
        | markdown | Old    |
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Split view"
      And I type "Fresh words" into cell 1
      Then the frame "preview" soon shows "Fresh words"
      And the page has not reloaded
