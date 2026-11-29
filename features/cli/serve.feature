Feature: motabhai serve
  `motabhai serve` builds the site into `public/` (or the directory given with
  `--output`) and serves it on this machine under the site's base path. It
  rebuilds whenever an input changes, and every HTML page it serves carries a
  small script that reloads the page after a build. Build errors are printed
  in the terminal and shown over the page until they are fixed.

  Background:
    Given a new site
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"
      """
    And the file "templates/page.html":
      """
      <body>{{ this.title }}</body>
      """
    And the file "content/index.md":
      """
      +++
      title = "Home"
      +++
      """
    And the file "assets/js/site.js":
      """
      console.log("hello");
      """

  Rule: The output directory is served

    Scenario: Pages are built and served with the live reload script
      When the server is started in the site
      And I request "/"
      Then the response status is 200
      And the response header "content-type" is "text/html; charset=utf-8"
      And the response contains "<body>Home<script>"
      And the response contains "/__motabhai/events"
      And the file "public/index.html" exists

    Scenario: Other files are served as they are
      When the server is started in the site
      And I request "/js/site.js"
      Then the response status is 200
      And the response header "content-type" is "text/javascript; charset=utf-8"
      And the response is a copy of "assets/js/site.js"

    Scenario: A missing page is not found, and still reloads
      When the server is started in the site
      And I request "/nothing/"
      Then the response status is 404
      And the response contains "/__motabhai/events"

    Scenario: A missing page shows the site's own 404 page if it has one
      Given the file "templates/404.html":
        """
        <body>No such page</body>
        """
      When the server is started in the site
      And I request "/nothing/"
      Then the response status is 404
      And the response contains "<body>No such page<script>"

    Scenario: A directory without a trailing slash is redirected
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++
        """
      When the server is started in the site
      And I request "/about"
      Then the response status is 307
      And the response header "location" is "/about/"

    Scenario: Requests cannot reach outside the output directory
      When the server is started in the site
      And I request "/../motabhai.toml"
      Then the response status is 404

    Scenario: Pages are served under the base path
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"
        url = "https://example.com/repo/"
        """
      When the server is started in the site
      Then the server output says "/repo/"
      When I request "/repo/"
      Then the response status is 200
      And the response contains "Home"
      When I request "/"
      Then the response status is 307
      And the response header "location" is "/repo/"

    Scenario: --output chooses the directory
      When the server is started in the site with "--output dist"
      And I request "/"
      Then the response status is 200
      And the file "dist/index.html" exists
      And there is no file "public"

    Scenario: The output directory must be safe to empty
      When I run "serve --port 0 --output content" in the site
      Then the command fails
      And the error output says "motabhai::build::unsafe_output"

  Rule: Changes are rebuilt and the browser reloads

    Background:
      When the server is started in the site
      And I request "/"
      And I listen for reload events

    Scenario: Editing a record rebuilds its page and reloads
      When the file "content/index.md" now contains:
        """
        +++
        title = "Welcome"
        +++
        """
      Then a reload event arrives
      And the server output says "1 rebuilt"
      When I request "/"
      Then the response contains "<body>Welcome<script>"

    Scenario: Adding a page builds it
      When the file "content/about/index.md" now contains:
        """
        +++
        title = "About"
        +++
        """
      Then a reload event arrives
      When I request "/about/"
      Then the response status is 200
      And the response contains "About"

    Scenario: A change that rebuilds nothing does not reload
      When the file "content/index.md" now contains:
        """
        +++
        title = "Home"
        +++
        """
      And the file "notes.txt" now contains:
        """
        not an input
        """
      Then no reload event arrives within 1 second

  Rule: Build errors are shown in the terminal and over the page

    Background:
      When the server is started in the site
      And I request "/"
      And I listen for reload events

    Scenario: A broken template shows an overlay until it is fixed
      When the file "templates/page.html" now contains:
        """
        {% if %}
        """
      Then a reload event arrives
      And the server error output says "motabhai::template::syntax"
      When I request "/"
      Then the response contains "motabhai-error"
      And the response contains "motabhai::template::syntax"
      And the response contains "templates/page.html:1:7"
      And the response contains "<body>Home"
      When the file "templates/page.html" now contains:
        """
        <body>Fixed: {{ this.title }}</body>
        """
      Then a reload event arrives
      When I request "/"
      Then the response contains "Fixed: Home"
      And the response does not contain "motabhai-error"

  Rule: Tailwind CSS runs in watch mode

    Background:
      Given Tailwind CSS 4.3.5 is on the PATH
      And the file "motabhai.toml":
        """
        [project]
        name = "Tailwind"

        [tailwind]
        version = "4.3.5"
        """
      And the file "templates/page.html":
        """
        <link rel="stylesheet" href="{{ 'css/main.css'|asseturl }}">
        <body class="font-bold">{{ this.title }}</body>
        """
      And the file "assets/css/main.css":
        """
        @import "tailwindcss";
        """

    Scenario: A new class in a template reaches the stylesheet
      When the server is started in the site
      Then the stylesheet linked from "/" soon contains ".font-bold"
      When the file "templates/page.html" now contains:
        """
        <link rel="stylesheet" href="{{ 'css/main.css'|asseturl }}">
        <body class="font-bold italic">{{ this.title }}</body>
        """
      Then the stylesheet linked from "/" soon contains ".italic"
      And Tailwind CSS ran 1 time

    Scenario: Without the pinned Tailwind, the error is shown over the page
      Given the file "motabhai.toml":
        """
        [project]
        name = "Tailwind"

        [tailwind]
        version = "4.2.0"
        """
      When the server is started in the site
      And I request "/"
      Then the response contains "motabhai::tailwind::unavailable"
