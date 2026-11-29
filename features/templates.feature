Feature: Templates
  Every served record is rendered to `<URL path>index.html` with its template
  from `templates/`. Templates are MiniJinja, a dialect of Jinja2. Output is
  HTML-escaped, and using anything undefined is an error rather than an empty
  string.

  Background:
    Given a new site
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"

      [fields.summary]
      type = "text"

      [fields.intro]
      type = "html"

      [fields.body]
      type = "markdown"
      body = true
      """
    And the file "content/index.md":
      """
      +++
      title = "Home"
      +++
      """

  Rule: A record is rendered with its template

    Scenario: The model's template renders the record
      Given the file "templates/page.html":
        """
        <h1>{{ this.title }}</h1>
        """
      When the site is built
      Then building succeeds
      And the built file "index.html" is:
        """
        <h1>Home</h1>
        """

    Scenario: `_template` overrides the model's template
      Given the file "templates/page.html":
        """
        page
        """
      And the file "templates/special.html":
        """
        special {{ this.title }}
        """
      And the file "content/about/index.md":
        """
        +++
        title = "About"
        _template = "special.html"
        +++
        """
      When the site is built
      Then the built file "index.html" is:
        """
        page
        """
      And the built file "about/index.html" is:
        """
        special About
        """

    Scenario: Templates extend layouts and include partials from subdirectories
      Given the file "templates/layout.html":
        """
        <title>{% block title %}{% endblock %}</title>
        {% block body %}{% endblock %}
        """
      And the file "templates/partials/footer.html":
        """
        <footer>{{ this.title }}</footer>
        """
      And the file "templates/page.html":
        """
        {% extends "layout.html" %}
        {% block title %}{{ this.title }}{% endblock %}
        {% block body %}{% include "partials/footer.html" %}{% endblock %}
        """
      When the site is built
      Then the built file "index.html" is:
        """
        <title>Home</title>
        <footer>Home</footer>
        """

  Rule: Output is escaped unless it is already HTML

    Scenario: Text is escaped
      Given the file "content/index.md":
        """
        +++
        title = "Fish & <Chips>"
        +++
        """
      When the record "/" is rendered with:
        """
        {{ this.title }}
        """
      Then the result is "Fish &amp; &lt;Chips&gt;"

    Scenario: HTML fields are not escaped
      Given the file "content/index.md":
        """
        +++
        intro = "<b>Hi</b>"
        +++
        """
      When the record "/" is rendered with:
        """
        {{ this.intro }}
        """
      Then the result is "<b>Hi</b>"

    Scenario: Markdown fields render as HTML
      Given the file "content/index.md":
        """
        Some *emphasis*.
        """
      When the record "/" is rendered with:
        """
        {{ this.body }}
        """
      Then the result is "<p>Some <em>emphasis</em>.</p>"

    Scenario: Templates that are not HTML are not escaped
      Given the file "content/index.md":
        """
        +++
        title = "Fish & <Chips>"
        _template = "page.txt"
        +++
        """
      And the file "templates/page.txt":
        """
        {{ this.title }}
        """
      When the site is built
      Then the built file "index.html" is:
        """
        Fish & <Chips>
        """

  Rule: Using anything undefined is an error

    Scenario: A field the model does not declare is an error
      When the record "/" is rendered with:
        """
        <h1>{{ this.titel }}</h1>
        """
      Then rendering fails with the error "motabhai::template::undefined" at "templates/scenario.html:1:8"

    Scenario: An unknown variable is an error
      When the record "/" is rendered with:
        """
        {{ nothing }}
        """
      Then rendering fails with the error "motabhai::template::undefined" at "templates/scenario.html:1:4"

    Scenario: A declared field without a value is none, which prints as nothing
      When the record "/" is rendered with:
        """
        [{{ this.summary }}]{% if this.summary is none %} unset{% endif %}
        """
      Then the result is "[] unset"

    Scenario: `is defined` tests a name without failing
      When the record "/" is rendered with:
        """
        {% if this.titel is defined %}yes{% else %}no{% endif %}
        """
      Then the result is "no"

  Rule: Template errors point into the template, and are all reported

    Scenario: A syntax error points at the template
      Given the file "templates/page.html":
        """
        <h1>
        {% if %}
        """
      When the site is built
      Then building fails with the error "motabhai::template::syntax" at "templates/page.html:2:7"

    Scenario: A missing template is reported on the record
      When the site is built
      Then building fails with the error "motabhai::template::not_found" at "content/index.md:1:1"

    Scenario: A missing parent template is reported where it is extended
      Given the file "templates/page.html":
        """
        {% extends "nope.html" %}
        """
      When the site is built
      Then building fails with the error "motabhai::template::not_found" at "templates/page.html:1:4"

    Scenario: An error in a template used by many pages is reported once
      Given the file "templates/page.html":
        """
        {{ nothing }}
        """
      And the file "content/a/index.md":
        """
        """
      And the file "content/b/index.md":
        """
        """
      When the site is built
      Then building fails with the error "motabhai::template::undefined" at "templates/page.html:1:4"

    Scenario: Errors in different templates are reported together
      Given the file "templates/page.html":
        """
        {{ nothing }}
        """
      And the file "templates/other.html":
        """
        {{ this.nope }}
        """
      And the file "content/a/index.md":
        """
        +++
        _template = "other.html"
        +++
        """
      When the site is built
      Then building fails with these errors:
        | code                          | location                 |
        | motabhai::template::undefined | templates/page.html:1:4  |
        | motabhai::template::undefined | templates/other.html:1:4 |
