# notebook-build-execution Specification

## Purpose

Lets a build re-run notebook posts before publishing them, so that the published outputs are guaranteed to come from the published code, for sites that want that guarantee and have the environment for it.

## Requirements

### Requirement: An executing build is asked for by a flag
`motabhai build` SHALL accept `--execute`. Without it a build SHALL execute nothing. With it, every notebook record that would be built (all languages, not hidden ones) SHALL be executed from a fresh kernel, top to bottom, before the site is rendered. The flag SHALL be the consent to run code: it SHALL work whether or not `[notebook] execute` is set, since that setting governs the admin. `motabhai serve` and `motabhai deploy` SHALL NOT accept the flag.

#### Scenario: Without the flag nothing runs
- **GIVEN** a notebook whose code cell would create "ran.txt"
- **WHEN** `motabhai build` is run
- **THEN** "ran.txt" does not exist

#### Scenario: With the flag notebooks run
- **GIVEN** a notebook post with the cell "print(6 * 7)" and no stored output
- **WHEN** `motabhai build --execute` is run
- **THEN** the built page shows "42"

#### Scenario: Hidden posts are not run
- **GIVEN** a hidden notebook post whose cell would create "ran.txt"
- **WHEN** `motabhai build --execute` is run
- **THEN** "ran.txt" does not exist

#### Scenario: A site without notebooks builds as usual
- **WHEN** `motabhai build --execute` is run on a site with no notebook records on a machine without Jupyter
- **THEN** the build succeeds

### Requirement: Fresh outputs are published, sources are untouched
An executing build SHALL publish the outputs of that run in place of the stored ones, rendered and sanitised as stored outputs are, and SHALL NOT modify any file under `content/`. It SHALL NOT print the out-of-date warning for posts it executed.

#### Scenario: The published output is the fresh one
- **GIVEN** a cell "print(2)" whose stored output is "1"
- **WHEN** `motabhai build --execute` is run
- **THEN** the built page shows "2" and not "1", and the notebook file still stores "1"

#### Scenario: The notebook file is not rewritten
- **WHEN** `motabhai build --execute` is run
- **THEN** every file under "content/" has the bytes and modification time it had before

### Requirement: Notebooks run in their own directory with the site's Jupyter
Each notebook SHALL be executed with the Jupyter program named by `[notebook] jupyter`, with the kernel its kernelspec names, and with the record's directory as the working directory. Each cell SHALL be allowed `[notebook] timeout` seconds.

#### Scenario: A cell reads an attachment during the build
- **GIVEN** a notebook post with the attachment "data.csv" and a cell printing its first line
- **WHEN** `motabhai build --execute` is run
- **THEN** the built page shows that line

#### Scenario: A slow cell times out
- **GIVEN** `timeout = 1` and a cell that sleeps for 30 seconds
- **WHEN** `motabhai build --execute` is run
- **THEN** the build fails naming the post, the cell and the timeout

### Requirement: A failing cell fails the build
When a cell raises an error during an executing build, the build SHALL fail with a non-zero exit, a problem naming the notebook file, the cell's position and the error's name and message, and SHALL write no output for the site that a later successful build would not have written. Every notebook SHALL be executed before the build gives up, so all failures are reported at once. A cell tagged `raises-exception` SHALL be allowed to fail, and its error output published.

#### Scenario: An error stops the build
- **GIVEN** a notebook post whose second code cell is "1/0"
- **WHEN** `motabhai build --execute` is run
- **THEN** the command fails with a problem naming the notebook, "cell 2" and "ZeroDivisionError"

#### Scenario: Two failing posts are both reported
- **GIVEN** two notebook posts that each raise an error
- **WHEN** `motabhai build --execute` is run
- **THEN** the command fails and names both

#### Scenario: An expected error is published
- **GIVEN** a cell "1/0" tagged "raises-exception"
- **WHEN** `motabhai build --execute` is run
- **THEN** the build succeeds and the page shows the ZeroDivisionError traceback

### Requirement: Missing tools are reported before anything is built
When `--execute` is given, the site has notebook records to run, and the Jupyter program, its `nbconvert` command or a notebook's kernel cannot be found, the build SHALL fail before rendering with a problem saying which is missing, which notebook needs it, and how the `jupyter` setting names the program.

#### Scenario: No Jupyter
- **GIVEN** a site with a notebook post and a `jupyter` setting naming a command that does not exist
- **WHEN** `motabhai build --execute` is run
- **THEN** the command fails saying Jupyter was not found, naming the command, and the output directory is not written

#### Scenario: No kernel
- **GIVEN** a notebook whose kernelspec names a kernel that is not installed
- **WHEN** `motabhai build --execute` is run
- **THEN** the command fails naming the notebook and the kernel

### Requirement: Build hooks see an executing build as a build
The `[hooks]` commands for `build` SHALL run around an executing build as around any build, with execution happening after the "before" hooks, so a hook may prepare the environment the notebooks need.

#### Scenario: A before-build hook prepares data
- **GIVEN** a before-build hook that writes "data.csv" beside a notebook post, and a cell that reads it
- **WHEN** `motabhai build --execute` is run
- **THEN** the build succeeds and the page shows the data
