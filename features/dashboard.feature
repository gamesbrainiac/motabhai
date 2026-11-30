Feature: The admin dashboard, build status and deploys
  `/admin/` is the dashboard: how the last build went, counts of pages,
  recently changed and hidden pages, the files git sees changed, and the
  deploy targets. The Pages screen is at `/admin/pages`. `/admin/events`
  streams the build status to the indicator in the top bar.
  `POST /admin/deploy?target=<name>` runs `motabhai deploy <name>` in the
  project, and `/admin/deploy` shows its output until it ends.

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
    And the file "content/secret/index.md":
      """
      +++
      title = "Secret"
      _hidden = true
      +++
      """

  Rule: The dashboard sums up the site

    Scenario: The dashboard is the admin's first screen, and the pages have moved
      When the server is started in the site
      And I request "/admin/"
      Then the response status is 200
      And the response contains '<h1>Dashboard</h1>'
      And the response contains '<a href="/admin/" aria-current="page"'
      And the response contains '<a href="/admin/pages"'
      And the response does not contain "data-pages-table"
      When I request "/admin/pages"
      Then the response status is 200
      And the response contains '<table class="pages" data-pages-table>'
      And the response contains '<a href="/admin/pages" aria-current="page"'

    Scenario: The palette leads to the dashboard and the pages
      When the server is started in the site
      And I request "/admin/search?q=dashboard"
      Then the response contains 'href="/admin/"'
      When I request "/admin/search?q=pages"
      Then the response contains 'href="/admin/pages"'

    Scenario: The dashboard counts the pages and the hidden ones
      When the server is started in the site
      And I request "/admin/"
      Then the response contains '<dd data-stat="pages">3</dd>'
      And the response contains '<dd data-stat="hidden">1</dd>'
      And the response does not contain 'data-stat="missing-'

    Scenario: The dashboard counts the translations each language is missing
      Given the file "motabhai.toml":
        """
        [project]
        name = "Site"
        language = "en"

        [alternatives.en]
        name = "English"

        [alternatives.de]
        name = "Deutsch"

        [alternatives.fr]
        name = "Français"
        """
      And the file "content/about/index.de.md":
        """
        +++
        title = "Über uns"
        +++
        """
      When the server is started in the site
      And I request "/admin/"
      Then the response contains '<dd data-stat="missing-de">2</dd>'
      And the response contains '<dd data-stat="missing-fr">3</dd>'
      And the response does not contain 'data-stat="missing-en"'

    Scenario: The dashboard lists the most recently changed pages first
      Given the file "content/index.md" was last changed 10 minutes ago
      And the file "content/about/index.md" was last changed 1 minute ago
      And the file "content/secret/index.md" was last changed 5 minutes ago
      When the server is started in the site
      And I request "/admin/"
      Then the response contains '<a href="/admin/edit?key=/about" data-recent>About</a>'
      And the response lists 'data-recent>About' before 'data-recent>Secret'
      And the response lists 'data-recent>Secret' before 'data-recent>Home'

    Scenario: The dashboard lists the hidden pages
      When the server is started in the site
      And I request "/admin/"
      Then the response contains '<a href="/admin/edit?key=/secret" data-hidden-page>Secret</a>'
      And the response does not contain 'data-hidden-page>About'

  Rule: The build status is shown and streamed

    Scenario: The dashboard shows how the last build went
      When the server is started in the site
      Then requesting "/admin/" soon gives 'data-build-state="built"'
      And the response contains "2 rebuilt"
      And the response contains 'href="/admin/#build"'

    Scenario: The dashboard shows a failed build's report
      Given the file "templates/page.html":
        """
        {{ this.missing.field }}
        """
      When the server is started in the site
      Then requesting "/admin/" soon gives 'data-build-state="failed"'
      And the response contains "motabhai::template::"
      And the response contains "Build failed"

    Scenario: The status stream follows a failing build and its fix
      When the server is started in the site
      And I listen for build status events
      Then a build status event soon says '"state":"built"'
      When the file "templates/page.html" now contains:
        """
        {{ this.missing.field }}
        """
      Then a build status event soon says '"state":"failed"'
      And the build status events say "motabhai::template::"
      When the file "templates/page.html" now contains:
        """
        <h1>{{ this.title }}</h1>
        """
      Then a build status event soon says '"state":"built"'

    Scenario: A request from another host cannot read the stream
      When the server is started in the site
      And I request "/admin/events" with the host "evil.example:5000"
      Then the response status is 403

  Rule: The changes panel shows what git sees, and only reads

    Scenario: In a repository the panel lists the changed site files
      Given the site is a git repository with everything committed as "Start the site"
      And the file "content/about/index.md":
        """
        +++
        title = "About us"
        +++
        """
      And the file "content/news/index.md":
        """
        +++
        title = "News"
        +++
        """
      And the file "notes.txt":
        """
        Not part of the site.
        """
      When the server is started in the site
      And I request "/admin/"
      Then the response contains "data-changes"
      And the response contains "<code>main</code>"
      And the response contains "Start the site"
      And the response contains '<a href="/admin/edit?key=/about">content/about/index.md</a>'
      And the response contains '<a href="/admin/edit?key=/news">content/news/index.md</a>'
      And the response does not contain "notes.txt"
      And the response does not contain "public/"

    Scenario: A repository without changes says so
      Given the site is a git repository with everything committed as "Start the site"
      When the server is started in the site
      And I request "/admin/"
      Then the response contains "data-changes"
      And the response contains "No uncommitted changes to the site."

    Scenario: Outside a repository there is no changes panel
      When the server is started in the site
      And I request "/admin/"
      Then the response status is 200
      And the response does not contain "data-changes"

    Scenario: Without git there is no changes panel
      Given the site is a git repository with everything committed as "Start the site"
      And git is not on the PATH
      When the server is started in the site
      And I request "/admin/"
      Then the response status is 200
      And the response does not contain "data-changes"

  Rule: The deploy panel lists the targets, without their secrets

    Scenario: Each target is listed with its type and destination
      Given the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.server]
        type = "rsync"
        target = "me@example.com:/var/www/site"

        [deploy.pages]
        type = "github-pages"
        remote = "https://someone:hunter2@example.com/site.git"
        branch = "live"

        [deploy.bucket]
        type = "s3"
        bucket = "www.example.com"
        prefix = "blog/"
        """
      When the server is started in the site
      And I request "/admin/"
      Then the response contains 'data-deploy-target="server"'
      And the response contains "me@example.com:/var/www/site"
      And the response contains "https://example.com/site.git, branch live"
      And the response contains "s3://www.example.com/blog/"
      And the response contains 'aria-label="Deploy to pages"'
      And the response does not contain "hunter2"

    Scenario: Credentials in the environment never reach the page
      Given a local S3 server with the bucket "site"
      And the S3 credentials are set
      And the deploy target "bucket" uses the bucket "site" on the local S3 server
      When the server is started in the site
      And I request "/admin/"
      Then the response contains 'data-deploy-target="bucket"'
      And the response does not contain "AKIDMOTABHAITEST"

    Scenario: A site without targets explains how to add one
      When the server is started in the site
      And I request "/admin/"
      Then the response contains "[deploy.&lt;name&gt;]"
      And the response contains 'href="http://nafiulis.me/motabhai/deploy/"'
      And the response does not contain "data-deploy-target"

  Rule: Deploying runs motabhai deploy and shows its output

    Scenario: Deploying to a directory with rsync
      Given the directory "server/www"
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.server]
        type = "rsync"
        target = "server/www"
        """
      When the server is started in the site
      And I post to "/admin/deploy?target=server"
      Then the response status is 303
      And the response header "location" is "/admin/deploy"
      And requesting "/admin/deploy" soon gives 'data-deploy-state="succeeded"'
      And the response contains "deployed to server: synced with rsync"
      And the response contains "built 2 pages"
      And the file "server/www/about/index.html" contains "<h1>About</h1>"

    Scenario: Deploying to GitHub Pages pushes a commit
      Given an empty git repository "remote.git"
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.pages]
        type = "github-pages"
        remote = "remote.git"
        """
      When the server is started in the site
      And I post to "/admin/deploy?target=pages"
      Then requesting "/admin/deploy" soon gives 'data-deploy-state="succeeded"'
      And the response contains "deployed to pages: pushed a new commit to gh-pages"
      And the file "index.html" on the branch "gh-pages" of "remote.git" contains "<h1>Home</h1>"

    Scenario: Deploying to S3 uploads the site
      Given a local S3 server with the bucket "site"
      And the S3 credentials are set
      And the deploy target "bucket" uses the bucket "site" on the local S3 server
      When the server is started in the site
      And I post to "/admin/deploy?target=bucket"
      Then requesting "/admin/deploy" soon gives 'data-deploy-state="succeeded"'
      And the response contains "deployed to bucket: 2 uploaded, 0 deleted, 0 unchanged"
      And the object "about/index.html" in the bucket "site" contains "<h1>About</h1>"

    Scenario: A failing deploy shows the deploy's own error
      Given a local S3 server with the bucket "site"
      And the S3 credentials are not set
      And the deploy target "bucket" uses the bucket "site" on the local S3 server
      When the server is started in the site
      And I post to "/admin/deploy?target=bucket"
      Then requesting "/admin/deploy" soon gives 'data-deploy-state="failed"'
      And the response contains "motabhai::deploy::credentials"
      And the response contains "The deploy to bucket failed."

    Scenario: An unknown target is refused and nothing runs
      When the server is started in the site
      And I post to "/admin/deploy?target=staging"
      Then the response status is 404
      And the response contains "There is no deploy target &quot;staging&quot;."
      When I request "/admin/deploy"
      Then the response contains "No deploy has run since the server started."

    Scenario: One deploy runs at a time
      Given the directory "server/www"
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [hooks]
        before_build = ["i=0; while [ ! -f go ] && [ $i -lt 300 ]; do sleep 0.1; i=$((i+1)); done"]

        [deploy.server]
        type = "rsync"
        target = "server/www"
        """
      When the server is started in the site
      And I post to "/admin/deploy?target=server"
      Then the response status is 303
      When I request "/admin/deploy"
      Then the response contains 'data-deploy-state="running"'
      When I post to "/admin/deploy?target=server"
      Then the response status is 409
      And the response contains "A deploy to server is already running."
      When the file "go" now contains:
        """
        go
        """
      Then requesting "/admin/deploy" soon gives 'data-deploy-state="succeeded"'

    Scenario: A deploy sent from another site is refused
      Given the directory "server/www"
      And the file "motabhai.toml":
        """
        [project]
        name = "Site"

        [deploy.server]
        type = "rsync"
        target = "server/www"
        """
      When the server is started in the site
      And I post to "/admin/deploy?target=server" from the origin "http://evil.example" with:
        | name | value |
      Then the response status is 403
      When I request "/admin/deploy"
      Then the response contains "No deploy has run since the server started."
      And there is no file "server/www/index.html"
