# Changelog

## 0.2.0 (2026-12-01)

- A blog post can be a Jupyter notebook, in the new
  [Notebook posts](docs/content/notebook-posts/index.md) guide. A model
  that sets `formats = ["markdown", "notebook"]` under `[model]` accepts
  `index.ipynb` in place of `index.md`; the notebook's cells are the body
  and its fields live under `metadata.motabhai`. The build publishes
  Markdown cells as Markdown, code cells as highlighted code, and the
  outputs the notebook stores: text, tracebacks, images written as files
  beside the page, and HTML and SVG after sanitising. Cell tags
  (`hide-cell`, `hide-input`, `hide-output`) leave parts out. Builds never
  run code, and warn about cells whose outputs are out of date or were
  never made. Templates get `this.format`.
- The admin edits notebook posts as a document of cells: Markdown cells in
  the Markdown editor, code cells in a code editor, stored outputs
  shown read-only under their cell. Cells can be added, moved, deleted and
  switched between Markdown and code; editing code marks its output "Out of
  date" until the cell is run again in Jupyter. Saving keeps outputs, ids
  and everything motabhai does not know, writes the file the way Jupyter
  does, and refuses to overwrite a notebook that changed on disk since the
  page was opened. The New page form offers the format and can start a
  post from an uploaded `.ipynb`. A `[notebook]` table in `motabhai.toml`
  sets the kernel and language of new notebooks.
- Notebook cells can be run from the admin, in
  [Running cells in the admin](docs/content/notebook-posts/index.md). It is
  off unless `motabhai.toml` has `[notebook] execute = true`, and works only
  on a dev server listening on a loopback address. Code cells get **Run**
  (Ctrl/Cmd+Enter; Shift+Enter runs and moves on), and the notebook gets
  **Run all**, **Interrupt** and **Restart**. On the first run
  `motabhai serve` starts a private Jupyter Server and gives each notebook
  its own kernel, working in the post's directory; outputs stream in under
  the cell, sanitised like stored ones, and are written to the notebook
  only on Save. Idle kernels and Jupyter are stopped, and everything stops
  with the dev server. `[notebook]` also takes `jupyter` (the program) and
  `timeout`.
- `motabhai build --execute` runs every notebook post with
  `jupyter nbconvert` before building and publishes the fresh outputs,
  without changing any source file. A failing cell, a timeout or a missing
  Jupyter or kernel fails the build and names the notebook and the cell.
- A notebook's Markdown cells are edited as plain source: nothing is drawn
  in place and their toolbar has no **Source** button. Each has a
  **Preview** button that swaps the editor for the cell as the site
  publishes it, unsaved text included, and back.
- Pages record the day they were created in a new system field,
  `_created`. The admin writes today's date into every page it creates and
  shows it in a **Created** column on the Pages screen; templates read
  `this._created` and queries can order by it. For a page that
  records none, the column shows the day its file was made on this machine. The
  Pages screen and the sidebar tree list each page's children by that day,
  newest first.
- `motabhai serve` stops cleanly on Ctrl-C and SIGTERM.
- The first build after upgrading rebuilds everything once (the build
  state's format changed).

## 0.1.1 (2026-12-01)

- The admin's edit page works like a document editor, in the
  [admin guide](docs/content/admin/index.md). Markdown fields show their
  text formatted as you type (headings, bold, italic, links, lists, quotes,
  code blocks with colours for eleven languages, clickable to-do items,
  images and tables), and the file still holds exactly the Markdown typed.
  A **Source** button switches to the raw text and back. Typing `/` on an
  empty line opens a menu of blocks to insert; `[] ` starts a to-do item
  and Enter after an opening code fence adds the closing one. A page whose
  model has a string `title` and a Markdown `body = true` field opens as a
  document: a large title, a collapsed **Properties** panel, then the body,
  in the **Editor** view. The form shows "Unsaved changes", keeps a draft
  in the browser, and offers **Restore** or **Discard** when you return,
  warning if the page changed on disk since. Other models and the New page
  form keep the form layout.
- The admin documentation moves to its own page, [The admin UI](docs/content/admin/index.md),
  rewritten around the new screens (shell, dashboard and deploying, editing
  and preview, media, databags, shortcuts); the dev server page keeps
  `motabhai serve`. The quickstart's screenshots are retaken. A browser
  scenario (`features/browser/cycle.feature`) walks the whole cycle: a page
  made from the palette, written with the preview following, an image
  uploaded, saved, moved by dragging, deployed to a local target and deleted.
- The admin has a dashboard at `/admin/`, and the Pages screen moves to
  `/admin/pages`. The dashboard shows how the last build went (when, how
  long, rebuilt/unchanged/removed counts, or the error report), counts of
  pages, hidden pages and missing translations per language, the pages
  changed most recently and the hidden ones. A build status indicator in
  the top bar of every admin page follows builds live through the new
  `GET /admin/events` stream (server-sent `status` events, JSON). `g d`
  goes to the dashboard.
- In a git repository, the dashboard's Changes panel shows the branch, the
  last commit and the content, model, template, databag and config files
  with uncommitted changes, linked to their forms. Git is only read (with
  optional locks off); without git, or outside a repository, the panel is
  absent.
- The dashboard's Deploy panel lists the `[deploy.*]` targets with their
  type and destination (credentials in a URL left out), and deploys one
  after a confirmation: `POST /admin/deploy?target=` runs `motabhai deploy
  <name>` in the project, and `/admin/deploy` streams its output until it
  succeeds or fails (`GET /admin/deploy/events`). One deploy runs at a time
  (a second is refused with 409), dev-server rebuilds wait for it, and the
  site is rebuilt afterwards.
- The admin has a databag editor at `/admin/databags`: every file of
  `databags/` with its top-level keys, a TOML code editor that writes what
  was typed (line endings normalised, final newline), refuses text that is
  not valid TOML with the error's line and column marked in the editor, and
  rebuilds the pages that use the bag. Create a databag by name, and delete
  one after a confirmation naming the templates that call `bag("name")`.
  New endpoints: `GET`/`POST /admin/databags`, `GET`/`POST
  /admin/databags/edit?name=` and `GET`/`POST /admin/databags/delete?name=`.
  `motabhai-core` gains the `databags` module.
- The admin reorganises pages from the tree. Dragging a page onto another
  (sidebar or Pages screen) moves it there after a dialog showing the old
  and new URL; F2 or the rename button on the Pages screen edits a page's
  ID; tick pages and Hide, Unhide or Delete them together. New endpoint:
  `POST /admin/bulk` (`action` = `delete`, `hide` or `unhide`, and `key`
  repeated), answering JSON of what was done, skipped and refused.
- The admin has a media library at `/admin/media`: every attachment of the
  site with a thumbnail, page, type, size and image dimensions, filtered
  by name or kind, sorted by name, size or page, with the pages that use
  each file, upload to a chosen page, delete, and a button copying the
  Markdown link or image tag. The attachments panel of the edit page shares
  its thumbnails, sizes and copy button. Thumbnails are made on demand and
  cached in `.motabhai/previews/`. New endpoints: `GET /admin/media` and
  `GET /admin/media/thumb?key=`; uploads and deletions take `back=media` to
  return to the library. `motabhai-build` gains `attachment_users` and
  `preview`.
- The admin has a command palette and keyboard shortcuts. Ctrl/Cmd+K
  opens a search of pages (by title in any language, ID or path, best
  match first) and actions (screens, "New <model>", View site, theme,
  and for the page being edited: View, Add child, Move or rename,
  Delete); with nothing typed it lists the pages edited last. `/` focuses
  the sidebar filter, `g p` goes to Pages, `n` to New and `?` lists the
  shortcuts; none fires while typing. New endpoint:
  `GET /admin/search?q=&page=`, answering an HTML fragment.
- The admin's preview is live. While a record is edited, the frame beside
  the form shows the page as it would be if saved now, a moment after
  each pause in typing, without writing anything and without losing its
  scroll position. Input a save would refuse keeps the last good preview
  under a badge naming the problem. A toggle shows the form and preview
  side by side, the form alone or the preview alone, and remembers the
  choice; narrow screens switch between the two. New endpoint:
  `POST /admin/preview?key=`, which takes the form a save takes and
  answers with the rendered page, or 422 and the problems as JSON.
  In the libraries: `motabhai_core::edit::prepare` (the text a save would
  write), `Database::load_with` (the site with one content file replaced
  in memory) and `motabhai_build::Build::asset_urls`.
- Markdown and HTML fields in the admin are edited in a code editor
  (CodeMirror 6, served from the binary): syntax highlighting, soft wrap,
  list continuation, Tab to indent (Escape then Tab leaves), undo, find
  and replace, and a line and word count. Markdown fields have a toolbar
  and shortcuts: bold (Ctrl/Cmd+B), italic (Ctrl/Cmd+I), link
  (Ctrl/Cmd+Shift+K), heading, quote, code, lists and a rule. Ctrl/Cmd+S
  still saves. What is saved is the text typed. Plain `text` and `strings`
  fields stay textareas, now growing with their content.
- The admin has a new look and layout. Every page has a sidebar with the
  navigation and the page tree, and a top bar with where you are, the
  page's actions, "View site" and a light, dark or system theme toggle.
  The sidebar's tree opens the branches leading to the page being edited,
  fetches other branches as they open (a hundred pages at a time), and
  remembers which ones were open. A filter box above it searches the whole
  tree by title, ID and path. "Pages" is now a table. Saving shows
  "Saved." in a toast, and so do refused background requests; deleting
  an attachment asks in a dialog. Below about 900 pixels the sidebar is a
  drawer behind a menu button. New endpoints: `/admin/tree/children` and
  `/admin/tree/filter`.
- The admin needs JavaScript. Its scripts are ES modules loaded without a
  bundler, and its scripts and styles are served under a URL that carries
  a hash of their contents, so browsers cache them until motabhai changes
  instead of fetching them on every page. Nothing else about the admin
  changes.
- Highlighted code follows the light and dark colour scheme. Each token's
  inline colour is `light-dark(light, dark)`, from syntect's InspiredGitHub
  and base16-ocean.dark themes, and the page's `color-scheme` picks one.
  The `plain` theme, the Tailwind starter and the documentation set
  `color-scheme: light dark`; `engineering-fantasy` already sets it from
  its light bulb.
- Themes. A theme is a directory of `themes/` with `templates/` and
  `assets/`, and `theme` in `[project]` names the one in use. The site's
  own templates and assets replace the theme's file by file.
  `motabhai::config::unknown_theme` and `invalid_theme` are the new errors.
  Tailwind CSS scans the theme's templates too, and compiles the theme's
  stylesheet when the site has none of its own at `tailwind.input`.
- motabhai ships with two themes, `plain` and `engineering-fantasy`.
  `motabhai new` installs both in the new site's `themes/` and uses
  `plain`, or the one `--theme` names. A new site no longer has its own
  `templates/` and `assets/`, except with `--tailwind`, whose templates
  and stylesheet replace the plain theme's.
- The admin has "Themes": it lists the installed themes and changes the
  one in use, rewriting only `theme` in `motabhai.toml`. It also lists
  the site's own templates and assets, which replace any theme's.
- The `engineering-fantasy` theme has a sidebar with the menu and an icon
  beside each item, post and project cards, the latest posts on the home
  page, a light bulb that switches between light and dark, and line
  numbers and a copy button on blocks of code.
- The starter site has a projects page with a page for each project, and
  a page for each tag of the blog, such as `/blog/tag/meta/`.
- The admin bar has "New": a page with a shortcut for each page whose model
  names its children's model ("New Blog post" in a blog), and a choice of
  parent for a page anywhere else. Each row of the tree has a "+" that adds
  a page under it.

## 0.1.0 (2026-11-29)

The first release. Everything in phases 0 to 7 of `PLAN.md`:

- TOML models, Markdown content with TOML front matter, attachments, and a
  chainable query API in MiniJinja templates.
- Dependency-tracked incremental builds, and a dev server with live reload
  and build errors over the page.
- Lightning CSS, optional Tailwind CSS, image thumbnails and EXIF.
- Flow blocks, translations, pagination, tag pages, Atom feeds, sitemaps,
  slug formats and redirects.
- The admin UI under `/admin/` of `motabhai serve`.
- `motabhai deploy` to GitHub Pages, rsync or S3-compatible storage, and a
  GitHub Actions workflow in every new site.
- Build hooks: `[hooks]` with `before_build` and `after_build` commands.
- Release binaries for macOS, Linux and Windows, `cargo install motabhai`
  and a Homebrew formula.
