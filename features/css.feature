Feature: Stylesheets
  Every `.css` file in `assets/` is processed with Lightning CSS: its
  `@import`s are bundled into it, newer syntax such as nesting is rewritten
  and vendor prefixes are added for the browsers `[css]` names, and the
  result is minified. Files whose name starts with `_` are partials, built
  only into the stylesheets that import them. Built stylesheets get a hash
  of their content in their name, which `asseturl` links to.

  Background:
    Given a new site
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"
      """
    And the file "templates/page.html":
      """
      <link rel="stylesheet" href="{{ 'css/main.css'|asseturl }}">
      """
    And the empty file "content/index.md"

  Rule: Stylesheets are bundled and minified

    Background:
      Given the file "motabhai.toml":
        """
        [project]
        name = "Styles"

        [css]
        fingerprint = false
        """

    Scenario: Imports are bundled, and partials are not built alone
      Given the file "assets/css/main.css":
        """
        @import "_base.css";
        @import "../vendor/reset.css";

        main {
          color: red;
        }
        """
      And the file "assets/css/_base.css":
        """
        body { margin: 0 }
        """
      And the file "assets/vendor/reset.css":
        """
        * { box-sizing: border-box }
        """
      When the site is built
      Then building succeeds
      And the built file "css/main.css" is:
        """
        body{margin:0}*{box-sizing:border-box}main{color:red}
        """
      And there is no built file "css/_base.css"
      And the built file "vendor/reset.css" is:
        """
        *{box-sizing:border-box}
        """

    Scenario: An import of a URL is kept
      Given the file "assets/css/main.css":
        """
        @import "https://fonts.example.com/inter.css";
        main { color: red }
        """
      When the site is built
      Then the built file "css/main.css" is:
        """
        @import "https://fonts.example.com/inter.css";main{color:red}
        """

    Scenario: Minifying can be turned off
      Given the file "motabhai.toml":
        """
        [project]
        name = "Styles"

        [css]
        fingerprint = false
        minify = false
        """
      And the file "assets/css/main.css":
        """
        main { color: #ff0000; margin: 0px }
        """
      When the site is built
      Then the built file "css/main.css" is:
        """
        main {
          color: red;
          margin: 0;
        }
        """

    Scenario: Other assets are copied as they are
      Given the empty file "assets/css/main.css"
      And the file "assets/js/site.js":
        """
        console.log( "hello" );
        """
      And the file "assets/_redirects":
        """
        /old /new
        """
      When the site is built
      Then the built file "js/site.js" is a copy of "assets/js/site.js"
      And the built file "_redirects" is a copy of "assets/_redirects"

  Rule: Stylesheets are written for the browsers in `css.browsers`

    Scenario Outline: <feature> for <browsers>
      Given the file "motabhai.toml":
        """
        [project]
        name = "Styles"

        [css]
        fingerprint = false
        browsers = [<browsers>]
        """
      And the file "assets/css/main.css":
        """
        <source>
        """
      When the site is built
      Then the built file "css/main.css" is:
        """
        <built>
        """

      Examples:
        | feature                | browsers         | source                               | built                                                |
        | Nesting is kept        | "chrome 120"     | .card { &:hover { color: red } }     | .card{&:hover{color:red}}                            |
        | Nesting is rewritten   | "safari 15"      | .card { .title { color: red } }      | .card .title{color:red}                              |
        | Prefixes are added     | "safari 15"      | .card { user-select: none }          | .card{-webkit-user-select:none;user-select:none}     |
        | Prefixes are not added | "chrome 120"     | .card { user-select: none }          | .card{user-select:none}                              |

    Scenario: An unknown browser query is a config error
      Given the file "motabhai.toml":
        """
        [project]
        name = "Styles"

        [css]
        browsers = ["defaults", "netscape 4"]
        """
      When the project is opened
      Then opening fails with these errors:
        | code                               | location           |
        | motabhai::config::invalid_browsers | motabhai.toml:5:25 |

  Rule: Mistakes in stylesheets are errors with a location

    Scenario: A syntax error
      Given the file "assets/css/main.css":
        """
        main {
          color: red !importnt;
        }
        """
      When the site is built
      Then building fails with the error "motabhai::css::syntax" at "assets/css/main.css:2:14"

    Scenario: A syntax error in an imported file points into that file
      Given the file "assets/css/main.css":
        """
        @import "_base.css";
        """
      And the file "assets/css/_base.css":
        """
        body {
          margin: 0 !importnt;
        }
        """
      When the site is built
      Then building fails with the error "motabhai::css::syntax" at "assets/css/_base.css:2:13"

    Scenario: Importing a stylesheet that does not exist
      Given the file "assets/css/main.css":
        """
        @import "_missing.css";
        """
      When the site is built
      Then building fails with the error "motabhai::css::import" at "assets/css/main.css:1:1"

    Scenario: Importing from outside assets/
      Given the file "assets/css/main.css":
        """
        @import "../../templates/page.html";
        """
      When the site is built
      Then building fails with the error "motabhai::css::import" at "assets/css/main.css:1:1"

  Rule: Built stylesheets are fingerprinted

    Scenario: A stylesheet's name holds a hash of its content
      Given the file "assets/css/main.css":
        """
        main { color: red }
        """
      When the site is built
      Then building succeeds
      And the built files are:
        | css/main.{hash}.css |
        | index.html          |
      And the built file "index.html" contains "/css/main.{hash}.css"
      And the built file "css/main.{hash}.css" is:
        """
        main{color:red}
        """

    Scenario: The hash is of the built stylesheet, so changing an import changes it
      Given the file "assets/css/main.css":
        """
        @import "_colors.css";
        """
      And the file "assets/css/_colors.css":
        """
        main { color: red }
        """
      When the site is built
      And the file "assets/css/_colors.css" now contains:
        """
        main { color: blue }
        """
      And the site is built again
      Then these outputs were rebuilt:
        | css/main.{hash}.css |
        | index.html          |
      And these files were removed from the output:
        | css/main.{hash}.css |
      And the built file "css/main.{hash}.css" is:
        """
        main{color:#00f}
        """
      And the output is the same as a clean build

    Scenario: A change that builds the same stylesheet changes nothing else
      Given the file "assets/css/main.css":
        """
        main { color: red }
        """
      When the site is built
      And the file "assets/css/main.css" now contains:
        """
        /* Red. */
        main {
          color: #ff0000;
        }
        """
      And the site is built again
      Then these outputs were rebuilt:
        | css/main.{hash}.css |
      And nothing was removed from the output

    Scenario: Other assets keep their names
      Given the file "templates/page.html":
        """
        {{ 'logo.svg'|asseturl }}
        """
      And the file "assets/logo.svg":
        """
        <svg/>
        """
      When the site is built
      Then the built file "index.html" is:
        """
        /logo.svg
        """

    Scenario: A partial cannot be linked to
      Given the file "templates/page.html":
        """
        {{ 'css/_base.css'|asseturl }}
        """
      And the file "assets/css/_base.css":
        """
        body { margin: 0 }
        """
      When the site is built
      Then building fails with the error "motabhai::template::missing_asset" at "templates/page.html:1:20"

    Scenario: A page records the URL it linked to, not the stylesheet's bytes
      Given the file "assets/css/main.css":
        """
        main { color: red }
        """
      When the site is built
      Then the inputs of "index.html" are:
        | asseturl css/main.css |
        | config                |
        | record /              |
        | template page.html    |
      And the inputs of "css/main.{hash}.css" are:
        | asset css/main.css |
        | config             |
