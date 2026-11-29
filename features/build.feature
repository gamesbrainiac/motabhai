Feature: Building a site
  A build renders every served record to `<URL path>index.html`, copies each
  record's attachments beside it, and copies `assets/` to the root of the
  output directory (processing stylesheets on the way; see `css.feature`), `public/` unless another is given. Each output records
  the inputs it read, so later builds can redo only what changed.

  Background:
    Given a new site
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"
      """
    And the file "templates/page.html":
      """
      {{ this.title }}
      """
    And the file "content/index.md":
      """
      +++
      title = "Home"
      +++
      """

  Rule: Served records, attachments and assets become files

    Scenario: What gets built
      Given the file "content/about/index.md":
        """
        +++
        _slug = "about-us"
        +++
        """
      And the file "content/about/cv.pdf":
        """
        not really a PDF
        """
      And the file "content/drafts/index.md":
        """
        +++
        _hidden = true
        +++
        """
      And the empty file "content/drafts/notes.txt"
      And the file "content/secret/index.md":
        """
        +++
        _discoverable = false
        +++
        """
      And the file "assets/css/main.css":
        """
        body { margin: 0 }
        """
      And the empty file "assets/robots.txt"
      And the empty file "assets/.gitkeep"
      When the site is built
      Then building succeeds
      And the built files are:
        | about-us/cv.pdf     |
        | about-us/index.html |
        | css/main.{hash}.css |
        | index.html          |
        | robots.txt          |
        | secret/index.html   |
      And the built file "about-us/cv.pdf" is a copy of "content/about/cv.pdf"
      And the built file "robots.txt" is a copy of "assets/robots.txt"

    Scenario: The output directory is emptied first
      Given the file "public/stale.html":
        """
        old
        """
      When the site is built
      Then building succeeds
      And there is no built file "stale.html"

    Scenario: Two sources with the same output are an error
      Given the file "content/about/index.md":
        """
        +++
        _slug = "about-us"
        +++
        """
      And the empty file "assets/about-us/index.html"
      When the site is built
      Then building fails with the error "motabhai::build::output_conflict" at "about-us/index.html"

    Scenario: Content errors stop the build before anything is written
      Given the file "content/index.md":
        """
        +++
        titel = "Home"
        +++
        """
      And the file "public/kept.html":
        """
        old
        """
      When the site is built
      Then building fails with the error "motabhai::content::unknown_field" at "content/index.md:2:1"
      And the built file "kept.html" is:
        """
        old
        """

  Rule: The output directory must be safe to empty

    Scenario Outline: Building into <dir> is refused
      Given the directory "content"
      When the site is built into "<dir>"
      Then building fails with the error "motabhai::build::unsafe_output" at "<dir>"

      Examples:
        | dir              |
        | .                |
        | ..               |
        | content          |
        | templates/public |
        | assets           |
        | models           |
        | databags         |

    Scenario: Building into another directory works
      When the site is built into "dist"
      Then building succeeds
      And the file "dist/index.html" exists

  Rule: Every output records the inputs it read

    Scenario: A page reads its record and every template it uses
      Given the file "templates/layout.html":
        """
        {% block body %}{% endblock %}
        """
      And the file "templates/page.html":
        """
        {% extends "layout.html" %}{% block body %}{{ this.title }}{% endblock %}
        """
      When the site is built
      Then the inputs of "index.html" are:
        | record /             |
        | template layout.html |
        | template page.html   |

    Scenario: A page that lists children depends on the query it ran and the records it read
      Given the file "templates/page.html":
        """
        {% for child in this.children.limit(1) %}{{ child.title }}{% endfor %}
        """
      And the empty file "content/a/index.md"
      And the empty file "content/b/index.md"
      When the site is built
      Then the inputs of "index.html" are:
        | query { children = "/", limit = 1 } |
        | record /                            |
        | record /a                           |
        | template page.html                  |

    Scenario: Links, databags and the config are inputs
      Given the file "templates/page.html":
        """
        {{ config.name }} {{ bag("menu").title }} {{ "/about"|url }} {{ "css/main.css"|asseturl }} {{ site.get("/about").title }}
        """
      And the file "databags/menu.toml":
        """
        title = "Menu"
        """
      And the empty file "assets/css/main.css"
      And the empty file "content/about/index.md"
      When the site is built
      Then the inputs of "index.html" are:
        | asseturl css/main.css |
        | config                |
        | databag menu          |
        | record /              |
        | record /about         |
        | template page.html    |

    Scenario: Attachments and assets depend on their file
      Given the empty file "content/photo.jpg"
      And the empty file "assets/robots.txt"
      When the site is built
      Then the inputs of "photo.jpg" are:
        | attachment /photo.jpg |
      And the inputs of "robots.txt" are:
        | asset robots.txt |
