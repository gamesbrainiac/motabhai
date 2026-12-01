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
