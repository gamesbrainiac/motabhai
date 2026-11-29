@browser
Feature: The admin's shell in a browser
  The sidebar tree, its filter, the theme toggle, toasts, dialogs and the
  drawer on narrow screens, as a person uses them. What the server answers
  is in the "shell" rule of `admin.feature`.

  Background:
    Given a new site
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"
      required = true

      [fields.content]
      type = "flow"
      """
    And the file "flowblocks/quote.toml":
      """
      [fields.quote]
      type = "string"
      """
    And the file "models/blog.toml":
      """
      [children]
      model = "post"

      [fields.title]
      type = "string"
      """
    And the file "models/post.toml":
      """
      [children]
      enabled = false

      [fields.title]
      type = "string"
      """
    And the file "templates/page.html":
      """
      <body><h1>{{ this.title }}</h1></body>
      """
    And the file "templates/blog.html":
      """
      <body><h1>{{ this.title }}</h1></body>
      """
    And the file "templates/post.html":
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
    And the file "content/blog/index.md":
      """
      +++
      _model = "blog"
      title = "Blog"
      +++
      """
    And the file "content/blog/first-post/index.md":
      """
      +++
      title = "First post"
      +++
      """

  Rule: The sidebar tree

    Scenario: Opening a branch fetches its pages, and the tree remembers it
      When the server is started in the site
      And I open "/admin/themes" in the browser
      Then the page does not show "First post"
      When I click "Pages under Blog"
      Then the page soon shows "First post"
      And the page has not reloaded
      When I open "/admin/themes" in the browser
      Then the page soon shows "First post"
      When I click "Pages under Blog"
      Then the page soon stops showing "First post"
      When I open "/admin/themes" in the browser
      Then the page does not show "First post"

    Scenario: The filter narrows the tree as you type, and Escape clears it
      When the server is started in the site
      And I open "/admin/themes" in the browser
      And I type "first" into "Filter pages"
      Then the page soon shows "First post"
      And the page soon stops showing "About"
      When I press "Escape"
      Then the page soon shows "About"
      And the page soon stops showing "First post"

    Scenario: A link in the tree opens the page's form
      When the server is started in the site
      And I open "/admin/themes" in the browser
      And I click "About"
      Then the browser is soon at "/admin/edit?key=/about"

  Rule: The theme toggle

    Scenario: The chosen scheme survives a reload
      When the server is started in the site
      And I open "/admin/" in the browser
      And I click "Light theme"
      Then the page is light
      When I click "Dark theme"
      Then the page is dark
      When I reload the page
      Then the page is dark
      When I click "Light theme"
      Then the page is light
      When I reload the page
      Then the page is light

  Rule: Toasts and dialogs

    Scenario: The save toast goes away by itself
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I click "Save"
      Then the browser is soon at "/admin/edit?key=/about&saved"
      And the page shows "Saved."
      And the page soon stops showing "Saved."

    Scenario: A refused background request is reported in a toast
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And the directory "content/about" is removed
      And I click "Add block"
      Then the page soon shows 'There is no record "/about".'
      And the page has not reloaded

    Scenario: Deleting an attachment waits for the dialog
      Given the file "content/about/notes.txt":
        """
        pack light
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I click "Delete notes.txt"
      Then the page soon shows "Delete notes.txt?"
      When I click "Cancel"
      Then the page soon stops showing "Delete notes.txt?"
      And the file "content/about/notes.txt" exists
      When I click "Delete notes.txt"
      And I click "Delete"
      Then the browser is soon at "/admin/edit?key=/about"
      And there is no file "content/about/notes.txt"

  Rule: Narrow screens

    Scenario: The sidebar is a drawer behind the menu button
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And the browser window is made 600 pixels wide
      Then the page soon stops showing "Themes"
      When I click "Menu"
      Then the page soon shows "Themes"
      When I press "Escape"
      Then the page soon stops showing "Themes"
