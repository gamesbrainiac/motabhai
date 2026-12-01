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

    Scenario: Notebook defaults apply without a notebook table
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"
        """
      When the project is opened
      Then the notebook kernel is "python3" and its language is "python"

    Scenario: The notebook table sets the kernel and language of new notebooks
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [notebook]
        kernel = "ir"
        language = "r"
        """
      When the project is opened
      Then the notebook kernel is "ir" and its language is "r"

    Scenario Outline: An empty notebook kernel or language is rejected
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [notebook]
        <key> = ""
        """
      When the project is opened
      Then opening fails with these errors:
        | code                               | location           |
        | motabhai::config::invalid_notebook | motabhai.toml:<at> |

      Examples:
        | key      | at  |
        | kernel   | 5:10 |
        | language | 5:12 |

    Scenario: Running notebook cells is off, with the default Jupyter and timeout
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"
        """
      When the project is opened
      Then running notebook cells is off, the Jupyter program is "jupyter" and the timeout is 600 seconds

    Scenario: The notebook table sets whether cells run, the Jupyter program and the timeout
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [notebook]
        execute = true
        jupyter = "/opt/jupyter/bin/jupyter"
        timeout = 30
        """
      When the project is opened
      Then running notebook cells is on, the Jupyter program is "/opt/jupyter/bin/jupyter" and the timeout is 30 seconds

    Scenario Outline: A notebook setting of the wrong type points at the value
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [notebook]
        <line>
        """
      When the project is opened
      Then opening fails with these errors:
        | code           | location          |
        | motabhai::toml | motabhai.toml:5:<at> |

      Examples:
        | line             | at |
        | execute = "yes"  | 11 |
        | timeout = "slow" | 11 |
        | jupyter = 3      | 11 |

    Scenario Outline: An empty Jupyter program or a timeout that is not positive is rejected
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [notebook]
        <line>
        """
      When the project is opened
      Then opening fails with these errors:
        | code                               | location             |
        | motabhai::config::invalid_notebook | motabhai.toml:5:<at> |

      Examples:
        | line         | at |
        | jupyter = "" | 11 |
        | timeout = 0  | 11 |
        | timeout = -1 | 11 |

    Scenario: An unknown key in the notebook table is rejected
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [notebook]
        kernal = "python3"
        """
      When the project is opened
      Then opening fails with these errors:
        | code           | location          |
        | motabhai::toml | motabhai.toml:5:1 |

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

  Rule: Deploy targets are checked when the project is opened

    Scenario: Deploy targets are kept in file order
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.server]
        type = "rsync"
        target = "me@example.com:/var/www"

        [deploy.pages]
        type = "github-pages"

        [deploy.bucket]
        type = "s3"
        bucket = "www.example.com"
        """
      When the project is opened
      Then the deploy targets are:
        | name   | type         |
        | server | rsync        |
        | pages  | github-pages |
        | bucket | s3           |

    Scenario: A target of an unknown type is rejected
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.server]
        type = "ftp"
        """
      When the project is opened
      Then opening fails with these errors:
        | code                                | location          |
        | motabhai::config::invalid_deploy_type | motabhai.toml:5:8 |

    Scenario: A key of another type of target is rejected
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.server]
        type = "rsync"
        target = "server/www"
        bucket = "x"
        """
      When the project is opened
      Then opening fails with these errors:
        | code                               | location           |
        | motabhai::config::invalid_deploy_key | motabhai.toml:7:10 |

    Scenario Outline: A target without its required key is rejected
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.<name>]
        type = "<type>"
        """
      When the project is opened
      Then opening fails with these errors:
        | code                               | location          |
        | motabhai::config::missing_deploy_key | motabhai.toml:4:9 |

      Examples:
        | name   | type  |
        | server | rsync |
        | bucket | s3    |

    Scenario Outline: Values a target cannot use are rejected
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.x]
        type = "<type>"
        <key> = <value>
        """
      When the project is opened
      Then opening fails with these errors:
        | code                                 | location   |
        | motabhai::config::invalid_deploy_value | <location> |

      Examples:
        | type         | key      | value                  | location           |
        | github-pages | branch   | ""                     | motabhai.toml:6:10 |
        | github-pages | branch   | "-x"                   | motabhai.toml:6:10 |
        | github-pages | remote   | " "                    | motabhai.toml:6:10 |
        | github-pages | cname    | "https://example.com/" | motabhai.toml:6:9  |
        | rsync        | target   | ""                     | motabhai.toml:6:10 |
        | s3           | bucket   | ""                     | motabhai.toml:6:10 |

    Scenario Outline: An S3 target's endpoint and region are checked
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.x]
        type = "s3"
        bucket = "site"
        <key> = <value>
        """
      When the project is opened
      Then opening fails with these errors:
        | code                                 | location   |
        | motabhai::config::invalid_deploy_value | <location> |

      Examples:
        | key      | value                   | location           |
        | endpoint | "s3.example.com"        | motabhai.toml:7:12 |
        | endpoint | "https://s3.example/?a" | motabhai.toml:7:12 |
        | region   | ""                      | motabhai.toml:7:10 |

    Scenario: A target without a type is rejected
      Given a new site
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.server]
        target = "server/www"
        """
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
