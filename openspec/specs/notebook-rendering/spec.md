# notebook-rendering Specification

## Purpose

Defines how a notebook post is published on the built site: what each kind of cell and output becomes in the page, what is left out, and what is made safe.

## Requirements

### Requirement: A notebook post renders through its model's template
A notebook record SHALL be rendered with the same template lookup as a Markdown record of its model. In templates, the body field of a notebook record SHALL be the HTML of its rendered cells, usable wherever a rendered Markdown body is (including feeds), and `this.format` SHALL be `"notebook"` for notebook records and `"markdown"` for Markdown records.

#### Scenario: The same template serves both formats
- **GIVEN** a template that prints `{{ this.title }}` and `{{ this.body }}`, a Markdown post and a notebook post
- **WHEN** the site is built
- **THEN** each page has its title and its content rendered as HTML

#### Scenario: Templates can tell the formats apart
- **GIVEN** a template printing `{{ this.format }}`
- **WHEN** the site is built
- **THEN** the notebook post's page shows "notebook" and the Markdown post's shows "markdown"

### Requirement: Markdown cells render as Markdown
A Markdown cell SHALL be rendered with the same Markdown rendering as a Markdown field: the same extensions, code highlighting and link resolution relative to the record. Images attached to a cell (`attachment:` addresses) SHALL be published as files beside the page and shown.

#### Scenario: A Markdown cell is rendered
- **GIVEN** a notebook with the Markdown cell "## Method\n\nSome *text*."
- **WHEN** the site is built
- **THEN** the page contains `<h2` with "Method" and `<em>text</em>`

#### Scenario: A link to another record resolves
- **GIVEN** a Markdown cell linking to another record's content file as Markdown fields may
- **WHEN** the site is built
- **THEN** the link points at that record's URL

#### Scenario: A cell attachment is published
- **GIVEN** a Markdown cell with `![plot](attachment:plot.png)` and that PNG in the cell's attachments
- **WHEN** the site is built
- **THEN** the page shows an image whose file exists in the page's output directory

### Requirement: Code cells render as highlighted code
A code cell SHALL be rendered as a code block highlighted in the notebook's language (`metadata.language_info.name`, else `metadata.kernelspec.language`, else none), followed by its outputs. Each cell SHALL be wrapped in an element whose classes tell Markdown cells, code inputs and outputs apart, so a site's stylesheet can style them. Execution counts SHALL NOT be shown. A code cell with empty source and no outputs SHALL render nothing.

#### Scenario: Python code is highlighted
- **GIVEN** a Python notebook with the code cell "import math"
- **WHEN** the site is built
- **THEN** the page contains the code in a block highlighted as Python inside an element with the class "nb-input"

#### Scenario: An empty code cell leaves nothing
- **GIVEN** a notebook whose last cell is an empty code cell
- **WHEN** the site is built
- **THEN** the page has no element for that cell

### Requirement: Text outputs and errors are published as text
A stream output (stdout or stderr) SHALL be rendered as preformatted text, with adjacent streams of the same name joined. An `error` output SHALL be rendered as its traceback in preformatted text. Terminal colour codes SHALL be removed. Text SHALL be escaped so it cannot become markup. stderr and error outputs SHALL carry a class of their own.

#### Scenario: Printed text is shown
- **GIVEN** a code cell with the stream output "hello\n"
- **WHEN** the site is built
- **THEN** the page contains "hello" in a preformatted block inside an element with the class "nb-output"

#### Scenario: A traceback is shown without colour codes
- **GIVEN** a code cell with an error output whose traceback contains ANSI colour sequences
- **WHEN** the site is built
- **THEN** the page contains the traceback's text and no escape characters

#### Scenario: Output text cannot inject markup
- **GIVEN** a stream output "<script>alert(1)</script>"
- **WHEN** the site is built
- **THEN** the page contains that text escaped and no script element from it

### Requirement: Rich outputs publish their best safe form
For a `display_data` or `execute_result` output, the first available of these SHALL be published and the rest ignored: `text/html`, `image/png`, `image/jpeg`, `image/svg+xml`, `text/markdown`, `text/plain`. A plot stored both as an image and as SVG therefore publishes the image. An output with none of them SHALL publish nothing. Interactive outputs therefore fall back to whichever static form the notebook stored.

#### Scenario: A table uses its HTML form
- **GIVEN** an output with both `text/html` (a table) and `text/plain`
- **WHEN** the site is built
- **THEN** the page contains the table and not the plain text form

#### Scenario: A plot with a script form falls back to its image
- **GIVEN** an output with `application/vnd.plotly.v1+json` and `image/png`
- **WHEN** the site is built
- **THEN** the page shows the PNG image

#### Scenario: A plot stored as both PNG and SVG publishes the PNG
- **GIVEN** an output with `image/svg+xml`, `image/png` and `text/plain`
- **WHEN** the site is built
- **THEN** the page shows the PNG image and not the SVG

#### Scenario: An output with only an unknown form is dropped
- **GIVEN** an output with only `application/vnd.jupyter.widget-view+json`
- **WHEN** the site is built
- **THEN** the page has nothing for that output and the build succeeds

### Requirement: Output images are files beside the page
PNG and JPEG outputs SHALL be written as files in the page's output directory, named from their content so the same image is written once and an unchanged image keeps its name between builds, and referenced by `<img>` with the output's alt text when the notebook gives one. They SHALL NOT be embedded as data addresses. Files no longer referenced SHALL be pruned as other build outputs are.

#### Scenario: A plot becomes an image file
- **GIVEN** a code cell with an `image/png` output
- **WHEN** the site is built
- **THEN** the page's directory holds one PNG file and the page's `<img>` points at it

#### Scenario: Rebuilding keeps the name
- **WHEN** the site is built twice without changes
- **THEN** the image file has the same name and the second build rewrites nothing for that page

#### Scenario: A removed output's image is pruned
- **WHEN** the output is removed from the notebook and the site is rebuilt
- **THEN** the image file is gone from the output directory

### Requirement: HTML and SVG outputs are sanitised
HTML and SVG outputs SHALL be published with scripts, event handler attributes, `javascript:` addresses, `<style>` elements, `style` attributes of HTML elements, forms, frames, embeds and objects removed, keeping tables, text formatting, links, images, `class` attributes and the SVG drawing elements, whose `style` keeps only fill, stroke, opacity and font properties with plain values. Sanitising SHALL apply to outputs only, never to Markdown cells, which are the author's own writing.

#### Scenario: A script in an output is removed
- **GIVEN** an HTML output `<table><tr><td>1</td></tr></table><script>alert(1)</script>`
- **WHEN** the site is built
- **THEN** the page contains the table and no "alert(1)"

#### Scenario Outline: Dangerous markup is removed
- **GIVEN** an HTML output containing `<markup>`
- **WHEN** the site is built
- **THEN** the page does not contain "<gone>"

Examples: `<img src=x onerror=alert(1)>` loses "onerror"; `<a href="javascript:alert(1)">x</a>` loses "javascript:"; `<iframe src="https://example.com">` loses "iframe"; an SVG with `<script>` loses "script".

#### Scenario: An SVG keeps its fills given by style
- **GIVEN** an SVG output whose shapes are coloured by `style="fill: #ffffff"` and `style="stroke: #1f77b4"`
- **WHEN** the site is built
- **THEN** the page's SVG keeps those fills and strokes

#### Scenario: A DataFrame keeps its classes
- **GIVEN** an HTML output `<table class="dataframe">`
- **WHEN** the site is built
- **THEN** the page contains `class="dataframe"`

### Requirement: Cell tags control what is published
A cell tagged `hide-cell` (in `metadata.tags`) SHALL be left out entirely; `hide-input` SHALL publish a code cell's outputs without its code; `hide-output` SHALL publish its code without outputs. Raw cells SHALL always be left out. Tags SHALL NOT change what the admin shows.

#### Scenario Outline: A tag hides part of a cell
- **GIVEN** a code cell with the source "x = 1", the output "1" and the tag "<tag>"
- **WHEN** the site is built
- **THEN** the page <shows>

Examples: `hide-input` shows the output and not the code; `hide-output` shows the code and not the output; `hide-cell` shows neither.

#### Scenario: A raw cell is not published
- **GIVEN** a notebook with a raw cell "RAW TEXT"
- **WHEN** the site is built
- **THEN** the page does not contain "RAW TEXT"

### Requirement: The build never runs code and reports unfinished outputs
A build without `--execute` SHALL NOT start any kernel or interpreter for a notebook. It SHALL print one warning per notebook post that has a code cell with no stored output where its source is not empty, or an output marked out of date, naming the post and counting such cells, and SHALL still succeed.

#### Scenario: A build runs nothing
- **GIVEN** a notebook whose code cell would create a file if run
- **WHEN** the site is built
- **THEN** that file does not exist

#### Scenario: Out-of-date outputs are warned about
- **GIVEN** a notebook post with one code cell whose output is marked out of date
- **WHEN** the site is built
- **THEN** the build succeeds and prints a warning naming the post and "1 cell"

### Requirement: Notebook posts rebuild incrementally
A notebook post's page SHALL be rebuilt when its notebook file, its template, or anything a Markdown cell links to changes, and SHALL NOT be rebuilt otherwise.

#### Scenario: An untouched notebook is not rebuilt
- **WHEN** the site is built twice and only a different post changed in between
- **THEN** the second build does not rewrite the notebook post's page

#### Scenario: Editing a cell rebuilds the page
- **WHEN** a cell's source is changed and the site is rebuilt
- **THEN** the notebook post's page is rewritten with the new text
