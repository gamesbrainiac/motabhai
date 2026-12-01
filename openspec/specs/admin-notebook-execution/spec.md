# admin-notebook-execution Specification

## Purpose

Lets the author of a notebook post run its code cells from the admin and keep the results, under rules that make running code a deliberate, local, per-site decision.

## Requirements

### Requirement: Running is off unless the site turns it on
Running cells SHALL be possible only when `motabhai.toml` has `execute = true` under `[notebook]`. The default SHALL be `false`. `[notebook]` SHALL also accept `jupyter` (the command or path of the Jupyter program, default `"jupyter"`) and `timeout` (seconds one cell may run in an executing build, a positive integer, default 600). Values of the wrong type SHALL be configuration errors at their location.

#### Scenario: A site without the setting cannot run cells
- **GIVEN** a site with a notebook post and no `[notebook]` table
- **WHEN** a run is requested for one of its cells
- **THEN** the request is refused, saying running is not turned on for this site, and no process is started

#### Scenario: The setting is validated
- **GIVEN** `[notebook]` with `execute = "yes"`
- **WHEN** the project is loaded
- **THEN** a configuration problem is reported at that line

#### Scenario: Turning running off stops Jupyter
- **GIVEN** a cell running in a site's kernel
- **WHEN** `execute` is set to `false` and the page interrupts the cell, or any admin page is loaded
- **THEN** the cell's run ends and no Jupyter process of the site remains

### Requirement: Running is refused off loopback
Cells SHALL run only when the dev server listens on a loopback address. On any other address the run endpoints SHALL refuse every request whatever the configuration, as the admin itself is refused there.

#### Scenario: A server on another address runs nothing
- **GIVEN** a site with `execute = true` served on a non-loopback address
- **WHEN** a run is requested
- **THEN** the request is refused and no process is started

### Requirement: Run requests pass the admin's guard
Every endpoint that runs, interrupts or restarts SHALL be subject to the admin's guard: requests whose `Host` is not this machine, and requests a browser reports as coming from another site, SHALL be refused. These endpoints SHALL accept only POST. The record named SHALL exist and be a notebook record, else the request is refused.

#### Scenario: A run sent from another site is refused
- **WHEN** a run request arrives with an `Origin` of another site
- **THEN** it is refused and nothing runs

#### Scenario: A run for a Markdown record is refused
- **WHEN** a run is requested naming a record whose format is Markdown
- **THEN** it is refused and nothing runs

#### Scenario: A GET cannot run code
- **WHEN** the run endpoint is requested with GET
- **THEN** the response is "method not allowed" and nothing runs

#### Scenario: Another origin is refused even with the run key
- **WHEN** a run request carrying the page's run key has an `Origin` of `null`, of another port, or of `localhost` for a server asked as `127.0.0.1`, or no `Origin` and `Sec-Fetch-Site: cross-site`, or a foreign `Host`
- **THEN** it is refused and nothing runs

### Requirement: Run requests carry the page's run key
The dev server SHALL make a secret run key when it starts, never logged. A notebook's edit page SHALL carry it only while running is on. Requests that run, interrupt or restart SHALL send it in the `X-Motabhai-Run` header, compared in constant time; without it, or with another, they SHALL be refused and nothing invoked. No admin response SHALL grant a cross-site request.

#### Scenario: A run without the run key is refused
- **GIVEN** a site with `execute = true`
- **WHEN** a run is requested without the run key, or with a wrong one
- **THEN** the request is refused as not authorised and no process is started

#### Scenario: A run with the page's run key runs
- **GIVEN** the run key read from a notebook's edit page
- **WHEN** a run is requested with it
- **THEN** the cell runs

### Requirement: Code runs only when asked
No code SHALL be executed by opening an edit page, editing, previewing, saving, restoring a draft, building without `--execute`, or starting the server. Only an explicit Run, Run all or Restart-and-run-all by the user SHALL execute code, and only the code of the cells that action names.

#### Scenario: Opening and saving run nothing
- **GIVEN** a notebook whose code cell would create the file "ran.txt"
- **WHEN** its edit page is opened, a Markdown cell is edited, the preview updates and the page is saved
- **THEN** "ran.txt" does not exist and no Jupyter process was started

### Requirement: The page says whether cells can run
The edit page of a notebook post SHALL show Run on each code cell and Run all, Interrupt and Restart for the notebook. When running is not possible the controls SHALL be disabled and the page SHALL say why, with one of: running is not turned on for this site (naming the setting), the server is not on a loopback address, Jupyter was not found (naming the command looked for), or the notebook's kernel is not installed (naming it and the kernels that are). Editing and saving SHALL be unaffected.

#### Scenario: Controls are disabled without the setting
- **WHEN** a notebook post's edit page is opened on a site without `execute = true`
- **THEN** the Run buttons are disabled and the page names `[notebook] execute = true`

#### Scenario: Jupyter is missing
- **GIVEN** `execute = true` and a `jupyter` setting naming a command that does not exist
- **WHEN** the edit page is opened
- **THEN** the Run buttons are disabled and the page says Jupyter was not found, naming the command

#### Scenario: The kernel is missing
- **GIVEN** a notebook whose kernelspec names "julia-1.9" on a machine with only "python3"
- **WHEN** Run is clicked
- **THEN** nothing runs and the page says the kernel "julia-1.9" is not installed and lists "python3"

### Requirement: Jupyter is started on demand and kept private
The first run in a server session SHALL start the Jupyter server as a child process, bound to a loopback address on a free port, protected by a random token made for that session, with no browser opened. The token and the port SHALL never be sent to the admin's pages. The child SHALL be stopped, with its kernels, when the dev server stops. A Jupyter server that fails to start or exits SHALL be reported on the page with its last error output, and the next run SHALL try to start it again.

#### Scenario: Nothing starts before the first run
- **WHEN** the dev server starts on a site with `execute = true` and pages are edited without running
- **THEN** no Jupyter process exists

#### Scenario: The token stays on the server
- **WHEN** a cell is run
- **THEN** no response or page sent to the browser contains the Jupyter token or port

#### Scenario: Stopping the server stops Jupyter
- **GIVEN** a cell has been run
- **WHEN** the dev server is stopped
- **THEN** the Jupyter process and its kernel processes are gone

#### Scenario: A Jupyter that fails to start is reported
- **GIVEN** a `jupyter` setting naming a program that exits with an error message
- **WHEN** Run is clicked
- **THEN** the page shows that Jupyter could not start, with that message

### Requirement: Each notebook has its own kernel, working in its directory
Each notebook record and language SHALL have one kernel, of the kind its `metadata.kernelspec.name` names, started on its first run and reused after, so later cells see what earlier ones defined. The kernel's working directory SHALL be the record's directory, so relative paths reach the post's attachments. Two notebooks SHALL NOT share a kernel.

#### Scenario: State carries between cells
- **WHEN** a cell "x = 41" is run and then a cell "print(x + 1)" is run
- **THEN** the second cell's output is "42"

#### Scenario: A cell can read an attachment
- **GIVEN** a notebook post with the attachment "data.csv"
- **WHEN** a cell that opens "data.csv" by that name is run
- **THEN** it succeeds

#### Scenario: Notebooks do not share variables
- **GIVEN** "x = 1" was run in one notebook post
- **WHEN** "print(x)" is run in another
- **THEN** the output is a NameError

### Requirement: Running a cell streams its outputs
Run SHALL execute the cell's code as it is in the editor, saved or not. The cell SHALL be marked running, its previous outputs cleared, and each output SHALL appear under the cell as it is produced, rendered and sanitised as stored outputs are. When it finishes the cell SHALL show its outputs, stop being marked "Out of date" or "Not run", and be marked failed if it raised an error. Ctrl/Cmd+Enter in a code cell SHALL run it; Shift+Enter SHALL run it and move to the next cell.

#### Scenario: Output appears under the cell
- **WHEN** a cell "print('hi')" is run
- **THEN** "hi" soon shows under that cell and the cell is not marked "Not run"

#### Scenario: Output arrives while the cell is running
- **WHEN** a cell that prints "one", waits, then prints "two" is run
- **THEN** "one" shows while the cell is still marked running, and "two" later

#### Scenario: Long printed output is sent once and bounded
- **WHEN** a cell prints 2000 lines
- **THEN** all of them show, and what the server sent is less than three times their size; a stream output keeps at most 1 MiB, saying how much it dropped

#### Scenario: The unsaved code is what runs
- **GIVEN** a saved cell "print(1)"
- **WHEN** it is changed to "print(2)" and run without saving
- **THEN** the output is "2"

#### Scenario: An error is shown and marked
- **WHEN** a cell "1/0" is run
- **THEN** the traceback naming ZeroDivisionError shows under the cell and the cell is marked failed

#### Scenario: A plot is shown
- **WHEN** a cell that displays a PNG image is run
- **THEN** an image shows under the cell

#### Scenario: A script in a fresh output does not run
- **WHEN** a cell that displays HTML containing a script changing the page's title is run
- **THEN** the page's title is unchanged

### Requirement: Results are part of the unsaved post
A run's outputs and execution count SHALL replace the cell's stored ones in the edit form, mark the page as having unsaved changes, and be written to the notebook file only by Save. Leaving without saving SHALL leave the file's outputs as they were. A saved run SHALL clear the cell's out-of-date record. Outputs SHALL be stored in the standard notebook form, so Jupyter tools show them.

#### Scenario: Running does not write the file
- **WHEN** a cell is run and the page is reloaded without saving
- **THEN** the notebook file is unchanged

#### Scenario: Saving keeps the results
- **WHEN** a cell "print('hi')" is run and the page is saved
- **THEN** the notebook file's cell has a stream output "hi\n" and an execution count, and the built page shows "hi"

#### Scenario: A saved run is no longer out of date
- **GIVEN** a cell saved as out of date
- **WHEN** it is run and the page is saved
- **THEN** the cell is not marked "Out of date" on the next visit and the build prints no warning for the post

### Requirement: Drafts do not hold run results
Draft recovery SHALL NOT keep outputs produced by runs. A restored draft SHALL show each cell with the outputs the file has, marked "Out of date" where the restored source differs from the file's.

#### Scenario: A restored draft needs running again
- **GIVEN** a cell was edited and run, and the page left without saving
- **WHEN** the draft is restored
- **THEN** the cell has the edited source, the file's old output, and is marked "Out of date"

### Requirement: Run all runs in order and stops at an error
Run all SHALL run every code cell with non-empty source from top to bottom, one at a time, in the notebook's kernel. It SHALL stop at the first cell that raises an error, leaving later cells as they were and saying which cell stopped it. Cells queued but not yet run SHALL be marked as waiting.

#### Scenario: All cells run in order
- **GIVEN** cells "a = 1", "b = a + 1" and "print(b)"
- **WHEN** "Run all" is clicked
- **THEN** the third cell soon shows "2"

#### Scenario: An error stops the rest
- **GIVEN** cells "print('first')", "1/0" and "print('third')"
- **WHEN** "Run all" is clicked
- **THEN** "first" shows, the second cell is marked failed, and the third cell has not run

### Requirement: A run can be interrupted
Interrupt SHALL interrupt the running cell and cancel cells waiting behind it. The interrupted cell SHALL show the outputs it produced and be marked interrupted. The kernel SHALL keep its state. Interrupt SHALL be disabled when nothing is running.

#### Scenario: A long cell is interrupted
- **GIVEN** a cell that prints "start" then sleeps for a minute is running
- **WHEN** "Interrupt" is clicked
- **THEN** the cell soon stops being marked running, shows "start", and a later run of "print(1)" works

### Requirement: The kernel can be restarted
Restart SHALL, after confirmation, stop the notebook's kernel and start a fresh one, cancelling anything running, so earlier definitions are gone. It SHALL NOT change outputs on the page. A kernel that dies on its own SHALL be reported on the page, mark the running cell failed, and be replaced by a fresh kernel on the next run.

#### Scenario: Restart forgets variables
- **GIVEN** "x = 1" was run
- **WHEN** "Restart" is confirmed and "print(x)" is run
- **THEN** the output is a NameError

#### Scenario: A dead kernel is reported
- **WHEN** a cell that kills its own process is run
- **THEN** the page says the kernel stopped and the cell is marked failed, and a later run starts a new kernel

### Requirement: Run state is announced and operable by keyboard
Running, waiting, finished, failed and interrupted states SHALL be exposed to assistive technology, with a polite announcement when a run finishes or fails. Every run control SHALL be reachable and operable by keyboard, and output arriving SHALL NOT move focus or the cursor.

#### Scenario: Typing continues while a cell runs
- **WHEN** a slow cell is running and text is typed into another cell
- **THEN** the text goes into that cell and focus stays there when the output arrives

### Requirement: Idle kernels are stopped
A notebook's kernel SHALL be stopped after 30 minutes without a run for that notebook, and the Jupyter server after all kernels have stopped and a further 5 minutes pass. A later run SHALL start them again without the user doing anything else, with earlier definitions gone and the page saying the kernel was restarted.

#### Scenario: An idle kernel is stopped and comes back
- **GIVEN** a cell was run and the idle time has passed
- **WHEN** another cell is run
- **THEN** it runs in a fresh kernel and the page says the kernel was restarted
