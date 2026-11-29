Feature: Tailwind CSS
  A `[tailwind]` table in `motabhai.toml` pins a Tailwind CSS version and
  names the stylesheet in `assets/` that Tailwind compiles (`css/main.css`
  unless `input` says otherwise). Tailwind scans `templates/` and `content/`
  for class names, and its output goes through the same processing and
  fingerprinting as every other stylesheet.

  The standalone `tailwindcss` executable is used from the PATH if it is
  the pinned version, then from a per-user cache, and is otherwise
  downloaded into the cache and checked against its published checksum.
  These scenarios use a stand-in for it, and never the network.

  Background:
    Given a new site
    And the file "motabhai.toml":
      """
      [project]
      name = "Tailwind"

      [tailwind]
      version = "4.3.5"
      """
    And the file "models/page.toml":
      """
      [fields.body]
      type = "markdown"
      body = true
      """
    And the file "templates/page.html":
      """
      <link rel="stylesheet" href="{{ 'css/main.css'|asseturl }}">
      <main class="mx-auto font-bold">{{ this.body }}</main>
      """
    And the file "content/index.md":
      """
      Hello <span class="text-accent">there</span>.
      """
    And the file "assets/css/main.css":
      """
      @import "tailwindcss";
      body { margin: 0 }
      """

  Rule: `[tailwind]` is checked when the project is opened

    Scenario Outline: The version <version> is refused
      Given the file "motabhai.toml":
        """
        [project]
        name = "Tailwind"

        [tailwind]
        version = "<version>"
        """
      When the project is opened
      Then opening fails with these errors:
        | code                                       | location           |
        | motabhai::config::invalid_tailwind_version | motabhai.toml:5:11 |

      Examples:
        | version |
        | 4       |
        | latest  |
        | v4.3.5  |
        | 3.4.17  |
        | 4.3.x   |
        | 4.0.0-  |

    Scenario Outline: The input <input> is refused
      Given the file "motabhai.toml":
        """
        [project]
        name = "Tailwind"

        [tailwind]
        version = "4.3.5"
        input = "<input>"
        """
      When the project is opened
      Then opening fails with these errors:
        | code                                     | location         |
        | motabhai::config::invalid_tailwind_input | motabhai.toml:6:9 |

      Examples:
        | input          |
        | css/main.scss  |
        | ../main.css    |
        | css//main.css  |

    Scenario: The version is required
      Given the file "motabhai.toml":
        """
        [project]
        name = "Tailwind"

        [tailwind]
        input = "css/site.css"
        """
      When the project is opened
      Then opening fails with the error "motabhai::toml"

    Scenario: A missing input is a build error
      Given Tailwind CSS 4.3.5 is on the PATH
      When the file "assets/css/main.css" is removed
      And the site is built
      Then building fails with the error "motabhai::tailwind::missing_input" at "assets/css/main.css"

  Rule: Tailwind compiles the input with the classes the site uses

    Background:
      Given Tailwind CSS 4.3.5 is on the PATH

    Scenario: Classes in templates and content produce CSS
      When the site is built
      Then building succeeds
      And the built files are:
        | css/main.{hash}.css |
        | index.html          |
      And the built file "index.html" contains "/css/main.{hash}.css"
      And the built file "css/main.{hash}.css" contains "body{margin:0}"
      And the built file "css/main.{hash}.css" contains ".mx-auto"
      And the built file "css/main.{hash}.css" contains ".font-bold"
      And the built file "css/main.{hash}.css" contains ".text-accent"
      And the inputs of "css/main.{hash}.css" are:
        | asset css/main.css  |
        | config              |
        | directory content   |
        | directory templates |

    Scenario: Tailwind reads a generated input that adds the sources
      When the site is built
      Then the file ".motabhai/tailwind/input.css" contains '@import "../../assets/css/main.css";'
      And the file ".motabhai/tailwind/input.css" contains '@source "../../templates";'
      And the file ".motabhai/tailwind/input.css" contains '@source "../../content";'

    Scenario: Another input can be named
      Given the file "motabhai.toml":
        """
        [project]
        name = "Tailwind"

        [tailwind]
        version = "4.3.5"
        input = "styles/site.css"
        """
      And the file "assets/styles/site.css":
        """
        @import "tailwindcss";
        """
      And the file "assets/css/main.css":
        """
        body { margin: 0 }
        """
      And the file "templates/page.html":
        """
        {{ 'styles/site.css'|asseturl }} {{ 'css/main.css'|asseturl }}
        """
      When the site is built
      Then building succeeds
      And the built file "styles/site.{hash}.css" contains ".text-accent"
      And the built file "css/main.{hash}.css" is:
        """
        body{margin:0}
        """

    Scenario: An error from Tailwind fails the build
      Given the file "assets/css/main.css":
        """
        @import "tailwindcss";
        @fail;
        """
      When the site is built
      Then building fails with the error "motabhai::tailwind::failed"

    Scenario: The output is minified and fingerprinted like any stylesheet
      Given the file "motabhai.toml":
        """
        [project]
        name = "Tailwind"

        [css]
        fingerprint = false
        minify = false

        [tailwind]
        version = "4.3.5"
        """
      When the site is built
      Then the built file "css/main.css" contains ".text-accent {"

  Rule: The pinned version is found, or downloaded once

    Scenario: A Tailwind of another version on the PATH is not used
      Given Tailwind CSS 4.0.0 is on the PATH
      When the site is built
      Then building fails with the error "motabhai::tailwind::unavailable"

    Scenario: The pinned version is downloaded into the cache
      Given Tailwind CSS 4.3.5 can be downloaded
      When the site is built
      Then building succeeds
      And Tailwind CSS 4.3.5 is in the cache
      And the built file "css/main.{hash}.css" contains ".text-accent"

    Scenario: A cached Tailwind is used with no network
      Given Tailwind CSS 4.3.5 is in the cache
      When the site is built
      Then building succeeds
      And Tailwind CSS ran 1 time

    Scenario: A download that does not match its checksum is refused and not kept
      Given Tailwind CSS 4.3.5 can be downloaded with the wrong checksum
      When the site is built
      Then building fails with the error "motabhai::tailwind::checksum"
      And the cache is empty

    Scenario: Without the network or a copy, the build fails clearly
      When the site is built
      Then building fails with the error "motabhai::tailwind::unavailable"
      And the cache is empty

    Scenario: A version the mirror does not have cannot be downloaded
      Given Tailwind CSS 4.2.0 can be downloaded
      And the file "motabhai.toml":
        """
        [project]
        name = "Tailwind"

        [tailwind]
        version = "4.3.5"
        """
      When the site is built
      Then building fails with the error "motabhai::tailwind::unavailable"

  Rule: Tailwind runs again only when what it reads changes

    Background:
      Given Tailwind CSS 4.3.5 is on the PATH
      And the file "content/about/index.md":
        """
        About us.
        """

    Scenario: Building again does not run Tailwind
      When the site is built
      And the site is built again
      Then nothing was rebuilt
      And Tailwind CSS ran 1 time

    Scenario: Editing content runs Tailwind, and the same CSS changes nothing else
      When the site is built
      And the file "content/about/index.md" now contains:
        """
        About all of us.
        """
      And the site is built again
      Then Tailwind CSS ran 2 times
      And these outputs were rebuilt:
        | about/index.html    |
        | css/main.{hash}.css |
      And nothing was removed from the output

    Scenario: A new class in content changes the stylesheet and every page that links it
      When the site is built
      And the file "content/about/index.md" now contains:
        """
        About <em class="italic">us</em>.
        """
      And the site is built again
      Then these outputs were rebuilt:
        | about/index.html    |
        | css/main.{hash}.css |
        | index.html          |
      And these files were removed from the output:
        | css/main.{hash}.css |
      And the built file "css/main.{hash}.css" contains ".italic"
      And the output is the same as a clean build

    Scenario: Editing an asset Tailwind does not read does not run it
      Given the file "assets/robots.txt":
        """
        User-agent: *
        """
      When the site is built
      And the file "assets/robots.txt" now contains:
        """
        User-agent: motabhai
        """
      And the site is built again
      Then these outputs were rebuilt:
        | robots.txt |
      And Tailwind CSS ran 1 time
