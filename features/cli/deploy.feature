Feature: motabhai deploy
  `motabhai deploy <target>` builds the site, running its hooks, and then
  publishes the output to a target that `motabhai.toml` declares as a
  `[deploy.<target>]` table. The name can be left out when the site has
  only one target. A target's `type` is `github-pages`, `rsync` or `s3`.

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
    And the file "content/about/index.md":
      """
      +++
      title = "About"
      +++
      """

  Rule: A target is chosen by name

    Scenario: The only target is used when none is named
      Given an empty git repository "remote.git"
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.pages]
        type = "github-pages"
        remote = "remote.git"
        """
      When I run "deploy" in the site
      Then the command succeeds
      And the output says "built 2 pages"
      And the output says "deployed to pages: pushed a new commit to gh-pages"

    Scenario: A target must be named when there are several
      Given the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.pages]
        type = "github-pages"

        [deploy.server]
        type = "rsync"
        target = "server/www"
        """
      When I run "deploy" in the site
      Then the command fails
      And the error output says "motabhai::deploy::no_target"
      And the error output says "pages, server"
      And the error output says "motabhai deploy <name>"
      And there is no file "public/index.html"

    Scenario: A site without targets cannot be deployed
      When I run "deploy" in the site
      Then the command fails
      And the error output says "motabhai::deploy::no_target"

    Scenario: An unknown target is refused before building
      Given the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.pages]
        type = "github-pages"
        """
      When I run "deploy staging" in the site
      Then the command fails
      And the error output says "motabhai::deploy::unknown_target"
      And the error output says "pages"
      And there is no file "public/index.html"

    Scenario: A site that does not build is not deployed
      Given an empty git repository "remote.git"
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.pages]
        type = "github-pages"
        remote = "remote.git"
        """
      And the file "templates/page.html":
        """
        {{ this.missing.field }}
        """
      When I run "deploy pages" in the site
      Then the command fails
      And the error output says "motabhai::template::"
      And there is no branch "gh-pages" in "remote.git"

    Scenario: The site can be built into another directory first
      Given the directory "server/www"
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.server]
        type = "rsync"
        target = "server/www"
        """
      When I run "deploy server --output elsewhere" in the site
      Then the command succeeds
      And the file "elsewhere/index.html" exists
      And the file "server/www/index.html" contains "<h1>Home</h1>"

  Rule: GitHub Pages: the output becomes a commit on the gh-pages branch

    Background:
      Given an empty git repository "remote.git"
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.pages]
        type = "github-pages"
        remote = "remote.git"
        """

    Scenario: The output is pushed with a .nojekyll file
      When I run "deploy pages" in the site
      Then the command succeeds
      And the branch "gh-pages" of "remote.git" has the files:
        | .nojekyll        |
        | about/index.html |
        | index.html       |
      And the file "index.html" on the branch "gh-pages" of "remote.git" contains "<h1>Home</h1>"
      And the branch "gh-pages" of "remote.git" has 1 commit

    Scenario: Each deploy adds a commit on top of the branch
      When I run "deploy pages" in the site
      And the directory "content/about" is removed
      And I run "deploy pages" in the site
      Then the command succeeds
      And the branch "gh-pages" of "remote.git" has 2 commits
      And the branch "gh-pages" of "remote.git" has the files:
        | .nojekyll  |
        | index.html |

    Scenario: An unchanged site pushes nothing
      When I run "deploy pages" in the site
      And I run "deploy pages" in the site
      Then the command succeeds
      And the output says "deployed to pages: gh-pages is already up to date"
      And the branch "gh-pages" of "remote.git" has 1 commit

    Scenario: Commits made on the branch elsewhere are kept
      When I run "deploy pages" in the site
      And someone else pushes the file "extra.txt" to the branch "gh-pages" of "remote.git"
      And the file "content/index.md" now contains:
        """
        +++
        title = "New home"
        +++
        """
      And I run "deploy pages" in the site
      Then the command succeeds
      And the branch "gh-pages" of "remote.git" has 3 commits
      And the file "index.html" on the branch "gh-pages" of "remote.git" contains "<h1>New home</h1>"

    Scenario: A custom domain gets a CNAME file
      Given the file "motabhai.toml":
        """
        [project]
        name = "Site"
        url = "https://www.example.com/"

        [deploy.pages]
        type = "github-pages"
        remote = "remote.git"
        cname = "www.example.com"
        """
      When I run "deploy pages" in the site
      Then the command succeeds
      And the file "CNAME" on the branch "gh-pages" of "remote.git" contains "www.example.com"

    Scenario: The branch can be chosen
      Given the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.pages]
        type = "github-pages"
        remote = "remote.git"
        branch = "site"
        """
      When I run "deploy pages" in the site
      Then the command succeeds
      And the output says "pushed a new commit to site"
      And the file "index.html" on the branch "site" of "remote.git" contains "<h1>Home</h1>"
      And there is no branch "gh-pages" in "remote.git"

    Scenario: The remote can be a remote of the site's repository
      Given the site is a git repository whose remote "origin" is "remote.git"
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.pages]
        type = "github-pages"
        """
      When I run "deploy pages" in the site
      Then the command succeeds
      And the file "index.html" on the branch "gh-pages" of "remote.git" contains "<h1>Home</h1>"
      And there is no branch "gh-pages" in "."

    Scenario: The default remote outside a repository is an error
      Given the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.pages]
        type = "github-pages"
        """
      When I run "deploy pages" in the site
      Then the command fails
      And the error output says "motabhai::deploy::failed"
      And the error output says "origin"

    Scenario: A remote that is not a repository is an error
      Given the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.pages]
        type = "github-pages"
        remote = "nowhere.git"
        """
      When I run "deploy pages" in the site
      Then the command fails
      And the error output says "motabhai::deploy::failed"

  Rule: rsync: the output is copied to a directory, here or on a server

    Scenario: The output is copied to the target
      Given the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.server]
        type = "rsync"
        target = "server/www"
        """
      And the directory "server/www"
      When I run "deploy server" in the site
      Then the command succeeds
      And the output says "deployed to server: synced with rsync"
      And the file "server/www/index.html" contains "<h1>Home</h1>"
      And the file "server/www/about/index.html" contains "<h1>About</h1>"

    Scenario: Files the build no longer has are removed from the target
      Given the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.server]
        type = "rsync"
        target = "server/www"
        """
      And the file "server/www/old.html":
        """
        Old.
        """
      When I run "deploy server" in the site
      Then the command succeeds
      And there is no file "server/www/old.html"

    Scenario: Files can be kept on the target
      Given the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.server]
        type = "rsync"
        target = "server/www"
        delete = false
        """
      And the file "server/www/old.html":
        """
        Old.
        """
      When I run "deploy server" in the site
      Then the command succeeds
      And the file "server/www/old.html" exists

    Scenario: rsync gets extra arguments
      Given the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.server]
        type = "rsync"
        target = "server/www"
        args = ["--exclude=about"]
        """
      And the directory "server/www"
      When I run "deploy server" in the site
      Then the command succeeds
      And the file "server/www/index.html" exists
      And there is no file "server/www/about/index.html"

    Scenario: Without rsync on the PATH the deploy fails clearly
      Given the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.server]
        type = "rsync"
        target = "server/www"
        """
      And rsync is not on the PATH
      When I run "deploy server" in the site
      Then the command fails
      And the error output says "motabhai::deploy::missing_tool"

  Rule: S3: changed files are uploaded to a bucket, and stale ones deleted

    Background:
      Given a local S3 server with the bucket "site"
      And the S3 credentials are set

    Scenario: Every file is uploaded with its content type
      Given the file "content/notes.txt":
        """
        Notes.
        """
      And the deploy target "bucket" uses the bucket "site" on the local S3 server
      When I run "deploy bucket" in the site
      Then the command succeeds
      And the output says "deployed to bucket: 3 uploaded, 0 deleted, 0 unchanged"
      And the bucket "site" has the objects:
        | key              | content_type              |
        | about/index.html | text/html; charset=utf-8  |
        | index.html       | text/html; charset=utf-8  |
        | notes.txt        | text/plain; charset=utf-8 |
      And the object "index.html" in the bucket "site" contains "<h1>Home</h1>"

    Scenario: Only changed files are uploaded again
      Given the deploy target "bucket" uses the bucket "site" on the local S3 server
      When I run "deploy bucket" in the site
      And the file "content/about/index.md" now contains:
        """
        +++
        title = "About us"
        +++
        """
      And I run "deploy bucket" in the site
      Then the command succeeds
      And the output says "deployed to bucket: 1 uploaded, 0 deleted, 1 unchanged"
      And the object "about/index.html" in the bucket "site" contains "<h1>About us</h1>"

    Scenario: Objects the build no longer has are deleted
      Given the bucket "site" has the object "old.html"
      And the bucket "site" has the object "older.html"
      And the bucket "site" has the object "oldest.html"
      And the deploy target "bucket" uses the bucket "site" on the local S3 server
      When I run "deploy bucket" in the site
      Then the command succeeds
      And the output says "deployed to bucket: 2 uploaded, 3 deleted, 0 unchanged"
      And the bucket "site" has the objects:
        | key              | content_type             |
        | about/index.html | text/html; charset=utf-8 |
        | index.html       | text/html; charset=utf-8 |

    Scenario: Objects can be kept
      Given the bucket "site" has the object "old.html"
      And the deploy target "bucket" uses the bucket "site" on the local S3 server with:
        """
        delete = false
        """
      When I run "deploy bucket" in the site
      Then the command succeeds
      And the output says "deployed to bucket: 2 uploaded, 0 deleted, 0 unchanged"
      And the bucket "site" has the object "old.html"

    Scenario: A prefix keeps the site in part of the bucket
      Given the bucket "site" has the object "other/keep.html"
      And the deploy target "bucket" uses the bucket "site" on the local S3 server with:
        """
        prefix = "www"
        """
      When I run "deploy bucket" in the site
      Then the command succeeds
      And the bucket "site" has the objects:
        | key                  | content_type             |
        | other/keep.html      | text/html; charset=utf-8 |
        | www/about/index.html | text/html; charset=utf-8 |
        | www/index.html       | text/html; charset=utf-8 |

    Scenario: File names are encoded in requests
      Given the file "content/my notes+draft.txt":
        """
        Notes.
        """
      And the deploy target "bucket" uses the bucket "site" on the local S3 server
      When I run "deploy bucket" in the site
      Then the command succeeds
      And the object "my notes+draft.txt" in the bucket "site" contains "Notes."

    Scenario: Missing credentials are reported before building
      Given the S3 credentials are not set
      And the deploy target "bucket" uses the bucket "site" on the local S3 server
      When I run "deploy bucket" in the site
      Then the command fails
      And the error output says "motabhai::deploy::credentials"
      And the error output says "AWS_ACCESS_KEY_ID"
      And there is no file "public/index.html"

    Scenario: A request the server refuses fails the deploy
      Given the S3 credentials are wrong
      And the deploy target "bucket" uses the bucket "site" on the local S3 server
      When I run "deploy bucket" in the site
      Then the command fails
      And the error output says "motabhai::deploy::failed"
      And the error output says "InvalidAccessKeyId"

    Scenario: A bucket that does not exist fails the deploy
      Given the deploy target "bucket" uses the bucket "missing" on the local S3 server
      When I run "deploy bucket" in the site
      Then the command fails
      And the error output says "NoSuchBucket"
