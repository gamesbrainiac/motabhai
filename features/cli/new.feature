Feature: motabhai new
  `motabhai new <path>` creates a starter site: a config, models for pages,
  a blog and projects, a menu, some content, and in `themes/` every theme
  motabhai ships with. The site uses the `plain` theme, or the one
  `--theme` names: `engineering-fantasy` has a sidebar beside the content,
  post cards, and the latest posts on the home page. The starter site
  checks and builds without changes with either, and deploys to GitHub
  Pages: it has a `[deploy.github-pages]` target and a GitHub Actions
  workflow that runs it, installing this version of motabhai. With
  `--tailwind`, it is styled with Tailwind CSS, pinned to the latest
  version this motabhai knows: its own templates and stylesheet replace
  the plain theme's.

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
    And the file "mysite/content/index.md" exists
    And there is no file "mysite/templates"
    And there is no file "mysite/assets"

  Scenario: A new site has every shipped theme installed, and uses the plain one
    When I run "new mysite" in the site
    Then the command succeeds
    And the file "mysite/motabhai.toml" contains 'theme = "plain"'
    And the file "mysite/themes/plain/templates/layout.html" exists
    And the file "mysite/themes/plain/assets/css/main.css" exists
    And the file "mysite/themes/engineering-fantasy/templates/layout.html" exists
    And the file "mysite/themes/engineering-fantasy/assets/css/main.css" exists

  Scenario: A new site builds with each shipped theme
    When I run "new mysite" in the site
    And I run "build --project mysite" in the site
    Then the command succeeds
    And the file "mysite/public/projects/example-project/index.html" contains "Visit the project"
    And the file "mysite/public/blog/tag/meta/index.html" contains "Posts tagged “meta”"
    And the file "mysite/public/index.html" contains '<a class="site-name" href="/">mysite</a>'
    When the file "mysite/motabhai.toml" now contains:
      """
      [project]
      name = "mysite"
      theme = "engineering-fantasy"
      """
    And I run "build --project mysite" in the site
    Then the command succeeds
    And the file "mysite/public/index.html" contains '<aside class="sidebar">'
    And the file "mysite/public/projects/example-project/index.html" contains "Visit the project"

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
    And the file "mysite/motabhai.toml" contains 'theme = "plain"'
    And the file "mysite/motabhai.toml" contains 'version = "4.3.5"'
    And the file "mysite/assets/css/main.css" contains '@import "tailwindcss";'
    And the file "mysite/templates/layout.html" contains 'class="mx-auto max-w-2xl'
    When I run "build --project mysite" in the site
    Then the command succeeds
    And the file "mysite/public/css/main.{hash}.css" exists
    And the file "mysite/public/index.html" contains "<!doctype html>"

  Scenario: A new site with the engineering-fantasy theme
    When I run "new mysite --theme engineering-fantasy" in the site
    Then the command succeeds
    And the file "mysite/motabhai.toml" contains 'theme = "engineering-fantasy"'
    And the file "mysite/themes/engineering-fantasy/assets/css/main.css" contains "--coral: #eb7260;"
    And the file "mysite/themes/engineering-fantasy/templates/layout.html" contains '<aside class="sidebar">'
    And the file "mysite/themes/engineering-fantasy/templates/card.html" exists
    And the file "mysite/motabhai.toml" contains 'name = "mysite"'
    When I run "check --project mysite" in the site
    Then the command succeeds
    When I run "build --project mysite" in the site
    Then the command succeeds
    And the file "mysite/public/css/main.{hash}.css" exists
    And the file "mysite/public/index.html" contains "Latest from the blog"
    And the file "mysite/public/index.html" contains '<h3><a href="/blog/hello-world/">Hello, world</a></h3>'
    And the file "mysite/public/blog/index.html" contains '<h3><a href="/blog/hello-world/">Hello, world</a></h3>'

  Scenario: The engineering-fantasy theme marks the current section in the sidebar
    When I run "new mysite --theme engineering-fantasy" in the site
    And I run "build --project mysite" in the site
    Then the command succeeds
    And the file "mysite/public/about/index.html" contains '<a href="/about/" aria-current="page"><svg'
    And the file "mysite/public/blog/hello-world/index.html" contains '<a href="/blog/" aria-current="true"><svg'

  Scenario: The engineering-fantasy theme can be switched between light and dark
    When I run "new mysite --theme engineering-fantasy" in the site
    And I run "build --project mysite" in the site
    Then the command succeeds
    And the file "mysite/themes/engineering-fantasy/assets/css/main.css" contains ':root[data-theme="dark"]'
    And the file "mysite/themes/engineering-fantasy/assets/css/main.css" contains ':root:not([data-theme="light"])'
    And the file "mysite/public/index.html" contains '<button class="theme-toggle" type="button" title="Dark mode" aria-label="Dark mode" aria-pressed="false" hidden>'
    And the file "mysite/public/index.html" contains 'localStorage.getItem("theme")'
    And the file "mysite/public/about/index.html" contains '<button class="theme-toggle" type="button" title="Dark mode" aria-label="Dark mode" aria-pressed="false" hidden>'

  Scenario: The engineering-fantasy theme numbers the lines of code
    When I run "new mysite --theme engineering-fantasy" in the site
    And I run "build --project mysite" in the site
    Then the command succeeds
    And the file "mysite/themes/engineering-fantasy/assets/css/main.css" contains ".line-numbers {"
    And the file "mysite/public/blog/hello-world/index.html" contains 'document.querySelectorAll("main pre")'
    And the file "mysite/public/blog/hello-world/index.html" contains 'numbers.className = "line-numbers"'

  Scenario: The engineering-fantasy theme's line numbers can be turned off
    When I run "new mysite --theme engineering-fantasy" in the site
    And I run "build --project mysite" in the site
    Then the command succeeds
    And the file "mysite/themes/engineering-fantasy/assets/css/main.css" contains '[data-line-numbers="off"] .line-numbers'
    And the file "mysite/public/blog/hello-world/index.html" contains 'iconButton("lines-toggle", "Line numbers", LINES)'
    And the file "mysite/public/blog/hello-world/index.html" contains 'localStorage.getItem("line-numbers")'

  Scenario: The engineering-fantasy theme has a button to copy each block of code
    When I run "new mysite --theme engineering-fantasy" in the site
    And I run "build --project mysite" in the site
    Then the command succeeds
    And the file "mysite/themes/engineering-fantasy/assets/css/main.css" contains ".code-buttons button {"
    And the file "mysite/public/blog/hello-world/index.html" contains 'iconButton("copy-code", "Copy", COPY)'
    And the file "mysite/public/blog/hello-world/index.html" contains "navigator.clipboard.writeText(code.textContent)"

  Scenario: The engineering-fantasy theme has a page for each tag, listing its posts
    When I run "new mysite --theme engineering-fantasy" in the site
    Then the file "mysite/models/blog.toml" contains "[tags]"
    And the file "mysite/themes/engineering-fantasy/templates/tag.html" exists
    When I run "check --project mysite" in the site
    Then the command succeeds
    When I run "build --project mysite" in the site
    Then the command succeeds
    And the file "mysite/public/blog/tag/meta/index.html" contains "Posts tagged “meta”"
    And the file "mysite/public/blog/tag/meta/index.html" contains '<h3><a href="/blog/hello-world/">Hello, world</a></h3>'
    And the file "mysite/public/blog/tag/meta/index.html" contains '<a href="/blog/" aria-current="true"><svg'

  Scenario: The tags of a post in the engineering-fantasy theme link to their tag pages
    When I run "new mysite --theme engineering-fantasy" in the site
    And I run "build --project mysite" in the site
    Then the command succeeds
    And the file "mysite/public/blog/hello-world/index.html" contains '<a class="badge" href="/blog/tag/meta/">meta</a>'
    And the file "mysite/public/blog/index.html" contains '<a class="badge" href="/blog/tag/meta/">meta</a>'
    And the file "mysite/public/index.html" contains '<a class="badge" href="/blog/tag/meta/">meta</a>'

  Scenario: The engineering-fantasy theme has a projects page
    When I run "new mysite --theme engineering-fantasy" in the site
    Then the file "mysite/models/project.toml" exists
    And the file "mysite/content/projects/example-project/index.md" contains 'link = "https://example.com/"'
    When I run "check --project mysite" in the site
    Then the command succeeds
    When I run "build --project mysite" in the site
    Then the command succeeds
    And the file "mysite/public/projects/index.html" contains '<h3><a href="/projects/example-project/">An example project</a></h3>'
    And the file "mysite/public/projects/example-project/index.html" contains '<a class="button outlined" href="https://example.com/">'
    And the file "mysite/public/projects/example-project/index.html" contains '<a href="/projects/" aria-current="true"><svg'

  Scenario: The engineering-fantasy theme's menu has an icon for each section
    When I run "new mysite --theme engineering-fantasy" in the site
    Then the file "mysite/databags/menu.toml" contains 'icon = "projects"'
    When I run "build --project mysite" in the site
    Then the command succeeds
    And the file "mysite/public/index.html" contains '<path d="M3 6h6l2 3h10v10H3z"/></svg>Projects</a>'
    And the file "mysite/public/index.html" contains '<path d="M3 11.5 12 4l9 7.5M5.5 10v10h13V10"/></svg>Home</a>'

  Scenario: A menu item of the engineering-fantasy theme without an icon gets a dot
    When I run "new mysite --theme engineering-fantasy" in the site
    And the file "mysite/databags/menu.toml" now contains:
      """
      [[items]]
      label = "Home"
      path = "/"
      """
    And I run "build --project mysite" in the site
    Then the command succeeds
    And the file "mysite/public/index.html" contains '<path d="M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z"/></svg>Home</a>'

  Scenario: A theme cannot be combined with Tailwind CSS
    When I run "new mysite --theme engineering-fantasy --tailwind" in the site
    Then the command fails
    And the error output says "cannot be used with"
    And there is no file "mysite/motabhai.toml"

  Scenario: An unknown theme is refused
    When I run "new mysite --theme nope" in the site
    Then the command fails
    And the error output says "possible values: plain, engineering-fantasy"
    And there is no file "mysite/motabhai.toml"

  Scenario: A new site can be deployed to GitHub Pages
    When I run "new mysite" in the site
    Then the file "mysite/motabhai.toml" contains "[deploy.github-pages]"
    And the file "mysite/.github/workflows/deploy.yml" contains "motabhai deploy github-pages"
    And the file "mysite/.github/workflows/deploy.yml" contains this motabhai's version

  Scenario: The deploy target of a new site pushes to its repository's origin
    Given an empty git repository "remote.git"
    When I run "new mysite" in the site
    And the site directory "mysite" is a git repository whose remote "origin" is "remote.git"
    And I run "deploy" in the site directory "mysite"
    Then the command succeeds
    And the file "index.html" on the branch "gh-pages" of "remote.git" contains "<!doctype html>"
    And the file ".nojekyll" on the branch "gh-pages" of "remote.git" contains ""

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
