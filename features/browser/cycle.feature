@browser
Feature: The whole admin cycle in a browser
  One scenario that uses the admin the way a person does, from the first
  keystroke to the last click: create a page from the palette, write its
  body, watch the preview follow, upload an image, save, move the page by
  dragging, deploy to a local target and delete the page. Each step has its
  own scenarios in the other features of this folder; this one checks that
  they work one after another.

  Background:
    Given a new site
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"
      required = true

      [fields.body]
      type = "markdown"
      body = true
      """
    And the file "templates/page.html":
      """
      <body><h1>{{ this.title }}</h1>{{ this.body }}</body>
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
      title = "Blog"
      +++
      """
    And the image "photo.png" of 40x30
    And the directory "server/www"
    And the file "motabhai.toml":
      """
      [project]
      name = "Site"

      [deploy.server]
      type = "rsync"
      target = "server/www"
      """

  Scenario: A page is made, written, illustrated, moved, deployed and deleted
    When the server is started in the site
    And I open "/admin/" in the browser
    And I press "Control+K"
    And I type "new page"
    Then the palette soon shows results for "new page"
    When I press "Enter"
    Then the browser is soon at "/admin/new"
    When I click "Continue"
    Then the page soon shows "New page under"
    When I type "Notes" into "Title"
    And I click "Create"
    Then the browser is soon at "/admin/edit?key=/notes"
    And the file "content/notes/index.md" contains 'title = "Notes"'
    When I click "Attachments"
    And I choose the file "photo.png" in "Files to upload"
    And I click "Upload"
    Then the page soon shows "PNG · 297 B · 40 × 30"
    And the file "content/notes/photo.png" exists
    When I type "Written while watching. ![A photo](photo.png)" into "Body"
    Then the frame "preview" soon shows "Written while watching."
    And the file "content/notes/index.md" does not contain "Written while watching."
    When I press "Control+S"
    Then the browser is soon at "/admin/edit?key=/notes&saved"
    And the file "content/notes/index.md" contains "![A photo](photo.png)"
    When I open "/admin/pages" in the browser
    And I drag "Notes" onto "Blog"
    Then the page soon shows 'Move "Notes" under "Blog"? Its URL changes from /notes/ to /blog/notes/.'
    When I click "Move"
    Then the page soon shows "Moved Notes under Blog."
    And the file "content/blog/notes/photo.png" exists
    And there is no file "content/notes"
    When I open "/admin/" in the browser
    And I click "Deploy to server"
    And I click "Deploy"
    Then the browser is soon at "/admin/deploy"
    And the page soon shows "Deployed to server."
    And the file "server/www/blog/notes/index.html" contains "Written while watching."
    And the file "server/www/blog/notes/photo.png" exists
    When I open "/admin/pages" in the browser
    And I click "Select Notes"
    And I click "Delete"
    Then the page soon shows "Delete 1 page"
    When I click "Delete"
    Then the page soon shows "Deleted 1 page."
    And there is no file "content/blog/notes"

  Scenario: A post is written with the new editor
    Given the file "content/trip/index.md":
      """
      +++
      title = "Trip"
      +++

      Packing list.
      """
    When the server is started in the site
    And I open "/admin/edit?key=/trip" in the browser
    Then the input "Title" holds "Trip"
    And the page has 1 level-one heading
    And the frame "preview" is not visible
    When I click "Split view"
    Then the frame "preview" is visible
    When I put the cursor in "Body" at line 1
    And I press "End"
    And I press "Enter"
    And I type "/"
    Then the slash menu is open
    When I choose "Heading 2" in the slash menu
    And I type "Luggage"
    And I press "Enter"
    And I type "/"
    And I choose "To-do list" in the slash menu
    And I type "Passport"
    Then the editor "Body" shows a heading "Luggage" of level 2
    And the editor "Body" does not show "##"
    And the input "Body" holds:
      """
      Packing list.
      ## Luggage
      - [ ] Passport
      """
    When I click the checkbox of "Passport" in "Body"
    Then the input "Body" holds:
      """
      Packing list.
      ## Luggage
      - [x] Passport
      """
    And the page is marked unsaved
    And the frame "preview" soon shows "Passport"
    When a draft of "/trip" is soon kept
    And I open "/admin/pages" in the browser
    And I open "/admin/edit?key=/trip" in the browser
    Then the draft banner is shown
    And the editor "Body" soon shows "Packing list."
    And the editor "Body" does not show "Passport"
    When I click "Restore"
    Then the editor "Body" soon shows "Passport"
    And the input "Body" holds:
      """
      Packing list.
      ## Luggage
      - [x] Passport
      """
    And the page is marked unsaved
    When I press "Control+S"
    Then the browser is soon at "/admin/edit?key=/trip&saved"
    And the file "content/trip/index.md" contains "## Luggage"
    And the file "content/trip/index.md" contains "- [x] Passport"
    And no draft banner is shown
    And the frame "preview" soon shows "Luggage"
    And the frame "preview" soon shows "Passport"
