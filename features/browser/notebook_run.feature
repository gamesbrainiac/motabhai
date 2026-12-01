@browser
Feature: Running notebook cells in a browser
  The edit page of a notebook post runs its code cells through the admin's
  run endpoints and shows what they print as it arrives. These scenarios
  check what only the page does: the Run buttons and shortcuts, outputs
  appearing under their cell, the run states and announcements, Run all,
  Interrupt and Restart, the results going into the form until Save, and
  drafts leaving them out. The endpoints and their event stream are in
  `notebook_execution.feature`; saving posted results in
  `notebook_saving.feature` and `admin_notebooks.feature`. Scenarios tagged
  `@jupyter` run code in a real Jupyter (see features/README.md); the
  others use the stand-in or no Jupyter at all.

  # Decisions for the page (js/run.js, css/49-run.css; design D5), which the
  # spec leaves open:
  #
  # - States. A code cell's section carries `data-run-state`: `waiting`
  #   (queued by Run all, or behind another run), `running`, `ok`, `error`
  #   (the code raised, the kernel died, or the run was refused) or
  #   `interrupted`. Its head shows the state as a mark (`.tag`): "Waiting",
  #   "Running", "Finished", "Failed", "Interrupted", and after a run the
  #   execution count as `[n]`. A cell that never ran from this page has no
  #   state and no mark. The output element keeps `aria-live="off"` and is
  #   `aria-busy="true"` while its cell runs.
  # - Announcements. The run bar has `<p class="run-status" role="status"
  #   aria-live="polite">`, whose text is the last ending: "Cell 2
  #   finished", "Cell 2 failed: ZeroDivisionError" (the error's name, or
  #   just "Cell 2 failed"), "Cell 2 was interrupted", "Cell 2 failed:
  #   <problem message>", "Cell 2 did not run: <refusal message>", "Cell 2
  #   failed: ZeroDivisionError. Run all stopped at cell 2.", "Run all
  #   finished", "The kernel was restarted", "Cell 2 was stopped: the kernel
  #   was restarted". N is the cell's position when the run ends.
  # - Messages. A refusal's `message` (JSON of a 403/404/422/503) and a
  #   `problem` event's `message` are shown, as text, in `<p
  #   class="run-message problem">` in the run bar; a run whose kernel is new
  #   (`"restarted":true`) shows "The kernel was restarted: what earlier
  #   runs defined is gone." there (class `note`). The next Run or Run all
  #   from an idle page clears it.
  # - Shortcuts, in a code cell's editor: Ctrl+Enter or Cmd+Enter runs the
  #   cell and the focus stays; Shift+Enter runs it and moves the focus into
  #   the next cell's editor (it stays in the last cell). Ctrl and Meta are
  #   both bound on every system. When cells cannot run the keys do what
  #   the editor does with them, and nothing runs.
  # - Restart asks in the admin's dialog: "Restart the kernel? Everything
  #   the cells defined is forgotten, and a running cell is stopped. Outputs
  #   on the page stay.", buttons "Restart" and "Cancel".
  # - Interrupt is enabled only while a cell runs or waits; it drops the
  #   waiting cells (back to the state they had) and interrupts the running
  #   one, which keeps what it printed, marked "Interrupted".
  # - Results. When a run ends (finished, failed or interrupted) its
  #   outputs, the count and the code that ran go into the cell's hidden
  #   inputs (`outputs`, `execution_count`, `ran_source`); the page says
  #   "Unsaved changes", and Save writes them. A run ended by a problem
  #   (Jupyter or the kernel failed, not the code) stores nothing: with no
  #   output yet the cell is shown as before the run, its old outputs
  #   included, so a save keeps the file's; outputs that did arrive are
  #   shown but not kept, and the status says "What it printed is shown but
  #   not kept".
  # - Requests. Run, Interrupt and Restart send the run bar's
  #   `data-run-key` in the `X-Motabhai-Run` header; the key is never kept
  #   in a draft. Text appended to a stream output (`append` events) is
  #   added as text to its `<pre>`.
  #   The output is "Out of date" again as soon as the text differs from
  #   the code that ran, and a save then marks it out of date in the file.
  #   A refused run changes no output.
  # - Cell actions re-render the cells: runs are kept by the cell's token
  #   (`_cells.<n>.token`), so a running cell that moves keeps running,
  #   showing its outputs, images included, and its result lands in it.
  #
  # New steps (defined in crates/motabhai/tests/bdd/steps/browser_notebook.rs,
  # except the last, in jupyter.rs):
  #   Then cell {int} is not marked {string}             (holds for a moment)
  #   Then cell {int} is in the run state {string}       (polls `data-run-state`)
  #   Then cell {int} has not run                        (no run state and no
  #                                                       run mark, for a moment)
  #   Then the output of cell {int} does not show {string}  (for a moment)
  #   Then the output of cell {int} has an image made in the page
  #                                                      (a loaded `blob:` image)
  #   Then the run status soon says {string}             (the polite status)
  #   Then every Run button is disabled
  #   Then the button {string} is disabled | is enabled  (polls)
  #   Then the draft of {string} does not contain {string}  (no value of its
  #                                                       pairs, for a moment)
  #   Then the draft of {string} holds no run results
  #   Then the browser keeps no draft of {string}        (for a moment)
  #   When the notebook {string} is given the kernel {string}
  # Reused: the cell steps of browser_notebook.rs, the draft steps of
  # browser_drafts.rs, the notebook and Jupyter steps of notebooks.rs,
  # notebook_save.rs and jupyter.rs (`When the file "<path>" is created`
  # starts a cell waiting for it: such cells loop until the file exists, so
  # no scenario sleeps).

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

  # spec: admin-notebook-execution/Running a cell streams its outputs
  Rule: Running a cell streams its outputs

    @jupyter
    Scenario: Output appears under the cell
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source      |
        | code | print('hi') |
      And the site uses the test Jupyter
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      Then cell 1 is marked "Not run"
      When I click "Run" on cell 1
      Then the output of cell 1 shows "hi"
      And cell 1 is marked "Finished"
      And cell 1 is in the run state "ok"
      And cell 1 is not marked "Not run"

    @jupyter
    Scenario: Output arrives while the cell is running
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source                                                                                              |
        | code | import os, time\nprint('one', flush=True)\nwhile not os.path.exists('go'):\n    time.sleep(0.05)\nprint('two') |
      And the site uses the test Jupyter
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Run" on cell 1
      Then the output of cell 1 shows "one"
      And cell 1 is marked "Running"
      And the output of cell 1 does not show "two"
      When the file "content/blog/n/go" is created
      Then the output of cell 1 shows "two"
      And cell 1 is marked "Finished"

    @jupyter
    Scenario: Progress output shows as it will be saved
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source                                                                                                  |
        | code | import time\nfor i in range(5):\n    print(chr(13) + f'step {i}', end='', flush=True)\n    time.sleep(0.15)\nprint() |
      And the site uses the test Jupyter
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Run" on cell 1
      Then cell 1 is in the run state "ok"
      And the output of cell 1 shows "step 4"
      And the output of cell 1 does not show "step 3"
      When I click "Save"
      Then the browser is soon at "/admin/edit?key=/blog/n&saved"
      And the output of cell 1 shows "step 4"
      And the output of cell 1 does not show "step 3"

    @jupyter
    Scenario: The unsaved code is what runs
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source   | output |
        | code | print(1) | 1      |
      And the site uses the test Jupyter
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I type "print(2)" into cell 1
      Then the output of cell 1 is marked "Out of date"
      When I click "Run" on cell 1
      Then the output of cell 1 shows "2"
      And the output of cell 1 is not marked "Out of date"
      When I type "print(3)" into cell 1
      Then the output of cell 1 is marked "Out of date"

    @jupyter
    Scenario: An error is shown and marked
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source |
        | code | 1/0    |
      And the site uses the test Jupyter
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Run" on cell 1
      Then the output of cell 1 shows "ZeroDivisionError"
      And cell 1 is marked "Failed"
      And cell 1 is in the run state "error"
      And the run status soon says "Cell 1 failed: ZeroDivisionError"

    @jupyter
    Scenario: A plot is shown
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source                                                                                                                                                                                  |
        | code | import base64\nfrom IPython.display import Image, display\ndisplay(Image(data=base64.b64decode('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=='))) |
      And the site uses the test Jupyter
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Run" on cell 1
      Then the output of cell 1 has an image made in the page

    @jupyter
    Scenario: A script in a fresh output does not run
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source                                                                                                    |
        | code | from IPython.display import HTML, display\ndisplay(HTML('<p>FRESH-HTML</p><script>document.title = "pwned"</script>')) |
      And the site uses the test Jupyter
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Run" on cell 1
      Then the output of cell 1 shows "FRESH-HTML"
      And the page title is not "pwned"

    @jupyter
    Scenario: A running cell that is moved keeps its run
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source                                                                                                                                                                                                                                                        |
        | code | import base64, os, time\nfrom IPython.display import Image, display\ndisplay(Image(data=base64.b64decode('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==')))\nwhile not os.path.exists('go'):\n    time.sleep(0.05)\nprint('end') |
        | code | print(5)                                                                                                                                                                                                                                                      |
      And the site uses the test Jupyter
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Run" on cell 1
      Then the output of cell 1 has an image made in the page
      When I click "Move down" on cell 1
      Then cell 1 holds "print(5)"
      And cell 2 is marked "Running"
      And the output of cell 2 has an image made in the page
      When the file "content/blog/n/go" is created
      Then the output of cell 2 shows "end"
      And cell 2 is marked "Finished"
      And cell 1 has not run

  Rule: Results are part of the unsaved post

    @jupyter
    Scenario: Running does not write the file
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source      | output |
        | code | print('hi') | old    |
      And the site uses the test Jupyter
      And the state of the file "content/blog/n/index.ipynb" is remembered
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      Then the page is not marked unsaved
      When I click "Run" on cell 1
      Then the output of cell 1 shows "hi"
      And the page is marked unsaved
      And the browser keeps no draft of "/blog/n"
      When I reload the page
      Then no draft banner is shown
      And the output of cell 1 shows "old"
      And the file "content/blog/n/index.ipynb" is unchanged

    @jupyter
    Scenario: Saving keeps the results
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source      |
        | code | print('hi') |
      And the site uses the test Jupyter
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Run" on cell 1
      Then the output of cell 1 shows "hi"
      When I click "Save"
      Then the browser is soon at "/admin/edit?key=/blog/n&saved"
      And the notebook "content/blog/n/index.ipynb" has "/cells/0/outputs" equal to '[{"name": "stdout", "output_type": "stream", "text": ["hi\n"]}]'
      And the notebook "content/blog/n/index.ipynb" has "/cells/0/execution_count" equal to '1'
      And the page is not marked unsaved
      And requesting "/blog/n/" soon gives "hi"

    @jupyter
    Scenario: A saved run is no longer out of date
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source   | output |
        | code | print(1) | 1      |
      And the record "/blog/n" is saved with the cells:
        | from | kind | source   |
        | 0    |      | print(2) |
      And the site uses the test Jupyter
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      Then the output of cell 1 is marked "Out of date"
      When I click "Run" on cell 1
      Then the output of cell 1 shows "2"
      When I click "Save"
      Then the browser is soon at "/admin/edit?key=/blog/n&saved"
      When I open "/admin/edit?key=/blog/n" in the browser
      Then the output of cell 1 shows "2"
      And the output of cell 1 is not marked "Out of date"
      When I run "build" in the site
      Then the command succeeds
      And the error output does not say "out of date"

    @jupyter
    Scenario: Code edited after its run is saved out of date
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source   | output |
        | code | print(1) | 1      |
      And the site uses the test Jupyter
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I type "print(2)" into cell 1
      And I click "Run" on cell 1
      Then the output of cell 1 shows "2"
      When I type "print(3)" into cell 1
      Then the output of cell 1 is marked "Out of date"
      When I click "Save"
      Then the browser is soon at "/admin/edit?key=/blog/n&saved"
      And the notebook "content/blog/n/index.ipynb" has "/cells/0/source" equal to '["print(3)"]'
      And the notebook "content/blog/n/index.ipynb" has "/cells/0/metadata/motabhai/stale_at" equal to '1'
      And the output of cell 1 shows "2"
      And the output of cell 1 is marked "Out of date"

  # spec: admin-notebook-execution/Drafts do not hold run results
  Rule: Drafts do not hold run results

    @jupyter
    Scenario: A restored draft needs running again
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source   | output |
        | code | print(1) | 1      |
      And the site uses the test Jupyter
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I type "print(6 * 7)" into cell 1
      And I click "Run" on cell 1
      Then the output of cell 1 shows "42"
      When a draft of "/blog/n" is soon kept
      And I open "/admin/edit?key=/blog" in the browser
      And I open "/admin/edit?key=/blog/n" in the browser
      Then the draft banner is shown
      And the draft of "/blog/n" holds no run results
      When I click "Restore"
      Then cell 1 holds "print(6 * 7)"
      And the output of cell 1 shows "1"
      And the output of cell 1 is marked "Out of date"
      And the output of cell 1 does not show "42"

  # spec: admin-notebook-execution/Run all runs in order and stops at an error
  Rule: Run all runs in order and stops at an error

    @jupyter
    Scenario: All cells run in order
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind     | source    |
        | code     | a = 1     |
        | markdown | Between   |
        | code     | b = a + 1 |
        | code     | print(b)  |
      And the site uses the test Jupyter
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Run all"
      Then the output of cell 4 shows "2"
      And cell 1 is marked "Finished"
      And cell 3 is marked "Finished"
      And the run status soon says "Run all finished"

    @jupyter
    Scenario: An error stops the rest
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source          |
        | code | print('first')  |
        | code | 1/0             |
        | code | print('third')  |
      And the site uses the test Jupyter
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Run all"
      Then the output of cell 1 shows "first"
      And cell 2 is marked "Failed"
      And the run status soon says "Run all stopped at cell 2"
      And cell 3 has not run
      And cell 3 is marked "Not run"

    @jupyter
    Scenario: Cells queued behind a running one wait
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source                                                                                                |
        | code | import os, time\nprint('start', flush=True)\nwhile not os.path.exists('go'):\n    time.sleep(0.05) |
        | code | print(2)                                                                                              |
      And the site uses the test Jupyter
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Run all"
      Then the output of cell 1 shows "start"
      And cell 2 is marked "Waiting"
      And cell 2 is in the run state "waiting"
      When the file "content/blog/n/go" is created
      Then the output of cell 2 shows "2"
      And cell 2 is marked "Finished"

  # spec: admin-notebook-execution/A run can be interrupted
  Rule: A run can be interrupted

    @jupyter
    Scenario: A long cell is interrupted
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source                                                                         |
        | code | x = 41                                                                         |
        | code | import time\nprint('start', flush=True)\nwhile True:\n    time.sleep(0.05) |
        | code | print(x + 1)                                                                   |
      And the site uses the test Jupyter
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      Then the button "Interrupt" is disabled
      When I click "Run" on cell 1
      Then cell 1 is marked "Finished"
      And the button "Interrupt" is disabled
      When I click "Run" on cell 2
      Then the output of cell 2 shows "start"
      And the button "Interrupt" is enabled
      When I click "Interrupt"
      Then cell 2 is marked "Interrupted"
      And cell 2 is not marked "Running"
      And the output of cell 2 shows "start"
      And the button "Interrupt" is disabled
      When I click "Run" on cell 3
      Then the output of cell 3 shows "42"

    @jupyter
    Scenario: Interrupting Run all cancels the cells waiting
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source                                                                         |
        | code | import time\nprint('start', flush=True)\nwhile True:\n    time.sleep(0.05) |
        | code | print('later')                                                                 |
      And the site uses the test Jupyter
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Run all"
      Then the output of cell 1 shows "start"
      And cell 2 is marked "Waiting"
      When I click "Interrupt"
      Then cell 1 is marked "Interrupted"
      And cell 2 has not run
      And cell 2 is marked "Not run"

  # spec: admin-notebook-execution/The kernel can be restarted
  Rule: The kernel can be restarted

    @jupyter
    Scenario: Restart forgets variables
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source                |
        | code | x = 1\nprint('set')   |
        | code | print(x)              |
      And the site uses the test Jupyter
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Run" on cell 1
      Then the output of cell 1 shows "set"
      When I click "Restart"
      Then the page soon shows "Restart the kernel?"
      When I click "Cancel"
      Then the page soon stops showing "Restart the kernel?"
      When I click "Run" on cell 2
      Then the output of cell 2 shows "1"
      When I click "Restart"
      Then the page soon shows "Restart the kernel?"
      When I click "Restart"
      Then the run status soon says "The kernel was restarted"
      And the output of cell 1 shows "set"
      When I click "Run" on cell 2
      Then the output of cell 2 shows "NameError"
      And cell 2 is marked "Failed"

    @jupyter
    Scenario: A cell whose kernel dies keeps the outputs it had
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source                                                   | output |
        | code | import os, signal; os.kill(os.getpid(), signal.SIGKILL)  | old    |
      And the site uses the test Jupyter
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Run" on cell 1
      Then the page soon shows "The kernel stopped"
      And cell 1 is marked "Failed"
      And the output of cell 1 shows "old"
      When I click "Save"
      Then the browser is soon at "/admin/edit?key=/blog/n&saved"
      And the notebook "content/blog/n/index.ipynb" has "/cells/0/outputs/0/text" equal to '["old"]'
      And the notebook "content/blog/n/index.ipynb" has "/cells/0/execution_count" equal to '1'
      And the output of cell 1 shows "old"

    @jupyter
    Scenario: A dead kernel is reported
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source                                                   |
        | code | import os, signal; os.kill(os.getpid(), signal.SIGKILL)  |
        | code | print(1)                                                 |
      And the site uses the test Jupyter
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Run" on cell 1
      Then the page soon shows "The kernel stopped"
      And cell 1 is marked "Failed"
      When I click "Run" on cell 2
      Then the output of cell 2 shows "1"
      And the page soon shows "The kernel was restarted"

  # spec: admin-notebook-execution/Run state is announced and operable by keyboard
  Rule: Run state is announced and operable by keyboard

    @jupyter
    Scenario: Typing continues while a cell runs
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source                                                                                                              |
        | code | import os, time\nprint('start', flush=True)\nwhile not os.path.exists('go'):\n    time.sleep(0.05)\nprint('end') |
        | code | y = 0                                                                                                               |
      And the site uses the test Jupyter
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I click "Run" on cell 1
      Then the output of cell 1 shows "start"
      When I type "abc" into cell 2
      And the file "content/blog/n/go" is created
      Then the output of cell 1 shows "end"
      And the cursor is in cell 2
      When I type "def"
      Then cell 2 holds "abcdef"
      And cell 1 is in the run state "ok"

    @jupyter
    Scenario: Cells run from the keyboard and the ending is announced
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source          |
        | code | print('first')  |
        | code | print('second') |
      And the site uses the test Jupyter
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      And I press "Control+Enter" in cell 1
      Then the output of cell 1 shows "first"
      And the run status soon says "Cell 1 finished"
      And the cursor is in cell 1
      And cell 1 holds "print('first')"
      When I press "Shift+Enter" in cell 1
      Then the cursor is in cell 2
      When I press "Meta+Enter" in cell 2
      Then the output of cell 2 shows "second"
      And the run status soon says "Cell 2 finished"
      And the cursor is in cell 2
      And cell 2 holds "print('second')"

  Rule: The page says whether cells can run

    Scenario: Controls are disabled without the setting
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source   |
        | code | print(1) |
      And the site's Jupyter is a stand-in that answers the probes and refuses anything else
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      Then every Run button is disabled
      And the button "Run all" is disabled
      And the button "Interrupt" is disabled
      And the button "Restart" is disabled
      And the page shows "[notebook] execute = true"
      When I press "Control+Enter" in cell 1
      Then cell 1 has not run
      And Jupyter was not invoked at all

    Scenario: A missing kernel is named when Run is clicked
      Given the notebook "content/blog/n/index.ipynb" with the cells:
        | kind | source   | output |
        | code | print(1) | 1      |
      And the site's Jupyter is a stand-in that has only the python3 kernel
      And running cells is turned on in the site
      When the server is started in the site
      And I open "/admin/edit?key=/blog/n" in the browser
      Then the button "Run all" is enabled
      When the notebook "content/blog/n/index.ipynb" is given the kernel "julia-1.9"
      And I click "Run" on cell 1
      Then the page soon shows 'kernel "julia-1.9" is not installed'
      And the page shows "Installed kernels: python3"
      And cell 1 is marked "Failed"
      And the output of cell 1 shows "1"
      And no Jupyter server or kernel was started
