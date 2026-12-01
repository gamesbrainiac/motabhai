@browser
Feature: The writing layout in a browser
  A post, a record with a string `title` and a Markdown body, is edited as a
  document: the title as a heading, the other fields in a Properties panel
  and the body as the page. What the server sends for it is in the
  "Which records get the writing layout", "The title is edited as a heading",
  "Other fields live in a Properties panel" and "The body is the page" rules
  of `admin.feature`.

  # New steps (defined in crates/motabhai/tests/bdd/steps/browser_layout.rs):
  #   the focus is in the editor {string}
  #       The code editor labelled {string} holds the keyboard focus.
  #   the focus is in the input {string}
  #       The input labelled {string} holds the keyboard focus.
  #   the editor {string} has no scrollbar of its own
  #       The editor's scroller is as tall as its content (no inner scrolling).
  #   the page scrolls
  #       The document is taller than the window and can be scrolled.
  #   the page does not scroll sideways
  #       The document is not wider than the window.
  #   I scroll the page down by {int} pixels
  #       Scrolls the document, as the mouse wheel would.
  #   the toolbar of {string} is in view
  #       The toolbar of the editor labelled {string} is inside the window.
  #   the button {string} is pressed
  #       The button with this accessible name has aria-pressed="true".
  #   {string} is as wide as the page
  #       The field labelled {string} (input, editor or panel summary's
  #       panel) fills the page's width, within its padding, and is not cut off.
  #   the page has {int} level-one heading(s)
  #       Counts h1 elements and elements with role="heading" aria-level="1".
  #   the focus is soon on {string}
  #       The element with this accessible name (input, summary or editor)
  #       holds the keyboard focus. Used for the Tab order.
  #   the focus is in the text of the editor {string}
  #       The text area of the editor (its .cm-content) holds the focus, not
  #       one of its toolbar buttons.
  #   I press {string} up to {int} times until the focus is in the text of the editor {string}
  #       Presses the key, up to that many times, until the text of the editor
  #       holds the focus; fails if it never does.
  #   the browser stays at {string}
  #       The page's path and query remain as given for 600 ms.
  #   the page's level-one heading is {string}
  #       The one visible level-one heading's text equals the argument.
  #   {string} is no wider than {string}
  #       The first element ("Attachments" is the panel; otherwise an editor
  #       or field by label) is no wider than the second, within a pixel.
  #   I type {int} lines into {string}
  #       Types that many short lines (each followed by Enter) into the
  #       editor labelled {string}.

  Background:
    Given a new site
    And the file "flowblocks/quote.toml":
      """
      [fields.quote]
      type = "string"
      """
    And the file "models/post.toml":
      """
      [fields.title]
      type = "string"
      required = true

      [fields.date]
      type = "date"

      [fields.tags]
      type = "strings"

      [fields.body]
      type = "markdown"
      body = true

      [fields.content]
      type = "flow"
      """
    And the file "models/note.toml":
      """
      [fields.title]
      type = "string"
      required = true

      [fields.summary]
      type = "text"
      """
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"

      [children]
      model = "post"
      """
    And the file "templates/page.html":
      """
      <body><h1>{{ this.title }}</h1></body>
      """
    And the file "templates/post.html":
      """
      <body><h1>{{ this.title }}</h1>{{ this.body }}</body>
      """
    And the file "templates/note.html":
      """
      <body><h1>{{ this.title }}</h1></body>
      """
    And the file "content/index.md":
      """
      +++
      title = "Home"
      +++
      """
    And the file "content/trip/index.md":
      """
      +++
      title = "Trip"
      date = 2026-01-02
      tags = ["travel"]
      +++

      Packing list.
      """
    And the file "content/memo/index.md":
      """
      +++
      _model = "note"
      title = "Memo"
      summary = "Short"
      +++
      """

  # spec: admin-writing-layout/The title is edited as a heading
  Rule: The title is edited as a heading

    Scenario: Enter in the title goes to the body without saving
      When the server is started in the site
      And I open "/admin/edit?key=/trip" in the browser
      And I select all the text of "Title"
      And I type "Trip to Lisbon" into "Title"
      And I press "Enter"
      Then the focus is in the editor "Body"
      And the browser stays at "/admin/edit?key=/trip"
      And the file "content/trip/index.md" contains 'title = "Trip"'
      And the file "content/trip/index.md" does not contain "Lisbon"

  # spec: admin-writing-layout/The body is the page
  Rule: The body is the page

    Scenario: A long body grows the page
      When the server is started in the site
      And I open "/admin/edit?key=/trip" in the browser
      And I click "Editor only"
      And I type 200 lines into "Body"
      Then the editor "Body" has no scrollbar of its own
      And the page scrolls

    Scenario: The toolbar stays in view while the page scrolls
      When the server is started in the site
      And I open "/admin/edit?key=/trip" in the browser
      And I click "Editor only"
      And I type 200 lines into "Body"
      And I scroll the page down by 1000 pixels
      Then the toolbar of "Body" is in view

    Scenario: At a wide window Attachments is no wider than the body
      When the server is started in the site
      And I open "/admin/edit?key=/trip" in the browser
      And the browser window is made 1400 pixels wide
      Then "Attachments" is no wider than "Body"

  # spec: admin-writing-layout/The view defaults to Editor on the writing layout
  Rule: The view defaults to Editor on the writing layout

    Scenario: A post opens without the preview
      When the server is started in the site
      And I open "/admin/edit?key=/trip" in the browser
      Then the frame "preview" is not visible
      And the button "Editor only" is pressed

    Scenario: A form-layout page still opens split
      When the server is started in the site
      And I open "/admin/edit?key=/memo" in the browser
      Then the frame "preview" is visible
      And the button "Split view" is pressed

    Scenario: Choosing Split is remembered
      When the server is started in the site
      And I open "/admin/edit?key=/trip" in the browser
      And I click "Split view"
      And I reload the page
      Then the frame "preview" is visible
      And the button "Split view" is pressed

    Scenario: A view chosen on a post applies to a form-layout page too
      When the server is started in the site
      And I open "/admin/edit?key=/trip" in the browser
      And I click "Preview only"
      And I open "/admin/edit?key=/memo" in the browser
      Then the frame "preview" is visible
      And the page does not show "Summary"

  # spec: admin-writing-layout/The writing layout works on narrow screens and for assistive technology
  Rule: The writing layout works on narrow screens and for assistive technology

    Scenario: A narrow window shows one column
      When the server is started in the site
      And I open "/admin/edit?key=/trip" in the browser
      And the browser window is made 500 pixels wide
      Then "Title" is as wide as the page
      And "Properties" is as wide as the page
      And "Body" is as wide as the page
      And the page does not scroll sideways

    Scenario: Tab goes from the title to Properties to the body
      When the server is started in the site
      And I open "/admin/edit?key=/trip" in the browser
      And I select all the text of "Title"
      Then the focus is in the input "Title"
      When I press "Tab"
      Then the focus is soon on "Properties"
      When I press "Tab"
      Then the focus is soon on "Bold"
      When I press "Tab" up to 30 times until the focus is in the text of the editor "Body"
      Then the focus is in the text of the editor "Body"

    Scenario: The page has one level-one heading
      When the server is started in the site
      And I open "/admin/edit?key=/trip" in the browser
      Then the page has 1 level-one heading
      And the page's level-one heading is "Trip"
