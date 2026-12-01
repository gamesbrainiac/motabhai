# New steps (defined in crates/motabhai/tests/bdd/steps/admin_notebooks.rs):
#
#   When I post to "<path>" as multipart with:
#       (table: name, value)
#   When I post to "<path>" with the fixture notebook "<name>" as the file "<field>" and:
#       (table: name, value; the file is a notebook of tests/fixtures/notebooks/)
#   When I post to "<path>" with a file named "<name>" containing "<text>" as the file "<field>" and:
#       (table: name, value)
#   When I remember the cells revision of the response
#       (the value of the last response's `_cells.rev` input)
#   When I post to "<path>" with the remembered cells revision and:
#       (table: name, value; posted urlencoded with `_cells.rev` added last)
#   Then the response carries the remembered cells revision
#   When I request the first notebook image in the response
#       (the first src="/admin/notebook/output?..." of the last response,
#       with &amp; read as &)
#   When I request the first notebook image of the page in the response
#       (the first src="/<page>/nb-<hash>.<ext>" of the last response, as a
#       built page or the preview refers to an output image)
#
# Steps reused from notebooks.rs, serve.rs and build.rs, and, from
# notebook_save.rs (written with the editing code), `Then the notebook "<p>"
# has the cells:`, `Then the notebook "<p>" has "<pointer>" equal to '<json>'`
# and `the record "<key>" is saved with the cells:`, and from notebooks.rs
# `cell <n> of the notebook "<p>" is run again with the execution count <c>,
# printing "<text>"`.
#
# Results of a run (admin-notebook-execution, task 4.2; the page's script
# that fills these inputs is a later task, so these scenarios post them as
# the page would): every code cell of the edit page also carries, after its
# `_source` input and before its textarea,
#     <input type="hidden" name="_cells.n.outputs" value="">
#     <input type="hidden" name="_cells.n.execution_count" value="">
#     <input type="hidden" name="_cells.n.ran_source" value="">
#     <input type="hidden" name="_cells.n.token" value="">
# (no such inputs for Markdown and raw cells). `outputs` holds JSON, a list
# of nbformat outputs, and `execution_count` a number; empty means the file's
# outputs are shown. `ran_source` is the source the posted outputs were made
# from; empty means the source as posted. `token` is the page's name for the
# cell (js/run.js), carried as posted by every re-render and never saved.
# When the form posts outputs for a code cell, every re-render (a cell
# action, Restore, a refused save, the preview) shows THOSE under the cell,
# through the sanitising renderer (an image as a `data:` address made from
# its own bytes), carries them in the same inputs, and shows no "Not run"
# for it; its textarea's `data-original` is `ran_source` (or the posted
# source), which `cells.js` compares the text with, and it is "Out of date"
# only when the text differs from that. A save writes them, out of date in
# that case (saving-side rules are in notebook_saving.feature).
# Outputs that are not a JSON list, an entry that is not an nbformat output,
# or outputs on a cell that is not code are refused with status 422 and
# `motabhai::admin::invalid_outputs` on `_cells.n.outputs`. So are, on every
# route that reads the form (save, cell actions, preview, new records) and
# before any of them is read, posted outputs that hold more than 20 MB of
# text in all, more than 1,000,000 JSON values in all (counted as the
# brackets, braces and commas outside strings), or more than 10,000 outputs
# in a cell. New step (admin_notebooks.rs): `When I post to "<path>" with <n>
# MB of outputs|empty outputs in cell <c> and:` and `Then the response came
# within <n> seconds`.
#
# The markup contract of the notebook editor (design D5, D6; spec delta of
# admin-notebook-editor):
#
#   The edit page of a notebook record is the writing layout (`data-writing`,
#   `class="doc-title"`, the Properties panel). Its head's meta line carries
#   ` · <span class="tag notebook">Notebook</span>` (with the separator, as the
#   sidebar's tree marks notebooks too). Inside `#fields`, in place of
#   the body, come
#     <input type="hidden" name="_cells" value="">
#     <input type="hidden" name="_cells.rev" value="<16 hex digits>">
#   (the revision of the notebook file the cells were read from, kept as
#   posted by cell actions, Restore and refused saves; cells posted with a
#   revision that is not the file's now are refused with status 422 and
#   `motabhai::admin::notebook_changed`, writing nothing, and while the
#   form's revision is not the file's that problem is shown as a
#   `<p class="problem">` before the cells and no outputs or states are
#   shown), then any problem on `_cells`, and one element per cell n
#   (0-based, in file order)
#     <section class="cell" data-cell="n" data-kind="markdown|code|raw"
#              aria-label="Markdown cell N|Code cell N|Raw cell N">   (N = n + 1)
#   holding
#     <input type="hidden" name="_cells.n.kind" value="markdown|code|raw">
#     <input type="hidden" name="_cells.n._source" value="i">   (cell i of the file; absent for a new cell)
#     <textarea name="_cells.n.source" data-editor="markdown">     (Markdown cell)
#     <textarea name="_cells.n.source" data-editor="code" data-language="python">   (code cell)
#     <textarea name="_cells.n.source">                             (raw cell: no data-editor)
#   `name=` is always the textarea's first attribute and `data-editor` its
#   second. The language is the notebook's (`metadata.language_info.name`).
#   Under a code cell with outputs: <div class="cell-output" ...> holding the
#   `nb-output` HTML the site gets, inside the cell's section. The cell's
#   outputs shown are the file's, never typed (the hidden inputs for a run's
#   results are below). `<span class="tag stale">Out of date</span>`
#   (inside the cell-output) when the cell's `metadata.motabhai.stale_at` equals
#   its `execution_count` and its `stale_outputs`, if it has one, is the
#   fingerprint of its outputs; `<span class="tag not-run">Not run</span>` (in the
#   cell section) when the cell has source and no outputs.
#   Cell buttons are submit buttons of the form, `name="_action"
#   value="<action>"` with `aria-label="<name>"`:
#     cell-add:n:markdown "Add Markdown cell below"   cell-add:n:code "Add code cell below"
#     cell-up:n "Move up"   cell-down:n "Move down"   cell-remove:n "Delete"
#     cell-kind:n:markdown "Switch to Markdown" (on code and raw cells)
#     cell-kind:n:code "Switch to code" (on Markdown cells)
#   A notebook with no cells offers `cell-add:-1:markdown` "Add Markdown cell"
#   and `cell-add:-1:code` "Add code cell". `cell-add:-1:<kind>` adds first.
#   Posting any `cell-*` `_action` re-renders `#fields` from the posted values
#   (status 200) and writes nothing; a save posts no `_action` (or `save`).
#   Images of outputs: src="/admin/notebook/output?key=<key>&amp;name=nb-<hash>.png",
#   a GET route answering the image (404 for any other name or key).
#   New page form: a fieldset `<legend>Format</legend>` of radios
#   `<input type="radio" name="_format" value="markdown|notebook">` (the first
#   of the model's formats `checked` unless `_format=` is in the query), only
#   for a model with both formats; the form's GET re-render takes
#   `&_format=notebook`; with notebook chosen the form has
#   `enctype="multipart/form-data"` and `<input type="file" name="_notebook"
#   accept=".ipynb">`, and no input for the model's body field (a notebook's
#   body is its cells); otherwise neither, and the body field is there. A format the model does not allow, and a
#   file that is not a notebook, are refused with status 422; the second shows
#   the form again, naming the file.
#   In the Pages table, the tree and the search results a notebook's row is
#   `<a href="/admin/edit?key=K" class="label">Title</a> <span class="tag
#   notebook">Notebook</span>` (the tree's) or carries the same span (search).
Feature: The admin edits notebook posts
  A notebook post is edited in the admin as a document of cells, over the
  same form protocol as flow blocks: every cell is a group of inputs, the
  cell buttons post an action that shows the changed form without saving,
  and a save writes the notebook as the cells say. The browser side is in
  `browser/` features; these scenarios are what the server sends and does.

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
      required = true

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
      <h1>{{ this.title }}</h1>
      """
    And the file "templates/blog.html":
      """
      Blog
      """
    And the file "templates/blog-post.html":
      """
      <h1>{{ this.title }}</h1><main>{{ this.body }}</main>
      """
    And the file "content/index.md":
      """
      +++
      title = "Home"
      +++
      """
    And the file "content/blog/index.md":
      """
      +++
      _model = "blog"
      +++
      """

  # spec: admin-notebook-editor/A notebook post is edited as a document of cells
  Rule: A notebook post is edited as a document of cells

    Background:
      Given the notebook "content/blog/analysis/index.ipynb" with the cells:
        | kind     | source     |
        | markdown | Intro text |
        | code     | x = 1      |
        | markdown | Outro text |
      And the notebook "content/blog/analysis/index.ipynb" with the metadata:
        """
        {"title": "Analysis", "date": "2026-11-30"}
        """

    Scenario: The cells are on the page in order
      When the server is started in the site
      And I request "/admin/edit?key=/blog/analysis"
      Then the response status is 200
      And the response contains "data-writing"
      And the response contains 'class="doc-title"'
      And the response contains 'value="Analysis"'
      And the response contains 'name="_cells"'
      And the response contains '<section class="cell" data-cell="0" data-kind="markdown" aria-label="Markdown cell 1">'
      And the response contains '<section class="cell" data-cell="1" data-kind="code" aria-label="Code cell 2">'
      And the response contains '<section class="cell" data-cell="2" data-kind="markdown" aria-label="Markdown cell 3">'
      And the response lists 'Intro text' before 'x = 1'
      And the response lists 'x = 1' before 'Outro text'
      And the response contains 'name="_cells.1.kind" value="code"'
      And the response contains 'name="_cells.2._source" value="2"'
      And the response does not contain 'data-cell="3"'
      And the response does not contain 'name="body"'

    Scenario: The page shows that it is a notebook
      Given the file "content/blog/plain/index.md":
        """
        +++
        title = "Plain"
        +++
        """
      When the server is started in the site
      And I request "/admin/edit?key=/blog/analysis"
      Then the response contains ' · <span class="tag notebook">Notebook</span>'
      When I request "/admin/edit?key=/blog/plain"
      Then the response contains "data-writing"
      And the response does not contain ' · <span class="tag notebook">'

    Scenario: The fields are in Properties and the body is the cells
      When the server is started in the site
      And I request "/admin/edit?key=/blog/analysis"
      Then the response contains 'class="panel properties"'
      And the response contains 'name="date"'
      And the response contains 'value="2026-11-30"'
      And the response lists 'class="panel properties"' before 'name="_cells"'

    Scenario: Properties save to the notebook's metadata
      Given the state of the file "content/blog/analysis/index.ipynb" is remembered
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/analysis" with:
        | name              | value      |
        | title             | Analysis   |
        | date              | 2026-12-24 |
        | _cells            |            |
        | _cells.0.kind     | markdown   |
        | _cells.0._source  | 0          |
        | _cells.0.source   | Intro text |
        | _cells.1.kind     | code       |
        | _cells.1._source  | 1          |
        | _cells.1.source   | x = 1      |
        | _cells.2.kind     | markdown   |
        | _cells.2._source  | 2          |
        | _cells.2.source   | Outro text |
      Then the response status is 303
      And the notebook "content/blog/analysis/index.ipynb" has "/metadata/motabhai/date" equal to '"2026-12-24"'
      And the notebook "content/blog/analysis/index.ipynb" has the cells:
        | kind     | source     |
        | markdown | Intro text |
        | code     | x = 1      |
        | markdown | Outro text |

    Scenario: The preview shows unsaved cells
      When the server is started in the site
      And I post to "/admin/preview?key=/blog/analysis" with:
        | name             | value             |
        | title            | Analysis          |
        | _cells           |                   |
        | _cells.0.kind    | markdown          |
        | _cells.0._source | 0                 |
        | _cells.0.source  | Edited *words*    |
        | _cells.1.kind    | code              |
        | _cells.1._source | 1                 |
        | _cells.1.source  | x = 1             |
      Then the response status is 200
      And the response contains "<em>words</em>"
      And the response does not contain "Intro text"
      And the response does not contain "Outro text"
      And the file "content/blog/analysis/index.ipynb" does not contain "words"

    Scenario: The preview of unsaved cells shows the stored output images
      Given the fixture notebook "basic.ipynb" as "content/blog/basic/index.ipynb"
      And the notebook "content/blog/basic/index.ipynb" with the metadata:
        """
        {"title": "Basic"}
        """
      When the server is started in the site
      And I post to "/admin/preview?key=/blog/basic" with:
        | name             | value         |
        | title            | Basic         |
        | _cells           |               |
        | _cells.0.kind    | code          |
        | _cells.0._source | 2             |
        | _cells.0.source  | plot_again()  |
        | _cells.1.kind    | markdown      |
        | _cells.1._source | 0             |
        | _cells.1.source  | Unsaved words |
      Then the response status is 200
      And the response lists "plot_again" before "Unsaved words"
      And the response does not contain "math.pi"
      And the response contains 'src="/blog/basic/nb-'
      When I request the first notebook image of the page in the response
      Then the response status is 200
      And the response header "content-type" is "image/png"
      And the file "content/blog/basic/index.ipynb" does not contain "Unsaved words"

  Rule: Cells are served with the editor their kind needs

    Scenario: Each kind of cell has its own textarea
      Given the notebook "content/blog/kinds/index.ipynb" with the cells:
        | kind     | source |
        | markdown | prose  |
        | code     | code   |
        | raw      | rawtxt |
      And the notebook "content/blog/kinds/index.ipynb" with the metadata:
        """
        {"title": "Kinds"}
        """
      When the server is started in the site
      And I request "/admin/edit?key=/blog/kinds"
      Then the response contains '<textarea name="_cells.0.source" data-editor="markdown"'
      And the response contains '<textarea name="_cells.1.source" data-editor="code" data-language="python"'
      And the response contains '<textarea name="_cells.2.source"'
      And the response contains 'data-kind="raw" aria-label="Raw cell 3"'
      And the response does not contain '<textarea name="_cells.2.source" data-editor'

    Scenario: A Markdown cell is served for source editing with a Preview button
      Given the notebook "content/blog/kinds/index.ipynb" with the cells:
        | kind     | source |
        | markdown | prose  |
        | code     | code   |
      And the notebook "content/blog/kinds/index.ipynb" with the metadata:
        """
        {"title": "Kinds"}
        """
      When the server is started in the site
      And I request "/admin/edit?key=/blog/kinds"
      Then the response contains '<textarea name="_cells.0.source" data-editor="markdown" data-mode="source"'
      And the response contains '<button type="button" class="cell-preview-toggle" aria-pressed="false" aria-controls="preview-cell-0">Preview</button>'
      And the response contains '<div class="cell-preview" id="preview-cell-0" role="region" aria-label="Preview of cell 1" hidden></div>'
      And the response does not contain 'preview-cell-1'

  # spec: admin-notebook-editor/A Markdown cell can be previewed
  Rule: A Markdown cell can be previewed

    Background:
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind     | source |
        | markdown | Saved  |
      And the notebook "content/blog/n/index.ipynb" with the metadata:
        """
        {"title": "N"}
        """

    Scenario: Posted text is answered as the site would publish it
      When the server is started in the site
      And I post to "/admin/notebook/markdown" with:
        | name   | value                     |
        | key    | /blog/n                   |
        | source | Some **bold** [text](/a/) |
      Then the response status is 200
      And the response header "content-type" is "text/html; charset=utf-8"
      And the response contains "<p>Some <strong>bold</strong> <a href="
      And the file "content/blog/n/index.ipynb" does not contain "bold"

    Scenario: What could run in the admin is taken out
      When the server is started in the site
      And I post to "/admin/notebook/markdown" with:
        | name   | value                                                                  |
        | key    | /blog/n                                                                |
        | source | Text <script>alert(1)</script><img src="x.png" onerror="alert(2)"> end |
      Then the response status is 200
      And the response contains "Text"
      And the response contains 'src="x.png"'
      And the response does not contain "<script"
      And the response does not contain "onerror"

    Scenario: Blank text is answered with nothing
      When the server is started in the site
      And I post to "/admin/notebook/markdown" with:
        | name   | value   |
        | key    | /blog/n |
        | source |         |
      Then the response status is 200
      And the response does not contain "nb-markdown"
      And the response does not contain "<p"

    Scenario: A cell's attachment is shown from its own bytes
      Given the fixture notebook "attachments.ipynb" as "content/blog/att/index.ipynb"
      And the notebook "content/blog/att/index.ipynb" with the metadata:
        """
        {"title": "Att"}
        """
      When the server is started in the site
      And I post to "/admin/notebook/markdown" with:
        | name   | value                        |
        | key    | /blog/att                    |
        | from   | 0                            |
        | source | ![plot](attachment:plot.png) |
      Then the response status is 200
      And the response contains 'src="data:image/png;base64,'

    Scenario: A key that names no record is not found
      When the server is started in the site
      And I post to "/admin/notebook/markdown" with:
        | name   | value    |
        | key    | /nothing |
        | source | Text     |
      Then the response status is 404

  # spec: admin-notebook-editor/Stored outputs are shown under their cell
  Rule: Stored outputs are shown under their cell

    Scenario: A stored result is shown under its cell, read-only
      Given the fixture notebook "basic.ipynb" as "content/blog/basic/index.ipynb"
      And the notebook "content/blog/basic/index.ipynb" with the metadata:
        """
        {"title": "Basic"}
        """
      When the server is started in the site
      And I request "/admin/edit?key=/blog/basic"
      Then the response status is 200
      And the response contains '<div class="cell-output"'
      And the response contains "3.141592653589793"
      And the response lists 'name="_cells.1.source"' before '<div class="cell-output"'
      And the response lists '<div class="cell-output"' before 'name="_cells.2.source"'
      And the response does not contain "contenteditable"
      And the response does not contain 'name="_cells.1.output"'

    Scenario: A cell without outputs shows none
      Given the notebook "content/blog/few/index.ipynb" with the cells:
        | kind | source   | output |
        | code | x = 1    |        |
        | code | print(2) | 2      |
      And the notebook "content/blog/few/index.ipynb" with the metadata:
        """
        {"title": "Few"}
        """
      When the server is started in the site
      And I request "/admin/edit?key=/blog/few"
      Then the response lists 'name="_cells.1.source"' before '<div class="cell-output"'

    Scenario: A stored plot is shown through the admin's image route
      Given the fixture notebook "basic.ipynb" as "content/blog/basic/index.ipynb"
      And the notebook "content/blog/basic/index.ipynb" with the metadata:
        """
        {"title": "Basic"}
        """
      When the server is started in the site
      And I request "/admin/edit?key=/blog/basic"
      Then the response contains 'src="/admin/notebook/output?key=/blog/basic&amp;name=nb-'
      When I request the first notebook image in the response
      Then the response status is 200
      And the response header "content-type" is "image/png"

    Scenario: A hidden record's plot is shown too
      Given the fixture notebook "basic.ipynb" as "content/blog/basic/index.ipynb"
      And the notebook "content/blog/basic/index.ipynb" with the metadata:
        """
        {"title": "Basic", "_hidden": true}
        """
      When the server is started in the site
      And I request "/admin/edit?key=/blog/basic"
      Then the response contains 'src="/admin/notebook/output?key=/blog/basic&amp;name=nb-'
      When I request the first notebook image in the response
      Then the response status is 200
      And the response header "content-type" is "image/png"

    Scenario Outline: The image route answers only the images of a notebook's outputs
      Given the fixture notebook "basic.ipynb" as "content/blog/basic/index.ipynb"
      And the notebook "content/blog/basic/index.ipynb" with the metadata:
        """
        {"title": "Basic"}
        """
      And the file "content/blog/plain/index.md":
        """
        +++
        title = "Plain"
        +++
        """
      When the server is started in the site
      And I request "/admin/edit?key=/blog/basic"
      And I request the first notebook image in the response
      Then the response status is 200
      When I request "<url>"
      Then the response status is 404

      Examples:
        | url                                                                  |
        | /admin/notebook/output?key=/blog/basic&name=nb-0000000000000000.png |
        | /admin/notebook/output?key=/blog/basic&name=..%2Fmotabhai.toml       |
        | /admin/notebook/output?key=/blog/basic&name=index.ipynb              |
        | /admin/notebook/output?key=/blog/plain&name=nb-0000000000000000.png |
        | /admin/notebook/output?key=/nothing&name=nb-0000000000000000.png    |

    Scenario: What cannot reach the site cannot reach the admin
      Given the fixture notebook "unsafe.ipynb" as "content/blog/unsafe/index.ipynb"
      And the notebook "content/blog/unsafe/index.ipynb" with the metadata:
        """
        {"title": "Unsafe"}
        """
      When the server is started in the site
      And I request "/admin/edit?key=/blog/unsafe"
      Then the response status is 200
      And the response contains '<div class="cell-output"'
      And the response contains "KEEP-ME"
      And the response contains '<table class="dataframe"'
      And the response does not contain '<script>document.title'
      And the response does not contain 'document.title = "pwned"'
      And the response does not contain "onerror"
      And the response does not contain "alert(1)"

  Rule: The edit page marks out-of-date and not-run cells

    Scenario: Output of edited code is marked, the rest is not
      Given the notebook "content/blog/stale/index.ipynb":
        """
        [
          {"cell_type": "code", "source": "print(0)", "execution_count": 1,
           "outputs": [{"output_type": "stream", "name": "stdout", "text": "0\n"}]},
          {"cell_type": "code", "source": "print(1)", "execution_count": 2,
           "metadata": {"motabhai": {"stale_at": 2}},
           "outputs": [{"output_type": "stream", "name": "stdout", "text": "1\n"}]},
          {"cell_type": "code", "source": "never = 1"}
        ]
        """
      And the notebook "content/blog/stale/index.ipynb" with the metadata:
        """
        {"title": "Stale"}
        """
      When the server is started in the site
      And I request "/admin/edit?key=/blog/stale"
      Then the response contains '<span class="tag stale">Out of date</span>'
      And the response contains '<span class="tag not-run">Not run</span>'
      And the response lists 'name="_cells.1.source"' before 'Out of date'
      And the response lists 'Out of date' before 'name="_cells.2.source"'
      And the response lists 'name="_cells.2.source"' before 'Not run'

    Scenario: A cell run again elsewhere is no longer marked
      Given the notebook "content/blog/rerun/index.ipynb":
        """
        [
          {"cell_type": "code", "source": "print(2)", "execution_count": 3,
           "metadata": {"motabhai": {"stale_at": 2}},
           "outputs": [{"output_type": "stream", "name": "stdout", "text": "2\n"}]}
        ]
        """
      And the notebook "content/blog/rerun/index.ipynb" with the metadata:
        """
        {"title": "Rerun"}
        """
      When the server is started in the site
      And I request "/admin/edit?key=/blog/rerun"
      Then the response contains '<div class="cell-output"'
      And the response does not contain "Out of date"
      And the response does not contain "Not run"

    Scenario Outline: A cell run again with the same count is marked only while its output is the old one: <printed>
      Given the notebook "content/blog/again/index.ipynb" with the cells:
        | kind | source   | output |
        | code | print(1) | 1      |
      And the notebook "content/blog/again/index.ipynb" with the metadata:
        """
        {"title": "Again"}
        """
      And the record "/blog/again" is saved with the cells:
        | from | kind | source   |
        | 0    |      | print(2) |
      And cell 0 of the notebook "content/blog/again/index.ipynb" is run again with the execution count 1, printing "<printed>"
      When the server is started in the site
      And I request "/admin/edit?key=/blog/again"
      Then the response contains '<div class="cell-output"'
      And the response <marked> "Out of date"

      Examples:
        | printed | marked           |
        | 2       | does not contain |
        | 1       | contains         |

    Scenario: Saving changed code marks its output, and the mark is there when the page is opened again
      Given the notebook "content/blog/edited/index.ipynb" with the cells:
        | kind | source   | output |
        | code | print(1) | 1      |
      And the notebook "content/blog/edited/index.ipynb" with the metadata:
        """
        {"title": "Edited"}
        """
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/edited" with:
        | name             | value    |
        | title            | Edited   |
        | _cells           |          |
        | _cells.0.kind    | code     |
        | _cells.0._source | 0        |
        | _cells.0.source  | print(2) |
      Then the response status is 303
      When I request "/admin/edit?key=/blog/edited"
      Then the response contains '<span class="tag stale">Out of date</span>'
      And the response contains "print(2)"

  # spec: admin-notebook-editor/Cells can be added, removed, moved and changed
  Rule: Cells can be added, removed, moved and changed

    Background:
      Given the notebook "content/blog/cells/index.ipynb" with the cells:
        | kind     | source      |
        | code     | alpha-code  |
        | markdown | beta-text   |
        | markdown | gamma-text  |
      And the notebook "content/blog/cells/index.ipynb" with the metadata:
        """
        {"title": "Cells"}
        """

    Scenario: Every cell has its buttons
      When the server is started in the site
      And I request "/admin/edit?key=/blog/cells"
      Then the response contains 'name="_action" value="cell-add:1:markdown"'
      And the response contains 'name="_action" value="cell-add:1:code"'
      And the response contains 'name="_action" value="cell-up:1"'
      And the response contains 'name="_action" value="cell-down:1"'
      And the response contains 'name="_action" value="cell-remove:1"'
      And the response contains 'name="_action" value="cell-kind:0:markdown"'
      And the response contains 'name="_action" value="cell-kind:1:code"'
      And the response contains 'aria-label="Add Markdown cell below"'
      And the response contains 'aria-label="Add code cell below"'
      And the response contains 'aria-label="Move up"'
      And the response contains 'aria-label="Move down"'
      And the response contains 'aria-label="Delete"'
      And the response contains 'aria-label="Switch to Markdown"'
      And the response contains 'aria-label="Switch to code"'

    Scenario: An empty notebook offers a first cell
      Given the notebook "content/blog/empty/index.ipynb" with the cells:
        | kind | source |
      And the notebook "content/blog/empty/index.ipynb" with the metadata:
        """
        {"title": "Empty"}
        """
      When the server is started in the site
      And I request "/admin/edit?key=/blog/empty"
      Then the response status is 200
      And the response contains 'name="_cells"'
      And the response contains 'name="_action" value="cell-add:-1:markdown"'
      And the response contains 'name="_action" value="cell-add:-1:code"'
      And the response contains 'aria-label="Add Markdown cell"'
      And the response contains 'aria-label="Add code cell"'
      And the response does not contain 'data-cell="0"'

    Scenario Outline: Moving and deleting change the form, not the file: <action>
      Given the state of the file "content/blog/cells/index.ipynb" is remembered
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/cells" with:
        | name             | value        |
        | title            | Cells        |
        | _cells           |              |
        | _cells.0.kind    | code         |
        | _cells.0._source | 0            |
        | _cells.0.source  | alpha edited |
        | _cells.1.kind    | markdown     |
        | _cells.1._source | 1            |
        | _cells.1.source  | beta-text    |
        | _cells.2.kind    | markdown     |
        | _cells.2._source | 2            |
        | _cells.2.source  | gamma-text   |
        | _action          | <action>     |
      Then the response status is 200
      And the response contains 'name="_cells.<slot>._source" value="<came from>"'
      And the response contains "alpha edited"
      And the response does not contain 'name="_cells.<gone>.kind"'
      And the file "content/blog/cells/index.ipynb" is unchanged

      Examples:
        | action        | slot | came from | gone |
        | cell-up:2     | 1    | 2         | 3    |
        | cell-down:0   | 0    | 1         | 3    |
        | cell-remove:1 | 1    | 2         | 2    |

    Scenario Outline: A cell added shows in the form with no file index: <action>
      Given the state of the file "content/blog/cells/index.ipynb" is remembered
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/cells" with:
        | name             | value      |
        | title            | Cells      |
        | _cells           |            |
        | _cells.0.kind    | code       |
        | _cells.0._source | 0          |
        | _cells.0.source  | alpha-code |
        | _cells.1.kind    | markdown   |
        | _cells.1._source | 1          |
        | _cells.1.source  | beta-text  |
        | _action          | <action>   |
      Then the response status is 200
      And the response contains 'name="_cells.<slot>.kind" value="<kind>"'
      And the response contains 'name="_cells.<slot>.source" data-editor="<editor>"'
      And the response does not contain 'name="_cells.<slot>._source"'
      And the response contains 'name="_cells.2.kind"'
      And the file "content/blog/cells/index.ipynb" is unchanged

      Examples:
        | action               | slot | kind     | editor   |
        | cell-add:0:code      | 1    | code     | code     |
        | cell-add:-1:markdown | 0    | markdown | markdown |
        | cell-add:1:code      | 2    | code     | code     |

    Scenario: Deleting the last cell leaves an empty notebook in the form
      Given the state of the file "content/blog/cells/index.ipynb" is remembered
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/cells" with:
        | name             | value         |
        | title            | Cells         |
        | _cells           |               |
        | _cells.0.kind    | code          |
        | _cells.0._source | 0             |
        | _cells.0.source  | alpha-code    |
        | _action          | cell-remove:0 |
      Then the response status is 200
      And the response contains 'name="_cells"'
      And the response does not contain 'data-cell="0"'
      And the response contains 'name="_action" value="cell-add:-1:markdown"'
      And the file "content/blog/cells/index.ipynb" is unchanged

    Scenario: A cell switched to Markdown keeps its text and loses its outputs on the page
      Given the notebook "content/blog/switch/index.ipynb" with the cells:
        | kind | source   | output |
        | code | print(1) | 1      |
      And the notebook "content/blog/switch/index.ipynb" with the metadata:
        """
        {"title": "Switch"}
        """
      And the state of the file "content/blog/switch/index.ipynb" is remembered
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/switch" with:
        | name             | value              |
        | title            | Switch             |
        | _cells           |                    |
        | _cells.0.kind    | code               |
        | _cells.0._source | 0                  |
        | _cells.0.source  | print(1)           |
        | _action          | cell-kind:0:markdown |
      Then the response status is 200
      And the response contains 'name="_cells.0.kind" value="markdown"'
      And the response contains '<textarea name="_cells.0.source" data-editor="markdown"'
      And the response contains "print(1)"
      And the response contains 'name="_action" value="cell-kind:0:code"'
      And the response does not contain '<div class="cell-output"'
      And the file "content/blog/switch/index.ipynb" is unchanged

    Scenario: A Markdown cell switched to code is a code cell with its text
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/cells" with:
        | name             | value                |
        | title            | Cells                |
        | _cells           |                      |
        | _cells.0.kind    | markdown             |
        | _cells.0._source | 1                    |
        | _cells.0.source  | beta-text            |
        | _action          | cell-kind:0:code     |
      Then the response status is 200
      And the response contains 'name="_cells.0.kind" value="code"'
      And the response contains '<textarea name="_cells.0.source" data-editor="code" data-language="python"'
      And the response contains "beta-text"

  Rule: A save over HTTP writes the cells

    Background:
      Given the notebook "content/blog/saved/index.ipynb" with the cells:
        | kind     | source     |
        | markdown | Intro text |
        | code     | x = 1      |
      And the notebook "content/blog/saved/index.ipynb" with the metadata:
        """
        {"title": "Saved", "date": "2026-11-30"}
        """

    Scenario: Edited, added, moved and removed cells are saved
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/saved" with:
        | name             | value       |
        | title            | Saved       |
        | date             | 2026-11-30  |
        | _cells           |             |
        | _cells.0.kind    | code        |
        | _cells.0.source  | y = 2       |
        | _cells.1.kind    | markdown    |
        | _cells.1._source | 0           |
        | _cells.1.source  | Edited text |
      Then the response status is 303
      And the response header "location" is "/admin/edit?key=/blog/saved&saved"
      And the notebook "content/blog/saved/index.ipynb" has the cells:
        | kind     | source      |
        | code     | y = 2       |
        | markdown | Edited text |
      And the notebook "content/blog/saved/index.ipynb" gives every cell an id of its own

    Scenario: Saving the page as it was opened writes nothing
      Given the state of the file "content/blog/saved/index.ipynb" is remembered
      When the server is started in the site
      And I request "/admin/edit?key=/blog/saved"
      Then the response contains 'name="_cells.1._source" value="1"'
      When I post to "/admin/edit?key=/blog/saved" with:
        | name             | value      |
        | title            | Saved      |
        | date             | 2026-11-30 |
        | tags             |            |
        | _cells           |            |
        | _cells.0.kind    | markdown   |
        | _cells.0._source | 0          |
        | _cells.0.source  | Intro text |
        | _cells.1.kind    | code       |
        | _cells.1._source | 1          |
        | _cells.1.source  | x = 1      |
      Then the response status is 303
      And the file "content/blog/saved/index.ipynb" is unchanged

  # spec: admin-notebook-editor/Validation problems are shown as for Markdown posts
  Rule: Validation problems are shown as for Markdown posts

    Background:
      Given the notebook "content/blog/saved/index.ipynb" with the cells:
        | kind     | source     |
        | markdown | Intro text |
        | code     | x = 1      |
      And the notebook "content/blog/saved/index.ipynb" with the metadata:
        """
        {"title": "Saved"}
        """

    Scenario: A refused title is shown under the title and the cells keep their text
      Given the state of the file "content/blog/saved/index.ipynb" is remembered
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/saved" with:
        | name             | value         |
        | title            |               |
        | _cells           |               |
        | _cells.0.kind    | markdown      |
        | _cells.0._source | 0             |
        | _cells.0.source  | Unsaved words |
        | _cells.1.kind    | code          |
        | _cells.1._source | 1             |
        | _cells.1.source  | x = 1         |
      Then the response status is 422
      And the response contains "motabhai::content::missing_field"
      And the response lists 'class="doc-title"' before "motabhai::content::missing_field"
      And the response lists "motabhai::content::missing_field" before 'name="_cells"'
      And the response contains "Unsaved words"
      And the response contains 'data-cell="1" data-kind="code"'
      And the file "content/blog/saved/index.ipynb" is unchanged

    Scenario: A refused property opens Properties
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/saved" with:
        | name             | value         |
        | title            | Saved         |
        | date             | not a date    |
        | _cells           |               |
        | _cells.0.kind    | markdown      |
        | _cells.0._source | 0             |
        | _cells.0.source  | Unsaved words |
      Then the response status is 422
      And the response contains 'class="panel properties" open'
      And the response contains "Unsaved words"
      And the notebook "content/blog/saved/index.ipynb" has the cells:
        | kind     | source     |
        | markdown | Intro text |
        | code     | x = 1      |

    Scenario: A problem with a cell is shown at that cell
      Given the state of the file "content/blog/saved/index.ipynb" is remembered
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/saved" with:
        | name             | value         |
        | title            | Saved         |
        | _cells           |               |
        | _cells.0.kind    | markdown      |
        | _cells.0._source | 0             |
        | _cells.0.source  | Unsaved words |
        | _cells.1.kind    | code          |
        | _cells.1._source | 7             |
        | _cells.1.source  | x = 1         |
      Then the response status is 422
      And the response lists 'name="_cells.1.source"' before "motabhai::admin::invalid_cell"
      And the response lists 'data-cell="1"' before "motabhai::admin::invalid_cell"
      And the response contains "Unsaved words"
      And the file "content/blog/saved/index.ipynb" is unchanged

  # spec: admin-notebook-editor/A notebook changed on disk is not overwritten
  Rule: A notebook changed on disk is not overwritten

    Background:
      Given the notebook "content/blog/race/index.ipynb" with the cells:
        | kind     | source | output |
        | markdown | Intro  |        |
        | code     | x = 1  | 1      |
      And the notebook "content/blog/race/index.ipynb" with the metadata:
        """
        {"title": "Race"}
        """

    Scenario: A page opened and saved writes the edit
      When the server is started in the site
      And I request "/admin/edit?key=/blog/race"
      Then the response contains '<input type="hidden" name="_cells.rev" value="'
      When I remember the cells revision of the response
      And I post to "/admin/edit?key=/blog/race" with the remembered cells revision and:
        | name             | value        |
        | title            | Race         |
        | _cells           |              |
        | _cells.0.kind    | markdown     |
        | _cells.0._source | 0            |
        | _cells.0.source  | Intro edited |
        | _cells.1.kind    | code         |
        | _cells.1._source | 1            |
        | _cells.1.source  | x = 1        |
      Then the response status is 303
      And the notebook "content/blog/race/index.ipynb" has the cells:
        | kind     | source       |
        | markdown | Intro edited |
        | code     | x = 1        |

    Scenario: A save after the file changed on disk is refused until the page is reloaded
      When the server is started in the site
      And I request "/admin/edit?key=/blog/race"
      And I remember the cells revision of the response
      And the notebook "content/blog/race/index.ipynb" with the cells:
        | kind     | source       | output |
        | markdown | From Jupyter |        |
        | markdown | Intro        |        |
        | code     | x = 1        | 1      |
      And the notebook "content/blog/race/index.ipynb" with the metadata:
        """
        {"title": "Race"}
        """
      And the state of the file "content/blog/race/index.ipynb" is remembered
      And I post to "/admin/edit?key=/blog/race" with the remembered cells revision and:
        | name             | value        |
        | title            | Race         |
        | _cells           |              |
        | _cells.0.kind    | markdown     |
        | _cells.0._source | 0            |
        | _cells.0.source  | Intro edited |
        | _cells.1.kind    | code         |
        | _cells.1._source | 1            |
        | _cells.1.source  | x = 1        |
      Then the response status is 422
      And the response contains "motabhai::admin::notebook_changed"
      And the response contains "changed on disk"
      And the response lists "motabhai::admin::notebook_changed" before 'data-cell="0"'
      And the response contains "Intro edited"
      And the response carries the remembered cells revision
      And the response does not contain '<div class="cell-output"'
      And the response does not contain "From Jupyter"
      And the file "content/blog/race/index.ipynb" is unchanged
      When I post to "/admin/edit?key=/blog/race" with the remembered cells revision and:
        | name             | value           |
        | title            | Race            |
        | _cells           |                 |
        | _cells.0.kind    | markdown        |
        | _cells.0._source | 0               |
        | _cells.0.source  | Intro edited    |
        | _action          | cell-add:0:code |
      Then the response status is 200
      And the response contains "motabhai::admin::notebook_changed"
      And the response carries the remembered cells revision
      When I post to "/admin/preview?key=/blog/race" with the remembered cells revision and:
        | name             | value        |
        | title            | Race         |
        | _cells           |              |
        | _cells.0.kind    | markdown     |
        | _cells.0._source | 0            |
        | _cells.0.source  | Intro edited |
      Then the response status is 422
      And the response contains "motabhai::admin::notebook_changed"
      And the file "content/blog/race/index.ipynb" is unchanged
      When I request "/admin/edit?key=/blog/race"
      Then the response contains "From Jupyter"
      And the response contains '<div class="cell-output"'
      And the response does not contain "motabhai::admin::notebook_changed"
      When I remember the cells revision of the response
      And I post to "/admin/edit?key=/blog/race" with the remembered cells revision and:
        | name             | value        |
        | title            | Race         |
        | _cells           |              |
        | _cells.0.kind    | markdown     |
        | _cells.0._source | 0            |
        | _cells.0.source  | From Jupyter |
        | _cells.1.kind    | markdown     |
        | _cells.1._source | 1            |
        | _cells.1.source  | Intro edited |
        | _cells.2.kind    | code         |
        | _cells.2._source | 2            |
        | _cells.2.source  | x = 1        |
      Then the response status is 303
      And the notebook "content/blog/race/index.ipynb" has the cells:
        | kind     | source       |
        | markdown | From Jupyter |
        | markdown | Intro edited |
        | code     | x = 1        |
      And the notebook "content/blog/race/index.ipynb" has "/cells/2/outputs/0/text" equal to '["1"]'

  Rule: Restoring a draft with cells shows them without saving

    Scenario: Posting restore with added and edited cells shows them
      Given the notebook "content/blog/draft/index.ipynb" with the cells:
        | kind     | source   | output |
        | markdown | Intro    |        |
        | code     | print(1) | 1      |
      And the notebook "content/blog/draft/index.ipynb" with the metadata:
        """
        {"title": "Draft"}
        """
      And the state of the file "content/blog/draft/index.ipynb" is remembered
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/draft" with:
        | name             | value         |
        | title            | Draft         |
        | _cells           |               |
        | _cells.0.kind    | markdown      |
        | _cells.0._source | 0             |
        | _cells.0.source  | Intro         |
        | _cells.1.kind    | code          |
        | _cells.1.source  | y = 2         |
        | _cells.2.kind    | code          |
        | _cells.2._source | 1             |
        | _cells.2.source  | print(1)      |
        | _action          | restore       |
      Then the response status is 200
      And the response contains '<textarea name="_cells.1.source" data-editor="code"'
      And the response contains "y = 2"
      And the response lists 'name="_cells.2.source"' before '<div class="cell-output"'
      And the response lists 'y = 2' before 'name="_cells.2.source"'
      And the file "content/blog/draft/index.ipynb" is unchanged

  Rule: The New page form offers the format

    Scenario: A model allowing both formats offers the choice, Markdown first
      When the server is started in the site
      And I request "/admin/new?parent=/blog&model=blog-post"
      Then the response status is 200
      And the response contains "<legend>Format</legend>"
      And the response contains 'name="_format" value="markdown" checked'
      And the response contains 'name="_format" value="notebook"'
      And the response does not contain 'name="_notebook"'
      And the response does not contain "multipart/form-data"

    Scenario: With the notebook format chosen the form takes an uploaded notebook
      When the server is started in the site
      And I request "/admin/new?parent=/blog&model=blog-post&_format=notebook"
      Then the response status is 200
      And the response contains 'name="_format" value="notebook" checked'
      And the response contains 'enctype="multipart/form-data"'
      And the response contains 'type="file" name="_notebook" accept=".ipynb"'
      And the response does not contain "data-writing"

    Scenario: With the notebook format chosen the form has no body field
      When the server is started in the site
      And I request "/admin/new?parent=/blog&model=blog-post&_format=notebook"
      Then the response contains 'name="title"'
      And the response does not contain 'name="body"'
      When I request "/admin/new?parent=/blog&model=blog-post&_format=markdown"
      Then the response contains 'name="body"'

    Scenario: A model with one format offers no choice
      When the server is started in the site
      And I request "/admin/new?parent=/&model=page"
      Then the response status is 200
      And the response contains 'name="title"'
      And the response does not contain "_format"
      And the response does not contain "_notebook"
      When I request "/admin/new?parent=/blog&model=blog-post"
      Then the response contains 'name="_format"'

    Scenario: A notebook is created with the form's fields in its metadata
      When the server is started in the site
      And I post to "/admin/new?parent=/blog&model=blog-post" as multipart with:
        | name    | value    |
        | _id     | analysis |
        | _format | notebook |
        | title   | Analysis |
      Then the response status is 303
      And the response header "location" is "/admin/edit?key=/blog/analysis"
      And the file "content/blog/analysis/index.ipynb" exists
      And there is no file "content/blog/analysis/index.md"
      And the notebook "content/blog/analysis/index.ipynb" has "/metadata/motabhai/title" equal to '"Analysis"'
      And the notebook "content/blog/analysis/index.ipynb" has "/nbformat_minor" equal to '5'
      And the notebook "content/blog/analysis/index.ipynb" has "/cells/0/cell_type" equal to '"markdown"'
      When I request "/admin/edit?key=/blog/analysis"
      Then the response contains 'name="_cells"'
      And the response contains '<span class="tag notebook">Notebook</span>'

    Scenario: An uploaded notebook becomes the post
      When the server is started in the site
      And I post to "/admin/new?parent=/blog&model=blog-post" with the fixture notebook "basic.ipynb" as the file "_notebook" and:
        | name    | value        |
        | _id     | from-jupyter |
        | _format | notebook     |
        | title   | From Jupyter |
      Then the response status is 303
      And the response header "location" is "/admin/edit?key=/blog/from-jupyter"
      And the notebook "content/blog/from-jupyter/index.ipynb" has "/metadata/motabhai/title" equal to '"From Jupyter"'
      And the notebook "content/blog/from-jupyter/index.ipynb" has "/cells/2/outputs/0/output_type" equal to '"display_data"'
      And the notebook "content/blog/from-jupyter/index.ipynb" has "/metadata/custom_tool/keep" equal to '"me"'
      And there is no file "content/blog/from-jupyter/index.md"

    Scenario: A format the model does not allow is refused
      When the server is started in the site
      And I post to "/admin/new?parent=/&model=page" with:
        | name    | value    |
        | _id     | forged   |
        | _format | notebook |
        | title   | Forged   |
      Then the response status is 422
      And there is no file "content/forged/index.ipynb"
      And there is no file "content/forged/index.md"
      When I post to "/admin/new?parent=/&model=page" as multipart with:
        | name    | value    |
        | _id     | forged   |
        | _format | notebook |
        | title   | Forged   |
      Then the response status is 422
      And there is no file "content/forged/index.ipynb"
      And there is no file "content/forged/index.md"

    Scenario: A file that is not a notebook is refused with its name shown
      When the server is started in the site
      And I post to "/admin/new?parent=/blog&model=blog-post" with a file named "notes.ipynb" containing "this is not JSON" as the file "_notebook" and:
        | name    | value    |
        | _id     | bad      |
        | _format | notebook |
        | title   | Bad      |
      Then the response status is 422
      And the response contains "notes.ipynb"
      And the response contains 'type="file" name="_notebook"'
      And there is no file "content/blog/bad/index.ipynb"
      When the site is loaded
      Then there is no record "/blog/bad"

  # spec: admin-notebook-editor/Notebook posts are recognisable in the admin's lists
  Rule: Notebook posts are recognisable in the admin's lists

    Background:
      Given the notebook "content/blog/analysis/index.ipynb" with the cells:
        | kind     | source |
        | markdown | Hello  |
      And the notebook "content/blog/analysis/index.ipynb" with the metadata:
        """
        {"title": "Analysis"}
        """
      And the file "content/blog/plain/index.md":
        """
        +++
        title = "Plain"
        +++
        """

    Scenario: The Pages table marks a notebook
      When the server is started in the site
      And I request "/admin/pages"
      Then the response contains '<a href="/admin/edit?key=/blog/analysis" class="label">Analysis</a> <span class="tag notebook">Notebook</span>'
      And the response does not contain '<a href="/admin/edit?key=/blog/plain" class="label">Plain</a> <span class="tag notebook">'

    Scenario: The page tree marks a notebook
      When the server is started in the site
      And I request "/admin/tree/children?key=/blog"
      Then the response contains '<a href="/admin/edit?key=/blog/analysis" class="label">Analysis</a> <span class="tag notebook">Notebook</span>'
      And the response contains 'href="/admin/edit?key=/blog/plain"'
      And the response does not contain '<a href="/admin/edit?key=/blog/plain" class="label">Plain</a> <span class="tag notebook">'

    Scenario: Search results mark a notebook
      When the server is started in the site
      And I request "/admin/search?q=analysis"
      Then the response contains 'href="/admin/edit?key=/blog/analysis"'
      And the response contains '<span class="tag notebook">Notebook</span>'
      When I request "/admin/search?q=plain"
      Then the response contains 'href="/admin/edit?key=/blog/plain"'
      And the response does not contain 'class="tag notebook"'

    Scenario: The edit button of a built notebook page opens its edit page
      When the server is started in the site
      And I request "/blog/analysis/"
      Then the response contains 'id="motabhai-edit" href="/admin/jump?url=/blog/analysis/"'
      When I request "/admin/jump?url=/blog/analysis/"
      Then the response status is 303
      And the response header "location" is "/admin/edit?key=/blog/analysis"

  Rule: Posted run results are shown, carried along and saved

    Background:
      Given the notebook "content/blog/run/index.ipynb":
        """
        [
          {"cell_type": "code", "source": "print(1)", "execution_count": 1,
           "metadata": {"motabhai": {"stale_at": 1}},
           "outputs": [{"output_type": "stream", "name": "stdout", "text": "OLD-OUTPUT\n"}]},
          {"cell_type": "code", "source": "never = 1"},
          {"cell_type": "markdown", "source": "Notes"}
        ]
        """
      And the notebook "content/blog/run/index.ipynb" with the metadata:
        """
        {"title": "Run"}
        """
      And the state of the file "content/blog/run/index.ipynb" is remembered

    Scenario: Every code cell carries two empty hidden inputs for a run's results
      When the server is started in the site
      And I request "/admin/edit?key=/blog/run"
      Then the response status is 200
      And the response contains '<input type="hidden" name="_cells.0.outputs" value="">'
      And the response contains '<input type="hidden" name="_cells.0.execution_count" value="">'
      And the response contains '<input type="hidden" name="_cells.1.outputs" value="">'
      And the response contains '<input type="hidden" name="_cells.1.execution_count" value="">'
      And the response does not contain 'name="_cells.2.outputs"'
      And the response does not contain 'name="_cells.2.execution_count"'
      And the response lists 'name="_cells.0._source"' before 'name="_cells.0.outputs"'
      And the response lists 'name="_cells.0.execution_count"' before 'name="_cells.0.source"'
      And the response contains "OLD-OUTPUT"

    Scenario: Moving a cell shows its posted outputs and carries them along
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/run" with:
        | name                      | value                                                         |
        | title                     | Run                                                           |
        | _cells                    |                                                               |
        | _cells.0.kind             | code                                                          |
        | _cells.0._source          | 0                                                             |
        | _cells.0.source           | print(1)                                                      |
        | _cells.0.outputs          | [{"output_type": "stream", "name": "stdout", "text": "RAN-OK"}] |
        | _cells.0.execution_count  | 3                                                             |
        | _cells.1.kind             | code                                                          |
        | _cells.1._source          | 1                                                             |
        | _cells.1.source           | never = 1                                                     |
        | _action                   | cell-down:0                                                   |
      Then the response status is 200
      And the response contains 'name="_cells.1._source" value="0"'
      And the response contains "RAN-OK"
      And the response does not contain "OLD-OUTPUT"
      And the response contains 'name="_cells.1.outputs" value="[{&quot;'
      And the response contains "RAN-OK&quot;}]"
      And the response contains 'name="_cells.1.execution_count" value="3"'
      And the response contains 'name="_cells.0.outputs" value=""'
      And the file "content/blog/run/index.ipynb" is unchanged

    Scenario: A cell with posted outputs is neither out of date nor not run
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/run" with:
        | name                      | value                                                         |
        | title                     | Run                                                           |
        | _cells                    |                                                               |
        | _cells.0.kind             | code                                                          |
        | _cells.0._source          | 0                                                             |
        | _cells.0.source           | print(2)                                                      |
        | _cells.0.outputs          | [{"output_type": "stream", "name": "stdout", "text": "FRESH-0"}] |
        | _cells.0.execution_count  | 2                                                             |
        | _cells.1.kind             | code                                                          |
        | _cells.1._source          | 1                                                             |
        | _cells.1.source           | never = 2                                                     |
        | _cells.1.outputs          | []                                                            |
        | _cells.1.execution_count  | 4                                                             |
        | _action                   | restore                                                       |
      Then the response status is 200
      And the response contains "FRESH-0"
      And the response does not contain "Out of date"
      And the response does not contain "Not run"
      And the response contains 'data-original="print(2)"'
      And the response contains 'data-original="never = 2"'
      And the response contains 'name="_cells.1.outputs" value="[]"'

    Scenario: Posted outputs are sanitised and carried as data
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/run" with:
        | name                      | value                                                         |
        | title                     | Run                                                           |
        | _cells                    |                                                               |
        | _cells.0.kind             | code                                                          |
        | _cells.0._source          | 0                                                             |
        | _cells.0.source           | print(1)                                                      |
        | _cells.0.outputs          | [{"output_type": "display_data", "metadata": {}, "data": {"text/html": "<p>SAFE-TEXT</p><script>alert(1)</script>"}}] |
        | _cells.0.execution_count  | 3                                                             |
        | _action                   | restore                                                       |
      Then the response status is 200
      And the response contains "SAFE-TEXT"
      And the response does not contain "<script>alert"
      And the response contains "&lt;script&gt;alert(1)"

    Scenario: A posted image is shown from its own bytes
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/run" with:
        | name                      | value                                                         |
        | title                     | Run                                                           |
        | _cells                    |                                                               |
        | _cells.0.kind             | code                                                          |
        | _cells.0._source          | 0                                                             |
        | _cells.0.source           | plot()                                                        |
        | _cells.0.outputs          | [{"output_type": "display_data", "metadata": {}, "data": {"image/png": "QUJD", "text/plain": "<Figure>"}}] |
        | _cells.0.execution_count  | 3                                                             |
        | _action                   | restore                                                       |
      Then the response status is 200
      And the response contains 'src="data:image/png;base64,QUJD"'
      And the response does not contain 'src="nb-'

    Scenario: Adding a cell keeps the others' posted outputs
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/run" with:
        | name                      | value                                                         |
        | title                     | Run                                                           |
        | _cells                    |                                                               |
        | _cells.0.kind             | code                                                          |
        | _cells.0._source          | 0                                                             |
        | _cells.0.source           | print(1)                                                      |
        | _cells.0.outputs          | [{"output_type": "stream", "name": "stdout", "text": "KEPT-RUN"}] |
        | _cells.0.execution_count  | 3                                                             |
        | _action                   | cell-add:0:code                                               |
      Then the response status is 200
      And the response contains "KEPT-RUN"
      And the response contains 'name="_cells.0.execution_count" value="3"'
      And the response contains 'name="_cells.1.outputs" value=""'
      And the response contains 'name="_cells.1.execution_count" value=""'

    Scenario: A cell edited after its run is shown and saved out of date
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/run" with:
        | name                      | value                                                         |
        | title                     | Run                                                           |
        | _cells                    |                                                               |
        | _cells.0.kind             | code                                                          |
        | _cells.0._source          | 0                                                             |
        | _cells.0.source           | print(3)                                                      |
        | _cells.0.outputs          | [{"output_type": "stream", "name": "stdout", "text": "RAN-2"}] |
        | _cells.0.execution_count  | 2                                                             |
        | _cells.0.ran_source       | print(2)                                                      |
        | _cells.0.token            | t-1                                                           |
        | _action                   | restore                                                       |
      Then the response status is 200
      And the response contains "RAN-2"
      And the response contains "Out of date"
      And the response contains 'data-original="print(2)"'
      And the response contains 'name="_cells.0.ran_source" value="print(2)"'
      And the response contains 'name="_cells.0.token" value="t-1"'
      When I post to "/admin/edit?key=/blog/run" with:
        | name                      | value                                                         |
        | title                     | Run                                                           |
        | _cells                    |                                                               |
        | _cells.0.kind             | code                                                          |
        | _cells.0._source          | 0                                                             |
        | _cells.0.source           | print(3)                                                      |
        | _cells.0.outputs          | [{"output_type": "stream", "name": "stdout", "text": "RAN-2"}] |
        | _cells.0.execution_count  | 2                                                             |
        | _cells.0.ran_source       | print(2)                                                      |
        | _cells.0.token            | t-1                                                           |
        | _cells.1.kind             | code                                                          |
        | _cells.1._source          | 1                                                             |
        | _cells.1.source           | never = 1                                                     |
        | _cells.2.kind             | markdown                                                      |
        | _cells.2._source          | 2                                                             |
        | _cells.2.source           | Notes                                                         |
      Then the response status is 303
      And the notebook "content/blog/run/index.ipynb" has "/cells/0/source" equal to '["print(3)"]'
      And the notebook "content/blog/run/index.ipynb" has "/cells/0/outputs/0/text" equal to '["RAN-2"]'
      And the notebook "content/blog/run/index.ipynb" has "/cells/0/metadata/motabhai/stale_at" equal to '2'

    Scenario: Switching a cell away from code drops its posted outputs
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/run" with:
        | name                      | value                                                         |
        | title                     | Run                                                           |
        | _cells                    |                                                               |
        | _cells.0.kind             | code                                                          |
        | _cells.0._source          | 0                                                             |
        | _cells.0.source           | print(1)                                                      |
        | _cells.0.outputs          | [{"output_type": "stream", "name": "stdout", "text": "GONE-RUN"}] |
        | _cells.0.execution_count  | 3                                                             |
        | _action                   | cell-kind:0:markdown                                          |
      Then the response status is 200
      And the response does not contain "GONE-RUN"
      And the response does not contain 'name="_cells.0.outputs"'
      And the response contains 'data-kind="markdown"'

    Scenario: A save writes the posted outputs
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/run" with:
        | name                      | value                                                         |
        | title                     | Run                                                           |
        | _cells                    |                                                               |
        | _cells.0.kind             | code                                                          |
        | _cells.0._source          | 0                                                             |
        | _cells.0.source           | print(1)                                                      |
        | _cells.0.outputs          | [{"output_type": "stream", "name": "stdout", "text": "SAVED-RUN"}] |
        | _cells.0.execution_count  | 3                                                             |
        | _cells.1.kind             | code                                                          |
        | _cells.1._source          | 1                                                             |
        | _cells.1.source           | never = 1                                                     |
        | _cells.1.outputs          |                                                               |
        | _cells.1.execution_count  |                                                               |
        | _cells.2.kind             | markdown                                                      |
        | _cells.2._source          | 2                                                             |
        | _cells.2.source           | Notes                                                         |
      Then the response status is 303
      And the notebook "content/blog/run/index.ipynb" has "/cells/0/outputs/0/text" equal to '["SAVED-RUN"]'
      And the notebook "content/blog/run/index.ipynb" has "/cells/0/execution_count" equal to '3'
      And the notebook "content/blog/run/index.ipynb" has "/cells/0/metadata" equal to '{}'
      And the notebook "content/blog/run/index.ipynb" has "/cells/1/outputs" equal to '[]'

    Scenario: The preview shows posted outputs and writes nothing
      When the server is started in the site
      And I post to "/admin/preview?key=/blog/run" with:
        | name                      | value                                                         |
        | title                     | Run                                                           |
        | _cells                    |                                                               |
        | _cells.0.kind             | code                                                          |
        | _cells.0._source          | 0                                                             |
        | _cells.0.source           | print(1)                                                      |
        | _cells.0.outputs          | [{"output_type": "stream", "name": "stdout", "text": "PREVIEW-RUN"}] |
        | _cells.0.execution_count  | 3                                                             |
      Then the response status is 200
      And the response contains "PREVIEW-RUN"
      And the response does not contain "OLD-OUTPUT"
      And the file "content/blog/run/index.ipynb" is unchanged

    Scenario Outline: Outputs that cannot be read are refused and nothing is written: <why>
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/run" with:
        | name                      | value        |
        | title                     | Run          |
        | _cells                    |              |
        | _cells.0.kind             | code         |
        | _cells.0._source          | 0            |
        | _cells.0.source           | print(1)     |
        | _cells.0.outputs          | <outputs>    |
        | _cells.0.execution_count  | <count>      |
      Then the response status is 422
      And the response contains "motabhai::admin::invalid_outputs"
      And the file "content/blog/run/index.ipynb" is unchanged

      Examples:
        | why                  | outputs                                | count |
        | not JSON             | not json                               | 1     |
        | not a list           | {"output_type": "stream"}              | 1     |
        | an unknown type      | [{"output_type": "bogus"}]             | 1     |
        | a count that is no number | []                                | one   |

    Scenario Outline: Outputs too large to read are refused before they are read: <what>
      When the server is started in the site
      And I post to "<path>" with <size> MB of <kind> in cell 0 and:
        | name             | value           |
        | _action          | cell-add:0:code |
        | title            | Run             |
        | _cells           |                 |
        | _cells.0.kind    | code            |
        | _cells.0._source | 0               |
        | _cells.0.source  | print(1)        |
      Then the response status is 422
      And the response contains "motabhai::admin::invalid_outputs"
      And the response came within 10 seconds
      And the file "content/blog/run/index.ipynb" is unchanged

      Examples:
        | what                                 | path                     | size | kind          |
        | text over 20 MB, on a cell action    | /admin/edit?key=/blog/run    | 21   | outputs       |
        | too many values, on a cell action    | /admin/edit?key=/blog/run    | 15   | empty outputs |
        | text over 20 MB, on the preview      | /admin/preview?key=/blog/run | 21   | outputs       |
        | too many values, on the preview      | /admin/preview?key=/blog/run | 15   | empty outputs |

    Scenario: Outputs posted for a Markdown cell are refused
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/run" with:
        | name                      | value                                                         |
        | title                     | Run                                                           |
        | _cells                    |                                                               |
        | _cells.0.kind             | markdown                                                      |
        | _cells.0._source          | 2                                                             |
        | _cells.0.source           | Notes                                                         |
        | _cells.0.outputs          | [{"output_type": "stream", "name": "stdout", "text": "x"}]    |
      Then the response status is 422
      And the response contains "motabhai::admin::invalid_outputs"
      And the file "content/blog/run/index.ipynb" is unchanged

    Scenario: Posted outputs do not get past a changed notebook
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/run" with:
        | name                      | value                                                         |
        | title                     | Run                                                           |
        | _cells                    |                                                               |
        | _cells.rev                | 0000000000000000                                              |
        | _cells.0.kind             | code                                                          |
        | _cells.0._source          | 0                                                             |
        | _cells.0.source           | print(1)                                                      |
        | _cells.0.outputs          | [{"output_type": "stream", "name": "stdout", "text": "LATE"}] |
        | _cells.0.execution_count  | 3                                                             |
      Then the response status is 422
      And the response contains "motabhai::admin::notebook_changed"
      And the file "content/blog/run/index.ipynb" is unchanged
