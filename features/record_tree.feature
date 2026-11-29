Feature: The record tree
  Loaded records form a tree that mirrors `content/`: each record has a
  parent, children, siblings and attachments.

  Rule: The fixture site loads into the expected tree

    Background:
      Given the fixture site "site"
      And the site has been loaded

    Scenario: Records and models are counted
      Then the site has 3 models
      And the site has 7 records

    Scenario: Parents and children follow the directories
      Then the record "/" has no parent
      And the parent of "/blog" is "/"
      And the parent of "/blog/first-post" is "/blog"
      And the directories under "/" are, in order:
        | /about |
        | /blog  |
      And the directories under "/blog" are, in order:
        | /blog/draft       |
        | /blog/first-post  |
        | /blog/second-post |
        | /blog/unlisted    |

    Scenario: Fields are read from front matter, the body and defaults
      Then the record "/blog/first-post" has title = "First post"
      And the record "/blog/first-post" has pub_date = 2026-11-29
      And the record "/blog/first-post" has tags = ["rust", "cms"]
      And the record "/blog/first-post" has featured = false
      And the record "/blog/first-post" has category = "tech"
      And the record "/blog/first-post" has the Markdown body:
        """
        Markdown body goes here.
        """

    Scenario: Files beside index.md are attachments
      Then the record "/blog/first-post" has the attachments:
        | id       | path                       | url                        |
        | hero.png | /blog/first-post/hero.png  | /blog/first-post/hero.png  |
      And the record "/blog" has no attachments

    Scenario: Siblings follow the parent's default order
      Then the previous sibling of "/blog/first-post" is "/blog/second-post"
      And "/blog/first-post" has no next sibling
      And the next sibling of "/blog/second-post" is "/blog/first-post"
      And "/blog/second-post" has no previous sibling

    Scenario: Records left out of their parent's listing have no siblings
      Then "/blog/draft" has no previous sibling
      And "/blog/draft" has no next sibling
      And "/" has no previous sibling

  Rule: Models decide what children and attachments a record may have

    Background:
      Given a new site
      And the empty file "models/page.toml"
      And the file "models/post.toml":
        """
        [children]
        enabled = false

        [attachments]
        enabled = false
        """
      And the file "models/list.toml":
        """
        [children]
        model = "post"
        allowed_models = ["post"]
        """
      And the empty file "content/index.md"
      And the file "content/list/index.md":
        """
        +++
        _model = "list"
        +++
        """

    Scenario: A child model must be allowed by the parent
      Given the file "content/list/wrong/index.md":
        """
        +++
        _model = "page"
        +++
        """
      When the site is loaded
      Then loading fails with the error "motabhai::content::model_not_allowed" at "content/list/wrong/index.md:2:10"

    Scenario: A record whose model forbids children cannot have any
      Given the empty file "content/list/post/index.md"
      And the empty file "content/list/post/child/index.md"
      When the site is loaded
      Then loading fails with the error "motabhai::content::children_not_allowed" at "content/list/post/child/index.md:1:1"

    Scenario: A record whose model forbids attachments cannot have any
      Given the empty file "content/list/post/index.md"
      And the file "content/list/post/photo.txt":
        """
        an attachment
        """
      When the site is loaded
      Then loading fails with the error "motabhai::content::attachments_not_allowed" at "content/list/post/index.md:1:1"

    Scenario: Dotfiles and other-language files are not attachments
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"

        [alternatives.de]
        """
      And the empty file "content/list/post/index.md"
      And the empty file "content/list/post/.gitkeep"
      And the empty file "content/list/post/index.de.md"
      When the site is loaded
      Then the record "/list/post" has no attachments

  Rule: Hidden records hide everything beneath them

    Scenario: Hidden comes from the parent, then _hidden, then the parent model
      Given a new site
      And the file "models/page.toml":
        """
        [children]
        hidden = true
        """
      And the empty file "models/open.toml"
      And the empty file "content/index.md"
      And the file "content/a/index.md":
        """
        +++
        _model = "open"
        +++
        """
      And the file "content/a/b/index.md":
        """
        +++
        _model = "open"
        _hidden = false
        +++
        """
      And the file "content/c/index.md":
        """
        +++
        _hidden = false
        +++
        """
      When the site is loaded
      Then the record "/" has _hidden = false
      And the record "/a" has _hidden = true
      And the record "/a/b" has _hidden = true
      And the record "/c" has _hidden = false
