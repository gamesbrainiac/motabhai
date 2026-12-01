# New steps (their definitions are written with the editing code, task 4.3):
#
# Saving. The key is a record's URL path, as in editing.feature. The cells
# of the record are the cells of its `index.ipynb`, numbered from 0 as in the
# file. These steps set `world.saved`, so the existing `Then saving succeeds`
# and `Then saving fails with the error "<code>" on "<field>"` apply to them.
#
#   Given the next save also changes the fields:
#       (table: field, value)
#     Remembers field changes, typed as in a form (the same text as the
#     `is saved with:` step), for the next one of the two When steps below. A
#     field that is not listed is posted as the page would post it, with its
#     current value.
#
#   When the record "<key>" is saved with the cells:
#       (table: from, kind, source)
#     Saves the record as the edit page posts it: one row per cell, in the new
#     order. `from` is the index of the cell in the file it came from (D6's
#     `_source`), empty for a new cell. Cells of the file that no row names
#     are removed. For a row with a `from`, an empty `kind` keeps that cell's
#     kind, and the source `(unchanged)` keeps its source as the file has it.
#     A new cell needs a kind and a source. `\n` in a source is a line break.
#     A kind that differs from the file's is a kind switch.
#
#   When the record "<key>" is saved without editing the cells
#     The same, with every cell as the file has it (kind, source and `from`
#     in the file's order), as when the edit page is opened and saved. Used
#     with the fields step, or on its own for a save that changes nothing.
#
#   Given the edit page of the record "<key>" is opened
#     Remembers the revision of the notebook as the edit page shows it. The
#     saves above post their cells with that revision from then on, as a
#     page opened at that moment would; without this step they post the
#     notebook's revision at the time of the save.
#
# Assertions. `<path>` is relative to the site's root. These read the file
# from disk and parse it as JSON, so they hold for any style of writing.
#
#   Then the notebook "<path>" has the cells:
#       (table: kind, source)
#     The file loads as a version 4 notebook (`nbformat` 4, cells with
#     `cell_type` and `source`) whose cells are these, in this order and no
#     others. `source` is the lines joined; `\n` is a line break.
#
#   Then the notebook "<path>" has "<pointer>" equal to '<json>'
#     The value at the JSON Pointer (RFC 6901, e.g. "/cells/1/id") equals the
#     JSON text, e.g. '"code"', '1', 'null', '["1"]', '{"keep": "me", "n": 1.5}'.
#     The text `(absent)` stands for "there is no such key or element"; use it
#     to assert a key was removed or never added.
#
#   Then the notebook "<path>" gives every cell an id of its own
#     Every cell has a non-empty string `id` and no two cells share one.
#
#   Then the lines of the file "<path>" that differ from its remembered text are all within the source of cell <n>
#     Compares the file's text with the text it had at the last
#     `the state of the file "<path>" is remembered` (that step must keep the
#     text as well as the hash) line by line, as `diff` does. Every line that
#     was removed or added must lie inside the `source` array of cell <n>
#     (from its `"source": [` line to its closing `]`), counting the cell's
#     position in the new file for added lines and in the old file for
#     removed ones. Passes with no differing lines only through the next step.
#
#   Then no line of the file "<path>" differs from its remembered text
#     The file's text equals the remembered text exactly (modification time
#     is not compared).
#
# Saving the results of a run (admin-notebook-execution, task 4.1). The edit
# page carries a run's outputs in the hidden inputs `_cells.<n>.outputs`
# (JSON, a list of nbformat outputs) and `_cells.<n>.execution_count`; no
# Jupyter is involved in these scenarios. These steps set up the next
# `saved with the cells:` and are forgotten by it. `<n>` is the cell's row in
# that table, counting from 0.
#
#   Given the next save runs cell <n> with the execution count <c> and the outputs:
#       (doc string: the JSON list of outputs)
#   Given the next save runs cell <n> with the outputs:
#       (the same, with no execution count: it is saved as null)
#   Given the next save runs cell <n> with <k> MB of output text
#     One stream output whose text is <k> MiB of "x", built in the step.
#   Given the next save's outputs of cell <n> were made from "<source>"
#     The page's `_cells.<n>.ran_source`: the source the run had (`\n` is a
#     line break).
#
#   Then the lines of the file "<path>" that differ from its remembered text are all within cell <n>
#     As the check for a cell's source below, for the whole cell: from the
#     `{` that opens it to the `}` that closes it.
#
# Creating, moving and deleting (task 4.4). These set `world.saved` too.
#
#   When a record is created under "<parent>" with the fields:
#   When a record is created under "<parent>" in the format "<format>" with the fields:
#   When a record is created under "<parent>" in the format "<format>" from the uploaded file "<path>" with the fields:
#       (table: field, value)
#     Creates a record as the New page form does: under the record <parent>
#     (a key), with the parent's default child model, its ID made from the
#     title, these field inputs and, in the first form, no format given (so
#     the model's first). <format> is `markdown` or `notebook`. The uploaded
#     file is read from <path> in the site and sent with its file name.
#
#   When the record "<key>" is moved under "<parent>" as "<id>"
#   When the record "<key>" is deleted
#
#   Then the refusal mentions "<text>"
#     Saving failed, and one of the problems' messages contains <text>.
#
# Existing steps used: the notebook "<p>" with the cells: (ids are
# "cell-<n>"; a code cell with an output gets the next execution count,
# 1, 2, ...; one without has `execution_count` null), the notebook "<p>" with
# the metadata:, the fixture notebook, the state of the file ... is
# remembered, the file ... is unchanged, the file ... contains / does not
# contain, saving succeeds, saving fails with the error ... on ..., there
# is no file ..., the site is loaded, loading succeeds, the record ... has
# <field> = <value>.
Feature: Saving notebook posts
  Saving a notebook record from the admin changes only what was edited: the
  sources of edited cells, the order and set of cells, kinds that were
  switched, and `metadata.motabhai`. Everything else Jupyter wrote stays as it
  was, in Jupyter's own style, and a save with no change writes nothing.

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

  # spec: admin-notebook-editor/Saving keeps the notebook intact
  Rule: Saving keeps the notebook intact

    Scenario: Saving without changes writes nothing
      Given the fixture notebook "basic.ipynb" as "content/blog/x/index.ipynb"
      And the state of the file "content/blog/x/index.ipynb" is remembered
      When the record "/blog/x" is saved without editing the cells
      Then saving succeeds
      And the file "content/blog/x/index.ipynb" is unchanged

    Scenario: A leftover out-of-date mark alone is no reason to write
      Given the notebook "content/blog/x/index.ipynb":
        """
        [{"cell_type": "code", "source": "print(2)", "execution_count": 3,
          "metadata": {"motabhai": {"stale_at": 2}},
          "outputs": [{"output_type": "stream", "name": "stdout", "text": "2\n"}]},
         {"cell_type": "markdown", "source": "Intro"}]
        """
      And the state of the file "content/blog/x/index.ipynb" is remembered
      When the record "/blog/x" is saved without editing the cells
      Then saving succeeds
      And the file "content/blog/x/index.ipynb" is unchanged
      When the record "/blog/x" is saved with the cells:
        | from | kind | source      |
        | 0    |      | (unchanged) |
        | 1    |      | Edited      |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/metadata/motabhai" equal to '(absent)'

    Scenario: A line break a browser sends differently is not an edit
      Given the notebook "content/blog/x/index.ipynb":
        """
        [{"cell_type": "code", "source": "a = 1\rb = 2\r\nc = 3", "execution_count": 1,
          "outputs": [{"output_type": "stream", "name": "stdout", "text": "1\n"}]},
         {"cell_type": "markdown", "source": "Intro"}]
        """
      And the state of the file "content/blog/x/index.ipynb" is remembered
      When the record "/blog/x" is saved with the cells:
        | from | kind | source                   |
        | 0    |      | a = 1\nb = 2\nc = 3      |
        | 1    |      | (unchanged)              |
      Then saving succeeds
      And the file "content/blog/x/index.ipynb" is unchanged

    Scenario: Saving the same fields again writes nothing
      Given the fixture notebook "basic.ipynb" as "content/blog/x/index.ipynb"
      And the next save also changes the fields:
        | field | value      |
        | date  | 2026-12-01 |
      And the record "/blog/x" is saved without editing the cells
      And the state of the file "content/blog/x/index.ipynb" is remembered
      And the next save also changes the fields:
        | field | value      |
        | date  | 2026-12-01 |
      When the record "/blog/x" is saved without editing the cells
      Then saving succeeds
      And the file "content/blog/x/index.ipynb" is unchanged

    Scenario: Editing one cell keeps the rest
      Given the fixture notebook "basic.ipynb" as "content/blog/x/index.ipynb"
      When the record "/blog/x" is saved with the cells:
        | from | kind | source                                                         |
        | 0    |      | # Basic notebook\n\nA café — naïve ✓ test with *emphasis* too. |
        | 1    |      | (unchanged)                                                    |
        | 2    |      | (unchanged)                                                    |
        | 3    |      | (unchanged)                                                    |
        | 4    |      | (unchanged)                                                    |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/source" equal to '["# Basic notebook\n", "\n", "A café — naïve ✓ test with *emphasis* too."]'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/id" equal to '"basic-0"'
      And the notebook "content/blog/x/index.ipynb" has "/cells/1/id" equal to '"basic-1"'
      And the notebook "content/blog/x/index.ipynb" has "/cells/1/execution_count" equal to '1'
      And the notebook "content/blog/x/index.ipynb" has "/cells/1/outputs/0/output_type" equal to '"stream"'
      And the notebook "content/blog/x/index.ipynb" has "/cells/2/outputs/0/output_type" equal to '"display_data"'
      And the notebook "content/blog/x/index.ipynb" has "/cells/3/outputs/0/output_type" equal to '"execute_result"'
      And the notebook "content/blog/x/index.ipynb" has "/cells/4/outputs/0/output_type" equal to '"error"'
      And the notebook "content/blog/x/index.ipynb" has "/cells/4/metadata/tags" equal to '["raises-exception"]'
      And the notebook "content/blog/x/index.ipynb" has "/metadata/kernelspec/name" equal to '"python3"'
      And the notebook "content/blog/x/index.ipynb" has "/metadata/custom_tool" equal to '{"keep": "me", "n": 1.5}'
      And the notebook "content/blog/x/index.ipynb" has "/nbformat_minor" equal to '5'

    Scenario: A new cell gets an id
      Given the fixture notebook "basic.ipynb" as "content/blog/x/index.ipynb"
      When the record "/blog/x" is saved with the cells:
        | from | kind     | source      |
        | 0    |          | (unchanged) |
        | 1    |          | (unchanged) |
        |      | markdown | A new cell  |
        | 2    |          | (unchanged) |
        | 3    |          | (unchanged) |
        | 4    |          | (unchanged) |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" gives every cell an id of its own
      And the notebook "content/blog/x/index.ipynb" has "/cells/2/source" equal to '["A new cell"]'
      And the notebook "content/blog/x/index.ipynb" has "/cells/3/id" equal to '"basic-2"'

    Scenario: A cell is moved
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind     | source |
        | markdown | A      |
        | markdown | B      |
        | markdown | C      |
      When the record "/blog/x" is saved with the cells:
        | from | kind | source      |
        | 0    |      | (unchanged) |
        | 2    |      | (unchanged) |
        | 1    |      | (unchanged) |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has the cells:
        | kind     | source |
        | markdown | A      |
        | markdown | C      |
        | markdown | B      |

    Scenario: A moved cell keeps its outputs and id
      Given the fixture notebook "basic.ipynb" as "content/blog/x/index.ipynb"
      When the record "/blog/x" is saved with the cells:
        | from | kind | source      |
        | 0    |      | (unchanged) |
        | 2    |      | (unchanged) |
        | 1    |      | (unchanged) |
        | 3    |      | (unchanged) |
        | 4    |      | (unchanged) |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has "/cells/1/id" equal to '"basic-2"'
      And the notebook "content/blog/x/index.ipynb" has "/cells/1/outputs/0/output_type" equal to '"display_data"'
      And the notebook "content/blog/x/index.ipynb" has "/cells/2/id" equal to '"basic-1"'
      And the notebook "content/blog/x/index.ipynb" has "/cells/2/outputs/0/output_type" equal to '"stream"'
      And the notebook "content/blog/x/index.ipynb" has "/cells/1/metadata/motabhai" equal to '(absent)'

    Scenario: A cell is added and one removed
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind     | source |
        | markdown | Intro  |
        | code     | x = 1  |
        | markdown | Outro  |
      When the record "/blog/x" is saved with the cells:
        | from | kind     | source      |
        | 0    |          | (unchanged) |
        |      | code     | y = 2       |
        | 2    |          | (unchanged) |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has the cells:
        | kind     | source |
        | markdown | Intro  |
        | code     | y = 2  |
        | markdown | Outro  |
      And the notebook "content/blog/x/index.ipynb" gives every cell an id of its own

    Scenario: Every cell can be removed
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind     | source |
        | markdown | Intro  |
      When the record "/blog/x" is saved with the cells:
        | from | kind | source |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has "/cells" equal to '[]'

    Scenario: Properties are saved to the notebook's metadata
      Given the fixture notebook "basic.ipynb" as "content/blog/x/index.ipynb"
      And the next save also changes the fields:
        | field | value      |
        | title | Analysis   |
        | date  | 2026-12-01 |
        | tags  | a\nb       |
      When the record "/blog/x" is saved without editing the cells
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has "/metadata/motabhai/title" equal to '"Analysis"'
      And the notebook "content/blog/x/index.ipynb" has "/metadata/motabhai/date" equal to '"2026-12-01"'
      And the notebook "content/blog/x/index.ipynb" has "/metadata/motabhai/tags" equal to '["a", "b"]'
      And the notebook "content/blog/x/index.ipynb" has "/metadata/custom_tool/keep" equal to '"me"'
      And the notebook "content/blog/x/index.ipynb" has "/cells/1/outputs/0/output_type" equal to '"stream"'

    Scenario: Fields and cells are saved together
      Given the fixture notebook "basic.ipynb" as "content/blog/x/index.ipynb"
      And the next save also changes the fields:
        | field | value    |
        | title | Analysis |
      When the record "/blog/x" is saved with the cells:
        | from | kind | source      |
        | 0    |      | Rewritten   |
        | 1    |      | (unchanged) |
        | 2    |      | (unchanged) |
        | 3    |      | (unchanged) |
        | 4    |      | (unchanged) |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has "/metadata/motabhai/title" equal to '"Analysis"'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/source" equal to '["Rewritten"]'

    Scenario: A refused save writes nothing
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
      And the notebook "content/blog/x/index.ipynb" with the cells:
        | kind     | source |
        | markdown | Intro  |
      And the notebook "content/blog/x/index.ipynb" with the metadata:
        """
        {"title": "Analysis"}
        """
      And the state of the file "content/blog/x/index.ipynb" is remembered
      And the next save also changes the fields:
        | field | value |
        | title |       |
      When the record "/blog/x" is saved with the cells:
        | from | kind | source |
        | 0    |      | Edited |
      Then saving fails with the error "motabhai::content::missing_field" on "title"
      And the file "content/blog/x/index.ipynb" is unchanged

  # spec: admin-notebook-editor/A changed notebook is written as Jupyter writes it
  Rule: A changed notebook is written as Jupyter writes it

    Scenario: Only the edited cell's source differs
      Given the fixture notebook "basic.ipynb" as "content/blog/x/index.ipynb"
      And the state of the file "content/blog/x/index.ipynb" is remembered
      When the record "/blog/x" is saved with the cells:
        | from | kind | source                                                           |
        | 0    |      | # Basic notebook\n\nA café — naïve ✓ test with *strong emphasis*. |
        | 1    |      | (unchanged)                                                      |
        | 2    |      | (unchanged)                                                      |
        | 3    |      | (unchanged)                                                      |
        | 4    |      | (unchanged)                                                      |
      Then saving succeeds
      And the lines of the file "content/blog/x/index.ipynb" that differ from its remembered text are all within the source of cell 0

    Scenario: Editing a cell and editing it back restores the file's text
      Given the fixture notebook "basic.ipynb" as "content/blog/x/index.ipynb"
      And the state of the file "content/blog/x/index.ipynb" is remembered
      When the record "/blog/x" is saved with the cells:
        | from | kind | source      |
        | 0    |      | Changed     |
        | 1    |      | (unchanged) |
        | 2    |      | (unchanged) |
        | 3    |      | (unchanged) |
        | 4    |      | (unchanged) |
      And the record "/blog/x" is saved with the cells:
        | from | kind | source                                                  |
        | 0    |      | # Basic notebook\n\nA café — naïve ✓ test with *emphasis*. |
        | 1    |      | (unchanged)                                             |
        | 2    |      | (unchanged)                                             |
        | 3    |      | (unchanged)                                             |
        | 4    |      | (unchanged)                                             |
      Then saving succeeds
      And no line of the file "content/blog/x/index.ipynb" differs from its remembered text

    Scenario: The saved file is still a notebook with the same cells
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind     | source         |
        | markdown | Intro          |
        | code     | print("hi")    |
        | raw      | Not rendered   |
      When the record "/blog/x" is saved with the cells:
        | from | kind | source       |
        | 0    |      | Intro, saved |
        | 1    |      | (unchanged)  |
        | 2    |      | (unchanged)  |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has "/nbformat" equal to '4'
      And the notebook "content/blog/x/index.ipynb" has the cells:
        | kind     | source       |
        | markdown | Intro, saved |
        | code     | print("hi")  |
        | raw      | Not rendered |

    Scenario: Characters beyond ASCII are written as they are
      Given the fixture notebook "basic.ipynb" as "content/blog/x/index.ipynb"
      When the record "/blog/x" is saved with the cells:
        | from | kind | source                 |
        | 0    |      | # Façade — naïve ✓     |
        | 1    |      | (unchanged)            |
        | 2    |      | (unchanged)            |
        | 3    |      | (unchanged)            |
        | 4    |      | (unchanged)            |
      Then saving succeeds
      And the file "content/blog/x/index.ipynb" contains "# Façade — naïve ✓"
      And the file "content/blog/x/index.ipynb" does not contain "\u00e7"
      And the file "content/blog/x/index.ipynb" does not contain "\u2014"
      And the file "content/blog/x/index.ipynb" does not contain "\u2713"

  # spec: admin-notebook-editor/Editing code marks its output out of date
  Rule: Editing code marks its output out of date

    Scenario: Changed code keeps its output and is marked with its execution count
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind | source   | output |
        | code | print(1) | 1      |
      When the record "/blog/x" is saved with the cells:
        | from | kind | source   |
        | 0    |      | print(2) |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/source" equal to '["print(2)"]'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/outputs/0/text" equal to '["1"]'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/execution_count" equal to '1'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/metadata/motabhai/stale_at" equal to '1'

    Scenario: Only the edited code cell is marked
      Given the fixture notebook "basic.ipynb" as "content/blog/x/index.ipynb"
      When the record "/blog/x" is saved with the cells:
        | from | kind | source      |
        | 0    |      | (unchanged) |
        | 1    |      | (unchanged) |
        | 2    |      | (unchanged) |
        | 3    |      | 2 + 2       |
        | 4    |      | (unchanged) |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has "/cells/3/metadata/motabhai/stale_at" equal to '3'
      And the notebook "content/blog/x/index.ipynb" has "/cells/1/metadata/motabhai" equal to '(absent)'
      And the notebook "content/blog/x/index.ipynb" has "/cells/2/metadata/motabhai" equal to '(absent)'
      And the notebook "content/blog/x/index.ipynb" has "/cells/4/metadata/motabhai" equal to '(absent)'

    Scenario: Code that was never run is not marked
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind | source |
        | code | x = 1  |
      When the record "/blog/x" is saved with the cells:
        | from | kind | source |
        | 0    |      | x = 2  |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/source" equal to '["x = 2"]'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/metadata/motabhai" equal to '(absent)'

    Scenario Outline: Running every cell again with the same count clears the mark only with new output: <printed>
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind     | source   | output |
        | code     | print(1) | 1      |
        | markdown | Notes    |        |
      And the record "/blog/x" is saved with the cells:
        | from | kind | source      |
        | 0    |      | print(2)    |
        | 1    |      | (unchanged) |
      And cell 0 of the notebook "content/blog/x/index.ipynb" is run again with the execution count 1, printing "<printed>"
      When the record "/blog/x" is saved with the cells:
        | from | kind | source        |
        | 0    |      | (unchanged)   |
        | 1    |      | Notes, edited |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/metadata/motabhai/stale_at" equal to '<stale_at>'

      Examples:
        | printed | stale_at |
        | 2       | (absent) |
        | 1       | 1        |

    Scenario: Running the cell elsewhere clears the mark
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind | source   | output |
        | code | z = 0    | 0      |
        | code | print(1) | 1      |
      And the record "/blog/x" is saved with the cells:
        | from | kind | source   |
        | 0    |      | (unchanged) |
        | 1    |      | print(2) |
      And the notebook "content/blog/x/index.ipynb" has "/cells/1/metadata/motabhai/stale_at" equal to '2'
      And the notebook "content/blog/x/index.ipynb" with the cells:
        | kind     | source   | output |
        | markdown | Intro    |        |
        | code     | print(2) | 2      |
      And the notebook "content/blog/x/index.ipynb" has "/cells/1/execution_count" equal to '1'
      When the record "/blog/x" is saved with the cells:
        | from | kind | source      |
        | 0    |      | Edited      |
        | 1    |      | (unchanged) |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has "/cells/1/metadata/motabhai" equal to '(absent)'
      And the notebook "content/blog/x/index.ipynb" has "/cells/1/outputs/0/text" equal to '["2"]'

  # spec: admin-notebook-editor/A notebook changed on disk is not overwritten
  Rule: A notebook changed on disk is not overwritten

    Scenario: Cells read before the notebook changed are refused
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind     | source | output |
        | markdown | Intro  |        |
        | code     | x = 1  | 1      |
      And the edit page of the record "/blog/x" is opened
      And the notebook "content/blog/x/index.ipynb" with the cells:
        | kind     | source       | output |
        | markdown | From Jupyter |        |
        | markdown | Intro        |        |
        | code     | x = 1        | 1      |
      And the state of the file "content/blog/x/index.ipynb" is remembered
      When the record "/blog/x" is saved with the cells:
        | from | kind     | source       |
        | 0    | markdown | Intro edited |
        | 1    | code     | x = 1        |
      Then saving fails with the error "motabhai::admin::notebook_changed" on "_cells"
      And the refusal mentions "changed on disk"
      And the file "content/blog/x/index.ipynb" is unchanged

    Scenario: Cells read from the notebook as it is are saved
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind     | source | output |
        | markdown | Intro  |        |
        | code     | x = 1  | 1      |
      And the edit page of the record "/blog/x" is opened
      When the record "/blog/x" is saved with the cells:
        | from | kind | source       |
        | 0    |      | Intro edited |
        | 1    |      | (unchanged)  |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has the cells:
        | kind     | source       |
        | markdown | Intro edited |
        | code     | x = 1        |

  # spec: admin-notebook-editor/Switching a cell's kind keeps its text
  Rule: Switching a cell's kind keeps its text

    Scenario: Code to Markdown keeps the source and drops the outputs
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind | source | output |
        | code | x      | 1      |
      When the record "/blog/x" is saved with the cells:
        | from | kind     | source      |
        | 0    | markdown | (unchanged) |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has the cells:
        | kind     | source |
        | markdown | x      |
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/outputs" equal to '(absent)'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/execution_count" equal to '(absent)'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/id" equal to '"cell-0"'

    Scenario: Markdown to code keeps the source and has no outputs
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind     | source |
        | markdown | y = 2  |
      When the record "/blog/x" is saved with the cells:
        | from | kind | source      |
        | 0    | code | (unchanged) |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has the cells:
        | kind | source |
        | code | y = 2  |
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/outputs" equal to '[]'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/execution_count" equal to 'null'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/metadata/motabhai" equal to '(absent)'

    Scenario: A Markdown cell with attachments switched to code loses them
      Given the notebook "content/blog/x/index.ipynb":
        """
        [{"cell_type": "markdown", "source": "![dot](attachment:dot.png)",
          "attachments": {"dot.png": {"image/png": "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg=="}}}]
        """
      When the record "/blog/x" is saved with the cells:
        | from | kind | source      |
        | 0    | code | (unchanged) |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/cell_type" equal to '"code"'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/attachments" equal to '(absent)'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/outputs" equal to '[]'

    Scenario: A switched cell can be edited in the same save
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind | source | output |
        | code | x      | 1      |
      When the record "/blog/x" is saved with the cells:
        | from | kind     | source |
        | 0    | markdown | Notes  |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has the cells:
        | kind     | source |
        | markdown | Notes  |
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/metadata/motabhai" equal to '(absent)'

  # spec: admin-notebook-editor/The format is chosen when a page is created
  Rule: The format is chosen when a page is created

    Scenario: A blog post can start as a notebook
      When a record is created under "/blog" in the format "notebook" with the fields:
        | field | value    |
        | title | Analysis |
      Then saving succeeds
      And the notebook "content/blog/analysis/index.ipynb" has "/metadata/motabhai/title" equal to '"Analysis"'
      And the notebook "content/blog/analysis/index.ipynb" has "/metadata/motabhai/_model" equal to '(absent)'
      And the notebook "content/blog/analysis/index.ipynb" has "/nbformat" equal to '4'
      And the notebook "content/blog/analysis/index.ipynb" has "/nbformat_minor" equal to '5'
      And the notebook "content/blog/analysis/index.ipynb" has the cells:
        | kind     | source |
        | markdown |        |
      And the notebook "content/blog/analysis/index.ipynb" gives every cell an id of its own
      And the notebook "content/blog/analysis/index.ipynb" has "/metadata/kernelspec/name" equal to '"python3"'
      And the notebook "content/blog/analysis/index.ipynb" has "/metadata/language_info/name" equal to '"python"'
      And there is no file "content/blog/analysis/index.md"
      When the site is loaded
      Then loading succeeds
      And the record "/blog/analysis" has title = "Analysis"

    Scenario: A new notebook records the site's kernel
      Given the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [notebook]
        kernel = "ir"
        language = "r"
        """
      When a record is created under "/blog" in the format "notebook" with the fields:
        | field | value    |
        | title | Analysis |
      Then saving succeeds
      And the notebook "content/blog/analysis/index.ipynb" has "/metadata/kernelspec/name" equal to '"ir"'
      And the notebook "content/blog/analysis/index.ipynb" has "/metadata/kernelspec/language" equal to '"r"'
      And the notebook "content/blog/analysis/index.ipynb" has "/metadata/language_info/name" equal to '"r"'

    Scenario: A model allowing both formats starts with the first it lists
      Given the file "models/blog-post.toml":
        """
        [model]
        formats = ["notebook", "markdown"]

        [fields.title]
        type = "string"

        [fields.body]
        type = "markdown"
        body = true
        """
      When a record is created under "/blog" with the fields:
        | field | value    |
        | title | Analysis |
      Then saving succeeds
      And the notebook "content/blog/analysis/index.ipynb" has "/metadata/motabhai/title" equal to '"Analysis"'
      And there is no file "content/blog/analysis/index.md"

    Scenario: Markdown stays the default when the model lists it first
      When a record is created under "/blog" with the fields:
        | field | value    |
        | title | Analysis |
      Then saving succeeds
      And the file "content/blog/analysis/index.md" contains 'title = "Analysis"'
      And there is no file "content/blog/analysis/index.ipynb"

    Scenario: A Markdown-only model refuses the notebook format
      When a record is created under "/" in the format "notebook" with the fields:
        | field | value |
        | title | About |
      Then saving fails with the error "motabhai::content::format_not_allowed" on "_format"
      And there is no file "content/about"

  # spec: admin-notebook-editor/A post can be created from an uploaded notebook
  Rule: A post can be created from an uploaded notebook

    Scenario: An uploaded notebook becomes a post
      Given the fixture notebook "basic.ipynb" as "uploads/basic.ipynb"
      When a record is created under "/blog" in the format "notebook" from the uploaded file "uploads/basic.ipynb" with the fields:
        | field | value        |
        | title | From Jupyter |
      Then saving succeeds
      And the notebook "content/blog/from-jupyter/index.ipynb" has "/metadata/motabhai/title" equal to '"From Jupyter"'
      And the notebook "content/blog/from-jupyter/index.ipynb" has "/cells/0/id" equal to '"basic-0"'
      And the notebook "content/blog/from-jupyter/index.ipynb" has "/cells/1/outputs/0/output_type" equal to '"stream"'
      And the notebook "content/blog/from-jupyter/index.ipynb" has "/cells/2/outputs/0/output_type" equal to '"display_data"'
      And the notebook "content/blog/from-jupyter/index.ipynb" has "/cells/4/outputs/0/output_type" equal to '"error"'
      And the notebook "content/blog/from-jupyter/index.ipynb" has "/cells/5" equal to '(absent)'
      And the notebook "content/blog/from-jupyter/index.ipynb" has "/metadata/custom_tool" equal to '{"keep": "me", "n": 1.5}'
      And the notebook "content/blog/from-jupyter/index.ipynb" has "/metadata/kernelspec/name" equal to '"python3"'

    Scenario: The form's fields replace the uploaded notebook's, and its other fields stay
      Given the notebook "uploads/old.ipynb" with the metadata:
        """
        {"title": "Old title", "tags": ["kept"]}
        """
      When a record is created under "/blog" in the format "notebook" from the uploaded file "uploads/old.ipynb" with the fields:
        | field | value     |
        | title | New title |
      Then saving succeeds
      And the notebook "content/blog/new-title/index.ipynb" has "/metadata/motabhai" equal to '{"title": "New title", "tags": ["kept"]}'

    Scenario: A file that is not a notebook is refused
      Given the file "uploads/notes.ipynb":
        """
        These are notes, not JSON.
        """
      When a record is created under "/blog" in the format "notebook" from the uploaded file "uploads/notes.ipynb" with the fields:
        | field | value |
        | title | Notes |
      Then saving fails with the error "motabhai::content::invalid_notebook" on "_upload"
      And the refusal mentions "notes.ipynb"
      And there is no file "content/blog/notes"

  # spec: notebook-content/Notebook records behave as records everywhere else
  Rule: Notebook records are hidden, moved and deleted as records

    Scenario: Hiding a notebook record keeps its cells
      Given the fixture notebook "basic.ipynb" as "content/blog/x/index.ipynb"
      When the record "/blog/x" is saved with:
        | field   | value |
        | _hidden | true  |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has "/metadata/motabhai" equal to '{"_hidden": true}'
      And the notebook "content/blog/x/index.ipynb" has "/cells/1/outputs/0/output_type" equal to '"stream"'
      When the site is loaded
      Then loading succeeds
      And the record "/blog/x" has _hidden = true

    Scenario: A moved notebook keeps the model its old parent gave it
      Given the fixture notebook "basic.ipynb" as "content/blog/x/index.ipynb"
      When the record "/blog/x" is moved under "/" as "x"
      Then saving succeeds
      And there is no file "content/blog/x"
      And the notebook "content/x/index.ipynb" has "/metadata/motabhai/_model" equal to '"blog-post"'
      And the notebook "content/x/index.ipynb" has "/cells/1/outputs/0/output_type" equal to '"stream"'
      When the site is loaded
      Then loading succeeds
      And the record "/x" has _model = "blog-post"

    Scenario: A deleted notebook record is gone
      Given the fixture notebook "basic.ipynb" as "content/blog/x/index.ipynb"
      When the record "/blog/x" is deleted
      Then saving succeeds
      And there is no file "content/blog/x"

  # spec: notebook-content/Translations of a notebook post are notebooks
  Rule: A translation of a notebook post is saved as a notebook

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
      And the notebook "content/blog/analysis/index.ipynb" with the cells:
        | kind     | source      |
        | markdown | Hello world |
      And the notebook "content/blog/analysis/index.ipynb" with the metadata:
        """
        {"title": "Analysis", "date": "2026-11-30"}
        """

    Scenario: A translation's save writes only its own fields to its own file
      Given the notebook "content/blog/analysis/index.de.ipynb" with the cells:
        | kind     | source     |
        | markdown | Hallo Welt |
      And the notebook "content/blog/analysis/index.de.ipynb" with the metadata:
        """
        {"title": "Analyse"}
        """
      And the state of the file "content/blog/analysis/index.ipynb" is remembered
      And the next save also changes the fields:
        | field | value             |
        | title | Analyse, neu      |
      When the record "de:/blog/analysis" is saved with the cells:
        | from | kind | source          |
        | 0    |      | Hallo, neue Welt |
      Then saving succeeds
      And the notebook "content/blog/analysis/index.de.ipynb" has "/metadata/motabhai" equal to '{"title": "Analyse, neu"}'
      And the notebook "content/blog/analysis/index.de.ipynb" has the cells:
        | kind     | source           |
        | markdown | Hallo, neue Welt |
      And the file "content/blog/analysis/index.ipynb" is unchanged

    Scenario: A translation without a file starts from the primary notebook's cells
      When the record "de:/blog/analysis" is saved with the cells:
        | from | kind | source     |
        | 0    |      | Hallo Welt |
      Then saving succeeds
      And the notebook "content/blog/analysis/index.de.ipynb" has the cells:
        | kind     | source     |
        | markdown | Hallo Welt |
      And the notebook "content/blog/analysis/index.de.ipynb" has "/metadata/motabhai" equal to '(absent)'
      And the notebook "content/blog/analysis/index.de.ipynb" has "/cells/0/id" equal to '"cell-0"'

    Scenario: Saving a translation without a file and without changes writes nothing
      When the record "de:/blog/analysis" is saved without editing the cells
      Then saving succeeds
      And there is no file "content/blog/analysis/index.de.ipynb"

  # spec: admin-notebook-execution/Results are part of the unsaved post
  # The saved side. The page side (running, the hidden inputs being filled,
  # the unsaved indicator) is in browser/notebook_run.feature. A save that
  # carries outputs for a cell takes them to be the result of running the
  # source the page says they were made from (`_cells.<n>.ran_source`), or,
  # when it does not say, the source as posted. A cell whose saved source
  # differs from the one that was run was edited after its run, and is saved
  # out of date.
  Rule: Saving a run's results writes them to the notebook

    Scenario: A run's outputs and execution count are written in standard notebook form
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind     | source      |
        | code     | say_hi()    |
        | markdown | Notes       |
      And the next save runs cell 0 with the execution count 7 and the outputs:
        """
        [{"output_type": "stream", "name": "stdout", "text": "hi\nthere\n"}]
        """
      When the record "/blog/x" is saved with the cells:
        | from | kind | source      |
        | 0    |      | (unchanged) |
        | 1    |      | (unchanged) |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/outputs" equal to '[{"name": "stdout", "output_type": "stream", "text": ["hi\n", "there\n"]}]'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/execution_count" equal to '7'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/source" equal to '["say_hi()"]'
      And the notebook "content/blog/x/index.ipynb" has "/cells/1/source" equal to '["Notes"]'

    Scenario: A run that printed nothing and has no count writes an empty list and null
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind | source | output |
        | code | x = 1  | 1      |
      And the next save runs cell 0 with the outputs:
        """
        []
        """
      When the record "/blog/x" is saved with the cells:
        | from | kind | source      |
        | 0    |      | (unchanged) |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/outputs" equal to '[]'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/execution_count" equal to 'null'

    Scenario: Rich outputs are written as Jupyter writes them
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind | source |
        | code | 1 + 2  |
      And the next save runs cell 0 with the execution count 5 and the outputs:
        """
        [{"output_type": "execute_result",
          "data": {"text/plain": "3\n", "text/html": "<b>3</b>", "image/png": "QUJD",
                   "application/json": {"b": 1, "a": [1]}}},
         {"output_type": "error", "ename": "ValueError", "evalue": "bad",
          "traceback": ["line 1", "line 2"]}]
        """
      When the record "/blog/x" is saved with the cells:
        | from | kind | source      |
        | 0    |      | (unchanged) |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/outputs/0/data/text~1plain" equal to '["3\n"]'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/outputs/0/data/text~1html" equal to '["<b>3</b>"]'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/outputs/0/data/image~1png" equal to '"QUJD"'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/outputs/0/data/application~1json" equal to '{"a": [1], "b": 1}'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/outputs/0/metadata" equal to '{}'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/outputs/0/execution_count" equal to '5'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/outputs/1/traceback" equal to '["line 1", "line 2"]'

    Scenario: A saved run clears the out-of-date record
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind | source   | output |
        | code | print(1) | 1      |
      And the record "/blog/x" is saved with the cells:
        | from | kind | source   |
        | 0    |      | print(2) |
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/metadata/motabhai/stale_at" equal to '1'
      And the next save runs cell 0 with the execution count 2 and the outputs:
        """
        [{"output_type": "stream", "name": "stdout", "text": "2\n"}]
        """
      When the record "/blog/x" is saved with the cells:
        | from | kind | source      |
        | 0    |      | (unchanged) |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/metadata/motabhai/stale_at" equal to '(absent)'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/metadata/motabhai/stale_outputs" equal to '(absent)'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/metadata" equal to '{}'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/outputs/0/text" equal to '["2\n"]'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/execution_count" equal to '2'

    Scenario: Everything else in the notebook stays as it was
      Given the fixture notebook "basic.ipynb" as "content/blog/x/index.ipynb"
      And the state of the file "content/blog/x/index.ipynb" is remembered
      And the next save runs cell 1 with the execution count 9 and the outputs:
        """
        [{"output_type": "stream", "name": "stdout", "text": "pi is 3.14\n"}]
        """
      When the record "/blog/x" is saved with the cells:
        | from | kind | source      |
        | 0    |      | (unchanged) |
        | 1    |      | (unchanged) |
        | 2    |      | (unchanged) |
        | 3    |      | (unchanged) |
        | 4    |      | (unchanged) |
      Then saving succeeds
      And the lines of the file "content/blog/x/index.ipynb" that differ from its remembered text are all within cell 1
      And the notebook "content/blog/x/index.ipynb" has "/cells/1/outputs/0/text" equal to '["pi is 3.14\n"]'
      And the notebook "content/blog/x/index.ipynb" has "/cells/1/execution_count" equal to '9'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/id" equal to '"basic-0"'
      And the notebook "content/blog/x/index.ipynb" has "/cells/2/execution_count" equal to '2'
      And the notebook "content/blog/x/index.ipynb" has "/cells/4/metadata/tags" equal to '["raises-exception"]'
      And the notebook "content/blog/x/index.ipynb" has "/cells/4/outputs/0/ename" equal to '"ZeroDivisionError"'
      And the notebook "content/blog/x/index.ipynb" has "/metadata/custom_tool" equal to '{"keep": "me", "n": 1.5}'

    Scenario: Code edited and run in the same save is not out of date
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind | source   | output |
        | code | print(1) | 1      |
      And the next save runs cell 0 with the execution count 2 and the outputs:
        """
        [{"output_type": "stream", "name": "stdout", "text": "2\n"}]
        """
      When the record "/blog/x" is saved with the cells:
        | from | kind | source   |
        | 0    |      | print(2) |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/source" equal to '["print(2)"]'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/outputs/0/text" equal to '["2\n"]'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/metadata" equal to '{}'

    Scenario: Code edited after its run is saved out of date
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind | source   | output |
        | code | print(1) | 1      |
      And the next save runs cell 0 with the execution count 2 and the outputs:
        """
        [{"output_type": "stream", "name": "stdout", "text": "2\n"}]
        """
      And the next save's outputs of cell 0 were made from "print(2)"
      When the record "/blog/x" is saved with the cells:
        | from | kind | source   |
        | 0    |      | print(3) |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/source" equal to '["print(3)"]'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/outputs/0/text" equal to '["2\n"]'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/execution_count" equal to '2'
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/metadata/motabhai/stale_at" equal to '2'

    Scenario: Code saved as it was run is not out of date
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind | source   | output |
        | code | print(1) | 1      |
      And the next save runs cell 0 with the execution count 2 and the outputs:
        """
        [{"output_type": "stream", "name": "stdout", "text": "2\n"}]
        """
      And the next save's outputs of cell 0 were made from "for i in [2]:\n    print(i)"
      When the record "/blog/x" is saved with the cells:
        | from | kind | source                        |
        | 0    |      | for i in [2]:\n    print(i)  |
      Then saving succeeds
      And the notebook "content/blog/x/index.ipynb" has "/cells/0/metadata" equal to '{}'

    Scenario: Saving the outputs the file already has writes nothing
      Given the fixture notebook "basic.ipynb" as "content/blog/x/index.ipynb"
      And the state of the file "content/blog/x/index.ipynb" is remembered
      And the next save runs cell 1 with the execution count 1 and the outputs:
        """
        [{"output_type": "stream", "name": "stdout",
          "text": ["café — naïve ✓ 3.141592653589793\n"]}]
        """
      When the record "/blog/x" is saved with the cells:
        | from | kind | source      |
        | 0    |      | (unchanged) |
        | 1    |      | (unchanged) |
        | 2    |      | (unchanged) |
        | 3    |      | (unchanged) |
        | 4    |      | (unchanged) |
      Then saving succeeds
      And no line of the file "content/blog/x/index.ipynb" differs from its remembered text

    Scenario Outline: Malformed outputs are refused and nothing is written: <why>
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind | source   | output |
        | code | print(1) | 1      |
      And the state of the file "content/blog/x/index.ipynb" is remembered
      And the next save runs cell 0 with the execution count 2 and the outputs:
        """
        <outputs>
        """
      When the record "/blog/x" is saved with the cells:
        | from | kind | source   |
        | 0    |      | print(2) |
      Then saving fails with the error "motabhai::admin::invalid_outputs" on "_cells.0.outputs"
      And no line of the file "content/blog/x/index.ipynb" differs from its remembered text

      Examples:
        | why                          | outputs                                                  |
        | an entry that is not an object | ["just text"]                                          |
        | an entry without output_type | [{"name": "stdout", "text": "x"}]                        |
        | an unknown output_type       | [{"output_type": "widget_view", "data": {}}]             |
        | a stream without text        | [{"output_type": "stream", "name": "stdout"}]            |
        | display_data without data    | [{"output_type": "display_data"}]                        |
        | an error without a name      | [{"output_type": "error", "traceback": []}]              |

    Scenario: The refusal names the output type that is not one of the four
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind | source |
        | code | 1      |
      And the next save runs cell 0 with the execution count 1 and the outputs:
        """
        [{"output_type": "pyout", "text": "1"}]
        """
      When the record "/blog/x" is saved with the cells:
        | from | kind | source      |
        | 0    |      | (unchanged) |
      Then saving fails with the error "motabhai::admin::invalid_outputs" on "_cells.0.outputs"
      And the refusal mentions "pyout"
      And the refusal mentions "display_data"

    Scenario: Outputs over 20 MB are refused with a clear problem
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind | source |
        | code | big()  |
      And the state of the file "content/blog/x/index.ipynb" is remembered
      And the next save runs cell 0 with 21 MB of output text
      When the record "/blog/x" is saved with the cells:
        | from | kind | source      |
        | 0    |      | (unchanged) |
      Then saving fails with the error "motabhai::admin::invalid_outputs" on "_cells.0.outputs"
      And the refusal mentions "20 MB"
      And no line of the file "content/blog/x/index.ipynb" differs from its remembered text

    Scenario: The bound is on the whole notebook, not on a cell
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind | source |
        | code | one()  |
        | code | two()  |
      And the state of the file "content/blog/x/index.ipynb" is remembered
      And the next save runs cell 0 with 11 MB of output text
      And the next save runs cell 1 with 11 MB of output text
      When the record "/blog/x" is saved with the cells:
        | from | kind | source      |
        | 0    |      | (unchanged) |
        | 1    |      | (unchanged) |
      Then saving fails with the error "motabhai::admin::invalid_outputs" on "_cells.1.outputs"
      And the refusal mentions "20 MB"
      And no line of the file "content/blog/x/index.ipynb" differs from its remembered text

    Scenario: Outputs of 19 MB are saved
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind | source |
        | code | big()  |
      And the next save runs cell 0 with 19 MB of output text
      When the record "/blog/x" is saved with the cells:
        | from | kind | source      |
        | 0    |      | (unchanged) |
      Then saving succeeds

    Scenario: Outputs posted for a Markdown cell are refused
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind     | source |
        | markdown | Notes  |
        | code     | x = 1  |
      And the state of the file "content/blog/x/index.ipynb" is remembered
      And the next save runs cell 0 with the execution count 1 and the outputs:
        """
        [{"output_type": "stream", "name": "stdout", "text": "hi\n"}]
        """
      When the record "/blog/x" is saved with the cells:
        | from | kind | source      |
        | 0    |      | (unchanged) |
        | 1    |      | (unchanged) |
      Then saving fails with the error "motabhai::admin::invalid_outputs" on "_cells.0.outputs"
      And no line of the file "content/blog/x/index.ipynb" differs from its remembered text

    Scenario: After saving a run the build shows the output and prints no warning
      Given the notebook "content/blog/x/index.ipynb" with the cells:
        | kind | source   | output |
        | code | print(1) | 1      |
      And the record "/blog/x" is saved with the cells:
        | from | kind | source   |
        | 0    |      | print(2) |
      When I run "build" in the site
      Then the command succeeds
      And the error output says "blog/x"
      Given the next save runs cell 0 with the execution count 2 and the outputs:
        """
        [{"output_type": "stream", "name": "stdout", "text": "RUN-RESULT\n"}]
        """
      And the record "/blog/x" is saved with the cells:
        | from | kind | source      |
        | 0    |      | (unchanged) |
      When I run "build" in the site
      Then the command succeeds
      And the error output does not say "blog/x"
      And the built file "blog/x/index.html" contains "RUN-RESULT"
