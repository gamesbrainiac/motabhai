Feature: Alternatives
  A site can be written in several languages. `project.language` is the
  primary one, whose content is in `index.md`; `[alternatives.<lang>]`
  tables add others. Every record exists in every language: in another
  language it reads `index.<lang>.md` if there is one, and takes every
  field that file leaves out from `index.md`. Each language is served under
  its own URL prefix, `/<lang>/` unless the config says otherwise.

  Rule: Languages are declared in the config

    Scenario: A site without alternatives has just its primary language
      Given a new site
      When the project is opened
      Then the languages are:
        | code | name | url_prefix |
        | en   | en   | /          |

    Scenario: Alternatives come after the primary language, in file order
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"
        language = "en"

        [alternatives.fr]
        name = "Français"

        [alternatives.en]
        name = "English"

        [alternatives.de]
        name = "Deutsch"
        url_prefix = "/deutsch/"
        """
      When the project is opened
      Then the languages are:
        | code | name     | url_prefix |
        | en   | English  | /          |
        | fr   | Français | /fr/       |
        | de   | Deutsch  | /deutsch/  |

    Scenario: Every alternative problem in the config is reported
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [alternatives.German]

        [alternatives.de]
        url_prefix = "de"

        [alternatives.fr]
        url_prefix = "/"
        """
      When the project is opened
      Then opening fails with these errors:
        | code                                  | location           |
        | motabhai::config::invalid_language    | motabhai.toml:4:15 |
        | motabhai::config::invalid_url_prefix  | motabhai.toml:7:14 |
        | motabhai::config::duplicate_url_prefix | motabhai.toml:10:14 |

  Rule: Every record exists in every language

    Background:
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [alternatives.de]
        name = "Deutsch"
        """
      And the file "models/page.toml":
        """
        [fields.title]
        type = "string"

        [fields.summary]
        type = "string"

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
      And the file "content/about/index.md":
        """
        +++
        title = "About"
        summary = "Who we are"
        +++
        Hello.
        """
      And the file "content/about/index.de.md":
        """
        +++
        title = "Über uns"
        +++
        """
      And the empty file "content/about/team/index.md"

    Scenario: An alternative's fields override the primary's, field by field
      When the site is loaded
      Then the record "de:/about" has title = "Über uns"
      And the record "de:/about" has summary = "Who we are"
      And the record "de:/about" has body = "Hello."
      And the record "/about" has title = "About"

    Scenario: A record with no file for a language is the primary record in it
      When the site is loaded
      Then the record "de:/" has title = "Home"
      And the record "de:/about/team" has _path = "/about/team"

    Scenario: Each language is served under its prefix
      When the site is loaded
      Then the record "/about" is served at "/about/"
      And the record "de:/" is served at "/de/"
      And the record "de:/about" is served at "/de/about/"
      And the URL "/de/about/" resolves to the record "de:/about"
      And every served record's URL resolves back to it

    Scenario: `_alt` is the record's language
      When the site is loaded
      Then the record "/about" has _alt = "en"
      And the record "de:/about" has _alt = "de"

    Scenario: The record tree is the same in every language
      When the site is loaded
      Then the parent of "de:/about/team" is "/about"
      And the record "de:/about" has _model = "page"

    Scenario: An alternative's body replaces the primary's
      Given the file "content/about/index.de.md":
        """
        Hallo.
        """
      When the site is loaded
      Then the record "de:/about" has body = "Hallo."
      And the record "de:/about" has title = "About"

    Scenario: An alternative can have its own slug, which its children follow
      Given the file "content/about/index.de.md":
        """
        +++
        _slug = "ueber-uns"
        +++
        """
      When the site is loaded
      Then the record "de:/about" is served at "/de/ueber-uns/"
      And the record "de:/about/team" is served at "/de/ueber-uns/team/"
      And the record "/about" is served at "/about/"

    Scenario: An alternative can be hidden in its own language only
      Given the file "content/about/index.de.md":
        """
        +++
        _hidden = true
        +++
        """
      When the site is loaded
      Then the record "de:/about" has _hidden = true
      And the record "de:/about/team" has _hidden = true
      And the record "/about" has _hidden = false

    Scenario: An alternative cannot change the model
      Given the file "content/about/index.de.md":
        """
        +++
        _model = "page"
        _alt = "de"
        +++
        """
      When the site is loaded
      Then loading fails with these errors:
        | code                                      | location                      |
        | motabhai::content::alternative_model      | content/about/index.de.md:2:10 |
        | motabhai::content::read_only_system_field | content/about/index.de.md:3:1  |

    Scenario: An alternative is checked against the model like any content
      Given the file "content/about/index.de.md":
        """
        +++
        titel = "Über uns"
        +++
        """
      When the site is loaded
      Then loading fails with the error "motabhai::content::unknown_field" at "content/about/index.de.md:2:1"

    Scenario Outline: A file for a language the site does not have is an error
      Given the empty file "content/about/index.<lang>.md"
      When the site is loaded
      Then loading fails with the error "motabhai::content::unknown_alternative" at "content/about/index.<lang>.md:1:1"

      Examples:
        | lang |
        | fr   |
        | en   |

    Scenario: Attachments are served beside every language's page
      Given the file "content/about/photo.txt":
        """
        a photo
        """
      When the site is loaded
      Then the record "de:/about" has the attachments:
        | id        | path             | url_path            |
        | photo.txt | /about/photo.txt | /de/about/photo.txt |

  Rule: Templates see the page's language

    Background:
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [alternatives.en]
        name = "English"

        [alternatives.de]
        name = "Deutsch"
        """
      And the file "models/page.toml":
        """
        [fields.title]
        type = "string"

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
      And the file "content/index.de.md":
        """
        +++
        title = "Start"
        +++
        """
      And the file "content/about/index.md":
        """
        +++
        title = "About"
        +++
        See [home](/).
        """
      And the file "content/about/index.de.md":
        """
        +++
        title = "Über uns"
        +++
        Siehe [Start](/).
        """

    Scenario: Queries list the children in the page's language
      When the record "de:/" is rendered with:
        """
        {{ this._alt }}:{% for child in this.children %} {{ child.title }}{% endfor %}
        """
      Then the result is "de: Über uns"

    Scenario: `site` looks records up in the page's language, or another
      When the record "de:/" is rendered with:
        """
        {{ site.get("/about").title }} / {{ site.get("/about", "en").title }} / {{ site.root.title }}
        """
      Then the result is "Über uns / About / Start"

    Scenario: Content paths link to the page in the same language
      When the record "de:/about" is rendered with:
        """
        {{ "/about"|url }} {{ this.body }}
        """
      Then the result is:
        """
        /de/about/ <p>Siehe <a href="/de/">Start</a>.</p>
        """

    Scenario: A language switcher lists the record in every language
      When the record "de:/about" is rendered with:
        """
        {% for alt in this.alternatives %}<a href="{{ alt|url }}" hreflang="{{ alt.alt }}"{% if alt.is_current %} aria-current="page"{% endif %}>{{ alt.name }}</a>{% endfor %}
        """
      Then the result is '<a href="/about/" hreflang="en">English</a><a href="/de/about/" hreflang="de" aria-current="page">Deutsch</a>'

    Scenario: A language the record is hidden in is left out of the switcher
      Given the file "content/about/index.de.md":
        """
        +++
        _hidden = true
        +++
        """
      When the record "/about" is rendered with:
        """
        {% for alt in this.alternatives %}{{ alt.alt }}{% endfor %}
        """
      Then the result is "en"

    Scenario: `config.alternatives` lists every language
      When the record "/" is rendered with:
        """
        {% for alt in config.alternatives %}{{ alt.code }}={{ alt.name }}@{{ alt.url_prefix }}{% if alt.primary %}*{% endif %} {% endfor %}
        """
      Then the result is "en=English@/* de=Deutsch@/de/"

  Rule: Each language is built, and rebuilt, on its own

    Background:
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [alternatives.de]
        """
      And the file "models/page.toml":
        """
        [fields.title]
        type = "string"
        """
      And the file "templates/page.html":
        """
        <html lang="{{ this._alt }}">{{ this.title }}</html>
        """
      And the file "content/index.md":
        """
        +++
        title = "Home"
        +++
        """
      And the file "content/about/index.md":
        """
        +++
        title = "About"
        +++
        """
      And the file "content/about/index.de.md":
        """
        +++
        title = "Über uns"
        +++
        """
      And the file "content/about/photo.txt":
        """
        a photo
        """

    Scenario: Every language gets its pages and attachments
      When the site is built
      Then the built files are:
        | about/index.html    |
        | about/photo.txt     |
        | de/about/index.html |
        | de/about/photo.txt  |
        | de/index.html       |
        | index.html          |
      And the built file "de/about/index.html" is:
        """
        <html lang="de">Über uns</html>
        """
      And the built file "de/index.html" is:
        """
        <html lang="de">Home</html>
        """
      And the inputs of "de/about/index.html" are:
        | record de:/about   |
        | template page.html |

    Scenario: Editing an alternative rebuilds only its language's page
      When the site is built
      And the file "content/about/index.de.md" now contains:
        """
        +++
        title = "Über"
        +++
        """
      And the site is built again
      Then these outputs were rebuilt:
        | de/about/index.html |
      And the output is the same as a clean build

    Scenario: Editing a primary record rebuilds the languages that fall back to it
      When the site is built
      And the file "content/index.md" now contains:
        """
        +++
        title = "Start"
        +++
        """
      And the site is built again
      Then these outputs were rebuilt:
        | index.html    |
        | de/index.html |
      And the output is the same as a clean build

    Scenario: Removing an alternative falls back to the primary record
      When the site is built
      And the file "content/about/index.de.md" is removed
      And the site is built again
      Then these outputs were rebuilt:
        | de/about/index.html |
      And the built file "de/about/index.html" is:
        """
        <html lang="de">About</html>
        """
      And the output is the same as a clean build

    Scenario: Adding a language builds its whole tree
      When the site is built
      And the file "motabhai.toml" now contains:
        """
        [project]
        name = "Site"

        [alternatives.de]

        [alternatives.fr]
        """
      And the site is built again
      Then the built file "fr/about/index.html" is:
        """
        <html lang="fr">About</html>
        """
      And the output is the same as a clean build
