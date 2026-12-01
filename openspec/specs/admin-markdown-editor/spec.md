# admin-markdown-editor Specification

## Purpose

How Markdown fields are edited in the admin: text is shown formatted in place while the stored value stays the exact Markdown that was typed, with a menu and shortcuts for inserting blocks and a way back to the raw text.

## Requirements

### Requirement: The saved text is the typed text
A Markdown editor SHALL keep the field's value equal, character for character, to the Markdown text in the editor, in both live and source mode. Rendering SHALL never change the value; only typing, the toolbar, the slash menu, typing shortcuts and clicking a task checkbox change it.

#### Scenario: Saving after viewing in live mode rewrites nothing
- **GIVEN** a page whose body holds "# Title\n\n* one\n* two\n\nSome __bold__ text"
- **WHEN** the edit page is opened in live mode and saved without typing
- **THEN** the page's file is unchanged

#### Scenario: Typed Markdown is saved as typed
- **WHEN** "Some **bold** words & <b>tags</b>" is typed into the body in live mode and the page is saved
- **THEN** the file contains "Some **bold** words & <b>tags</b>"

### Requirement: Live mode is the default for Markdown fields
Every Markdown field on the edit and new forms, including those inside flow blocks, SHALL open in live mode unless source mode was chosen in this browser. HTML fields and the databag editor SHALL be unaffected.

#### Scenario: A Markdown field opens in live mode
- **WHEN** an edit page is opened in a browser with no stored choice
- **THEN** the editor of each Markdown field is in live mode

#### Scenario: An HTML field has no live mode
- **WHEN** an edit page with an HTML field is opened
- **THEN** that field's editor shows its text as source and offers no Source button

#### Scenario: A flow block added later is in live mode too
- **WHEN** a flow block with a Markdown field is added on the edit page
- **THEN** the new field's editor is in live mode and the other editors keep their text

### Requirement: Inline formatting renders in place
In live mode, bold, italic, strikethrough, inline code and links SHALL be shown formatted with their Markdown marks hidden. A link SHALL show its text only, styled as a link. The marks of a construct SHALL be shown while the cursor or selection touches that construct, and hidden again when it leaves.

#### Scenario: Marks are hidden away from the cursor
- **GIVEN** the body "First line\n\nSome **bold** text"
- **WHEN** the cursor is on the first line
- **THEN** the editor shows "Some bold text" with "bold" in bold and no "**"

#### Scenario: Marks show under the cursor
- **GIVEN** the body "Some **bold** text"
- **WHEN** the cursor is moved into the word "bold"
- **THEN** the editor shows "**bold**"

#### Scenario: A link shows its text
- **GIVEN** the body "First\n\nSee [the docs](https://example.com/docs)" with the cursor on the first line
- **THEN** the editor shows "See the docs" and does not show "https://example.com/docs"

### Requirement: Block formatting renders in place
In live mode, headings SHALL be shown at a size by level without their `#` marks, list items with bullets or numbers, quotes with a bar and no `>`, a horizontal rule as a line, and fenced code blocks as a monospace block without their fence lines. The marks of a block SHALL be shown while the cursor is on that line (for a code block, anywhere inside it).

#### Scenario Outline: A block shows without its marks
- **GIVEN** the body "First\n\n<markdown>" with the cursor on the first line
- **THEN** the editor shows "<shown>" and does not show "<hidden>"

Examples: `## Heading` shows "Heading" not "##"; `> quoted` shows "quoted" not ">"; `- item` shows "item" with a bullet and not "- "; "```\ncode\n```" shows "code" not "```"; `---` shows a rule and not "---".

#### Scenario: A heading's marks show when the cursor is on its line
- **GIVEN** the body "## Heading"
- **WHEN** the cursor is on that line
- **THEN** the editor shows "## Heading"

### Requirement: Code blocks are coloured by language
A fenced code block that names one of the supported languages (JavaScript, TypeScript, JSON, HTML, CSS, Python, Rust, shell, TOML, YAML, SQL, by their common names and aliases) SHALL have its code syntax-coloured, in live and source mode. A block naming no language or an unknown one SHALL be shown uncoloured.

#### Scenario: A Rust block is coloured
- **GIVEN** the body "```rust\nfn main() {}\n```"
- **THEN** the word "fn" in the editor is shown in the keyword colour

#### Scenario: An unknown language is left plain
- **GIVEN** the body "```klingon\nfn main() {}\n```"
- **THEN** the code is shown in one colour and the editor reports no error

### Requirement: Task checkboxes can be clicked
In live mode a task list item (`- [ ]` or `- [x]`) SHALL be shown with a checkbox reflecting its state, labelled for assistive technology. Clicking or pressing Space on the checkbox SHALL flip that item between `[ ]` and `[x]` in the text and change nothing else.

#### Scenario: Clicking a checkbox ticks the item
- **GIVEN** the body "- [ ] write\n- [ ] publish"
- **WHEN** the checkbox of "write" is clicked
- **THEN** the field holds "- [x] write\n- [ ] publish"

#### Scenario: Clicking again unticks it
- **GIVEN** the body "- [x] write"
- **WHEN** its checkbox is clicked
- **THEN** the field holds "- [ ] write"

### Requirement: Images show inline
In live mode a Markdown image whose address is on this site (relative to the page, or starting with `/`) SHALL be shown under its line, scaled to fit the editor, with its alt text as the accessible name. An image that fails to load, and any image whose address is on another site, SHALL be shown as a placeholder naming its alt text and address; the editor SHALL NOT request anything from another site. On a hidden record, which has no built pages, images SHALL be shown as placeholders.

#### Scenario: An attachment shows inline
- **GIVEN** a page with the attachment "photo.png" and the body "![A photo](photo.png)"
- **WHEN** the edit page is opened
- **THEN** the editor shows an image named "A photo"

#### Scenario: A missing image shows a placeholder
- **GIVEN** the body "![Gone](missing.png)"
- **THEN** the editor shows a placeholder naming "Gone" and "missing.png"

#### Scenario: An image on another site is not fetched
- **GIVEN** the body "![Remote](https://example.com/a.png)"
- **THEN** the editor shows a placeholder naming "Remote" and the browser makes no request to "example.com"

### Requirement: Tables show as grids
In live mode a pipe table SHALL be shown as a grid with a header row, its cells' inline formatting rendered and column alignment honoured, while the cursor is outside it. A table wider than the editor SHALL scroll sideways on its own. Clicking a cell SHALL switch the table to its Markdown text with the cursor in that cell's text; moving the cursor out SHALL show the grid again.

#### Scenario: A table is a grid
- **GIVEN** the body "First\n\n| a | b |\n|---|---|\n| 1 | 2 |" with the cursor on the first line
- **THEN** the editor shows a table with the header cells "a" and "b" and a row "1", "2", and no "|---|"

#### Scenario: Clicking a cell edits the Markdown
- **GIVEN** that table shown as a grid
- **WHEN** the cell "2" is clicked and "0" is typed
- **THEN** the editor shows the table's Markdown and the field's text has "20" or "02" in that cell

### Requirement: Source mode shows raw Markdown
The toolbar of every Markdown editor SHALL have a "Source" toggle button. Turned on, all Markdown editors on the page SHALL show raw Markdown with syntax highlighting as before this change, with no rendering; turned off, they return to live mode. The choice SHALL be remembered in the browser across pages and reloads, and the admin SHALL work in live mode when browser storage is unavailable.

#### Scenario: Source shows the marks
- **GIVEN** the body "First\n\nSome **bold** text" in live mode
- **WHEN** "Source" is clicked
- **THEN** the editor shows "Some **bold** text" and the Source button is pressed

#### Scenario: The choice survives a reload
- **GIVEN** source mode was chosen
- **WHEN** the page is reloaded
- **THEN** the Markdown editors are in source mode

#### Scenario: Switching modes keeps the text and the cursor
- **WHEN** "Source" is clicked twice on an editor with unsaved text
- **THEN** the field holds the same text and typing continues where the cursor was

### Requirement: The toolbar and existing shortcuts keep working
The formatting toolbar, its keyboard shortcuts (bold, italic, link), list continuation on Enter, Tab indentation with Escape-then-Tab to leave, find and replace, undo, the line and word count, the label focusing the editor and Ctrl/Cmd+S saving SHALL behave in live mode as they do in source mode.

#### Scenario: Bold from the toolbar in live mode
- **WHEN** "word" is typed into the body in live mode, selected, and "Bold" is clicked
- **THEN** the field holds "**word**"

#### Scenario: Ctrl+S saves from live mode
- **WHEN** text is typed in live mode and Ctrl+S is pressed
- **THEN** the page is saved and the file contains the typed text

### Requirement: Slash menu inserts blocks
Typing `/` on a line that is empty before the cursor (ignoring indentation and list or quote marks), outside code, SHALL open a menu listing: Text, Heading 1, Heading 2, Heading 3, Bulleted list, Numbered list, To-do list, Quote, Code block, Divider, Table, Image. Choosing an item SHALL replace the `/` and any filter text with that block's Markdown and place the cursor where typing continues. The menu SHALL work in live and source mode.

#### Scenario Outline: Choosing an item inserts its Markdown
- **WHEN** "/" is typed on an empty line and "<item>" is chosen
- **THEN** the field holds "<markdown>"

Examples: Heading 1 gives "# "; Heading 2 "## "; Heading 3 "### "; Bulleted list "- "; Numbered list "1. "; To-do list "- [ ] "; Quote "> "; Code block "```\n\n```" with the cursor on the middle line; Divider "---\n"; Table "| Column 1 | Column 2 |\n| --- | --- |\n|  |  |" with "Column 1" selected; Image "![description](address)" with "address" selected; Text gives an empty line.

#### Scenario: A slash in the middle of a sentence opens nothing
- **WHEN** "either/or" is typed
- **THEN** no menu opens and the field holds "either/or"

#### Scenario: A slash inside a code block opens nothing
- **GIVEN** the cursor is on an empty line inside a fenced code block
- **WHEN** "/" is typed
- **THEN** no menu opens

### Requirement: Slash menu filtering and keyboard use
Text typed after the `/` SHALL filter the menu by item name and aliases (h1, h2, h3, ul, ol, todo, hr, code, img), ignoring case. Arrow keys SHALL move the highlight, Enter or Tab SHALL choose, a click SHALL choose, and Escape SHALL close the menu leaving the typed text. With no item matching, the menu SHALL close and the text stay. The menu SHALL be exposed as a listbox with the highlighted option announced.

#### Scenario: Typing filters the menu
- **WHEN** "/head" is typed on an empty line
- **THEN** the menu shows "Heading 1", "Heading 2" and "Heading 3" and not "Quote"

#### Scenario: An alias finds an item
- **WHEN** "/todo" is typed and Enter is pressed
- **THEN** the field holds "- [ ] "

#### Scenario: Escape keeps the text
- **WHEN** "/he" is typed and Escape is pressed
- **THEN** the menu closes and the field holds "/he"

#### Scenario: Nothing matches
- **WHEN** "/zzz" is typed
- **THEN** no menu is shown and the field holds "/zzz"

### Requirement: Empty editor hint
An empty Markdown editor without a model-defined placeholder SHALL show the hint "Type '/' for commands". A field whose model sets a placeholder SHALL show that instead. The hint SHALL not be part of the field's value.

#### Scenario: The hint shows on an empty body
- **WHEN** an edit page whose body is empty is opened
- **THEN** the body editor shows "Type '/' for commands" and the field holds ""

#### Scenario: The hint goes when typing starts
- **WHEN** "a" is typed into the empty body
- **THEN** the editor does not show "Type '/' for commands"

### Requirement: Typing shortcuts
Typing `[] ` at the start of a line (after optional indentation) SHALL become `- [ ] `. Pressing Enter at the end of an opening code fence line that has no closing fence SHALL insert the closing fence below an empty line and leave the cursor on that empty line. Both SHALL be undone by one undo, restoring exactly what was typed.

#### Scenario: Brackets become a to-do item
- **WHEN** "[] milk" is typed on an empty line
- **THEN** the field holds "- [ ] milk"

#### Scenario: A code fence closes itself
- **WHEN** "```rust" is typed on an empty line, Enter is pressed and "x" is typed
- **THEN** the field holds "```rust\nx\n```"

#### Scenario: Undo gives back what was typed
- **WHEN** "[] " is typed and undo is pressed once
- **THEN** the field holds "[] "

### Requirement: Live mode follows the theme and is usable by keyboard
Live mode's colours SHALL follow the admin's light and dark themes. Everything live mode offers by mouse (task checkboxes, table cells, the slash menu, the Source toggle) SHALL be reachable and operable by keyboard, and moving the cursor with the arrow keys SHALL pass through hidden marks without getting stuck.

#### Scenario: Live mode is dark in the dark theme
- **WHEN** the dark theme is chosen on an edit page in live mode
- **THEN** the body editor is dark, including code blocks and tables

#### Scenario: A to-do item is ticked from the keyboard
- **GIVEN** the body "- [ ] write"
- **WHEN** the cursor is on the line of "- [ ] write" and Ctrl+Enter is pressed
- **THEN** the field holds "- [x] write"

#### Scenario: Arrow keys cross a formatted word
- **GIVEN** the body "a **b** c" with the cursor at the start
- **WHEN** the right arrow is pressed until the end of the line
- **THEN** the cursor reaches the end of the line
