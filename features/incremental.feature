Feature: Incremental builds
  Each build stores, for every output, the inputs it was made from and a
  content hash of each. The next build into the same directory redoes only
  the outputs that have an input whose hash changed, and removes the outputs
  whose source is gone, so the result is always what a clean build makes.

  Background:
    Given a new site
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"
      """
    And the file "templates/page.html":
      """
      {{ this.title }}
      """
    And the file "templates/about.html":
      """
      About: {{ this.title }}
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
      _template = "about.html"
      title = "About"
      +++
      """

  Rule: Only outputs with a changed input are rebuilt

    Scenario: The first build builds everything
      When the site is built
      Then these outputs were rebuilt:
        | about/index.html |
        | index.html       |

    Scenario: Building again with no changes rebuilds nothing
      When the site is built
      And the site is built again
      Then nothing was rebuilt
      And the output is the same as a clean build

    Scenario: Saving a file without changing it rebuilds nothing
      When the site is built
      And the file "content/about/index.md" now contains:
        """
        +++
        _template = "about.html"
        title = "About"
        +++
        """
      And the site is built again
      Then nothing was rebuilt

    Scenario: Editing a record rebuilds its page
      When the site is built
      And the file "content/about/index.md" now contains:
        """
        +++
        _template = "about.html"
        title = "About us"
        +++
        """
      And the site is built again
      Then these outputs were rebuilt:
        | about/index.html |
      And the built file "about/index.html" is:
        """
        About: About us
        """
      And the output is the same as a clean build

    Scenario: Editing a template rebuilds the pages that use it
      When the site is built
      And the file "templates/page.html" now contains:
        """
        <h1>{{ this.title }}</h1>
        """
      And the site is built again
      Then these outputs were rebuilt:
        | index.html |
      And the output is the same as a clean build

    Scenario: Editing a layout rebuilds every page that extends it
      Given the file "templates/layout.html":
        """
        {% block body %}{% endblock %}
        """
      And the file "templates/page.html":
        """
        {% extends "layout.html" %}{% block body %}{{ this.title }}{% endblock %}
        """
      When the site is built
      And the file "templates/layout.html" now contains:
        """
        <main>{% block body %}{% endblock %}</main>
        """
      And the site is built again
      Then these outputs were rebuilt:
        | index.html |
      And the output is the same as a clean build

    Scenario: Editing a databag rebuilds the pages that read it
      Given the file "templates/page.html":
        """
        {{ bag("menu").title }}
        """
      And the file "databags/menu.toml":
        """
        title = "Menu"
        """
      When the site is built
      And the file "databags/menu.toml" now contains:
        """
        title = "Navigation"
        """
      And the site is built again
      Then these outputs were rebuilt:
        | index.html |
      And the built file "index.html" is:
        """
        Navigation
        """

    Scenario: Editing the config rebuilds the pages that read it
      Given the file "templates/page.html":
        """
        {{ config.name }}
        """
      When the site is built
      And the file "motabhai.toml" now contains:
        """
        [project]
        name = "Renamed"
        """
      And the site is built again
      Then these outputs were rebuilt:
        | index.html |
      And the output is the same as a clean build

    Scenario: A change to the base path rebuilds every page with a link
      Given the file "templates/about.html":
        """
        <a href="{{ '/'|url }}">Home</a>
        """
      When the site is built
      And the file "motabhai.toml" now contains:
        """
        [project]
        name = "Test Site"
        url = "https://example.com/repo/"
        """
      And the site is built again
      Then these outputs were rebuilt:
        | about/index.html |
        | sitemap.xml      |
      And the built file "about/index.html" is:
        """
        <a href="/repo/">Home</a>
        """

    Scenario: Editing an asset copies it again, and nothing else
      Given the file "assets/js/site.js":
        """
        console.log(1);
        """
      When the site is built
      And the file "assets/js/site.js" now contains:
        """
        console.log(2);
        """
      And the site is built again
      Then these outputs were rebuilt:
        | js/site.js |
      And the built file "js/site.js" is a copy of "assets/js/site.js"

    Scenario: Editing an attachment copies it again, and nothing else
      Given the file "content/about/cv.txt":
        """
        version 1
        """
      When the site is built
      And the file "content/about/cv.txt" now contains:
        """
        version 2
        """
      And the site is built again
      Then these outputs were rebuilt:
        | about/cv.txt |
      And the built file "about/cv.txt" is a copy of "content/about/cv.txt"

    Scenario: Adding an attachment rebuilds its record's page
      When the site is built
      And the file "content/about/cv.txt" now contains:
        """
        new
        """
      And the site is built again
      Then these outputs were rebuilt:
        | about/cv.txt     |
        | about/index.html |

    Scenario: Editing a model rebuilds everything
      When the site is built
      And the file "models/page.toml" now contains:
        """
        [fields.title]
        type = "string"
        label = "Heading"
        """
      And the site is built again
      Then these outputs were rebuilt:
        | about/index.html |
        | index.html       |

    Scenario: An output deleted by hand is built again
      When the site is built
      And the built file "about/index.html" is removed
      And the site is built again
      Then these outputs were rebuilt:
        | about/index.html |
      And the output is the same as a clean build

  Rule: A page is rebuilt when what its queries return changes

    Background:
      Given the file "templates/page.html":
        """
        {% for child in this.children %}{{ child.title }} {% endfor %}
        """

    Scenario: Adding a child rebuilds the page that lists children
      When the site is built
      And the file "content/contact/index.md" now contains:
        """
        +++
        title = "Contact"
        +++
        """
      And the site is built again
      Then these outputs were rebuilt:
        | contact/index.html |
        | index.html         |
      And the built file "index.html" is:
        """
        About Contact
        """
      And the output is the same as a clean build

    Scenario: Removing a child rebuilds the listing and removes the child's page
      When the site is built
      And the directory "content/about" is removed
      And the site is built again
      Then these outputs were rebuilt:
        | index.html |
      And these files were removed from the output:
        | about/index.html |
      And the output is the same as a clean build

    Scenario: Hiding a child removes its page and rebuilds the listing
      When the site is built
      And the file "content/about/index.md" now contains:
        """
        +++
        _template = "about.html"
        _hidden = true
        title = "About"
        +++
        """
      And the site is built again
      Then these outputs were rebuilt:
        | index.html |
      And these files were removed from the output:
        | about/index.html |
      And the output is the same as a clean build

    Scenario: A page that only counts children is not rebuilt when a child is edited
      Given the file "templates/page.html":
        """
        {{ this.children.count() }}
        """
      When the site is built
      And the file "content/about/index.md" now contains:
        """
        +++
        _template = "about.html"
        title = "About us"
        +++
        """
      And the site is built again
      Then these outputs were rebuilt:
        | about/index.html |

    Scenario: A filtered query is rebuilt when a child starts to match
      Given the file "templates/page.html":
        """
        {% for child in this.children.filter(title="News").order_by("-title") %}{{ child._id }}{% endfor %}
        """
      When the site is built
      And the file "content/about/index.md" now contains:
        """
        +++
        _template = "about.html"
        title = "News"
        +++
        """
      And the site is built again
      Then these outputs were rebuilt:
        | about/index.html |
        | index.html       |
      And the built file "index.html" is:
        """
        about
        """

    Scenario: A page that looked for a missing record is rebuilt when it appears
      Given the file "templates/page.html":
        """
        {% set news = site.get("/news") %}{{ news.title if news else "no news" }}
        """
      When the site is built
      And the file "content/news/index.md" now contains:
        """
        +++
        title = "Big news"
        +++
        """
      And the site is built again
      Then these outputs were rebuilt:
        | index.html      |
        | news/index.html |
      And the built file "index.html" is:
        """
        Big news
        """

    Scenario: Changing a parent's slug moves its children and rebuilds links to them
      Given the file "templates/page.html":
        """
        <a href="{{ '/about/team'|url }}">Team</a>
        """
      And the file "content/about/team/index.md":
        """
        +++
        title = "Team"
        +++
        """
      When the site is built
      And the file "content/about/index.md" now contains:
        """
        +++
        _template = "about.html"
        _slug = "about-us"
        title = "About"
        +++
        """
      And the site is built again
      Then these outputs were rebuilt:
        | about-us/index.html      |
        | about-us/team/index.html |
        | index.html               |
      And these files were removed from the output:
        | about/index.html      |
        | about/team/index.html |
      And the output is the same as a clean build

  Rule: The output holds only what the build produces

    Scenario: Files no build made are removed
      When the site is built
      And the file "public/stale.html" now contains:
        """
        old
        """
      And the site is built again
      Then nothing was rebuilt
      And these files were removed from the output:
        | stale.html |

    Scenario: Removing an asset removes its copy
      Given the file "assets/js/site.js":
        """
        console.log(1);
        """
      When the site is built
      And the directory "assets/js" is removed
      And the site is built again
      Then nothing was rebuilt
      And these files were removed from the output:
        | js/site.js |
      And the output is the same as a clean build

  Rule: A failed build changes nothing

    Scenario: The output and state stay as they were after a failed build
      When the site is built
      And the file "templates/page.html" now contains:
        """
        {% if %}
        """
      And the site is built again
      Then building fails with the error "motabhai::template::syntax" at "templates/page.html:1:7"
      And the built file "index.html" is:
        """
        Home
        """

    Scenario: Undoing a change after a failed build rebuilds nothing
      When the site is built
      And the file "templates/page.html" now contains:
        """
        {% if %}
        """
      And the site is built again
      And the file "templates/page.html" now contains:
        """
        {{ this.title }}
        """
      And the site is built again
      Then nothing was rebuilt

    Scenario: Fixing a failed build rebuilds what changed
      When the site is built
      And the file "templates/page.html" now contains:
        """
        {% if %}
        """
      And the site is built again
      And the file "templates/page.html" now contains:
        """
        <h1>{{ this.title }}</h1>
        """
      And the site is built again
      Then these outputs were rebuilt:
        | index.html |
      And the output is the same as a clean build

  Rule: Build state is kept per output directory, and is only a cache

    Scenario: Building into another directory does not disturb the first
      When the site is built into "public"
      And the site is built into "dist"
      Then these outputs were rebuilt:
        | about/index.html |
        | index.html       |
      When the site is built into "public"
      Then nothing was rebuilt

    Scenario: A damaged state file makes the next build a full one
      When the site is built
      And the build state is damaged
      And the site is built again
      Then these outputs were rebuilt:
        | about/index.html |
        | index.html       |
      And the output is the same as a clean build

    Scenario: The output directory cannot be the state directory
      When the site is built into ".motabhai"
      Then building fails with the error "motabhai::build::unsafe_output" at ".motabhai"

  Rule: A large site rebuilds only the pages an edit affects

    Scenario: Editing one post of a 1,000-post blog rebuilds only the pages that show it
      Given a generated blog with 1000 posts
      When the site is built
      And the file "content/blog/post-0500/index.md" now contains:
        """
        +++
        title = "Post 500"
        pub_date = 2026-01-01
        +++

        An edited body.
        """
      And the site is built again
      Then these outputs were rebuilt:
        | blog/index.html           |
        | blog/post-0499/index.html |
        | blog/post-0500/index.html |
        | blog/post-0501/index.html |
      And the output is the same as a clean build
