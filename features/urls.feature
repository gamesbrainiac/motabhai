Feature: URL resolution
  Each record has a content path (where it lives under `content/`) and a URL
  path (where it is served). They match unless `_slug` changes the URL.
  URL paths here exclude the site's base path, which rendering adds.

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
