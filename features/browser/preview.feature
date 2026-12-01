@browser
Feature: The live preview in a browser
  While a record is edited, the frame beside the form shows the page as it
  would be if saved now. Nothing is written until the form is saved. The
  endpoint the page asks is in the "The form previews the draft while it is
  typed" rule of `admin.feature`.

  Background:
    Given a new site
    And the file "flowblocks/quote.toml":
      """
      [fields.quote]
      type = "string"

      [fields.attribution]
      type = "string"
      """
    And the file "templates/blocks/quote.html":
      """
      <blockquote>{{ this.quote }}</blockquote>
      """
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"
      required = true

      [fields.body]
      type = "markdown"
      body = true

      [fields.content]
      type = "flow"
      """
    And the file "templates/page.html":
      """
      <body><h1>{{ this.title }}</h1>{{ this.body }}{{ this.content }}</body>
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

  Rule: The preview follows what is typed

    Scenario: Typing in a field updates the preview without saving
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Then the frame "preview" soon shows "About"
      When I type "About us" into "Title"
      Then the frame "preview" soon shows "About us"
      And the page has not reloaded
      And the file "content/about/index.md" contains 'title = "About"'

    Scenario: Typing in the code editor updates the preview
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "Written just now." into "Body"
      Then the frame "preview" soon shows "Written just now."
      And the file "content/about/index.md" does not contain "Written just now."

    Scenario: A flow block that is added and filled in shows in the preview
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I choose "Quote" in "Block type"
      And I click "Add block"
      Then the page soon shows "Attribution"
      When I type "Stay curious" into "Quote"
      Then the frame "preview" soon shows "Stay curious"
      And the file "content/about/index.md" does not contain "curious"

    Scenario: After a save the preview is the built page
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "About us" into "Title"
      Then the frame "preview" soon shows "About us"
      When I press "Control+S"
      Then the browser is soon at "/admin/edit?key=/about&saved"
      And the frame "preview" soon shows "About us"
      And the file "content/about/index.md" contains 'title = "About us"'

    Scenario: The preview stays scrolled where it was
      Given the file "templates/page.html":
        """
        <body><div style="height: 3000px">Top</div><h1>{{ this.title }}</h1></body>
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I click "Split view"
      Then the frame "preview" soon shows "About"
      When I scroll the frame "preview" down by 400 pixels
      And I type "About us" into "Title"
      Then the frame "preview" soon shows "About us"
      And the frame "preview" is scrolled down by 400 pixels

  Rule: Refused input keeps the last good preview

    Scenario: A badge names the problem while the input is refused
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I click "Split view"
      And I type "About us" into "Title"
      Then the frame "preview" soon shows "About us"
      When I select all the text of "Title"
      And I press "Backspace"
      Then the page soon shows "required field `title` is missing"
      And the frame "preview" shows "About us"
      When I type "Team" into "Title"
      Then the frame "preview" soon shows "Team"
      And the page soon stops showing "required field `title` is missing"

  Rule: The view is split, the editor alone or the preview alone

    Scenario: The split view shows the form and the preview side by side
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I click "Split view"
      Then the page shows "Page settings"
      And the frame "preview" is visible

    Scenario: The editor alone hides the preview
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I click "Editor only"
      Then the page shows "Page settings"
      And the frame "preview" is not visible

    Scenario: The preview alone hides the form and still follows it
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "About us" into "Title"
      And I click "Preview only"
      Then the page does not show "Page settings"
      And the frame "preview" is visible
      And the frame "preview" soon shows "About us"

    Scenario: The chosen view is remembered
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I click "Editor only"
      And I open "/admin/edit?key=/" in the browser
      Then the page shows "Page settings"
      And the frame "preview" is not visible
      When I click "Split view"
      Then the frame "preview" is visible

    Scenario: A narrow screen switches between the editor and the preview
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And the browser window is made 700 pixels wide
      Then the page shows "Page settings"
      And the frame "preview" is not visible
      When I click "Preview only"
      Then the page does not show "Page settings"
      And the frame "preview" is visible
      When I click "Editor only"
      Then the page shows "Page settings"
      And the frame "preview" is not visible
