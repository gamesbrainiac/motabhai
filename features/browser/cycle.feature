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

  Scenario: A notebook post is uploaded, edited, saved and built
    Given the file "models/blog.toml":
      """
      [children]
      model = "blog-post"
      """
    And the file "models/blog-post.toml":
      """
      [model]
      formats = ["markdown", "notebook"]

      [fields.title]
      type = "string"

      [fields.body]
      type = "markdown"
      body = true
      """
    And the file "templates/blog.html":
      """
      <h1>Blog</h1>
      """
    And the file "templates/blog-post.html":
      """
      <h1>{{ this.title }}</h1><main>{{ this.body }}</main>
      """
    And the file "content/blog/index.md":
      """
      +++
      _model = "blog"
      +++
      """
    And the fixture notebook "basic.ipynb" as "upload/basic.ipynb"
    When the server is started in the site
    And I open "/admin/new?parent=/blog&model=blog-post" in the browser
    And I choose the format "Notebook"
    Then the page soon shows "Optional: an .ipynb file to start from."
    When I type "Trip log" into "Title"
    And I choose the notebook file "upload/basic.ipynb"
    And I click "Create"
    Then the browser is soon at "/admin/edit?key=/blog/trip-log"
    And there are 5 cells
    And the notebook "content/blog/trip-log/index.ipynb" has "/cells/1/id" equal to '"basic-1"'
    When I type "Edited **intro**" into cell 1
    And I type "print(2)" into cell 2
    And I click "Add Markdown cell below" on cell 5
    Then there are 6 cells
    When I type "A new closing note" into cell 6
    And I click "Move up" on cell 6
    Then cell 5 holds "A new closing note"
    And cell 2 holds "print(2)"
    And the output of cell 2 is marked "Out of date"
    When I press "Control+S"
    Then the browser is soon at "/admin/edit?key=/blog/trip-log&saved"
    And there are 6 cells
    And the output of cell 2 is marked "Out of date"
    And the output of cell 3 is not marked "Out of date"
    And the notebook "content/blog/trip-log/index.ipynb" has "/cells/1/metadata/motabhai/stale_at" equal to '1'
    And the notebook "content/blog/trip-log/index.ipynb" has "/cells/1/source" equal to '["print(2)"]'
    And the notebook "content/blog/trip-log/index.ipynb" has "/cells/0/source" equal to '["Edited **intro**"]'
    And the notebook "content/blog/trip-log/index.ipynb" has "/cells/4/source" equal to '["A new closing note"]'
    And the notebook "content/blog/trip-log/index.ipynb" has "/cells/1/id" equal to '"basic-1"'
    And the notebook "content/blog/trip-log/index.ipynb" has "/cells/1/outputs/0/name" equal to '"stdout"'
    And the notebook "content/blog/trip-log/index.ipynb" has "/cells/2/id" equal to '"basic-2"'
    And the notebook "content/blog/trip-log/index.ipynb" has "/cells/2/outputs/0/output_type" equal to '"display_data"'
    And the notebook "content/blog/trip-log/index.ipynb" has "/cells/5/id" equal to '"basic-4"'
    And the notebook "content/blog/trip-log/index.ipynb" has "/cells/5/outputs/0/ename" equal to '"ZeroDivisionError"'
    And the notebook "content/blog/trip-log/index.ipynb" has "/metadata/custom_tool" equal to '{"keep": "me", "n": 1.5}'
    And the notebook "content/blog/trip-log/index.ipynb" has "/metadata/motabhai/title" equal to '"Trip log"'
    And the notebook "content/blog/trip-log/index.ipynb" gives every cell an id of its own
    When I open "/blog/trip-log/" in the browser
    Then the page soon shows "Edited intro"
    And the page soon shows "A new closing note"
    And the built file "blog/trip-log/index.html" shows an image whose file exists

  @jupyter
  Scenario: A notebook post runs code on an attachment, is saved, built and goes out of date
    Given the site uses the test Jupyter
    And the file "models/blog.toml":
      """
      [children]
      model = "blog-post"
      """
    And the file "models/blog-post.toml":
      """
      [model]
      formats = ["markdown", "notebook"]

      [fields.title]
      type = "string"

      [fields.body]
      type = "markdown"
      body = true
      """
    And the file "templates/blog.html":
      """
      <h1>Blog</h1>
      """
    And the file "templates/blog-post.html":
      """
      <h1>{{ this.title }}</h1><main>{{ this.body }}</main>
      """
    And the file "content/blog/index.md":
      """
      +++
      _model = "blog"
      +++
      """
    And the file "upload/data.csv":
      """
      x,y
      1,2
      2,4
      3,6
      """
    When the server is started in the site
    And I open "/admin/new?parent=/blog&model=blog-post" in the browser
    And I choose the format "Notebook"
    Then the page soon shows "Optional: an .ipynb file to start from."
    When I type "Ran log" into "Title"
    And I click "Create"
    Then the browser is soon at "/admin/edit?key=/blog/ran-log"
    When I click "Attachments"
    And I choose the file "upload/data.csv" in "Files to upload"
    And I click "Upload"
    Then the page soon shows "data.csv"
    And the file "content/blog/ran-log/data.csv" exists
    When I click "Add code cell below" on cell 1
    Then there are 2 cells
    When I type "import csv, matplotlib.pyplot as plt; rows = list(csv.DictReader(open('data.csv'))); print(len(rows), 'rows'); plt.plot([int(r['x']) for r in rows], [int(r['y']) for r in rows]); plt.show()" into cell 2
    And I click "Run" on cell 2
    Then cell 2 is in the run state "ok"
    And the output of cell 2 shows "3 rows"
    And the output of cell 2 has an image made in the page
    And the run status soon says "Cell 2 finished"
    When I press "Control+S"
    Then the browser is soon at "/admin/edit?key=/blog/ran-log&saved"
    And the output of cell 2 shows "3 rows"
    And the output of cell 2 is not marked "Out of date"
    And the notebook "content/blog/ran-log/index.ipynb" has "/cells/1/outputs/0/output_type" equal to '"stream"'
    And the notebook "content/blog/ran-log/index.ipynb" has "/cells/1/outputs/1/output_type" equal to '"display_data"'
    And the notebook "content/blog/ran-log/index.ipynb" has "/cells/1/outputs/1/data/text~1plain/0" equal to '"<Figure size 640x480 with 1 Axes>"'
    And the notebook "content/blog/ran-log/index.ipynb" has "/cells/1/execution_count" equal to '1'
    When I open "/blog/ran-log/" in the browser
    Then the page soon shows "3 rows"
    And the built file "blog/ran-log/index.html" shows an image whose file exists
    When I open "/admin/edit?key=/blog/ran-log" in the browser
    And I type "print('changed')" into cell 2
    And I press "Control+S"
    Then the browser is soon at "/admin/edit?key=/blog/ran-log&saved"
    And the output of cell 2 is marked "Out of date"
    When I run "build" in the site
    Then the command succeeds
    And the error output says "ran-log"
    And the error output says "out of date"
