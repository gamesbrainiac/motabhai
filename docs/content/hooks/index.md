+++
title = "Build hooks"
section = "publish"
order = 130
summary = "Shell commands that run before and after a build. They are motabhai's extension mechanism for now: generate input before the build, or post-process the output after it."
+++

## The `[hooks]` table

```toml
[hooks]
before_build = ["./scripts/fetch-data.sh"]
after_build = [
  "npx -y pagefind --site \"$MOTABHAI_OUTPUT\"",
]
```

| Key | Type | Meaning |
|---|---|---|
| `before_build` | list of strings | Commands run before the site is built. |
| `after_build` | list of strings | Commands run after the site is built, and before a deploy. |

Both keys are optional. Each is a list of commands, even for one command;
a plain string, or a misspelt key, is a config error (`motabhai::toml`).

## How hooks run

- `motabhai build` and `motabhai deploy` run hooks. `motabhai serve` does
  **not**, so a hook that writes into the project cannot start an endless
  loop of rebuilds.
- Commands run one at a time, in the order listed, in the project root,
  whichever directory you ran motabhai from.
- Each command runs through `sh -c` (`cmd /C` on Windows), so pipes,
  `&&`, quoting and variables work as in a shell.
- motabhai prints `running <command>` before each one. What the command
  prints goes to the terminal, and it has no standard input.
- Two environment variables are set:

  | Variable | Value |
  |---|---|
  | `MOTABHAI_ROOT` | The project root. |
  | `MOTABHAI_OUTPUT` | The absolute path of the output directory, `public/` or whatever `--output` names. |

- A command that exits with a non-zero status, or that the shell cannot
  start, stops everything with `motabhai::hook::failed`, naming the command
  and how it ended. A failing `before_build`
  hook stops the build before anything is built, and the commands after it
  do not run. A failing `after_build` hook fails the command, and with
  `motabhai deploy` nothing is deployed.

Because `after_build` runs before a deploy, what it writes into the output
is deployed too.

## Examples

### Search with Pagefind

[Pagefind](https://pagefind.app) indexes a built static site and writes a
search index and UI beside it:

```toml
[hooks]
after_build = ["npx -y pagefind --site \"$MOTABHAI_OUTPUT\""]
```

Then add its UI to a template:

```jinja
<link href="{{ '/pagefind/pagefind-ui.css'|url }}" rel="stylesheet">
<script src="{{ '/pagefind/pagefind-ui.js'|url }}"></script>
<div id="search"></div>
<script>
  window.addEventListener("DOMContentLoaded", () => {
    new PagefindUI({ element: "#search" });
  });
</script>
```

The `pagefind/` directory is written after the build, so `motabhai serve`,
which runs no hooks, does not have it. Run `motabhai build` once and serve
`public/` with any static server to try search locally.

### Generating a databag

A `before_build` hook can write files that the build then reads, such as a
databag made from an API or another repository:

```toml
[hooks]
before_build = ["curl -fsSL https://example.com/team.toml -o databags/team.toml"]
```

Since `motabhai serve` does not run it, run `motabhai build` (or the
command itself) when the data should be refreshed.

### Checking the output

```toml
[hooks]
after_build = ["test -f \"$MOTABHAI_OUTPUT/404.html\""]
```

A failing check stops a deploy.
