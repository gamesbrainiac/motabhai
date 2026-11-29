Feature: Field types
  A model gives each field a type. Values in front matter are TOML, and are
  checked against the type when the site loads.

  Background:
    Given a new site

  Scenario Outline: A <type> field accepts <value>
    Given the file "models/page.toml":
      """
      [fields.f]
      type = "<type>"
      """
    And the file "content/index.md":
      """
      +++
      f = <value>
      +++
      """
    When the site is loaded
    Then the record "/" has f = <stored>

    Examples:
      | type     | value                 | stored                |
      | string   | "One line"            | "One line"            |
      | text     | "Two\\nlines"          | "Two\\nlines"          |
      | markdown | "*emphasis*"          | "*emphasis*"          |
      | html     | "<b>bold</b>"         | "<b>bold</b>"         |
      | integer  | -42                   | -42                   |
      | float    | 1.5                   | 1.5                   |
      | float    | 2                     | 2.0                   |
      | boolean  | true                  | true                  |
      | date     | 2026-11-29            | 2026-11-29            |
      | datetime | 2026-11-29T09:30:00   | 2026-11-29T09:30:00   |
      | url      | "https://example.com" | "https://example.com" |
      | url      | "/about/"             | "/about/"             |
      | strings  | ["rust", "cms"]       | ["rust", "cms"]       |
      | strings  | []                    | []                    |

  Scenario Outline: A <type> field rejects <value>
    Given the file "models/page.toml":
      """
      [fields.f]
      type = "<type>"
      """
    And the file "content/index.md":
      """
      +++
      f = <value>
      +++
      """
    When the site is loaded
    Then loading fails with the error "<code>" at "content/index.md:2:5"

    Examples:
      | type     | value                | code                        |
      | string   | 1                    | motabhai::field::wrong_type |
      | string   | "Two\\nlines"         | motabhai::field::multiline  |
      | text     | true                 | motabhai::field::wrong_type |
      | integer  | 4.2                  | motabhai::field::wrong_type |
      | float    | "1.5"                | motabhai::field::wrong_type |
      | boolean  | "yes"                | motabhai::field::wrong_type |
      | date     | "2026-11-29"         | motabhai::field::wrong_type |
      | date     | 2026-11-29T09:30:00  | motabhai::field::wrong_type |
      | datetime | 2026-11-29           | motabhai::field::wrong_type |
      | datetime | 09:30:00             | motabhai::field::wrong_type |
      | url      | "two words"          | motabhai::field::invalid_url |
      | url      | ""                   | motabhai::field::invalid_url |
      | strings  | ["a", 1]             | motabhai::field::wrong_type |
      | strings  | "a"                  | motabhai::field::wrong_type |

  Rule: Select and checkboxes fields only take their declared choices

    Background:
      Given the file "models/page.toml":
        """
        [fields.kind]
        type = "select"
        choices = ["note", "essay"]

        [fields.flags]
        type = "checkboxes"
        choices = ["draft", "pinned"]
        """

    Scenario: Values from the choices are accepted
      Given the file "content/index.md":
        """
        +++
        kind = "essay"
        flags = ["pinned", "draft"]
        +++
        """
      When the site is loaded
      Then the record "/" has kind = "essay"
      And the record "/" has flags = ["pinned", "draft"]

    Scenario: A value outside the choices is rejected
      Given the file "content/index.md":
        """
        +++
        kind = "poem"
        flags = ["archived"]
        +++
        """
      When the site is loaded
      Then loading fails with these errors:
        | code                            | location             |
        | motabhai::field::invalid_choice | content/index.md:2:8 |
        | motabhai::field::invalid_choice | content/index.md:3:9 |

    Scenario: A checkbox cannot be ticked twice
      Given the file "content/index.md":
        """
        +++
        flags = ["draft", "draft"]
        +++
        """
      When the site is loaded
      Then loading fails with the error "motabhai::field::duplicate_choice" at "content/index.md:2:9"

  Rule: Defaults fill in fields a record leaves out

    Scenario: A default is used only when the field is missing
      Given the file "models/page.toml":
        """
        [fields.featured]
        type = "boolean"
        default = false

        [fields.tags]
        type = "strings"
        default = ["general"]

        [fields.summary]
        type = "text"
        """
      And the file "content/index.md":
        """
        +++
        featured = true
        +++
        """
      When the site is loaded
      Then the record "/" has featured = true
      And the record "/" has tags = ["general"]
      And the record "/" has no field summary

    Scenario: A default must itself be valid for the field
      Given the file "models/page.toml":
        """
        [fields.kind]
        type = "select"
        choices = ["note"]
        default = "poem"
        """
      And the empty file "content/index.md"
      When the site is loaded
      Then loading fails with the error "motabhai::model::invalid_default" at "models/page.toml:4:11"
