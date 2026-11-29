Feature: Build hooks
  A `[hooks]` table in `motabhai.toml` lists shell commands to run before
  and after a build: `before_build` and `after_build`. They are how a site
  extends the build for now, as with a search indexer that reads the
  output. They run in order, in the project root, through `sh -c` (`cmd /C`
  on Windows), with `MOTABHAI_ROOT` set to the project root and
  `MOTABHAI_OUTPUT` to the output directory. `motabhai build` and `motabhai
  deploy` run them; `motabhai serve` does not, so a hook that writes into
  the project cannot start a loop of rebuilds.

  Background:
    Given a new site
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"
      """
    And the file "templates/page.html":
      """
      <h1>{{ this.title }}</h1>
      """
    And the file "content/index.md":
      """
      +++
      title = "Home"
      +++
      """

  Scenario: A before_build hook runs before the site is built
    Given the file "motabhai.toml":
      """
      [project]
      name = "Site"

      [hooks]
      before_build = ["mkdir -p assets && printf 'made by a hook' > assets/hook.txt"]
      """
    When I run "build" in the site
    Then the command succeeds
    And the file "public/hook.txt" is:
      """
      made by a hook
      """

  Scenario: An after_build hook sees the output
    Given the file "motabhai.toml":
      """
      [project]
      name = "Site"

      [hooks]
      after_build = ['cp "$MOTABHAI_OUTPUT/index.html" copy.html']
      """
    When I run "build" in the site
    Then the command succeeds
    And the file "copy.html" contains "<h1>Home</h1>"

  Scenario: Hooks run in order, in the project root
    Given the directory "sub"
    And the file "motabhai.toml":
      """
      [project]
      name = "Site"

      [hooks]
      before_build = ["echo one >> log.txt", "echo two >> log.txt"]
      after_build = ['test "$PWD" = "$MOTABHAI_ROOT" && echo three >> log.txt']
      """
    When I run "build" in the site directory "sub"
    Then the command succeeds
    And the file "log.txt" is:
      """
      one
      two
      three
      """

  Scenario: The output directory is the one being built
    Given the file "motabhai.toml":
      """
      [project]
      name = "Site"

      [hooks]
      after_build = ['basename "$MOTABHAI_OUTPUT" > out.txt']
      """
    When I run "build --output elsewhere" in the site
    Then the command succeeds
    And the file "out.txt" is:
      """
      elsewhere
      """

  Scenario: A failing before_build hook stops the build
    Given the file "motabhai.toml":
      """
      [project]
      name = "Site"

      [hooks]
      before_build = ["exit 3", "echo never > never.txt"]
      """
    When I run "build" in the site
    Then the command fails
    And the error output says "motabhai::hook::failed"
    And the error output says "exit 3"
    And there is no file "never.txt"
    And there is no file "public/index.html"

  Scenario: A failing after_build hook fails the command
    Given the file "motabhai.toml":
      """
      [project]
      name = "Site"

      [hooks]
      after_build = ["false"]
      """
    When I run "build" in the site
    Then the command fails
    And the error output says "motabhai::hook::failed"

  Scenario: after_build hooks run before a deploy, so what they write is deployed
    Given the directory "server/www"
    And the file "motabhai.toml":
      """
      [project]
      name = "Site"

      [hooks]
      after_build = ['echo indexed > "$MOTABHAI_OUTPUT/search.txt"']

      [deploy.server]
      type = "rsync"
      target = "server/www"
      """
    When I run "deploy" in the site
    Then the command succeeds
    And the file "server/www/search.txt" contains "indexed"

  Scenario: The dev server does not run hooks
    Given the file "motabhai.toml":
      """
      [project]
      name = "Site"

      [hooks]
      before_build = ["echo ran > ran.txt"]
      """
    When the server is started in the site
    And I request "/"
    Then the response status is 200
    And there is no file "ran.txt"

  Scenario Outline: Hooks are lists of commands
    Given the file "motabhai.toml":
      """
      [project]
      name = "Site"

      [hooks]
      <hooks>
      """
    When the project is opened
    Then opening fails with these errors:
      | code           | location   |
      | motabhai::toml | <location> |

    Examples:
      | hooks                     | location           |
      | before_build = "make"     | motabhai.toml:5:16 |
      | after_bild = ["make"]     | motabhai.toml:5:1  |
