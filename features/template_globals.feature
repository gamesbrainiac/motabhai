Feature: Config, databags and dates in templates
  Templates read `motabhai.toml` as `config` and the files in `databags/`
  with `bag(name)`. Dates print in ISO 8601 and are formatted with the
  `dateformat` filter, which takes a strftime format.

  Background:
    Given a new site
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"

      [fields.pub_date]
      type = "date"

      [fields.updated]
      type = "datetime"

      [fields.noted]
      type = "datetime"
      """
    And the file "content/index.md":
      """
      +++
      title = "Home"
      pub_date = 2026-11-29
      updated = 2026-11-29T08:30:00+01:00
      noted = 2026-11-29T08:30:00
      +++
      """

  Rule: The config is available as `config`

    Scenario: Config values
      Given the file "motabhai.toml":
        """
        [project]
        name = "My Site"
        url = "https://user.github.io/repo"
        language = "de"
        """
      When the record "/" is rendered with:
        """
        {{ config.name }}|{{ config.url }}|{{ config.language }}|{{ config.base_path }}
        """
      Then the result is "My Site|https://user.github.io/repo/|de|/repo/"

    Scenario: A site without a URL
      When the record "/" is rendered with:
        """
        {{ config.url is none }} {{ config.base_path }}
        """
      Then the result is "True /"

  Rule: Databags are read with `bag()`

    Scenario: A databag is a TOML file
      Given the file "databags/menu.toml":
        """
        [[items]]
        label = "Home"
        path = "/"

        [[items]]
        label = "Blog"
        path = "/blog"
        """
      When the record "/" is rendered with:
        """
        {% for item in bag("menu").items %}{{ item.label }}={{ item.path }} {% endfor %}
        """
      Then the result is "Home=/ Blog=/blog"

    Scenario Outline: A dotted name looks a value up inside a databag
      Given the file "databags/menu.toml":
        """
        title = "Menu"

        [main]
        label = "Main"
        links = ["/", "/blog"]

        [main.extra]
        note = "deep"
        """
      When the record "/" is rendered with:
        """
        {{ <call> }}
        """
      Then the result is "<result>"

      Examples:
        | call                             | result |
        | bag("menu.title")                | Menu   |
        | bag("menu.main.label")           | Main   |
        | bag("menu.main.extra.note")      | deep   |
        | bag("menu.main.links.1")         | /blog  |
        | bag("menu", "main", "label")     | Main   |
        | bag("menu.main", "extra", "note") | deep  |
        | bag("menu.main.nope") is none    | True   |
        | bag("menu.title.nope") is none   | True   |

    Scenario: A page using part of a databag depends on the whole databag
      Given the file "databags/menu.toml":
        """
        [main]
        label = "Main"
        """
      And the file "templates/page.html":
        """
        {{ bag("menu.main.label") }}
        """
      When the site is built
      Then the inputs of "index.html" are:
        | databag menu       |
        | record /           |
        | template page.html |

    Scenario: An unknown databag is an error
      When the record "/" is rendered with:
        """
        {{ bag("nope") }}
        """
      Then rendering fails with the error "motabhai::template::unknown_databag" at "templates/scenario.html:1:4"

    Scenario: A databag that is not valid TOML is reported at its location
      Given the file "databags/menu.toml":
        """
        [items]
        label = "Home
        """
      When the site is built
      Then building fails with the error "motabhai::toml" at "databags/menu.toml:2:14"

  Rule: Dates print in ISO 8601 and are formatted with `dateformat`

    Scenario: Dates and date-times
      When the record "/" is rendered with:
        """
        {{ this.pub_date }} {{ this.updated }} {{ this.noted }}
        """
      Then the result is "2026-11-29 2026-11-29T08:30:00+01:00 2026-11-29T08:30:00"

    Scenario Outline: Formatting <value> with <format>
      When the record "/" is rendered with:
        """
        {{ <value>|dateformat(<format>) }}
        """
      Then the result is "<result>"

      Examples:
        | value         | format          | result           |
        | this.pub_date | "%d %B %Y"      | 29 November 2026 |
        | this.pub_date |                 | 2026-11-29       |
        | this.updated  | "%H:%M %z"      | 08:30 +0100      |
        | this.noted    | "%Y-%m-%d %H:%M" | 2026-11-29 08:30 |
        | "2026-01-05"  | "%a %-d %b"     | Mon 5 Jan        |

    Scenario Outline: Formatting something that is not a date is an error: <value>
      When the record "/" is rendered with:
        """
        {{ <value>|dateformat }}
        """
      Then rendering fails with the error "motabhai::template::invalid_date" at "templates/scenario.html:<location>"

      Examples:
        | value      | location |
        | this.title | 1:15     |
        | 42         | 1:7      |

    Scenario: A format that strftime cannot use is an error
      When the record "/" is rendered with:
        """
        {{ this.noted|dateformat("%z") }}
        """
      Then rendering fails with the error "motabhai::template::invalid_date" at "templates/scenario.html:1:15"
