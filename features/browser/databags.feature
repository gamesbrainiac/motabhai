@browser
Feature: The databag editor in a browser
  A databag opens in a TOML editor, and a text the server refuses comes back
  with its error marked on its line. What is saved, refused, created and
  deleted is in the "databags" rule of `admin.feature`.

  Background:
    Given a new site
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"
      required = true
      """
    And the file "templates/page.html":
      """
      <body><h1>{{ this.title }}</h1><nav>{{ bag("menu.title") }}</nav></body>
      """
    And the file "content/index.md":
      """
      +++
      title = "Home"
      +++
      """
    And the file "databags/menu.toml":
      """
      title = "Main"
      """

  Scenario: The databag opens in an editor that holds its text
    When the server is started in the site
    And I open "/admin/databags/edit?name=menu" in the browser
    Then the page has an editor "TOML"
    And the editor "TOML" soon shows 'title = "Main"'
    And the editor "TOML" has no toolbar

  Scenario: Typing and saving changes the file and the site
    When the server is started in the site
    And I open "/admin/databags/edit?name=menu" in the browser
    And I select all the text of "TOML"
    And I type 'title = "Changed"'
    And I click "Save"
    Then the page soon shows "Saved."
    And the file "databags/menu.toml" contains 'title = "Changed"'

  Scenario: A refused save marks the line with the error in the editor
    When the server is started in the site
    And I open "/admin/databags/edit?name=menu" in the browser
    And I select all the text of "TOML"
    And I type "title = 1 2"
    And I click "Save"
    Then the page soon shows "Nothing was saved."
    And the page shows "Line 1, column"
    And the editor "TOML" soon shows "title = 1 2"
    And the editor "TOML" soon marks line 1 as the error
    And the file "databags/menu.toml" contains 'title = "Main"'

  Scenario: Deleting from the editor asks first
    When the server is started in the site
    And I open "/admin/databags/edit?name=menu" in the browser
    And I click "Delete"
    Then the page shows "Delete the databag menu?"
    And the page shows "templates/page.html"
    When I click "Delete"
    Then the browser is soon at "/admin/databags?deleted=menu"
    And there is no file "databags/menu.toml"
