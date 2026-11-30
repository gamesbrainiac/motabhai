@browser
Feature: The command palette and keyboard shortcuts in a browser
  Ctrl+K (Cmd+K on a Mac) opens a dialog that finds pages and actions as
  you type. Arrows move, Enter goes, Escape closes. A few single keys do
  the common things, except while typing. What the search answers is in the
  "search" rule of `admin.feature`.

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
    And the file "content/zeta-one/index.md":
      """
      +++
      title = "Zeta one"
      +++
      """
    And the file "content/zeta-two/index.md":
      """
      +++
      title = "Zeta two"
      +++
      """
    And the file "content/blog/first-post/index.md":
      """
      +++
      title = "First post"
      +++
      """

  Rule: The palette

    Scenario: Ctrl+K opens it, Escape closes it
      When the server is started in the site
      And I open "/admin/themes" in the browser
      Then the page does not show "Esc to close"
      When I press "Control+K"
      Then the page soon shows "Esc to close"
      And the page shows "New page"
      When I press "Escape"
      Then the page soon stops showing "Esc to close"

    Scenario: Cmd+K opens it too
      When the server is started in the site
      And I open "/admin/themes" in the browser
      And I press "Meta+K"
      Then the page soon shows "Esc to close"

    Scenario: It opens from the top bar's button as well
      When the server is started in the site
      And I open "/admin/themes" in the browser
      And I click "Search"
      Then the page soon shows "Esc to close"

    Scenario: A page is reached by keyboard alone
      When the server is started in the site
      And I open "/admin/themes" in the browser
      And I press "Control+K"
      And I type "first-post"
      Then the palette soon shows results for "first-post"
      And the page shows "/blog/first-post"
      When I press "Enter"
      Then the browser is soon at "/admin/edit?key=/blog/first-post"

    Scenario: The arrows move to another result
      When the server is started in the site
      And I open "/admin/themes" in the browser
      And I press "Control+K"
      And I type "zeta"
      Then the palette soon shows results for "zeta"
      When I press "ArrowDown"
      And I press "Enter"
      Then the browser is soon at "/admin/edit?key=/zeta-two"

    Scenario: Enter goes to the best match
      When the server is started in the site
      And I open "/admin/themes" in the browser
      And I press "Control+K"
      And I type "zeta"
      Then the palette soon shows results for "zeta"
      When I press "Enter"
      Then the browser is soon at "/admin/edit?key=/zeta-one"

    Scenario: The arrows wrap around
      When the server is started in the site
      And I open "/admin/themes" in the browser
      And I press "Control+K"
      And I type "zeta"
      Then the palette soon shows results for "zeta"
      When I press "ArrowUp"
      And I press "Enter"
      Then the browser is soon at "/admin/edit?key=/zeta-two"

    Scenario: An action that goes somewhere is run with Enter
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I press "Control+K"
      And I type "themes"
      Then the palette soon shows results for "themes"
      When I press "Enter"
      Then the browser is soon at "/admin/themes"

    Scenario: An action that works on the page is run where it is
      When the server is started in the site
      And I open "/admin/" in the browser
      And I click "Light theme"
      Then the page is light
      When I press "Control+K"
      And I type "switch theme"
      Then the palette soon shows results for "switch theme"
      When I press "Enter"
      Then the page is dark
      And the page does not show "Esc to close"
      When I reload the page
      Then the page is dark

    Scenario: A query that matches nothing says so
      When the server is started in the site
      And I open "/admin/themes" in the browser
      And I press "Control+K"
      And I type "zebra"
      Then the palette soon shows results for "zebra"
      And the page shows "Nothing matches"

    Scenario: Pages visited are offered again when the query is empty
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I open "/admin/themes" in the browser
      And I press "Control+K"
      Then the palette soon shows results for ""
      And the page shows "Recent"
      And the page shows "/about"
      When I type "zebra"
      Then the palette soon shows results for "zebra"
      And the page does not show "/about"

    Scenario: With no page visited there is no recent list
      When the server is started in the site
      And I open "/admin/themes" in the browser
      And I press "Control+K"
      Then the palette soon shows results for ""
      And the page shows "New page"
      And the page does not show "Recent"

    Scenario: The page being edited offers its own actions
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I press "Control+K"
      Then the palette soon shows results for ""
      And the page shows "On this page"
      And the page shows "Move or rename"
      When I type "move"
      Then the palette soon shows results for "move"
      When I press "Enter"
      Then the browser is soon at "/admin/move?key=/about"

    Scenario: It opens from inside the code editor
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "Some words" into "Body"
      And I press "Control+K"
      Then the page soon shows "Esc to close"
      When I press "Escape"
      Then the editor "Body" soon shows "Some words"

  Rule: Shortcuts

    Scenario: / goes to the sidebar's filter
      When the server is started in the site
      And I open "/admin/themes" in the browser
      And I press "/"
      And I type "first"
      Then the input "Filter pages" holds "first"
      And the page soon shows "First post"

    Scenario: g then p goes to Pages
      When the server is started in the site
      And I open "/admin/themes" in the browser
      And I press "g"
      And I press "p"
      Then the browser is soon at "/admin/pages"

    Scenario: g then d goes to the dashboard
      When the server is started in the site
      And I open "/admin/themes" in the browser
      And I press "g"
      And I press "d"
      Then the browser is soon at "/admin/"

    Scenario: n goes to New
      When the server is started in the site
      And I open "/admin/themes" in the browser
      And I press "n"
      Then the browser is soon at "/admin/new"

    Scenario: ? lists the shortcuts
      When the server is started in the site
      And I open "/admin/themes" in the browser
      And I type "?"
      Then the page soon shows "Keyboard shortcuts"
      And the page shows "Go to Pages"
      When I press "Escape"
      Then the page soon stops showing "Go to Pages"

    Scenario: The palette lists the shortcuts too
      When the server is started in the site
      And I open "/admin/themes" in the browser
      And I press "Control+K"
      And I type "shortcuts"
      Then the palette soon shows results for "shortcuts"
      When I press "Enter"
      Then the page soon shows "Go to Pages"

    Scenario: Typing in a field fires none of them
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "gpn/?" into "Title"
      Then the input "Title" holds "gpn/?"
      And the browser is soon at "/admin/edit?key=/about"
      And the page does not show "Go to Pages"

    Scenario: Typing in the code editor fires none of them
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "gpn/?" into "Body"
      Then the editor "Body" soon shows "gpn/?"
      And the browser is soon at "/admin/edit?key=/about"
      And the page does not show "Go to Pages"

    Scenario: Typing in the palette's own input fires none of them
      When the server is started in the site
      And I open "/admin/themes" in the browser
      And I press "Control+K"
      And I type "gpn"
      Then the palette soon shows results for "gpn"
      And the input "Search pages and actions" holds "gpn"
      And the browser is soon at "/admin/themes"
