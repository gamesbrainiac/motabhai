Feature: Pagination
  A model with a `[pagination]` table lists its children over several
  pages, `per_page` at a time. Page 1 is the record's own page; page 2 and
  on are served at `<url><url_suffix>/<n>/`. Templates read
  `this.pagination`, whose `items` are the children on that page.

  Background:
    Given a new site
    And the file "models/blog.toml":
      """
      [children]
      model = "post"
      order_by = ["_id"]

      [pagination]
      per_page = 2

      [fields.title]
      type = "string"
      """
    And the file "models/post.toml":
      """
      [fields.title]
      type = "string"
      """
    And the empty file "models/page.toml"
    And the empty file "templates/page.html"
    And the empty file "templates/post.html"
    And the file "templates/blog.html":
      """
      {{ this.title }} {{ this.pagination.page }}/{{ this.pagination.pages }} of {{ this.pagination.total }}:
      {%- for post in this.pagination.items %} {{ post.title }}{% endfor %}
      {%- if this.pagination.prev %} prev={{ this.pagination.prev|url }}{% endif %}
      {%- if this.pagination.next %} next={{ this.pagination.next|url }}{% endif %}
      """
    And the empty file "content/index.md"
    And the file "content/blog/index.md":
      """
      +++
      _model = "blog"
      title = "Blog"
      +++
      """
    And the file "content/blog/a/index.md":
      """
      +++
      title = "A"
      +++
      """
    And the file "content/blog/b/index.md":
      """
      +++
      title = "B"
      +++
      """
    And the file "content/blog/c/index.md":
      """
      +++
      title = "C"
      +++
      """

  Rule: Each page lists its share of the children

    Scenario: The children are split over pages
      When the site is built
      Then the built file "blog/index.html" is:
        """
        Blog 1/2 of 3: A B next=/blog/page/2/
        """
      And the built file "blog/page/2/index.html" is:
        """
        Blog 2/2 of 3: C prev=/blog/
        """
      And there is no built file "blog/page/1/index.html"
      And there is no built file "blog/page/3/index.html"

    Scenario: A record with no children still has its first page
      When the directory "content/blog/a" is removed
      And the directory "content/blog/b" is removed
      And the directory "content/blog/c" is removed
      And the site is built
      Then the built file "blog/index.html" is:
        """
        Blog 1/1 of 0:
        """

    Scenario: The URL segment before the page number can be changed
      Given the file "models/blog.toml":
        """
        [children]
        model = "post"
        order_by = ["_id"]

        [pagination]
        per_page = 2
        url_suffix = "seite"

        [fields.title]
        type = "string"
        """
      When the site is built
      Then the built file "blog/seite/2/index.html" contains "Blog 2/2"

    Scenario: A model without pagination has no `pagination`
      When the record "/" is rendered with:
        """
        {{ this.pagination }}
        """
      Then rendering fails with the error "motabhai::template::undefined" at "templates/scenario.html:1:4"

    Scenario: A paginated page's links resolve against its own URL
      Given the file "templates/blog.html":
        """
        <a href="{{ 'a/'|url }}">{{ this.pagination.page }}</a>
        """
      When the site is built
      Then the built file "blog/page/2/index.html" is:
        """
        <a href="/blog/page/2/a/">2</a>
        """

  Rule: Pages come and go as the children do

    Scenario: A new child that needs a new page builds it
      When the site is built
      And the file "content/blog/d/index.md" now contains:
        """
        +++
        title = "D"
        +++
        """
      And the file "content/blog/e/index.md" now contains:
        """
        +++
        title = "E"
        +++
        """
      And the site is built again
      Then these outputs were rebuilt:
        | blog/index.html        |
        | blog/page/2/index.html |
        | blog/page/3/index.html |
        | blog/d/index.html      |
        | blog/e/index.html      |
      And the built file "blog/page/3/index.html" is:
        """
        Blog 3/3 of 5: E prev=/blog/page/2/
        """
      And the output is the same as a clean build

    Scenario: A page no child needs any more is removed
      When the site is built
      And the directory "content/blog/c" is removed
      And the site is built again
      Then these files were removed from the output:
        | blog/c/index.html      |
        | blog/page/2/index.html |
      And the output is the same as a clean build

    Scenario: Editing a child rebuilds only the pages that show it
      Given the file "templates/blog.html":
        """
        {% for post in this.pagination.items %}{{ post.title }} {% endfor %}
        """
      When the site is built
      And the file "content/blog/c/index.md" now contains:
        """
        +++
        title = "See"
        +++
        """
      And the site is built again
      Then these outputs were rebuilt:
        | blog/c/index.html      |
        | blog/page/2/index.html |
      And the output is the same as a clean build
