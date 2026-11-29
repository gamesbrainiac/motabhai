+++
title = "Quickstart"
section = "start"
order = 20
summary = "Create a site, preview it, edit a page in the admin UI, and build it."
+++

This takes a few minutes and needs only the `motabhai` binary; see
[Installation](/installation).

## 1. Create a site and start the dev server

```sh
motabhai new mysite     # or: --tailwind, or --theme coral
cd mysite
motabhai serve          # http://127.0.0.1:5000/
```

`motabhai new` creates the directory with a config, models, templates, a
stylesheet and some content. It refuses a directory that already has files
in it. The site is named after the directory. With `--tailwind` the
starter is styled with Tailwind CSS instead of plain CSS, and with
`--theme coral` it has a sidebar, post cards and the latest posts on the
home page.

## 2. Look at the site

Open <http://127.0.0.1:5000/>. The starter site has a home page, an about
page and a blog with one post. Every page the dev server serves has an
**Edit** button in the corner.

![The starter site's first blog post, with the Edit button in the bottom right corner](quickstart-site.png)

## 3. Open the admin

Open <http://127.0.0.1:5000/admin/>. It lists every page of the site as a
tree, with each page's path and model.

![The admin's page tree: Welcome, About, Blog and the post Hello, world](quickstart-admin-tree.png)

## 4. Edit a page

Click a page in the tree, or the Edit button on the page itself. The form
comes from the page's model, and the preview beside it reloads after each
save. Save with the button below the form or with Ctrl+S (Cmd+S on a Mac).
**New** in the bar at the top, then **New Blog post**, creates a new post.

![The edit form for the post Hello, world, with its fields on the left and a live preview on the right](quickstart-admin-edit.png)

Saving writes `content/blog/hello-world/index.md`. You can edit that file,
a template or the stylesheet in your editor instead, and the browser
reloads in the same way.

## 5. Build the site

```sh
motabhai build          # writes the finished site to public/
```

`public/` now holds plain HTML, CSS and images, ready for any static host.
The starter's `.gitignore` already lists `public/` and `.motabhai/`, the
build state directory.

## 6. Publish it

The starter includes a GitHub Actions workflow and a `github-pages` deploy
target, so pushing the site to a GitHub repository is most of the work.
[Deploying](/deploy) explains the remaining settings, and the other
targets.

## What the starter contains

```
mysite/
  motabhai.toml          # name, url, language
  models/
    page.toml            # a page: title and body
    blog.toml            # the blog index: lists posts newest first
    blog-post.toml       # a post: title, date, summary, tags, body
  content/
    index.md             # the home page
    about/index.md
    blog/
      index.md
      hello-world/index.md
  templates/
    layout.html          # the HTML skeleton every page extends
    page.html
    blog.html
    blog-post.html
  databags/menu.toml     # the navigation menu, read with bag("menu")
  assets/css/main.css
  .github/workflows/deploy.yml
  .gitignore
```

From here, [Project layout and configuration](/configuration) explains
each of these.
