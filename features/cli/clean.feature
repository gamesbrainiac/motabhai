Feature: motabhai clean
  `motabhai clean` removes the build output (`public/`, or the directory
  given with `--output`) and the build state kept for it, so the next build
  is a full one.

  Background:
    Given a new site
    And the empty file "models/page.toml"
    And the empty file "templates/page.html"
    And the empty file "content/index.md"

  Scenario: The output directory is removed
    When I run "build" in the site
    And I run "clean" in the site
    Then the command succeeds
    And the output says "removed"
    And there is no file "public"
    And the file "content/index.md" exists

  Scenario: The build state is removed too
    When I run "build" in the site
    And I run "clean" in the site
    Then there is no file ".motabhai"
    When I run "build" in the site
    Then the output says "(1 rebuilt)"

  Scenario: The state of other output directories is kept
    When I run "build" in the site
    And I run "build --output dist" in the site
    And I run "clean --output dist" in the site
    And I run "build" in the site
    Then the output says "(0 rebuilt)"

  Scenario: Nothing to clean is not an error
    When I run "clean" in the site
    Then the command succeeds
    And the output says "nothing to clean"

  Scenario: --output chooses the directory
    When I run "build --output dist" in the site
    And I run "clean --output dist" in the site
    Then the command succeeds
    And there is no file "dist"

  Scenario: A source directory is never removed
    When I run "clean --output content" in the site
    Then the command fails
    And the error output says "motabhai::build::unsafe_output"
    And the file "content/index.md" exists
