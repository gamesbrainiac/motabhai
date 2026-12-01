@browser
Feature: Markdown fields are shown formatted as they are typed
  A Markdown field opens in live mode: bold, headings, lists, code, task
  boxes, images and tables are drawn in place, and the Markdown marks are
  hidden until the cursor reaches them. What is saved is always the text as
  typed. The Source button shows the raw Markdown instead. The slash menu
  and typing shortcuts are in `slash_menu.feature`.

  # New steps (defined in crates/motabhai/tests/bdd/steps/browser_editor.rs):
  # the file {string} has a body of {int} lines
  # browser storage is unavailable
  # I put the cursor in {string} at line {int}
  # I put the cursor in {string} after {string}
  # I focus the button {string}
  # I press {string} until the cursor of {string} is at the end of line {int}
  # I click the checkbox of {string} in {string}
  # I press Space on the checkbox of {string} in {string}
  # I click the table cell {string} in {string}
  # the editor {string} shows {string}
  # the editor {string} does not show {string}
  # the editor {string} is in live mode
  # the editor {string} is in source mode
  # the editor {string} has no button {string}
  # the button {string} is pressed
  # the button {string} is not pressed
  # the text {string} in the editor {string} is bold
  # the text {string} in the editor {string} is italic
  # the text {string} in the editor {string} is struck through
  # the text {string} in the editor {string} is monospace
  # the text {string} in the editor {string} is a link
  # the text {string} in the editor {string} is in the keyword colour
  # the code {string} in the editor {string} is in one colour
  # the editor {string} reports no error
  # the editor {string} shows a heading {string} of level {int}
  # the editor {string} shows a bullet before {string}
  # the editor {string} shows the number {string} before {string}
  # the editor {string} shows a quote bar before {string}
  # the editor {string} shows a rule
  # the editor {string} shows a code block with {string}
  # the checkbox of {string} in {string} is ticked
  # the checkbox of {string} in {string} is not ticked
  # the checkbox of {string} in {string} is named {string}
  # the editor {string} soon shows an image named {string}
  # the editor {string} soon shows a placeholder naming {string} and {string}
  # the browser made no request to {string}
  # the editor {string} shows a table with the header cells {string} and {string}
  # the editor {string} shows a table row {string} and {string}
  # the column {int} of the table in {string} is aligned {string}
  # the table in {string} scrolls sideways
  # the input {string} holds either {string} or {string}
  # the code blocks and tables in the editor {string} are dark
  # the cursor of {string} is at the end of line {int}
  # the input {string} holds:   (a doc string: the value, line breaks and all)
  # I note the editors on the page
  # the editors swapped out of the page have been destroyed
  # moving the cursor of {string} down {int} lines one at a time takes under {float} ms a line
  # typing {int} characters at line {int} of {string} one at a time takes under {float} ms a character
  # the focus is not in the editor {string}
  # the editor {string} shows its search panel

  Background:
    Given a new site
    And the file "flowblocks/text.toml":
      """
      [fields.text]
      type = "markdown"
      """
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"
      required = true

      [fields.body]
      type = "markdown"
      body = true

      [fields.summary]
      type = "markdown"

      [fields.snippet]
      type = "html"

      [fields.content]
      type = "flow"
      """
    And the file "templates/page.html":
      """
      <body><h1>{{ this.title }}</h1></body>
      """
    And the file "content/index.md":
      """
      +++
      title = "Home"
      +++
      """
    And the file "content/about/index.md":
      """
      +++
      title = "About"
      +++

      Hello, *world*.
      """

  # spec: admin-markdown-editor/The saved text is the typed text
  Rule: The saved text is the typed text

    Scenario: Saving after viewing in live mode rewrites nothing
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        # Title

        * one
        * two

        Some __bold__ text

        Setext heading
        ==============

        | a  |   b |
        |:---|----:|
        | one | two   |

        A hard break  
        after two spaces

        ~~~rust
        fn main() {}
        ~~~
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Then the editor "Body" is in live mode
      And the editor "Body" shows a table with the header cells "a" and "b"
      When I press "Control+S"
      Then the browser is soon at "/admin/edit?key=/about&saved"
      And the file "content/about/index.md" is:
        """
        +++
        title = "About"
        +++

        # Title

        * one
        * two

        Some __bold__ text

        Setext heading
        ==============

        | a  |   b |
        |:---|----:|
        | one | two   |

        A hard break  
        after two spaces

        ~~~rust
        fn main() {}
        ~~~
        """

    Scenario: Typed Markdown is saved as typed
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "Some **bold** words & <b>tags</b>" into "Body"
      And I press "Control+S"
      Then the browser is soon at "/admin/edit?key=/about&saved"
      And the file "content/about/index.md" contains "Some **bold** words & <b>tags</b>"

  # spec: admin-markdown-editor/Live mode is the default for Markdown fields
  Rule: Live mode is the default for Markdown fields

    Scenario: A Markdown field opens in live mode
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Then the editor "Body" is in live mode
      And the editor "Summary" is in live mode

    Scenario: A new page's Markdown fields open in live mode
      When the server is started in the site
      And I open "/admin/new?parent=/&model=page" in the browser
      Then the editor "Body" is in live mode

    Scenario: An HTML field has no live mode
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Then the editor "Snippet" is in source mode
      And the editor "Snippet" has no button "Source"

    Scenario: A flow block added later is in live mode too
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "kept text" into "Body"
      And I choose "Text" in "Block type"
      And I click "Add block"
      Then the page soon shows "Text"
      And the editor "Text" is in live mode
      And the input "Body" holds "kept text"

    Scenario: Editors swapped out by a flow block are destroyed
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I note the editors on the page
      And I choose "Text" in "Block type"
      And I click "Add block"
      Then the page soon shows "Text"
      And the editors swapped out of the page have been destroyed
      When I note the editors on the page
      And I choose "Text" in "Block type"
      And I click "Add block"
      Then the editors swapped out of the page have been destroyed
      When I type "typed after two swaps" into "Body"
      Then the input "Body" holds "typed after two swaps"
      And the editor "Body" shows "typed after two swaps"
      And the editor "Body" reports no error

  # spec: admin-markdown-editor/Inline formatting renders in place
  Rule: Inline formatting renders in place

    Scenario Outline: Marks are hidden away from the cursor
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        First line

        Some <markdown> text
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" at line 1
      Then the editor "Body" shows "Some word text"
      And the editor "Body" does not show "<mark>"
      And the text "word" in the editor "Body" is <style>

      Examples:
        | markdown | mark | style          |
        | **word** | **   | bold           |
        | *word*   | *    | italic         |
        | ~~word~~ | ~~   | struck through |
        | `word`   | `    | monospace      |

    Scenario: Marks show under the cursor
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        Some **bold** text
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" after "Some **b"
      Then the editor "Body" shows "**bold**"

    Scenario: Marks are hidden again when the cursor leaves
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        First line

        Some **bold** text
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" after "Some **b"
      And I put the cursor in "Body" at line 1
      Then the editor "Body" does not show "**"

    Scenario: A link shows its text
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        First

        See [the docs](https://example.com/docs)
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" at line 1
      Then the editor "Body" shows "See the docs"
      And the editor "Body" does not show "https://example.com/docs"
      And the text "the docs" in the editor "Body" is a link

  # spec: admin-markdown-editor/Block formatting renders in place
  Rule: Block formatting renders in place

    Scenario Outline: A block shows without its marks
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        First

        <markdown>
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" at line 1
      Then the editor "Body" shows "<shown>"
      And the editor "Body" does not show "<hidden>"

      Examples:
        | markdown        | shown   | hidden |
        | ## Heading      | Heading | ##     |
        | > quoted        | quoted  | >      |
        | - item          | item    | - item |

    Scenario: A bullet is drawn for a list item
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        First

        - item
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" at line 1
      Then the editor "Body" shows a bullet before "item"

    Scenario: A numbered item shows its number
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        First

        1. item
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" at line 1
      Then the editor "Body" shows the number "1" before "item"

    Scenario: A quote is drawn with a bar
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        First

        > quoted
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" at line 1
      Then the editor "Body" shows a quote bar before "quoted"

    Scenario: A horizontal rule is drawn as a line
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        First

        ---
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" at line 1
      Then the editor "Body" shows a rule
      And the editor "Body" does not show "---"

    Scenario: A fenced code block is a monospace block
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        First

        ```
        code
        ```
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" at line 1
      Then the editor "Body" shows a code block with "code"
      And the editor "Body" does not show "```"

    Scenario Outline: Headings are sized by level
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        First

        <markdown> Heading
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" at line 1
      Then the editor "Body" shows a heading "Heading" of level <level>

      Examples:
        | markdown | level |
        | #        | 1     |
        | ##       | 2     |
        | ###      | 3     |

    Scenario: A heading's marks show when the cursor is on its line
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        ## Heading
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" at line 1
      Then the editor "Body" shows "## Heading"

    Scenario: A code block's fences show while the cursor is inside it
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        First

        ```
        code
        ```
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" after "```\nco"
      Then the editor "Body" shows "```"

  # spec: admin-markdown-editor/Code blocks are coloured by language
  Rule: Code blocks are coloured by language

    Scenario: A Rust block is coloured
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        ```rust
        fn main() {}
        ```
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Then the text "fn" in the editor "Body" is in the keyword colour

    Scenario Outline: Other languages and their aliases are coloured
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        ```<language>
        <code>
        ```
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Then the text "<keyword>" in the editor "Body" is in the keyword colour

      Examples:
        | language   | code               | keyword  |
        | js         | const a = 1;       | const    |
        | typescript | const a: number    | const    |
        | python     | def f(): pass      | def      |

    Scenario: A block is coloured in source mode too
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        ```rust
        fn main() {}
        ```
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I click "Source"
      Then the text "fn" in the editor "Body" is in the keyword colour

    Scenario: An unknown language is left plain
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        ```klingon
        fn main() {}
        ```
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Then the code "fn main() {}" in the editor "Body" is in one colour
      And the editor "Body" reports no error

    Scenario: A block naming no language is left plain
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        ```
        fn main() {}
        ```
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Then the code "fn main() {}" in the editor "Body" is in one colour

  # spec: admin-markdown-editor/Task checkboxes can be clicked
  Rule: Task checkboxes can be clicked

    Scenario: A task item shows a checkbox for its state
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        - [ ] **write** the post
        - [x] publish
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Then the checkbox of "write" in "Body" is not ticked
      And the checkbox of "publish" in "Body" is ticked
      And the checkbox of "write" in "Body" is named "write the post"

    Scenario: Clicking a checkbox ticks the item
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        - [ ] write
        - [ ] publish
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I click the checkbox of "write" in "Body"
      Then the input "Body" holds:
        """
        - [x] write
        - [ ] publish
        """

    Scenario: Clicking again unticks it
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        - [x] write
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I click the checkbox of "write" in "Body"
      Then the input "Body" holds "- [ ] write"

    Scenario: Space flips the checkbox
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        - [ ] write
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I press Space on the checkbox of "write" in "Body"
      Then the input "Body" holds "- [x] write"

  # spec: admin-markdown-editor/Images show inline
  Rule: Images show inline

    Scenario: An attachment shows inline
      Given the image "content/about/photo.png" of 40x30
      And the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        ![A photo](photo.png)
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Then the editor "Body" soon shows an image named "A photo"

    Scenario: A site-rooted address shows inline
      Given the image "content/about/photo.png" of 40x30
      And the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        ![A photo](/about/photo.png)
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Then the editor "Body" soon shows an image named "A photo"

    Scenario: A missing image shows a placeholder
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        ![Gone](missing.png)
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Then the editor "Body" soon shows a placeholder naming "Gone" and "missing.png"

    Scenario: An image on another site is not fetched
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        ![Remote](https://example.com/a.png)
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Then the editor "Body" soon shows a placeholder naming "Remote" and "https://example.com/a.png"
      And the browser made no request to "example.com"

    Scenario: A hidden record has no page to load images from
      Given the image "content/about/photo.png" of 40x30
      And the file "content/about/index.md":
        """
        +++
        title = "About"
        _hidden = true
        +++

        ![A photo](photo.png)
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Then the editor "Body" soon shows a placeholder naming "A photo" and "photo.png"

  # spec: admin-markdown-editor/Tables show as grids
  Rule: Tables show as grids

    Scenario: A table is a grid
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        First

        | a | b |
        |---|---|
        | 1 | 2 |
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" at line 1
      Then the editor "Body" shows a table with the header cells "a" and "b"
      And the editor "Body" shows a table row "1" and "2"
      And the editor "Body" does not show "|---|"

    Scenario: A cell shows its inline formatting
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        First

        | a | b |
        |---|---|
        | **1** | `2` |
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" at line 1
      Then the text "1" in the editor "Body" is bold
      And the text "2" in the editor "Body" is monospace

    Scenario: Column alignment is honoured
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        First

        | a | b |
        |:--|--:|
        | 1 | 2 |
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" at line 1
      Then the column 1 of the table in "Body" is aligned "left"
      And the column 2 of the table in "Body" is aligned "right"

    Scenario: A wide table scrolls sideways on its own
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        First

        | one very long heading number one | one very long heading number two | one very long heading number three | one very long heading number four | one very long heading number five | one very long heading number six |
        |---|---|---|---|---|---|
        | 1 | 2 | 3 | 4 | 5 | 6 |
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" at line 1
      Then the table in "Body" scrolls sideways

    Scenario: Clicking a cell edits the Markdown
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        First

        | a | b |
        |---|---|
        | 1 | 2 |
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" at line 1
      And I click the table cell "2" in "Body"
      And I type "0"
      Then the editor "Body" shows "|---|---|"
      And the input "Body" holds either "First\n\n| a | b |\n|---|---|\n| 1 | 20 |" or "First\n\n| a | b |\n|---|---|\n| 1 | 02 |"

    Scenario: Moving the cursor out shows the grid again
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        First

        | a | b |
        |---|---|
        | 1 | 2 |
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I click the table cell "2" in "Body"
      And I put the cursor in "Body" at line 1
      Then the editor "Body" shows a table with the header cells "a" and "b"
      And the editor "Body" does not show "|---|"

  # spec: admin-markdown-editor/Source mode shows raw Markdown
  Rule: Source mode shows raw Markdown

    Scenario: Source shows the marks
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        First

        Some **bold** text
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" at line 1
      And I click "Source"
      Then the editor "Body" shows "Some **bold** text"
      And the button "Source" is pressed
      And the editor "Body" is in source mode

    Scenario: Source mode applies to every Markdown editor on the page
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I click "Source"
      Then the editor "Body" is in source mode
      And the editor "Summary" is in source mode

    Scenario: Turning Source off returns to live mode
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I click "Source"
      And I click "Source"
      Then the editor "Body" is in live mode
      And the button "Source" is not pressed

    Scenario: The choice survives a reload
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I click "Source"
      And I reload the page
      Then the editor "Body" is in source mode
      And the button "Source" is pressed

    Scenario: The choice carries to another page
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I click "Source"
      And I open "/admin/edit?key=/" in the browser
      Then the editor "Body" is in source mode

    Scenario: Live mode works when browser storage is unavailable
      Given browser storage is unavailable
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Then the editor "Body" is in live mode

    Scenario: Switching modes keeps the text and the cursor
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "unsaved" into "Body"
      And I click "Source"
      And I click "Source"
      And I type " more"
      Then the input "Body" holds "unsaved more"

  # spec: admin-markdown-editor/The toolbar and existing shortcuts keep working
  Rule: The toolbar and existing shortcuts keep working

    Scenario: Bold from the toolbar in live mode
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "word" into "Body"
      And I select all the text of "Body"
      And I click "Bold"
      Then the input "Body" holds "**word**"
      And the editor "Body" is in live mode

    Scenario: A keyboard shortcut works in live mode
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "word" into "Body"
      And I select all the text of "Body"
      And I press "Control+B"
      Then the input "Body" holds "**word**"

    Scenario: Enter continues a list in live mode
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "- one" into "Body"
      And I press "Enter"
      And I type "two"
      Then the input "Body" holds:
        """
        - one
        - two
        """

    Scenario: The label focuses the editor in live mode
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "typed in" into "Body"
      Then the input "Body" holds "typed in"

    Scenario: Ctrl+S saves from live mode
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "typed in live mode" into "Body"
      And I press "Control+S"
      Then the browser is soon at "/admin/edit?key=/about&saved"
      And the file "content/about/index.md" contains "typed in live mode"

    Scenario: The link shortcut works in live mode
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "word" into "Body"
      And I select all the text of "Body"
      And I press "Control+Shift+K"
      Then the input "Body" holds "[word](url)"
      And the editor "Body" is in live mode

    Scenario: Escape then Tab leaves the editor in live mode
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "kept" into "Body"
      And I press "Escape"
      And I press "Tab"
      Then the focus is not in the editor "Body"
      And the input "Body" holds "kept"

    Scenario: The line and word count counts the Markdown as typed
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        - [ ] write
        - [x] publish
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Then the editor "Body" is in live mode
      And the page shows "2 lines · 7 words"

    Scenario: Find and replace opens in live mode
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" at line 1
      And I press "Control+F"
      Then the editor "Body" shows its search panel

  # spec: admin-markdown-editor/Live mode follows the theme and is usable by keyboard
  Rule: Live mode follows the theme and is usable by keyboard

    Scenario: Live mode is dark in the dark theme
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        ```rust
        fn main() {}
        ```

        | a | b |
        |---|---|
        | 1 | 2 |
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I click "Dark theme"
      Then the editor "Body" is dark
      And the code blocks and tables in the editor "Body" are dark

    Scenario: Arrow keys cross a formatted word
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        a **b** c
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" at line 1
      And I press "ArrowRight" until the cursor of "Body" is at the end of line 1
      Then the cursor of "Body" is at the end of line 1

    Scenario: Arrow keys go down into a table
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        First

        | a | b |
        |---|---|
        | 1 | 2 |
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" at line 1
      And I press "ArrowDown"
      And I press "ArrowDown"
      Then the editor "Body" shows "|---|---|"

    Scenario: Arrow keys go up into a table
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        | a | b |
        |---|---|
        | 1 | 2 |

        Last
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" at line 5
      And I press "ArrowUp"
      And I press "ArrowUp"
      Then the editor "Body" shows "|---|---|"

    Scenario: A to-do item is ticked from the keyboard
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        - [ ] write
        - [ ] publish
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" after "- [ ] wr"
      And I press "Control+Enter"
      Then the input "Body" holds:
        """
        - [x] write
        - [ ] publish
        """

    Scenario: Cmd+Enter ticks a to-do item too, and again unticks it
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        - [x] write
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" after "- [x] write"
      And I press "Meta+Enter"
      Then the input "Body" holds "- [ ] write"

    Scenario: Ticking from the keyboard leaves the cursor where it was
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        - [ ] write
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" after "- [ ] wr"
      And I press "Control+Enter"
      And I type "X"
      Then the input "Body" holds "- [x] wrXite"

    Scenario: Ticking from the keyboard is undone at once
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        - [ ] write
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" after "- [ ] wr"
      And I press "Control+Enter"
      And I press "Control+Z"
      Then the input "Body" holds "- [ ] write"

    Scenario: Ctrl+Enter off a to-do item ticks nothing
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        - [ ] write

        plain text
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" after "plain"
      And I press "Control+Enter"
      # Off a to-do item the key is the editor's own: a blank line below on
      # systems where Ctrl is CodeMirror's Mod, nothing on a Mac.
      Then the checkbox of "write" in "Body" is not ticked
      And the input "Body" holds either "- [ ] write\n\nplain text" or "- [ ] write\n\nplain text\n"

    Scenario: Selecting everything and deleting it leaves no marks behind
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        First

        Some **bold** and [a link](https://example.com/)

        ---

        ## Heading
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" at line 1
      And I select all the text of "Body"
      And I press "Backspace"
      Then the input "Body" holds ""

    Scenario: Typing at the end of a line ending in bold goes after the marks
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        First

        Some **bold**
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" at line 3
      And I press "End"
      And I type "x"
      Then the input "Body" holds:
        """
        First

        Some **bold**x
        """

    Scenario: Typing at the start of a line starting with bold goes before the marks
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        First

        **Bold** start
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" after "Bold** start"
      And I press "Home"
      And I type "x"
      Then the input "Body" holds:
        """
        First

        x**Bold** start
        """

    Scenario: The Source toggle works from the keyboard
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I focus the button "Source"
      And I press "Space"
      Then the editor "Body" is in source mode
      And the button "Source" is pressed

    Scenario: Typing into a body of 2000 lines shows soon
      Given the file "content/about/index.md" has a body of 2000 lines
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I put the cursor in "Body" at line 1
      And I type "typed at the top"
      Then the editor "Body" soon shows "typed at the top"

    # The next two time transactions dispatched straight to the editor's
    # view, so they measure what the editor does per keystroke or cursor
    # move (live decorations, copying the text to the textarea), not the
    # browser's input handling. Each is compared with the same transactions
    # in the first lines of the same document, measured in the same run, so
    # the cost per transaction must not grow with the length of the document
    # (the live preview decorates only the viewport) however fast the machine.
    Scenario: Moving the cursor in a long document is quick
      Given the file "content/about/index.md" has a body of 2000 lines
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Then the editor "Body" is in live mode
      And moving the cursor of "Body" down 200 lines one at a time costs no more than 5 times as much as in its first 250 lines

    Scenario: Typing in a long document is quick
      Given the file "content/about/index.md" has a body of 2000 lines
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Then the editor "Body" is in live mode
      And typing 100 characters at line 1 of "Body" one at a time costs no more than 20 times as much as in its first 20 lines
