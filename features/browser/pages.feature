@browser
Feature: Reorganising pages from the tree in a browser
  Dragging a page onto another moves it under that page, F2 or the rename
  button edits a page's ID, and ticked pages are deleted, hidden or
  unhidden together. Each move asks first, because a move changes URLs, and
  the server still decides. What `/admin/bulk` does is in the "Several
  pages" rule of `admin.feature`; moving itself is in "Records are created,
  moved, renamed and deleted".

  Background:
    Given a new site
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"
      required = true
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
    And the file "models/gallery.toml":
      """
      [children]
      model = "photo"
      allowed_models = ["photo"]

      [fields.title]
      type = "string"
      """
    And the file "models/photo.toml":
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
    And the file "templates/gallery.html":
      """
      <body><h1>{{ this.title }}</h1></body>
      """
    And the file "templates/photo.html":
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
    And the file "content/contact/index.md":
      """
      +++
      title = "Contact"
      +++
      """
    And the file "content/blog/index.md":
      """
      +++
      _model = "blog"
      title = "Blog"
      +++
      """
    And the file "content/blog/hello/index.md":
      """
      +++
      title = "Hello"
      +++
      """
    And the file "content/blog/hello/pic.txt":
      """
      a picture
      """
    And the file "content/gallery/index.md":
      """
      +++
      _model = "gallery"
      title = "Gallery"
      +++
      """
    And the file "content/gallery/sunset/index.md":
      """
      +++
      title = "Sunset"
      +++
      """

  Rule: Dragging a page onto another moves it

    Scenario: Dropping a page on the Pages screen moves it after a confirmation
      When the server is started in the site
      And I open "/admin/pages" in the browser
      And I drag "Contact" onto "Blog"
      Then the page soon shows 'Move "Contact" under "Blog"? Its URL changes from /contact/ to /blog/contact/.'
      When I click "Move"
      Then the page soon shows "Moved Contact under Blog."
      And the file "content/blog/contact/index.md" exists
      And there is no file "content/contact"

    Scenario: Cancelling the confirmation moves nothing
      When the server is started in the site
      And I open "/admin/pages" in the browser
      And I drag "Contact" onto "Blog"
      Then the page soon shows "Its URL changes from /contact/ to /blog/contact/."
      When I click "Cancel"
      Then the file "content/contact/index.md" exists
      And there is no file "content/blog/contact"

    Scenario: Dropping a page in the sidebar tree moves it too
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I drag "Contact" onto "Blog"
      Then the page soon shows "Its URL changes from /contact/ to /blog/contact/."
      When I click "Move"
      Then the page soon shows "Moved Contact under Blog."
      And the file "content/blog/contact/index.md" exists

    Scenario: A move the server refuses shows why and moves nothing
      When the server is started in the site
      And I open "/admin/pages" in the browser
      And I drag "About" onto "Gallery"
      And I click "Move"
      Then the page soon shows "the `gallery` model does not allow children using `page`"
      And the file "content/about/index.md" exists
      And there is no file "content/gallery/about"

    Scenario: A page that takes no children is not a drop target
      When the server is started in the site
      And I open "/admin/pages" in the browser
      And I drag "About" onto "Sunset"
      Then the page does not show "Its URL changes"
      And the file "content/about/index.md" exists

    Scenario: A page cannot be dropped where it already is, or under itself
      When the server is started in the site
      And I open "/admin/pages" in the browser
      And I drag "Hello" onto "Blog"
      Then the page does not show "Its URL changes"
      When I drag "Blog" onto "Hello"
      Then the page does not show "Its URL changes"

  Rule: A page is renamed in place

    Scenario: The rename button edits the ID
      When the server is started in the site
      And I open "/admin/pages" in the browser
      And I click "Rename Contact"
      And I type "get-in-touch" into "ID of Contact"
      And I press "Enter"
      Then the page soon shows "Its URL changes from /contact/ to /get-in-touch/."
      When I click "Rename"
      Then the page soon shows "Renamed Contact to get-in-touch."
      And the file "content/get-in-touch/index.md" exists
      And there is no file "content/contact"

    Scenario: F2 starts a rename and Escape gives it up
      When the server is started in the site
      And I open "/admin/pages" in the browser
      And I click "Select Contact"
      And I press "F2"
      And I type "other" into "ID of Contact"
      And I press "Escape"
      Then the page does not show "Its URL changes"
      And the file "content/contact/index.md" exists

    Scenario: A name that is taken is refused with the reason
      When the server is started in the site
      And I open "/admin/pages" in the browser
      And I click "Rename Contact"
      And I type "about" into "ID of Contact"
      And I press "Enter"
      And I click "Rename"
      Then the page soon shows "already exists"
      And the file "content/contact/index.md" exists

  Rule: Ticked pages are changed together

    Scenario: Ticking pages shows how many are selected
      When the server is started in the site
      And I open "/admin/pages" in the browser
      Then the page does not show "selected"
      When I click "Select About"
      And I click "Select Contact"
      Then the page shows "2 selected"
      When I click "Clear selection"
      Then the page does not show "selected"

    Scenario: Select all ticks every page but the home page
      When the server is started in the site
      And I open "/admin/pages" in the browser
      And I click "Select all pages"
      Then the page shows "6 selected"

    Scenario: Select branch ticks what is under the ticked pages
      When the server is started in the site
      And I open "/admin/pages" in the browser
      And I click "Select Blog"
      Then the page shows "1 selected"
      When I click "Select branch"
      Then the page soon shows "2 selected"

    Scenario: Hiding the ticked pages
      When the server is started in the site
      And I open "/admin/pages" in the browser
      And I click "Select About"
      And I click "Select Contact"
      And I click "Hide"
      Then the page soon shows "Hid 2 pages."
      And the file "content/about/index.md" contains "_hidden = true"
      And the file "content/contact/index.md" contains "_hidden = true"
      And the page shows "hidden"

    Scenario: Unhiding the ticked pages
      Given the file "content/about/index.md":
        """
        +++
        _hidden = true
        title = "About"
        +++
        """
      When the server is started in the site
      And I open "/admin/pages" in the browser
      And I click "Select About"
      And I click "Unhide"
      Then the page soon shows "Unhid 1 page."
      And the file "content/about/index.md" contains "_hidden = false"

    Scenario: Deleting asks with the count of pages and attachments
      When the server is started in the site
      And I open "/admin/pages" in the browser
      And I click "Select Blog"
      And I click "Delete"
      Then the page soon shows "Delete 1 page and 1 page under it, with 1 attachment? This cannot be undone here."
      When I click "Delete"
      Then the page soon shows "Deleted 1 page."
      And there is no file "content/blog"
      And the file "content/about/index.md" exists

    Scenario: Cancelling the delete changes nothing
      When the server is started in the site
      And I open "/admin/pages" in the browser
      And I click "Select Blog"
      And I click "Delete"
      And I click "Cancel"
      Then the file "content/blog/index.md" exists
