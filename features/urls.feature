Feature: URL resolution
  Each record has a content path (where it lives under `content/`) and a URL
  path (where it is served). They match unless `_slug`, or the parent
  model's `slug_format`, changes the URL. `_redirect_from` lists old URLs
  that send the browser on to a record. URL paths here exclude the site's
  base path, which rendering adds.

  Rule: Records map to URL paths and back

    Background:
      Given the fixture site "site"
      And the site has been loaded

    Scenario: Record URLs end in a slash and follow the directories
      Then the record "/" is served at "/"
      And the record "/blog" is served at "/blog/"
      And the record "/blog/first-post" is served at "/blog/first-post/"

    Scenario: A slug replaces the directory name in the URL
      Then the record "/about" is served at "/about-us/"
      And the URL "/about-us/" resolves to the record "/about"
      And the URL "/about/" does not resolve

    Scenario Outline: Different spellings of a URL resolve to the same record
      Then the URL "<url>" resolves to the record "<record>"

      Examples:
        | url                                | record           |
        | /                                  | /                |
        | /index.html                        | /                |
        | /blog/first-post/                  | /blog/first-post |
        | /blog/first-post                   | /blog/first-post |
        | /blog/first-post/index.html        | /blog/first-post |
        | /blog/first-post/?page=2#comments  | /blog/first-post |

    Scenario: Attachments resolve to themselves
      Then the URL "/blog/first-post/hero.png" resolves to the attachment "/blog/first-post/hero.png"

    Scenario: Hidden records are not served, undiscoverable ones are
      Then the URL "/blog/draft/" does not resolve
      And the URL "/blog/unlisted/" resolves to the record "/blog/unlisted"

    Scenario: Unknown URLs do not resolve
      Then the URL "/nope/" does not resolve

    Scenario: Every served record round-trips
      Then every served record's URL resolves back to it

    Scenario: Content paths are looked up leniently
      Then the record "blog/first-post/" has _path = "/blog/first-post"
      And there is no record "/blog/nope"

  Rule: Slugs can reshape URLs, but two things cannot share one

    Background:
      Given a new site
      And the empty file "models/page.toml"
      And the empty file "content/index.md"

    Scenario: A slug can add path segments
      Given the file "content/post/index.md":
        """
        +++
        _slug = "2026/11/post"
        +++
        """
      And the empty file "content/post/child/index.md"
      When the site is loaded
      Then the record "/post" is served at "/2026/11/post/"
      And the record "/post/child" is served at "/2026/11/post/child/"

    Scenario: Two records cannot have the same URL
      Given the file "content/a/index.md":
        """
        +++
        _slug = "same"
        +++
        """
      And the file "content/b/index.md":
        """
        +++
        _slug = "same"
        +++
        """
      When the site is loaded
      Then loading fails with the error "motabhai::content::duplicate_url" at "content/b/index.md:2:9"

    Scenario: A record and an attachment cannot have the same URL
      Given the empty file "content/x/index.md"
      And the file "content/x/foo":
        """
        an attachment named foo
        """
      And the empty file "content/x/bar/index.md"
      And the file "content/x/bar/index.md":
        """
        +++
        _slug = "foo"
        +++
        """
      When the site is loaded
      Then loading fails with the error "motabhai::content::duplicate_url" at "content/x/bar/index.md:2:9"

    Scenario: Hidden records do not claim their URL
      Given the file "content/a/index.md":
        """
        +++
        _slug = "same"
        _hidden = true
        +++
        """
      And the file "content/b/index.md":
        """
        +++
        _slug = "same"
        +++
        """
      When the site is loaded
      Then the URL "/same/" resolves to the record "/b"

  Rule: A parent model's `slug_format` makes its children's slugs

    Background:
      Given a new site
      And the file "models/blog.toml":
        """
        [children]
        model = "post"
        slug_format = "{pub_date:%Y/%m}/{title}"
        """
      And the file "models/post.toml":
        """
        [fields.title]
        type = "string"

        [fields.pub_date]
        type = "date"
        """
      And the empty file "models/page.toml"
      And the empty file "content/index.md"
      And the file "content/blog/index.md":
        """
        +++
        _model = "blog"
        +++
        """

    Scenario: Dates are formatted and text is made into a slug
      Given the file "content/blog/first/index.md":
        """
        +++
        title = "Hello, World!"
        pub_date = 2026-11-29
        +++
        """
      When the site is loaded
      Then the record "/blog/first" is served at "/blog/2026/11/hello-world/"
      And the record "/blog/first" has _slug = "2026/11/hello-world"

    Scenario: A record's own `_slug` wins over the format
      Given the file "content/blog/first/index.md":
        """
        +++
        _slug = "first"
        title = "Hello"
        pub_date = 2026-11-29
        +++
        """
      When the site is loaded
      Then the record "/blog/first" is served at "/blog/first/"

    Scenario Outline: Fields and formats in slug formats
      Given the file "models/blog.toml":
        """
        [children]
        model = "post"
        slug_format = "<format>"
        """
      And the file "content/blog/first/index.md":
        """
        +++
        title = "Grüße aus Köln"
        pub_date = 2026-03-04
        +++
        """
      When the site is loaded
      Then the record "/blog/first" is served at "<url>"

      Examples:
        | format             | url                           |
        | {_id}              | /blog/first/                  |
        | {pub_date}-{_id}   | /blog/2026-03-04-first/       |
        | {pub_date:%Y}/{_id} | /blog/2026/first/            |
        | post-{title}       | /blog/post-grüße-aus-köln/    |

    Scenario: A record without a field the format needs is an error
      Given the file "content/blog/first/index.md":
        """
        +++
        title = "Hello"
        +++
        """
      When the site is loaded
      Then loading fails with the error "motabhai::content::invalid_slug_format" at "content/blog/first/index.md:1:1"

    Scenario Outline: A slug format is checked when its model loads
      Given the file "models/blog.toml":
        """
        [children]
        slug_format = "<format>"
        """
      When the site is loaded
      Then loading fails with the error "motabhai::model::invalid_slug_format" at "models/blog.toml:2:15"

      Examples:
        | format      |
        | {pub_date   |
        | no-fields   |
        | {Title}     |
        | {_id}}      |

  Rule: `_redirect_from` sends old URLs on to a record

    Background:
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"
        url = "https://example.com/repo/"
        """
      And the empty file "models/page.toml"
      And the empty file "templates/page.html"
      And the empty file "content/index.md"
      And the file "content/about/index.md":
        """
        +++
        _redirect_from = ["/about-us", "/old/about.html"]
        +++
        """

    Scenario: Each old URL gets a page that redirects to the record
      When the site is built
      Then the built file "about-us/index.html" is:
        """
        <!doctype html>
        <html>
        <head>
        <meta charset="utf-8">
        <title>Redirecting…</title>
        <link rel="canonical" href="/repo/about/">
        <meta http-equiv="refresh" content="0; url=/repo/about/">
        </head>
        <body>
        <p>This page has moved to <a href="/repo/about/">/repo/about/</a>.</p>
        </body>
        </html>
        """
      And the built file "old/about.html" contains 'url=/repo/about/'

    Scenario: Old URLs resolve to the record they redirect to
      When the site is loaded
      Then the URL "/about-us/" redirects to the record "/about"
      And the URL "/old/about.html" redirects to the record "/about"

    Scenario: A redirect follows its record when the record moves
      When the site is built
      And the file "content/about/index.md" now contains:
        """
        +++
        _slug = "team"
        _redirect_from = ["/about-us", "/old/about.html"]
        +++
        """
      And the site is built again
      Then the built file "about-us/index.html" contains 'url=/repo/team/'
      And the output is the same as a clean build

    Scenario: An old URL cannot be one a page is served at
      Given the file "content/contact/index.md":
        """
        +++
        _redirect_from = ["/about/"]
        +++
        """
      When the site is loaded
      Then loading fails with the error "motabhai::content::duplicate_url" at "content/contact/index.md:1:1"

    Scenario Outline: Old URLs must be paths on the site
      Given the file "content/about/index.md":
        """
        +++
        _redirect_from = [<url>]
        +++
        """
      When the site is loaded
      Then loading fails with the error "<code>" at "content/about/index.md:2:18"

      Examples:
        | url                  | code                              |
        | "about"              | motabhai::content::invalid_redirect |
        | "https://example.com/" | motabhai::content::invalid_redirect |
        | "/a/../b"            | motabhai::content::invalid_redirect |
        | "/"                  | motabhai::content::invalid_redirect |
        | 3                    | motabhai::field::wrong_type       |
