+++
title = "Notebook posts"
section = "guide"
order = 75
summary = "A page can be a Jupyter notebook. The build publishes its cells and the outputs stored in it as HTML, and runs no code."
+++

A notebook post is a page whose content is a Jupyter notebook
(`index.ipynb`) instead of Markdown (`index.md`). The build publishes the
notebook as it was saved: Markdown cells as text, code cells as highlighted
code, and the outputs stored in the file as HTML and images. It never runs
code, so what readers see is what the notebook held when you saved it.

## Turning it on

A model opts in by listing `"notebook"` in its `formats`, and needs a
`markdown` field with `body = true`, which receives the cells:

```toml
# models/blog-post.toml
[model]
formats = ["markdown", "notebook"]

[fields.title]
type = "string"

[fields.body]
type = "markdown"
body = true
```

Pages of that model may then be either format. The rules for the model's
side are in [Models and field types](/models), and the file's side (where
`metadata.motabhai` holds the page's fields, and what is an error) is in
[Content files](/content). A notebook post renders through the same
template as a Markdown one: `{{ this.body }}` prints the cells, and
`this.format` is `"notebook"` or `"markdown"` for templates that need to
tell them apart.

## What is published

Each published cell is one `<div>`:

| Cell | Published as |
|---|---|
| Markdown | `<div class="nb-cell nb-markdown">`, the cell rendered as in a Markdown field: the same extensions, highlighting and link resolution. |
| Code | `<div class="nb-cell nb-code">` holding `<div class="nb-input">` with the code highlighted in the notebook's language, then one `<div class="nb-output">` for each output. |
| Raw | Nothing. |

Execution counts (`In [3]`) are not shown, and a code cell with no code and
no outputs is left out.

### Outputs

Stream output (what the code printed) is a `<pre>`; adjacent chunks of the
same stream are joined. Standard error gets `nb-output nb-stderr`. An
exception's traceback gets `nb-output nb-error`; its terminal colour codes
are removed, as they are from all text outputs.

A result or a display (a plot, a data frame) can carry the same thing in
several forms. The first of these the output has is published, in this
order:

1. `text/html`, sanitised (see below), such as a pandas
   `<table class="dataframe">`.
2. `image/png`, as a file.
3. `image/jpeg`, as a file.
4. `image/svg+xml`, sanitised, inline in the page.
5. `text/markdown`, rendered and then sanitised.
6. `text/plain`, as a `<pre>`.

An output with none of these publishes nothing.

Images come before SVG on purpose: a plot that Jupyter stored both ways
(matplotlib's `%config InlineBackend.figure_formats = ['png', 'svg']`)
publishes the PNG, which shows the figure exactly as drawn. A plot stored
only as SVG is published inline; see "What is sanitised" for what it keeps.

### Images are files

A PNG or JPEG output is not embedded in the page. It is written beside the
page as `nb-<hash>.png` (or `.jpg`), where the hash is the start of the
BLAKE3 hash of the image's bytes, and the page shows it with
`<img src="…/nb-<hash>.png" alt="">`. The name depends only on the image, so an
unchanged image keeps its name from build to build. Images
attached to a Markdown cell (`![plot](attachment:plot.png)`) are published
the same way. An output's `width`, `height` and `alt` metadata are kept.

## Cell tags

Tag a cell in Jupyter (View, Cell Toolbar, Tags in classic Jupyter; the
property inspector in JupyterLab) to control what is published:

| Tag | Effect |
|---|---|
| `hide-cell` | The whole cell is left out. |
| `hide-input` | The code is left out; the outputs stay. |
| `hide-output` | The outputs are left out; the code stays. |

## What is sanitised

The HTML and SVG in an output were made by whatever code ran in the
notebook, perhaps a library you did not write or a notebook someone else
sent you, so the build keeps only what is on an allow-list and drops the
rest. The list keeps what static outputs need: tables, text formatting,
lists, links, images and the SVG shapes and text elements. Everything else
is removed, including:

- `<script>`, `<iframe>`, `<object>`, `<embed>` and `<form>`, so an output
  cannot run code, load a frame or submit anything. Elements that are
  dropped but could hold text, such as a form's labels, keep their text.
- `<style>` elements, and `style` attributes on HTML elements, because CSS
  can cover the page or load files from elsewhere. Style notebook outputs
  from your own stylesheet instead (see below). An SVG element keeps a
  `style` that sets only how it is painted (`fill`, `stroke` and the other
  `stroke-*` properties, `opacity`, `font` and the `font-*` properties,
  `text-anchor`, `dominant-baseline`, `visibility`, `fill-rule`,
  `clip-rule`) with plain values: colours, numbers, names. Anything else in
  it, such as `url(...)`, is dropped declaration by declaration.
- A `<title>` outside an SVG (an output that is a whole HTML document has
  one), with its text. Inside an SVG it stays as the drawing's name.
- Event handlers such as `onclick`, `javascript:` links, and `srcset`.
- `id` and `name` attributes, which can overwrite names the page's own
  scripts use. SVG elements that need an `id` to point at (`<use>`,
  gradients, clip paths) go with them, so an SVG whose text is drawn as
  shared glyphs (matplotlib's default) loses its text; store the plot as
  PNG too, or set `svg.fonttype` to `none`.
- `target` on links; links open in the same tab and get
  `rel="noopener noreferrer"`.

Images in an output's HTML may have a `data:` address only for PNG and JPEG.

Markdown cells are not sanitised. They are your own writing, like a
Markdown field, which is not sanitised either. Only outputs, which come
from running code, are.

## Styling

The built-in themes already style these classes. A site with its own theme
can use them as hooks:

| Class | Element |
|---|---|
| `nb-cell` | Every published cell. |
| `nb-markdown` | A Markdown cell. |
| `nb-code` | A code cell, holding the input and its outputs. |
| `nb-input` | The highlighted code of a code cell. |
| `nb-output` | One output. |
| `nb-stderr`, `nb-error` | An output that is standard error, or a traceback, besides `nb-output`. |

```css
.nb-cell { margin: 1.5rem 0; }

.nb-output {
  padding-left: 1rem;
  overflow-x: auto;                 /* wide tables and text scroll */
  border-left: 3px solid #bbb;
}
.nb-error { border-left-color: #d1242f; }

.nb-output img,
.nb-output svg { max-width: 100%; height: auto; }

table.dataframe { border-collapse: collapse; }
table.dataframe th,
table.dataframe td { padding: 0.25rem 0.6rem; text-align: right; }
```

Highlighted code carries its own light and dark colours, chosen by
`color-scheme` as for [code in Markdown](/templates).

## Out of date and not-run cells

A build publishes what the file stores. A code cell that has code but no
stored outputs was never run, and a cell can be marked out of date
(`metadata.motabhai.stale_at` and `stale_outputs` on the cell, which a
tool that edits notebooks sets when it changes a cell's code; running the
cell in Jupyter clears it). The page shows the outputs such a cell has, which may be none or
may no longer match its code. The build says so, once for each notebook:

```text
warning: content/blog/analysis/index.ipynb: 2 cells have outputs that are out of date or were never made; the build publishes what the notebook stores and runs no code
```

Run the notebook and save it to clear the warning. `motabhai build` never
executes code.

## Editing in the admin

The admin edits a notebook post as a list of cells, and writes the same
`index.ipynb` that Jupyter reads.

![The edit page of a notebook post: a Markdown cell, a code cell with a table under it and a code cell with a plot marked "Out of date"](notebook-editor.png)

### Creating one

Choose New and a parent, as for any page. When the model allows both
formats, the form has a Format choice of Markdown and Notebook, with the
first format in the model's `formats` chosen; a model with one format has no
choice. A blank notebook has one empty Markdown cell, and its kernel is the
`kernel` set under `[notebook]` in `motabhai.toml` (`python3` unless you
change it, see [Configuration](/configuration)). The form's fields are
written to `metadata.motabhai`.

To start from work you already have, choose Notebook and pick an `.ipynb`
file. The new post is that notebook, with its cells, outputs and metadata
kept, and the form's fields go into `metadata.motabhai` (replacing the ones
already there with the same names). A file that is not a valid version 4
notebook is refused, and nothing is written.

### The cell editor

The edit page has the title and Properties of a Markdown post, with the
notebook's cells in place of the body. Properties are saved to
`metadata.motabhai`. The page is marked as a notebook.

- A **Markdown** cell is the [live-preview editor](/admin) of a Markdown
  field, with its toolbar, typing shortcuts and slash menu.
- A **code** cell is a code editor with colours for the notebook's language,
  and no toolbar or slash menu. Tab indents; press Escape and then Tab to
  leave the editor.
- A **raw** cell is plain text.

Each cell has buttons to add a Markdown or a code cell below it, move it up
or down, delete it, and switch it between code and Markdown. With the
cursor in a cell, Ctrl+Shift+Up or Down (Cmd on a Mac) moves it. Typing
`/code cell` in a Markdown cell and pressing Enter adds a code cell below
with the cursor in it. None of these reload the page or touch the other
cells' unsaved text, and **nothing is written until you Save** (Ctrl/Cmd+S).
A save that the model refuses writes nothing, and shows each problem at its
field.

Switching a code cell to Markdown keeps its text, and drops its outputs
when you save. It asks you to confirm first, since the outputs cannot be
brought back. Switching Markdown to code asks nothing.

### Outputs, out of date and not run

Under each code cell the page shows the outputs stored in the notebook,
rendered and sanitised exactly as the build publishes them (see
"What is sanitised" above), so a script in an output does not
run in the admin. They are read-only: you edit code, not results.

Changing a code cell's code does not remove its outputs. They are marked
**Out of date** at once, as you type, and typing the original code back
removes the mark. When you save, the mark is stored in the notebook on that
cell, as `metadata.motabhai.stale_at` (the cell's execution count) and
`metadata.motabhai.stale_outputs` (a fingerprint of its outputs), so it is
there when the page is opened again, and the build warns about it (see "Out
of date and not-run cells" above). Running the cell in any Jupyter tool
gives it a new execution count or new outputs and clears the mark, even
after "Restart & Run All", which can give the same count again. Only a run
that prints exactly what it printed before leaves the mark, since motabhai
cannot tell that run from none. The next save that changes something else
removes the record from the file.

If the notebook file changes on disk while its edit page is open (you saved
it in Jupyter, or in another tab), saving the page is refused, writing
nothing: the cells on the page were read from the old file, and saving them
could put your text on the wrong cells. The page says so and keeps what you
typed; copy what you need, then reload the page to edit the notebook as it
is now. A draft kept from before the change is refused the same way after
Restore. A code cell that has code and no
outputs is marked **Not run**.

The admin does not run code. Run cells in Jupyter, and save the notebook
there.

### What saving keeps

Saving changes what you edited: the text of edited cells, the order and set
of cells, and `metadata.motabhai`. Everything else stays as it was: outputs,
execution counts, cell ids, cell and notebook metadata, attachments, and
keys motabhai does not know. A cell you add gets an id of its own when the
notebook's format has ids.

A changed notebook is written in Jupyter's own style (one-space
indentation, each cell's source as a list of lines, characters beyond ASCII
as they are, a final newline), so a version-control diff of a notebook last
saved by Jupyter shows only the cells you edited and `metadata.motabhai`. A
save in which nothing changed does not write the file at all.

### Drafts

The unsaved indicator and [draft recovery](/admin) cover notebook posts: the
draft holds the fields and each cell's kind, text and position, and
Restore puts back added, removed, moved and switched cells. A draft never
holds outputs; after Restore, each cell shows the outputs the file has.

### Alongside Jupyter

You can edit a notebook in the admin and in Jupyter, in turn. Save in one
before you go to the other: there is no check that the file is unchanged
since the form was opened, so if the notebook is edited in both at once, the
last save wins, as it does for Markdown posts.

## Feeds

A notebook post's body in a feed is the same HTML as on the page, with the
links and image addresses made absolute. The image files are written beside
the page, so a feed's images point at the page's own directory.
