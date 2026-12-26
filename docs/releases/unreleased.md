# Unreleased

What has changed on `main` since the last release. A change that a user of the app would notice is added here in the commit that makes it. When a release is cut, this becomes `docs/releases/<version>.md`, the text of the GitHub Release, and this file goes back to the empty headings below.

## New

Nothing yet.

## Changed

- The app icon and About window use the new notebook design. The Dock defaults to Graphite and follows an accent you select in Settings.
- Pro replaces Paper. Saved light and dark choices keep their appearance and any custom accent. Printing and standard exports use Pro Light. The terminal starts in Pro Dark.
- Large Explore maps appear while the layout finishes. Explore remembers positions between launches and recalculates only the parts affected by changes.
- Links uses one solid surface for cards, lists and reading. Saved articles share the note reader’s layout and scrollbar at the edge of the page.
- Month highlights today and shades weekends. The list below the calendar shows scheduled todos with their full names, due times and source notes.
- Explore keeps notes in place as you follow links. The inspector shows incoming and outgoing links and lists notes without links separately. The selected note pulses gently unless Reduce Motion is on.
- Week shows a row for each day, with due times and links to the source notes. Busy days expand to show every task.
- Use the toolbar to hide the sidebar and note list independently. Source keeps fold arrows visible beside headings, code blocks and front matter that can be collapsed. Inline and Read keep the scrollbar at the edge of the pane.
- Note titles in the list, search results and Trash use the Mac system font. The selected note takes a tint of your accent colour.
- New installations follow the Mac’s appearance with Pro Light and Pro Dark. The note fills its column, the sidebar has coloured icons and All notes returns to your note after Todo, Links or Explore.
- Use Search above the note list to jump to a note or run a command. The list shows folders and groups recent notes by date.
- Choose the Source font, size and appearance separately in Settings → Editor.
- Source uses the full column, with line numbers and a line and column indicator. Both can be hidden.
- Inline and Read use system headings with space between sections.
- Switching views carries the visible section across. Editing a paragraph in Inline hides surrounding Markdown marks.
- Expand unscheduled todos below the calendar without leaving the month or week.
- Links uses the same title style and selection tint as the note list. Earlier versions use the new heading sizes.
- Quick capture, quick entry and the folder chooser use the system font.
- When a note opens with a heading, typing starts after its Markdown marker.

## Fixed

- Folding a heading in Source hides its final line of text too.
