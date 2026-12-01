@browser
Feature: Unsaved changes and drafts in a browser
  The edit form says when it holds changes that are not saved, keeps them in
  the browser as a draft, and offers them back when the page is opened again.
  The draft lives in the browser's storage, so these scenarios open a page of
  the admin first (storage is per origin) and only then set up or look at
  drafts. The server's side, the revision a page carries and the `restore`
  action, is in the "Drafts" rules of `admin.feature`.
  Drafts are written within a second of the last change, so a scenario that
  leaves a page and comes back waits for the draft to exist first.

  # New steps (defined in crates/motabhai/tests/bdd/steps/browser_drafts.rs):
  # When a draft of {string} is soon kept
  # When I move the block {int} of {string} down
  # When I remove the block {int} of {string}
  # Given the browser keeps a draft of {string} with {string} set to {string}
  # Given the browser keeps a draft of {string} with {string} set to {string}, dated {int} days ago
  # Given the browser keeps a draft of {string} with {string} set to {string}, based on another revision
  # Given the browser keeps a draft of {string} equal to the page
  # Given the browser keeps a draft of {string} with {string} set to {string}, marked as being saved
  # Given the draft of {string} also holds a value for the field {string}
  # Given the draft of {string} also holds the pair {string} = {string}
  # Given the browser's stored draft of {string} is replaced by:
  # Given the browser's storage refuses writes
  # Then the page is marked unsaved
  # Then the page is not marked unsaved
  # Then the page stays not marked unsaved
  # Then the unsaved changes mark is a status region kept in the page
  # Then the editor {string} keeps showing {string}
  # Then a draft of {string} is kept promptly
  # Then the draft banner is shown
  # Then no draft banner is shown
  # Then the draft banner is soon gone
  # Then the draft banner shows {string}
  # Then the draft banner does not show {string}
  # Then the browser soon keeps no draft of {string}
  # Then the browser keeps exactly the drafts of {string}
  # Then the draft of {string} soon contains {string}
  # Then the input {string} soon holds {string}
  # Then the block {int} of {string} soon holds {string}
  # Then the frame {string} does not show {string}
  #
  # Meanings, for the person writing the steps. A draft is named by the key
  # of the edit URL ("/about", or "de:/about" for a translation).
  # "a draft of K is soon kept" waits until a draft for K exists in storage.
  # "the browser keeps a draft of K with F set to V" is made from the values
  # of the form now open (which must be the edit page of K), with the field
  # labelled F set to V, written at the page's current revision and the
  # current time. The ", dated N days ago" and ", based on another revision"
  # forms change the time or the revision, and ", marked as being saved"
  # adds `"pending": true` as a submitted save does. "equal to the page" is
  # the form's values unchanged. "also holds a value for the field F" adds a
  # pair F=x to the stored draft of K, "also holds the pair N = V" the pair
  # N=V as is. "the browser's stored draft of K is replaced by:" stores the
  # doc string as the entry's text, with NOW standing for the current time
  # in milliseconds and REVISION for the open form's revision. "the browser's storage refuses writes" makes
  # every later write to localStorage throw. "the page is marked unsaved"
  # polls for the "Unsaved changes" status beside Save (not the banner);
  # "is not marked unsaved" checks that it is empty or hidden; "stays not
  # marked" requires that for 600 ms, as "keeps showing" does for an editor's
  # text. "the unsaved changes mark is a status region kept in the page"
  # checks its role is "status" and it is rendered even while empty. "a
  # draft of K is kept promptly" fails if none exists 1.5 s after the step
  # before it (a second, with slack for the test). The block
  # steps count blocks of the flow field labelled by the second argument from
  # 1, and "holds" is the value of the block's first field. "the draft of K
  # soon contains S" polls until the stored draft's text contains S. "the
  # browser keeps exactly the drafts of K" checks the keys in storage.

  Background:
    Given a new site
    And the file "motabhai.toml":
      """
      [project]
      name = "Test Site"

      [alternatives.de]
      name = "Deutsch"
      """
    And the file "flowblocks/text.toml":
      """
      [fields.text]
      type = "markdown"
      """
    And the file "templates/blocks/text.html":
      """
      <div>{{ this.text }}</div>
      """
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"
      required = true

      [fields.kind]
      type = "select"
      choices = ["note", "essay"]

      [fields.body]
      type = "markdown"
      body = true

      [fields.content]
      type = "flow"
      """
    And the file "templates/page.html":
      """
      <body><h1>{{ this.title }}</h1>{{ this.body }}{{ this.content }}</body>
      """
    And the file "content/index.md":
      """
      +++
      title = "Home"
      +++
      """
    And the file "content/about/index.md":
      """
      +++
      title = "About"
      +++

      disk text
      """
    And the file "content/about/index.de.md":
      """
      +++
      title = "Über uns"
      +++

      Deutscher Text
      """
    And the file "content/contact/index.md":
      """
      +++
      title = "Contact"

      [[content]]
      _block = "text"
      text = "First"

      [[content]]
      _block = "text"
      text = "Second"
      +++
      """

  # spec: admin-draft-recovery/Unsaved changes are indicated
  Rule: Unsaved changes are indicated

    Scenario: A page just opened is not marked
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Then the page is not marked unsaved
      And the unsaved changes mark is a status region kept in the page

    Scenario: Typing in the title marks the page unsaved
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "About us" into "Title"
      Then the page is marked unsaved
      And the unsaved changes mark is a status region kept in the page

    Scenario: Typing in the body marks the page unsaved
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "new words" into "Body"
      Then the page is marked unsaved

    Scenario: Choosing in a select marks the page unsaved
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I choose "essay" in "Kind"
      Then the page is marked unsaved

    Scenario: Changing a page setting marks the page unsaved
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I choose "Yes" in "Hidden"
      Then the page is marked unsaved

    Scenario: Adding a flow block marks the page unsaved
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I choose "Text" in "Block type"
      And I click "Add block"
      Then the editor "Text" soon shows ""
      And the page is marked unsaved

    Scenario: Undoing the edit clears the mark
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "About us" into "Title"
      Then the page is marked unsaved
      When I type "About" into "Title"
      Then the page is not marked unsaved

    Scenario: A saved page is clean
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "About us" into "Title"
      And I press "Control+S"
      Then the browser is soon at "/admin/edit?key=/about&saved"
      And the page is not marked unsaved

    Scenario: A refused save stays unsaved
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I select all the text of "Title"
      And I press "Backspace"
      And I press "Control+S"
      Then the page soon shows "required field `title` is missing"
      And the page is marked unsaved

  # spec: admin-draft-recovery/The form is kept as a draft while it is edited
  Rule: The form is kept as a draft while it is edited

    Scenario: A draft is offered after leaving without saving
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "unsaved words" into "Body"
      And a draft of "/about" is soon kept
      And I open "/admin/edit?key=/contact" in the browser
      And I open "/admin/edit?key=/about" in the browser
      Then the draft banner is shown

    Scenario: A draft is kept within a second of the last change
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "unsaved words" into "Body"
      Then a draft of "/about" is kept promptly

    Scenario: A refused upload keeps the draft
      Given the file ".hidden":
        """
        x
        """
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "unsaved words" into "Body"
      And a draft of "/about" is soon kept
      And I click "Attachments"
      And I choose the file ".hidden" in "Files to upload"
      And I click "Upload"
      Then the page soon shows "is not a name for an attachment"
      And the page stays not marked unsaved
      When I open "/admin/edit?key=/about" in the browser
      Then the draft banner is shown
      When I click "Restore"
      Then the editor "Body" soon shows "unsaved words"

    Scenario: A draft is offered after the page is reloaded
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "unsaved words" into "Body"
      And a draft of "/about" is soon kept
      And I reload the page
      Then the draft banner is shown

    Scenario: Drafts are kept separately per record
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "unsaved words" into "Body"
      And a draft of "/about" is soon kept
      And I open "/admin/edit?key=/contact" in the browser
      Then no draft banner is shown
      And the browser keeps exactly the drafts of "/about"

    Scenario: Languages have separate drafts
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "unsaved words" into "Body"
      And a draft of "/about" is soon kept
      And I open "/admin/edit?key=de:/about" in the browser
      Then no draft banner is shown

    Scenario: Each language gets its own draft back
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "english draft" into "Body"
      And a draft of "/about" is soon kept
      And I open "/admin/edit?key=de:/about" in the browser
      And I type "Deutscher Entwurf" into "Body"
      And a draft of "de:/about" is soon kept
      And I open "/admin/edit?key=/about" in the browser
      And I click "Restore"
      Then the editor "Body" soon shows "english draft"
      When I open "/admin/edit?key=de:/about" in the browser
      And I click "Restore"
      Then the editor "Body" soon shows "Deutscher Entwurf"

    Scenario: A reverted form leaves no draft
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "About us" into "Title"
      And a draft of "/about" is soon kept
      And I type "About" into "Title"
      Then the browser soon keeps no draft of "/about"
      When I reload the page
      Then no draft banner is shown

    Scenario: A draft covers a property and a page setting
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "About us" into "Title"
      And I choose "Yes" in "Hidden"
      And a draft of "/about" is soon kept
      And I reload the page
      And I click "Restore"
      Then the input "Title" soon holds "About us"
      And the input "Hidden" holds "true"

    # Uses steps of browser_notebook.rs, notebooks.rs and jupyter.rs (see
    # browser/notebook_run.feature).
    @jupyter
    Scenario: Run results are not in the draft
      Given the file "models/post.toml":
        """
        [model]
        formats = ["notebook"]

        [fields.title]
        type = "string"

        [fields.body]
        type = "markdown"
        body = true
        """
      And the file "templates/post.html":
        """
        <body>{{ this.body }}</body>
        """
      And the notebook "content/nb/index.ipynb" with the cells:
        | kind | source   | output |
        | code | print(1) | 1      |
      And the notebook "content/nb/index.ipynb" with the metadata:
        """
        {"_model": "post", "title": "Numbers"}
        """
      And the site uses the test Jupyter
      When the server is started in the site
      And I open "/admin/edit?key=/nb" in the browser
      And I type "print(6 * 7)" into cell 1
      And I click "Run" on cell 1
      Then the output of cell 1 shows "42"
      When a draft of "/nb" is soon kept
      And I open "/admin/edit?key=/about" in the browser
      And I open "/admin/edit?key=/nb" in the browser
      Then the draft banner is shown
      And the draft of "/nb" soon contains "print(6 * 7)"
      And the draft of "/nb" holds no run results
      And the draft of "/nb" does not contain "42"

  # spec: admin-draft-recovery/A draft is offered, never applied by itself
  Rule: A draft is offered, never applied by itself

    Scenario: The page shows what is on disk until Restore
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser keeps a draft of "/about" with "Body" set to "draft text"
      When I reload the page
      Then the draft banner is shown
      And the editor "Body" keeps showing "disk text"
      And the page stays not marked unsaved

    Scenario: The banner names the time and offers both choices
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser keeps a draft of "/about" with "Body" set to "draft text"
      When I reload the page
      Then the draft banner shows "Unsaved changes from"
      And the draft banner shows "Restore"
      And the draft banner shows "Discard"

    Scenario: The preview shows the page on disk until Restore
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser keeps a draft of "/about" with "Body" set to "draft text"
      When I reload the page
      Then the frame "preview" soon shows "disk text"
      And the frame "preview" does not show "draft text"

    Scenario: A draft matching the page is dropped
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser keeps a draft of "/about" equal to the page
      When I reload the page
      Then no draft banner is shown
      And the browser soon keeps no draft of "/about"

    Scenario: A draft that is not a draft is dropped
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser's stored draft of "/about" is replaced by:
        """
        {"at": NOW, "revision": "REVISION", "pairs": [["title", "About us"], "body"]}
        """
      When I reload the page
      Then no draft banner is shown
      And the browser soon keeps no draft of "/about"

  # spec: admin-draft-recovery/Restore puts the whole draft back
  Rule: Restore puts the whole draft back

    Scenario: Restore brings back the text
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser keeps a draft of "/about" with "Body" set to "draft text"
      When I reload the page
      And I click "Restore"
      Then the editor "Body" soon shows "draft text"
      And the page is marked unsaved
      And the draft banner is soon gone
      And the file "content/about/index.md" contains "disk text"
      And the file "content/about/index.md" does not contain "draft text"

    Scenario: Restore does not reload the page
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser keeps a draft of "/about" with "Body" set to "draft text"
      When I reload the page
      And I click "Restore"
      Then the editor "Body" soon shows "draft text"
      And the page has not reloaded

    Scenario: Restore updates the live preview
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser keeps a draft of "/about" with "Body" set to "draft text"
      When I reload the page
      And I click "Restore"
      Then the frame "preview" soon shows "draft text"
      And the file "content/about/index.md" does not contain "draft text"

    Scenario: Restore brings back an added flow block
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I choose "Text" in "Block type"
      And I click "Add block"
      And I type "in a block" into "Text"
      And a draft of "/about" is soon kept
      And I open "/admin/edit?key=/about" in the browser
      Then the page has no editor "Text"
      When I click "Restore"
      Then the editor "Text" soon shows "in a block"
      And the page is marked unsaved

    Scenario: Restore brings back a removed flow block
      When the server is started in the site
      And I open "/admin/edit?key=/contact" in the browser
      And I remove the block 1 of "Content"
      And a draft of "/contact" is soon kept
      And I open "/admin/edit?key=/contact" in the browser
      And I click "Restore"
      Then the block 1 of "Content" soon holds "Second"
      When I press "Control+S"
      Then the browser is soon at "/admin/edit?key=/contact&saved"
      And the file "content/contact/index.md" contains "Second"
      And the file "content/contact/index.md" does not contain "First"

    Scenario: Restore brings back a reordered flow block
      When the server is started in the site
      And I open "/admin/edit?key=/contact" in the browser
      And I move the block 1 of "Content" down
      And a draft of "/contact" is soon kept
      And I open "/admin/edit?key=/contact" in the browser
      Then the block 1 of "Content" soon holds "First"
      When I click "Restore"
      Then the block 1 of "Content" soon holds "Second"
      And the block 2 of "Content" soon holds "First"

    Scenario: Restore brings back a property and a page setting
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser keeps a draft of "/about" with "Title" set to "About us"
      When I reload the page
      And I click "Restore"
      Then the input "Title" soon holds "About us"

    Scenario: A restored draft can be saved
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser keeps a draft of "/about" with "Body" set to "draft text"
      When I reload the page
      And I click "Restore"
      Then the editor "Body" soon shows "draft text"
      When I press "Control+S"
      Then the browser is soon at "/admin/edit?key=/about&saved"
      And the file "content/about/index.md" contains "draft text"
      And no draft banner is shown

    Scenario: A value for a field the model no longer has is ignored
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser keeps a draft of "/about" with "Body" set to "draft text"
      And the draft of "/about" also holds a value for the field "gone"
      When I reload the page
      And I click "Restore"
      Then the editor "Body" soon shows "draft text"
      When I press "Control+S"
      Then the browser is soon at "/admin/edit?key=/about&saved"
      And the file "content/about/index.md" contains "draft text"
      And the file "content/about/index.md" does not contain "gone"

    Scenario: Restore never saves, whatever the draft holds
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser keeps a draft of "/about" with "Body" set to "draft text"
      And the draft of "/about" also holds the pair "_action" = "save"
      When I reload the page
      And I click "Restore"
      Then the editor "Body" soon shows "draft text"
      And the page is marked unsaved
      And the file "content/about/index.md" contains "disk text"
      And the file "content/about/index.md" does not contain "draft text"

  # spec: admin-draft-recovery/Discard and saving remove the draft
  Rule: Discard and saving remove the draft

    Scenario: Discard forgets the draft
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser keeps a draft of "/about" with "Body" set to "draft text"
      When I reload the page
      And I click "Discard"
      Then the draft banner is soon gone
      And the browser soon keeps no draft of "/about"
      When I reload the page
      Then no draft banner is shown
      And the editor "Body" soon shows "disk text"

    Scenario: Discard leaves the form as loaded
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser keeps a draft of "/about" with "Body" set to "draft text"
      When I reload the page
      And I click "Discard"
      Then the draft banner is soon gone
      And the focus is in the editor "Body"
      And the editor "Body" keeps showing "disk text"
      And the page stays not marked unsaved

    # The added block has no `_source` until it is saved, so the values of
    # the page shown after the save differ from the draft's: only the save
    # having landed (the file changed) says the draft is spent.
    Scenario: Saving forgets the draft
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "About us" into "Title"
      And I choose "Text" in "Block type"
      And I click "Add block"
      And I type "in a block" into "Text"
      Then the draft of "/about" soon contains "in a block"
      When I press "Control+S"
      Then the browser is soon at "/admin/edit?key=/about&saved"
      And the file "content/about/index.md" contains "in a block"
      When I open "/admin/edit?key=/about" in the browser
      Then no draft banner is shown
      And the browser soon keeps no draft of "/about"

    Scenario: A draft whose save never arrived is offered
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser keeps a draft of "/about" with "Body" set to "draft text", marked as being saved
      When I reload the page
      Then the draft banner is shown
      When I click "Restore"
      Then the editor "Body" soon shows "draft text"

    Scenario: A refused save keeps the draft
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "unsaved words" into "Body"
      And a draft of "/about" is soon kept
      And I select all the text of "Title"
      And I press "Backspace"
      And I press "Control+S"
      Then the page soon shows "required field `title` is missing"
      When I open "/admin/edit?key=/about" in the browser
      Then the draft banner is shown

    Scenario: Typing past the banner replaces the draft
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser keeps a draft of "/about" with "Body" set to "old draft"
      When I reload the page
      Then the draft banner is shown
      When I type "newer" into "Body"
      Then the draft banner is soon gone
      And the draft of "/about" soon contains "newer"
      When I reload the page
      Then the draft banner is shown
      When I click "Restore"
      Then the editor "Body" soon shows "newer"

  # spec: admin-draft-recovery/A stale draft is flagged
  Rule: A stale draft is flagged

    Scenario: A page changed on disk warns
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser keeps a draft of "/about" with "Body" set to "draft text"
      When the file "content/about/index.md" now contains:
        """
        +++
        title = "About"
        +++

        changed elsewhere
        """
      And I open "/admin/edit?key=/about" in the browser
      Then the draft banner shows "This page has changed on disk since."

    Scenario: An unchanged page does not warn
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser keeps a draft of "/about" with "Body" set to "draft text"
      When I open "/admin/edit?key=/about" in the browser
      Then the draft banner is shown
      And the draft banner does not show "changed on disk"

    Scenario: A draft based on another revision warns
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser keeps a draft of "/about" with "Body" set to "draft text", based on another revision
      When I reload the page
      Then the draft banner shows "This page has changed on disk since."

    Scenario: A stale draft can still be restored
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser keeps a draft of "/about" with "Body" set to "draft text", based on another revision
      When I reload the page
      And I click "Restore"
      Then the editor "Body" soon shows "draft text"
      And the draft banner is soon gone

    Scenario: A stale draft can be discarded
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser keeps a draft of "/about" with "Body" set to "draft text", based on another revision
      When I reload the page
      And I click "Discard"
      Then the draft banner is soon gone
      And the browser soon keeps no draft of "/about"

  # spec: admin-draft-recovery/Drafts are bounded and optional
  Rule: Drafts are bounded and optional

    Scenario: An old draft is not offered
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser keeps a draft of "/about" with "Body" set to "draft text", dated 31 days ago
      When I reload the page
      Then no draft banner is shown
      And the browser soon keeps no draft of "/about"

    Scenario: A draft just inside the limit is offered
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser keeps a draft of "/about" with "Body" set to "draft text", dated 29 days ago
      When I reload the page
      Then the draft banner is shown

    Scenario: Opening any edit page removes old drafts
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser keeps a draft of "/about" with "Body" set to "draft text", dated 31 days ago
      When I open "/admin/edit?key=/contact" in the browser
      Then the browser soon keeps no draft of "/about"

    Scenario: Editing works without storage
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      Given the browser's storage refuses writes
      When I type "About us" into "Title"
      Then the page is marked unsaved
      When I press "Control+S"
      Then the browser is soon at "/admin/edit?key=/about&saved"
      And the file "content/about/index.md" contains 'title = "About us"'
      And the page does not show "Error"

    Scenario: A draft that could not be updated is not offered later
      When the server is started in the site
      And I open "/admin/edit?key=/about" in the browser
      And I type "first words" into "Body"
      And a draft of "/about" is soon kept
      Given the browser's storage refuses writes
      When I type "later words" into "Body"
      And I reload the page
      Then no draft banner is shown
      And the browser soon keeps no draft of "/about"
      And the page does not show "Error"

    Scenario: The new page form and databags keep no drafts
      Given the file "databags/menu.toml":
        """
        title = "Main"
        """
      When the server is started in the site
      And I open "/admin/new?parent=/&model=page" in the browser
      And I type "A new page" into "Title"
      And I open "/admin/databags/edit?name=menu" in the browser
      And I select all the text of "TOML"
      And I type 'title = "Changed"'
      And I open "/admin/edit?key=/about" in the browser
      And I type "About us" into "Title"
      And a draft of "/about" is soon kept
      Then the browser keeps exactly the drafts of "/about"
