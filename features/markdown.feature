Feature: Markdown
  Markdown fields render to HTML when a template reads them. Fenced code is
  highlighted, and relative links and images resolve against the record the
  Markdown belongs to, under the site's base path, so they keep working on
  a GitHub Pages project site.

  Background:
    Given a new site
    And the file "motabhai.toml":
      """
      [project]
      name = "Markdown"
      url = "https://user.github.io/repo/"
      """
    And the file "models/page.toml":
      """
      [fields.summary]
      type = "text"

      [fields.body]
      type = "markdown"
      body = true
      """
    And the empty file "content/index.md"
    And the empty file "content/about/index.md"

  Rule: CommonMark with common extensions

    Scenario: Markdown is rendered to HTML
      Given the file "content/post/index.md":
        """
        # Title

        Some *emphasis* and **strong** text.

        - one
        - two
        """
      When the record "/post" is rendered with:
        """
        {{ this.body }}
        """
      Then the result is:
        """
        <h1>Title</h1>
        <p>Some <em>emphasis</em> and <strong>strong</strong> text.</p>
        <ul>
        <li>one</li>
        <li>two</li>
        </ul>
        """

    Scenario Outline: The <extension> extension is enabled
      Given the file "content/post/index.md":
        """
        <markdown>
        """
      When the record "/post" is rendered with:
        """
        {{ this.body }}
        """
      Then the result contains '<html>'

      Examples:
        | extension     | markdown                | html                    |
        | table         | a \| b\n--\|--\n1 \| 2  | <td>1</td>              |
        | strikethrough | ~~gone~~                | <del>gone</del>         |
        | task list     | - [x] done              | type="checkbox"         |
        | footnote      | Note[^1]\n\n[^1]: Here. | footnote-definition     |

    Scenario: Raw HTML passes through
      Given the file "content/post/index.md":
        """
        <div class="note">Hi</div>
        """
      When the record "/post" is rendered with:
        """
        {{ this.body }}
        """
      Then the result is '<div class="note">Hi</div>'

  Rule: Fenced code is highlighted

    Scenario: Code in a known language is highlighted with inline styles
      Given the file "content/post/index.md":
        """
        ```rust
        fn main() {}
        ```
        """
      When the record "/post" is rendered with:
        """
        {{ this.body }}
        """
      Then the result contains "<pre style="
      And the result contains ">fn </span>"

    Scenario: Highlighted code has a light and a dark colour for each token
      Given the file "content/post/index.md":
        """
        ```rust
        fn main() {}
        ```
        """
      When the record "/post" is rendered with:
        """
        {{ this.body }}
        """
      Then the result contains "background-color:light-dark(#ffffff,#2b303b)"
      And the result contains '<span style="font-weight:bold;color:light-dark(#a71d5d,#b48ead);">fn </span>'

    Scenario: Code in an unknown language is escaped and left plain
      Given the file "content/post/index.md":
        """
        ```nope
        <b>
        ```
        """
      When the record "/post" is rendered with:
        """
        {{ this.body }}
        """
      Then the result is:
        """
        <pre><code class="language-nope">&lt;b&gt;
        </code></pre>
        """

  Rule: Links resolve against the record and the base path

    Scenario Outline: A link to <target>
      Given the file "content/post/index.md":
        """
        [x](<target>)
        """
      When the record "/post" is rendered with:
        """
        {{ this.body }}
        """
      Then the result contains 'href="<href>"'

      Examples:
        | target                 | href                   |
        | photo.jpg              | /repo/post/photo.jpg   |
        | ../about/              | /repo/about/           |
        | /about                 | /repo/about/           |
        | /about#team            | /repo/about/#team      |
        | /feed.xml              | /repo/feed.xml         |
        | https://example.com/   | https://example.com/   |
        | //cdn.example.com/x.js | //cdn.example.com/x.js |
        | #section               | #section               |
        | mailto:me@example.com  | mailto:me@example.com  |

    Scenario: Images resolve too
      Given the file "content/post/index.md":
        """
        ![A photo](photo.jpg)
        """
      When the record "/post" is rendered with:
        """
        {{ this.body }}
        """
      Then the result contains 'src="/repo/post/photo.jpg"'

    Scenario: A record's Markdown resolves against that record, wherever it is shown
      Given the file "content/post/index.md":
        """
        [x](photo.jpg)
        """
      When the record "/" is rendered with:
        """
        {{ site.get("/post").body }}
        """
      Then the result contains 'href="/repo/post/photo.jpg"'

  Rule: The `markdown` filter renders any text

    Scenario: A text field rendered as Markdown
      Given the file "content/post/index.md":
        """
        +++
        summary = "Some *text*"
        +++
        """
      When the record "/post" is rendered with:
        """
        {{ this.summary|markdown }}
        """
      Then the result is "<p>Some <em>text</em></p>"

    Scenario: The filter resolves links against the page being rendered
      Given the empty file "content/post/index.md"
      When the record "/post" is rendered with:
        """
        {{ "[x](other.html)"|markdown }}
        """
      Then the result is '<p><a href="/repo/post/other.html">x</a></p>'
