# New steps (defined in crates/motabhai/tests/bdd/steps/notebook_render.rs):
#
#   Given|When the notebook "<path>":                      (doc string: JSON array of cells)
#   Then the built directory "<path>" holds <n> file(s) named "<pattern>"
#   Then the built file "<path>" shows an image whose file exists
#   Then the built file "<path>" does not contain "<text>"
#   Then the built file "<path>" contains no escape characters
#   Given|When the names of the files in the built directory "<path>" are remembered
#   Then the built directory "<path>" has the same file names
#
# Steps reused from steps/notebooks.rs, steps/build.rs and steps/cli.rs.
Feature: Notebook rendering
  A notebook post is published as HTML: Markdown cells as Markdown, code
  cells as highlighted code with their stored outputs, and nothing that
  could run script. Building never runs code.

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
      <h1>{{ this.title }}</h1><p class="format">{{ this.format }}</p><main>{{ this.body }}</main>
      """
    And the empty file "content/index.md"
    And the file "content/blog/index.md":
      """
      +++
      _model = "blog"
      +++
      """

  # spec: notebook-rendering/A notebook post renders through its model's template
  Rule: A notebook post renders through its model's template

    Scenario: The same template serves both formats
      Given the notebook "content/blog/nb/index.ipynb" with the cells:
        | kind     | source           |
        | markdown | Notebook *words* |
      And the notebook "content/blog/nb/index.ipynb" with the metadata:
        """
        {"title": "Notebook post"}
        """
      And the file "content/blog/md/index.md":
        """
        +++
        title = "Markdown post"
        +++

        Markdown *words*
        """
      When the site is built
      Then building succeeds
      And the built file "blog/nb/index.html" contains "<h1>Notebook post</h1>"
      And the built file "blog/nb/index.html" contains "<em>words</em>"
      And the built file "blog/md/index.html" contains "<h1>Markdown post</h1>"
      And the built file "blog/md/index.html" contains "<em>words</em>"

    Scenario: Templates can tell the formats apart
      Given the notebook "content/blog/nb/index.ipynb" with the cells:
        | kind     | source |
        | markdown | Hello  |
      And the file "content/blog/md/index.md":
        """
        +++
        title = "Markdown post"
        +++
        """
      When the site is built
      Then the built file "blog/nb/index.html" contains '<p class="format">notebook</p>'
      And the built file "blog/md/index.html" contains '<p class="format">markdown</p>'

    Scenario: A feed shows a notebook post's cells with absolute addresses
      Given the file "motabhai.toml":
        """
        [project]
        name = "Site"
        url = "https://example.com/"
        """
      And the file "models/blog.toml":
        """
        [children]
        model = "blog-post"

        [feed]
        item_date = "date"
        """
      And the file "models/blog-post.toml":
        """
        [model]
        formats = ["markdown", "notebook"]

        [fields.title]
        type = "string"

        [fields.date]
        type = "date"

        [fields.body]
        type = "markdown"
        body = true
        """
      And the notebook "content/blog/nb/index.ipynb":
        """
        [{"cell_type": "markdown", "source": "See [the other](../other/)"},
         {"cell_type": "code", "source": "plot()", "execution_count": 1,
          "outputs": [{"output_type": "display_data",
            "metadata": {"image/png": {"alt": "A dot"}},
            "data": {"image/png": "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg=="}}]}]
        """
      And the notebook "content/blog/nb/index.ipynb" with the metadata:
        """
        {"title": "Notebook post", "date": "2026-01-01"}
        """
      When the site is built
      Then building succeeds
      And the built file "blog/feed.xml" contains "nb-cell nb-markdown"
      And the built file "blog/feed.xml" contains "href=&quot;https://example.com/blog/other/&quot;"
      And the built file "blog/feed.xml" contains "src=&quot;https://example.com/blog/nb/nb-"
      And the built file "blog/feed.xml" contains "alt=&quot;A dot&quot;"

  # spec: notebook-rendering/Markdown cells render as Markdown
  Rule: Markdown cells render as Markdown

    Scenario: A Markdown cell is rendered
      Given the notebook "content/blog/post/index.ipynb" with the cells:
        | kind     | source                   |
        | markdown | ## Method\n\nSome *text*. |
      When the site is built
      Then building succeeds
      And the built file "blog/post/index.html" contains "<h2"
      And the built file "blog/post/index.html" contains "Method"
      And the built file "blog/post/index.html" contains "<em>text</em>"

    Scenario: A link to another record resolves
      Given the file "content/blog/other/index.md":
        """
        +++
        title = "Other"
        +++
        """
      And the notebook "content/blog/post/index.ipynb" with the cells:
        | kind     | source                  |
        | markdown | See [the other](../other/) |
      When the site is built
      Then the built file "blog/post/index.html" contains 'href="/blog/other/"'

    Scenario: A cell attachment is published
      Given the fixture notebook "attachments.ipynb" as "content/blog/post/index.ipynb"
      When the site is built
      Then building succeeds
      And the built file "blog/post/index.html" shows an image whose file exists
      And the built directory "blog/post" holds 1 file named "nb-*.png"

  # spec: notebook-rendering/Code cells render as highlighted code
  Rule: Code cells render as highlighted code

    Scenario: Python code is highlighted
      Given the notebook "content/blog/post/index.ipynb" with the cells:
        | kind | source      |
        | code | import math |
      When the site is built
      Then building succeeds
      And the built file "blog/post/index.html" contains '<div class="nb-cell nb-code"><div class="nb-input">'
      And the built file "blog/post/index.html" contains "<pre style="
      And the built file "blog/post/index.html" contains "math"

    Scenario: An empty code cell leaves nothing
      Given the notebook "content/blog/post/index.ipynb" with the cells:
        | kind     | source |
        | markdown | Intro  |
        | code     |        |
      When the site is built
      Then building succeeds
      And the built file "blog/post/index.html" contains "nb-markdown"
      And the built file "blog/post/index.html" does not contain "nb-code"

  # spec: notebook-rendering/Text outputs and errors are published as text
  Rule: Text outputs and errors are published as text

    Scenario: Printed text is shown
      Given the notebook "content/blog/post/index.ipynb" with the cells:
        | kind | source       | output |
        | code | print('hi')  | hello\n |
      When the site is built
      Then the built file "blog/post/index.html" contains '<div class="nb-output"><pre>hello'

    Scenario: A traceback is shown without colour codes
      Given the fixture notebook "basic.ipynb" as "content/blog/post/index.ipynb"
      When the site is built
      Then building succeeds
      And the built file "blog/post/index.html" contains "ZeroDivisionError"
      And the built file "blog/post/index.html" contains "division by zero"
      And the built file "blog/post/index.html" contains "nb-error"
      And the built file "blog/post/index.html" contains no escape characters

    Scenario: Output text cannot inject markup
      Given the notebook "content/blog/post/index.ipynb" with the cells:
        | kind | source      | output                    |
        | code | print('x')  | <script>alert(1)</script> |
      When the site is built
      Then the built file "blog/post/index.html" contains "&lt;script&gt;alert(1)&lt;/script&gt;"
      And the built file "blog/post/index.html" does not contain "<script"

    Scenario: Standard error has its own class
      Given the notebook "content/blog/post/index.ipynb":
        """
        [{"cell_type": "code", "source": "import sys", "execution_count": 1,
          "outputs": [{"output_type": "stream", "name": "stderr", "text": "careful\n"}]}]
        """
      When the site is built
      Then the built file "blog/post/index.html" contains "nb-stderr"
      And the built file "blog/post/index.html" contains "careful"

  # spec: notebook-rendering/Rich outputs publish their best safe form
  Rule: Rich outputs publish their best safe form

    Scenario: A table uses its HTML form
      Given the fixture notebook "basic.ipynb" as "content/blog/post/index.ipynb"
      When the site is built
      Then building succeeds
      And the built file "blog/post/index.html" contains "<table"
      And the built file "blog/post/index.html" contains 'class="dataframe"'
      And the built file "blog/post/index.html" does not contain "0  1  x"

    Scenario: A plot with a script form falls back to its image
      Given the notebook "content/blog/post/index.ipynb":
        """
        [{"cell_type": "code", "source": "fig.show()", "execution_count": 1,
          "outputs": [{"output_type": "display_data", "metadata": {},
            "data": {
              "application/vnd.plotly.v1+json": {"data": []},
              "image/png": "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg=="
            }}]}]
        """
      When the site is built
      Then building succeeds
      And the built file "blog/post/index.html" shows an image whose file exists
      And the built file "blog/post/index.html" does not contain "plotly"

    Scenario: A plot stored as both PNG and SVG publishes the PNG
      Given the notebook "content/blog/post/index.ipynb":
        """
        [{"cell_type": "code", "source": "plt.plot(x)", "execution_count": 1,
          "outputs": [{"output_type": "display_data", "metadata": {},
            "data": {
              "image/svg+xml": "<svg viewBox='0 0 10 10'><text>SVG-FORM</text></svg>",
              "image/png": "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==",
              "text/plain": "<Figure size 640x480 with 1 Axes>"
            }}]}]
        """
      When the site is built
      Then building succeeds
      And the built file "blog/post/index.html" shows an image whose file exists
      And the built file "blog/post/index.html" does not contain "SVG-FORM"
      And the built file "blog/post/index.html" does not contain "<svg"

    Scenario: An output with only an unknown form is dropped
      Given the notebook "content/blog/post/index.ipynb":
        """
        [{"cell_type": "code", "source": "widget", "execution_count": 1,
          "outputs": [{"output_type": "display_data", "metadata": {},
            "data": {"application/vnd.jupyter.widget-view+json": {"model_id": "abc"}}}]}]
        """
      When the site is built
      Then building succeeds
      And the built file "blog/post/index.html" contains "nb-input"
      And the built file "blog/post/index.html" does not contain "nb-output"
      And the built file "blog/post/index.html" does not contain "widget-view"

    Scenario: An image output is referred to beside the page with its alt text
      Given the notebook "content/blog/post/index.ipynb":
        """
        [{"cell_type": "code", "source": "Image(data, alt='A dot')", "execution_count": 1,
          "outputs": [{"output_type": "display_data",
            "metadata": {"image/png": {"alt": "A dot"}},
            "data": {"image/png": "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==", "text/plain": "<IPython.core.display.Image object>"}}]}]
        """
      When the site is built
      Then building succeeds
      And the built file "blog/post/index.html" contains '<div class="nb-output"><img src="/blog/post/nb-'
      And the built file "blog/post/index.html" contains '.png" alt="A dot">'
      And the built file "blog/post/index.html" does not contain "IPython.core.display.Image"
      And the built file "blog/post/index.html" does not contain "data:image"

    Scenario: A Markdown output is rendered and sanitised
      Given the notebook "content/blog/post/index.ipynb":
        """
        [{"cell_type": "code", "source": "display(Markdown(text))", "execution_count": 1,
          "outputs": [{"output_type": "display_data", "metadata": {},
            "data": {"text/markdown": "Some **bold** words <img src=x onerror=alert(1)>",
                     "text/plain": "<IPython.core.display.Markdown object>"}}]}]
        """
      When the site is built
      Then building succeeds
      And the built file "blog/post/index.html" contains "<strong>bold</strong>"
      And the built file "blog/post/index.html" does not contain "onerror"
      And the built file "blog/post/index.html" does not contain "IPython.core.display.Markdown"

  # spec: notebook-rendering/Output images are files beside the page
  Rule: Output images are files beside the page

    Scenario: A plot becomes an image file
      Given the fixture notebook "basic.ipynb" as "content/blog/post/index.ipynb"
      When the site is built
      Then building succeeds
      And the built directory "blog/post" holds 1 file named "nb-*.png"
      And the built file "blog/post/index.html" shows an image whose file exists
      And the built file "blog/post/index.html" does not contain "data:image"

    Scenario: Rebuilding keeps the name
      Given the fixture notebook "basic.ipynb" as "content/blog/post/index.ipynb"
      When the site is built
      And the names of the files in the built directory "blog/post" are remembered
      And the site is built again
      Then nothing was rebuilt
      And nothing was removed from the output
      And the built directory "blog/post" holds 1 file named "nb-*.png"
      And the built directory "blog/post" has the same file names
      And the built file "blog/post/index.html" shows an image whose file exists

    Scenario: A deleted image file is written again
      Given the fixture notebook "basic.ipynb" as "content/blog/post/index.ipynb"
      When the site is built
      And the names of the files in the built directory "blog/post" are remembered
      And the files named "nb-*.png" in the built directory "blog/post" are removed
      And the site is built again
      Then these outputs were rebuilt:
        | blog/post/index.html             |
        | blog/post/nb-{hash}{hash}.png    |
      And the built directory "blog/post" has the same file names
      And the built file "blog/post/index.html" shows an image whose file exists

    Scenario: A removed output's image is pruned
      Given the fixture notebook "basic.ipynb" as "content/blog/post/index.ipynb"
      When the site is built
      Then the built directory "blog/post" holds 1 file named "nb-*.png"
      When the notebook "content/blog/post/index.ipynb":
        """
        [{"cell_type": "markdown", "source": "No plot any more"}]
        """
      And the site is built again
      Then these files were removed from the output:
        | blog/post/nb-{hash}{hash}.png |
      And the built directory "blog/post" holds 0 files named "nb-*.png"
      And the output is the same as a clean build

    Scenario: A list printing a post's body shares its image file
      Given the file "templates/blog.html":
        """
        {% for post in this.children %}<article>{{ post.body }}</article>{% endfor %}
        """
      And the fixture notebook "basic.ipynb" as "content/blog/post/index.ipynb"
      When the site is built
      Then building succeeds
      And the built file "blog/index.html" shows an image whose file exists
      And the built file "blog/post/index.html" shows an image whose file exists
      And the built directory "blog/post" holds 1 file named "nb-*.png"

    Scenario: A list printing a hidden post's body still has its image file
      Given the file "templates/blog.html":
        """
        {% for post in this.children.include_hidden() %}<article>{{ post.body }}</article>{% endfor %}
        """
      And the fixture notebook "basic.ipynb" as "content/blog/post/index.ipynb"
      And the notebook "content/blog/post/index.ipynb" with the metadata:
        """
        {"_hidden": true}
        """
      When the site is built
      Then building succeeds
      And there is no built file "blog/post/index.html"
      And the built file "blog/index.html" shows an image whose file exists
      And the built directory "blog/post" holds 1 file named "nb-*.png"

  # spec: notebook-rendering/HTML and SVG outputs are sanitised
  Rule: HTML and SVG outputs are sanitised

    Scenario: A script in an output is removed
      Given the notebook "content/blog/post/index.ipynb":
        """
        [{"cell_type": "code", "source": "display(HTML(...))", "execution_count": 1,
          "outputs": [{"output_type": "display_data", "metadata": {},
            "data": {"text/html": "<table><tr><td>1</td></tr></table><script>alert(1)</script>"}}]}]
        """
      When the site is built
      Then building succeeds
      And the built file "blog/post/index.html" contains "<table>"
      And the built file "blog/post/index.html" contains "<td>1</td>"
      And the built file "blog/post/index.html" does not contain "alert(1)"

    Scenario Outline: Dangerous markup is removed: <gone>
      Given the fixture notebook "unsafe.ipynb" as "content/blog/post/index.ipynb"
      When the site is built
      Then building succeeds
      And the built file "blog/post/index.html" does not contain "<gone>"

      Examples:
        | gone       |
        | alert(1)   |
        | onerror    |
        | onload     |
        | javascript:|
        | iframe     |
        | <form      |
        | <object    |
        | <embed     |
        | <style     |
        | <script    |
        | pwned      |

    Scenario Outline: Dangerous markup in an output is removed: <gone>
      Given the notebook "content/blog/post/index.ipynb":
        """
        [{"cell_type": "code", "source": "display(HTML(...))", "execution_count": 1,
          "outputs": [{"output_type": "display_data", "metadata": {},
            "data": {"text/html": "KEPT-TEXT <markup>"}}]}]
        """
      When the site is built
      Then building succeeds
      And the built file "blog/post/index.html" contains "KEPT-TEXT"
      And the built file "blog/post/index.html" does not contain "<gone>"

      Examples:
        | markup                                                                                | gone              |
        | <svg><foreignObject><img src=x onerror=alert(1)></foreignObject></svg>                | foreignObject     |
        | <svg><foreignObject><img src=x onerror=alert(1)></foreignObject></svg>                | onerror           |
        | <svg><use href='https://example.com/sprite.svg#a'/></svg>                             | <use              |
        | <svg><a xlink:href='javascript:alert(1)'><text>x</text></a></svg>                     | javascript:       |
        | <svg><animate attributeName='href' values='javascript:alert(1)'/></svg>               | animate           |
        | <svg><style>rect{fill:red}</style><rect/></svg>                                       | fill:red          |
        | <svg><rect fill='url(https://example.com/paint)'/></svg>                              | example.com/paint |
        | <svg><rect style='fill:url(https://example.com/paint)'/></svg>                        | example.com/paint |
        | <svg><rect style='fill:URL(https://example.com/paint)'/></svg>                        | example.com/paint |
        | <svg><rect style='fill:u\\\\72l(https://example.com/paint)'/></svg>                   | example.com/paint |
        | <svg><rect style='background-image:url(https://example.com/paint)'/></svg>            | example.com/paint |
        | <svg><rect style='fill:red;position:fixed;inset:0'/></svg>                            | position          |
        | <svg><rect style='fill:expression(alert(1))'/></svg>                                  | expression        |
        | <svg><rect style='@import url(https://example.com/x.css); fill:red'/></svg>           | example.com/x.css |
        | <svg><rect style='fill:red}body{background:red'/></svg>                               | body{             |
        | <svg><rect style='fill:javascript:alert(1)'/></svg>                                   | javascript:       |
        | <svg><rect style='fill:red /* comment */'/></svg>                                     | comment           |
        | <svg><rect style='fill:var(--x)'/></svg>                                              | var(              |
        | <svg><rect style='fill:image-set(https://example.com/i.png 1x)'/></svg>               | example.com/i.png |
        | <p style='color:red'>STYLED-HTML</p>                                                  | color:red         |
        | <title>HTML-TITLE</title>                                                             | <title            |
        | <svg></p><style><a id='</style><img src=1 onerror=alert(1)>'>                         | onerror           |
        | <math><mtext><table><mglyph><style><img src=x onerror=alert(1)>                       | onerror           |
        | <math><mi>MATHML</mi></math>                                                          | <math             |
        | <div style='position:fixed;inset:0'>cover</div>                                       | position:fixed    |
        | <a href='https://example.com/' target='_blank'>x</a>                                  | _blank            |
        | <a href='/x' id='clobbered' name='clobbered'>x</a>                                    | clobbered         |
        | <img src='a.png' srcset='https://example.com/big.png 2x'>                             | srcset            |
        | <img src='data:image/svg+xml;base64,PHN2Zz4='>                                        | image/svg         |
        | <a href='data:text/html,PWNED'>x</a>                                                  | PWNED             |
        | <a href='vbscript:msgbox(1)'>x</a>                                                    | vbscript          |
        | <base href='https://example.com/'>                                                    | <base             |
        | <meta http-equiv='refresh' content='0;url=https://example.com/'>                      | refresh           |
        | <link rel='stylesheet' href='https://example.com/x.css'>                              | x.css             |
        | <details open ontoggle=alert(1)><summary>s</summary></details>                        | ontoggle          |
        | <template><img src=x onerror=alert(1)></template>                                     | onerror           |
        | <!-- <img src=x onerror=alert(1)> -->                                                 | onerror           |

    Scenario: An output's links and images keep safe addresses
      Given the notebook "content/blog/post/index.ipynb":
        """
        [{"cell_type": "code", "source": "display(HTML(...))", "execution_count": 1,
          "outputs": [{"output_type": "display_data", "metadata": {},
            "data": {"text/html": "<a href='https://example.com/doc'>doc</a><img src='data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==' alt='dot'>"}}]}]
        """
      When the site is built
      Then building succeeds
      And the built file "blog/post/index.html" contains '<a href="https://example.com/doc" rel="noopener noreferrer">doc</a>'
      And the built file "blog/post/index.html" contains '<img src="data:image/png;base64,'

    Scenario: An SVG output keeps its drawing and the case of its attributes
      Given the notebook "content/blog/post/index.ipynb":
        """
        [{"cell_type": "code", "source": "chart", "execution_count": 1,
          "outputs": [{"output_type": "display_data", "metadata": {},
            "data": {"image/svg+xml": "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 10' preserveAspectRatio='none'><g transform='translate(1 2)'><rect width='3' height='3' fill='rgb(1,2,3)' stroke='#000'/><text x='1' y='9' text-anchor='middle'>LABEL</text></g></svg>"}}]}]
        """
      When the site is built
      Then building succeeds
      And the built file "blog/post/index.html" contains '<svg viewBox="0 0 10 10" preserveAspectRatio="none">'
      And the built file "blog/post/index.html" contains '<g transform="translate(1 2)">'
      And the built file "blog/post/index.html" contains '<rect width="3" height="3" fill="rgb(1,2,3)" stroke="#000">'
      And the built file "blog/post/index.html" contains '<text x="1" y="9" text-anchor="middle">LABEL</text>'

    Scenario: An SVG keeps its fills given by style
      Given the notebook "content/blog/post/index.ipynb":
        """
        [{"cell_type": "code", "source": "chart", "execution_count": 1,
          "outputs": [{"output_type": "display_data", "metadata": {},
            "data": {"image/svg+xml": "<svg viewBox='0 0 10 10'><title>Figure 1</title><g style='fill: #ffffff; stroke:none'><path d='M0 0 L10 10' style='fill:none;stroke:#1f77b4;stroke-width:1.5;stroke-linecap:square'/></g><text style='font: 10px \"DejaVu Sans\"; text-anchor: middle'>LABEL</text></svg>"}}]}]
        """
      When the site is built
      Then building succeeds
      And the built file "blog/post/index.html" contains '<g style="fill:#ffffff;stroke:none">'
      And the built file "blog/post/index.html" contains 'style="fill:none;stroke:#1f77b4;stroke-width:1.5;stroke-linecap:square"'
      And the built file "blog/post/index.html" contains 'text-anchor:middle'
      And the built file "blog/post/index.html" contains '<title>Figure 1</title>'
      And the built file "blog/post/index.html" contains 'LABEL'

    Scenario: A DataFrame keeps its classes
      Given the fixture notebook "unsafe.ipynb" as "content/blog/post/index.ipynb"
      When the site is built
      Then the built file "blog/post/index.html" contains 'class="dataframe"'
      And the built file "blog/post/index.html" contains "KEEP-ME"
      And the built file "blog/post/index.html" contains "STYLE-TEXT"
      And the built file "blog/post/index.html" contains "<rect"
      And the built file "blog/post/index.html" contains "<circle"
      And the built file "blog/post/index.html" contains "<path"
      And the built file "blog/post/index.html" contains "SVG-TEXT"

    Scenario: A Markdown cell is not sanitised
      Given the notebook "content/blog/post/index.ipynb" with the cells:
        | kind     | source                                  |
        | markdown | <div class="note" onclick="x()">Mine</div> |
      When the site is built
      Then the built file "blog/post/index.html" contains 'class="note" onclick="x()"'

  # spec: notebook-rendering/Cell tags control what is published
  Rule: Cell tags control what is published

    Scenario Outline: A tag hides part of a cell: <tag>
      Given the notebook "content/blog/post/index.ipynb":
        """
        [{"cell_type": "code", "source": "x_value = 1", "execution_count": 1,
          "metadata": {"tags": ["<tag>"]},
          "outputs": [{"output_type": "stream", "name": "stdout", "text": "OUT-VALUE\n"}]},
         {"cell_type": "markdown", "source": "AFTER-CELL"}]
        """
      When the site is built
      Then building succeeds
      And the built file "blog/post/index.html" contains "<kept>"
      And the built file "blog/post/index.html" does not contain "<dropped>"
      And the built file "blog/post/index.html" does not contain "<also dropped>"

      Examples:
        | tag         | kept       | dropped    | also dropped |
        | hide-input  | OUT-VALUE  | x_value    | x_value      |
        | hide-output | x_value    | OUT-VALUE  | OUT-VALUE    |
        | hide-cell   | AFTER-CELL | x_value    | OUT-VALUE    |

    Scenario: A raw cell is not published
      Given the notebook "content/blog/post/index.ipynb" with the cells:
        | kind     | source   |
        | markdown | Intro    |
        | raw      | RAW TEXT |
      When the site is built
      Then building succeeds
      And the built file "blog/post/index.html" contains "Intro"
      And the built file "blog/post/index.html" does not contain "RAW TEXT"

  # spec: notebook-rendering/The build never runs code and reports unfinished outputs
  Rule: The build never runs code and reports unfinished outputs

    Scenario: A build runs nothing
      Given the notebook "content/blog/post/index.ipynb" with the cells:
        | kind | source                          |
        | code | open('ran.txt', 'w').write('x') |
      When the site is built
      Then building succeeds
      And there is no file "ran.txt"
      And there is no file "content/blog/post/ran.txt"
      And there is no built file "blog/post/ran.txt"

    Scenario: Out-of-date outputs are warned about
      Given the notebook "content/blog/post/index.ipynb":
        """
        [{"cell_type": "code", "source": "x = 2", "execution_count": 3,
          "metadata": {"motabhai": {"stale_at": 3}},
          "outputs": [{"output_type": "stream", "name": "stdout", "text": "1\n"}]}]
        """
      When I run "build" in the site
      Then the command succeeds
      And the error output says "blog/post"
      And the error output says "1 cell"

    Scenario Outline: Code run again with the same count is warned about only while its output is the old one: <printed>
      Given the notebook "content/blog/post/index.ipynb" with the cells:
        | kind | source   | output |
        | code | print(1) | 1      |
      And the record "/blog/post" is saved with the cells:
        | from | kind | source   |
        | 0    |      | print(2) |
      And cell 0 of the notebook "content/blog/post/index.ipynb" is run again with the execution count 1, printing "<printed>"
      When I run "build" in the site
      Then the command succeeds
      And the error output <warned> "blog/post"

      Examples:
        | printed | warned      |
        | 2       | does not say |
        | 1       | says        |

    Scenario: Each build warns, counting every unfinished cell, and not about hidden posts
      Given the notebook "content/blog/post/index.ipynb":
        """
        [{"cell_type": "code", "source": "x = 2", "execution_count": 3,
          "metadata": {"motabhai": {"stale_at": 3}},
          "outputs": [{"output_type": "stream", "name": "stdout", "text": "1\n"}]},
         {"cell_type": "code", "source": "y = 3"},
         {"cell_type": "code", "source": ""},
         {"cell_type": "code", "source": "z = 4", "execution_count": 4,
          "outputs": [{"output_type": "stream", "name": "stdout", "text": "4\n"}]}]
        """
      And the notebook "content/blog/draft/index.ipynb":
        """
        [{"cell_type": "code", "source": "never = 1"}]
        """
      And the notebook "content/blog/draft/index.ipynb" with the metadata:
        """
        {"_hidden": true}
        """
      When I run "build" in the site
      And I run "build" in the site
      Then the command succeeds
      And the output says "0 rebuilt"
      And the error output says "content/blog/post/index.ipynb: 2 cells have"
      And the error output does not say "draft"

  # spec: notebook-rendering/Notebook posts rebuild incrementally
  Rule: Notebook posts rebuild incrementally

    Scenario: An untouched notebook is not rebuilt
      Given the notebook "content/blog/post/index.ipynb" with the cells:
        | kind     | source |
        | markdown | Hello  |
      And the file "content/blog/other/index.md":
        """
        +++
        title = "Other"
        +++
        """
      When the site is built
      And the file "content/blog/other/index.md" now contains:
        """
        +++
        title = "Other, changed"
        +++
        """
      And the site is built again
      Then these outputs were rebuilt:
        | blog/other/index.html |
      And the output is the same as a clean build

    Scenario: Editing a cell rebuilds the page
      Given the notebook "content/blog/post/index.ipynb" with the cells:
        | kind     | source |
        | markdown | Before |
      When the site is built
      And the notebook "content/blog/post/index.ipynb":
        """
        [{"cell_type": "markdown", "source": "After"}]
        """
      And the site is built again
      Then these outputs were rebuilt:
        | blog/post/index.html |
      And the built file "blog/post/index.html" contains "After"
      And the built file "blog/post/index.html" does not contain "Before"
