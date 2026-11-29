Feature: Content files
  Each record is a directory under `content/` with an `index.md`: optional
  TOML front matter between `+++` lines, then a Markdown body. Keys starting
  with `_` are system fields; every other key must be a field of the model.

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
    And the file "models/note.toml":
      """
      [fields.title]
      type = "string"
      """

  Rule: Front matter and body are split at the +++ lines

    Scenario: The body goes to the model's body field, trimmed
      Given the file "content/index.md":
        """
        +++
        title = "Home"
        +++

        # Welcome

        Some *Markdown*.

        """
      When the site is loaded
      Then the record "/" has title = "Home"
      And the record "/" has the Markdown body:
        """
        # Welcome

        Some *Markdown*.
        """

    Scenario: A file without front matter is all body
      Given the file "models/page.toml":
        """
        [fields.body]
        type = "markdown"
        body = true
        """
      And the file "content/index.md":
        """
        Just text.
        """
      When the site is loaded
      Then the record "/" has the Markdown body:
        """
        Just text.
        """

    Scenario: An empty body leaves the body field unset
      Given the file "content/index.md":
        """
        +++
        title = "Home"
        +++
        """
      When the site is loaded
      Then the record "/" has no field body

    Scenario: Front matter that is never closed is reported where it opens
      Given the file "content/index.md":
        """
        +++
        title = "Home"
        """
      When the site is loaded
      Then loading fails with the error "motabhai::content::unclosed_front_matter" at "content/index.md:1:1"

    Scenario: A TOML error points at its line in the whole file
      Given the file "content/index.md":
        """
        +++
        title = "Once"
        title = "Twice"
        +++
        """
      When the site is loaded
      Then loading fails with the error "motabhai::toml" at "content/index.md:3:1"

  Rule: Content is validated against its model, and every problem is reported

    Scenario: All problems across all files are collected
      Given the file "content/index.md":
        """
        +++
        title = "Home"
        subtitle = "Not a field"
        +++
        """
      And the file "content/a/index.md":
        """
        +++
        body = "Not here"
        +++
        """
      And the file "content/b/index.md":
        """
        +++
        _model = "note"
        title = "Note"
        +++

        Notes have no body field.
        """
      When the site is loaded
      Then loading fails with these errors:
        | code                                    | location               |
        | motabhai::content::unknown_field        | content/index.md:3:1   |
        | motabhai::content::body_in_front_matter | content/a/index.md:2:1 |
        | motabhai::content::missing_field        | content/a/index.md:1:1 |
        | motabhai::content::unexpected_body      | content/b/index.md:6:1 |

    Scenario: An invalid value is not also reported as missing
      Given the file "content/index.md":
        """
        +++
        title = 42
        +++
        """
      When the site is loaded
      Then loading fails with the error "motabhai::field::wrong_type" at "content/index.md:2:9"

    Scenario: Every directory needs an index.md
      Given the empty file "content/index.md"
      And the file "content/photos/cat.jpg":
        """
        not really a photo
        """
      When the site is loaded
      Then loading fails with these errors:
        | code                             | location             |
        | motabhai::content::missing_field | content/index.md:1:1 |
        | motabhai::content::missing_index | content/photos       |

    Scenario: A site needs a root record
      When the site is loaded
      Then loading fails with the error "motabhai::content::missing_index" at "content"

  Rule: System fields control how a record is treated

    Scenario: The model comes from _model, then the parent, then "page"
      Given the file "models/list.toml":
        """
        [children]
        model = "note"
        """
      And the file "content/index.md":
        """
        +++
        title = "Home"
        +++
        """
      And the file "content/notes/index.md":
        """
        +++
        _model = "list"
        +++
        """
      And the empty file "content/notes/one/index.md"
      When the site is loaded
      Then the record "/" has _model = "page"
      And the record "/notes" has _model = "list"
      And the record "/notes/one" has _model = "note"

    Scenario: The template comes from _template, then the model
      Given the file "content/index.md":
        """
        +++
        title = "Home"
        _template = "home.html"
        +++
        """
      And the file "content/a/index.md":
        """
        +++
        _model = "note"
        +++
        """
      When the site is loaded
      Then the record "/" has _template = "home.html"
      And the record "/a" has _template = "note.html"

    Scenario: _id and _path come from the location on disk
      Given the file "content/index.md":
        """
        +++
        title = "Home"
        +++
        """
      And the file "content/blog/first-post/index.md":
        """
        +++
        title = "First"
        +++
        """
      And the file "content/blog/index.md":
        """
        +++
        title = "Blog"
        +++
        """
      When the site is loaded
      Then the record "/" has _id = ""
      And the record "/" has _path = "/"
      And the record "/blog/first-post" has _id = "first-post"
      And the record "/blog/first-post" has _path = "/blog/first-post"

    Scenario: Records are visible and discoverable unless they say otherwise
      Given the file "content/index.md":
        """
        +++
        title = "Home"
        +++
        """
      And the file "content/a/index.md":
        """
        +++
        title = "A"
        _hidden = true
        _discoverable = false
        +++
        """
      When the site is loaded
      Then the record "/" has _hidden = false
      And the record "/" has _discoverable = true
      And the record "/a" has _hidden = true
      And the record "/a" has _discoverable = false

    Scenario: Mistakes in system fields are reported
      Given the file "content/index.md":
        """
        +++
        title = "Home"
        _slug = "home"
        _hiden = true
        _id = "other"
        _path = "/x"
        _hidden = "yes"
        _model = 1
        +++
        """
      When the site is loaded
      Then loading fails with these errors:
        | code                                      | location             |
        | motabhai::content::unknown_system_field   | content/index.md:4:1 |
        | motabhai::content::read_only_system_field | content/index.md:5:1 |
        | motabhai::content::read_only_system_field | content/index.md:6:1 |
        | motabhai::field::wrong_type               | content/index.md:7:11 |
        | motabhai::field::wrong_type               | content/index.md:8:10 |
        | motabhai::content::slug_on_root           | content/index.md:3:9 |

    Scenario: A model that does not exist is reported at _model
      Given the file "content/index.md":
        """
        +++
        _model = "nope"
        +++
        """
      When the site is loaded
      Then loading fails with the error "motabhai::content::unknown_model" at "content/index.md:2:10"

    Scenario: A record with no model and no "page" model is reported
      Given a new site
      And the empty file "content/index.md"
      When the site is loaded
      Then loading fails with the error "motabhai::content::no_model" at "content/index.md:1:1"

    Scenario Outline: A slug must be a clean URL segment: <slug>
      Given the file "content/index.md":
        """
        +++
        title = "Home"
        +++
        """
      And the file "content/a/index.md":
        """
        +++
        title = "A"
        _slug = "<slug>"
        +++
        """
      When the site is loaded
      Then loading fails with the error "motabhai::content::invalid_slug" at "content/a/index.md:3:9"

      Examples:
        | slug      |
        | two words |
        | /leading  |
        | trailing/ |
        | a//b      |
        | ../up     |
        | what?     |
