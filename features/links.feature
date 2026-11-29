Feature: Links
  The `url` filter turns a record, an attachment or a path into a link that
  works wherever the site is served from, including under the base path of a
  GitHub Pages project site such as `https://user.github.io/repo/`.
  `asseturl` does the same for files in `assets/`.

  Background:
    Given a new site
    And the file "motabhai.toml":
      """
      [project]
      name = "Links"
      url = "https://user.github.io/repo/"
      """
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"
      """
    And the empty file "content/index.md"
    And the file "content/about/index.md":
      """
      +++
      _slug = "about-us"
      +++
      """
    And the empty file "content/about/photo.jpg"
    And the empty file "content/notes and ideas/index.md"
    And the empty file "assets/css/main.css"

  Rule: `url` links under the base path

    Scenario Outline: <value> links to <link>
      When the record "/about" is rendered with:
        """
        {{ <value>|url }}
        """
      Then the result is "<link>"

      Examples:
        | value                          | link                        |
        | this                           | /repo/about-us/             |
        | site.root                      | /repo/                      |
        | this.attachments[0]            | /repo/about-us/photo.jpg    |
        | site.get("/notes and ideas")   | /repo/notes%20and%20ideas/  |
        | "/about"                       | /repo/about-us/             |
        | "/about?x=1#team"              | /repo/about-us/?x=1#team    |
        | "/"                            | /repo/                      |
        | "/about-us/"                   | /repo/about-us/             |
        | "/blog/feed.xml"               | /repo/blog/feed.xml         |
        | "photo.jpg"                    | /repo/about-us/photo.jpg    |
        | "../"                          | /repo/                      |
        | "https://example.com/x"        | https://example.com/x       |
        | "//cdn.example.com/x.js"       | //cdn.example.com/x.js      |
        | "#top"                         | #top                        |
        | "mailto:me@example.com"        | mailto:me@example.com       |

    Scenario: Without a site URL, links start at the root
      Given the file "motabhai.toml":
        """
        [project]
        name = "Links"
        """
      When the record "/about" is rendered with:
        """
        {{ this|url }} {{ "/about"|url }}
        """
      Then the result is "/about-us/ /about-us/"

    Scenario: Something that is not a link is an error
      When the record "/" is rendered with:
        """
        {{ 42|url }}
        """
      Then rendering fails with the error "motabhai::template::invalid_url" at "templates/scenario.html:1:7"

  Rule: `asseturl` links to files in `assets/`

    Scenario Outline: The asset <path>
      When the record "/about" is rendered with:
        """
        {{ "<path>"|asseturl }}
        """
      Then the result is "/repo/css/main.css"

      Examples:
        | path          |
        | /css/main.css |
        | css/main.css  |

    Scenario: A missing asset is an error
      When the record "/" is rendered with:
        """
        {{ "/css/nope.css"|asseturl }}
        """
      Then rendering fails with the error "motabhai::template::missing_asset" at "templates/scenario.html:1:20"
