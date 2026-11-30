@browser
Feature: The dashboard and deploying in a browser
  The build status indicator follows builds as they happen, and a deploy
  asks first, then streams its output into the page until it ends. What the
  server does is in `dashboard.feature`.

  Background:
    Given a new site
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"
      """
    And the file "templates/page.html":
      """
      <body><h1>{{ this.title }}</h1></body>
      """
    And the file "content/index.md":
      """
      +++
      title = "Home"
      +++
      """
    And the directory "server/www"

  Scenario: The indicator in the top bar follows a failing build and its fix
    When the server is started in the site
    And I open "/admin/themes" in the browser
    Then the page soon shows "Built"
    When the file "templates/page.html" now contains:
      """
      {{ this.missing.field }}
      """
    Then the page soon shows "Build failed"
    And the page has not reloaded
    When I click "Build failed"
    Then the browser is soon at "/admin/"

  Scenario: The dashboard shows a failed build's report as it happens
    When the server is started in the site
    And I open "/admin/" in the browser
    Then the page soon shows "Built in"
    When the file "templates/page.html" now contains:
      """
      {{ this.missing.field }}
      """
    Then the page soon shows "motabhai::template::"
    When the file "templates/page.html" now contains:
      """
      <body><h1>{{ this.title }}</h1></body>
      """
    Then the page soon stops showing "motabhai::template::"
    And the page soon shows "Built in"
    And the page has not reloaded

  Scenario: A deploy asks first, then streams its output until it is done
    Given the file "motabhai.toml":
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
    And I open "/admin/" in the browser
    And I click "Deploy to server"
    Then the page shows "Deploy the site to server (server/www)?"
    When I click "Deploy"
    Then the browser is soon at "/admin/deploy"
    And the page soon shows "Deploying to server"
    When the file "go" now contains:
      """
      go
      """
    Then the page soon shows "deployed to server: synced with rsync"
    And the page soon shows "Deployed to server."
    And the page has not reloaded
    And the file "server/www/index.html" contains "<h1>Home</h1>"
