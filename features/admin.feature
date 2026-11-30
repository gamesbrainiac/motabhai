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
      When I request "/admin/"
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
      Then the response contains '<div class="row match">'
      And the response contains '<div class="row">'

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
      And I request "/admin/"
      Then the response contains '<table class="pages">'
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
        title = "One"
        +++
        """
      And the file "content/blog/two/index.md" is:
        """
        +++
        _model = "page"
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
      When I request "/admin/"
      Then the response does not contain "Summer trip"
