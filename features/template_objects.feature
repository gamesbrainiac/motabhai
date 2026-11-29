Feature: Records in templates
  Templates see the record being rendered as `this` and the whole site as
  `site`. Records read their fields only when a template uses them, and
  queries run only when a template iterates them or asks for a result, so
  chained calls such as `this.children.filter(...).limit(5)` cost nothing
  until then.

  The blog below orders posts newest first:

  - three, 2026-03-01, no tags;
  - two, 2026-02-01, tagged rust and cms, featured;
  - one, 2026-01-01, tagged rust, with attachments a.txt and b.txt;
  - draft, 2026-04-01, hidden;
  - secret, 2026-05-01, not discoverable.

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
      model = "post"
      order_by = ["-pub_date"]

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
      default = []

      [fields.featured]
      type = "boolean"
      default = false
      """
    And the file "content/index.md":
      """
      +++
      title = "Home"
      +++
      """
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
      tags = ["rust"]
      +++
      """
    And the empty file "content/blog/one/a.txt"
    And the empty file "content/blog/one/b.txt"
    And the file "content/blog/two/index.md":
      """
      +++
      title = "Two"
      pub_date = 2026-02-01
      tags = ["rust", "cms"]
      featured = true
      +++
      """
    And the file "content/blog/three/index.md":
      """
      +++
      title = "Three"
      pub_date = 2026-03-01
      +++
      """
    And the file "content/blog/draft/index.md":
      """
      +++
      title = "Draft"
      pub_date = 2026-04-01
      _hidden = true
      +++
      """
    And the file "content/blog/secret/index.md":
      """
      +++
      title = "Secret"
      pub_date = 2026-05-01
      _discoverable = false
      +++
      """

  Rule: A record exposes its fields, system fields and place in the tree

    Scenario: Fields and system fields
      When the record "/blog/two" is rendered with:
        """
        {{ this.title }}|{{ this._id }}|{{ this._path }}|{{ this._model }}|{{ this._template }}|{{ this._slug }}|{{ this._hidden }}|{{ this._discoverable }}|{{ this.url_path }}
        """
      Then the result is "Two|two|/blog/two|post|post.html|two|False|True|/blog/two/"

    Scenario: Field values keep their types
      When the record "/blog/two" is rendered with:
        """
        {{ this.tags|join(", ") }}; {{ this.tags|length }}; {{ this.featured }}; {{ this.featured is true }}
        """
      Then the result is "rust, cms; 2; True; True"

    Scenario: A record prints as its path
      When the record "/blog/one" is rendered with:
        """
        {{ this }}
        """
      Then the result is "/blog/one"

    Scenario: Parents lead up to the root
      When the record "/blog/one" is rendered with:
        """
        {{ this.parent.title }} {{ this.parent.parent.title }} {{ site.root.parent is none }}
        """
      Then the result is "Blog Home True"

    Scenario: Siblings follow the parent's order
      When the record "/blog/two" is rendered with:
        """
        {{ this.prev.title }} {{ this.next.title }} {{ this.prev.prev is none }}
        """
      Then the result is "Three One True"

    Scenario: Attachments are listed by name
      When the record "/blog/one" is rendered with:
        """
        {% for a in this.attachments %}{{ a.id }} {{ a.url_path }} {{ a.record._id }};{% endfor %}
        """
      Then the result is "a.txt /blog/one/a.txt one;b.txt /blog/one/b.txt one;"

    Scenario: Records are equal when they are the same record
      When the record "/blog/one" is rendered with:
        """
        {{ this == site.get("/blog/one") }} {{ this == this.parent }}
        """
      Then the result is "True False"

  Rule: The site looks records up by content path

    Scenario: Looking up records
      When the record "/" is rendered with:
        """
        {{ site.get("/blog/one").title }} {{ site.get("blog/two/").title }} {{ site.root.title }} {{ site.get("/nope") is none }}
        """
      Then the result is "One Two Home True"

    Scenario: Hidden records can be looked up directly
      When the record "/" is rendered with:
        """
        {{ site.get("/blog/draft").title }}
        """
      Then the result is "Draft"

  Rule: Children are queries that chain

    Scenario: Children come in the model's order, without hidden or undiscoverable records
      When the record "/blog" is rendered with:
        """
        {% for post in this.children %}{{ post.title }} {% endfor %}{{ this.children|length }}
        """
      Then the result is "Three Two One 3"

    Scenario Outline: <expression>
      When the record "/blog" is rendered with:
        """
        {% for post in <expression> %}{{ post.title }} {% endfor %}
        """
      Then the result is "<titles>"

      Examples:
        | expression                                                        | titles                |
        | this.children.order_by("title")                                   | One Three Two         |
        | this.children.order_by("-featured", "title")                      | Two One Three         |
        | this.children.filter(featured=true)                               | Two                   |
        | this.children.filter(tags__contains="cms")                        | Two                   |
        | this.children.filter(title__ne="Two")                             | Three One             |
        | this.children.filter(pub_date__lt="2026-02-15")                   | Two One               |
        | this.children.filter(pub_date__le="2026-02-01")                   | Two One               |
        | this.children.filter(pub_date__gt="2026-01-01")                   | Three Two             |
        | this.children.filter(pub_date__ge="2026-02-01", tags__contains="rust") | Two              |
        | this.children.filter(featured=false).filter(tags__contains="rust") | One                  |
        | this.children.limit(2)                                            | Three Two             |
        | this.children.offset(1).limit(1)                                  | Two                   |
        | this.children.include_hidden()                                    | Draft Three Two One   |
        | this.children.include_undiscoverable()                            | Secret Three Two One  |
        | this.children.include_hidden(false)                               | Three Two One         |
        | site.query("/blog").limit(1)                                      | Three                 |
        | this.children.all()                                               | Three Two One         |

    Scenario: first and count run the query
      When the record "/blog" is rendered with:
        """
        {{ this.children.first().title }} {{ this.children.count() }} {{ this.children.filter(featured=true).count() }}
        """
      Then the result is "Three 3 1"

    Scenario: An empty query is false, and its first result is none
      When the record "/blog" is rendered with:
        """
        {% if this.children.filter(title="Nope") %}some{% else %}none{% endif %} {{ this.children.filter(title="Nope").first() is none }}
        """
      Then the result is "none True"

    Scenario: A record without children has an empty query
      When the record "/blog/one" is rendered with:
        """
        {{ this.children.count() }}
        """
      Then the result is "0"

    Scenario Outline: A malformed query is an error: <expression>
      When the record "/blog" is rendered with:
        """
        {{ <expression> }}
        """
      Then rendering fails with the error "motabhai::template::invalid_query" at "templates/scenario.html:1:17"

      Examples:
        | expression                                    |
        | this.children.filter(title__startswith="T")   |
        | this.children.filter("title")                 |
        | this.children.filter(title=this)              |
        | this.children.order_by(1)                     |
        | this.children.limit(-1)                       |
        | this.children.sort()                          |
