Feature: Saving records
  The admin UI writes what is typed into its forms back to content files.
  Each field's input is text, as a browser sends it, and is turned into TOML
  for the field's type. Only what changed is rewritten: comments, key order,
  quoting and spacing of everything else survive. Nothing is written unless
  the result is a valid record.

  Background:
    Given a new site
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"
      required = true

      [fields.summary]
      type = "text"

      [fields.price]
      type = "integer"

      [fields.rating]
      type = "float"

      [fields.featured]
      type = "boolean"

      [fields.published]
      type = "date"

      [fields.updated]
      type = "datetime"

      [fields.link]
      type = "url"

      [fields.colour]
      type = "select"
      choices = ["red", "green"]

      [fields.extras]
      type = "checkboxes"
      choices = ["wifi", "parking", "pool"]

      [fields.tags]
      type = "strings"

      [fields.body]
      type = "markdown"
      body = true
      """
    And the file "content/index.md":
      """
      +++
      title = "Home"
      +++
      """

  Rule: Changed values are written, and everything else is kept

    Scenario: Editing one field keeps comments, order and formatting
      Given the file "content/index.md":
        """
        +++
        # The home page
        tags = [ "a",  "b" ]
        title = 'Home'   # shown in the browser tab

        price = 0x10
        +++

        Some *body* text.
        """
      When the record "/" is saved with:
        | field | value   |
        | title | Welcome |
      Then saving succeeds
      And the file "content/index.md" is:
        """
        +++
        # The home page
        tags = [ "a",  "b" ]
        title = "Welcome"   # shown in the browser tab

        price = 0x10
        +++

        Some *body* text.
        """

    Scenario: Values that mean the same as the file's are not rewritten
      Given the file "content/index.md":
        """
        +++
        title = 'Home'
        price = 0x10
        rating = 2
        tags = [ "a",  "b" ]
        published = 2026-11-29
        +++
        Body
        """
      When the record "/" is saved with:
        | field     | value      |
        | title     | Home       |
        | price     | 16         |
        | rating    | 2.0        |
        | tags      | a\nb       |
        | published | 2026-11-29 |
        | body      | Body       |
      Then saving succeeds
      And the file "content/index.md" is:
        """
        +++
        title = 'Home'
        price = 0x10
        rating = 2
        tags = [ "a",  "b" ]
        published = 2026-11-29
        +++
        Body
        """

    Scenario Outline: Each field type is written as TOML
      When the record "/" is saved with:
        | field   | value   |
        | <field> | <typed> |
      Then saving succeeds
      And the file "content/index.md" contains '<written>'

      Examples:
        | field     | typed               | written                         |
        | price     | 42                  | price = 42                      |
        | price     | -7                  | price = -7                      |
        | rating    | 4.5                 | rating = 4.5                    |
        | rating    | 3                   | rating = 3.0                    |
        | featured  | true                | featured = true                 |
        | published | 2026-11-29          | published = 2026-11-29          |
        | updated   | 2026-11-29T09:30:00 | updated = 2026-11-29T09:30:00   |
        | updated   | 2026-11-29T09:30+01:00 | updated = 2026-11-29T09:30+01:00 |
        | link      | /about/             | link = "/about/"                |
        | colour    | green               | colour = "green"                |
        | tags      | rust\ncms           | tags = ["rust", "cms"]          |
        | tags      | \n rust \n\n cms\n  | tags = ["rust", "cms"]          |

    Scenario: Quotes and backslashes are written so TOML reads them back unchanged
      Given the file "models/page.toml":
        """
        [fields.title]
        type = "string"

        [fields.link]
        type = "url"
        """
      When the record "/" is saved with:
        | field | value      |
        | title | Say "hi"   |
        | link  | C:\\path   |
      Then saving succeeds
      And the file "content/index.md" is:
        """
        +++
        title = 'Say "hi"'
        link = 'C:\path'
        +++
        """
      When the site is loaded
      Then the record "/" has title = 'Say "hi"'

    Scenario: Typed text is trimmed, and a browser's line breaks become plain ones
      When the record "/" is saved with:
        | field | value      |
        | title | \n Home \n |
        | body  | \n\nHi     |
      Then saving succeeds
      And the file "content/index.md" is:
        """
        +++
        title = "Home"
        +++

        Hi
        """

    Scenario: Multi-line text is written as a multi-line string
      When the record "/" is saved with:
        | field   | value              |
        | summary | Line one\nLine two |
      Then saving succeeds
      And the file "content/index.md" is:
        ```
        +++
        title = "Home"
        summary = """
        Line one
        Line two"""
        +++
        ```

    Scenario: Each ticked checkbox is one value, written in the order of the choices
      When the record "/" is saved with:
        | field  | value |
        | extras | wifi  |
        | extras | pool  |
      Then saving succeeds
      And the file "content/index.md" contains 'extras = ["wifi", "pool"]'

    Scenario: A new field is placed after the fields before it in the model
      Given the file "content/index.md":
        """
        +++
        title = "Home"
        tags = ["a"]
        +++
        """
      When the record "/" is saved with:
        | field  | value |
        | rating | 1.5   |
        | price  | 3     |
      Then saving succeeds
      And the file "content/index.md" is:
        """
        +++
        title = "Home"
        price = 3
        rating = 1.5
        tags = ["a"]
        +++
        """

    Scenario: Emptying a field removes it, so its default applies again
      Given the file "content/index.md":
        """
        +++
        title = "Home"
        price = 3
        tags = ["a"]
        extras = ["wifi"]
        +++
        """
      When the record "/" is saved with:
        | field  | value |
        | price  |       |
        | tags   |       |
        | extras |       |
      Then saving succeeds
      And the file "content/index.md" is:
        """
        +++
        title = "Home"
        +++
        """

    Scenario: A field left out stays out while its input matches what the record shows
      Given the file "models/page.toml":
        """
        [fields.title]
        type = "string"

        [fields.featured]
        type = "boolean"

        [fields.colour]
        type = "select"
        choices = ["red", "green"]
        default = "red"
        """
      When the record "/" is saved with:
        | field    | value |
        | featured | false |
        | colour   | red   |
      Then saving succeeds
      And the file "content/index.md" is:
        """
        +++
        title = "Home"
        +++
        """

    Scenario: An unticked boolean that was set is written as false
      Given the file "content/index.md":
        """
        +++
        title = "Home"
        featured = true
        +++
        """
      When the record "/" is saved with:
        | field    | value |
        | featured | false |
      Then saving succeeds
      And the file "content/index.md" contains "featured = false"

    Scenario: The body is written after the front matter
      When the record "/" is saved with:
        | field | value                 |
        | body  | # Hello\n\nA *story*. |
      Then saving succeeds
      And the file "content/index.md" is:
        """
        +++
        title = "Home"
        +++

        # Hello

        A *story*.
        """

    Scenario: A file without front matter gets some when a field is set
      Given the file "models/page.toml":
        """
        [fields.title]
        type = "string"

        [fields.body]
        type = "markdown"
        body = true
        """
      And the file "content/index.md":
        """
        Just a body.
        """
      When the record "/" is saved with:
        | field | value |
        | title | Home  |
      Then saving succeeds
      And the file "content/index.md" is:
        """
        +++
        title = "Home"
        +++
        Just a body.
        """

    Scenario: Fields that are not part of the edit are left alone
      Given the file "content/index.md":
        """
        +++
        title = "Home"
        price = 3
        +++
        """
      When the record "/" is saved with:
        | field  | value |
        | rating | 1.5   |
      Then saving succeeds
      And the file "content/index.md" contains "price = 3"

  Rule: System fields can be set and cleared

    Scenario: Setting system fields writes them before the model's fields
      Given the file "content/about/index.md":
        """
        +++
        title = "About"
        +++
        """
      When the record "/about" is saved with:
        | field          | value      |
        | _slug          | about-us   |
        | _hidden        | true       |
        | _redirect_from | /old/\n/x/ |
      Then saving succeeds
      And the file "content/about/index.md" is:
        """
        +++
        _slug = "about-us"
        _hidden = true
        _redirect_from = ["/old/", "/x/"]
        title = "About"
        +++
        """

    Scenario: An empty system field is removed, so the record inherits again
      Given the file "content/about/index.md":
        """
        +++
        _hidden = false
        _slug = "about-us"
        title = "About"
        +++
        """
      When the record "/about" is saved with:
        | field   | value |
        | _hidden |       |
        | _slug   |       |
      Then saving succeeds
      And the file "content/about/index.md" is:
        """
        +++
        title = "About"
        +++
        """

  Rule: Invalid input is refused and nothing is written

    Scenario Outline: A value the field cannot take is refused
      When the record "/" is saved with:
        | field   | value   |
        | <field> | <typed> |
      Then saving fails with the error "<code>" on "<field>"
      And the file "content/index.md" is:
        """
        +++
        title = "Home"
        +++
        """

      Examples:
        | field     | typed      | code                            |
        | price     | ten        | motabhai::field::wrong_type     |
        | price     | 1.5        | motabhai::field::wrong_type     |
        | rating    | fast       | motabhai::field::wrong_type     |
        | published | 29/11/2026 | motabhai::field::wrong_type     |
        | published | 2026-11-29T09:30:00 | motabhai::field::wrong_type |
        | updated   | 2026-11-29 | motabhai::field::wrong_type     |
        | colour    | purple     | motabhai::field::invalid_choice |
        | extras    | sauna      | motabhai::field::invalid_choice |
        | title     | Two\nlines | motabhai::field::multiline      |
        | link      | not a url  | motabhai::field::invalid_url    |
        | title     |            | motabhai::content::missing_field |
        | _slug     | a b        | motabhai::content::invalid_slug |
        | _hidden   | maybe      | motabhai::field::wrong_type     |

    Scenario: A record that would not load is refused
      Given the file "models/blog.toml":
        """
        [children]
        slug_format = "{pub_date}"

        [fields.title]
        type = "string"
        """
      And the file "models/post.toml":
        """
        [fields.pub_date]
        type = "date"
        """
      And the file "content/blog/index.md":
        """
        +++
        _model = "blog"
        +++
        """
      And the file "content/blog/hello/index.md":
        """
        +++
        _model = "post"
        pub_date = 2026-11-29
        +++
        """
      When the record "/blog/hello" is saved with:
        | field    | value |
        | pub_date |       |
      Then saving fails with the error "motabhai::content::invalid_slug_format" on ""

  Rule: A translation is saved to its own file

    Background:
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"

        [alternatives.de]
        name = "Deutsch"
        """

    Scenario: Only the fields typed in are written to the translation
      When the record "de:/" is saved with:
        | field   | value      |
        | title   | Startseite |
        | summary |            |
        | price   |            |
      Then saving succeeds
      And the file "content/index.de.md" is:
        """
        +++
        title = "Startseite"
        +++
        """
      And the file "content/index.md" is:
        """
        +++
        title = "Home"
        +++
        """

    Scenario: Emptying every field of a translation leaves it falling back
      Given the file "content/index.de.md":
        """
        +++
        title = "Startseite"
        +++
        """
      When the record "de:/" is saved with:
        | field | value |
        | title |       |
      Then saving succeeds
      And the file "content/index.de.md" is:
        """
        +++
        +++
        """

    Scenario: Input that matches the primary language is not copied into the translation
      When the record "de:/" is saved with:
        | field | value |
        | title | Home  |
      Then saving succeeds
      And there is no file "content/index.de.md"
