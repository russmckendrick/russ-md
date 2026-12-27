# Unreleased

What has changed on `main` since the last release. A change that a user of the app would notice is added here in the commit that makes it. When a release is cut, this becomes `docs/releases/<version>.md`, the text of the GitHub Release, and this file goes back to the empty headings below.

## New

- The icons at the top of the sidebar can have colours of your choosing. Right-click **Today**, **All notes**, **Inbox**, **Todo**, **Links** or **Explore** and pick from **Icon Colour**, or use **Sidebar icons** in Settings → Appearance. The terminal version uses the same colours.
- You can select no note. Press `esc` in the note list or `⇧⌘A` from anywhere, click below the last note, or right-click the note and choose **Deselect**. Under Today that takes you to the calendar, and in Todo, Links and Explore to their page.
- With no note selected, the sheet has the lines from the top of russ.md behind it, faint and moving slowly. They stay still with Reduce Motion on, and are left out with Increase Contrast on.
- Templates are chosen by sight. Press `⌥⌘N` to see each one as a small page, with the ready-made ones beside your own, and click one to start a note. A new note with nothing in it offers a few too.
- **Save as Template**, in a note's menu, makes a template of a note you already have.
- A template you are editing has a bar at the top. **Insert** adds the date, the time or the title's place, so there are no words to remember. **Use For** makes daily notes or a folder's new notes start from it.
- Select some text in Source and a bar comes up over it with bold, italic, strikethrough, highlight, code, link and task, as it does in Inline. `esc` puts it away.
- Type `/` on an empty line, in Source or Inline, for a list of what you can put there: a table, an image, a callout, a diagram, a task, today's date and more. Type a few letters to narrow it and press `↩`.
- **Add Image or File…** in **Edit** lets you pick a file to put in the note.
- The terminal version has these too. `esc` in its list chooses nothing. `N` has the ready-made templates, **New Template** and **Save as Template**. While you write, a bar comes up over selected text, where `*` makes it bold, `_` italic and `=` highlighted, and `/` on an empty line lists what you can put there.

## Changed

- **Settings → Templates** is shorter. The ready-made templates are in the panel that `⌥⌘N` opens, where you can use them without adding them first, and the words that are filled in are under **Insert** on a template.
- **Changes made by assistants**, in Settings → AI access, is a calendar with the number of changes on each day. Click a day to see what was changed. It has moved up to just under the switch, and the app keeps about the last 10,000 changes, where it kept 1,000.

- In the terminal version `n` makes the note in the folder you are in, from the folder's template if it has one, and shows it. It always went to the Inbox before.

## Fixed

- Pictures and links in a template still work in a note made in another folder.
- The Highlight button marks the words you have selected in a saved page. Pressing it used to clear the selection first, so nothing was marked; `⇧⌘H` and the right-click menu were not affected.
