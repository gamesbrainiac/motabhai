# notebook-content Specification

## Purpose

Lets a record's content be a Jupyter notebook file instead of a Markdown file, for the models that allow it, and defines how such a file is recognised, read and validated.

## Requirements

### Requirement: A model opts in to the notebook format
A model SHALL accept `formats` under `[model]`: a non-empty list drawn from `"markdown"` and `"notebook"`, defaulting to `["markdown"]`. Any other value, an empty list or a repeated entry SHALL be a model error reported at its location. A model listing `"notebook"` SHALL have a `markdown` field marked `body = true` and SHALL NOT declare `flow` fields; either mistake is a model error.

#### Scenario: The default is Markdown only
- **GIVEN** a model file without `formats`
- **WHEN** the project is loaded
- **THEN** the model allows only the Markdown format

#### Scenario: A model allows both formats
- **GIVEN** a model with `formats = ["markdown", "notebook"]` and a Markdown body field
- **WHEN** the project is loaded
- **THEN** the model allows both formats and no problem is reported

#### Scenario Outline: A bad formats value is reported
- **GIVEN** a model with `formats = <value>`
- **WHEN** the project is loaded
- **THEN** a problem with the code `motabhai::model::invalid_formats` is reported at that line

Examples: `[]`, `["pdf"]`, `"notebook"`, `["notebook", "notebook"]`.

#### Scenario: A notebook model needs a body field
- **GIVEN** a model with `formats = ["notebook"]` and no body field
- **WHEN** the project is loaded
- **THEN** a problem with the code `motabhai::model::notebook_needs_body` is reported

#### Scenario: A notebook model cannot have flow fields
- **GIVEN** a model with `formats = ["notebook"]` and a `flow` field
- **WHEN** the project is loaded
- **THEN** a problem with the code `motabhai::model::notebook_with_flow` is reported at the field

### Requirement: A notebook record is an index.ipynb
A record directory SHALL hold its content as either `index.md` or `index.ipynb`. A directory with `index.ipynb` and no `index.md` SHALL be a record in the notebook format. A directory holding both SHALL be a content error. Any other `.ipynb` file in a record directory SHALL be an attachment as before.

#### Scenario: A directory with index.ipynb is a record
- **GIVEN** a model allowing notebooks and the file "content/blog/analysis/index.ipynb" naming that model
- **WHEN** the site is loaded
- **THEN** the site has a record "/blog/analysis" whose format is "notebook"

#### Scenario: Both files is an error
- **GIVEN** a directory holding "index.md" and "index.ipynb"
- **WHEN** the site is loaded
- **THEN** a problem with the code `motabhai::content::two_content_files` is reported naming both files

#### Scenario: Another notebook file is an attachment
- **GIVEN** a Markdown record whose directory also holds "data.ipynb"
- **WHEN** the site is loaded
- **THEN** the record has the attachment "data.ipynb"

### Requirement: Only allowing models may have notebook records
A notebook record whose model does not list `"notebook"` in `formats` SHALL be a content error naming the file and the model, and a Markdown record whose model does not list `"markdown"` SHALL likewise be an error. The record SHALL NOT be built.

#### Scenario: A notebook under a Markdown-only model is refused
- **GIVEN** a model "page" without `formats` and "content/about/index.ipynb" with the model "page"
- **WHEN** the site is loaded
- **THEN** a problem with the code `motabhai::content::format_not_allowed` is reported at "content/about/index.ipynb" and names the model "page"

#### Scenario: A Markdown record under a notebook-only model is refused
- **GIVEN** a model with `formats = ["notebook"]` and an `index.md` record of it
- **WHEN** the site is loaded
- **THEN** a problem with the code `motabhai::content::format_not_allowed` is reported at that file

### Requirement: Fields live in the notebook's metadata
A notebook record's fields and system fields SHALL be read from the object at `metadata.motabhai` of the notebook, keyed by field name, with the same names, defaults, required rules and validation as front matter. `strings` and `checkboxes` fields are arrays of strings; dates and datetimes are strings. A missing `metadata.motabhai` SHALL mean no fields are set. A value of the wrong JSON type SHALL be a content error naming the field.

#### Scenario: Fields are read from metadata
- **GIVEN** a notebook whose `metadata.motabhai` is `{"title": "Analysis", "date": "2026-11-30", "tags": ["data", "python"]}`
- **WHEN** the site is loaded
- **THEN** the record's title is "Analysis", its date is 30 November 2026 and its tags are "data" and "python"

#### Scenario: The model comes from metadata
- **GIVEN** a notebook whose `metadata.motabhai` has `"_model": "blog-post"`
- **WHEN** the site is loaded
- **THEN** the record's model is "blog-post"

#### Scenario: A missing required field is reported
- **GIVEN** a model with a required title and a notebook without `metadata.motabhai`
- **WHEN** the site is loaded
- **THEN** the usual required-field problem is reported at the notebook file

#### Scenario: A wrongly typed value is reported
- **GIVEN** a notebook whose `metadata.motabhai` has `"title": 3`
- **WHEN** the site is loaded
- **THEN** a problem naming the field "title" is reported at the notebook file

### Requirement: The notebook's cells are the body
The body field of a notebook record SHALL be its cells; `metadata.motabhai` SHALL NOT be allowed to set the body field, and doing so is a content error. A notebook with no cells SHALL be a record with an empty body.

#### Scenario: Setting the body in metadata is an error
- **GIVEN** a notebook whose `metadata.motabhai` has a value for the model's body field
- **WHEN** the site is loaded
- **THEN** a problem with the code `motabhai::content::notebook_body_in_metadata` is reported

#### Scenario: A notebook without cells is an empty post
- **GIVEN** a valid notebook with `"cells": []`
- **WHEN** the site is built
- **THEN** its page is built with an empty body

### Requirement: Only valid version 4 notebooks are read
A notebook file SHALL be JSON with `nbformat` equal to 4 and a `cells` array whose entries each have a `cell_type` of `markdown`, `code` or `raw` and a `source`. A file that is not JSON, has another `nbformat`, or breaks that shape SHALL be a content error with the file, and for a JSON syntax error the line and column. A cell's `source` SHALL be accepted as a string or a list of strings.

#### Scenario: Broken JSON is reported with its position
- **GIVEN** an "index.ipynb" with a missing closing brace
- **WHEN** the site is loaded
- **THEN** a problem with the code `motabhai::content::invalid_notebook` is reported with a line and column

#### Scenario: An old notebook version is refused
- **GIVEN** an "index.ipynb" with `"nbformat": 3`
- **WHEN** the site is loaded
- **THEN** a problem with the code `motabhai::content::unsupported_notebook_version` is reported, saying version 4 is needed

#### Scenario: Both source forms are read
- **GIVEN** a notebook with one cell whose source is `"a\nb"` and one whose source is `["a\n", "b"]`
- **WHEN** the site is loaded
- **THEN** both cells have the text "a\nb"

### Requirement: Translations of a notebook post are notebooks
On a site with several languages, a translation of a notebook record SHALL be `index.<lang>.ipynb` beside it, and a translation of a Markdown record SHALL be `index.<lang>.md` as before. A translation in the other format from its primary file SHALL be a content error. Fields a translation's metadata leaves out SHALL fall back to the primary language's as they do for Markdown; the translation's cells are its own body.

#### Scenario: A translated notebook
- **GIVEN** "index.ipynb" with the title "Analysis" and "index.de.ipynb" with the title "Analyse" and its own cells
- **WHEN** the site is built
- **THEN** the German page shows "Analyse" and the German cells

#### Scenario: A translation in the other format is refused
- **GIVEN** "index.ipynb" and "index.de.md" in one directory
- **WHEN** the site is loaded
- **THEN** a problem with the code `motabhai::content::translation_format_mismatch` is reported at "index.de.md"

### Requirement: Notebook records behave as records everywhere else
A notebook record SHALL take part in the record tree, URLs, slugs, queries, pagination, tag pages, feeds, the sitemap, hidden inheritance and attachments exactly as a Markdown record with the same fields would.

#### Scenario: A notebook post is listed with Markdown posts
- **GIVEN** a blog with one Markdown post and one notebook post, each with a date
- **WHEN** the blog's children are queried by date
- **THEN** both posts are returned in date order

#### Scenario: A hidden notebook post is not built
- **GIVEN** a notebook whose `metadata.motabhai` has `"_hidden": true`
- **WHEN** the site is built
- **THEN** no page is written for it
