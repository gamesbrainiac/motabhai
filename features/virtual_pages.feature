Feature: Virtual pages
  Some pages have no content file of their own. A model with `[tags]`
  gets a page per tag of its children, and one with `[feed]` an Atom feed
  of them. A site with a `project.url` gets `sitemap.xml`, and
  `templates/404.html`, if there is one, is built to `404.html`.

  Background:
    Given a new site
    And the file "motabhai.toml":
      """
      [project]
      name = "Site"
      url = "https://example.com/repo/"
      """
    And the file "models/blog.toml":
      """
      [children]
      model = "post"
      order_by = ["-pub_date"]

      [tags]
      field = "tags"

      [feed]
      limit = 2

      [fields.title]
      type = "string"
      """
    And the file "models/post.toml":
      """
      [fields.title]
      type = "string"

      [fields.pub_date]
      type = "date"

      [fields.tags]
      type = "strings"

      [fields.body]
      type = "markdown"
      body = true
      """
    And the empty file "models/page.toml"
    And the empty file "templates/page.html"
    And the file "templates/post.html":
      """
      {% for tag in this.tags %}<a href="{{ this.parent.tag_page(tag)|url }}">{{ tag }}</a>{% endfor %}
      """
    And the file "templates/blog.html":
      """
      {% for tag in this.tag_pages %}<a href="{{ tag|url }}">{{ tag.name }}</a>{% endfor %}
      """
    And the file "templates/tag.html":
      """
      {{ this.title }}: {{ tag.name }} at {{ tag.url_path }}:{% for post in tag.items %} {{ post.title }}{% endfor %}
      """
    And the empty file "content/index.md"
    And the file "content/blog/index.md":
      """
      +++
      _model = "blog"
      title = "Blog"
      +++
      """
    And the file "content/blog/one/index.md":
      """
      +++
      title = "One"
      pub_date = 2026-01-01
      tags = ["rust", "Static Sites"]
      +++
      See [two](/blog/two) & more.
      """
    And the file "content/blog/two/index.md":
      """
      +++
      title = "Two <2>"
      pub_date = 2026-02-01
      tags = ["rust"]
      +++
      """
    And the file "content/blog/three/index.md":
      """
      +++
      title = "Three"
      tags = ["go"]
      +++
      """

  Rule: A model with `[tags]` gets a page per tag of its children

    Scenario: Each tag gets a page listing the children with it
      When the site is built
      Then the built file "blog/tag/rust/index.html" is:
        """
        Blog: rust at /blog/tag/rust/: Two &lt;2&gt; One
        """
      And the built file "blog/tag/static-sites/index.html" is:
        """
        Blog: Static Sites at /blog/tag/static-sites/: One
        """
      And the built file "blog/tag/go/index.html" contains "Blog: go"

    Scenario: The parent lists its tag pages, and children link to them
      When the site is built
      Then the built file "blog/index.html" is:
        """
        <a href="/repo/blog/tag/go/">go</a><a href="/repo/blog/tag/rust/">rust</a><a href="/repo/blog/tag/static-sites/">Static Sites</a>
        """
      And the built file "blog/one/index.html" is:
        """
        <a href="/repo/blog/tag/rust/">rust</a><a href="/repo/blog/tag/static-sites/">Static Sites</a>
        """

    Scenario: The template and URL of tag pages can be set
      Given the file "models/blog.toml":
        """
        [children]
        model = "post"

        [tags]
        field = "tags"
        template = "topic.html"
        url_suffix = "topics"

        [feed]

        [fields.title]
        type = "string"
        """
      And the file "templates/topic.html":
        """
        Topic {{ tag }}
        """
      When the site is built
      Then the built file "blog/topics/go/index.html" is:
        """
        Topic go
        """

    Scenario: Asking for the tag page of a record without `[tags]` is an error
      When the record "/" is rendered with:
        """
        {{ this.tag_page("rust") }}
        """
      Then rendering fails with the error "motabhai::template::no_tag_pages" at "templates/scenario.html:1:8"

    Scenario: A tag no child has any more loses its page
      When the site is built
      And the file "content/blog/three/index.md" now contains:
        """
        +++
        title = "Three"
        +++
        """
      And the site is built again
      Then these files were removed from the output:
        | blog/tag/go/index.html |
      And these outputs were rebuilt:
        | blog/index.html       |
        | blog/three/index.html |
        | sitemap.xml           |
      And the output is the same as a clean build

  Rule: A model with `[feed]` gets an Atom feed of its children

    Scenario: The feed lists the newest dated children, with absolute links
      When the site is built
      Then the built file "blog/feed.xml" is:
        """
        <?xml version="1.0" encoding="utf-8"?>
        <feed xmlns="http://www.w3.org/2005/Atom" xml:lang="en">
        <title>Blog</title>
        <id>https://example.com/repo/blog/</id>
        <link rel="alternate" href="https://example.com/repo/blog/"/>
        <link rel="self" href="https://example.com/repo/blog/feed.xml"/>
        <updated>2026-02-01T00:00:00Z</updated>
        <author><name>Site</name></author>
        <entry>
        <title>Two &lt;2&gt;</title>
        <id>https://example.com/repo/blog/two/</id>
        <link rel="alternate" href="https://example.com/repo/blog/two/"/>
        <updated>2026-02-01T00:00:00Z</updated>
        </entry>
        <entry>
        <title>One</title>
        <id>https://example.com/repo/blog/one/</id>
        <link rel="alternate" href="https://example.com/repo/blog/one/"/>
        <updated>2026-01-01T00:00:00Z</updated>
        <content type="html">&lt;p&gt;See &lt;a href=&quot;https://example.com/repo/blog/two/&quot;&gt;two&lt;/a&gt; &amp;amp; more.&lt;/p&gt;</content>
        </entry>
        </feed>
        """

    Scenario: A feed records what it read, like a page
      When the site is built
      Then the inputs of "blog/feed.xml" are:
        | query { children = "/blog", filter = [["truthy", "pub_date"]], limit = 2 } |
        | config                                                                        |
        | record /blog                                                                  |
        | record /blog/one                                                              |
        | record /blog/two                                                              |

    Scenario: A feed's file name, title and fields can be set
      Given the file "models/blog.toml":
        """
        [children]
        model = "post"

        [feed]
        filename = "atom.xml"
        title = "News"
        item_title = "title"
        item_date = "pub_date"
        item_body = "title"

        [fields.title]
        type = "string"
        """
      And the empty file "templates/blog.html"
      And the empty file "templates/post.html"
      When the site is built
      Then the built file "blog/atom.xml" contains "<title>News</title>"
      And the built file "blog/atom.xml" contains '<content type="html">Two &amp;lt;2&amp;gt;</content>'
      And there is no built file "blog/feed.xml"

    Scenario: A feed needs the site's URL
      Given the file "motabhai.toml":
        """
        [project]
        name = "Site"
        """
      When the site is loaded
      Then loading fails with the error "motabhai::model::feed_without_url" at "models/blog.toml:8:1"

    Scenario: Editing an entry rebuilds the feed, and editing anything else does not
      When the site is built
      And the file "content/blog/two/index.md" now contains:
        """
        +++
        title = "Two"
        pub_date = 2026-02-01
        tags = ["rust"]
        +++
        """
      And the file "content/blog/three/index.md" now contains:
        """
        +++
        title = "Three!"
        tags = ["go"]
        +++
        """
      And the site is built again
      Then these outputs were rebuilt:
        | blog/index.html            |
        | blog/feed.xml              |
        | blog/two/index.html        |
        | blog/three/index.html      |
        | blog/tag/rust/index.html   |
        | blog/tag/go/index.html     |
      And the output is the same as a clean build

  Rule: A site with a URL gets a sitemap

    Scenario: The sitemap lists every listed page and tag page
      Given the file "content/blog/three/index.md":
        """
        +++
        title = "Three"
        tags = ["go"]
        _discoverable = false
        +++
        """
      When the site is built
      Then the built file "sitemap.xml" is:
        """
        <?xml version="1.0" encoding="utf-8"?>
        <urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
        <url><loc>https://example.com/repo/</loc></url>
        <url><loc>https://example.com/repo/blog/</loc></url>
        <url><loc>https://example.com/repo/blog/tag/rust/</loc></url>
        <url><loc>https://example.com/repo/blog/tag/static-sites/</loc></url>
        <url><loc>https://example.com/repo/blog/one/</loc></url>
        <url><loc>https://example.com/repo/blog/two/</loc></url>
        </urlset>
        """

    Scenario: A multilingual sitemap links each page to its other languages
      Given the file "motabhai.toml":
        """
        [project]
        name = "Site"
        url = "https://example.com/"

        [alternatives.de]
        """
      And the file "models/blog.toml":
        """
        [fields.title]
        type = "string"
        """
      And the empty file "templates/blog.html"
      When the directory "content/blog/one" is removed
      And the directory "content/blog/two" is removed
      And the directory "content/blog/three" is removed
      And the site is built
      Then the built file "sitemap.xml" is:
        """
        <?xml version="1.0" encoding="utf-8"?>
        <urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">
        <url><loc>https://example.com/</loc><xhtml:link rel="alternate" hreflang="en" href="https://example.com/"/><xhtml:link rel="alternate" hreflang="de" href="https://example.com/de/"/></url>
        <url><loc>https://example.com/blog/</loc><xhtml:link rel="alternate" hreflang="en" href="https://example.com/blog/"/><xhtml:link rel="alternate" hreflang="de" href="https://example.com/de/blog/"/></url>
        <url><loc>https://example.com/de/</loc><xhtml:link rel="alternate" hreflang="en" href="https://example.com/"/><xhtml:link rel="alternate" hreflang="de" href="https://example.com/de/"/></url>
        <url><loc>https://example.com/de/blog/</loc><xhtml:link rel="alternate" hreflang="en" href="https://example.com/blog/"/><xhtml:link rel="alternate" hreflang="de" href="https://example.com/de/blog/"/></url>
        </urlset>
        """

    Scenario: The sitemap can be turned off
      Given the file "motabhai.toml":
        """
        [project]
        name = "Site"
        url = "https://example.com/repo/"

        [sitemap]
        enabled = false
        """
      When the site is built
      Then building succeeds
      And there is no built file "sitemap.xml"

    Scenario: A site without a URL has no sitemap
      Given the file "motabhai.toml":
        """
        [project]
        name = "Site"
        """
      And the file "models/blog.toml":
        """
        [children]
        model = "post"

        [fields.title]
        type = "string"
        """
      And the empty file "templates/blog.html"
      And the empty file "templates/post.html"
      When the site is built
      Then building succeeds
      And there is no built file "sitemap.xml"

    Scenario: The sitemap is rebuilt only when what it lists changes
      When the site is built
      And the file "content/blog/one/index.md" now contains:
        """
        +++
        title = "One!"
        pub_date = 2026-01-01
        tags = ["rust", "Static Sites"]
        +++
        """
      And the site is built again
      Then these outputs were rebuilt:
        | blog/index.html                  |
        | blog/one/index.html              |
        | blog/feed.xml                    |
        | blog/tag/rust/index.html         |
        | blog/tag/static-sites/index.html |

  Rule: `templates/404.html` is built to `404.html`

    Scenario: The 404 page renders with the root record
      Given the file "content/index.md":
        """
        +++
        _model = "page"
        +++
        """
      And the file "templates/404.html":
        """
        Not found. <a href="{{ this|url }}">{{ config.name }}</a>
        """
      When the site is built
      Then the built file "404.html" is:
        """
        Not found. <a href="/repo/">Site</a>
        """

    Scenario: Without the template there is no 404 page, and removing it prunes it
      Given the file "templates/404.html":
        """
        Not found.
        """
      When the site is built
      And the file "templates/404.html" is removed
      And the site is built again
      Then these files were removed from the output:
        | 404.html |
