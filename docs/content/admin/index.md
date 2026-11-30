+++
title = "The admin UI"
nav_title = "Admin UI"
section = "guide"
order = 111
summary = "The browser admin that motabhai serve provides: a dashboard, a page tree, forms and a code editor with a live preview, a media library, databags, search, shortcuts and deploying."
+++

`motabhai serve` also serves an admin UI at `/admin/`,
<http://127.0.0.1:5000/admin/> by default. It is part of the binary, has
no accounts, and is meant for one person editing their own site on their
own machine. A build does not include it. It needs JavaScript, which
every browser has on by default.

![The dashboard: the last build, the size of the site, the pages changed most recently and the deploy targets](admin-dashboard.png)

## Getting around

- **The shell.** Every admin page has a sidebar and a top bar. The
  sidebar holds the site's name, the navigation (**Dashboard**, **Pages**,
  **New**, **Themes**, **Media**, **Databags**) and the page tree. The top
  bar shows where you are, the build status, the actions of the page you
  are on, **View site**, and the theme toggle.
- **The build status** in the top bar says whether the dev server is
  building, has built, or failed to build, and changes as builds happen,
  without reloading the page. It leads to the dashboard, which shows the
  error report of a failed build: the same report the terminal prints.
- **The page tree** in the sidebar shows the top-level pages and the
  branches leading to the page you are editing, which is highlighted.
  The arrow beside a page opens or closes the pages under it; they are
  fetched as the branch opens, a hundred at a time with a "Show more"
  button after them, so a large blog does not slow every page down. The
  admin remembers which branches you opened or closed, per site, in your
  browser. Hidden pages are marked, a site with
  [translations](/translations) has a link per language on each row
  (struck through where the page is not translated yet), and the "+" on a
  row adds a page under it.
- **Filter pages**, above the tree, narrows it as you type to the pages
  whose title (in any language), ID or path contains what you typed,
  shown inside their parents. Enter opens the first match and Escape
  clears the filter.
- **Search and the command palette.** Ctrl+K (Cmd+K on a Mac), or the
  **Search** button in the top bar, opens a box that finds pages and
  actions as you type. Pages are found by title (in any language, a
  translation opening in its language), ID or path, with exact matches
  first and hidden pages marked; actions are the screens, **New page**,
  a **New <model>** for each page whose model names its children's model,
  **Deploy**, **View site**, **Switch theme** and **Keyboard shortcuts**. The arrows
  move, Enter goes and Escape closes. With nothing typed it lists the
  pages you edited last, kept in your browser, and on an edit page the
  page's own actions: View page, Add child, Move or rename and Delete.
- **Keyboard shortcuts**, when you are not typing in a field or the code
  editor: `/` moves to the sidebar's filter, `g` then `d` goes to the
  dashboard, `g` then `p` to Pages, `n` to New and `?` lists them all.
- **Pages** at `/admin/pages` is a table of every page with its path, model, whether it is
  hidden and its languages, as on the [quickstart](/quickstart) page.
- **The theme toggle** in the top bar shows the admin light, dark, or
  following your system. The choice is kept in your browser.
- **On a narrow screen**, below about 900 pixels, the sidebar hides behind
  the menu button at the top left. Escape, or a tap beside it, closes it.

## The dashboard and deploying

- **The dashboard** at `/admin/` is the first screen. It shows how the
  last build went (when, how long, how many files were rebuilt, unchanged
  or removed, or the error), how many pages the site has and how many are
  hidden, and for a site with [translations](/translations) how many
  pages each language is missing. It lists the pages changed most
  recently (by the time of their file) and the hidden pages, and the
  **Changes** and **Deploy** panels below.
- **Changes** appears when the site is in a git repository and git is
  installed. It shows the branch, the last commit, and the files of
  `content/`, `models/`, `templates/`, `databags/` and `motabhai.toml` with
  uncommitted changes, each linked to the form that edits it where there
  is one. The admin only reads: it runs no git command that writes, not
  even one that refreshes the index. Commit with git as usual. Without git,
  or outside a repository, the panel is simply not there.
- **Deploy** lists the site's [deploy targets](/deploy) with their type
  and destination. **Deploy** asks first, naming the target and where it
  goes, then runs `motabhai deploy <name>` in the project, exactly as on
  the command line: the hooks, a full build into the directory the dev
  server serves, and the upload. Its output appears as it is printed on
  `/admin/deploy`, until it ends with success or the error. One deploy runs
  at a time; the dev server's rebuilds, and page requests waiting for them,
  wait until it ends, and the site is rebuilt after it. The page shows a
  destination but never a credential: a password or token written into a
  URL is left out, and environment variables such as
  `AWS_SECRET_ACCESS_KEY` are only seen by the deploy itself, which reports
  a missing one in its error. A site without targets says how to add one.

## Editing pages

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
- **A live preview** of the page sits beside the form and follows what
  you type: a moment after you pause, it shows the page as it would be if
  you saved now, with the site's own styles, without writing anything. It
  keeps its scroll position. While the form holds something a save would
  refuse, such as an emptied required field, the last good preview stays
  and a small badge over it names the problem. After a save it is the
  built page again. **Split**, **Editor** and **Preview** above the form
  choose both sides, the form alone or the preview alone, and the choice
  is remembered; screens narrower than 1200 pixels show one or the other.
  **View** opens the built page in a new tab. A hidden page is not built,
  so it has neither.
- **Save** with the button at the bottom of the form, which stays in view
  as you scroll, or with Ctrl+S (Cmd+S on a Mac). "Saved." appears in a
  corner for a few seconds. Invalid input is shown again with each problem
  and its error code, and nothing is written. When something the page
  does in the background is refused, such as adding a flow block to a page
  whose file has gone, the reason appears in the same corner.
- **The code editor.** `markdown` and `html` fields are edited in a code
  editor with syntax highlighting, soft wrap, undo, find and replace
  (Ctrl/Cmd+F) and a line and word count. Enter continues a list or
  quote, and Tab indents; press Escape, then Tab, to move on to the next
  field instead. Markdown fields have a toolbar and shortcuts: bold
  (Ctrl/Cmd+B), italic (Ctrl/Cmd+I), link (Ctrl/Cmd+Shift+K), heading,
  quote, inline code, code block, bulleted and numbered lists and a
  horizontal rule; each wraps the selection or toggles the line's prefix.
  Ctrl/Cmd+S saves from inside it. The file keeps exactly the text typed.
  `text` and `strings` fields are plain textareas that grow as you type.
- **Pages** can be moved, renamed and deleted, from the actions in the
  top bar. Moving a page moves its
  directory, with its children, translations and attachments. Deleting
  asks first, and removes the page's directory with the pages and
  attachments in it. The root page can be neither moved nor deleted.
- **Page settings** and **Attachments** are panels under the fields that
  open and close. Attachments is open when the page has any.
- **New** in the sidebar creates a page. It has a shortcut for each page
  whose model sets `[children] model`, such as "New Blog post" for a blog,
  and a choice of parent for a page anywhere else. The "+" on a row of the
  tree and "Add child" on a form add a page under that one. Where the
  parent allows several models, the form has a choice of model. The ID is
  suggested from the title, and made from it if left empty.
- **Reorganising from the tree.** Drag a page onto another, in the sidebar
  or on the Pages screen, to move it under that page (children have no
  manual order, so dragging never reorders). A dialog first shows the old
  and the new URL, because a move changes URLs; the server still decides,
  and a refused move shows its reason and moves nothing. Pages whose
  model takes no children are not drop targets. On the Pages screen, the
  rename button or F2 turns a title into an input for the page's **ID**
  (its directory and the end of its URL), with the same URL check; titles
  are changed in the form. "Move or rename" remains for the keyboard.
- **Bulk actions.** Tick pages on the Pages screen (or "Select all", or
  "Select branch" for everything under the ticked pages), then Hide,
  Unhide or Delete. Hide and Unhide change only `_hidden`. Delete asks
  first, counting the pages and attachments that go; a page whose parent
  is deleted too is skipped, as it goes with it. Each page succeeds or
  fails on its own, and the toasts after the reload list what was done and
  each refusal. The home page is always refused.
- **Translations** are edited in their own form, which shows the primary
  language's values as placeholders, and saved to `index.<code>.md`.
  Deleting a translation removes only that file.
- **The Edit button.** Every page the dev server serves has an Edit button
  in the corner that opens that page's form. On tag pages and further
  pages of a list, it opens the page they belong to. The preview inside
  the admin does not show it.

## Themes

- **Themes** in the sidebar lists the installed [themes](/themes), marks
  the one in use, and changes the one the site uses, by rewriting `theme`
  in `motabhai.toml`. It also lists the site's own templates and assets,
  which replace the theme's.

## Media

- **Attachments** can be uploaded, several at a time, and deleted after
  a confirmation.
  Uploading a file with the name of an existing attachment replaces it. An
  upload can be up to 256 MB. Only the file's own name is used, and a name
  that would make it a content file, such as `index.md`, or that starts
  with a dot is refused (`motabhai::admin::invalid_attachment`). A page
  whose model turns attachments off takes none.
- **The media library** at `/admin/media` lists every attachment of the
  site as a grid or a list: a thumbnail (an icon for files that are not
  images), the file's name, its page, type, size and, for images, its
  dimensions. Filter by name or by kind (images, documents, other) and sort
  by name, size or page. "Used by" names the pages that read the file when
  they were last built, and says "Not referenced by any built page" rather
  than "unused", because a page can link to a file in ways the build does
  not see; before the first build it says "Not built yet". **Copy link**
  puts `![name](name)` (an image) or `[name](name)` on the clipboard, to
  paste into the page that owns the file. Upload to any page whose model
  takes attachments, and delete after a confirmation that names the pages
  using the file. The attachments panel of a page's form shows the same
  thumbnails, sizes and copy button. Thumbnails are made on demand (240
  pixels at most) and kept in `.motabhai/previews/`; an SVG is shown as it
  is.

## Databags

- **Databags** at `/admin/databags` lists the files of `databags/` with the
  top-level keys of each. A databag opens in a code editor with TOML
  highlighting. Save writes exactly what was typed, with line endings
  made `\n` and a final newline, so comments and order stay as they were,
  and the pages that call `bag()` rebuild. Text that is not valid TOML is
  refused (`motabhai::admin::invalid_databag`): nothing is written, the text
  comes back in the editor, and the error's line, column and message are
  shown with the line marked. **New databag** takes a name of letters,
  digits, `-` and `_` (a `.` is out because `bag("a.b")` reads the key `b`
  of `a`). Delete asks first and names the templates of `templates/` and of
  the theme in use that call `bag("name")`, found by a text search.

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
  post to it, or start a deploy.

### Limits

- The admin needs a site that loads. If a content or model file is broken,
  every admin page shows the error report instead, and the file has to be
  fixed in an editor. Databags can still be edited, and the deploy page
  still shows the last deploy.
- A deploy started from the admin lasts as long as the server: stopping
  `motabhai serve` stops following it, and the admin keeps only the last
  deploy's output.
- `/admin/` shadows a page at `/admin/` when the base path is `/`.
- Moving a page does not update links to its old URL or add a
  `_redirect_from`.
- The live preview draws one page: the page of the record being edited,
  as its first page if it is paginated. A thumbnail the draft asks for
  that no build has made yet is a broken image until you save, and other
  pages that show the record (a list, a tag page) change only when you do.
- `_model` cannot be changed in the admin, and date-times are plain text
  inputs.
