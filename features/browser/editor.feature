@browser
Feature: The code editor in a browser
  Markdown and HTML fields are edited in CodeMirror. The textarea stays the
  form's value, so these scenarios check what a person types, what the
  toolbar and shortcuts do to it, and that saving writes exactly the text
  in the editor. The markup of the fields over plain HTTP is in the "Edit
  forms" rule of `admin.feature`.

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

      [fields.snippet]
      type = "html"

      [fields.notes]
      type = "text"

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

  Rule: Typing and saving

    Scenario: The editor shows the text the file holds
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Then the editor "Body" soon shows "Hello, world."
      And the input "Body" holds "Hello, *world*."

    Scenario: Saving writes exactly what was typed
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "Some **bold** words & <b>tags</b>" into "Body"
      And I press "Control+S"
      Then the browser is soon at "/admin/edit?key=/about&saved"
      And the file "content/about/index.md" contains "Some **bold** words & <b>tags</b>"
      And the file "content/about/index.md" does not contain "Hello"

    Scenario: The label focuses the editor
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "typed in" into "Body"
      Then the input "Body" holds "typed in"

    Scenario: An HTML field is an editor too
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I click "Properties 2"
      And I type "<p>Hi</p>" into "Snippet"
      And I press "Control+S"
      Then the browser is soon at "/admin/edit?key=/about&saved"
      And the file "content/about/index.md" contains "<p>Hi</p>"

    Scenario: A plain text field stays a textarea
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Then the page has no editor "Notes"

  Rule: The toolbar and shortcuts

    Scenario Outline: Each toolbar button changes the selected text
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "word" into "Body"
      And I select all the text of "Body"
      And I click "<button>"
      Then the input "Body" holds "<result>"

      Examples:
        | button        | result      |
        | Bold          | **word**    |
        | Italic        | *word*      |
        | Heading       | # word      |
        | Quote         | > word      |
        | Inline code   | `word`      |
        | Bulleted list | - word      |
        | Numbered list | 1. word     |
        | Link          | [word](url) |

    Scenario: A toolbar button toggles what it set
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "word" into "Body"
      And I select all the text of "Body"
      And I click "Bold"
      And I click "Bold"
      Then the input "Body" holds "word"

    Scenario: The code block and rule buttons add their own lines
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "word" into "Body"
      And I select all the text of "Body"
      And I click "Code block"
      And I click "Horizontal rule"
      And I press "Control+S"
      Then the browser is soon at "/admin/edit?key=/about&saved"
      And the file "content/about/index.md" contains "```"
      And the file "content/about/index.md" contains "---"

    Scenario: Keyboard shortcuts do the same
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "word" into "Body"
      And I select all the text of "Body"
      And I press "Control+B"
      Then the input "Body" holds "**word**"
      When I press "Control+B"
      And I press "Control+I"
      Then the input "Body" holds "*word*"

    Scenario: Enter continues a list
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "- one" into "Body"
      And I press "Enter"
      And I type "two"
      And I press "Control+S"
      Then the browser is soon at "/admin/edit?key=/about&saved"
      And the file "content/about/index.md" contains "- two"

    Scenario: The toolbar is only on Markdown fields
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Then the editor "Body" has a toolbar
      And the editor "Snippet" has no toolbar

  Rule: Editors survive htmx swaps

    Scenario: A flow block's Markdown field is an editor, and adding a block keeps the others' text
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "kept text" into "Body"
      And I choose "Text" in "Block type"
      And I click "Add block"
      Then the page soon shows "Text"
      And the page has not reloaded
      And the input "Body" holds "kept text"
      And the page has an editor "Text"

    Scenario: Ctrl+S saves from inside a block's editor
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I choose "Text" in "Block type"
      And I click "Add block"
      And I type "in a block" into "Text"
      And I press "Control+S"
      Then the browser is soon at "/admin/edit?key=/about&saved"
      And the file "content/about/index.md" contains "in a block"

  Rule: Looks

    Scenario: The editor follows the dark theme
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I click "Dark theme"
      Then the editor "Body" is dark
