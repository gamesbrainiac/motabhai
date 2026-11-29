Feature: Flow blocks
  A `flow` field holds an ordered list of blocks. Each block names its
  block model, a file in `flowblocks/` declaring the block's fields, and
  is written in front matter as a TOML table in an array of tables. In
  templates a flow field prints as its blocks, each rendered with its block
  model's template, where `this` is the block and `record` the record.

  Background:
    Given a new site
    And the file "flowblocks/text.toml":
      """
      [block]
      label = "Text"

      [fields.text]
      type = "markdown"
      required = true

      [fields.style]
      type = "select"
      choices = ["plain", "note"]
      default = "plain"
      """
    And the file "flowblocks/image.toml":
      """
      [fields.image]
      type = "string"
      required = true

      [fields.caption]
      type = "string"
      """
    And the file "templates/blocks/text.html":
      """
      <div class="{{ this.style }}">{{ this.text }}</div>
      """
    And the file "templates/blocks/image.html":
      """
      <figure><img src="{{ this.image|url }}" alt="">{% if this.caption %}<figcaption>{{ this.caption }}</figcaption>{% endif %}</figure>
      """
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"

      [fields.content]
      type = "flow"
      """
    And the file "templates/page.html":
      """
      <h1>{{ this.title }}</h1>
      {{ this.content }}
      """

  Rule: Blocks are tables in an array of tables

    Scenario: A record's blocks keep their order and get their defaults
      Given the file "content/index.md":
        """
        +++
        title = "Home"

        [[content]]
        _block = "text"
        text = "Hello *there*."

        [[content]]
        _block = "image"
        image = "hero.png"
        caption = "A hero"

        [[content]]
        _block = "text"
        text = "Bye."
        style = "note"
        +++
        """
      When the site is built
      Then the built file "index.html" is:
        """
        <h1>Home</h1>
        <div class="plain"><p>Hello <em>there</em>.</p>
        </div><figure><img src="/hero.png" alt=""><figcaption>A hero</figcaption></figure><div class="note"><p>Bye.</p>
        </div>
        """

    Scenario: Blocks can be inline tables too
      Given the file "content/index.md":
        """
        +++
        content = [{ _block = "image", image = "a.png" }]
        +++
        """
      When the record "/" is rendered with:
        """
        {{ this.content }}
        """
      Then the result is '<figure><img src="/a.png" alt=""></figure>'

    Scenario: A record that sets no blocks has an empty flow field
      Given the empty file "content/index.md"
      When the record "/" is rendered with:
        """
        [{{ this.content }}]{% if not this.content %} empty{% endif %}
        """
      Then the result is "[] empty"

  Rule: Templates can list the blocks themselves

    Scenario: Iterating a flow field gives its blocks, with their fields
      Given the file "content/index.md":
        """
        +++
        [[content]]
        _block = "image"
        image = "a.png"

        [[content]]
        _block = "text"
        text = "Hi"
        +++
        """
      When the record "/" is rendered with:
        """
        {{ this.content|length }}:{% for block in this.content.blocks %} {{ block._block }}{% if block._block == "image" %}={{ block.image }}{% endif %}{% endfor %}
        """
      Then the result is "2: image=a.png text"

    Scenario: A block printed on its own renders with its template
      Given the file "content/index.md":
        """
        +++
        [[content]]
        _block = "text"
        text = "One"

        [[content]]
        _block = "text"
        text = "Two"
        +++
        """
      When the record "/" is rendered with:
        """
        {% for block in this.content %}<li>{{ block }}</li>{% endfor %}
        """
      Then the result is:
        """
        <li><div class="plain"><p>One</p>
        </div></li><li><div class="plain"><p>Two</p>
        </div></li>
        """

    Scenario: A block template sees the record as `record`
      Given the file "templates/blocks/image.html":
        """
        {{ record.title }}: {{ this.image }}
        """
      And the file "content/index.md":
        """
        +++
        title = "Home"
        content = [{ _block = "image", image = "a.png" }]
        +++
        """
      When the record "/" is rendered with:
        """
        {{ this.content }}
        """
      Then the result is "Home: a.png"

    Scenario: Links in a block's Markdown resolve against the record's page
      Given the empty file "content/index.md"
      And the file "content/about/index.md":
        """
        +++
        content = [{ _block = "text", text = "[Home](/) and [here](./x/)" }]
        +++
        """
      When the record "/about" is rendered with:
        """
        {{ this.content }}
        """
      Then the result contains '<a href="/">Home</a> and <a href="/about/x/">here</a>'

    Scenario: A block model's template can be set in its file
      Given the file "flowblocks/quote.toml":
        """
        [block]
        template = "quote-block.html"

        [fields.text]
        type = "string"
        """
      And the file "templates/quote-block.html":
        """
        <q>{{ this.text }}</q>
        """
      And the file "content/index.md":
        """
        +++
        content = [{ _block = "quote", text = "Hi" }]
        +++
        """
      When the record "/" is rendered with:
        """
        {{ this.content }}
        """
      Then the result is "<q>Hi</q>"

    Scenario: An error in a block template points into that template
      Given the file "templates/blocks/image.html":
        """
        <img src="{{ this.nope }}">
        """
      And the file "content/index.md":
        """
        +++
        content = [{ _block = "image", image = "a.png" }]
        +++
        """
      When the site is built
      Then building fails with the error "motabhai::template::undefined" at "templates/blocks/image.html:1:14"

  Rule: Blocks are validated against their block models

    Scenario Outline: Each problem with a block is reported where it is
      Given the file "content/index.md":
        """
        +++
        [[content]]
        <line>
        +++
        """
      When the site is loaded
      Then loading fails with the error "<code>" at "<location>"

      Examples:
        | line                              | code                                  | location              |
        | text = "no type"                  | motabhai::content::missing_block_type | content/index.md:2:1  |
        | _block = "video"                  | motabhai::content::unknown_block      | content/index.md:3:10 |
        | _block = 3                        | motabhai::field::wrong_type           | content/index.md:3:10 |
        | _block = "image"                  | motabhai::content::missing_field      | content/index.md:2:1  |

    Scenario: Fields of a block are checked like a record's
      Given the file "content/index.md":
        """
        +++
        [[content]]
        _block = "text"
        text = "Hi"
        style = "loud"
        colour = "red"
        _hidden = true
        +++
        """
      When the site is loaded
      Then loading fails with these errors:
        | code                                   | location             |
        | motabhai::field::invalid_choice        | content/index.md:5:9 |
        | motabhai::content::unknown_field       | content/index.md:6:1 |
        | motabhai::content::unknown_system_field | content/index.md:7:1 |

    Scenario: A flow field must hold tables
      Given the file "content/index.md":
        """
        +++
        content = "text"
        +++
        """
      When the site is loaded
      Then loading fails with the error "motabhai::field::wrong_type" at "content/index.md:2:11"

    Scenario: A flow field can limit which blocks it takes
      Given the file "models/page.toml":
        """
        [fields.content]
        type = "flow"
        blocks = ["text"]
        """
      And the file "content/index.md":
        """
        +++
        content = [{ _block = "image", image = "a.png" }]
        +++
        """
      When the site is loaded
      Then loading fails with the error "motabhai::content::block_not_allowed" at "content/index.md:2:23"

  Rule: Block models are checked when they load

    Scenario: A model can only allow block models that exist
      Given the file "models/page.toml":
        """
        [fields.content]
        type = "flow"
        blocks = ["text", "video"]
        """
      And the empty file "content/index.md"
      When the site is loaded
      Then loading fails with the error "motabhai::model::unknown_block" at "models/page.toml:3:19"

    Scenario: Only flow fields take blocks
      Given the file "models/page.toml":
        """
        [fields.title]
        type = "string"
        blocks = ["text"]
        """
      And the empty file "content/index.md"
      When the site is loaded
      Then loading fails with the error "motabhai::model::unexpected_blocks" at "models/page.toml:3:10"

    Scenario: A block has no body field and no flow fields
      Given the file "flowblocks/nested.toml":
        """
        [fields.inner]
        type = "flow"

        [fields.text]
        type = "markdown"
        body = true
        """
      And the empty file "content/index.md"
      When the site is loaded
      Then loading fails with these errors:
        | code                              | location                  |
        | motabhai::flowblock::nested_flow  | flowblocks/nested.toml:2:8 |
        | motabhai::flowblock::body_field   | flowblocks/nested.toml:6:8 |

    Scenario: A broken block model does not cascade into content errors
      Given the file "flowblocks/image.toml":
        """
        [fields.image]
        type = "strng"
        """
      And the file "content/index.md":
        """
        +++
        content = [{ _block = "image", whatever = 1 }]
        +++
        """
      When the site is loaded
      Then loading fails with the error "motabhai::model::unknown_field_type" at "flowblocks/image.toml:2:8"

  Rule: Builds track blocks like any other input

    Background:
      Given the file "content/index.md":
        """
        +++
        content = [{ _block = "text", text = "Hi" }]
        +++
        """
      And the file "content/other/index.md":
        """
        +++
        content = [{ _block = "image", image = "a.png" }]
        +++
        """

    Scenario: A page depends on the templates of the blocks it shows
      When the site is built
      Then the inputs of "index.html" are:
        | record /                   |
        | template blocks/text.html  |
        | template page.html         |

    Scenario: Editing a block template rebuilds the pages that show it
      When the site is built
      And the file "templates/blocks/image.html" now contains:
        """
        <img src="{{ this.image }}">
        """
      And the site is built again
      Then these outputs were rebuilt:
        | other/index.html |
      And the output is the same as a clean build

    Scenario: Editing a block model rebuilds everything
      When the site is built
      And the file "flowblocks/text.toml" now contains:
        """
        [fields.text]
        type = "markdown"

        [fields.style]
        type = "string"
        default = "fancy"
        """
      And the site is built again
      Then these outputs were rebuilt:
        | index.html       |
        | other/index.html |
      And the built file "index.html" contains '<div class="fancy">'
      And the output is the same as a clean build
