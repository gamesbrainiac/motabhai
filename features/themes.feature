Feature: Themes
  A theme is a directory of `themes/` with `templates/` and `assets/`.
  `theme` in `[project]` names the one in use. The site is built with the
  theme's templates and assets, and a file of the site's own `templates/`
  or `assets/` with the same path replaces the theme's. A site with no
  `theme` uses only its own files.

  Background:
    Given a new site
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"
      """
    And the file "content/index.md":
      """
      +++
      title = "Home"
      +++
      """
    And the file "themes/plain/templates/layout.html":
      """
      <link href="{{ 'css/main.css'|asseturl }}">plain: {% block body %}{% endblock %}
      """
    And the file "themes/plain/templates/page.html":
      """
      {% extends "layout.html" %}{% block body %}{{ this.title }}{% endblock %}
      """
    And the file "themes/plain/assets/css/main.css":
      """
      @import "_base.css";
      """
    And the file "themes/plain/assets/css/_base.css":
      """
      body { color: black }
      """
    And the file "themes/plain/assets/robots.txt":
      """
      plain robots
      """
    And the file "themes/fancy/templates/page.html":
      """
      fancy: {{ this.title }}
      """
    And the file "motabhai.toml":
      """
      [project]
      name = "Themes"
      theme = "plain"

      [css]
      fingerprint = false
      """

  Rule: The theme in use supplies templates and assets

    Scenario: Pages are rendered with the theme's templates
      When the site is built
      Then building succeeds
      And the built file "index.html" is:
        """
        <link href="/css/main.css">plain: Home
        """

    Scenario: The theme's assets are built, each stylesheet with its own imports
      When the site is built
      Then building succeeds
      And the built file "css/main.css" is:
        """
        body{color:#000}
        """
      And there is no built file "css/_base.css"
      And the built file "robots.txt" is:
        """
        plain robots
        """

    Scenario: Another theme is used by naming it
      Given the file "motabhai.toml":
        """
        [project]
        name = "Themes"
        theme = "fancy"
        """
      When the site is built
      Then building succeeds
      And the built file "index.html" is:
        """
        fancy: Home
        """
      And there is no built file "robots.txt"

    Scenario: A site with no theme uses only its own files
      Given the file "motabhai.toml":
        """
        [project]
        name = "Themes"
        """
      And the file "templates/page.html":
        """
        own: {{ this.title }}
        """
      When the site is built
      Then building succeeds
      And the built file "index.html" is:
        """
        own: Home
        """
      And there is no built file "robots.txt"

  Rule: The site's own files replace the theme's

    Scenario: A template of the site replaces the theme's, and the rest are the theme's
      Given the file "templates/page.html":
        """
        {% extends "layout.html" %}{% block body %}own {{ this.title }}{% endblock %}
        """
      When the site is built
      Then building succeeds
      And the built file "index.html" is:
        """
        <link href="/css/main.css">plain: own Home
        """

    Scenario: An asset of the site replaces the theme's
      Given the file "assets/robots.txt":
        """
        own robots
        """
      And the file "assets/css/main.css":
        """
        body { color: red }
        """
      When the site is built
      Then building succeeds
      And the built file "robots.txt" is:
        """
        own robots
        """
      And the built file "css/main.css" is:
        """
        body{color:red}
        """

    Scenario: The site can add files the theme does not have
      Given the file "assets/humans.txt":
        """
        people
        """
      When the site is built
      Then building succeeds
      And the built file "humans.txt" is:
        """
        people
        """
      And the built file "robots.txt" is:
        """
        plain robots
        """

  Rule: The theme must be installed

    Scenario: A theme that is not installed is an error naming those that are
      Given the file "motabhai.toml":
        """
        [project]
        name = "Themes"
        theme = "missing"
        """
      When the project is opened
      Then opening fails with these errors:
        | code                            | location          |
        | motabhai::config::unknown_theme | motabhai.toml:3:9 |
      When I run "check" in the site
      Then the command fails
      And the error output says "the installed themes are: fancy, plain"

    Scenario: A theme name that is not a directory name is an error
      Given the file "motabhai.toml":
        """
        [project]
        name = "Themes"
        theme = "../elsewhere"
        """
      When the project is opened
      Then opening fails with these errors:
        | code                            | location          |
        | motabhai::config::invalid_theme | motabhai.toml:3:9 |

  Rule: Builds follow the theme

    Scenario: Editing a template of the theme rebuilds the pages that use it
      When the site is built
      And the file "themes/plain/templates/page.html" now contains:
        """
        {% extends "layout.html" %}{% block body %}[{{ this.title }}]{% endblock %}
        """
      And the site is built again
      Then these outputs were rebuilt:
        | index.html |
      And the output is the same as a clean build

    Scenario: Editing a stylesheet the theme's stylesheet imports rebuilds it
      When the site is built
      And the file "themes/plain/assets/css/_base.css" now contains:
        """
        body { color: blue }
        """
      And the site is built again
      Then these outputs were rebuilt:
        | css/main.css |
      And the built file "css/main.css" is:
        """
        body{color:#00f}
        """

    Scenario: Changing the theme rebuilds the site and removes the old theme's files
      When the site is built
      And the file "motabhai.toml" now contains:
        """
        [project]
        name = "Themes"
        theme = "fancy"
        """
      And the site is built again
      Then the built file "index.html" is:
        """
        fancy: Home
        """
      And there is no built file "robots.txt"
      And the output is the same as a clean build

    Scenario: Nothing is rebuilt when nothing changed
      When the site is built
      And the site is built again
      Then nothing was rebuilt

  Rule: Tailwind CSS reads the theme's templates

    Scenario: The theme's templates are scanned for class names
      Given Tailwind CSS 4.3.5 is on the PATH
      And the file "motabhai.toml":
        """
        [project]
        name = "Themes"
        theme = "plain"

        [tailwind]
        version = "4.3.5"
        """
      When the site is built
      Then building succeeds
      And the file ".motabhai/tailwind/input.css" contains '@import "../../themes/plain/assets/css/main.css";'
      And the file ".motabhai/tailwind/input.css" contains '@source "../../themes/plain/templates";'

  Rule: The admin changes the theme in use

    Scenario: The admin bar leads to the themes
      When the server is started in the site
      And I request "/admin/"
      Then the response contains '<a href="/admin/themes">Themes</a>'

    Scenario: The themes page lists every installed theme and marks the one in use
      When the server is started in the site
      And I request "/admin/themes"
      Then the response status is 200
      And the response contains '<input type="radio" id="theme-fancy" name="theme" value="fancy">'
      And the response contains '<input type="radio" id="theme-plain" name="theme" value="plain" checked>'
      And the response contains 'plain</label> <span class="in-use">in use</span>'

    Scenario: Choosing a theme rewrites only that setting, and the site is rebuilt with it
      Given the file "motabhai.toml":
        """
        # My site.
        [project]
        name = "Themes"   # shown in the title
        theme = "plain"   # see themes/
        """
      When the server is started in the site
      And I request "/"
      Then the response contains "plain: Home"
      When I post to "/admin/themes" with:
        | name  | value |
        | theme | fancy |
      Then the response status is 303
      And the response header "location" is "/admin/themes?saved"
      And the file "motabhai.toml" is:
        """
        # My site.
        [project]
        name = "Themes"   # shown in the title
        theme = "fancy"   # see themes/
        """
      When I request "/"
      Then the response contains "fancy: Home"
      When I request "/admin/themes?saved"
      Then the response contains "The site now uses the theme fancy."
      And the response contains '<input type="radio" id="theme-fancy" name="theme" value="fancy" checked>'

    Scenario: A site with no theme can be given one
      Given the file "motabhai.toml":
        """
        [project]
        name = "Themes"
        """
      And the file "templates/layout.html":
        """
        own: {% block body %}{% endblock %}
        """
      When the server is started in the site
      And I request "/admin/themes"
      Then the response contains "This site uses no theme"
      And the response does not contain "checked"
      When I post to "/admin/themes" with:
        | name  | value |
        | theme | plain |
      Then the response status is 303
      And the file "motabhai.toml" is:
        """
        [project]
        name = "Themes"
        theme = "plain"
        """
      When I request "/"
      Then the response contains "own: Home"

    Scenario: The themes page names the site's own files, which replace any theme's
      Given the file "templates/layout.html":
        """
        own: {% block body %}{% endblock %}
        """
      And the file "assets/robots.txt":
        """
        own robots
        """
      When the server is started in the site
      And I request "/admin/themes"
      Then the response contains "<li><code>assets/robots.txt</code></li>"
      And the response contains "<li><code>templates/layout.html</code></li>"

    Scenario: A theme that is not installed is refused, and nothing is written
      When the server is started in the site
      And I post to "/admin/themes" with:
        | name  | value   |
        | theme | missing |
      Then the response status is 422
      And the response contains "motabhai::admin::unknown_theme"
      And the file "motabhai.toml" contains 'theme = "plain"'

    Scenario: A site with no installed themes is told where themes go
      Given the file "motabhai.toml":
        """
        [project]
        name = "Themes"
        """
      And the file "templates/page.html":
        """
        own: {{ this.title }}
        """
      When the directory "themes" is removed
      And the server is started in the site
      And I request "/admin/themes"
      Then the response status is 200
      And the response contains "No themes are installed"
