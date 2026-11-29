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
motabhai serve --host 0.0.0.0     # let other machines connect; turns the admin off
motabhai serve --output /tmp/site # build somewhere other than public/
```

The flags are listed in the [command line reference](/cli).

The server builds the site into the output directory, serves it, and
watches the project. It prints the address it serves at, and the admin's.
When a file in `content/`, `models/`, `flowblocks/`, `templates/`,
`databags/`, `assets/`, `themes/` or `motabhai.toml` changes, it
rebuilds incrementally, prints what it rebuilt, and every open page
reloads itself. A change that rebuilds nothing does not reload anything.
Requests wait for a running rebuild, so you never see a half-built page.
Changes to `motabhai.toml`, such as a new `url` or `theme`, apply without
a restart.

- **Base path.** The site is served under its base path. With
  `url = "https://user.github.io/repo/"` it is at
  `http://127.0.0.1:5000/repo/`, and `/` redirects there, so links behave
  exactly as they will once published.
- **Errors.** A build error is printed in the terminal and shown over the
  page in the browser until it is fixed. The previous output is still
  served meanwhile.
- **404.** A missing path is answered with the site's own `404.html`, if it
  has one, with status 404. Without one, a short page says nothing is
  built there.
- **Directories.** `/about` redirects to `/about/`.
- **Tailwind** runs in watch mode, if the site uses it.

The server injects a small live reload script into every HTML page it
serves; the files in the output directory do not contain it. The script
listens on `/__motabhai/events`. Responses are sent with
`Cache-Control: no-store`, so the browser never shows an old copy. Build
hooks do not run under `motabhai serve`; see [Build hooks](/hooks).

## The admin UI

The dev server also serves an admin UI at `/admin/`,
<http://127.0.0.1:5000/admin/> by default. It is part of the binary, has
no accounts, and is meant for one person editing their own site on their
own machine. A build does not include it. It needs JavaScript, which
every browser has on by default.

- **The admin bar** on every page leads to the tree (**Pages**), **New**,
  **Themes** and **View site**.
- **The tree** lists every page with its path and model, as on the
  [quickstart](/quickstart) page. Hidden pages are marked, and on a site
  with [translations](/translations) each page has a link per language.
- **Edit forms** come from the page's model, with one input per field
  type: text inputs, text areas, number inputs, checkboxes, date inputs,
  select boxes and checkbox groups. `strings` fields take one item per
  line. Each field's `description` is shown as help text, and placeholders
  show the default value. "Page settings" holds the system fields `_slug`,
  `_template`, `_hidden`, `_discoverable` and `_redirect_from`. `_hidden`
  and `_discoverable` are Yes, No or Inherit, and `_redirect_from` takes
  one URL per line. The root page has no `_slug` or `_redirect_from`.
- **The flow block editor** adds, removes and reorders the blocks of a
  `flow` field. Its buttons change the form; nothing is written until you
  save.
- **A live preview** of the page sits beside the form on wide screens and
  reloads after each save. **View** opens the page in a new tab. A hidden
  page is not built, so it has neither.
- **Save** with the button below the form, or with Ctrl+S (Cmd+S on a
  Mac). Invalid input is shown again with each problem and its error code,
  and nothing is written.
- **New** in the admin bar creates a page. It has a shortcut for each page
  whose model sets `[children] model`, such as "New Blog post" for a blog,
  and a choice of parent for a page anywhere else. The "+" on a row of the
  tree and "Add child" on a form add a page under that one. Where the
  parent allows several models, the form has a choice of model. The ID is
  suggested from the title, and made from it if left empty.
- **Pages** can be moved, renamed and deleted. Moving a page moves its
  directory, with its children, translations and attachments. Deleting
  asks first, and removes the page's directory with the pages and
  attachments in it. The root page can be neither moved nor deleted.
- **Themes** in the admin bar lists the installed [themes](/themes), marks
  the one in use, and changes the one the site uses, by rewriting `theme`
  in `motabhai.toml`. It also lists the site's own templates and assets,
  which replace the theme's.
- **Attachments** can be uploaded, several at a time, and deleted.
  Uploading a file with the name of an existing attachment replaces it. An
  upload can be up to 256 MB. Only the file's own name is used, and a name
  that would make it a content file, such as `index.md`, or that starts
  with a dot is refused (`motabhai::admin::invalid_attachment`). A page
  whose model turns attachments off takes none.
- **Translations** are edited in their own form, which shows the primary
  language's values as placeholders, and saved to `index.<code>.md`.
  Deleting a translation removes only that file.
- **The Edit button.** Every page the dev server serves has an Edit button
  in the corner that opens that page's form. On tag pages and further
  pages of a list, it opens the page they belong to. The preview inside
  the admin does not show it.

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
