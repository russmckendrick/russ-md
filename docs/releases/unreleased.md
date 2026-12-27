# Unreleased

What has changed on `main` since the last release. A change that a user of the app would notice is added here in the commit that makes it. When a release is cut, this becomes `docs/releases/<version>.md`, the text of the GitHub Release, and this file goes back to the empty headings below.

## New

- The icons at the top of the sidebar can have colours of your choosing. Right-click **Today**, **All notes**, **Inbox**, **Todo**, **Links** or **Explore** and pick from **Icon Colour**, or use **Sidebar icons** in Settings → Appearance. The terminal version uses the same colours, and can choose them too.
- You can select no note. Press `esc` in the note list or `⇧⌘A` from anywhere, click below the last note, or right-click the note and choose **Deselect**. Under Today that takes you to the calendar, and in Todo, Links and Explore to their page.
- With no note selected, the sheet has the lines from the top of russ.md behind it, faint and moving slowly. They stay still with Reduce Motion on, and are left out with Increase Contrast on.
- Templates are chosen by sight. Press `⌥⌘N` to see each one as a small page, with the ready-made ones beside your own, and click one to start a note. A new note with nothing in it offers a few too.
- **Save as Template**, in a note's menu, makes a template of a note you already have.
- A template you are editing has a bar at the top. **Insert** adds the date, the time or the title's place, so there are no words to remember. **Use For** makes daily notes or a folder's new notes start from it.
- Select some text in Source and a bar comes up over it, as it does in Inline. `esc` puts it away.
- That bar does more in both. It makes headings, bulleted and numbered lists and quotations as well as todos, tints what the text already has, and takes it off again. **Link** asks for the address right there, and changes or removes the link you are on. They are all in **Format** too.
- Type `/` on an empty line, in Source or Inline, for a list of what you can put there: a table, an image, a callout, a diagram, a todo, today's date and more. Type a few letters to narrow it and press `↩`.
- **Add Image or File…** in **Edit** lets you pick a file to put in the note.
- The terminal version has these too. `esc` in its list chooses nothing. `N` has the ready-made templates, **New Template** and **Save as Template**. While you write, a bar comes up over selected text, where `*` makes it bold, `_` italic, `=` highlighted, `#` a heading, `+` or `.` a list, `>` a quotation and `[` a link, and `/` on an empty line lists what you can put there.
- In the terminal version you can rename, move, duplicate, pin and delete notes. Press `.` on one, or right-click it, for the same menu as in the app. `r` renames and `⌫` in the list moves to the Trash, and links in your other notes follow. `⌃Z` takes back a move, a rename, a copy or a deletion, and `⌃Y` does it again.
- The terminal version changes tags. Press `#` on a note to add tags or take them off, and `.` on a tag in the sidebar for **Rename Tag…** and **Remove Tag…**, which show you every line that will change first.
- The terminal version has the menu of a folder. You can make, rename, move and delete folders there, and **Customise Folder…** gives one its icon, colour, description and template. Collections are under **Links** in its sidebar, with the same menu, and a saved link can be moved from one to another.
- Lists in the terminal version are in the order you choose for them, and `S` chooses it. `x` and `⇧↓` select several notes, to pin, copy, move, tag or delete together. `⌃S` keeps the search you are making, here and in the app.
- Writing in the terminal version has the rest of what the app has. Notes are offered after `[[`, and tags, days, callouts and emoji as you type them. `⌃F` finds in a note and `tab` replaces. Misspelt words are underlined, and `⌃O` or a right click has the guesses for one, the **Table** menu and every command for the text. `/` adds an image or a file, by its path or its address.
- In a table in the terminal version, `tab` goes to the next cell and `↩` makes a row.
- Headings fold in the terminal version. Go to one with `tab` and press `space`. What you fold there is folded in the app too.
- The terminal version has note info. Press `i` for the headings beside a map of the note, its figures, its links both ways and its history.
- Earlier versions of a note are in the terminal version too. Open one to see what changed, compare the whole note, restore it with `r` or copy it with `c`. A conflict copy can be compared with its note there, and either one kept.
- Saved links can be changed in the terminal version. `i` opens a link's details, `e` goes to the page's text and fetches it if it is not saved, and `=` highlights words in it. **Check for Dead Links** is there too, and what either version finds shows in both.
- The terminal version has the calendar of your daily notes and the one of your todos, by the week or the month. Press `D`. On the Todo calendar `↩` on a day adds a todo due then, and you can drag a todo to another day.
- The terminal version has Settings. Press `,` for the same panes as in the app. What you change there applies in the app at once, and the other way round. Themes, colours, folder names, shortcuts, private folders and connecting an assistant are all there.
- The terminal version has **Explore**. Press `5` for the map of your notes and the links between them, drawn in the colours of your folders. Go from note to note with the arrows, press `↩` to see what one is linked to and `↩` again to open it.
- The terminal version exports. **Export as Web Page…** and **Export as PDF…** are in the menu of a note, and the files are the same as the app's. `tab` in a note goes to code, to copy it with `↩`, and to images, to save them. On a link to a web page, `u` saves it in Links.
- Diagrams can be changed in the terminal version. Go to one with `tab` and press `↩`: it has a page of its own with its parts in a list, and in Ghostty and kitty its drawing beside them. `↩` writes on a part, `a` adds one, `.` has the rest, and `e` shows its Mermaid text. `s` saves it as a file.
- The terminal version opens markdown files from outside your notes, such as a README. Use **Open Markdown File…** behind `:`, or drop one on the terminal. Each has the whole page, with **Add to Inbox** at its top right, and `esc` goes back to your notes. **Open Recent** lists the same files as in the app.
- The terminal version imports. **Import from Bear…** and **Import Links…** are behind `:`. Type the path of the file or drop it there, and you see what is in it before anything is made.
- The terminal version has the **Trash**, at the foot of its sidebar, with **Put Back**, **Delete Now…** and **Empty Trash…**.
- Press `:` in the terminal version for every command by its name.
- Choose the colour of highlighted words: yellow, orange, pink, purple, blue or green. It is under **Highlight** in Settings → Appearance and in **Format → Highlight Colour**, and behind `:` in the terminal version.
- **Table…** after a slash, and **Insert Table…** in the Format menu, ask how many columns and rows you want.
- `↩` at the end of a todo starts another one, and `↩` on an empty one stops. Bulleted and numbered lists do the same, in the app and in the terminal version. `⇧↩` starts a plain new line.

## Changed

- Highlighted words are on a clear yellow. They were on a brown that was hard to see.
- In Inline, what you select stays formatted. The line used to turn back into markdown while you formatted it. Typing over some of it, deleting or cutting keeps the formatting of the rest whole, and what you copy has all its marks.
- **Edit** on a link in Inline opens its address for you to change.
- **Settings → Templates** is shorter. The ready-made templates are in the panel that `⌥⌘N` opens, where you can use them without adding them first, and the words that are filled in are under **Insert** on a template.
- **Changes made by assistants**, in Settings → AI access, is a calendar with the number of changes on each day. Click a day to see what was changed. It has moved up to just under the switch, and the app keeps about the last 10,000 changes, where it kept 1,000.
- In the terminal version `n` makes the note in the folder you are in, from the folder's template if it has one, and shows it. It always went to the Inbox before.
- The same thing now has the same name everywhere. **Reveal in Finder** is **Show in Finder**, **New Capture** in the menu bar icon's menu is **Quick Capture**, **Save a Link…** is **Add a Link…**, and a collection's **Icon and Description…** is **Customise Collection…**. **Delete Now…** and **Empty Trash…** have an ellipsis, because they ask first.
- A todo is called a todo everywhere. **Toggle Todo**, the bar over selected text, the list after a slash, note info and AI access said task.
- Click a todo's words, in the list or the calendar, to go to its line in its note. Its right-click menu is the same in both, and one that is done has it too.
- **Go** has **All Notes**, **Inbox** and **Trash**, so that every place in the sidebar is there. A collection has **Move To** in its menu, as a folder does.
- **Explore** opens the same way from the sidebar and from the menus: with the note that was open picked out, if it is on the map.
- `esc` on the whole map in Explore does nothing. It used to go back to the last note, and round again. `⌫` still goes back.
- The cross on an earlier version closes the panel. The arrow beside it goes back to the list.
- A click outside **Add Tag** or **Keep This Search** no longer throws away what you have typed.
- Pinned notes come first in the terminal version too, and what you pin, delete, keep or colour in one shows in the other at once.
- When you change a note's title in the terminal version, its file is renamed to match once you close the note, as in the app. It used to keep its old name.
- What the terminal version says at the foot is shown whole, and longer messages stay longer. The end of a long one used to be cut off.
- In the terminal version `esc` in a search goes back to where you were. It used to leave you in All notes.

## Fixed

- A table in a note shows as its words in the note list and the calendar, without the lines between its cells.
- A space typed at the end of a table’s cell in Inline stays there. The caret used to jump to the next cell, and what you typed next went there.
- Highlighted words and diagrams in an open note change with the theme in Inline. They kept the colours of the one before.
- Words you select or find in a second-level heading are tinted in Inline, as everywhere else.
- The formatting bar comes up when a selection ends on a link, and at the top of a note it no longer covers what you selected.
- Pictures and links in a template still work in a note made in another folder.
- The Highlight button marks the words you have selected in a saved page. Pressing it used to clear the selection first, so nothing was marked; `⇧⌘H` and the right-click menu were not affected.
- Choosing Todo, Links or Explore just after the app opens no longer has today's note open over it.
- A note you rename stays chosen in Explore.
- **Import Links…** takes a CSV file, as the guide says it does. Every one was refused as not a file of text.
- Tooltips show the key where some had it typed in the words, and buttons that did not change when pressed now do.
- In the terminal version, the shadow of the list a slash brings up no longer falls on what you are typing.
