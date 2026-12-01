# Running notebook cells from the admin (OpenSpec change notebook-execution).
# Part one: the refusals and the page's controls, which need no Jupyter. The
# scenarios use a stand-in `jupyter` (tests/fixtures/fake-jupyter) that answers
# the probes of a healthy Jupyter 2.x and logs, in the site, every call
# that could start a server or run code. Part two (after the rule "The page
# says whether cells can run") runs code: `@jupyter` scenarios with a real
# Jupyter, and stand-ins for a Jupyter that fails to start or never answers.
#
# THE CONTRACT (design D2) that these scenarios fix for the implementation
#
# Endpoints, all under the admin's guard (it answers first, as it does for
# every admin route: a `Host` that is not this machine, and a write whose
# `Origin` or `Sec-Fetch-Site` names another site, get the guard's own
# refusal, status 403 with a plain-text body; an `Origin` of `null`, of
# another port, or naming `localhost` to a server asked as `127.0.0.1` is
# another site):
#
#   POST /admin/notebook/run?key=<key>        form body: `code`, `cell` (a token
#                                             the page chooses). On success an
#                                             SSE stream (`text/event-stream`,
#                                             status 200), see below.
#   POST /admin/notebook/interrupt?key=<key>  204 on success
#   POST /admin/notebook/restart?key=<key>    204 on success
#   GET  /admin/notebook/status?key=<key>     200, JSON, see below
#
# Any other method on the first three answers 405 (and runs nothing); `status`
# is read-only, a POST to it is 405 too.
#
# The run key. The dev server makes a secret when it starts: 32 random bytes
# as 64 lowercase hex characters, never logged. The edit page of a notebook
# record carries it while running is on (`execute = true`, on loopback),
# whether or not Jupyter and the kernel are found, as `data-run-key` on the
# run bar; no other page carries it, and no page carries it while running is
# off. `run`, `interrupt` and `restart` must send it back in the request
# header `X-Motabhai-Run` (a header a page of another site cannot send
# without a CORS preflight, which the admin never grants: no admin response
# has an `Access-Control-Allow-*` header). Missing or wrong: 403,
# reason `not_authorised`, and nothing is invoked. `status` needs no key (it
# runs nothing).
#
# Refusals are `application/json`, compact, with `reason` first:
#   {"reason":"<code>","message":"<text for a person>", ...details}
# They are made in this order, and the first that fails answers:
#   1. the guard (403, plain text, as above)
#   2. running is not on the dev server's loopback address: the admin is not
#      served at all off loopback (see admin.feature), so every endpoint
#      answers 404 as every admin route does, and nothing is invoked. The
#      code answering `not_loopback` (403) stays as a second line of defence
#      and cannot be seen over HTTP.
#   3. `[notebook] execute` is not true: 403, reason `not_enabled`, the message
#      contains the text `[notebook] execute = true`. NOTHING is invoked, not
#      even a probe, and the same holds for the edit page and `status`. No
#      run key is needed to be told so (except below).
#   3a. the run key (run, interrupt, restart only): 403, reason
#      `not_authorised`
#   4. the record does not exist: 404, reason `not_found`
#   5. the record is not a notebook: 422, reason `not_notebook`
#   6. Jupyter is not found (the `jupyter` setting is not a program, or
#      `jupyter server --version` does not answer 2.x, or `jupyter nbconvert
#      --version` fails): 503, reason `jupyter_not_found`, `"command"` is the
#      setting, the message says "Jupyter was not found" and names it
#   7. the notebook's kernel (`metadata.kernelspec.name`) is not in
#      `jupyter kernelspec list --json`: 503, reason `kernel_not_installed`,
#      `"kernel"` is its name, `"kernels"` the installed names, the message
#      names the kernel and lists them
# Steps 6 and 7 may call the probes `--version`, `server --version`,
# `nbconvert --version`, `kernelspec list --json` and nothing else. Checking
# runs no code: opening the edit page, `status`, a preview, a save, a
# restore and a plain build never call Jupyter with anything but a probe.
#
# When running is turned off (or `jupyter` names another program) while a
# Jupyter of the site runs, the next admin page or `status` that loads the
# site stops it and its kernels (stopping runs nothing, so it needs no key),
# ending a running cell (its last status is `interrupted`, reason
# `restarted`). `interrupt` and `restart` with running off and a Jupyter
# still running stop it too, with the page's run key: 204. With running off
# and no Jupyter running they answer `not_enabled` as above.
#
# `status` answers `{"can_run":true}`, or `{"can_run":false,"reason":"<code>",
# "message":"<text>", ...details}` with the reason and details of the same
# checks (`not_enabled`, `not_loopback`, `not_found`, `not_notebook`,
# `jupyter_not_found`, `kernel_not_installed`), always status 200 (a
# missing `key` or one that is not a notebook is the refusals' 404 and 422).
#
# The edit page of a notebook record has, among its cells' markup:
#   each code cell (not Markdown or raw cells), in its section:
#     <button type="button" class="cell-run" aria-label="Run">          enabled
#     <button type="button" class="cell-run" aria-label="Run" disabled>  disabled
#   and once, before the first cell:
#     <div class="run-bar" data-can-run="true|false" data-run-reason="<code>" data-run-key="<key>">
#       <button type="button" class="run-all">Run all</button>
#       <button type="button" class="run-interrupt" disabled>Interrupt</button>
#       <button type="button" class="run-restart">Restart</button>
#       <p class="run-reason">message</p>              (only when not possible)
#     </div>
#   `data-run-key` is present only while running is on (see the run key).
#   `data-run-reason` is present only when `data-can-run="false"`, with the
#   reason code of `status` (`not_enabled`, `not_loopback`, `jupyter_not_found`,
#   `kernel_not_installed`). When not possible Run all and Restart are
#   `disabled` too (written `<button type="button" class="run-all" disabled>`)
#   and `<p class="run-reason">` holds the message: for `not_enabled` it
#   names `[notebook] execute = true`; for `jupyter_not_found` it says
#   "Jupyter was not found" and names the command; for `kernel_not_installed`
#   it names the kernel and lists the installed ones. Interrupt is disabled
#   until something is running, whatever the state. A Markdown record's edit
#   page has none of this: no `run-bar`, no `cell-run`. Editing and saving
#   are unaffected.
#
# The run's event stream (admin/execute.rs documents it), each `data` one
# line of JSON:
#   status   {"state":"running"} first, with "restarted":true when the
#            kernel is new since the notebook's last run; last
#            {"state":"ok"|"error"|"interrupted","execution_count":<n>}, or
#            {"state":"interrupted","reason":"restarted"} for a run a
#            restart ended
#   output   {"index":<n>,"html":"<sanitised>","raw":{<nbformat output>}};
#            an index seen before replaces that output (stream text merged
#            into the stream before it, update_display_data), or
#            {"index":<n>,"append":"<text>"}: text added to the end of the
#            stream output at <n>, sent before; the page adds it as text to
#            the output's `<pre>` and to its raw `text`. Stream text is
#            collected and sent at most every 100 ms (and before any other
#            event): as `append` while all of the output's text is plain
#            (no carriage return or other control character but line breaks
#            and tabs), so it shows as the saved output will; otherwise the
#            whole output again, rendered as stored outputs are. A stream
#            output keeps at most 1 MiB of text and a run 4 MiB of stream
#            text (from nothing again after a `clear`); what is dropped is
#            counted in a last line "… output truncated (N more bytes)",
#            which is part of the output and is saved with it.
#   clear    {}: the outputs so far are cleared; indexes start from 0
#   problem  {"reason":"jupyter_failed"|"jupyter_exited"|"kernel_failed"|
#            "kernel_died"|"output_too_large","message":"<text>"}, and the
#            stream ends. `output_too_large`: a message from the kernel was
#            larger than the admin reads (32 MiB; the message names the
#            limit); the cell is interrupted and the kernel kept, with its
#            state.
# `interrupted` is the final state only when the kernel says so (a
# `KeyboardInterrupt`, or an aborted request) or a restart ended the run.
# Interrupt and restart for a notebook with no kernel answer 204 and start
# nothing.
#
# New steps (defined in crates/motabhai/tests/bdd/steps/jupyter.rs, whose
# module comment lists them all):
#
#   Given the site's Jupyter is a stand-in that answers the probes and refuses anything else
#   Given the site's Jupyter is a stand-in that has only the python3 kernel
#       (also: ... that exits with an error when started | never answers when
#       started | has no nbconvert)
#   Given running cells is turned on in the site
#   Given the site uses the test Jupyter       (real Jupyter, for @jupyter)
#   Given the notebook "<path>" has the kernel "<name>"
#   Then no Jupyter server or kernel was started
#   Then Jupyter was not invoked at all
#   Then no Jupyter process of the site remains
#   When the cell "<code>" is run in "<key>"   (also: this cell is run in
#       "<key>": with a doc string; this cell is started in "<key>":)
#   Then|When the run's output soon shows "<text>"
#   Then the run's output shows "<text>"
#   Then the run has <n> output(s) | the run has not ended | the run's
#       last output is an image
#   Then the run ends with the status "<state>"
#   Then the run reports the problem "<reason>" saying "<text>"
#   Then the run says the kernel was restarted (or does not say)
#   When the file "<path>" is created
#   Then no response so far contained the Jupyter token or port
#   When I remember the run key of the response
#   Then the response carries a run key | carries no run key
#   When I post to "<path>" with the run key | without a run key | with a
#       wrong run key | with the run key and: (table) | with the run key and
#       the headers: (table `| header | value |`; an empty value sends no
#       such header, `{port}` is the server's port)
#   When a page of the origin "<origin>" asks to send the run key to "<path>"
#   Then the response has no header "<name>"
#   When running cells is turned off in the site
#   Given|When the site's Jupyter command is "<command>"   (build_execute.rs)
#   Given|When the stand-in Jupyter is copied to "<path>"
#   Given a kernel message may be at most <n> bytes
#   Then the run's printed text is <n> lines, the last "<line>"
#   Then the run's printed text is at most <n> bytes
#   Then the run's response is less than <n> times as long as its printed text
# The cell steps read the run key from the record's edit page, as the page
# does, and send it; they remember it for the posting steps.
#   When the process id of the kernel of "<key>" is noted
#   Then the noted kernel soon stops
#   When the dev server is stopped | the dev server is killed
#   Given kernels are stopped after <n> seconds without a run
#   Given Jupyter is stopped after <n> seconds without kernels
#   Given Jupyter is given <n> seconds to start
#   Then Jupyter was started <n> times
Feature: Cells run only where and when the site allows it
  A notebook post's cells can be run from the admin through a Jupyter
  Server that motabhai starts as a private child process. That is code
  execution on the author's machine, so it is off unless `motabhai.toml`
  turns it on, available only on a loopback address, behind the admin's
  guard, and only on an explicit request. These scenarios are what happens
  when it is not allowed, and what the page says about it.

  Background:
    Given a new site
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"
      required = true
      """
    And the file "models/blog.toml":
      """
      [children]
      model = "blog-post"
      """
    And the file "models/blog-post.toml":
      """
      [model]
      formats = ["markdown", "notebook"]

      [fields.title]
      type = "string"
      required = true

      [fields.date]
      type = "date"

      [fields.body]
      type = "markdown"
      body = true
      """
    And the file "templates/page.html":
      """
      <h1>{{ this.title }}</h1>
      """
    And the file "templates/blog.html":
      """
      Blog
      """
    And the file "templates/blog-post.html":
      """
      <h1>{{ this.title }}</h1><main>{{ this.body }}</main>
      """
    And the file "content/index.md":
      """
      +++
      title = "Home"
      +++
      """
    And the file "content/blog/index.md":
      """
      +++
      _model = "blog"
      +++
      """
    And the file "content/blog/plain/index.md":
      """
      +++
      title = "Plain"
      +++
      """
    And the notebook "content/blog/analysis/index.ipynb" with the cells:
      | kind     | source                                |
      | markdown | Intro text                            |
      | code     | open('ran.txt', 'w').write('ran')     |
    And the notebook "content/blog/analysis/index.ipynb" with the metadata:
      """
      {"title": "Analysis", "date": "2026-11-30"}
      """
    And the site's Jupyter is a stand-in that answers the probes and refuses anything else

  # spec: admin-notebook-execution/Running is off unless the site turns it on
  Rule: Running is off unless the site turns it on

    Scenario: A site without the setting cannot run cells
      When the server is started in the site
      And I post to "/admin/notebook/run?key=/blog/analysis" with:
        | name | value       |
        | code | print('hi') |
        | cell | c1          |
      Then the response status is 403
      And the response header "content-type" is "application/json"
      And the response contains '"reason":"not_enabled"'
      And the response contains "[notebook] execute = true"
      And Jupyter was not invoked at all

    Scenario Outline: Interrupting and restarting are refused the same way
      When the server is started in the site
      And I post to "/admin/notebook/<action>?key=/blog/analysis"
      Then the response status is 403
      And the response contains '"reason":"not_enabled"'
      And Jupyter was not invoked at all

      Examples:
        | action    |
        | interrupt |
        | restart   |

    Scenario: A site that sets it to false cannot run cells either
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"

        [notebook]
        execute = false
        jupyter = "jupyter"
        """
      When the server is started in the site
      And I post to "/admin/notebook/run?key=/blog/analysis" with:
        | name | value       |
        | code | print('hi') |
        | cell | c1          |
      Then the response status is 403
      And the response contains '"reason":"not_enabled"'

    Scenario: The status says running is off, without calling Jupyter
      When the server is started in the site
      And I request "/admin/notebook/status?key=/blog/analysis"
      Then the response status is 200
      And the response contains '"can_run":false'
      And the response contains '"reason":"not_enabled"'
      And the response contains "[notebook] execute = true"
      And Jupyter was not invoked at all

    @jupyter
    Scenario: Turning running off stops a running cell and Jupyter
      Given the site uses the test Jupyter
      When the server is started in the site
      And the process id of the kernel of "/blog/analysis" is noted
      And this cell is started in "/blog/analysis":
        """
        import os, time
        print('waiting', flush=True)
        while not os.path.exists('go'):
            time.sleep(0.05)
        """
      And the run's output soon shows "waiting"
      And running cells is turned off in the site
      And I post to "/admin/notebook/interrupt?key=/blog/analysis" with the run key
      Then the response status is 204
      And the run ends with the status "interrupted"
      And no Jupyter process of the site remains

    @jupyter
    Scenario: Turning running off stops Jupyter when the admin next loads the site
      Given the site uses the test Jupyter
      When the server is started in the site
      And the process id of the kernel of "/blog/analysis" is noted
      And running cells is turned off in the site
      And I request "/admin/notebook/status?key=/blog/analysis"
      Then the response contains '"reason":"not_enabled"'
      And no Jupyter process of the site remains

    Scenario: The setting is validated
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"

        [notebook]
        execute = "yes"
        """
      When the project is opened
      Then opening fails with these errors:
        | code           | location             |
        | motabhai::toml | motabhai.toml:5:11   |

  # spec: admin-notebook-execution/Running is refused off loopback
  Rule: Running is refused off loopback

    Background:
      Given running cells is turned on in the site

    Scenario Outline: A server on another address answers no run request
      When the server is started in the site with "--host 0.0.0.0"
      And I post to "/admin/notebook/<action>?key=/blog/analysis" with:
        | name | value       |
        | code | print('hi') |
        | cell | c1          |
      Then the response status is 404
      And Jupyter was not invoked at all

      Examples:
        | action    |
        | run       |
        | interrupt |
        | restart   |

    Scenario: A server on another address does not report the status either
      When the server is started in the site with "--host 0.0.0.0"
      And I request "/admin/notebook/status?key=/blog/analysis"
      Then the response status is 404
      And Jupyter was not invoked at all

  # spec: admin-notebook-execution/Run requests pass the admin's guard
  Rule: Run requests pass the admin's guard

    Background:
      Given running cells is turned on in the site

    Scenario Outline: A request from another site is refused
      When the server is started in the site
      And I post to "/admin/notebook/<action>?key=/blog/analysis" from the origin "https://evil.example" with:
        | name | value       |
        | code | print('hi') |
        | cell | c1          |
      Then the response status is 403
      And Jupyter was not invoked at all

      Examples:
        | action    |
        | run       |
        | interrupt |
        | restart   |

    Scenario: A request for another host name is refused
      When the server is started in the site
      And I request "/admin/notebook/status?key=/blog/analysis" with the host "evil.example:5000"
      Then the response status is 403
      And Jupyter was not invoked at all

    Scenario Outline: A run from anywhere but the admin's page is refused, run key or not: <case>
      When the server is started in the site
      And I request "/admin/edit?key=/blog/analysis"
      And I remember the run key of the response
      And I post to "/admin/notebook/run?key=/blog/analysis" with the run key and the headers:
        | header         | value    |
        | Host           | <host>   |
        | Origin         | <origin> |
        | Sec-Fetch-Site | <fetch>  |
      Then the response status is 403
      And the response header "content-type" is "text/plain; charset=utf-8"
      And no Jupyter server or kernel was started

      Examples:
        | case                                   | host                | origin                     | fetch      |
        | a cross-site fetch without an origin   |                     |                            | cross-site |
        | an opaque origin                       |                     | null                       |            |
        | the same host on another port          |                     | http://127.0.0.1:3000      |            |
        | localhost for 127.0.0.1                |                     | http://localhost:{port}    |            |
        | another host name (DNS rebinding)      | evil.example:{port} | http://evil.example:{port} |            |

    Scenario: A run for a Markdown record is refused
      When the server is started in the site
      And I request "/admin/edit?key=/blog/analysis"
      And I remember the run key of the response
      And I post to "/admin/notebook/run?key=/blog/plain" with the run key and:
        | name | value       |
        | code | print('hi') |
        | cell | c1          |
      Then the response status is 422
      And the response contains '"reason":"not_notebook"'
      And no Jupyter server or kernel was started

    Scenario: A run for a record that does not exist is refused
      When the server is started in the site
      And I request "/admin/edit?key=/blog/analysis"
      And I remember the run key of the response
      And I post to "/admin/notebook/run?key=/blog/nothing" with the run key and:
        | name | value       |
        | code | print('hi') |
        | cell | c1          |
      Then the response status is 404
      And the response contains '"reason":"not_found"'
      And no Jupyter server or kernel was started

    Scenario Outline: A GET cannot run, interrupt or restart anything
      When the server is started in the site
      And I request "/admin/notebook/<action>?key=/blog/analysis"
      Then the response status is 405
      And no Jupyter server or kernel was started

      Examples:
        | action    |
        | run       |
        | interrupt |
        | restart   |

    Scenario: Whether running is on is decided before the record is looked at
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"
        """
      When the server is started in the site
      And I post to "/admin/notebook/run?key=/blog/nothing" with:
        | name | value       |
        | code | print('hi') |
        | cell | c1          |
      Then the response status is 403
      And the response contains '"reason":"not_enabled"'

  # spec: admin-notebook-execution/Run requests carry the page's run key
  Rule: Run requests carry the page's run key

    Background:
      Given running cells is turned on in the site

    Scenario: A run without the run key is refused
      When the server is started in the site
      And I post to "/admin/notebook/run?key=/blog/analysis" without a run key
      Then the response status is 403
      And the response header "content-type" is "application/json"
      And the response contains '"reason":"not_authorised"'
      And no Jupyter server or kernel was started
      And there is no file "content/blog/analysis/ran.txt"

    Scenario: A run with a wrong run key is refused
      When the server is started in the site
      And I request "/admin/edit?key=/blog/analysis"
      And I remember the run key of the response
      And I post to "/admin/notebook/run?key=/blog/analysis" with a wrong run key
      Then the response status is 403
      And the response contains '"reason":"not_authorised"'
      And no Jupyter server or kernel was started

    Scenario Outline: Interrupting and restarting need the run key too
      When the server is started in the site
      And I post to "/admin/notebook/<action>?key=/blog/analysis" without a run key
      Then the response status is 403
      And the response contains '"reason":"not_authorised"'
      And no Jupyter server or kernel was started

      Examples:
        | action    |
        | interrupt |
        | restart   |

    @jupyter
    Scenario: A run with the page's run key runs
      Given the site uses the test Jupyter
      When the server is started in the site
      And I request "/admin/edit?key=/blog/analysis"
      And I remember the run key of the response
      And I post to "/admin/notebook/run?key=/blog/analysis" with the run key and:
        | name | value         |
        | code | print(6 * 7)  |
        | cell | c1            |
      Then the response status is 200
      And the response header "content-type" is "text/event-stream"
      And the response contains "42"

    Scenario: The run key is on a notebook's page only while running is on
      When the server is started in the site
      And I request "/admin/edit?key=/blog/analysis"
      Then the response carries a run key
      When I request "/admin/edit?key=/blog/plain"
      Then the response carries no run key
      When I request "/admin/notebook/status?key=/blog/analysis"
      Then the response carries no run key
      When running cells is turned off in the site
      And I request "/admin/edit?key=/blog/analysis"
      Then the response carries no run key

    Scenario: The run key stays the same while the server runs
      When the server is started in the site
      And I request "/admin/edit?key=/blog/analysis"
      And I remember the "data-run-key" of the response
      And I request "/admin/edit?key=/blog/analysis"
      Then the "data-run-key" of the response is the same as remembered

    Scenario: Another site's page is not allowed to send the run key
      When the server is started in the site
      And a page of the origin "https://evil.example" asks to send the run key to "/admin/notebook/run?key=/blog/analysis"
      Then the response has no header "access-control-allow-origin"
      And the response has no header "access-control-allow-headers"
      And no Jupyter server or kernel was started

  # spec: admin-notebook-execution/Code runs only when asked
  Rule: Code runs only when asked

    Background:
      Given running cells is turned on in the site

    Scenario: Opening and saving run nothing
      When the server is started in the site
      And I request "/admin/edit?key=/blog/analysis"
      And I post to "/admin/preview?key=/blog/analysis" with:
        | name             | value                             |
        | title            | Analysis                          |
        | _cells           |                                   |
        | _cells.0.kind    | markdown                          |
        | _cells.0._source | 0                                 |
        | _cells.0.source  | Intro text, edited                |
        | _cells.1.kind    | code                              |
        | _cells.1._source | 1                                 |
        | _cells.1.source  | open('ran.txt', 'w').write('ran') |
      And I post to "/admin/edit?key=/blog/analysis" with:
        | name             | value                             |
        | title            | Analysis                          |
        | date             | 2026-11-30                        |
        | _cells           |                                   |
        | _cells.0.kind    | markdown                          |
        | _cells.0._source | 0                                 |
        | _cells.0.source  | Intro text, edited                |
        | _cells.1.kind    | code                              |
        | _cells.1._source | 1                                 |
        | _cells.1.source  | open('ran.txt', 'w').write('ran') |
      Then the response status is 303
      And there is no file "content/blog/analysis/ran.txt"
      And no Jupyter server or kernel was started

    Scenario: Restoring a draft runs nothing
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/analysis" with:
        | name             | value                             |
        | _action          | restore                           |
        | title            | Analysis                          |
        | _cells           |                                   |
        | _cells.0.kind    | markdown                          |
        | _cells.0._source | 0                                 |
        | _cells.0.source  | Intro text                        |
        | _cells.1.kind    | code                              |
        | _cells.1._source | 1                                 |
        | _cells.1.source  | open('ran.txt', 'w').write('ran') |
      Then the response status is 200
      And there is no file "content/blog/analysis/ran.txt"
      And no Jupyter server or kernel was started

    Scenario: Starting the server and asking about the status run nothing
      When the server is started in the site
      And I request "/admin/notebook/status?key=/blog/analysis"
      Then the response status is 200
      And there is no file "content/blog/analysis/ran.txt"
      And no Jupyter server or kernel was started

    Scenario: Building without --execute runs nothing
      When I run "build" in the site
      Then the command succeeds
      And there is no file "content/blog/analysis/ran.txt"
      And no Jupyter server or kernel was started

  # spec: admin-notebook-execution/The page says whether cells can run
  Rule: The page says whether cells can run

    Scenario: Controls are disabled without the setting
      When the server is started in the site
      And I request "/admin/edit?key=/blog/analysis"
      Then the response contains '<div class="run-bar" data-can-run="false" data-run-reason="not_enabled">'
      And the response carries no run key
      And the response contains '<button type="button" class="cell-run" aria-label="Run" disabled>'
      And the response contains '<button type="button" class="run-all" disabled>Run all</button>'
      And the response contains '<button type="button" class="run-interrupt" disabled>Interrupt</button>'
      And the response contains '<button type="button" class="run-restart" disabled>Restart</button>'
      And the response contains '<p class="run-reason">'
      And the response contains "[notebook] execute = true"
      And Jupyter was not invoked at all

    Scenario: Controls are enabled when cells can run
      Given running cells is turned on in the site
      When the server is started in the site
      And I request "/admin/edit?key=/blog/analysis"
      Then the response contains '<div class="run-bar" data-can-run="true" data-run-key="'
      And the response carries a run key
      And the response contains '<button type="button" class="cell-run" aria-label="Run">'
      And the response contains '<button type="button" class="run-all">Run all</button>'
      And the response contains '<button type="button" class="run-interrupt" disabled>Interrupt</button>'
      And the response contains '<button type="button" class="run-restart">Restart</button>'
      And the response does not contain 'class="run-reason"'
      And the response does not contain 'data-run-reason'
      And no Jupyter server or kernel was started

    Scenario: Jupyter is missing
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"

        [notebook]
        execute = true
        jupyter = "no-such-jupyter-here"
        """
      When the server is started in the site
      And I request "/admin/edit?key=/blog/analysis"
      Then the response contains 'data-can-run="false" data-run-reason="jupyter_not_found"'
      And the response contains '<button type="button" class="cell-run" aria-label="Run" disabled>'
      And the response contains "Jupyter was not found"
      And the response contains "no-such-jupyter-here"

    Scenario: A run when Jupyter is missing says so
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"

        [notebook]
        execute = true
        jupyter = "no-such-jupyter-here"
        """
      When the server is started in the site
      And I request "/admin/edit?key=/blog/analysis"
      And I remember the run key of the response
      And I post to "/admin/notebook/run?key=/blog/analysis" with the run key and:
        | name | value       |
        | code | print('hi') |
        | cell | c1          |
      Then the response status is 503
      And the response contains '"reason":"jupyter_not_found"'
      And the response contains '"command":"no-such-jupyter-here"'

    Scenario: The status says Jupyter is missing
      Given the file "motabhai.toml":
        """
        [project]
        name = "Test Site"

        [notebook]
        execute = true
        jupyter = "no-such-jupyter-here"
        """
      When the server is started in the site
      And I request "/admin/notebook/status?key=/blog/analysis"
      Then the response status is 200
      And the response contains '"can_run":false'
      And the response contains '"reason":"jupyter_not_found"'

    Scenario: The kernel is missing
      Given running cells is turned on in the site
      And the notebook "content/blog/analysis/index.ipynb" has the kernel "julia-1.9"
      When the server is started in the site
      And I request "/admin/edit?key=/blog/analysis"
      Then the response contains 'data-can-run="false" data-run-reason="kernel_not_installed"'
      And the response contains '<button type="button" class="cell-run" aria-label="Run" disabled>'
      And the response contains "julia-1.9"
      And the response contains "python3"

    Scenario: A run when the kernel is missing says so and lists the installed ones
      Given running cells is turned on in the site
      And the notebook "content/blog/analysis/index.ipynb" has the kernel "julia-1.9"
      When the server is started in the site
      And I request "/admin/edit?key=/blog/analysis"
      And I remember the run key of the response
      And I post to "/admin/notebook/run?key=/blog/analysis" with the run key and:
        | name | value       |
        | code | print('hi') |
        | cell | c1          |
      Then the response status is 503
      And the response contains '"reason":"kernel_not_installed"'
      And the response contains '"kernel":"julia-1.9"'
      And the response contains '"kernels":["python3"]'
      And no Jupyter server or kernel was started

    Scenario: The status says the kernel is missing
      Given running cells is turned on in the site
      And the notebook "content/blog/analysis/index.ipynb" has the kernel "julia-1.9"
      When the server is started in the site
      And I request "/admin/notebook/status?key=/blog/analysis"
      Then the response contains '"can_run":false'
      And the response contains '"reason":"kernel_not_installed"'
      And the response contains '"kernels":["python3"]'

    Scenario: The status says cells can run
      Given running cells is turned on in the site
      When the server is started in the site
      And I request "/admin/notebook/status?key=/blog/analysis"
      Then the response status is 200
      And the response contains '"can_run":true'
      And no Jupyter server or kernel was started

    Scenario: Jupyter installed while the server runs is found without a restart
      Given running cells is turned on in the site
      And the site's Jupyter command is "jl/jupyter"
      When the server is started in the site
      And I request "/admin/notebook/status?key=/blog/analysis"
      Then the response contains '"reason":"jupyter_not_found"'
      When the stand-in Jupyter is copied to "jl/jupyter"
      And I request "/admin/notebook/status?key=/blog/analysis"
      Then the response contains '"can_run":true'
      And no Jupyter server or kernel was started

    @jupyter
    Scenario: Naming another Jupyter stops the one running
      Given the site uses the test Jupyter
      When the server is started in the site
      And the process id of the kernel of "/blog/analysis" is noted
      And the site's Jupyter command is "no-such-jupyter-here"
      And I request "/admin/notebook/status?key=/blog/analysis"
      Then the response contains '"reason":"jupyter_not_found"'
      And no Jupyter process of the site remains

    Scenario: A Markdown post's page has no run controls
      Given running cells is turned on in the site
      When the server is started in the site
      And I request "/admin/edit?key=/blog/plain"
      Then the response status is 200
      And the response does not contain "run-bar"
      And the response does not contain "cell-run"

    Scenario: Saving works with running off
      When the server is started in the site
      And I post to "/admin/edit?key=/blog/analysis" with:
        | name             | value                             |
        | title            | Analysis                          |
        | date             | 2026-11-30                        |
        | _cells           |                                   |
        | _cells.0.kind    | markdown                          |
        | _cells.0._source | 0                                 |
        | _cells.0.source  | Intro text, edited                |
        | _cells.1.kind    | code                              |
        | _cells.1._source | 1                                 |
        | _cells.1.source  | open('ran.txt', 'w').write('ran') |
      Then the response status is 303
      And the notebook "content/blog/analysis/index.ipynb" has the cells:
        | kind     | source                            |
        | markdown | Intro text, edited                |
        | code     | open('ran.txt', 'w').write('ran') |

  # Part two: running, with a real Jupyter (`@jupyter`) except where a
  # stand-in plays a Jupyter that goes wrong. Driven over HTTP as the page
  # will: post the code to the run endpoint and read the event stream (the
  # events are in admin/execute.rs). The token and the port are learned
  # from the process table only, never from a response.

  # spec: admin-notebook-execution/Jupyter is started on demand and kept private
  Rule: Jupyter is started on demand and kept private

    @jupyter
    Scenario: Nothing starts before the first run
      Given the site uses the test Jupyter
      When the server is started in the site
      And I request "/admin/edit?key=/blog/analysis"
      And I post to "/admin/preview?key=/blog/analysis" with:
        | name             | value                             |
        | title            | Analysis                          |
        | _cells           |                                   |
        | _cells.0.kind    | markdown                          |
        | _cells.0._source | 0                                 |
        | _cells.0.source  | Intro text, edited                |
        | _cells.1.kind    | code                              |
        | _cells.1._source | 1                                 |
        | _cells.1.source  | open('ran.txt', 'w').write('ran') |
      And I request "/admin/notebook/status?key=/blog/analysis"
      Then the response contains '"can_run":true'
      And no Jupyter process of the site remains
      And there is no file "content/blog/analysis/ran.txt"

    @jupyter
    Scenario: The token stays on the server
      Given the site uses the test Jupyter
      When the server is started in the site
      And the cell "print('hi')" is run in "/blog/analysis"
      Then the run ends with the status "ok"
      And the run's output shows "hi"
      And no response so far contained the Jupyter token or port

    @jupyter
    Scenario: A cell printing its environment shows neither the token nor the port
      Given the site uses the test Jupyter
      When the server is started in the site
      And this cell is run in "/blog/analysis":
        """
        import os
        for name, value in sorted(os.environ.items()):
            print(name, '=', value)
        print({k: v for k, v in os.environ.items() if k.startswith('JUPYTER')})
        """
      Then the run ends with the status "ok"
      And the run's output shows "PATH ="
      And no response so far contained the Jupyter token or port

    @jupyter
    Scenario: Stopping the server stops Jupyter
      Given the site uses the test Jupyter
      When the server is started in the site
      And the process id of the kernel of "/blog/analysis" is noted
      And the dev server is stopped
      Then no Jupyter process of the site remains

    @jupyter
    Scenario: Killing the server stops Jupyter too
      Given the site uses the test Jupyter
      When the server is started in the site
      And the process id of the kernel of "/blog/analysis" is noted
      And the dev server is killed
      Then no Jupyter process of the site remains

    Scenario: A Jupyter that fails to start is reported
      Given running cells is turned on in the site
      And the site's Jupyter is a stand-in that exits with an error when started
      When the server is started in the site
      And the cell "print('hi')" is run in "/blog/analysis"
      Then the run reports the problem "jupyter_failed" saying "Jupyter could not load: boom"
      And no Jupyter process of the site remains

    Scenario: The next run tries to start Jupyter again
      Given running cells is turned on in the site
      And the site's Jupyter is a stand-in that exits with an error when started
      When the server is started in the site
      And the cell "print('hi')" is run in "/blog/analysis"
      And the cell "print('hi')" is run in "/blog/analysis"
      Then the run reports the problem "jupyter_failed" saying "Jupyter could not load: boom"
      And Jupyter was started 2 times

    Scenario: A Jupyter that never answers is stopped and reported
      Given running cells is turned on in the site
      And the site's Jupyter is a stand-in that never answers when started
      And Jupyter is given 2 seconds to start
      When the server is started in the site
      And the cell "print('hi')" is run in "/blog/analysis"
      Then the run reports the problem "jupyter_failed" saying "did not answer within 2 seconds"
      And no Jupyter process of the site remains

  # spec: admin-notebook-execution/Each notebook has its own kernel, working in its directory
  Rule: Each notebook has its own kernel, working in its directory

    Background:
      Given the site uses the test Jupyter

    @jupyter
    Scenario: State carries between cells
      When the server is started in the site
      And the cell "x = 41" is run in "/blog/analysis"
      And the cell "print(x + 1)" is run in "/blog/analysis"
      Then the run ends with the status "ok"
      And the run's output shows "42"

    @jupyter
    Scenario: A cell can read an attachment
      Given the file "content/blog/analysis/data.csv":
        """
        city,rain
        Dhaka,2.1
        """
      When the server is started in the site
      And the cell "print(open('data.csv').read())" is run in "/blog/analysis"
      Then the run ends with the status "ok"
      And the run's output shows "Dhaka,2.1"

    @jupyter
    Scenario: Notebooks do not share variables
      Given the notebook "content/blog/other/index.ipynb" with the cells:
        | kind | source |
        | code | x      |
      And the notebook "content/blog/other/index.ipynb" with the metadata:
        """
        {"title": "Other"}
        """
      When the server is started in the site
      And the cell "x = 1" is run in "/blog/analysis"
      And the cell "print(x)" is run in "/blog/other"
      Then the run ends with the status "error"
      And the run's output shows "NameError"

    @jupyter
    Scenario: A kernel that is not installed is refused before anything starts
      Given the notebook "content/blog/analysis/index.ipynb" has the kernel "julia-1.9"
      When the server is started in the site
      And I request "/admin/edit?key=/blog/analysis"
      And I remember the run key of the response
      And I post to "/admin/notebook/run?key=/blog/analysis" with the run key and:
        | name | value       |
        | code | print('hi') |
        | cell | c1          |
      Then the response status is 503
      And the response contains '"reason":"kernel_not_installed"'
      And the response contains '"kernel":"julia-1.9"'
      And the response contains "python3"
      And no Jupyter process of the site remains

  Rule: A run answers its outputs as events

    Background:
      Given the site uses the test Jupyter

    @jupyter
    Scenario: Output arrives while the cell runs, merged as a notebook stores it
      When the server is started in the site
      And this cell is started in "/blog/analysis":
        """
        import os, time
        print('one', flush=True)
        while not os.path.exists('go'):
            time.sleep(0.05)
        print('two')
        """
      And the run's output soon shows "one"
      Then the run has not ended
      When the file "content/blog/analysis/go" is created
      Then the run ends with the status "ok"
      And the run's output shows "one\ntwo"
      And the run has 1 output

    @jupyter
    Scenario: An error ends the run as failed
      When the server is started in the site
      And the cell "1/0" is run in "/blog/analysis"
      Then the run ends with the status "error"
      And the run's output shows "ZeroDivisionError"

    @jupyter
    Scenario: Input prompts are not supported
      When the server is started in the site
      And the cell "input('Your name? ')" is run in "/blog/analysis"
      Then the run ends with the status "error"
      And the run's output shows "StdinNotImplementedError"

    @jupyter
    Scenario: An image is sent with its data and shown as an image file
      When the server is started in the site
      And this cell is run in "/blog/analysis":
        """
        import base64
        from IPython.display import Image, display
        display(Image(data=base64.b64decode(
            'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=='
        )))
        """
      Then the run ends with the status "ok"
      And the run's last output is an image

    @jupyter
    Scenario: Printed text is sent as it grows, not again and again
      When the server is started in the site
      And this cell is run in "/blog/analysis":
        """
        for i in range(2000):
            print(f'line {i:05d} ' + 'x' * 40, flush=True)
        """
      Then the run ends with the status "ok"
      And the run's printed text is 2000 lines, the last "line 01999 xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"
      And the run has 1 output
      And the run's response is less than 3 times as long as its printed text

    @jupyter
    Scenario: A stream output keeps at most a megabyte, and says what it dropped
      When the server is started in the site
      And the cell "print('x' * 1500000)" is run in "/blog/analysis"
      Then the run ends with the status "ok"
      And the run's output shows "… output truncated ("
      And the run's printed text is at most 1050000 bytes

    @jupyter
    Scenario: An output too large to read is reported and the kernel keeps its state
      Given a kernel message may be at most 100000 bytes
      When the server is started in the site
      And the cell "x = 5" is run in "/blog/analysis"
      And the cell "print('y' * 200000)" is run in "/blog/analysis"
      Then the run reports the problem "output_too_large" saying "larger than 100000 bytes"
      When the cell "print(x)" is run in "/blog/analysis"
      Then the run ends with the status "ok"
      And the run's output shows "5"
      And the run does not say the kernel was restarted

  # The server side of "A run can be interrupted"; its spec-marked rule is
  # in features/browser/notebook_run.feature.
  Rule: A run can be interrupted

    @jupyter
    Scenario: A long cell is interrupted and the kernel keeps its state
      Given the site uses the test Jupyter
      When the server is started in the site
      And the cell "x = 1" is run in "/blog/analysis"
      And this cell is started in "/blog/analysis":
        """
        import time
        print('start', flush=True)
        while True:
            time.sleep(0.05)
        """
      And the run's output soon shows "start"
      And I post to "/admin/notebook/interrupt?key=/blog/analysis" with the run key
      Then the response status is 204
      And the run ends with the status "interrupted"
      And the run's output shows "start"
      When the cell "print(x + 1)" is run in "/blog/analysis"
      Then the run ends with the status "ok"
      And the run's output shows "2"
      And the run does not say the kernel was restarted

    Scenario Outline: Interrupting or restarting with nothing running starts nothing
      Given running cells is turned on in the site
      When the server is started in the site
      And I request "/admin/edit?key=/blog/analysis"
      And I remember the run key of the response
      And I post to "/admin/notebook/<action>?key=/blog/analysis" with the run key
      Then the response status is 204
      And no Jupyter server or kernel was started

      Examples:
        | action    |
        | interrupt |
        | restart   |

  # The server side of "The kernel can be restarted"; its spec-marked rule
  # is in features/browser/notebook_run.feature.
  Rule: The kernel can be restarted

    Background:
      Given the site uses the test Jupyter

    @jupyter
    Scenario: Restart forgets variables
      When the server is started in the site
      And the cell "x = 1" is run in "/blog/analysis"
      And I post to "/admin/notebook/restart?key=/blog/analysis" with the run key
      Then the response status is 204
      When the cell "print(x)" is run in "/blog/analysis"
      Then the run ends with the status "error"
      And the run's output shows "NameError"
      And the run says the kernel was restarted

    @jupyter
    Scenario: Restarting ends a running cell
      When the server is started in the site
      And this cell is started in "/blog/analysis":
        """
        import time
        print('start', flush=True)
        while True:
            time.sleep(0.05)
        """
      And the run's output soon shows "start"
      And I post to "/admin/notebook/restart?key=/blog/analysis" with the run key
      Then the response status is 204
      And the run ends with the status "interrupted"
      When the cell "print('after')" is run in "/blog/analysis"
      Then the run ends with the status "ok"
      And the run's output shows "after"
      And the run says the kernel was restarted

    @jupyter
    Scenario: A dead kernel is reported and replaced
      When the server is started in the site
      And the cell "import os, signal; os.kill(os.getpid(), signal.SIGKILL)" is run in "/blog/analysis"
      Then the run reports the problem "kernel_died" saying "The kernel stopped"
      When the cell "print(1)" is run in "/blog/analysis"
      Then the run ends with the status "ok"
      And the run's output shows "1"
      And the run says the kernel was restarted

  # spec: admin-notebook-execution/Idle kernels are stopped
  Rule: Idle kernels are stopped

    @jupyter
    Scenario: An idle kernel is stopped and comes back
      Given the site uses the test Jupyter
      And kernels are stopped after 2 seconds without a run
      When the server is started in the site
      And the process id of the kernel of "/blog/analysis" is noted
      And the cell "x = 1" is run in "/blog/analysis"
      Then the noted kernel soon stops
      When the cell "print(x)" is run in "/blog/analysis"
      Then the run ends with the status "error"
      And the run's output shows "NameError"
      And the run says the kernel was restarted

    @jupyter
    Scenario: Jupyter stops when it has had no kernel for a while, and starts again
      Given the site uses the test Jupyter
      And kernels are stopped after 1 second without a run
      And Jupyter is stopped after 2 seconds without kernels
      When the server is started in the site
      And the process id of the kernel of "/blog/analysis" is noted
      Then no Jupyter process of the site remains
      When the cell "print('back')" is run in "/blog/analysis"
      Then the run ends with the status "ok"
      And the run's output shows "back"
      And the run says the kernel was restarted
