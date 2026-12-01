@browser
Feature: The slash menu and typing shortcuts in the Markdown editor
  Typing "/" on an empty line of a Markdown field opens a menu of blocks to
  insert. Typing more narrows it, the arrow keys and Enter choose, and Escape
  closes it. An empty editor hints at the menu, and a few typed patterns
  turn into Markdown as you go. How the editor shows the Markdown once it is
  there is in `editor.feature`.

  # New steps (defined in crates/motabhai/tests/bdd/steps/browser_slash.rs; the cursor step is in browser_editor.rs):
  #   the slash menu is open
  #   no slash menu is open
  #   the slash menu shows {string}
  #   the slash menu does not show {string}
  #   I choose {string} in the slash menu
  #   the slash menu highlights {string}
  #   the slash menu is a listbox
  #   the slash menu announces {string} as the highlighted option
  #   the selected text of {string} is {string}
  #   the editor {string} shows the hint {string}
  #   the editor {string} shows no hint
  #   I put the cursor in {string} after {string}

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
      default = "Write a summary"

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
    And the file "content/empty/index.md":
      """
      +++
      title = "Empty"
      +++
      """
    And the file "content/about/index.md":
      """
      +++
      title = "About"
      +++

      Hello, *world*.
      """
    And the file "content/fenced/index.md":
      """
      +++
      title = "Fenced"
      +++

      ```rust
      ```
      """

  # spec: admin-markdown-editor/Slash menu inserts blocks
  Rule: Slash menu inserts blocks

    Scenario Outline: Choosing an item inserts its Markdown
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "/" into "Body"
      Then the slash menu is open
      When I choose "<item>" in the slash menu
      Then no slash menu is open
      When I type "x"
      Then the input "Body" holds "<markdown>"

      # The "x" is typed where the cursor lands. It also keeps the trailing
      # space of "# " and the like, which a table cell would trim.
      Examples:
        | item          | markdown                                              |
        | Text          | x                                                     |
        | Heading 1     | # x                                                   |
        | Heading 2     | ## x                                                  |
        | Heading 3     | ### x                                                 |
        | Bulleted list | - x                                                   |
        | Numbered list | 1. x                                                  |
        | To-do list    | - [ ] x                                               |
        | Quote         | > x                                                   |
        | Code block    | ```\nx\n```                                           |
        | Divider       | ---\nx                                                |
        | Table         | \| x \| Column 2 \|\n\| --- \| --- \|\n\|  \|  \| |
        | Image         | ![description](x)                                     |

    Scenario: The code block leaves the cursor on the middle line
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "/" into "Body"
      And I choose "Code block" in the slash menu
      And I type "x"
      Then the input "Body" holds:
      """
      ```
      x
      ```
      """

    Scenario: The table selects its first heading
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "/" into "Body"
      And I choose "Table" in the slash menu
      Then the selected text of "Body" is "Column 1"

    Scenario: The image selects its address
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "/" into "Body"
      And I choose "Image" in the slash menu
      Then the selected text of "Body" is "address"

    Scenario: Typing after a heading carries on from the cursor
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "/" into "Body"
      And I choose "Heading 2" in the slash menu
      And I type "Title"
      Then the input "Body" holds "## Title"

    Scenario Outline: The menu opens after a list or quote mark
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "<typed>" into "Body"
      Then the slash menu is open
      When I choose "Heading 2" in the slash menu
      And I type "x"
      Then the input "Body" holds "<result>"

      Examples:
        | typed   | result         |
        | - /     | - ## x         |
        | - [ ] / | - [ ] ## x     |
        | > /     | > ## x         |
        | 1. /    | 1. ## x        |

    Scenario: The menu opens after indentation
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "  /" into "Body"
      Then the slash menu is open
      When I choose "Heading 2" in the slash menu
      And I type "x"
      Then the input "Body" holds "  ## x"

    Scenario Outline: The menu works in source mode
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I click "Source"
      And I type "/" into "Body"
      Then the slash menu is open
      When I choose "<item>" in the slash menu
      And I type "x"
      Then the input "Body" holds "<markdown>"

      Examples:
        | item       | markdown      |
        | Heading 1  | # x           |
        | To-do list | - [ ] x       |
        | Code block | ```\nx\n```   |

    Scenario: The menu opens on a new line below text
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "First line" into "Body"
      And I press "Enter"
      And I type "/"
      Then the slash menu is open
      When I choose "Quote" in the slash menu
      And I type "x"
      Then the input "Body" holds:
      """
      First line
      > x
      """

    Scenario: The menu works in a second Markdown field
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I click "Properties 1"
      And I type "/" into "Summary"
      Then the slash menu is open
      When I choose "Heading 1" in the slash menu
      And I type "x"
      Then the input "Summary" holds "# x"
      And the input "Body" holds ""

    Scenario: The menu works in a flow block's Markdown field
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I choose "Text" in "Block type"
      And I click "Add block"
      And I type "/" into "Text"
      Then the slash menu is open
      When I choose "Bulleted list" in the slash menu
      And I type "x"
      Then the input "Text" holds "- x"

    Scenario: A slash in the middle of a sentence opens nothing
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "either/or" into "Body"
      Then no slash menu is open
      And the input "Body" holds "either/or"

    Scenario: A slash after text on the line opens nothing
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "- item /" into "Body"
      Then no slash menu is open
      And the input "Body" holds "- item /"

    Scenario: A slash inside a code block opens nothing
      When the server is started in the site
      And I open "/admin/edit?key=/fenced" in the browser
      And I put the cursor in "Body" after "```rust"
      And I press "Enter"
      And I type "/"
      Then no slash menu is open
      And the input "Body" holds:
      """
      ```rust
      /
      ```
      """

  # spec: admin-markdown-editor/Slash menu filtering and keyboard use
  Rule: Slash menu filtering and keyboard use

    Scenario: Typing filters the menu
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "/head" into "Body"
      Then the slash menu shows "Heading 1"
      And the slash menu shows "Heading 2"
      And the slash menu shows "Heading 3"
      And the slash menu does not show "Quote"

    Scenario: Typing more narrows the menu further
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "/quo" into "Body"
      Then the slash menu shows "Quote"
      And the slash menu does not show "Heading 1"
      And the slash menu does not show "Table"

    Scenario Outline: The filter ignores case
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "<typed>" into "Body"
      Then the slash menu shows "<item>"
      And the slash menu does not show "Quote"

      Examples:
        | typed | item      |
        | /HEAD | Heading 1 |
        | /HeAd | Heading 2 |
        | /H1   | Heading 1 |

    Scenario Outline: An alias finds an item
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "<typed>" into "Body"
      Then the slash menu is open
      When I press "Enter"
      Then no slash menu is open
      When I type "x"
      Then the input "Body" holds "<markdown>"

      Examples:
        | typed | markdown                |
        | /h1   | # x                     |
        | /h2   | ## x                    |
        | /h3   | ### x                   |
        | /ul   | - x                     |
        | /ol   | 1. x                    |
        | /todo | - [ ] x                 |
        | /hr   | ---\nx                  |
        | /code | ```\nx\n```              |
        | /img  | ![description](x)       |

    Scenario: Enter chooses the first match
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "/head" into "Body"
      Then the slash menu is open
      When I press "Enter"
      And I type "x"
      Then the input "Body" holds "# x"

    Scenario: Tab chooses the highlighted item
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "/head" into "Body"
      Then the slash menu is open
      When I press "ArrowDown"
      And I press "Tab"
      Then no slash menu is open
      When I type "x"
      Then the input "Body" holds "## x"

    Scenario: A click chooses an item
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "/" into "Body"
      And I choose "Quote" in the slash menu
      And I type "x"
      Then the input "Body" holds "> x"

    Scenario: The first item starts highlighted
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "/" into "Body"
      Then the slash menu highlights "Text"

    Scenario: The arrow keys move the highlight
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "/" into "Body"
      Then the slash menu is open
      When I press "ArrowDown"
      Then the slash menu highlights "Heading 1"
      When I press "ArrowDown"
      Then the slash menu highlights "Heading 2"
      When I press "ArrowUp"
      Then the slash menu highlights "Heading 1"

    Scenario: Enter chooses the highlighted item after arrowing
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "/" into "Body"
      Then the slash menu is open
      When I press "ArrowDown"
      And I press "ArrowDown"
      And I press "Enter"
      And I type "x"
      Then the input "Body" holds "## x"

    Scenario: Escape keeps the text
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "/he" into "Body"
      And I press "Escape"
      Then no slash menu is open
      And the input "Body" holds "/he"

    Scenario: Nothing matches
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "/zzz" into "Body"
      Then no slash menu is open
      And the input "Body" holds "/zzz"

    Scenario: Enter after a failed match is an ordinary Enter
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "/zzz" into "Body"
      And I press "Enter"
      And I type "next"
      Then the input "Body" holds:
      """
      /zzz
      next
      """

    Scenario: The menu is a listbox that announces the highlighted option
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "/" into "Body"
      Then the slash menu is a listbox
      And the slash menu announces "Text" as the highlighted option
      When I press "ArrowDown"
      Then the slash menu announces "Heading 1" as the highlighted option

  # spec: admin-markdown-editor/Empty editor hint
  Rule: Empty editor hint

    Scenario: The hint shows on an empty body
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      Then the editor "Body" shows the hint "Type '/' for commands"
      And the input "Body" holds ""

    Scenario: The hint goes when typing starts
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "a" into "Body"
      Then the editor "Body" shows no hint

    Scenario: The hint comes back when the text is deleted
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "a" into "Body"
      And I press "Backspace"
      Then the editor "Body" shows the hint "Type '/' for commands"

    Scenario: A body with text shows no hint
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Then the editor "Body" shows no hint

    Scenario: A model's placeholder wins over the hint
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      Then the editor "Summary" shows the hint "Write a summary"
      And the editor "Body" shows the hint "Type '/' for commands"

    Scenario: A flow block's empty Markdown field shows the hint
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I choose "Text" in "Block type"
      And I click "Add block"
      Then the editor "Text" shows the hint "Type '/' for commands"

    Scenario: The hint is not saved
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "Renamed" into "Title"
      And I press "Control+S"
      Then the browser is soon at "/admin/edit?key=/empty&saved"
      And the file "content/empty/index.md" contains 'title = "Renamed"'
      And the file "content/empty/index.md" does not contain "commands"

  # spec: admin-markdown-editor/Typing shortcuts
  Rule: Typing shortcuts

    Scenario: Brackets become a to-do item
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "[] milk" into "Body"
      Then the input "Body" holds "- [ ] milk"

    Scenario: Brackets become a to-do item after indentation
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "  [] milk" into "Body"
      Then the input "Body" holds "  - [ ] milk"

    Scenario: Brackets become a to-do item in source mode
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I click "Source"
      And I type "[] milk" into "Body"
      Then the input "Body" holds "- [ ] milk"

    Scenario: Brackets in the middle of a line stay
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "a [] b" into "Body"
      Then the input "Body" holds "a [] b"

    Scenario: Brackets inside a code block stay
      When the server is started in the site
      And I open "/admin/edit?key=/fenced" in the browser
      And I put the cursor in "Body" after "```rust"
      And I press "Enter"
      And I type "[] x"
      Then the input "Body" holds:
        """
        ```rust
        [] x
        ```
        """

    Scenario: A code fence closes itself
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "```rust" into "Body"
      And I press "Enter"
      And I type "x"
      Then the input "Body" holds:
        """
        ```rust
        x
        ```
        """

    Scenario: A fence without a language closes itself
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "```" into "Body"
      And I press "Enter"
      And I type "x"
      Then the input "Body" holds:
        """
        ```
        x
        ```
        """

    Scenario: A fence that is already closed is not closed again
      When the server is started in the site
      And I open "/admin/edit?key=/fenced" in the browser
      And I put the cursor in "Body" after "```rust"
      And I press "Enter"
      And I type "x"
      Then the input "Body" holds:
        """
        ```rust
        x
        ```
        """

    Scenario: Undo gives back what was typed
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "[] " into "Body"
      Then the input "Body" holds "- [ ] "
      When I press "Control+Z"
      Then the input "Body" holds "[] "

    Scenario: Undo gives back the fence line without its closing fence
      When the server is started in the site
      And I open "/admin/edit?key=/empty" in the browser
      And I type "```rust" into "Body"
      And I press "Enter"
      Then the input "Body" holds:
        """
        ```rust

        ```
        """
      When I press "Control+Z"
      Then the input "Body" holds "```rust"
