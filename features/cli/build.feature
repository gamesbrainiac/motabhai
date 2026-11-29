Feature: motabhai build
  `motabhai build` loads the project, renders it into `public/` (or the
  directory given with `--output`), and reports every problem with its file,
  line and column.

  Scenario: The fixture blog builds to static HTML
    Given a copy of the fixture site "site"
    When I run "build" in the site
    Then the command succeeds
    And the output says "built 6 pages, 1 attachment and 1 asset into public (8 rebuilt)"
    And the built files are:
      | about-us/index.html          |
      | blog/first-post/hero.png     |
      | blog/first-post/index.html   |
      | blog/index.html              |
      | blog/second-post/index.html  |
      | blog/unlisted/index.html     |
      | css/main.css                 |
      | index.html                   |
    And the built file "index.html" matches the snapshot "site/index.html"
    And the built file "about-us/index.html" matches the snapshot "site/about-us.html"
    And the built file "blog/index.html" matches the snapshot "site/blog.html"
    And the built file "blog/first-post/index.html" matches the snapshot "site/first-post.html"
    And the built file "blog/second-post/index.html" matches the snapshot "site/second-post.html"
    And the built file "blog/unlisted/index.html" matches the snapshot "site/unlisted.html"
    And the built file "blog/first-post/hero.png" is a copy of "content/blog/first-post/hero.png"

  Scenario: Building again redoes only what changed
    Given a copy of the fixture site "site"
    When I run "build" in the site
    And I run "build" in the site
    Then the command succeeds
    And the output says "built 6 pages, 1 attachment and 1 asset into public (0 rebuilt)"
    And the file ".motabhai" exists

  Scenario: The project is found from a subdirectory
    Given a copy of the fixture site "site"
    When I run "build" in the site directory "content/blog"
    Then the command succeeds
    And the file "public/index.html" exists

  Scenario: --output chooses the output directory
    Given a copy of the fixture site "site"
    When I run "build --output dist" in the site
    Then the command succeeds
    And the file "dist/index.html" exists
    And there is no file "public"

  Scenario: Every build error is reported with its location
    Given a new site
    And the file "templates/page.html":
      """
      {{ nothing }}
      """
    And the file "templates/other.html":
      """
      {% if %}
      """
    And the empty file "content/index.md"
    And the file "content/a/index.md":
      """
      +++
      _template = "other.html"
      +++
      """
    And the empty file "models/page.toml"
    When I run "build" in the site
    Then the command fails
    And the error output reports these errors:
      | code                          | location                 |
      | motabhai::template::undefined | templates/page.html:1:4  |
      | motabhai::template::syntax    | templates/other.html:1:7 |
    And the error output says "{{ nothing }}"
