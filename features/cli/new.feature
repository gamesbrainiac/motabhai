Feature: motabhai new
  `motabhai new <path>` creates a starter site: a config, models for pages
  and a blog, templates, a stylesheet and some content. The starter site
  checks and builds without changes. With `--tailwind`, it is styled with
  Tailwind CSS, pinned to the latest version this motabhai knows.

  Background:
    Given an empty directory

  Scenario: A new site is created
    When I run "new mysite" in the site
    Then the command succeeds
    And the output says "created mysite"
    And the file "mysite/motabhai.toml" contains 'name = "mysite"'
    And the file "mysite/.gitignore" contains "/public/"
    And the file "mysite/.gitignore" contains "/.motabhai/"
    And the file "mysite/models/page.toml" exists
    And the file "mysite/templates/layout.html" exists
    And the file "mysite/content/index.md" exists

  Scenario: The new site checks and builds
    When I run "new mysite" in the site
    And I run "check --project mysite" in the site
    Then the command succeeds
    When I run "build --project mysite" in the site
    Then the command succeeds
    And the file "mysite/public/index.html" contains "<!doctype html>"
    And the file "mysite/public/blog/hello-world/index.html" exists
    And the file "mysite/public/css/main.{hash}.css" exists

  Scenario: A new site with Tailwind CSS
    Given Tailwind CSS 4.3.5 is on the PATH
    When I run "new mysite --tailwind" in the site
    Then the command succeeds
    And the file "mysite/motabhai.toml" contains "[tailwind]"
    And the file "mysite/motabhai.toml" contains 'version = "4.3.5"'
    And the file "mysite/assets/css/main.css" contains '@import "tailwindcss";'
    And the file "mysite/templates/layout.html" contains 'class="mx-auto max-w-2xl'
    When I run "build --project mysite" in the site
    Then the command succeeds
    And the file "mysite/public/css/main.{hash}.css" exists
    And the file "mysite/public/index.html" contains "<!doctype html>"

  Scenario: The site name comes from the directory name
    When I run "new My-Blog" in the site
    Then the command succeeds
    And the file "My-Blog/motabhai.toml" contains 'name = "My-Blog"'

  Scenario: An existing empty directory can be used
    Given the directory "mysite"
    When I run "new mysite" in the site
    Then the command succeeds

  Scenario: A directory that is not empty is refused
    Given the file "mysite/notes.txt":
      """
      Keep me.
      """
    When I run "new mysite" in the site
    Then the command fails
    And the error output says "motabhai::new::not_empty"
    And there is no file "mysite/motabhai.toml"
