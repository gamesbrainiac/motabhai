Feature: The admin UI
  `motabhai serve` also serves an admin UI under `/admin/` for managing
  content in the browser: a tree of every record, edit forms generated from
  the models, and pages to create, move, rename and delete records and
  their attachments. A new record starts from "New" in the admin bar.
  Saving writes the content files (see `editing.feature` for how), and the
  served site rebuilds as for any other change. Every page of the site gets
  an edit button leading to its form.

  The admin writes files, so it is served only on a loopback address, only
  to requests that name this machine, and it refuses changes that a browser
  says come from another site. Its templates and files are part of the
  binary.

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
    And the file "content/about/index.md":
      """
      +++
      title = "About"
      +++
      """

  Rule: The admin is part of the dev server

    Scenario: The tree lists every record with a link to its form
      When the server is started in the site
      Then the server output says "admin at http://"
      When I request "/admin/pages"
      Then the response status is 200
      And the response contains "Home"
      And the response contains '<a href="/admin/edit?key=/about" class="label">About</a>'

    Scenario: /admin leads to /admin/
      When the server is started in the site
      And I request "/admin"
      Then the response status is 303
      And the response header "location" is "/admin/"

    Scenario Outline: The admin's files are served from the binary
      When the server is started in the site
      And I request "/admin/static/<file>"
      Then the response status is 200
      And the response header "content-type" is "<type>"

      Examples:
        | file        | type                            |
        | htmx.min.js | text/javascript; charset=utf-8  |
        | admin.css   | text/css; charset=utf-8         |
        | admin.js    | text/javascript; charset=utf-8  |

    Scenario Outline: Pages link to the admin's files under a versioned URL, cached for good
      When the server is started in the site
      And I follow the link to "<file>" on "/admin/"
      Then the response status is 200
      And the response header "content-type" is "<type>"
      And the response header "cache-control" is "public, max-age=31536000, immutable"

      Examples:
        | file        | type                            |
        | admin.css   | text/css; charset=utf-8         |
        | admin.js    | text/javascript; charset=utf-8  |
        | htmx.min.js | text/javascript; charset=utf-8  |

    Scenario: The admin's files without a version are checked again on every use
      When the server is started in the site
      And I request "/admin/static/admin.js"
      Then the response header "cache-control" is "no-cache"

    Scenario: A file the browser already has is not sent again
      When the server is started in the site
      And I request "/admin/static/admin.js"
      And I request "/admin/static/admin.js" again with its ETag
      Then the response status is 304

    Scenario: The script modules the admin's script imports are served
      When the server is started in the site
      And I request "/admin/static/admin.js"
      Then the response contains 'from "./js/features.js"'
      When I request "/admin/static/js/features.js"
      Then the response status is 200
      And the response header "content-type" is "text/javascript; charset=utf-8"

    Scenario: The stylesheets of each area are served joined as one
      When the server is started in the site
      And I request "/admin/static/admin.css"
      Then the response contains "--accent"
      And the response contains ".tree .label"
      When I request "/admin/static/css/00-tokens.css"
      Then the response status is 404

    Scenario: A file the admin does not have is not found
      When the server is started in the site
      And I request "/admin/static/nothing.js"
      Then the response status is 404

    Scenario: A build does not include the admin
      When I run "build" in the site
      Then the command succeeds
      And there is no file "public/admin"

    Scenario: The admin is off when the server listens on other addresses
      When the server is started in the site with "--host 0.0.0.0"
      Then the server output says "the admin UI is off"
      When I request "/admin/"
      Then the response status is 404
      When I request "/about/"
      Then the response does not contain "motabhai-edit"

    Scenario: A site that does not load shows why
      Given the file "content/about/index.md":
        """
        +++
        titel = "About"
        +++
        """
      When the server is started in the site
      And I request "/admin/"
      Then the response status is 500
      And the response contains "motabhai::content::unknown_field"

  Rule: The admin answers only this machine

    Scenario: A request for another host name is refused
      When the server is started in the site
      And I request "/admin/" with the host "evil.example:5000"
      Then the response status is 403

    Scenario Outline: Local host names are answered
      When the server is started in the site
      And I request "/admin/" with the host "<host>"
      Then the response status is 200

      Examples:
        | host           |
        | localhost:5000 |
        | 127.0.0.1:5000 |
        | [::1]:5000     |

    Scenario: A change sent from another site is refused
      When the server is started in the site
      And I post to "/admin/delete?key=/about" from the origin "https://evil.example" with:
        | name | value |
      Then the response status is 403
      And the file "content/about/index.md" exists

  Rule: Every admin page sits in one shell with the page tree beside it

    The shell is a sidebar (the site's name, the navigation and the page
    tree), a top bar (where you are, the page's actions, "View site" and the
    theme toggle) and the page itself. The sidebar's tree holds only the
    branches that are open: the root's children, and the ancestors of the
    page being edited. Closed branches are fetched when they open, and a
    filter box searches the whole tree.

    Background:
      Given the file "models/blog.toml":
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
      And the file "content/blog/index.md":
        """
        +++
        _model = "blog"
        title = "Blog"
        +++
        """
      And the file "content/blog/first/index.md":
        """
        +++
        title = "First"
        +++
        """

    Scenario Outline: Every admin page carries the shell and the tree
      When the server is started in the site
      And I request "<page>"
      Then the response contains '<aside class="sidebar"'
      And the response contains 'href="/admin/themes"'
      And the response contains 'aria-label="Filter pages"'
      And the response contains 'data-key="/blog"'
      And the response contains 'aria-label="Theme"'
      And the response contains "View site"

      Examples:
        | page                         |
        | /admin/                      |
        | /admin/edit?key=/about       |
        | /admin/new                   |
        | /admin/new?parent=/blog      |
        | /admin/move?key=/about       |
        | /admin/delete?key=/about     |
        | /admin/themes                |
        | /admin/edit?key=/nothing     |

    Scenario: A site that does not load still shows the shell, without the tree
      Given the file "content/about/index.md":
        """
        +++
        titel = "About"
        +++
        """
      When the server is started in the site
      And I request "/admin/"
      Then the response status is 500
      And the response contains '<aside class="sidebar"'
      And the response contains 'href="/admin/themes"'
      And the response does not contain 'aria-label="Filter pages"'

    Scenario: The navigation marks the screen you are on
      When the server is started in the site
      And I request "/admin/themes"
      Then the response contains 'href="/admin/themes" aria-current="page"'
      And the response does not contain 'href="/admin/" aria-current="page"'

    Scenario: The tree holds the root's children, not what is inside closed branches
      When the server is started in the site
      And I request "/admin/themes"
      Then the response contains 'data-key="/about"'
      And the response contains 'data-key="/blog"'
      And the response contains 'aria-label="Pages under Blog" aria-expanded="false"'
      And the response does not contain 'data-key="/blog/first"'

    Scenario: The tree opens the ancestors of the page being edited and marks it
      When the server is started in the site
      And I request "/admin/edit?key=/blog/first"
      Then the response contains 'aria-label="Pages under Blog" aria-expanded="true"'
      And the response contains '<a href="/admin/edit?key=/blog/first" class="label" aria-current="page">First</a>'

    Scenario: The tree marks the page a translation belongs to
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"

        [alternatives.de]
        name = "Deutsch"
        """
      When the server is started in the site
      And I request "/admin/edit?key=de:/blog/first"
      Then the response contains '<a href="/admin/edit?key=/blog/first" class="label" aria-current="page">First</a>'

    Scenario: A closed branch's children are fetched on their own
      When the server is started in the site
      And I request "/admin/tree/children?key=/blog"
      Then the response status is 200
      And the response contains '<a href="/admin/edit?key=/blog/first" class="label">First</a>'
      And the response does not contain 'data-key="/blog"'
      And the response does not contain "<html"
      And the response does not contain 'href="/admin/new?parent=/blog/first"'

    Scenario: The children of a record that does not exist are not found
      When the server is started in the site
      And I request "/admin/tree/children?key=/nothing"
      Then the response status is 404

    Scenario: A branch with many children shows them a hundred at a time
      Given a generated blog with 150 posts
      When the server is started in the site
      And I request "/admin/tree/children?key=/blog"
      Then the response contains 'data-key="/blog/first"'
      And the response contains 'data-key="/blog/post-0099"'
      And the response does not contain 'data-key="/blog/post-0100"'
      And the response contains "Show 51 more"
      And the response contains 'data-more="/admin/tree/children?key=/blog&amp;from=100"'
      When I request "/admin/tree/children?key=/blog&from=100"
      Then the response contains 'data-key="/blog/post-0100"'
      And the response contains 'data-key="/blog/post-0150"'
      And the response does not contain 'data-key="/blog/post-0099"'
      And the response does not contain "more"

    Scenario: A page beyond the first hundred is still in the tree while it is edited
      Given a generated blog with 150 posts
      When the server is started in the site
      And I request "/admin/edit?key=/blog/post-0150"
      Then the response contains 'data-key="/blog/post-0150"'
      And the response contains 'aria-current="page">Post 150</a>'
      And the response does not contain 'data-key="/blog/post-0120"'

    Scenario: Hidden pages and translations show in the tree as in the Pages screen
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"

        [alternatives.de]
        name = "Deutsch"
        """
      And the file "content/blog/draft/index.md":
        """
        +++
        title = "Draft"
        _hidden = true
        +++
        """
      And the file "content/blog/first/index.de.md":
        """
        +++
        title = "Erster"
        +++
        """
      When the server is started in the site
      And I request "/admin/tree/children?key=/blog"
      Then the response contains '<a href="/admin/edit?key=/blog/draft" class="label">Draft</a> <span class="tag">hidden</span>'
      And the response contains 'href="/admin/edit?key=de:/blog/first" class="lang" title="Deutsch">de</a>'
      And the response contains 'href="/admin/edit?key=de:/blog/draft" class="lang missing" title="Deutsch (not translated)">de</a>'

    Scenario Outline: The filter finds pages by title, ID and path, with their ancestors
      Given the file "content/blog/second/index.md":
        """
        +++
        title = "Another one"
        +++
        """
      When the server is started in the site
      And I request "/admin/tree/filter?q=<query>"
      Then the response status is 200
      And the response contains 'data-key="/blog/<found>"'
      And the response contains 'aria-label="Pages under Blog" aria-expanded="true"'
      And the response does not contain 'data-key="/about"'
      And the response does not contain 'data-key="/blog/<other>"'

      Examples:
        | query      | found  | other  |
        | first      | first  | second |
        | FIR        | first  | second |
        | another    | second | first  |
        | sec        | second | first  |
        | /blog/sec  | second | first  |

    Scenario: The filter marks the pages that match, not their ancestors
      When the server is started in the site
      And I request "/admin/tree/filter?q=first"
      Then the response contains '<div class="row match" data-url='
      And the response contains '<div class="row" data-url='

    Scenario: The filter finds hidden pages and titles in other languages
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"

        [alternatives.de]
        name = "Deutsch"
        """
      And the file "content/blog/draft/index.md":
        """
        +++
        title = "Draft"
        _hidden = true
        +++
        """
      And the file "content/blog/first/index.de.md":
        """
        +++
        title = "Erster Beitrag"
        +++
        """
      When the server is started in the site
      And I request "/admin/tree/filter?q=draft"
      Then the response contains '<a href="/admin/edit?key=/blog/draft" class="label">Draft</a> <span class="tag">hidden</span>'
      When I request "/admin/tree/filter?q=beitrag"
      Then the response contains 'data-key="/blog/first"'

    Scenario: A filter that matches nothing says so
      When the server is started in the site
      And I request "/admin/tree/filter?q=zebra"
      Then the response status is 200
      And the response contains "No pages match"

    Scenario: An empty filter gives the tree back as it starts
      When the server is started in the site
      And I request "/admin/tree/filter?q="
      Then the response contains 'data-key="/blog"'
      And the response does not contain 'data-key="/blog/first"'

    Scenario: The Pages screen lists the whole tree as a table
      When the server is started in the site
      And I request "/admin/pages"
      Then the response contains '<table class="pages" data-pages-table>'
      And the response contains '<th scope="col">Model</th>'
      And the response contains '<td><code>/blog/first</code></td>'

    Scenario: A saved page says so in a toast
      When the server is started in the site
      And I request "/admin/edit?key=/about&saved"
      Then the response contains '<p class="toast" role="status">Saved.</p>'

    Scenario: Deleting an attachment asks in a dialog first
      Given the file "content/about/hello.txt":
        """
        hi
        """
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response contains '<dialog'
      And the response contains 'data-confirm="Delete hello.txt?"'
      And the response does not contain "onsubmit"

  Rule: Edit forms are generated from the models

    Scenario Outline: Each field type has its own input
      Given the file "models/page.toml":
        """
        [fields.title]
        type = "string"

        [fields.value]
        type = "<type>"
        <choices>
        """
      When the server is started in the site
      And I request "/admin/edit?key=/"
      Then the response status is 200
      And the response contains '<input'
      And the response contains '<html>'

      Examples:
        | type       | choices | html |
        | string |  | type="text" id="in-value" name="value" |
        | url |  | type="text" id="in-value" name="value" |
        | text |  | textarea id="in-value" name="value" rows="4" |
        | markdown |  | textarea id="in-value" name="value" rows="4" |
        | html |  | textarea id="in-value" name="value" rows="4" |
        | integer |  | input type="number" step="1" id="in-value" name="value" |
        | float |  | input type="number" step="any" id="in-value" name="value" |
        | boolean |  | input type="checkbox" id="in-value" name="value" value="true" |
        | date |  | input type="date" id="in-value" name="value" |
        | datetime |  | input type="text" id="in-value" name="value" |
        | select | choices = ["a", "b"] | select id="in-value" name="value" |
        | checkboxes | choices = ["a", "b"] | input type="checkbox" name="value" value="b" |
        | strings |  | textarea id="in-value" name="value" rows="3" |

    Scenario Outline: Markdown and HTML fields are marked for the code editor, other text fields grow
      Given the file "models/page.toml":
        """
        [fields.title]
        type = "string"

        [fields.value]
        type = "<type>"
        """
      When the server is started in the site
      And I request "/admin/edit?key=/"
      Then the response status is 200
      And the response contains '<marker>'

      Examples:
        | type     | marker                |
        | markdown | data-editor="markdown" |
        | html     | data-editor="html"     |
        | text     | data-autogrow          |
        | strings  | data-autogrow          |

    Scenario: A string field is neither an editor nor a growing textarea
      Given the file "models/page.toml":
        """
        [fields.title]
        type = "string"
        """
      When the server is started in the site
      And I request "/admin/edit?key=/"
      Then the response does not contain "data-editor"
      And the response does not contain "data-autogrow"

    Scenario: The editor is loaded from a vendored file served by the admin
      Given the file "models/page.toml":
        """
        [fields.title]
        type = "string"
        """
      When the server is started in the site
      And I request "/admin/static/vendor/codemirror.js"
      Then the response status is 200
      And the response header "content-type" is "text/javascript; charset=utf-8"

    Scenario: The editor markup is also on the new form
      Given the file "models/page.toml":
        """
        [fields.title]
        type = "string"

        [fields.body]
        type = "markdown"
        body = true
        """
      When the server is started in the site
      And I request "/admin/new?parent=/&model=page"
      Then the response status is 200
      And the response contains 'data-editor="markdown"'

    Scenario: The form shows the file's values and the model's defaults
      Given the file "models/page.toml":
        """
        [fields.title]
        type = "string"

        [fields.subtitle]
        type = "string"
        default = "Untitled"
        """
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response contains 'name="title" value="About" placeholder=""'
      And the response contains 'name="subtitle" value="" placeholder="Untitled"'

    Scenario: Saving writes the file and the page is rebuilt
      When the server is started in the site
      And I post to "/admin/edit?key=/about" with:
        | name    | value     |
        | title   | About us  |
        | body    | Hi *you*. |
        | _action | save      |
      Then the response status is 303
      And the response header "location" is "/admin/edit?key=/about&saved"
      And the file "content/about/index.md" is:
        """
        +++
        title = "About us"
        +++

        Hi *you*.
        """
      When I request "/about/"
      Then the response contains "<h1>About us</h1><p>Hi <em>you</em>.</p>"
      When I request "/admin/edit?key=/about&saved"
      Then the response contains "Saved."

    Scenario: Invalid input is shown again with the problem, and nothing is written
      When the server is started in the site
      And I post to "/admin/edit?key=/about" with:
        | name  | value |
        | title |       |
      Then the response status is 422
      And the response contains "motabhai::content::missing_field"
      And the file "content/about/index.md" is:
        """
        +++
        title = "About"
        +++
        """

    Scenario: A record that does not exist is not found
      When the server is started in the site
      And I request "/admin/edit?key=/nothing"
      Then the response status is 404

    Scenario: A translation's form shows the primary language's values
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"

        [alternatives.de]
        name = "Deutsch"
        """
      When the server is started in the site
      And I request "/admin/edit?key=de:/about"
      Then the response status is 200
      And the response contains 'name="title" value="" placeholder="About"'
      And the response contains "Deutsch (not translated)"
      When I post to "/admin/edit?key=de:/about" with:
        | name  | value    |
        | title | Über uns |
      Then the response status is 303
      And the file "content/about/index.de.md" is:
        """
        +++
        title = "Über uns"
        +++
        """

  Rule: The flow block editor adds, removes and reorders blocks

    Background:
      Given the file "flowblocks/text.toml":
        """
        [fields.text]
        type = "markdown"
        required = true
        """
      And the file "flowblocks/quote.toml":
        """
        [fields.quote]
        type = "string"

        [fields.by]
        type = "string"
        """
      And the file "models/page.toml":
        """
        [fields.title]
        type = "string"

        [fields.content]
        type = "flow"
        """
      And the file "content/about/index.md":
        """
        +++
        title = "About"

        [[content]]
        _block = "text"
        text = "First"   # the opening

        [[content]]
        by = "Ada"
        _block = "quote"
        quote = "Second"
        +++
        """

    Scenario: The form shows each block with its own inputs
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response contains 'name="content.0._block" value="text"'
      And the response contains 'name="content.0.text"'
      And the response contains 'name="content.1.by" value="Ada"'
      And the response contains 'value="add:content"'

    Scenario: Adding a block shows it in the form without saving
      When the server is started in the site
      And I post to "/admin/edit?key=/about" with:
        | name             | value       |
        | content          |             |
        | content.0._block | text        |
        | content.0._source | 0          |
        | content.0.text   | First       |
        | _add.content     | quote       |
        | _action          | add:content |
      Then the response status is 200
      And the response contains 'name="content.1._block" value="quote"'
      And the file "content/about/index.md" contains '_block = "quote"'
      And the file "content/about/index.md" contains 'quote = "Second"'

    Scenario Outline: The block buttons change the form, not the file
      When the server is started in the site
      And I post to "/admin/edit?key=/about" with:
        | name              | value    |
        | content           |          |
        | content.0._block  | text     |
        | content.0._source | 0        |
        | content.0.text    | First    |
        | content.1._block  | quote    |
        | content.1._source | 1        |
        | content.1.quote   | Second   |
        | _action           | <action> |
      Then the response status is 200
      And the response contains 'name="content.0._block" value="<first>"'

      Examples:
        | action           | first |
        | down:content:0   | quote |
        | up:content:1     | quote |
        | remove:content:0 | quote |
        | up:content:0     | text  |

    Scenario: Saving reordered blocks keeps each block as it was written
      When the server is started in the site
      And I post to "/admin/edit?key=/about" with:
        | name              | value  |
        | title             | About  |
        | content           |        |
        | content.0._block  | quote  |
        | content.0._source | 1      |
        | content.0.quote   | Second |
        | content.0.by      | Ada    |
        | content.1._block  | text   |
        | content.1._source | 0      |
        | content.1.text    | First  |
        | content.2._block  | text   |
        | content.2.text    | Third  |
      Then the response status is 303
      And the file "content/about/index.md" is:
        """
        +++
        title = "About"

        [[content]]
        by = "Ada"
        _block = "quote"
        quote = "Second"

        [[content]]
        _block = "text"
        text = "First"   # the opening

        [[content]]
        _block = "text"
        text = "Third"
        +++
        """

    Scenario: Removing every block removes the field
      When the server is started in the site
      And I post to "/admin/edit?key=/about" with:
        | name    | value |
        | title   | About |
        | content |       |
      Then the response status is 303
      And the file "content/about/index.md" is:
        """
        +++
        title = "About"
        +++
        """

    Scenario: A block missing a required field is refused
      When the server is started in the site
      And I post to "/admin/edit?key=/about" with:
        | name             | value |
        | title            | About |
        | content          |       |
        | content.0._block | text  |
        | content.0.text   |       |
      Then the response status is 422
      And the response contains "motabhai::content::missing_field"
      And the file "content/about/index.md" contains 'text = "First"'

  Rule: Records are created, moved, renamed and deleted

    Scenario: A new record gets its ID from its title
      When the server is started in the site
      And I request "/admin/new?parent=/"
      Then the response status is 200
      When I post to "/admin/new?parent=/&model=page" with:
        | name  | value          |
        | _id   |                |
        | title | Hello, World!  |
      Then the response status is 303
      And the response header "location" is "/admin/edit?key=/hello-world"
      And the file "content/hello-world/index.md" is:
        """
        +++
        _created = 2026-11-30
        title = "Hello, World!"
        +++
        """
      When I request "/hello-world/"
      Then the response contains "<h1>Hello, World!</h1>"

    Scenario: The ID suggestion follows the title
      When the server is started in the site
      And I request "/admin/slug?title=Hello%2C%20World!&_id="
      Then the response contains 'name="_id" value="" placeholder="hello-world"'

    Scenario: A record that is not the parent's default model names its model
      Given the file "models/blog.toml":
        """
        [children]
        model = "post"

        [fields.title]
        type = "string"
        """
      And the file "models/post.toml":
        """
        [fields.title]
        type = "string"
        """
      And the file "content/blog/index.md":
        """
        +++
        _model = "blog"
        title = "Blog"
        +++
        """
      When the server is started in the site
      And I post to "/admin/new?parent=/blog&model=post" with:
        | name  | value |
        | _id   | one   |
        | title | One   |
      And I post to "/admin/new?parent=/blog&model=page" with:
        | name  | value |
        | _id   | two   |
        | title | Two   |
      Then the file "content/blog/one/index.md" is:
        """
        +++
        _created = 2026-11-30
        title = "One"
        +++
        """
      And the file "content/blog/two/index.md" is:
        """
        +++
        _model = "page"
        _created = 2026-11-30
        title = "Two"
        +++
        """

    Scenario Outline: A new record needs a free, valid ID
      When the server is started in the site
      And I post to "/admin/new?parent=/&model=page" with:
        | name  | value |
        | _id   | <id>  |
        | title | X     |
      Then the response status is 422
      And the response contains "<code>"

      Examples:
        | id     | code                         |
        | about  | motabhai::admin::exists      |
        | a/b    | motabhai::admin::invalid_id  |
        | .git   | motabhai::admin::invalid_id  |
        | a b    | motabhai::admin::invalid_id  |

    Scenario: A new record needs its required fields
      When the server is started in the site
      And I post to "/admin/new?parent=/&model=page" with:
        | name  | value |
        | _id   | blank |
        | title |       |
      Then the response status is 422
      And the response contains "motabhai::content::missing_field"
      And there is no file "content/blank"

    Scenario: Moving a record renames its directory, with what is inside it
      Given the file "content/about/team/index.md":
        """
        +++
        title = "Team"
        +++
        """
      And the file "content/about/photo.txt":
        """
        a photo
        """
      And the file "content/blog/index.md":
        """
        +++
        title = "Blog"
        +++
        """
      When the server is started in the site
      And I post to "/admin/move?key=/about" with:
        | name   | value |
        | parent | /blog |
        | _id    | us    |
      Then the response status is 303
      And the response header "location" is "/admin/edit?key=/blog/us"
      And the file "content/blog/us/team/index.md" exists
      And the file "content/blog/us/photo.txt" exists
      And there is no file "content/about"
      When I request "/blog/us/team/"
      Then the response status is 200
      When I request "/about/"
      Then the response status is 404

    Scenario: A record that relied on its old parent for its model keeps it
      Given the file "models/blog.toml":
        """
        [children]
        model = "post"

        [fields.title]
        type = "string"
        """
      And the file "models/post.toml":
        """
        [fields.title]
        type = "string"
        """
      And the file "content/blog/index.md":
        """
        +++
        _model = "blog"
        title = "Blog"
        +++
        """
      And the file "content/blog/one/index.md":
        """
        +++
        title = "One"
        +++
        """
      When the server is started in the site
      And I post to "/admin/move?key=/blog/one" with:
        | name   | value |
        | parent | /     |
        | _id    | one   |
      Then the response status is 303
      And the file "content/one/index.md" is:
        """
        +++
        _model = "post"
        title = "One"
        +++
        """

    Scenario Outline: Some moves are refused
      Given the file "content/about/team/index.md":
        """
        +++
        title = "Team"
        +++
        """
      When the server is started in the site
      And I post to "/admin/move?key=<key>" with:
        | name   | value    |
        | parent | <parent> |
        | _id    | <id>     |
      Then the response status is 422
      And the response contains "<code>"

      Examples:
        | key   | parent      | id    | code                          |
        | /about | /about/team | x    | motabhai::admin::invalid_move |
        | /about | /about     | x     | motabhai::admin::invalid_move |
        | /about/team | /     | about | motabhai::admin::exists       |
        | /     | /about      | x     | motabhai::admin::invalid_move |

    Scenario: Deleting a record removes its directory
      Given the file "content/about/team/index.md":
        """
        +++
        title = "Team"
        +++
        """
      When the server is started in the site
      And I request "/admin/delete?key=/about"
      Then the response contains "1 page under it"
      When I post to "/admin/delete?key=/about"
      Then the response status is 303
      And the response header "location" is "/admin/edit?key=/"
      And there is no file "content/about"
      When I request "/about/"
      Then the response status is 404

    Scenario: The root record cannot be deleted
      When the server is started in the site
      And I post to "/admin/delete?key=/"
      Then the response status is 422
      And the response contains "motabhai::admin::root"
      And the file "content/index.md" exists

    Scenario: Deleting a translation removes only its file
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"

        [alternatives.de]
        name = "Deutsch"
        """
      And the file "content/about/index.de.md":
        """
        +++
        title = "Über uns"
        +++
        """
      When the server is started in the site
      And I post to "/admin/delete?key=de:/about"
      Then the response status is 303
      And the response header "location" is "/admin/edit?key=/about"
      And there is no file "content/about/index.de.md"
      And the file "content/about/index.md" exists

  Rule: A new record starts from the admin bar, the chooser or the tree

    Background:
      Given the file "models/blog.toml":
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
      And the file "content/blog/index.md":
        """
        +++
        _model = "blog"
        title = "Blog"
        +++
        """
      And the file "content/blog/first/index.md":
        """
        +++
        title = "First"
        +++
        """

    Scenario Outline: Every admin page links to the chooser
      When the server is started in the site
      And I request "<page>"
      Then the response contains 'href="/admin/new"'

      Examples:
        | page                   |
        | /admin/                |
        | /admin/edit?key=/about |
        | /admin/new             |

    Scenario: The chooser has a shortcut for each record that names its children's model
      When the server is started in the site
      And I request "/admin/new"
      Then the response status is 200
      And the response contains '<a href="/admin/new?parent=/blog">New Post</a>'
      And the response contains "in Blog"

    Scenario: A shortcut opens the form with the children's model chosen
      When the server is started in the site
      And I request "/admin/new?parent=/blog"
      Then the response status is 200
      And the response contains "New page under Blog"
      And the response contains '<option value="post" selected>Post</option>'

    Scenario: Records with the same children's model each have a shortcut
      Given the file "content/news/index.md":
        """
        +++
        _model = "blog"
        title = "News"
        +++
        """
      When the server is started in the site
      And I request "/admin/new"
      Then the response contains '<a href="/admin/new?parent=/blog">New Post</a>'
      And the response contains '<a href="/admin/new?parent=/news">New Post</a>'
      And the response contains "in News"

    Scenario: A site whose models name no children's model has no shortcuts
      Given the file "models/blog.toml":
        """
        [fields.title]
        type = "string"
        """
      When the server is started in the site
      And I request "/admin/new"
      Then the response status is 200
      And the response does not contain "New Post"
      And the response does not contain 'class="shortcuts"'

    Scenario: The chooser offers every record that may have children as the parent
      When the server is started in the site
      And I request "/admin/new"
      Then the response contains '<form method="get" action="/admin/new"'
      And the response contains '<option value="/" selected>'
      And the response contains '<option value="/about">'
      And the response contains '<option value="/blog">'
      And the response does not contain '<option value="/blog/first">'

    Scenario: The tree links each record that may have children to its new record form
      When the server is started in the site
      And I request "/admin/"
      Then the response contains 'href="/admin/new?parent=/"'
      And the response contains 'href="/admin/new?parent=/blog"'
      And the response does not contain 'href="/admin/new?parent=/blog/first"'

    Scenario: Creating needs a parent
      When the server is started in the site
      And I post to "/admin/new" with:
        | name  | value |
        | _id   | lost  |
        | title | Lost  |
      Then the response status is 404
      And there is no file "content/lost"

    Scenario: A blog post is created from the chooser's shortcut
      When the server is started in the site
      And I request "/admin/new"
      Then the response contains '<a href="/admin/new?parent=/blog">New Post</a>'
      When I post to "/admin/new?parent=/blog&model=post" with:
        | name  | value       |
        | _id   |             |
        | title | Second post |
      Then the response status is 303
      And the response header "location" is "/admin/edit?key=/blog/second-post"
      And the file "content/blog/second-post/index.md" is:
        """
        +++
        _created = 2026-11-30
        title = "Second post"
        +++
        """

  Rule: Attachments are uploaded and deleted

    Scenario: An uploaded file becomes an attachment and is served
      When the server is started in the site
      And I upload a file named "hello.txt" containing "hi there" to "/admin/attachments?key=/about"
      Then the response status is 303
      And the response header "location" is "/admin/edit?key=/about#attachments"
      And the file "content/about/hello.txt" contains "hi there"
      When I request "/about/hello.txt"
      Then the response contains "hi there"
      When I request "/admin/edit?key=/about"
      Then the response contains '<a href="/about/hello.txt"'

    Scenario: Only the file's own name is used
      When the server is started in the site
      And I upload a file named "../../evil.txt" containing "x" to "/admin/attachments?key=/about"
      Then the response status is 303
      And the file "content/about/evil.txt" exists
      And there is no file "evil.txt"

    Scenario Outline: Names of content files are refused
      When the server is started in the site
      And I upload a file named "<name>" containing "x" to "/admin/attachments?key=/about"
      Then the response status is 422
      And the response contains "motabhai::admin::invalid_attachment"
      And the file "content/about/index.md" contains 'title = "About"'

      Examples:
        | name        |
        | index.md    |
        | index.de.md |
        | .hidden     |

    Scenario: A model without attachments refuses uploads
      Given the file "models/page.toml":
        """
        [fields.title]
        type = "string"

        [attachments]
        enabled = false
        """
      When the server is started in the site
      And I upload a file named "hello.txt" containing "x" to "/admin/attachments?key=/about"
      Then the response status is 422
      And the response contains "motabhai::content::attachments_not_allowed"
      And there is no file "content/about/hello.txt"

    Scenario: Deleting an attachment removes the file
      Given the file "content/about/hello.txt":
        """
        hi
        """
      When the server is started in the site
      And I post to "/admin/attachments/delete?key=/about" with:
        | name | value     |
        | name | hello.txt |
      Then the response status is 303
      And there is no file "content/about/hello.txt"

    Scenario: Only attachments can be deleted that way
      When the server is started in the site
      And I post to "/admin/attachments/delete?key=/about" with:
        | name | value    |
        | name | index.md |
      Then the response status is 422
      And the file "content/about/index.md" exists

  Rule: The media library lists every attachment

    Background:
      Given the image "content/about/team.png" of 40x30
      And the file "content/about/guide.pdf":
        """
        not really a pdf
        """
      And the file "content/about/data.bin":
        """
        1234567890
        """
      And the file "content/about/logo.svg":
        """
        <svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"/>
        """
      And the file "content/hello.txt":
        """
        hi
        """

    Scenario: Every attachment is listed with its page, type and size
      When the server is started in the site
      And I request "/admin/media"
      Then the response status is 200
      And the response contains "5 files"
      And the response contains "team.png"
      And the response contains "40 × 30"
      And the response contains "guide.pdf"
      And the response contains "hello.txt"
      And the response contains '<a href="/admin/edit?key=/about">About</a>'
      And the response contains "11 B"
      And the response contains "Copy Markdown for team.png"
      And the response contains 'data-copy="![team.png](team.png)"'
      And the response contains 'data-copy="[guide.pdf](guide.pdf)"'

    Scenario: The navigation and the palette lead to the library
      When the server is started in the site
      And I request "/admin/"
      Then the response contains '<a href="/admin/media"'
      When I request "/admin/search?q=media"
      Then the response contains "/admin/media"

    Scenario: A site without attachments says so
      When the file "content/about/team.png" is removed
      And the file "content/about/guide.pdf" is removed
      And the file "content/about/data.bin" is removed
      And the file "content/about/logo.svg" is removed
      And the file "content/hello.txt" is removed
      And the server is started in the site
      And I request "/admin/media"
      Then the response status is 200
      And the response contains "This site has no attachments yet."

    Scenario Outline: Filtering by kind
      When the server is started in the site
      And I request "/admin/media?kind=<kind>"
      Then the response contains "<shown>"
      And the response does not contain "<hidden>"

      Examples:
        | kind     | shown     | hidden    |
        | image    | team.png  | guide.pdf |
        | image    | logo.svg  | hello.txt |
        | document | guide.pdf | team.png  |
        | document | hello.txt | data.bin  |
        | other    | data.bin  | guide.pdf |

    Scenario: Filtering by name ignores case
      When the server is started in the site
      And I request "/admin/media?q=GUIDE"
      Then the response contains "guide.pdf"
      And the response contains "1 shown"
      And the response does not contain "team.png"

    Scenario: A filter that matches nothing says so
      When the server is started in the site
      And I request "/admin/media?q=zzz"
      Then the response contains "No file matches."

    Scenario Outline: Sorting
      When the server is started in the site
      And I request "/admin/media?sort=<sort>"
      Then the response lists "<first>" before "<second>"

      Examples:
        | sort | first     | second    |
        | name | data.bin  | guide.pdf |
        | name | hello.txt | team.png  |
        | size | team.png  | data.bin  |
        | size | guide.pdf | hello.txt |
        | page | data.bin  | hello.txt |

    Scenario: The list layout is a table
      When the server is started in the site
      And I request "/admin/media?view=list"
      Then the response contains '<table class="media-list">'
      And the response contains "team.png"

    Scenario: A page that reads an attachment is listed as using it
      Given the file "templates/page.html":
        """
        <body>{% for a in this.attachments %}{{ a.width }}{% endfor %}</body>
        """
      When the server is started in the site
      And I request "/admin/media?q=team"
      Then the response contains "Used by"
      And the response contains '<a href="/admin/edit?key=/about">About</a>'
      And the response contains "It is used by About."

    Scenario: An attachment no built page reads is not called unused
      When the server is started in the site
      And I request "/admin/media?q=guide"
      Then the response contains "Not referenced by any built page"
      And the response does not contain "Used by"

    Scenario: A raster image gets a thumbnail
      When the server is started in the site
      And I request "/admin/media/thumb?key=/about/team.png"
      Then the response status is 200
      And the response header "content-type" is "image/png"
      And the directory ".motabhai/previews" holds 1 file

    Scenario: A thumbnail is made once per content
      When the server is started in the site
      And I request "/admin/media/thumb?key=/about/team.png"
      And I request "/admin/media/thumb?key=/about/team.png"
      Then the directory ".motabhai/previews" holds 1 file

    Scenario: An SVG is served as it is
      When the server is started in the site
      And I request "/admin/media/thumb?key=/about/logo.svg"
      Then the response status is 200
      And the response header "content-type" is "image/svg+xml"
      And the response is a copy of "content/about/logo.svg"

    Scenario Outline: Anything else has no thumbnail
      When the server is started in the site
      And I request "/admin/media/thumb?key=<key>"
      Then the response status is 404

      Examples:
        | key              |
        | /about/guide.pdf |
        | /about/index.md  |
        | /about           |
        | /missing.png     |

    Scenario: An upload from the library returns to it
      When the server is started in the site
      And I upload a file named "new.txt" containing "fresh" to "/admin/attachments?key=/about&back=media"
      Then the response status is 303
      And the response header "location" is "/admin/media"
      And the file "content/about/new.txt" contains "fresh"

    Scenario: The upload form offers pages whose model takes attachments
      Given the file "models/plain.toml":
        """
        [attachments]
        enabled = false

        [fields.title]
        type = "string"
        """
      And the file "content/plain/index.md":
        """
        +++
        _model = "plain"
        title = "Plain"
        +++
        """
      When the server is started in the site
      And I request "/admin/media"
      Then the response contains 'data-action="/admin/attachments?key=/about&amp;back=media"'
      And the response does not contain "Plain (/plain)"

    Scenario: A delete from the library returns to it
      When the server is started in the site
      And I post to "/admin/attachments/delete?key=/about&back=media" with:
        | name | value     |
        | name | guide.pdf |
      Then the response status is 303
      And the response header "location" is "/admin/media"
      And there is no file "content/about/guide.pdf"

    Scenario: The edit page shows thumbnails, sizes and a copy button
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response contains '<img src="/admin/media/thumb?key=/about/team.png"'
      And the response contains "40 × 30"
      And the response contains 'data-copy="![team.png](team.png)"'

  Rule: Pages link to their forms, and forms preview their pages

    Scenario: Served pages have an edit button
      When the server is started in the site
      And I request "/about/"
      Then the response contains 'id="motabhai-edit" href="/admin/jump?url=/about/"'

    Scenario Outline: The edit button leads to the form of the record the page shows
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"

        [alternatives.de]
        name = "Deutsch"
        """
      And the file "content/about/hello.txt":
        """
        hi
        """
      When the server is started in the site
      And I request "/admin/jump?url=<url>"
      Then the response status is 303
      And the response header "location" is "<location>"

      Examples:
        | url                    | location                    |
        | /about/                | /admin/edit?key=/about      |
        | /de/about/             | /admin/edit?key=de:/about   |
        | /about/hello.txt       | /admin/edit?key=/about      |
        | /about/page/2/         | /admin/edit?key=/about      |
        | /nothing/here/         | /admin/edit?key=/           |

    Scenario: The edit button works under a base path
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"
        url = "https://example.com/repo/"
        """
      When the server is started in the site
      And I request "/repo/about/"
      Then the response contains 'href="/admin/jump?url=/about/"'
      When I request "/admin/edit?key=/about"
      Then the response contains '<iframe src="/repo/about/"'

    Scenario: The form previews the page beside it
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response contains '<iframe src="/about/"'

    Scenario: A hidden record has no preview
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        _hidden = true
        +++
        """
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response does not contain "<iframe"

    Scenario: Saving reloads the preview
      When the server is started in the site
      And I request "/about/"
      And I listen for reload events
      And I post to "/admin/edit?key=/about" with:
        | name  | value   |
        | title | Changed |
      Then a reload event arrives
      When I request "/about/"
      Then the response contains "<h1>Changed</h1>"

  Rule: The form previews the draft while it is typed

    Scenario: The edit form says where its drafts are previewed
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response contains 'data-preview="/admin/preview?key=/about"'
      And the response contains 'data-view-choice="split"'
      And the response contains 'data-view-choice="editor"'
      And the response contains 'data-view-choice="preview"'

    Scenario: A hidden record's form previews nothing
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        _hidden = true
        +++
        """
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response does not contain "data-preview"
      And the response does not contain "data-view-choice"

    Scenario: The new record form previews nothing
      When the server is started in the site
      And I request "/admin/new?parent=/"
      Then the response does not contain "data-preview"
      And the response does not contain "<iframe"

    Scenario: A draft is rendered as its page without being saved
      When the server is started in the site
      And I post to "/admin/preview?key=/about" with:
        | name  | value          |
        | title | Drafted        |
        | body  | Some *words*.  |
      Then the response status is 200
      And the response header "content-type" is "text/html; charset=utf-8"
      And the response header "cache-control" is "no-store"
      And the response contains "<h1>Drafted</h1>"
      And the response contains "<em>words</em>"
      And the file "content/about/index.md" contains 'title = "About"'
      And the file "content/about/index.md" does not contain "words"
      When I request "/about/"
      Then the response contains "<h1>About</h1>"

    Scenario: A draft that changes nothing is the page as it is
      When the server is started in the site
      And I post to "/admin/preview?key=/about" with:
        | name  | value |
        | title | About |
      Then the response status is 200
      And the response contains "<h1>About</h1>"

    Scenario: A preview does not rebuild the site
      When the server is started in the site
      And I request "/about/"
      And I listen for reload events
      And I post to "/admin/preview?key=/about" with:
        | name  | value   |
        | title | Drafted |
      Then the response status is 200
      And no reload event arrives within 1 second

    Scenario: A preview has no reload script and no edit button
      When the server is started in the site
      And I post to "/admin/preview?key=/about" with:
        | name  | value   |
        | title | Drafted |
      Then the response does not contain "EventSource"
      And the response does not contain "motabhai-edit"

    Scenario: Links in a preview are based on the page's URL
      When the server is started in the site
      And I post to "/admin/preview?key=/about" with:
        | name  | value   |
        | title | Drafted |
      Then the response contains '<base href="/about/"><body>'

    Scenario: The base of a preview goes into the page's head
      Given the file "templates/page.html":
        """
        <!doctype html>
        <html lang="en">
        <head>
        <title>{{ this.title }}</title>
        </head>
        <body><h1>{{ this.title }}</h1></body>
        </html>
        """
      When the server is started in the site
      And I post to "/admin/preview?key=/about" with:
        | name  | value   |
        | title | Drafted |
      Then the response contains '<head><base href="/about/">'
      And the response contains "<title>Drafted</title>"

    Scenario: The base of a preview is under the site's base path
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"
        url = "https://example.com/repo/"
        """
      When the server is started in the site
      And I post to "/admin/preview?key=/about" with:
        | name  | value   |
        | title | Drafted |
      Then the response contains '<base href="/repo/about/">'

    Scenario: The base of a preview follows a drafted slug
      When the server is started in the site
      And I post to "/admin/preview?key=/about" with:
        | name  | value    |
        | title | About    |
        | _slug | about-us |
      Then the response contains '<base href="/about-us/">'

    Scenario: A preview links to the stylesheet the last build made
      Given the file "assets/css/main.css":
        """
        body { color: teal; }
        """
      And the file "templates/page.html":
        """
        <head><link rel="stylesheet" href="{{ 'css/main.css' | asseturl }}"></head>
        <body><h1>{{ this.title }}</h1></body>
        """
      When the server is started in the site
      And I post to "/admin/preview?key=/about" with:
        | name  | value   |
        | title | Drafted |
      Then the response status is 200
      And the response contains "<h1>Drafted</h1>"
      And the response links to the stylesheet that "/about/" links to

    Scenario: A drafted flow block is rendered with its template
      Given the file "flowblocks/quote.toml":
        """
        [fields.quote]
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

        [fields.content]
        type = "flow"
        """
      And the file "templates/page.html":
        """
        <body><h1>{{ this.title }}</h1>{{ this.content }}</body>
        """
      When the server is started in the site
      And I post to "/admin/preview?key=/about" with:
        | name             | value        |
        | title            | About        |
        | content          |              |
        | content.0._block | quote        |
        | content.0.quote  | Stay curious |
      Then the response status is 200
      And the response contains "<blockquote>Stay curious</blockquote>"
      And the file "content/about/index.md" does not contain "curious"

    Scenario: Other records are seen as the draft has them
      Given the file "templates/page.html":
        """
        <body><h1>{{ this.title }}</h1>{% for child in site.root.children %}<a href="{{ child | url }}">{{ child.title }}</a>{% endfor %}</body>
        """
      When the server is started in the site
      And I post to "/admin/preview?key=/about" with:
        | name  | value    |
        | title | Drafted  |
        | _slug | about-us |
      Then the response contains '<a href="/about-us/">Drafted</a>'

    Scenario: A translation's draft falls back to the primary language
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"

        [alternatives.de]
        name = "Deutsch"
        """
      When the server is started in the site
      And I post to "/admin/preview?key=de:/about" with:
        | name  | value        |
        | title |              |
        | body  | Auf Deutsch. |
      Then the response status is 200
      And the response contains "<h1>About</h1>"
      And the response contains "Auf Deutsch."
      And the response contains '<base href="/de/about/">'
      And there is no file "content/about/index.de.md"

    Scenario: A translation's preview shows the primary language's draft fields
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"

        [alternatives.de]
        name = "Deutsch"
        """
      And the file "templates/page.html":
        """
        <body><h1>{{ this.title }}</h1>{% for a in this.alternatives %}<i>{{ site.get("/about", a.alt).title }}</i>{% endfor %}</body>
        """
      When the server is started in the site
      And I post to "/admin/preview?key=/about" with:
        | name  | value   |
        | title | Drafted |
      Then the response contains "<i>Drafted</i><i>Drafted</i>"

    Scenario: Input a save would refuse has no preview, and says why
      When the server is started in the site
      And I post to "/admin/preview?key=/about" with:
        | name  | value |
        | title |       |
      Then the response status is 422
      And the response header "content-type" is "application/json"
      And the response contains '"field":"title"'
      And the response contains '"code":"motabhai::content::missing_field"'
      And the response contains "required field `title` is missing"

    Scenario: A draft the site could not be built with has no preview
      Given the file "content/team/index.md":
        """
        +++
        title = "Team"
        +++
        """
      When the server is started in the site
      And I post to "/admin/preview?key=/about" with:
        | name  | value |
        | title | About |
        | _slug | team  |
      Then the response status is 422
      And the response contains "motabhai::content::duplicate_url"

    Scenario: A draft its template cannot render has no preview
      When the server is started in the site
      And I post to "/admin/preview?key=/about" with:
        | name      | value        |
        | title     | About        |
        | _template | missing.html |
      Then the response status is 422
      And the response contains "motabhai::template::not_found"

    Scenario: A draft that hides the record has no preview
      When the server is started in the site
      And I post to "/admin/preview?key=/about" with:
        | name    | value |
        | title   | About |
        | _hidden | true  |
      Then the response status is 422
      And the response contains "motabhai::admin::no_preview"

    Scenario: A hidden record has no draft preview either
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        _hidden = true
        +++
        """
      When the server is started in the site
      And I post to "/admin/preview?key=/about" with:
        | name  | value   |
        | title | Drafted |
      Then the response status is 404
      And the response contains "motabhai::admin::no_preview"

    Scenario: There is no preview of a record that does not exist
      When the server is started in the site
      And I post to "/admin/preview?key=/nothing" with:
        | name  | value   |
        | title | Drafted |
      Then the response status is 404
      And the response contains "motabhai::admin::not_found"

    Scenario: A preview is refused from another site
      When the server is started in the site
      And I post to "/admin/preview?key=/about" from the origin "http://evil.example" with:
        | name  | value   |
        | title | Drafted |
      Then the response status is 403

  Rule: The search finds pages and actions

    `/admin/search?q=` answers the command palette: the pages whose title,
    ID or path match, best matches first, and the actions (screens, "New
    <model>" shortcuts, "View site", the theme) whose name matches. With
    `page=` naming a record it also offers that page's own actions. With no
    query it lists the actions only: the palette adds the pages recently
    visited, which the browser remembers.

    Background:
      Given the file "models/blog.toml":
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
      And the file "content/blog/index.md":
        """
        +++
        _model = "blog"
        title = "Blog"
        +++
        """
      And the file "content/blog/first/index.md":
        """
        +++
        title = "First"
        +++
        """

    Scenario Outline: Pages are found by title, ID and path, in any case
      Given the file "content/blog/second/index.md":
        """
        +++
        title = "Another one"
        +++
        """
      When the server is started in the site
      And I request "/admin/search?q=<query>"
      Then the response status is 200
      And the response contains 'href="/admin/edit?key=/blog/<found>"'
      And the response does not contain 'href="/admin/edit?key=/blog/<other>"'

      Examples:
        | query      | found  | other  |
        | first      | first  | second |
        | FIRST      | first  | second |
        | another    | second | first  |
        | ANOTHER    | second | first  |
        | sec        | second | first  |
        | /blog/sec  | second | first  |

    Scenario: A result shows the page's title, path and model
      When the server is started in the site
      And I request "/admin/search?q=first"
      Then the response contains '<span class="result-title">First</span>'
      And the response contains '<code>/blog/first</code> · Post'


    Scenario: An exact match comes before a prefix, a word and a substring
      Given the file "content/a-blog-diary/index.md":
        """
        +++
        title = "My blog diary"
        +++
        """
      And the file "content/blogging/index.md":
        """
        +++
        title = "Blogging tips"
        +++
        """
      And the file "content/ablog/index.md":
        """
        +++
        title = "Ablog"
        +++
        """
      When the server is started in the site
      And I request "/admin/search?q=blog"
      Then the response lists 'key=/blog"' before 'key=/blogging"'
      And the response lists 'key=/blogging"' before 'key=/a-blog-diary"'
      And the response lists 'key=/a-blog-diary"' before 'key=/ablog"'

    Scenario: A title match comes before a path match
      Given the file "content/guides/index.md":
        """
        +++
        title = "Guides"
        +++
        """
      And the file "content/guides/setup/index.md":
        """
        +++
        title = "Setup"
        +++
        """
      When the server is started in the site
      And I request "/admin/search?q=guides"
      Then the response lists 'key=/guides"' before 'key=/guides/setup"'

    Scenario: Hidden pages are found and marked
      Given the file "content/blog/draft/index.md":
        """
        +++
        title = "Draft"
        _hidden = true
        +++
        """
      When the server is started in the site
      And I request "/admin/search?q=draft"
      Then the response contains 'href="/admin/edit?key=/blog/draft"'
      And the response contains '<span class="tag">hidden</span>'

    Scenario: A translation is found by its own title and opens in its language
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"

        [alternatives.de]
        name = "Deutsch"
        """
      And the file "content/blog/first/index.de.md":
        """
        +++
        title = "Erster Beitrag"
        +++
        """
      When the server is started in the site
      And I request "/admin/search?q=beitrag"
      Then the response contains 'href="/admin/edit?key=de:/blog/first"'
      And the response contains '<span class="tag">de</span>'
      And the response does not contain 'href="/admin/edit?key=/blog/first"'
      When I request "/admin/search?q=first"
      Then the response contains 'href="/admin/edit?key=/blog/first"'
      And the response does not contain 'href="/admin/edit?key=de:/blog/first"'

    Scenario: A page that is not translated is not offered in that language
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"

        [alternatives.de]
        name = "Deutsch"
        """
      When the server is started in the site
      And I request "/admin/search?q=about"
      Then the response contains 'href="/admin/edit?key=/about"'
      And the response does not contain "de:/about"

    Scenario: A query that matches nothing says so
      When the server is started in the site
      And I request "/admin/search?q=zebra"
      Then the response status is 200
      And the response contains "Nothing matches"
      And the response does not contain 'role="option"'

    Scenario: Many matches are cut off, with a note saying so
      Given a generated blog with 150 posts
      When the server is started in the site
      And I request "/admin/search?q=post"
      Then the response contains 'href="/admin/edit?key=/blog/post-0001"'
      And the response does not contain 'href="/admin/edit?key=/blog/post-0150"'
      And the response contains "Showing 20 of 150 pages"

    Scenario: A search with no query lists the actions and no pages
      When the server is started in the site
      And I request "/admin/search?q="
      Then the response status is 200
      And the response contains '<span class="result-title">New page</span>'
      And the response contains '<span class="result-title">Pages</span>'
      And the response contains '<span class="result-title">Themes</span>'
      And the response does not contain 'href="/admin/edit?key='

    Scenario: A search with no query parameter at all is the same
      When the server is started in the site
      And I request "/admin/search"
      Then the response status is 200
      And the response contains '<span class="result-title">New page</span>'

    Scenario Outline: The actions are found by name
      When the server is started in the site
      And I request "/admin/search?q=<query>"
      Then the response contains 'result-title"><title>'
      And the response contains '<target>'

      Examples:
        | query  | title        | target                           |
        | themes | Themes       | href="/admin/themes"             |
        | THEME  | Themes       | href="/admin/themes"             |
        | theme  | Switch theme | data-command="toggle-theme"      |
        | view   | View site    | href="/"                         |
        | new    | New page     | href="/admin/new"                |
        | pages  | Pages        | href="/admin/pages"              |
        | short  | Keyboard shortcuts | data-command="shortcuts"   |

    Scenario: A model that names its children's model has a shortcut for new pages
      When the server is started in the site
      And I request "/admin/search?q=new"
      Then the response contains '<span class="result-title">New Post</span>'
      And the response contains 'href="/admin/new?parent=/blog"'
      And the response contains "in Blog"

    Scenario: Actions that go somewhere are links, and the others are buttons
      When the server is started in the site
      And I request "/admin/search?q=theme"
      Then the response contains '<button type="button" class="result-link" data-result data-command="toggle-theme">'
      When I request "/admin/search?q=themes"
      Then the response contains '<a class="result-link" data-result href="/admin/themes">'

    Scenario: The page being edited offers its own actions
      When the server is started in the site
      And I request "/admin/search?q=&page=/blog/first"
      Then the response contains '<span class="result-title">View page</span>'
      And the response contains 'href="/blog/first/"'
      And the response contains '<span class="result-title">Move or rename</span>'
      And the response contains 'href="/admin/move?key=/blog/first"'
      And the response contains '<span class="result-title">Delete</span>'
      And the response contains 'href="/admin/delete?key=/blog/first"'
      And the response does not contain "Add child"

    Scenario: A page that may have children offers to add one
      When the server is started in the site
      And I request "/admin/search?q=&page=/blog"
      Then the response contains '<span class="result-title">Add child</span>'
      And the response contains 'href="/admin/new?parent=/blog"'

    Scenario: A page's actions are filtered by the query too
      When the server is started in the site
      And I request "/admin/search?q=move&page=/blog/first"
      Then the response contains '<span class="result-title">Move or rename</span>'
      And the response does not contain '<span class="result-title">Delete</span>'

    Scenario: A page's actions come before everything else
      When the server is started in the site
      And I request "/admin/search?q=&page=/blog/first"
      Then the response lists "Move or rename" before "New page"

    Scenario: The home page cannot be moved or deleted, and a hidden page has nothing to view
      Given the file "content/blog/draft/index.md":
        """
        +++
        title = "Draft"
        _hidden = true
        +++
        """
      When the server is started in the site
      And I request "/admin/search?q=&page=/"
      Then the response contains '<span class="result-title">Add child</span>'
      And the response does not contain "Move or rename"
      And the response does not contain '<span class="result-title">Delete</span>'
      When I request "/admin/search?q=&page=/blog/draft"
      Then the response contains '<span class="result-title">Delete</span>'
      And the response does not contain "View page"

    Scenario: A translation's actions act on that translation
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"

        [alternatives.de]
        name = "Deutsch"
        """
      And the file "content/blog/first/index.de.md":
        """
        +++
        title = "Erster Beitrag"
        +++
        """
      When the server is started in the site
      And I request "/admin/search?q=&page=de:/blog/first"
      Then the response contains 'href="/admin/delete?key=de:/blog/first"'
      And the response does not contain "Move or rename"
      And the response does not contain "Add child"

    Scenario: A page that does not exist has no actions, and is not an error
      When the server is started in the site
      And I request "/admin/search?q=&page=/nothing"
      Then the response status is 200
      And the response contains '<span class="result-title">New page</span>'
      And the response does not contain "Move or rename"

    Scenario: Names in results are escaped
      Given the file "content/script/index.md":
        """
        +++
        title = "<b>Bold</b> & co"
        +++
        """
      When the server is started in the site
      And I request "/admin/search?q=bold"
      Then the response contains "&lt;b&gt;Bold&lt;/b&gt; &amp; co"
      And the response does not contain "<b>Bold</b>"

    Scenario: A site that does not load is an error, which the palette reports
      Given the file "content/about/index.md":
        """
        +++
        titel = "About"
        +++
        """
      When the server is started in the site
      And I request "/admin/search?q=theme"
      Then the response status is 500

    Scenario Outline: Every admin page carries the palette and its shortcuts
      When the server is started in the site
      And I request "<page>"
      Then the response contains '<dialog class="palette" data-palette'
      And the response contains 'data-search="/admin/search"'
      And the response contains 'data-palette-open'
      And the response contains '<dialog class="dialog" data-shortcuts-dialog'

      Examples:
        | page                   |
        | /admin/                |
        | /admin/edit?key=/about |
        | /admin/new             |
        | /admin/themes          |

    Scenario: The edit page tells the palette which page it is
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response contains 'data-page-key="/about"'
      And the response contains 'data-page-title="About"'
      When I request "/admin/themes"
      Then the response does not contain "data-page-key"

    Scenario: The search is for this machine only
      When the server is started in the site
      And I request "/admin/search?q=about" with the host "evil.example"
      Then the response status is 403

  Rule: Several pages are deleted, hidden or unhidden at once

    Background:
      Given the file "models/page.toml":
        """
        [fields.title]
        type = "string"

        [fields.body]
        type = "markdown"
        body = true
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
      And the file "content/about/team/index.md":
        """
        +++
        title = "Team"
        +++
        """
      And the file "content/about/team/photo.txt":
        """
        a photo
        """
      And the file "content/blog/index.md":
        """
        +++
        title = "Blog"
        _hidden = false
        +++

        Body text.
        """

    Scenario: The Pages screen has what dragging, renaming and selecting need
      When the server is started in the site
      And I request "/admin/pages"
      Then the response contains 'data-drag-key="/about/team"'
      And the response contains 'data-drag-id="team"'
      And the response contains 'data-drop-key="/about"'
      And the response contains 'data-url="/about/team/"'
      And the response contains 'data-pages="2" data-attachments="1"'
      And the response contains 'value="/blog"'
      And the response does not contain 'data-drag-key="/"'
      When I request "/admin/edit?key=/about/team"
      Then the response contains 'draggable="true" data-drag-key="/about/team"'

    Scenario: Deleting removes each page with what is under it
      When the server is started in the site
      And I post to "/admin/bulk" with:
        | name   | value  |
        | action | delete |
        | key    | /about |
        | key    | /blog  |
      Then the response status is 200
      And the response header "content-type" is "application/json"
      And the response contains '"done":["/about","/blog"]'
      And the response contains '"refused":[]'
      And there is no file "content/about"
      And there is no file "content/blog"
      And the file "content/index.md" exists

    Scenario: A page whose ancestor is also deleted is skipped, not refused
      When the server is started in the site
      And I post to "/admin/bulk" with:
        | name   | value       |
        | action | delete      |
        | key    | /about/team |
        | key    | /about      |
      Then the response status is 200
      And the response contains '"done":["/about"]'
      And the response contains '"skipped":["/about/team"]'
      And the response contains '"refused":[]'
      And there is no file "content/about"

    Scenario: Hiding writes only _hidden
      When the server is started in the site
      And I post to "/admin/bulk" with:
        | name   | value |
        | action | hide  |
        | key    | /blog |
        | key    | /about |
      Then the response status is 200
      And the response contains '"done":["/about","/blog"]'
      And the file "content/blog/index.md" is:
        """
        +++
        title = "Blog"
        _hidden = true
        +++

        Body text.
        """
      And the file "content/about/index.md" is:
        """
        +++
        _hidden = true
        title = "About"
        +++
        """

    Scenario: Unhiding sets _hidden to false
      Given the file "content/blog/index.md":
        """
        +++
        title = "Blog"
        _hidden = true
        +++
        """
      When the server is started in the site
      And I post to "/admin/bulk" with:
        | name   | value  |
        | action | unhide |
        | key    | /blog  |
      Then the response status is 200
      And the response contains '"done":["/blog"]'
      And the file "content/blog/index.md" is:
        """
        +++
        title = "Blog"
        _hidden = false
        +++
        """

    Scenario Outline: The home page is refused, and the others still go ahead
      When the server is started in the site
      And I post to "/admin/bulk" with:
        | name   | value    |
        | action | <action> |
        | key    | /        |
        | key    | /blog    |
        | key    | /nope    |
      Then the response status is 200
      And the response contains '"done":["/blog"]'
      And the response contains 'The home page cannot be changed this way.'
      And the response contains 'There is no page'
      And the file "content/index.md" exists

      Examples:
        | action |
        | delete |
        | hide   |
        | unhide |

    Scenario Outline: A bulk action needs a known action and a page
      When the server is started in the site
      And I post to "/admin/bulk" with:
        | name   | value    |
        | action | <action> |
        | key    | <key>    |
      Then the response status is 422

      Examples:
        | action | key   |
        | fly    | /blog |
        | hide   |       |
        |        | /blog |

  Rule: Databags are listed, edited, created and deleted

    Background:
      Given the file "databags/menu.toml":
        """
        # The main menu.
        title = "Main"

        [[items]]
        label = "About"
        """
      And the file "databags/social.toml":
        """
        twitter = "motabhai"
        """
      And the file "templates/page.html":
        """
        <body><h1>{{ this.title }}</h1><nav>{{ bag("menu.title") }}</nav></body>
        """

    Scenario: The databags are listed with their top-level keys
      When the server is started in the site
      And I request "/admin/databags"
      Then the response status is 200
      And the response contains 'href="/admin/databags/edit?name=menu"'
      And the response contains "<code>title</code> <code>items</code>"
      And the response contains "<code>twitter</code>"
      And the response lists "menu" before "social"

    Scenario: The navigation and the palette lead to the databags
      When the server is started in the site
      And I request "/admin/"
      Then the response contains '<a href="/admin/databags"'
      When I request "/admin/search?q=databags"
      Then the response contains "/admin/databags"
      When I request "/admin/databags"
      Then the response contains '<a href="/admin/databags" aria-current="page"'

    Scenario: A site without databags says so
      When the file "databags/menu.toml" is removed
      And the file "databags/social.toml" is removed
      And the server is started in the site
      And I request "/admin/databags"
      Then the response status is 200
      And the response contains "This site has no databags yet."

    Scenario: A databag that is not valid TOML is listed with its error
      Given the file "databags/broken.toml":
        """
        title = 
        """
      When the server is started in the site
      And I request "/admin/databags"
      Then the response contains "Not valid TOML"

    Scenario: The editor shows the file as it is on disk
      When the server is started in the site
      And I request "/admin/databags/edit?name=menu"
      Then the response status is 200
      And the response contains 'data-editor="toml"'
      And the response contains "# The main menu."
      And the response contains "label = "
      And the response contains "About"
      And the response contains 'bag("menu")'

    Scenario: Saving writes exactly what was typed and the pages that use the bag rebuild
      When the server is started in the site
      And I request "/"
      Then the response contains "<nav>Main</nav>"
      When I post to "/admin/databags/edit?name=menu" with:
        | name | value                                  |
        | text | # Kept.\ntitle = 'Primary'          |
      Then the response status is 303
      And the response header "location" is "/admin/databags/edit?name=menu&saved"
      And the file "databags/menu.toml" contains "# Kept."
      And the file "databags/menu.toml" contains "title = 'Primary'"
      When I request "/"
      Then the response contains "<nav>Primary</nav>"

    Scenario: A save keeps comments and the order of what was not touched
      When the server is started in the site
      And I post to "/admin/databags/edit?name=menu" with:
        | name | value                                                                  |
        | text | # The main menu.\ntitle = 'Main'\n\n[[items]]\nlabel = 'About us'\n  |
      Then the response status is 303
      And the file "databags/menu.toml" contains "# The main menu."
      And the file "databags/menu.toml" contains "label = 'About us'"

    Scenario: Text that is not valid TOML is refused and shown again with the error's line
      When the server is started in the site
      And I post to "/admin/databags/edit?name=menu" with:
        | name | value                          |
        | text | title = 'Main'\nbad line here |
      Then the response status is 422
      And the response contains "motabhai::admin::invalid_databag"
      And the response contains "Line 2, column"
      And the response contains 'data-error-line="2"'
      And the response contains "bad line here"
      And the response contains "Nothing was saved."
      And the file "databags/menu.toml" contains "# The main menu."
      And the file "databags/menu.toml" does not contain "bad line"

    Scenario: A databag that does not exist cannot be edited or saved
      When the server is started in the site
      And I request "/admin/databags/edit?name=nope"
      Then the response status is 404
      When I post to "/admin/databags/edit?name=nope" with:
        | name | value       |
        | text | a = 'b'    |
      Then the response status is 404
      And there is no file "databags/nope.toml"

    Scenario Outline: Names that are not plain file names are refused
      When the server is started in the site
      And I post to "/admin/databags" with:
        | name | value  |
        | name | <name> |
      Then the response status is 422
      And the response contains "motabhai::admin::invalid_databag"
      And there is no file "databags/<name>.toml"

      Examples:
        | name       |
        | ../config  |
        | a/b        |
        | .hidden    |
        | a.b        |
        | with space |

    Scenario Outline: Reading, saving and deleting refuse a name that leaves databags/
      When the server is started in the site
      And I request "/admin/databags/edit?name=<name>"
      Then the response status is 404
      When I post to "/admin/databags/edit?name=<name>" with:
        | name | value |
        | text | a = 1 |
      Then the response status is 404
      When I post to "/admin/databags/delete?name=<name>"
      Then the response status is 404
      And the file "motabhai.toml" exists

      Examples:
        | name           |
        | ../motabhai    |
        | ..%2Fmotabhai  |
        | %2E%2E         |

    Scenario: A new databag is created empty and opens in the editor
      When the server is started in the site
      And I post to "/admin/databags" with:
        | name | value |
        | name | links |
      Then the response status is 303
      And the response header "location" is "/admin/databags/edit?name=links&created"
      And the file "databags/links.toml" exists
      When I request "/admin/databags/edit?name=links&created"
      Then the response contains "Created the databag links."

    Scenario: A new databag may be typed with its extension
      When the server is started in the site
      And I post to "/admin/databags" with:
        | name | value      |
        | name | links.toml |
      Then the response status is 303
      And the file "databags/links.toml" exists

    Scenario: A name that is taken is refused and nothing is overwritten
      When the server is started in the site
      And I post to "/admin/databags" with:
        | name | value |
        | name | menu  |
      Then the response status is 422
      And the response contains "There is already a databag"
      And the file "databags/menu.toml" contains "# The main menu."

    Scenario: The first databag creates the directory
      When the file "databags/menu.toml" is removed
      And the file "databags/social.toml" is removed
      And the directory "databags" is removed
      And the server is started in the site
      And I post to "/admin/databags" with:
        | name | value |
        | name | menu  |
      Then the response status is 303
      And the file "databags/menu.toml" exists

    Scenario: Deleting asks first and names the templates that call the bag
      Given the file "templates/footer.html":
        """
        {{ bag('menu').items }}
        """
      When the server is started in the site
      And I request "/admin/databags/delete?name=menu"
      Then the response status is 200
      And the response contains "templates/page.html"
      And the response contains "templates/footer.html"
      And the file "databags/menu.toml" exists

    Scenario: A databag no template calls says so
      When the server is started in the site
      And I request "/admin/databags/delete?name=social"
      Then the response contains 'No template calls <code>bag("social")</code>'

    Scenario: A databag whose name only starts like another's is not counted as used
      Given the file "databags/men.toml":
        """
        a = 1
        """
      When the server is started in the site
      And I request "/admin/databags/delete?name=men"
      Then the response contains "No template calls"

    Scenario: The theme's templates are searched too
      When the file "motabhai.toml" now contains:
        """
        [project]
        name = "Test"
        theme = "plain"
        """
      And the file "themes/plain/templates/page.html" now contains:
        """
        <body>{{ bag("social.twitter") }}</body>
        """
      And the server is started in the site
      And I request "/admin/databags/delete?name=social"
      Then the response contains "themes/plain/templates/page.html"

    Scenario: Confirming deletes the file and lists the rest
      When the server is started in the site
      And I post to "/admin/databags/delete?name=social"
      Then the response status is 303
      And the response header "location" is "/admin/databags?deleted=social"
      And there is no file "databags/social.toml"
      When I request "/admin/databags?deleted=social"
      Then the response contains "Deleted the databag social."
      And the response does not contain 'name=social"'

    Scenario: The databag screens refuse another site's forms
      When the server is started in the site
      And I post to "/admin/databags/delete?name=menu" from the origin "https://evil.example" with:
        | name | value |
      Then the response status is 403
      And the file "databags/menu.toml" exists

  Rule: A whole cycle needs no file editing

    Scenario: Create, edit, upload, preview and delete a page through the admin
      When the server is started in the site
      And I request "/admin/"
      Then the response contains 'href="/admin/new"><svg'
      When I request "/admin/new"
      Then the response contains '<option value="/" selected>'
      When I request "/admin/new?parent=/"
      Then the response contains "New page under Home"
      When I post to "/admin/new?parent=/&model=page" with:
        | name  | value       |
        | _id   |             |
        | title | Summer trip |
      Then the response status is 303
      And the response header "location" is "/admin/edit?key=/summer-trip"
      When I request "/admin/edit?key=/summer-trip"
      Then the response contains '<iframe src="/summer-trip/"'
      When I request "/summer-trip/"
      Then the response contains "<h1>Summer trip</h1>"
      And the response contains 'href="/admin/jump?url=/summer-trip/"'
      When I upload a file named "notes.txt" containing "pack light" to "/admin/attachments?key=/summer-trip"
      And I post to "/admin/edit?key=/summer-trip" with:
        | name  | value                                |
        | title | Summer trip 2026                     |
        | body  | See [the notes](notes.txt).          |
      Then the response status is 303
      When I request "/summer-trip/"
      Then the response contains "<h1>Summer trip 2026</h1>"
      And the response contains 'href="/summer-trip/notes.txt"'
      When I request "/summer-trip/notes.txt"
      Then the response contains "pack light"
      When I post to "/admin/delete?key=/summer-trip"
      Then the response status is 303
      And there is no file "content/summer-trip"
      When I request "/summer-trip/"
      Then the response status is 404
      When I request "/admin/pages"
      Then the response does not contain "Summer trip"

  # New steps for the writing layout rules:
  # (none: this file reuses existing steps only, including
  # `the response lists {string} before {string}` for order.)
  #
  # Markup the rules below rely on:
  #   - `data-writing` on the element with class `split` (writing layout only)
  #   - the title: `<input ... name="title" ... class="doc-title"` with a
  #     visually hidden `<label for="in-title"`, and placeholder "Untitled"
  #     unless the model's `default` for the title is set, which is the
  #     placeholder as in the form layout
  #   - `<details class="panel properties">` with
  #     `<summary>Properties <span class="count">N</span></summary>`, and
  #     `<details class="panel properties" open>` when a field inside has a problem
  #   - the body wrapper `class="field field-markdown doc-body"`

  # spec: admin-writing-layout/Which records get the writing layout
  Rule: Which records get the writing layout

    Scenario: A post is edited as a document
      Given the file "models/page.toml":
        """
        [fields.title]
        type = "string"
        required = true

        [fields.body]
        type = "markdown"
        body = true
        """
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response status is 200
      And the response contains "data-writing"

    Scenario: A model without a body keeps the form
      Given the file "models/page.toml":
        """
        [fields.title]
        type = "string"
        required = true

        [fields.summary]
        type = "text"
        """
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response status is 200
      And the response does not contain "data-writing"
      And the response does not contain "doc-title"

    Scenario: A model whose title is not a string keeps the form
      Given the file "models/page.toml":
        """
        [fields.title]
        type = "markdown"

        [fields.body]
        type = "markdown"
        body = true
        """
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response status is 200
      And the response does not contain "data-writing"
      And the response does not contain "doc-title"

    Scenario: A translation gets the writing layout too
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"

        [alternatives.de]
        name = "Deutsch"
        """
      When the server is started in the site
      And I request "/admin/edit?key=de:/about"
      Then the response status is 200
      And the response contains "data-writing"
      And the response contains 'class="doc-title"'

    Scenario: A notebook post is edited as a document
      Given the file "models/page.toml":
        """
        [model]
        formats = ["markdown", "notebook"]

        [fields.title]
        type = "string"
        required = true

        [fields.body]
        type = "markdown"
        body = true
        """
      And the notebook "content/about/index.ipynb" with the cells:
        | kind     | source |
        | markdown | Hello  |
      And the notebook "content/about/index.ipynb" with the metadata:
        """
        {"title": "About"}
        """
      When the file "content/about/index.md" is removed
      And the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response status is 200
      And the response contains "data-writing"
      And the response contains 'class="doc-title"'
      And the response contains 'name="_cells"'

    Scenario: The New page form keeps the form layout
      When the server is started in the site
      And I request "/admin/new?parent=/&model=page"
      Then the response status is 200
      And the response contains 'name="title"'
      And the response does not contain "data-writing"
      And the response does not contain "doc-title"
      And the response does not contain "properties"

  # spec: admin-writing-layout/The title is edited as a heading
  Rule: The title is edited as a heading

    Scenario: The title is an input with a label that is not shown
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response status is 200
      And the response contains 'name="title"'
      And the response contains 'class="doc-title"'
      And the response contains 'value="About"'
      And the response contains '<label for="in-title"'

    Scenario: The title's description is shown after the input
      Given the file "models/page.toml":
        """
        [fields.title]
        type = "string"
        description = "Shown in the browser tab."

        [fields.body]
        type = "markdown"
        body = true
        """
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response contains '<p class="help" id="help-title">Shown in the browser tab.</p>'
      And the response contains 'aria-describedby="help-title"'
      And the response lists 'class="doc-title"' before 'id="help-title"'

    Scenario: A title without a description has no help text
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response does not contain 'id="help-title"'
      And the response does not contain 'aria-describedby="help-title"'

    Scenario: The placeholder is "Untitled" when the model sets none
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response contains 'placeholder="Untitled"'

    Scenario: The placeholder is the model's when it sets one
      Given the file "models/page.toml":
        """
        [fields.title]
        type = "string"
        default = "Name this page"

        [fields.body]
        type = "markdown"
        body = true
        """
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response contains 'placeholder="Name this page"'
      And the response does not contain 'placeholder="Untitled"'

    Scenario: The title is saved like any field
      When the server is started in the site
      And I post to "/admin/edit?key=/about" with:
        | name    | value      |
        | title   | A new name |
        | _action | save       |
      Then the response status is 303
      And the file "content/about/index.md" contains 'title = "A new name"'

    Scenario: A refused title shows its problem under the title
      When the server is started in the site
      And I post to "/admin/edit?key=/about" with:
        | name  | value |
        | title |       |
      Then the response status is 422
      And the response contains "motabhai::content::missing_field"
      And the response lists 'class="doc-title"' before "motabhai::content::missing_field"
      And the file "content/about/index.md" contains 'title = "About"'

  # spec: admin-writing-layout/Other fields live in a Properties panel
  Rule: Other fields live in a Properties panel

    Background:
      Given the file "models/page.toml":
        """
        [fields.title]
        type = "string"
        required = true

        [fields.date]
        type = "date"

        [fields.tags]
        type = "strings"

        [fields.body]
        type = "markdown"
        body = true
        """
      And the file "content/about/index.md":
        """
        +++
        title = "About"
        date = 2026-01-02
        tags = ["a", "b"]
        +++

        Hello.
        """

    Scenario: Properties are collapsed by default
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response contains '<details class="panel properties">'
      And the response contains '<summary aria-label="Properties, 2 fields">Properties <span class="count">2</span></summary>'
      And the response does not contain '<details class="panel properties" open>'
      And the response lists '<details class="panel properties"' before 'name="date"'
      And the response lists 'name="date"' before 'name="tags"'
      And the response lists 'name="tags"' before 'name="body"'

    Scenario: A refused property opens the panel
      When the server is started in the site
      And I post to "/admin/edit?key=/about" with:
        | name  | value       |
        | title | About       |
        | date  | not-a-date  |
        | tags  | a           |
        | body  | Hello.      |
      Then the response status is 422
      And the response contains '<details class="panel properties" open>'
      And the response lists 'name="date"' before '<p class="problem">'
      And the file "content/about/index.md" contains "date = 2026-01-02"

    Scenario: Collapsed properties are kept on save
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response contains 'name="date" value="2026-01-02"'
      When I post to "/admin/edit?key=/about" with:
        | name  | value               |
        | title | About               |
        | date  | 2026-01-02          |
        | tags  | a                   |
        | tags  | b                   |
        | body  | Only the body moved |
      Then the response status is 303
      And the file "content/about/index.md" contains "date = 2026-01-02"
      And the file "content/about/index.md" contains 'tags = ["a", "b"]'
      And the file "content/about/index.md" contains "Only the body moved"

    Scenario: A model with only title and body has no Properties panel
      Given the file "models/page.toml":
        """
        [fields.title]
        type = "string"
        required = true

        [fields.body]
        type = "markdown"
        body = true
        """
      And the file "content/about/index.md":
        """
        +++
        title = "About"
        +++

        Hello.
        """
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response status is 200
      And the response contains "data-writing"
      And the response does not contain "Properties"

  # spec: admin-writing-layout/The body is the page
  Rule: The body is the page

    Scenario: The parts are in order
      Given the file "flowblocks/text.toml":
        """
        [fields.text]
        type = "string"
        """
      And the file "models/page.toml":
        """
        [fields.title]
        type = "string"
        required = true

        [fields.date]
        type = "date"

        [fields.body]
        type = "markdown"
        body = true

        [fields.content]
        type = "flow"
        """
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response status is 200
      And the response lists 'class="doc-title"' before '<details class="panel properties"'
      And the response lists '<details class="panel properties"' before 'class="field field-markdown doc-body"'
      And the response lists 'class="field field-markdown doc-body"' before 'name="content"'
      And the response lists 'name="content"' before "Page settings"
      And the response lists "Page settings" before 'class="save-bar"'
      And the response lists 'class="save-bar"' before 'id="attachments"'

  # New steps for the draft rules:
  #   - When I remember the {string} of the response
  #       Reads the HTML attribute named by the argument (`data-revision`)
  #       from the response body, as the text between `<name>="` and the next
  #       `"` at its first occurrence, and keeps it (one value per attribute
  #       name) for the rest of the scenario. Fails if there is none.
  #   - Then the {string} of the response is the same as remembered
  #       The attribute read from the current response equals the one
  #       remembered earlier for that name.
  #   - Then the {string} of the response is different from the one remembered
  #       The attribute is present and differs from the remembered one.
  #
  # Markup the rules below rely on: the edit page's form carries
  # `data-revision="<hex hash of the record's source file bytes>"` and
  # `data-draft-key="<record key>\n<language code>"`. No value is asserted.

  # spec: admin-draft-recovery/A stale draft is flagged
  Rule: A stale draft is flagged

    Background:
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"

        [alternatives.de]
        name = "Deutsch"
        """
      And the file "content/about/index.de.md":
        """
        +++
        title = "Über uns"
        +++
        """

    Scenario: The edit form carries its revision and draft key
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response status is 200
      And the response contains 'data-revision="'
      And the response contains 'data-draft-key="'

    Scenario: Two requests without a change carry the same revision
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      And I remember the "data-revision" of the response
      And I request "/admin/edit?key=/about"
      Then the "data-revision" of the response is the same as remembered

    Scenario: A change to the record's file changes the revision
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      And I remember the "data-revision" of the response
      And the file "content/about/index.md" now contains:
        """
        +++
        title = "About us"
        +++
        """
      And I request "/admin/edit?key=/about"
      Then the "data-revision" of the response is different from the one remembered

    Scenario: A translation's draft key differs from the primary language's
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      And I remember the "data-draft-key" of the response
      And I request "/admin/edit?key=de:/about"
      Then the response status is 200
      And the "data-draft-key" of the response is different from the one remembered

    Scenario: The same record keeps the same draft key
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      And I remember the "data-draft-key" of the response
      And I request "/admin/edit?key=/about"
      Then the "data-draft-key" of the response is the same as remembered

    Scenario: The writing layout carries them too
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response contains "data-writing"
      And the response contains 'data-revision="'
      And the response contains 'data-draft-key="'

    Scenario: The form layout carries them too
      Given the file "models/page.toml":
        """
        [fields.title]
        type = "string"
        required = true

        [fields.summary]
        type = "text"
        """
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response does not contain "data-writing"
      And the response contains 'data-revision="'
      And the response contains 'data-draft-key="'

  # spec: admin-draft-recovery/Restoring re-renders the form without saving
  Rule: Restoring re-renders the form without saving

    Background:
      Given the file "flowblocks/text.toml":
        """
        [fields.text]
        type = "markdown"
        required = true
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

    Scenario: Posting restore with a changed body shows it without saving
      When the server is started in the site
      And I post to "/admin/edit?key=/about" with:
        | name    | value          |
        | title   | About          |
        | body    | restored words |
        | content |                |
        | _action | restore        |
      Then the response status is 200
      And the response contains "restored words"
      And the file "content/about/index.md" is:
        """
        +++
        title = "About"
        +++
        """

    Scenario: Posting restore with an added block shows the block without saving
      When the server is started in the site
      And I post to "/admin/edit?key=/about" with:
        | name             | value          |
        | title            | About          |
        | body             | restored words |
        | content          |                |
        | content.0._block | text           |
        | content.0.text   | in a block     |
        | _action          | restore        |
      Then the response status is 200
      And the response contains 'name="content.0._block" value="text"'
      And the response contains "in a block"
      And the file "content/about/index.md" does not contain "in a block"
      And the file "content/about/index.md" does not contain "restored words"

  # spec: admin-draft-recovery/Unsaved changes are indicated
  Rule: Only the answer to a refused save is marked unsaved
    The edit form carries `data-refused` when it shows a save the server
    refused, so the browser keeps those values as unsaved. A refused upload
    or deletion of an attachment shows the edit page too, from the file, and
    must not say that: the browser would keep the file's values as the draft.

    Scenario: The answer to a refused save is marked
      When the server is started in the site
      And I post to "/admin/edit?key=/about" with:
        | name  | value |
        | title |       |
        | body  | words |
      Then the response status is 422
      And the response contains "data-refused"

    Scenario: A page opened is not marked
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response status is 200
      And the response does not contain "data-refused"

    Scenario: The answer to a refused upload is not marked
      When the server is started in the site
      And I upload a file named ".hidden" containing "x" to "/admin/attachments?key=/about"
      Then the response status is 422
      And the response contains "motabhai::admin::invalid_attachment"
      And the response does not contain "data-refused"

    Scenario: The answer to a refused deletion is not marked
      When the server is started in the site
      And I post to "/admin/attachments/delete?key=/about" with:
        | name | value    |
        | name | index.md |
      Then the response status is 422
      And the response does not contain "data-refused"

  # spec: admin-markdown-editor/Images show inline
  Rule: Markdown fields say where their images are

    Background:
      Given the file "flowblocks/text.toml":
        """
        [fields.text]
        type = "markdown"
        """
      And the file "models/page.toml":
        """
        [fields.title]
        type = "string"
        required = true

        [fields.summary]
        type = "markdown"

        [fields.notes]
        type = "html"

        [fields.note]
        type = "text"

        [fields.body]
        type = "markdown"
        body = true

        [fields.content]
        type = "flow"
        """

    Scenario: A visible record's Markdown textareas carry the URL of its page
      Given the file "content/about/index.md":
        """
        +++
        title = "About"

        [[content]]
        _block = "text"
        text = "in a block"
        +++
        """
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response contains 'name="body" rows="16" placeholder="" class="code" data-editor="markdown" data-image-base="/about/">'
      And the response contains 'name="summary" rows="4" placeholder="" class="code" data-editor="markdown" data-image-base="/about/">'
      And the response contains 'name="content.0.text" rows="4" placeholder="" class="code" data-editor="markdown" data-image-base="/about/">'

    Scenario: HTML and plain text fields carry no image base
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response contains 'name="notes" rows="4" placeholder="" class="code" data-editor="html">'
      And the response contains 'name="note" rows="4" placeholder="" data-autogrow>'

    Scenario: The root record's base is the site root
      When the server is started in the site
      And I request "/admin/edit?key=/"
      Then the response contains 'data-editor="markdown" data-image-base="/">'

    Scenario: A translation's base is the URL of its own page
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"

        [alternatives.de]
        name = "Deutsch"
        """
      When the server is started in the site
      And I request "/admin/edit?key=de:/about"
      Then the response contains 'data-editor="markdown" data-image-base="/de/about/">'

    Scenario: A base path is part of the value
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"
        url = "https://example.com/repo/"
        """
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response contains 'data-editor="markdown" data-image-base="/repo/about/">'

    Scenario: A hidden record's Markdown textareas carry no image base
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        _hidden = true
        +++
        """
      When the server is started in the site
      And I request "/admin/edit?key=/about"
      Then the response contains 'name="body" rows="16" placeholder="" class="code" data-editor="markdown">'
      And the response does not contain "data-image-base"

    Scenario: The New page form has no image base
      When the server is started in the site
      And I request "/admin/new?parent=/&model=page"
      Then the response contains 'data-editor="markdown">'
      And the response does not contain "data-image-base"
