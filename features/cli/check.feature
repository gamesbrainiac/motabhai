Feature: motabhai check
  `motabhai check` loads the project and its content without building it,
  and reports every problem with its file, line and column.

  Scenario: A valid site is summarised
    When I run "check" in the fixture directory "site"
    Then the command succeeds
    And the output says "ok: Fixture Site"
    And the output says "3 models, 7 records (1 hidden), 1 attachment"

  Scenario: A multilingual site is summarised language by language
    When I run "check" in the fixture directory "multilingual"
    Then the command succeeds
    And the output says "3 models, 2 flow blocks, 6 records in 2 languages (0 hidden), 1 attachment"

  Scenario: The project is found from a subdirectory
    When I run "check" in the fixture directory "site/content/blog/first-post"
    Then the command succeeds

  Scenario: The project can be given explicitly
    When I run "check --project site" in the fixture directory "."
    Then the command succeeds

  Scenario: Running outside a project fails clearly
    When I run "check" outside any project
    Then the command fails
    And the error output says "motabhai::project::not_found"

  Scenario: Every config error is reported with a snippet
    When I run "check" in the fixture directory "broken-config"
    Then the command fails
    And the error output reports these errors:
      | code                               | location           |
      | motabhai::config::empty_name       | motabhai.toml:6:8  |
      | motabhai::config::invalid_url      | motabhai.toml:7:7  |
      | motabhai::config::invalid_language | motabhai.toml:8:12 |
    And the error output says 'url = "example.com/blog"'

  Scenario: Every content error is reported with its location
    When I run "check" in the fixture directory "broken-content"
    Then the command fails
    And the error output reports these errors:
      | code                                      | location                                   |
      | motabhai::content::slug_on_root           | content/index.md:2:9                       |
      | motabhai::content::unclosed_front_matter  | content/unclosed/index.md:1:1              |
      | motabhai::toml                            | content/toml-syntax/index.md:3:1           |
      | motabhai::content::unknown_model          | content/unknown-model/index.md:2:10        |
      | motabhai::content::unknown_field          | content/unknown-field/index.md:3:1         |
      | motabhai::content::missing_field          | content/missing-field/index.md:1:1         |
      | motabhai::content::unexpected_body        | content/unexpected-body/index.md:6:1       |
      | motabhai::content::body_in_front_matter   | content/body-in-front-matter/index.md:3:1  |
      | motabhai::content::unknown_system_field   | content/unknown-system-field/index.md:3:1  |
      | motabhai::content::read_only_system_field | content/read-only/index.md:3:1             |
      | motabhai::content::invalid_slug           | content/invalid-slug/index.md:3:9          |
      | motabhai::content::duplicate_url          | content/dup-b/index.md:3:9                 |
      | motabhai::content::missing_index          | content/no-index has no index.md           |
      | motabhai::content::model_not_allowed      | content/list/wrong-model/index.md:2:10     |
      | motabhai::content::children_not_allowed   | content/list/with-child/child/index.md:1:1 |
      | motabhai::content::attachments_not_allowed | content/list/with-attachment/index.md:1:1 |
      | motabhai::field::multiline                | content/multiline/index.md:2:9             |
      | motabhai::field::wrong_type               | content/list/wrong-type/index.md:3:8       |
      | motabhai::field::invalid_choice           | content/list/bad-choice/index.md:4:8       |
      | motabhai::field::duplicate_choice         | content/list/duplicate-choice/index.md:4:9 |
      | motabhai::field::invalid_url              | content/list/bad-url/index.md:4:8          |
