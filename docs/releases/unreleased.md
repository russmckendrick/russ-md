# Unreleased

What has changed on `main` since the last release. A change that a user of the app would notice is added here in the commit that makes it. When a release is cut, this becomes `docs/releases/<version>.md`, the text of the GitHub Release, and this file goes back to the empty headings below.

## New

- The website has a searchable user guide and release notes in Paper Light and Paper Dark.
- The sidebar and the note list work from the keyboard. Use `↑` and `↓` to move, `←` and `→` to open and close folders, `↩` to open a row, or type the start of a name to go to it. `⌥⌘1`, `⌥⌘2` and `⌥⌘3` go to the sidebar, the note list and the note, and are in the Go menu.
- Buttons without words now have tooltips, with the key that does the same.
- `⌘Z` takes back moving, renaming, duplicating or deleting a note or a folder, and `⇧⌘Z` does it again, when the sidebar or the note list has the keyboard. Links are put back too.
- Select several notes in the list with a `⌘`-click, a `⇧`-click, `⇧↑` and `⇧↓`, or `⌘A`, and move, pin, duplicate or delete them together.
- Sort the note list by date edited, date created or name, either way round, from the button above it or View → Sort Notes By. Each folder, each tag and All notes remember their own order.
- A note's menu has Rename, which types the title in the list, and Duplicate. The same menu opens from a new button above the note, with the exports.
- Open a note in its own window: double-click it in the list, right click it, or choose File → Open Note in New Window.
- Share a note, or several, with the system's Share menu: from the new button above the note, File → Share… or a right click.
- Print a note with `⌘P`.
- Drag notes or a folder out of the window to Finder, Mail or any app that takes files.
- Open a markdown file with Russ.MD from Finder. One in your notes folder is shown; for any other the app offers to add a copy to your Inbox. Dropping a markdown file on the window does the same.
- `russmd://` links open a note, today's note, the Todo page or a search, or fill in the capture panel or the todo box, from Shortcuts and other apps. A note's menu has Copy Link.
- The Dock icon's menu has New Note, Today’s Note, Quick Capture and Add a Todo….
- Each folder in the path above a note can be clicked to show that folder.

## Changed

- The menu bar's quick entry box lists its places as Today’s note, Todo and Inbox, and opens on Today’s note. Settings has a new Quick add pane where you choose which place it opens on, and whether "Open in Russ.MD after saving" starts ticked (off by default). Ticking it in the box now applies to that entry only.
- The list of daily notes is always in order of their dates, newest first, with a divider for each month. It used to go by the last edit. You can turn it round.
- One blank line between paragraphs is now a small gap in Inline and Read, not an empty line. Extra blank lines still show in full.
- Dates, counts, snippets and other quiet text are easier to read, most of all in Paper Light and Paper Dark.
- The sidebar and note list dim while another window is in front.
- After you click a note in the list, the keyboard stays with the list. Press `↩` or click in the note to write.
- On the Todo page, the count and Show completed are in the bar at the top.

## Fixed

- `End` in a long note list goes all the way to the last note.
- Saving a note keeps the date its file was created.
- Opening the Trash, All notes or the Inbox from the Todo page no longer leaves the todos on the page.
- Text no longer shifts sideways when you switch between Source, Inline and Read.
- The Source, Inline and Read switch is hidden when no note is selected.
- The About page on russ.md now shows the animated wordmark and highlights About in the menu.
