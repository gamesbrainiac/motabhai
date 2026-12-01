Feature: The day a page was created
  A page can say the day it was created in the system field `_created`.
  The admin writes it into every page it creates, and the Pages screen
  shows it. The scenarios' server takes its day from `MOTABHAI_TODAY`,
  which the steps set to 2026-11-30.

  Background:
    Given a new site
    And the file "models/page.toml":
      """
      [model]
      formats = ["markdown", "notebook"]

      [fields.title]
      type = "string"

      [fields.body]
      type = "markdown"
      body = true
      """
    And the file "templates/page.html":
      """
      <h1>{{ this.title }}</h1><p class="created">{{ this._created }}</p>
      """
    And the file "content/index.md":
      """
      +++
      title = "Home"
      +++
      """

  # spec: page-created-date/A page can say the day it was created
  Rule: A page can say the day it was created

    Scenario: A date in front matter is the page's creation date
      Given the file "content/a/index.md":
        """
        +++
        _created = 2026-11-29
        title = "A"
        +++
        """
      When the site is built
      Then building succeeds
      And the built file "a/index.html" contains '<p class="created">2026-11-29</p>'

    Scenario: A page that does not say has no creation date
      When the site is built
      Then building succeeds
      And the built file "index.html" contains '<p class="created"></p>'

    Scenario: A notebook says it as text in its metadata
      Given the notebook "content/n/index.ipynb" with the metadata:
        """
        {"_created": "2026-11-28", "title": "N"}
        """
      When the site is built
      Then building succeeds
      And the built file "n/index.html" contains '<p class="created">2026-11-28</p>'

    Scenario Outline: Anything but a date is refused: <value>
      Given the file "content/a/index.md":
        """
        +++
        _created = <value>
        +++
        """
      When the site is loaded
      Then loading fails with the error "motabhai::field::wrong_type" at "content/a/index.md:2:12"

      Examples:
        | value                |
        | "2026-11-29"         |
        | 2026-11-29T10:00:00  |
        | true                 |

    Scenario: A notebook's creation date that is no date is refused
      Given the notebook "content/n/index.ipynb" with the metadata:
        """
        {"_created": "yesterday"}
        """
      When the site is loaded
      Then loading fails with the error "motabhai::field::wrong_type" at "content/n/index.ipynb"

    Scenario: Children can be ordered by creation date
      Given the file "content/old/index.md":
        """
        +++
        _created = 2026-01-05
        +++
        """
      And the file "content/new/index.md":
        """
        +++
        _created = 2026-11-29
        +++
        """
      And the file "content/mid/index.md":
        """
        +++
        _created = 2026-06-01
        +++
        """
      When the site is loaded
      And I query the children of "/"
      And I order by "-_created"
      Then the query returns, in order:
        | /new |
        | /mid |
        | /old |

  # spec: page-created-date/The admin records the day on every page it creates
  Rule: The admin records the day on every page it creates

    Scenario: A new Markdown page gets today's date
      When the server is started in the site
      And I post to "/admin/new?parent=/&model=page" with:
        | name  | value |
        | _id   | hello |
        | title | Hello |
      Then the response status is 303
      And the file "content/hello/index.md" is:
        """
        +++
        _created = 2026-11-30
        title = "Hello"
        +++
        """

    Scenario: A new notebook page gets today's date
      When the server is started in the site
      And I post to "/admin/new?parent=/&model=page" as multipart with:
        | name    | value    |
        | _id     | analysis |
        | _format | notebook |
        | title   | Analysis |
      Then the response status is 303
      And the notebook "content/analysis/index.ipynb" has "/metadata/motabhai/_created" equal to '"2026-11-30"'

    Scenario: An uploaded notebook without a date gets today's
      When the server is started in the site
      And I post to "/admin/new?parent=/&model=page" with the fixture notebook "basic.ipynb" as the file "_notebook" and:
        | name    | value   |
        | _id     | up      |
        | _format | notebook |
        | title   | Up      |
      Then the response status is 303
      And the notebook "content/up/index.ipynb" has "/metadata/motabhai/_created" equal to '"2026-11-30"'

    Scenario: Saving a page keeps its creation date
      Given the file "content/a/index.md":
        """
        +++
        _created = 2026-11-29
        title = "A"
        +++
        """
      When the server is started in the site
      And I post to "/admin/edit?key=/a" with:
        | name  | value |
        | title | B     |
      Then the response status is 303
      And the file "content/a/index.md" is:
        """
        +++
        _created = 2026-11-29
        title = "B"
        +++
        """

  # spec: page-created-date/The Pages screen shows when each page was created
  Rule: The Pages screen shows when each page was created

    Scenario: The creation date is a column of the Pages screen
      Given the file "content/a/index.md":
        """
        +++
        _created = 2026-11-29
        title = "A"
        +++
        """
      When the server is started in the site
      And I request "/admin/pages"
      Then the response contains '<th scope="col">Created</th>'
      And the response contains '<td class="created"><time datetime="2026-11-29">2026-11-29</time></td>'

    Scenario: A page without a creation date shows the day its file was made
      When the server is started in the site
      And I request "/admin/pages"
      Then the response contains '<td class="created from-file" title="The day the file was made on this machine; the page records none"><time datetime="20'
      And the response does not contain '<td class="created"></td>'

    Scenario: The file's day is not the page's creation date
      Given the file "templates/page.html":
        """
        <p class="created">{{ this._created }}</p>
        """
      When the site is built
      Then building succeeds
      And the built file "index.html" contains '<p class="created"></p>'

    Scenario: A page created in the admin shows today in the column
      When the server is started in the site
      And I post to "/admin/new?parent=/&model=page" with:
        | name  | value |
        | _id   | hello |
        | title | Hello |
      And I request "/admin/pages"
      Then the response contains '<time datetime="2026-11-30">2026-11-30</time>'

  # spec: page-created-date/The admin lists the newest pages first
  Rule: The admin lists the newest pages first

    Background:
      Given the file "content/blog/index.md":
        """
        +++
        title = "Blog"
        +++
        """
      And the file "content/blog/alpha/index.md":
        """
        +++
        _created = 2026-01-05
        title = "Alpha"
        +++
        """
      And the file "content/blog/beta/index.md":
        """
        +++
        _created = 2026-11-29
        title = "Beta"
        +++
        """
      And the file "content/blog/gamma/index.md":
        """
        +++
        _created = 2026-06-01
        title = "Gamma"
        +++
        """
      And the file "content/blog/delta/index.md":
        """
        +++
        _created = 2026-06-01
        title = "Delta"
        +++
        """

    Scenario: The Pages screen lists a page's children newest first
      When the server is started in the site
      And I request "/admin/pages"
      Then the response lists '<code>/blog</code>' before '<code>/blog/beta</code>'
      And the response lists '<code>/blog/beta</code>' before '<code>/blog/delta</code>'
      And the response lists '<code>/blog/delta</code>' before '<code>/blog/gamma</code>'
      And the response lists '<code>/blog/gamma</code>' before '<code>/blog/alpha</code>'

    Scenario: The sidebar's tree lists them the same way
      When the server is started in the site
      And I request "/admin/tree/children?key=/blog"
      Then the response lists 'data-key="/blog/beta"' before 'data-key="/blog/delta"'
      And the response lists 'data-key="/blog/delta"' before 'data-key="/blog/gamma"'
      And the response lists 'data-key="/blog/gamma"' before 'data-key="/blog/alpha"'

    Scenario: A page created now comes first
      When the server is started in the site
      And I post to "/admin/new?parent=/blog&model=page" with:
        | name  | value |
        | _id   | zeta  |
        | title | Zeta  |
      And I request "/admin/pages"
      Then the response lists '<code>/blog/zeta</code>' before '<code>/blog/beta</code>'
