Feature: motabhai build
  `motabhai build` loads the project, renders it into `public/` (or the
  directory given with `--output`), and reports every problem with its file,
  line and column.

  Scenario: The fixture blog builds to static HTML
    Given a copy of the fixture site "site"
    When I run "build" in the site
    Then the command succeeds
    And the output says "built 6 pages, 1 attachment, 3 thumbnails and 1 asset into public (11 rebuilt)"
    And the built files are:
      | about-us/index.html               |
      | blog/first-post/hero.png          |
      | blog/first-post/hero@120x90.png   |
      | blog/first-post/hero@48x48_crop.png |
      | blog/first-post/hero@80x60.png    |
      | blog/first-post/index.html        |
      | blog/index.html                   |
      | blog/second-post/index.html       |
      | blog/unlisted/index.html          |
      | css/main.{hash}.css               |
      | index.html                        |
    And the built file "index.html" matches the snapshot "site/index.html"
    And the built file "about-us/index.html" matches the snapshot "site/about-us.html"
    And the built file "blog/index.html" matches the snapshot "site/blog.html"
    And the built file "blog/first-post/index.html" matches the snapshot "site/first-post.html"
    And the built file "blog/second-post/index.html" matches the snapshot "site/second-post.html"
    And the built file "blog/unlisted/index.html" matches the snapshot "site/unlisted.html"
    And the built file "blog/first-post/hero.png" is a copy of "content/blog/first-post/hero.png"
    And the built image "blog/first-post/hero@80x60.png" is 80x60
    And the built image "blog/first-post/hero@48x48_crop.png" is 48x48
    And the built file "css/main.{hash}.css" matches the snapshot "site/main.css"

  Scenario: The fixture blog's stylesheet and thumbnails are rebuilt incrementally
    Given a copy of the fixture site "site"
    When I run "build" in the site
    And the file "assets/css/_typography.css" now contains:
      """
      body { font-family: Georgia, serif }
      """
    And I run "build" in the site
    Then the command succeeds
    And the output says "(7 rebuilt, 1 removed)"
    When the file "content/blog/first-post/hero.png" is removed
    And I run "build" in the site
    Then the command succeeds
    And the output says "built 6 pages, 0 attachments and 1 asset into public (3 rebuilt, 4 removed)"

  Scenario: The Tailwind fixture builds with Tailwind CSS
    Given a copy of the fixture site "tailwind"
    And Tailwind CSS 4.3.5 is on the PATH
    When I run "build" in the site
    Then the command succeeds
    And the output says "built 2 pages, 0 attachments and 1 asset into public (3 rebuilt)"
    And the built files are:
      | about/index.html    |
      | css/main.{hash}.css |
      | index.html          |
    And the built file "index.html" contains "/tailwind/css/main.{hash}.css"
    And the built file "css/main.{hash}.css" contains ".text-3xl"
    And the built file "css/main.{hash}.css" contains ".text-accent"
    And the built file "css/main.{hash}.css" contains ".italic"
    When I run "build" in the site
    Then the output says "(0 rebuilt)"

  Scenario: Building again redoes only what changed
    Given a copy of the fixture site "site"
    When I run "build" in the site
    And I run "build" in the site
    Then the command succeeds
    And the output says "built 6 pages, 1 attachment, 3 thumbnails and 1 asset into public (0 rebuilt)"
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
