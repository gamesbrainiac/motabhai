Feature: motabhai build
  `motabhai build` loads the project, renders it into `public/` (or the
  directory given with `--output`), and reports every problem with its file,
  line and column.

  Scenario: The fixture blog builds to static HTML
    Given a copy of the fixture site "site"
    When I run "build" in the site
    Then the command succeeds
    And the output says "built 7 pages, 1 attachment, 3 thumbnails and 1 asset into public (12 rebuilt)"
    And the built files are:
      | about-us/index.html               |
      | blog/first-post/hero.png          |
      | blog/first-post/hero@120x90.png   |
      | blog/first-post/hero@48x48_crop.png |
      | blog/first-post/hero@80x60.png    |
      | blog/first-post/index.html        |
      | blog/index.html                   |
      | blog/second-post/index.html       |
      | blog/unlisted/index.html          |
      | css/main.{hash}.css               |
      | index.html                        |
      | sitemap.xml                       |
    And the built file "index.html" matches the snapshot "site/index.html"
    And the built file "about-us/index.html" matches the snapshot "site/about-us.html"
    And the built file "blog/index.html" matches the snapshot "site/blog.html"
    And the built file "blog/first-post/index.html" matches the snapshot "site/first-post.html"
    And the built file "blog/second-post/index.html" matches the snapshot "site/second-post.html"
    And the built file "blog/unlisted/index.html" matches the snapshot "site/unlisted.html"
    And the built file "blog/first-post/hero.png" is a copy of "content/blog/first-post/hero.png"
    And the built image "blog/first-post/hero@80x60.png" is 80x60
    And the built image "blog/first-post/hero@48x48_crop.png" is 48x48
    And the built file "css/main.{hash}.css" matches the snapshot "site/main.css"
    And the built file "sitemap.xml" matches the snapshot "site/sitemap.xml"

  Scenario: A notebook post builds to HTML with its images beside it
    Given a copy of the fixture site "notebook"
    When I run "build" in the site
    Then the command succeeds
    And the built files are:
      | blog/analysis/index.html            |
      | blog/analysis/nb-321c86c8f4457722.png |
      | blog/index.html                     |
      | index.html                          |
      | sitemap.xml                         |
    And the built file "blog/analysis/index.html" matches the snapshot "notebook/analysis.html"
    And the built file "blog/analysis/index.html" shows an image whose file exists

  Scenario: The fixture blog's stylesheet and thumbnails are rebuilt incrementally
    Given a copy of the fixture site "site"
    When I run "build" in the site
    And the file "assets/css/_typography.css" now contains:
      """
      body { font-family: Georgia, serif }
      """
    And I run "build" in the site
    Then the command succeeds
    And the output says "(7 rebuilt, 1 removed)"
    When the file "content/blog/first-post/hero.png" is removed
    And I run "build" in the site
    Then the command succeeds
    And the output says "built 7 pages, 0 attachments and 1 asset into public (3 rebuilt, 4 removed)"

  Scenario: The Tailwind fixture builds with Tailwind CSS
    Given a copy of the fixture site "tailwind"
    And Tailwind CSS 4.3.5 is on the PATH
    When I run "build" in the site
    Then the command succeeds
    And the output says "built 3 pages, 0 attachments and 1 asset into public (4 rebuilt)"
    And the built files are:
      | about/index.html    |
      | css/main.{hash}.css |
      | index.html          |
      | sitemap.xml         |
    And the built file "index.html" contains "/tailwind/css/main.{hash}.css"
    And the built file "css/main.{hash}.css" contains ".text-3xl"
    And the built file "css/main.{hash}.css" contains ".text-accent"
    And the built file "css/main.{hash}.css" contains ".italic"
    When I run "build" in the site
    Then the output says "(0 rebuilt)"

  Scenario: The multilingual fixture builds every language
    Given a copy of the fixture site "multilingual"
    When I run "build" in the site
    Then the command succeeds
    And the output says "built 22 pages, 2 attachments, 1 redirect and 1 asset into public (26 rebuilt)"
    And the built files are:
      | 404.html                        |
      | about-us/index.html             |
      | about/index.html                |
      | about/team.png                  |
      | blog/2026/hello/index.html      |
      | blog/2026/second/index.html     |
      | blog/2026/third/index.html      |
      | blog/feed.xml                   |
      | blog/index.html                 |
      | blog/page/2/index.html          |
      | blog/tag/news/index.html        |
      | blog/tag/rust/index.html        |
      | css/main.{hash}.css             |
      | de/blog/2026/hello/index.html   |
      | de/blog/2026/second/index.html  |
      | de/blog/2026/third/index.html   |
      | de/blog/feed.xml                |
      | de/blog/index.html              |
      | de/blog/page/2/index.html       |
      | de/blog/tag/news/index.html     |
      | de/blog/tag/rust/index.html     |
      | de/index.html                   |
      | de/ueber-uns/index.html         |
      | de/ueber-uns/team.png           |
      | index.html                      |
      | sitemap.xml                     |
    And the built file "index.html" matches the snapshot "multilingual/index.html"
    And the built file "de/index.html" matches the snapshot "multilingual/de-index.html"
    And the built file "about/index.html" matches the snapshot "multilingual/about.html"
    And the built file "de/ueber-uns/index.html" matches the snapshot "multilingual/de-ueber-uns.html"
    And the built file "about-us/index.html" matches the snapshot "multilingual/about-us.html"
    And the built file "blog/index.html" matches the snapshot "multilingual/blog.html"
    And the built file "blog/page/2/index.html" matches the snapshot "multilingual/blog-page-2.html"
    And the built file "de/blog/index.html" matches the snapshot "multilingual/de-blog.html"
    And the built file "blog/2026/hello/index.html" matches the snapshot "multilingual/hello.html"
    And the built file "de/blog/2026/hello/index.html" matches the snapshot "multilingual/de-hello.html"
    And the built file "blog/tag/rust/index.html" matches the snapshot "multilingual/tag-rust.html"
    And the built file "de/blog/tag/rust/index.html" matches the snapshot "multilingual/de-tag-rust.html"
    And the built file "blog/feed.xml" matches the snapshot "multilingual/feed.xml"
    And the built file "de/blog/feed.xml" matches the snapshot "multilingual/de-feed.xml"
    And the built file "404.html" matches the snapshot "multilingual/404.html"
    And the built file "sitemap.xml" matches the snapshot "multilingual/sitemap.xml"
    And the built file "de/ueber-uns/team.png" is a copy of "content/about/team.png"

  Scenario: The multilingual fixture is rebuilt one language at a time
    Given a copy of the fixture site "multilingual"
    When the site is built
    And the file "content/blog/hello/index.de.md" now contains:
      """
      +++
      title = "Hallo, Welt"
      +++

      Der erste Beitrag.
      """
    And the site is built again
    Then these outputs were rebuilt:
      | blog/2026/hello/index.html    |
      | de/blog/2026/hello/index.html |
      | de/blog/index.html            |
      | de/blog/page/2/index.html     |
      | de/blog/feed.xml              |
      | de/blog/tag/news/index.html   |
      | de/blog/tag/rust/index.html   |
    And the output is the same as a clean build
    When the file "content/blog/second/index.md" now contains:
      """
      +++
      title = "Second"
      pub_date = 2026-11-01
      tags = ["rust", "web"]
      +++

      More about Rust.
      """
    And the site is built again
    Then the built file "blog/tag/web/index.html" contains "Second"
    And the built file "de/blog/tag/web/index.html" contains "Second"
    And the output is the same as a clean build
    When the file "flowblocks/text.toml" now contains:
      """
      [fields.text]
      type = "markdown"
      required = true

      [fields.note]
      type = "string"
      """
    And the site is built again
    Then the output is the same as a clean build

  Scenario: The documentation site builds with motabhai itself
    Given a copy of the documentation site
    When I run "check" in the site
    Then the command succeeds
    When I run "build" in the site
    Then the command succeeds
    And the file "public/index.html" contains 'href="/motabhai/deploy/"'
    And the file "public/deploy/index.html" contains "github-pages"
    And the file "public/sitemap.xml" contains "http://nafiulis.me/motabhai/hooks/"

  Scenario: Building again redoes only what changed
    Given a copy of the fixture site "site"
    When I run "build" in the site
    And I run "build" in the site
    Then the command succeeds
    And the output says "built 7 pages, 1 attachment, 3 thumbnails and 1 asset into public (0 rebuilt)"
    And the file ".motabhai" exists

  Scenario: The project is found from a subdirectory
    Given a copy of the fixture site "site"
    When I run "build" in the site directory "content/blog"
    Then the command succeeds
    And the file "public/index.html" exists

  Scenario: --output chooses the output directory
    Given a copy of the fixture site "site"
    When I run "build --output dist" in the site
    Then the command succeeds
    And the file "dist/index.html" exists
    And there is no file "public"

  Scenario: Every build error is reported with its location
    Given a new site
    And the file "templates/page.html":
      """
      {{ nothing }}
      """
    And the file "templates/other.html":
      """
      {% if %}
      """
    And the empty file "content/index.md"
    And the file "content/a/index.md":
      """
      +++
      _template = "other.html"
      +++
      """
    And the empty file "models/page.toml"
    When I run "build" in the site
    Then the command fails
    And the error output reports these errors:
      | code                          | location                 |
      | motabhai::template::undefined | templates/page.html:1:4  |
      | motabhai::template::syntax    | templates/other.html:1:7 |
    And the error output says "{{ nothing }}"

  # `motabhai build --execute` (OpenSpec change notebook-execution, the
  # capability notebook-build-execution). What the scenarios below pin down,
  # for whoever builds it:
  #
  # - The flag is `motabhai build --execute`. `serve --execute` and
  #   `deploy --execute` are refused by the argument parser: the command
  #   fails with the parser's `unexpected argument '--execute'`.
  # - A problem names its notebook by the file's path relative to the project
  #   root, as in `content/blog/post/index.ipynb`.
  # - "cell N" is the 1-based position among ALL the notebook's cells, as the
  #   admin numbers them ("Code cell 2" is the second cell). The scenario
  #   with a failing cell has two code cells and no Markdown cell, so a
  #   count among code cells gives the same N.
  # - A failing cell exits non-zero with the code
  #   `motabhai::notebook::execution_failed`, the notebook file, "cell N",
  #   the error's name (`ZeroDivisionError`) and its message (`division by
  #   zero`). All failing notebooks are reported in the one run. Nothing is
  #   written to the output directory: on a first build there is no output
  #   directory at all.
  # - A timeout (`[notebook] timeout`, in seconds, per cell) has the code
  #   `motabhai::notebook::timeout`, names the notebook file, "cell N" when
  #   known, and the timeout as "<n> second(s)" (the text "1 second" appears
  #   for a timeout of 1).
  # - `[notebook] jupyter` with a directory in it is relative to the project
  #   root, whatever directory the build is started in (as for `serve`); a
  #   bare name is looked up on the PATH.
  # - A build that is stopped (Ctrl-C, or SIGTERM to motabhai alone) stops
  #   the `nbconvert` processes it started, and their kernels with them
  #   (not a scenario: checked by hand, see design.md).
  # - Missing tools fail before anything is built, writing no output
  #   directory, each naming the notebook file that needs it:
  #   `motabhai::notebook::jupyter_not_found` names the command from the
  #   setting and the setting as "[notebook] jupyter";
  #   `motabhai::notebook::nbconvert_not_found`;
  #   `motabhai::notebook::kernel_not_installed` names the kernel.
  #   Looking for Jupyter happens only when there is a notebook to execute:
  #   a site with none never calls the program, not even to probe it.
  # - Sources are untouched: no file under content/ changes in bytes or
  #   modification time, and an executed post prints no "out of date"
  #   warning.
  # - Executing runs after the `before_build` hooks.
  # - Every language's notebook is executed: a translation's own
  #   `index.<lang>.ipynb` too.
  # - The build state compares the executed notebooks: an executing build
  #   whose outputs come out the same rebuilds nothing, and a later build
  #   without the flag publishes the stored outputs again.

  # spec: notebook-build-execution/An executing build is asked for by a flag
  Rule: An executing build is asked for by a flag

    Scenario: Without the flag nothing runs
      Given a site for notebook posts
      And the notebook "content/blog/post/index.ipynb" with the cells:
        | kind | source                                    |
        | code | open('ran.txt', 'w').write('ran')         |
      When I run "build" in the site
      Then the command succeeds
      And there is no file "content/blog/post/ran.txt"

    @jupyter
    Scenario: With the flag notebooks run
      Given a site for notebook posts
      And the site uses the test Jupyter
      And the notebook "content/blog/post/index.ipynb" with the cells:
        | kind | source        |
        | code | print(6 * 7)  |
      When I run "build --execute" in the site
      Then the command succeeds
      And the built file "blog/post/index.html" contains "42"

    @jupyter
    Scenario: The flag works when running cells in the admin is off
      Given a site for notebook posts
      And the site uses the test Jupyter
      And running cells in the admin is turned off in the site
      And the notebook "content/blog/post/index.ipynb" with the cells:
        | kind | source        |
        | code | print(6 * 7)  |
      When I run "build --execute" in the site
      Then the command succeeds
      And the built file "blog/post/index.html" contains "42"

    @jupyter
    Scenario: Hidden posts are not run
      Given a site for notebook posts
      And the site uses the test Jupyter
      And the notebook "content/blog/post/index.ipynb" with the cells:
        | kind | source                                    |
        | code | open('ran.txt', 'w').write('ran')         |
      And the notebook "content/blog/post/index.ipynb" with the metadata:
        """
        {"title": "Draft", "_hidden": true}
        """
      When I run "build --execute" in the site
      Then the command succeeds
      And there is no file "content/blog/post/ran.txt"

    @jupyter
    Scenario: Every language's notebook runs
      Given a site for notebook posts
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"
        language = "en"

        [alternatives.en]
        name = "English"

        [alternatives.de]
        name = "Deutsch"
        """
      And the site uses the test Jupyter
      And the notebook "content/blog/post/index.ipynb" with the cells:
        | kind | source             |
        | code | print('en', 6 * 7) |
      And the notebook "content/blog/post/index.de.ipynb" with the cells:
        | kind | source             |
        | code | print('de', 6 * 7) |
      When I run "build --execute" in the site
      Then the command succeeds
      And the built file "blog/post/index.html" contains "en 42"
      And the built file "de/blog/post/index.html" contains "de 42"

    Scenario: A site without notebooks builds as usual
      Given a site for notebook posts
      And the file "content/blog/note/index.md":
        """
        +++
        title = "Note"
        +++
        Just words.
        """
      And the site's Jupyter is a stand-in that answers the probes and refuses anything else
      When I run "build --execute" in the site
      Then the command succeeds
      And the built file "blog/note/index.html" contains "Just words."
      And Jupyter was not invoked at all

    Scenario: A site without notebooks builds even when Jupyter is missing
      Given a site for notebook posts
      And the site's Jupyter command is "motabhai-no-such-jupyter"
      When I run "build --execute" in the site
      Then the command succeeds

    Scenario Outline: Only build accepts the flag
      Given a site for notebook posts
      When I run "<command> --execute" in the site
      Then the command fails
      And the error output says "unexpected argument '--execute'"

      Examples:
        | command |
        | serve   |
        | deploy  |

  # spec: notebook-build-execution/Fresh outputs are published, sources are untouched
  Rule: Fresh outputs are published, sources are untouched

    @jupyter
    Scenario: The published output is the fresh one
      Given a site for notebook posts
      And the site uses the test Jupyter
      And the notebook "content/blog/post/index.ipynb" with the cells:
        | kind | source   | output |
        | code | print(2) | 1      |
      And the state of the file "content/blog/post/index.ipynb" is remembered
      When I run "build --execute" in the site
      Then the command succeeds
      And the built file "blog/post/index.html" contains "<pre>2"
      And the built file "blog/post/index.html" does not contain "<pre>1"
      And the file "content/blog/post/index.ipynb" is unchanged

    @jupyter
    Scenario: Nothing under content is rewritten, and no warning is printed for executed posts
      Given a site for notebook posts
      And the site uses the test Jupyter
      And the notebook "content/blog/post/index.ipynb" with the cells:
        | kind     | source       |
        | markdown | A heading    |
        | code     | print(6 * 7) |
      And the file "content/blog/other/index.md":
        """
        +++
        title = "Other"
        +++
        Words.
        """
      And the state of every file under "content" is remembered
      When I run "build --execute" in the site
      Then the command succeeds
      And every file under "content" is unchanged
      And the error output does not say "out of date"

    @jupyter
    Scenario: A later build without the flag publishes the stored output again
      Given a site for notebook posts
      And the site uses the test Jupyter
      And the notebook "content/blog/post/index.ipynb" with the cells:
        | kind | source   | output |
        | code | print(2) | 1      |
      When I run "build --execute" in the site
      Then the command succeeds
      And the built file "blog/post/index.html" contains "<pre>2"
      When I run "build" in the site
      Then the command succeeds
      And the built file "blog/post/index.html" contains "<pre>1"
      And the built file "blog/post/index.html" does not contain "<pre>2"

    @jupyter
    Scenario: Outputs that come out the same rebuild nothing
      Given a site for notebook posts
      And the site uses the test Jupyter
      And the notebook "content/blog/post/index.ipynb" with the cells:
        | kind | source       |
        | code | print(6 * 7) |
      When I run "build --execute" in the site
      Then the command succeeds
      When I run "build --execute" in the site
      Then the command succeeds
      And the output says "(0 rebuilt)"

  # spec: notebook-build-execution/Notebooks run in their own directory with the site's Jupyter
  Rule: Notebooks run in their own directory with the site's Jupyter

    Scenario Outline: A relative Jupyter path is relative to the site, wherever the build starts: <where>
      Given a site for notebook posts
      And the site's Jupyter is a stand-in that answers the probes and refuses anything else
      And the stand-in Jupyter is copied to "jl/jupyter"
      And the site's Jupyter command is "jl/jupyter"
      And the notebook "content/blog/post/index.ipynb" with the cells:
        | kind | source       |
        | code | print(6 * 7) |
      When I run "build --execute" <where>
      Then the command fails
      And the error output says "motabhai::notebook::execution_failed"
      And the error output does not say "jupyter_not_found"
      And Jupyter was asked to execute a notebook

      Examples:
        | where                                      |
        | in the site                                |
        | in the site directory "content/blog"       |
        | outside the site, naming it with --project |

    @jupyter
    Scenario: A cell reads an attachment during the build
      Given a site for notebook posts
      And the site uses the test Jupyter
      And the file "content/blog/post/data.csv":
        """
        name,score
        ada,10
        """
      And the notebook "content/blog/post/index.ipynb" with the cells:
        | kind | source                                 |
        | code | print(open('data.csv').readline().strip()) |
      When I run "build --execute" in the site
      Then the command succeeds
      And the built file "blog/post/index.html" contains "name,score"

    @jupyter
    Scenario: A slow cell times out
      Given a site for notebook posts
      And the site uses the test Jupyter
      And the site's notebook timeout is 1 second
      And the notebook "content/blog/post/index.ipynb" with the cells:
        | kind | source                       |
        | code | import time; time.sleep(30)  |
      When I run "build --execute" in the site
      Then the command fails
      And the error output says "motabhai::notebook::timeout"
      And the error output says "content/blog/post/index.ipynb"
      And the error output says "cell 1"
      And the error output says "1 second"
      And there is no file "public"

  # spec: notebook-build-execution/A failing cell fails the build
  Rule: A failing cell fails the build

    @jupyter
    Scenario: An error stops the build
      Given a site for notebook posts
      And the site uses the test Jupyter
      And the notebook "content/blog/post/index.ipynb" with the cells:
        | kind | source |
        | code | x = 1  |
        | code | 1/0    |
      When I run "build --execute" in the site
      Then the command fails
      And the error output says "motabhai::notebook::execution_failed"
      And the error output says "content/blog/post/index.ipynb"
      And the error output says "cell 2"
      And the error output says "ZeroDivisionError"
      And the error output says "division by zero"
      And there is no file "public"

    @jupyter
    Scenario: Two failing posts are both reported
      Given a site for notebook posts
      And the site uses the test Jupyter
      And the notebook "content/blog/one/index.ipynb" with the cells:
        | kind | source                |
        | code | raise ValueError('a') |
      And the notebook "content/blog/two/index.ipynb" with the cells:
        | kind | source                |
        | code | raise KeyError('b')   |
      When I run "build --execute" in the site
      Then the command fails
      And the error output says "content/blog/one/index.ipynb"
      And the error output says "ValueError"
      And the error output says "content/blog/two/index.ipynb"
      And the error output says "KeyError"
      And there is no file "public"

    @jupyter
    Scenario: An expected error is published
      Given a site for notebook posts
      And the site uses the test Jupyter
      And the notebook "content/blog/post/index.ipynb":
        """
        [
          {"cell_type": "code", "source": "1/0", "metadata": {"tags": ["raises-exception"]}}
        ]
        """
      When I run "build --execute" in the site
      Then the command succeeds
      And the built file "blog/post/index.html" contains "ZeroDivisionError"

  # spec: notebook-build-execution/Missing tools are reported before anything is built
  Rule: Missing tools are reported before anything is built

    Scenario: No Jupyter
      Given a site for notebook posts
      And the site's Jupyter command is "motabhai-no-such-jupyter"
      And the notebook "content/blog/post/index.ipynb" with the cells:
        | kind | source   |
        | code | print(1) |
      When I run "build --execute" in the site
      Then the command fails
      And the error output says "motabhai::notebook::jupyter_not_found"
      And the error output says "motabhai-no-such-jupyter"
      And the error output says "[notebook] jupyter"
      And the error output says "content/blog/post/index.ipynb"
      And there is no file "public"

    Scenario: No nbconvert
      Given a site for notebook posts
      And the site's Jupyter is a stand-in that has no nbconvert
      And the notebook "content/blog/post/index.ipynb" with the cells:
        | kind | source   |
        | code | print(1) |
      When I run "build --execute" in the site
      Then the command fails
      And the error output says "motabhai::notebook::nbconvert_not_found"
      And the error output says "content/blog/post/index.ipynb"
      And there is no file "public"

    Scenario: No kernel
      Given a site for notebook posts
      And the site's Jupyter is a stand-in that has only the python3 kernel
      And the notebook "content/blog/post/index.ipynb" with the cells:
        | kind | source   |
        | code | print(1) |
      And the notebook "content/blog/post/index.ipynb" has the kernel "ir"
      When I run "build --execute" in the site
      Then the command fails
      And the error output says "motabhai::notebook::kernel_not_installed"
      And the error output says "content/blog/post/index.ipynb"
      And the error output says "ir"
      And no Jupyter server or kernel was started
      And there is no file "public"

  # spec: notebook-build-execution/Build hooks see an executing build as a build
  Rule: Build hooks see an executing build as a build

    @jupyter
    Scenario: A before-build hook prepares data
      Given a site for notebook posts
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [hooks]
        before_build = ["printf 'name,score\\n' > content/blog/post/data.csv"]
        """
      And the site uses the test Jupyter
      And the notebook "content/blog/post/index.ipynb" with the cells:
        | kind | source                                     |
        | code | print(open('data.csv').readline().strip()) |
      When I run "build --execute" in the site
      Then the command succeeds
      And the built file "blog/post/index.html" contains "name,score"
