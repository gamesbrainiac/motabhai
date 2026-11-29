+++
title = "Themes"
section = "guide"
order = 65
summary = "A theme is a directory of templates and assets in themes/. The site names the one it uses, its own files replace the theme's, and the admin changes between the themes that are installed."
+++

A theme supplies the templates and assets that make a site's pages, so the
same content can be given another look by naming another theme. Every site
made with `motabhai new` uses one.

## Installed themes

A theme is a directory of `themes/`, named after the theme, with the same
`templates/` and `assets/` a site has:

```
mysite/
  motabhai.toml
  themes/
    plain/
      templates/
        layout.html
        page.html
      assets/
        css/main.css
    engineering-fantasy/
      templates/
      assets/
```

The themes in `themes/` are the installed ones. To install another, put
its directory there. A theme's name is its directory's name: letters,
digits, `-`, `_` and `.`.

`theme` in `[project]` names the theme in use:

```toml
[project]
name = "My site"
theme = "engineering-fantasy"
```

A name that is not a directory of `themes/` is an error
(`motabhai::config::unknown_theme`) that lists the installed themes. A site
with no `theme` uses only its own `templates/` and `assets/`.

## The themes motabhai ships with

`motabhai new` installs both in the new site, and `--theme` picks the one
it uses.

| Theme | Look |
|---|---|
| `plain` | One column of text with the menu on top. The default. |
| `engineering-fantasy` | A sidebar with the menu, an icon beside each item, next to the content. On narrow screens the sidebar becomes a drawer. Posts and projects are cards, and the home page shows the three latest posts. It is coral, navy and cream, with a dark variant that follows the system and a light bulb button that overrides it. Blocks of code have line numbers, a button to turn them off and a button to copy the code. |

Both have templates for the models of the starter site: pages, a blog with
a page for each tag, posts, and projects. The themes are plain files in
the site, so you can change them there.

## The site's own files come first

A file of the site's `templates/` or `assets/` replaces the theme's file
of the same path, and the theme supplies the rest:

```
mysite/
  templates/
    page.html            # used in place of themes/plain/templates/page.html
  assets/
    favicon.ico          # added to the theme's assets
  themes/plain/
    templates/
      layout.html        # still used: page.html extends it
      page.html
```

This is how to change one template of a theme and keep the others, and
how `motabhai new --tailwind` works: its templates and stylesheet are the
site's own, over the `plain` theme.

A stylesheet's `@import`s are looked up beside it, so a theme's stylesheet
imports the theme's partials and the site's imports the site's.

With [Tailwind CSS](/assets), the theme's templates are scanned for class
names too, and the input stylesheet may be the theme's.

## Changing the theme

Edit `theme` in `motabhai.toml`, or open **Themes** in the
[admin](/dev-server): it lists the installed themes, marks the one in use,
and changes to the one you choose. It rewrites only that setting, leaving
the file's comments and formatting alone, and the site is rebuilt with
the new theme.

The page also lists the site's own templates and assets, since those
replace the files of whichever theme is in use.

Changing the theme changes templates and assets, not content or models.
A theme needs a template for each model the content uses, so a site
changes cleanly between themes made for the same models, as the two
shipped ones are.
