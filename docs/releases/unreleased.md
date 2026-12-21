# Unreleased

What has changed on `main` since the last release. A change that a user of the app would notice is added here in the commit that makes it. When a release is cut, this becomes `docs/releases/<version>.md`, the text of the GitHub Release, and this file goes back to the empty headings below.

## New

- Tables are easier to write. Format → Insert Table puts in an empty table. In a table, Tab goes to the next cell and adds a row after the last, Shift-Tab goes back, and Return starts a new row, or leaves the table from an empty last row.
- Format → Table, also on a right click in a table, adds, deletes and moves rows and columns, aligns a column, and has Tidy Table, which pads the columns to the same width.
- Cells copied from Numbers, Excel or Google Sheets are pasted as a table, or into the cells of the table the caret is in. Format → Convert to Table turns selected comma or tab separated lines into a table.
- In the inline style a table stays a grid while you edit it: the bars and the row of dashes are hidden, each cell shows its own markdown, and the arrow keys, clicks and the table commands work on the cells.

## Changed

- Messages that are not about the note you are writing are no longer shown above it. A new release found while you work is a macOS notification with Install Update, or Copy Command if you installed Russ.MD with Homebrew. Check for Updates answers in a system alert, including "Russ.MD is up to date".
- A row at the bottom of the sidebar follows an update from the moment one is found: Update available, Downloading with its progress, Installing, and Restart to update. Clicking it does the next thing.
- A finished export is a notification with Show in Finder, and an export that fails is an alert.
- Putting a note back from the Trash no longer shows a message, unless its name had been taken and it was put back under another.

## Fixed

Nothing yet.
