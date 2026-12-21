# Unreleased

What has changed on `main` since the last release. A change that a user of the app would notice is added here in the commit that makes it. When a release is cut, this becomes `docs/releases/<version>.md`, the text of the GitHub Release, and this file goes back to the empty headings below.

## New

- Choose View → Use Full Width or turn on Use full width in Settings → Editor to fill the note area in Source, Inline and Read. Choose Use Saved Line Width to return to your previous width.

- Tables are easier to write. Format → Insert Table puts in an empty table. In a table, Tab goes to the next cell and adds a row after the last, Shift-Tab goes back, and Return starts a new row, or leaves the table from an empty last row.
- Format → Table, also on a right click in a table, adds, deletes and moves rows and columns, aligns a column, and has Tidy Table, which pads the columns to the same width.
- Cells copied from Numbers, Excel or Google Sheets are pasted as a table, or into the cells of the table the caret is in. Format → Convert to Table turns selected comma or tab separated lines into a table.
- In the inline style a table stays a grid while you edit it: the bars and the row of dashes are hidden, each cell shows its own markdown, and the arrow keys, clicks and the table commands work on the cells.

## Changed

- Unticking a task in Todo, Inline or Read draws the tick backwards. With Reduce Motion it fades out.
- Inline and Read draw the same tick as Todo. Completed tasks stay visible in the note with their text struck through.
- Typing in long notes is faster in Inline. Ordinary edits check the changed line for styling and spelling. Ticking a simple task updates just its list, and indexing notes with many tasks and headings takes less work.

- The Todo heading, count, Show completed and entry field stay in view while you scroll through tasks. A tick draws as you complete a task. If completed tasks are hidden, the row fades out and the list closes the gap.

- Choose Source, Inline or Read at the top of a note, in the View menu or with `⌘K`. Inline has moved out of Settings. `⌘E` switches between Read and the last editor you used.
- Folders and Tags in the sidebar open and close independently. Tags starts closed and opens when you choose a tag in a note. The app remembers which sections you folded and draws only nearby rows in long trees.
- Daily notes show the date between arrows for the previous and next day. Click the date to reveal that month in the sidebar. Other notes show their path instead of a week.
- Inline reuses the heights of distant blocks and checks long notes in the background while you type.
- In Inline, double-click and drag to select words or triple-click and drag to select lines. Escape hides the formatting bar without losing your selection. The caret blinks briefly unless Reduce Motion is on.

- Messages that are not about the note you are writing are no longer shown above it. A new release found while you work is a macOS notification with Install Update, or Copy Command if you installed Russ.MD with Homebrew. Check for Updates answers in a system alert, including "Russ.MD is up to date".
- A row at the bottom of the sidebar follows an update from the moment one is found: Update available, Downloading with its progress, Installing, and Restart to update. Clicking it does the next thing.
- A finished export is a notification with Show in Finder, and an export that fails is an alert.
- Putting a note back from the Trash no longer shows a message, unless its name had been taken and it was put back under another.

## Fixed

- The View menu leaves the Full Screen command to macOS so it appears only once. The ⌃⌘F shortcut still works.

- The Todo page scrolls to the last task, including when completed tasks are shown.

- Inline and Read keep single line breaks in prose and blank rows between blocks. In Inline you can click and type on an empty line.
- Footnote numbers and return links now work in Inline, including repeated references.

- Switching from Source to Inline keeps the keyboard in the note. You can type over a selection straight away.
- Task boxes respond to clicks in the same place as in Read. You can also click the bracketed marker while editing a list.
- Clicks in Inline follow the reader’s text more closely, including in headings and after links. Revealing the markdown on the first click no longer changes which word a double-click selects.
- Inline reuses the positions of table cells as the caret moves. Opening another note clears the previous note’s scroll position and suggestions.
