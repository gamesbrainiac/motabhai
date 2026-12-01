# New steps (defined in crates/motabhai/tests/bdd/steps/notebooks.rs):
#
#   Given the notebook "<path>" with the cells:            (table: kind, source, optional output)
#   Given the notebook "<path>" with the metadata:         (doc string of JSON for metadata.motabhai)
#   Given the fixture notebook "<name>" as "<path>"
#   Then the model "<id>" allows the formats "<a, b>"
#   Then the built file "<path>" contains this text <n> times:
#   Given|When the state of the file "<path>" is remembered
#   Then the file "<path>" is unchanged
#
# A record's format is checked by rendering `{{ this.format }}` with the
# existing `is rendered with:` step.
Feature: Notebooks
  A record's content can be a Jupyter notebook, `index.ipynb`, for the models
  that list `"notebook"` in `formats`. The notebook's cells are the body and
  its fields are in `metadata.motabhai`.

  Background:
    Given a new site
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"
      """
    And the file "models/blog.toml":
      """
      [children]
      model = "blog-post"
      """
    And the file "models/blog-post.toml":
      """
      [model]
      formats = ["markdown", "notebook"]

      [fields.title]
      type = "string"

      [fields.date]
      type = "date"

      [fields.tags]
      type = "strings"

      [fields.body]
      type = "markdown"
      body = true
      """
    And the file "templates/page.html":
      """
      {{ this.title }}
      """
    And the file "templates/blog.html":
      """
      Blog
      """
    And the file "templates/blog-post.html":
      """
      <h1>{{ this.title }}</h1><main>{{ this.body }}</main>
      """
    And the empty file "content/index.md"
    And the file "content/blog/index.md":
      """
      +++
      _model = "blog"
      +++
      """

  # spec: notebook-content/A model opts in to the notebook format
  Rule: A model opts in to the notebook format

    Scenario: The default is Markdown only
      Given the file "models/blog-post.toml":
        """
        [fields.title]
        type = "string"
        """
      When the site is loaded
      Then the model "blog-post" allows the formats "markdown"

    Scenario: A model allows both formats
      When the site is loaded
      Then loading succeeds
      And the model "blog-post" allows the formats "markdown, notebook"

    Scenario Outline: A bad formats value is reported: <value>
      Given the file "models/blog-post.toml":
        """
        [model]
        formats = <value>
        """
      When the site is loaded
      Then loading fails with the error "motabhai::model::invalid_formats" at "models/blog-post.toml:2:11"

      Examples:
        | value                    |
        | []                       |
        | ["pdf"]                  |
        | "notebook"               |
        | ["notebook", "notebook"] |

    Scenario: A notebook model needs a body field
      Given the file "models/blog-post.toml":
        """
        [model]
        formats = ["notebook"]

        [fields.title]
        type = "string"
        """
      When the site is loaded
      Then loading fails with the error "motabhai::model::notebook_needs_body" at "models/blog-post.toml:2:11"

    Scenario: A notebook model cannot have flow fields
      Given the file "models/blog-post.toml":
        """
        [model]
        formats = ["notebook"]

        [fields.body]
        type = "markdown"
        body = true

        [fields.content]
        type = "flow"
        """
      When the site is loaded
      Then loading fails with the error "motabhai::model::notebook_with_flow" at "models/blog-post.toml:9:8"

  # spec: notebook-content/A notebook record is an index.ipynb
  Rule: A notebook record is an index.ipynb

    Scenario: A directory with index.ipynb is a record
      Given the notebook "content/blog/analysis/index.ipynb" with the cells:
        | kind     | source |
        | markdown | Hello  |
      When the site is loaded
      Then loading succeeds
      And the record "/blog/analysis" has _model = "blog-post"
      When the record "/blog/analysis" is rendered with:
        """
        {{ this.format }}
        """
      Then the result is "notebook"

    Scenario: Both files is an error
      Given the file "content/blog/both/index.md":
        """
        +++
        title = "Both"
        +++
        """
      And the notebook "content/blog/both/index.ipynb" with the cells:
        | kind     | source |
        | markdown | Hello  |
      When the site is loaded
      Then loading fails with the error "motabhai::content::two_content_files" at "content/blog/both"

    Scenario: Another notebook file is an attachment
      Given the file "content/blog/post/index.md":
        """
        +++
        title = "Post"
        +++
        """
      And the notebook "content/blog/post/data.ipynb" with the cells:
        | kind | source    |
        | code | print(1)  |
      When the site is loaded
      Then loading succeeds
      And the record "/blog/post" has the attachments:
        | id         | path                   | url                    |
        | data.ipynb | /blog/post/data.ipynb  | /blog/post/data.ipynb  |

  # spec: notebook-content/Only allowing models may have notebook records
  Rule: Only allowing models may have notebook records

    Scenario: A notebook under a Markdown-only model is refused
      Given the notebook "content/about/index.ipynb" with the metadata:
        """
        {"_model": "page"}
        """
      When the site is loaded
      Then loading fails with the error "motabhai::content::format_not_allowed" at "content/about/index.ipynb"

    Scenario: A Markdown record under a notebook-only model is refused
      Given the file "models/notes.toml":
        """
        [model]
        formats = ["notebook"]

        [fields.body]
        type = "markdown"
        body = true
        """
      And the file "content/notes/index.md":
        """
        +++
        _model = "notes"
        +++

        Some text.
        """
      When the site is loaded
      Then loading fails with the error "motabhai::content::format_not_allowed" at "content/notes/index.md:2:10"

  # spec: notebook-content/Fields live in the notebook's metadata
  Rule: Fields live in the notebook's metadata

    Scenario: Fields are read from metadata
      Given the notebook "content/blog/analysis/index.ipynb" with the metadata:
        """
        {"title": "Analysis", "date": "2026-11-30", "tags": ["data", "python"]}
        """
      When the site is loaded
      Then loading succeeds
      And the record "/blog/analysis" has title = "Analysis"
      And the record "/blog/analysis" has date = 2026-11-30
      And the record "/blog/analysis" has tags = ["data", "python"]

    Scenario: The model comes from metadata
      Given the file "models/report.toml":
        """
        [model]
        formats = ["notebook"]

        [fields.body]
        type = "markdown"
        body = true
        """
      And the notebook "content/blog/analysis/index.ipynb" with the metadata:
        """
        {"_model": "report"}
        """
      When the site is loaded
      Then loading succeeds
      And the record "/blog/analysis" has _model = "report"

    Scenario: A missing required field is reported
      Given the file "models/blog-post.toml":
        """
        [model]
        formats = ["markdown", "notebook"]

        [fields.title]
        type = "string"
        required = true

        [fields.body]
        type = "markdown"
        body = true
        """
      And the notebook "content/blog/analysis/index.ipynb" with the cells:
        | kind     | source |
        | markdown | Hello  |
      When the site is loaded
      Then loading fails with the error "motabhai::content::missing_field" at "content/blog/analysis/index.ipynb"

    Scenario: A wrongly typed value is reported
      Given the notebook "content/blog/analysis/index.ipynb" with the metadata:
        """
        {"title": 3}
        """
      When the site is loaded
      Then loading fails with the error "motabhai::field::wrong_type" at "content/blog/analysis/index.ipynb"

  # spec: notebook-content/The notebook's cells are the body
  Rule: The notebook's cells are the body

    Scenario: Setting the body in metadata is an error
      Given the notebook "content/blog/analysis/index.ipynb" with the metadata:
        """
        {"title": "Analysis", "body": "Text"}
        """
      When the site is loaded
      Then loading fails with the error "motabhai::content::notebook_body_in_metadata" at "content/blog/analysis/index.ipynb"

    Scenario: A notebook without cells is an empty post
      Given the file "content/blog/empty/index.ipynb":
        """
        {
         "cells": [],
         "metadata": {"motabhai": {"title": "Empty"}},
         "nbformat": 4,
         "nbformat_minor": 5
        }
        """
      When the site is built
      Then building succeeds
      And the built file "blog/empty/index.html" contains "<h1>Empty</h1><main></main>"

  # spec: notebook-content/Only valid version 4 notebooks are read
  Rule: Only valid version 4 notebooks are read

    Scenario: Broken JSON is reported with its position
      Given the file "content/blog/broken/index.ipynb":
        """
        {
         "cells": [],
         "metadata": {},
         "nbformat": 4,
         "nbformat_minor": 5
        """
      When the site is loaded
      Then loading fails with the error "motabhai::content::invalid_notebook" at "content/blog/broken/index.ipynb:6:1"

    Scenario: An old notebook version is refused
      Given the file "content/blog/old/index.ipynb":
        """
        {
         "cells": [],
         "metadata": {},
         "nbformat": 3,
         "nbformat_minor": 0
        }
        """
      When the site is loaded
      Then loading fails with the error "motabhai::content::unsupported_notebook_version" at "content/blog/old/index.ipynb"

    Scenario: Both source forms are read
      Given the file "content/blog/forms/index.ipynb":
        """
        {
         "cells": [
          {"cell_type": "markdown", "metadata": {}, "source": "a\nb"},
          {"cell_type": "markdown", "metadata": {}, "source": ["a\n", "b"]}
         ],
         "metadata": {"motabhai": {"title": "Forms"}},
         "nbformat": 4,
         "nbformat_minor": 4
        }
        """
      When the site is built
      Then building succeeds
      And the built file "blog/forms/index.html" contains this text 2 times:
        """
        <p>a
        b</p>
        """

  # spec: notebook-content/Translations of a notebook post are notebooks
  Rule: Translations of a notebook post are notebooks

    Background:
      Given the file "motabhai.toml":
        """
        [project]
        name = "Site"
        language = "en"

        [alternatives.en]
        name = "English"

        [alternatives.de]
        name = "Deutsch"
        """

    Scenario: A translated notebook
      Given the notebook "content/blog/analysis/index.ipynb" with the cells:
        | kind     | source      |
        | markdown | Hello world |
      And the notebook "content/blog/analysis/index.ipynb" with the metadata:
        """
        {"title": "Analysis"}
        """
      And the notebook "content/blog/analysis/index.de.ipynb" with the cells:
        | kind     | source     |
        | markdown | Hallo Welt |
      And the notebook "content/blog/analysis/index.de.ipynb" with the metadata:
        """
        {"title": "Analyse"}
        """
      When the site is built
      Then building succeeds
      And the built file "de/blog/analysis/index.html" contains "<h1>Analyse</h1>"
      And the built file "de/blog/analysis/index.html" contains "Hallo Welt"
      And the built file "blog/analysis/index.html" contains "Hello world"

    Scenario: A translation in the other format is refused
      Given the notebook "content/blog/analysis/index.ipynb" with the cells:
        | kind     | source      |
        | markdown | Hello world |
      And the file "content/blog/analysis/index.de.md":
        """
        +++
        title = "Analyse"
        +++

        Hallo Welt
        """
      When the site is loaded
      Then loading fails with the error "motabhai::content::translation_format_mismatch" at "content/blog/analysis/index.de.md:1:1"

  # spec: notebook-content/Notebook records behave as records everywhere else
  Rule: Notebook records behave as records everywhere else

    Scenario: A notebook post is listed with Markdown posts
      Given the file "content/blog/first/index.md":
        """
        +++
        title = "First"
        date = 2026-11-01
        +++

        Text.
        """
      And the notebook "content/blog/second/index.ipynb" with the metadata:
        """
        {"title": "Second", "date": "2026-11-30"}
        """
      When the site is loaded
      And I query the children of "/blog"
      And I order by "date"
      Then the query returns, in order:
        | /blog/first  |
        | /blog/second |

    Scenario: A hidden notebook post is not built
      Given the notebook "content/blog/draft/index.ipynb" with the metadata:
        """
        {"title": "Draft", "_hidden": true}
        """
      When the site is built
      Then building succeeds
      And there is no built file "blog/draft/index.html"
