Feature: Models
  Every record has a model, a file in `models/` that declares its fields,
  their types, and how the record's children and attachments behave.

  Background:
    Given a new site
    And the empty file "content/index.md"

  Rule: Every part of a model is optional and has a default

    Scenario: An empty model file is a valid model
      Given the empty file "models/page.toml"
      When the site is loaded
      Then the site has 1 model
      And the model "page" has the label "Page"
      And the model "page" uses the template "page.html"

    Scenario: Labels default to the humanised id and fields keep their order
      Given the file "models/page.toml":
        """
        [fields.zeta]
        type = "string"

        [fields.pub_date]
        type = "date"
        required = true

        [fields.alpha]
        type = "integer"
        label = "Alpha value"

        [fields.body]
        type = "markdown"
        body = true
        """
      And the file "content/index.md":
        """
        +++
        pub_date = 2026-11-29
        +++
        """
      And the empty file "models/blog-post.toml"
      When the site is loaded
      Then the model "blog-post" has the label "Blog post"
      And the model "page" has the fields:
        | name     | type     | label       | required | body |
        | zeta     | string   | Zeta        | no       | no   |
        | pub_date | date     | Pub date    | yes      | no   |
        | alpha    | integer  | Alpha value | no       | no   |
        | body     | markdown | Body        | no       | yes  |

    Scenario: The label and template can be set
      Given the file "models/page.toml":
        """
        [model]
        label = "Simple page"
        template = "simple.html"
        """
      When the site is loaded
      Then the model "page" has the label "Simple page"
      And the model "page" uses the template "simple.html"

  Rule: Mistakes in a model are reported at their location, all at once

    Scenario: Every field rule is checked
      Given the file "models/page.toml":
        """
        [fields.Title]
        type = "string"

        [fields.a]
        type = "strng"

        [fields.b]
        type = "integer"
        body = true

        [fields.c]
        type = "string"
        choices = ["x"]

        [fields.d]
        type = "select"

        [fields.e]
        type = "integer"
        required = true
        default = 1

        [fields.f]
        type = "integer"
        default = "one"

        [fields.g]
        type = "markdown"
        body = true

        [fields.h]
        type = "text"
        body = true
        """
      When the site is loaded
      Then loading fails with these errors:
        | code                                  | location              |
        | motabhai::model::invalid_field_name    | models/page.toml:1:9  |
        | motabhai::model::unknown_field_type    | models/page.toml:5:8  |
        | motabhai::model::invalid_body_type     | models/page.toml:9:8  |
        | motabhai::model::unexpected_choices    | models/page.toml:13:11 |
        | motabhai::model::missing_choices       | models/page.toml:16:8 |
        | motabhai::model::required_with_default | models/page.toml:21:11 |
        | motabhai::model::invalid_default       | models/page.toml:25:11 |
        | motabhai::model::multiple_body_fields  | models/page.toml:31:9 |

    Scenario: Empty choices and a default on the body are rejected
      Given the file "models/page.toml":
        """
        [fields.kind]
        type = "select"
        choices = []

        [fields.body]
        type = "markdown"
        body = true
        default = "x"
        """
      When the site is loaded
      Then loading fails with these errors:
        | code                              | location              |
        | motabhai::model::missing_choices   | models/page.toml:3:11 |
        | motabhai::model::body_with_default | models/page.toml:8:11 |

    Scenario Outline: The field name "<name>" is reserved for templates
      Templates read a record's parent, children, attachments, URL path,
      siblings, languages, pagination and tag pages as `this.<name>`, so no
      field can use these names.

      Given the file "models/page.toml":
        """
        [fields.<name>]
        type = "string"
        """
      When the site is loaded
      Then loading fails with the error "motabhai::model::reserved_field_name" at "models/page.toml:1:9"

      Examples:
        | name        |
        | parent      |
        | children    |
        | attachments |
        | url_path    |
        | prev        |
        | next        |
        | alternatives |
        | pagination  |
        | tag_pages   |

    Scenario Outline: Settings of `[<table>]` are checked
      Given the file "models/page.toml":
        """
        [<table>]
        <setting>
        """
      When the site is loaded
      Then loading fails with the error "<code>" at "models/page.toml:2:<column>"

      Examples:
        | table      | setting             | code                                | column |
        | pagination | per_page = 0        | motabhai::model::invalid_count      | 12     |
        | pagination | url_suffix = "a/b"  | motabhai::model::invalid_url_segment | 14     |
        | tags       | field = "Tags"      | motabhai::model::invalid_field_name | 9      |
        | tags       | template = ""       | motabhai::model::empty_template     | 12     |
        | tags       | url_suffix = ".."   | motabhai::model::invalid_url_segment | 14     |
        | feed       | limit = -1          | motabhai::model::invalid_count      | 9      |
        | feed       | filename = "a b"    | motabhai::model::invalid_url_segment | 12     |
        | feed       | item_date = "_date" | motabhai::model::invalid_field_name | 13     |

    Scenario: Child settings must name real models and fields
      Given the file "models/page.toml":
        """
        [children]
        model = "post"
        allowed_models = ["page", "nope"]
        order_by = ["-Title"]
        """
      When the site is loaded
      Then loading fails with these errors:
        | code                                | location              |
        | motabhai::model::unknown_model       | models/page.toml:2:9  |
        | motabhai::model::unknown_model       | models/page.toml:3:27 |
        | motabhai::model::default_not_allowed | models/page.toml:2:9  |
        | motabhai::model::invalid_order_by    | models/page.toml:4:13 |

    Scenario: Unknown keys in a model are rejected
      Given the file "models/page.toml":
        """
        [fields.title]
        type = "string"
        requird = true
        """
      When the site is loaded
      Then loading fails with the error "motabhai::toml" at "models/page.toml:3:1"

    Scenario: An empty template name is rejected
      Given the file "models/page.toml":
        """
        [model]
        template = " "
        """
      When the site is loaded
      Then loading fails with the error "motabhai::model::empty_template" at "models/page.toml:2:12"

    Scenario: A model file name must be a valid id
      Given the empty file "models/page.toml"
      And the empty file "models/Blog Post.toml"
      When the site is loaded
      Then loading fails with the error "motabhai::model::invalid_id" at "models/Blog Post.toml"

    Scenario: Content using a broken model is not validated against it
      Given the file "models/page.toml":
        """
        [fields.x]
        type = "nope"
        """
      And the file "content/index.md":
        """
        +++
        anything = 1
        +++
        Body text.
        """
      When the site is loaded
      Then loading fails with the error "motabhai::model::unknown_field_type" at "models/page.toml:2:8"

    Scenario: Files other than .toml in models/ are ignored
      Given the empty file "models/page.toml"
      And the file "models/notes.txt":
        """
        Not a model.
        """
      When the site is loaded
      Then the site has 1 model

    # macOS writes `._name` files beside copied files, and editors and other
    # tools leave dot-files behind; content, templates, assets and databags
    # skip them too.
    Scenario Outline: Files whose names start with a dot are ignored, such as "<name>"
      Given the empty file "models/page.toml"
      And the file "models/<name>":
        """
        not [valid toml
        """
      When the site is loaded
      Then loading succeeds
      And the site has 1 model

      Examples:
        | name        |
        | ._page.toml |
        | .draft.toml |
