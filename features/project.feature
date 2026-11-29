Feature: Project config and discovery
  A project is a directory holding `motabhai.toml`. Commands find it by
  walking up from the current directory, or open an explicit path.

  Rule: The config is validated, with every problem reported at its location

    Scenario: A minimal config gets defaults
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"
        """
      When the project is opened
      Then the site name is "Site"
      And the site has no URL
      And the base path is "/"
      And the language is "en"

    Scenario Outline: The site URL is normalised and gives the base path
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"
        url = "<url>"
        """
      When the project is opened
      Then the site URL is "<normalised>"
      And the base path is "<base_path>"

      Examples:
        | url                         | normalised                   | base_path |
        | https://example.com         | https://example.com/         | /         |
        | https://user.github.io/repo | https://user.github.io/repo/ | /repo/    |
        | http://localhost:8000/a/b/  | http://localhost:8000/a/b/   | /a/b/     |

    Scenario: Every validation error is collected
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "  "
        url = "example.com"
        language = "English"
        """
      When the project is opened
      Then opening fails with these errors:
        | code                               | location         |
        | motabhai::config::empty_name       | motabhai.toml:2:8  |
        | motabhai::config::invalid_url      | motabhai.toml:3:7  |
        | motabhai::config::invalid_language | motabhai.toml:4:12 |

    Scenario Outline: A URL that is not a site URL is rejected
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"
        url = "<url>"
        """
      When the project is opened
      Then opening fails with these errors:
        | code                          | location          |
        | motabhai::config::invalid_url | motabhai.toml:3:7 |

      Examples:
        | url                      |
        | ftp://example.com        |
        | https:///path            |
        | https://example.com/?a=1 |
        | https://exa mple.com     |

    Scenario Outline: Language tags are checked
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"
        language = "<tag>"
        """
      When the project is opened
      Then opening fails with these errors:
        | code                               | location           |
        | motabhai::config::invalid_language | motabhai.toml:3:12 |

      Examples:
        | tag     |
        | e       |
        | EN      |
        | english |
        | en-     |
        | en_US   |

    Scenario Outline: Valid language tags are accepted
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"
        language = "<tag>"
        """
      When the project is opened
      Then the language is "<tag>"

      Examples:
        | tag        |
        | de         |
        | pt-BR      |
        | zh-Hant-TW |
        | yue        |

    Scenario: Unknown keys are rejected rather than ignored
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"
        titel = "typo"
        """
      When the project is opened
      Then opening fails with these errors:
        | code           | location          |
        | motabhai::toml | motabhai.toml:3:1 |

    Scenario: A value of the wrong type points at the value
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = 42
        """
      When the project is opened
      Then opening fails with these errors:
        | code           | location          |
        | motabhai::toml | motabhai.toml:2:8 |

    Scenario: A TOML syntax error has a location
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site
        """
      When the project is opened
      Then opening fails with the error "motabhai::toml"

    Scenario: A config without a [project] table is rejected
      Given a new site
      And the empty file "motabhai.toml"
      When the project is opened
      Then opening fails with the error "motabhai::toml"

  Rule: The project root is found by walking up, or given explicitly

    Scenario: The project is discovered from a subdirectory
      Given a new site
      When the project is discovered from "content/blog/post"
      Then the project root is the site root

    Scenario: The config file itself can be opened
      Given a new site
      When the project is opened from its file "motabhai.toml"
      Then the project root is the site root

    Scenario: An explicit directory without a config is not searched upward
      Given a new site
      And the directory "content"
      When the project is opened from "content"
      Then opening fails with these errors:
        | code                        | location |
        | motabhai::project::no_config | content  |

    Scenario: Discovery outside any project fails
      When a project is discovered from the filesystem root
      Then opening fails with the error "motabhai::project::not_found"
