+++
title = "Dev server and admin UI"
nav_title = "Dev server and admin"
section = "guide"
order = 110
summary = "motabhai serve rebuilds on every change, reloads the browser and shows build errors over the page. It also serves the admin UI, for editing content in the browser."
+++

## motabhai serve

```sh
motabhai serve                    # http://127.0.0.1:5000/
motabhai serve --port 8080
motabhai serve --port 0           # pick a free port
motabhai serve --output /tmp/site # build somewhere other than public/
```

The server builds the site into the output directory, serves it, and
watches the project. When a file in `content/`, `models/`, `flowblocks/`,
`templates/`, `databags/`, `assets/` or `motabhai.toml` changes, it
rebuilds incrementally, and every open page reloads itself. A change that
rebuilds nothing does not reload anything. Requests wait for a running
rebuild, so you never see a half-built page.

- **Base path.** The site is served under its base path. With
  `url = "https://user.github.io/repo/"` it is at
  `http://127.0.0.1:5000/repo/`, and `/` redirects there, so links behave
  exactly as they will once published.
- **Errors.** A build error is printed in the terminal and shown over the
  page in the browser until it is fixed. The previous output is still
  served meanwhile.
- **404.** A missing path is answered with the site's own `404.html`, if it
  has one, with status 404.
- **Directories.** `/about` redirects to `/about/`.
- **Tailwind** runs in watch mode, if the site uses it.

The server injects a small live reload script into every HTML page it
serves; the files in the output directory do not contain it. Build hooks
do not run under `motabhai serve`; see [Build hooks](/hooks).

## The admin UI

The dev server also serves an admin UI at `/admin/`,
<http://127.0.0.1:5000/admin/> by default. It is part of the binary, has
no accounts, and is meant for one person editing their own site on their
own machine.

- **The tree** lists every page with its path and model, as on the
  [quickstart](/quickstart) page.
- **Edit forms** come from the page's model, with one input per field
  type: text inputs, text areas, number inputs, checkboxes, date inputs,
  select boxes and checkbox groups. `strings` fields take one item per
  line. Each field's `description` is shown as help text, and placeholders
  show the default value. "Page settings" holds the system fields `_slug`,
  `_template`, `_hidden`, `_discoverable` and `_redirect_from`.
- **The flow block editor** adds, removes and reorders the blocks of a
  `flow` field.
- **A live preview** of the page sits beside the form on wide screens and
  reloads after each save.
- **Save** with the button below the form, or with Ctrl+S (Cmd+S on a
  Mac). Invalid input is shown again with each problem and its error code,
  and nothing is written.
- **New** in the admin bar creates a page. It has a shortcut for each page
  whose model sets `[children] model`, such as "New Blog post" for a blog,
  and a choice of parent for a page anywhere else. The "+" on a row of the
  tree and "Add child" on a form add a page under that one. The ID is
  suggested from the title.
- **Pages** can be moved, renamed and deleted. Moving a page moves its
  directory, with its children, translations and attachments.
- **Themes** in the admin bar lists the installed [themes](/themes) and
  changes the one the site uses, by rewriting `theme` in `motabhai.toml`.
- **Attachments** can be uploaded and deleted. Uploading a file with the
  name of an existing attachment replaces it.
- **Translations** are edited in their own form, which shows the primary
  language's values as placeholders, and saved to `index.<code>.md`.
- **The Edit button.** Every page the dev server serves has an Edit button
  in the corner that opens that page's form. On tag pages and further
  pages of a list, it opens the page they belong to.

### How it writes files

Saving rewrites only what changed. A value you did not touch is left
exactly as written, comments and formatting in the front matter survive,
and the body is kept byte for byte unless you changed it. Fields you
empty are removed from the file, so the default applies again. The admin
reads the files afresh on every request, so edits made in your editor show
up at once, and the reverse.

There is no undo, and two tabs saving the same page overwrite each other.
Keep the site in version control.

### Safety rules

The admin can write to your files, so it only answers this machine:

- It is **only served on a loopback address**. With the default
  `--host 127.0.0.1` it is on. With any other address, such as
  `--host 0.0.0.0` to try the site from a phone, the server says the admin
  is off, and `/admin/` is the site's 404.
- It answers only requests whose `Host` is `localhost` or a loopback IP,
  which defeats DNS rebinding.
- It refuses writes that a browser marks as coming from another site
  (through `Sec-Fetch-Site` or `Origin`), so a web page you visit cannot
  post to it.

### Limits

- The admin needs a site that loads. If a content or model file is broken,
  every admin page shows the error report instead, and the file has to be
  fixed in an editor.
- `/admin/` shadows a page at `/admin/` when the base path is `/`.
- Moving a page does not update links to its old URL or add a
  `_redirect_from`.
- `_model` cannot be changed in the admin, and date-times are plain text
  inputs.
