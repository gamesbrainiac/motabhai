@browser
Feature: The admin in a browser
  What the admin's scripts and htmx do, checked in a headless Chromium (see
  `features/README.md` for finding one). The same pages over plain HTTP are
  in `admin.feature`.

  Background:
    Given a new site
    And the file "flowblocks/quote.toml":
      """
      [fields.quote]
      type = "string"

      [fields.attribution]
      type = "string"
      """
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"
      required = true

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
      """

  Scenario: Ctrl+S saves the form
    When the server is started in the site
    And I open "/admin/edit?key=/about" in the browser
    And I type "About us" into "Title"
    And I press "Control+S"
    Then the browser is soon at "/admin/edit?key=/about&saved"
    And the page shows "Saved."
    And the file "content/about/index.md" contains 'title = "About us"'

  Scenario: A flow block button changes the form in place
    When the server is started in the site
    And I open "/admin/edit?key=/about" in the browser
    And I type "About us" into "Title"
    And I choose "Quote" in "Block type"
    Then the page does not show "Attribution"
    When I click "Add block"
    Then the page soon shows "Attribution"
    And the page has not reloaded
    And the input "Title" holds "About us"
    And the file "content/about/index.md" contains 'title = "About"'
