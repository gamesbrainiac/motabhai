@browser
Feature: The media library in a browser
  The library filters as a form is submitted, and a button copies the
  Markdown that links to a file. What the library lists, filters and sorts
  is in the "media library" rule of `admin.feature`.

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
      <body><h1>{{ this.title }}</h1></body>
      """
    And the file "content/index.md":
      """
      +++
      title = "Home"
      +++
      """
    And the image "content/team.png" of 40x30
    And the file "content/guide.pdf":
      """
      not really a pdf
      """
    And the file "content/notes.txt":
      """
      notes
      """

  Scenario: Typing a name and filtering narrows the library
    When the server is started in the site
    And I open "/admin/media" in the browser
    Then the page shows "team.png"
    And the page shows "guide.pdf"
    When I type "guide" into "Filter by name"
    And I click "Filter"
    Then the page soon shows "guide.pdf"
    And the page soon stops showing "team.png"

  Scenario: Choosing a kind filters at once
    When the server is started in the site
    And I open "/admin/media" in the browser
    And I choose "Images" in "Kind"
    Then the page soon shows "team.png"
    And the page soon stops showing "guide.pdf"

  Scenario: Copying a link says what was copied
    When the server is started in the site
    And I open "/admin/media" in the browser
    And I click "Copy Markdown for team.png"
    Then the page soon shows "Copied ![team.png](team.png)"

  Scenario: Copying a file that is not an image copies a plain link
    When the server is started in the site
    And I open "/admin/media" in the browser
    And I click "Copy Markdown for guide.pdf"
    Then the page soon shows "Copied [guide.pdf](guide.pdf)"

  Scenario: Deleting asks first and names the page that uses the file
    Given the file "templates/page.html":
      """
      <body>{% for a in this.attachments %}{{ a.width }}{% endfor %}</body>
      """
    When the server is started in the site
    And I open "/admin/media" in the browser
    And I click "Delete team.png"
    Then the page shows "It is used by Home."
    When I click "Delete"
    Then the browser is soon at "/admin/media"
    And the page soon stops showing "team.png"
    And there is no file "content/team.png"
