# Unreleased

What has changed on `main` since the last release. A change that a user of the app would notice is added here in the commit that makes it. When a release is cut, this becomes `docs/releases/<version>.md`, the text of the GitHub Release, and this file goes back to the empty headings below.

## New

- Callouts, written as GitHub writes them. A quotation that starts with `[!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]` or `[!CAUTION]` is drawn as a coloured card in the read view, in the inline style and in exports. Type `> [!` to be offered the five, or use **Format → Insert Callout**.
- Emoji by name. `:tada:` and GitHub's other shortcodes are shown as emoji in the read view, the inline style, the note list and exports. Type `:` and two letters to be offered the names that fit. The note keeps the shortcode.
- Import from Bear. **File → Import from Bear…** reads a backup or an export from Bear, says what is in it, and brings the notes into a folder of their own with their images, attachments, dates, tags and links. The guide has [a page on it](../guide/importing-from-bear.md).
- Files in notes. A PDF is shown as a card with its first page, and **Open** opens it. Any other file is a card with its name, kind and size, and **Show in Finder**. A file in the middle of a sentence is a small chip. They look the same in the read view, the inline style and exports.
- Drag any file into a note, or paste one copied in Finder. It is copied to `assets`, as an image is, and goes where you drop it.
- HEIC and AVIF photos are shown.
- Icons, colours and descriptions for folders. Right-click a folder and choose **Customise Folder…** to pick from 1,818 icons, give the icon one of the seven accent colours, and say what the folder is for. The description is shown above the folder's notes, and AI assistants are given it when they list your folders.
- Note info. Press `⇧⌘I`, or the button beside Share, for a panel in the corner of the window with the note's contents, its figures, its links in both directions, and its history with what AI assistants have changed. A small map of the note shows where you are; click or drag it to move. When you point elsewhere the panel shrinks to the map alone.
- Explore, a map of your notes and the links between them. Click **Explore** in the sidebar, or choose **Go → Explore**. Click a note to put it in the middle, with the notes that link to it on one side and those it links to on the other, and go from one to the next. Zoom in with the wheel, a pinch or `=` and `-`, drag to move, and click a folder at the bottom to see only its notes. The guide has [a section on it](../guide/finding-and-linking.md#explore).

## Changed

- The accent works in every theme. **Settings → Appearance → Accent** starts with the theme's own, and any of the seven after it is used whichever theme you are in. An accent you had already chosen is kept, and now applies to all themes.
- A click on a link to a file that is not a note, opens it if it is a PDF, and shows it in Finder if it is anything else.
- The note list leaves out the marks of `<mark>` and `<u>`.
- The icons for Settings in the sidebar, and for General and Shortcuts in the Settings window, have been redrawn.
- The calendar opens from an arrow on **Today** in the sidebar, over the window, and closes when you choose a day. The **Calendar** row at the foot of the sidebar has gone.
- Exported web pages and PDFs have been redesigned. A page has the day the note was changed and how long it takes to read above the title, larger headings, tables with rounded edges, the language above each block of code, tags as chips, and pictures centred with their title under them. In a wide window the note is a sheet with a list of its sections beside it. A PDF of more than one page has the title and page number at the foot of each, and a heading is no longer left alone at the bottom of a page.
- In the inline style an image or a file stays where it is when you click it, and nothing below it moves. It is selected with a ring round it, and a small bar has its description, **Show in Finder** for an image, **Markdown**, and a button to remove it. The markdown opens in a box the size of the image, so that does not move anything either. The arrow keys go on to it and past it, `⌫` removes it and `↩` starts a line below.
- Images dropped on a note go where you drop them, not where the caret is.

## Fixed

- A file dragged on to a note from Finder is added in the inline style too. It was ignored there, and in the source style when a key was the last thing pressed.
- A markdown file that is attached to a note, and kept with the images, is not listed as a note.
- Selecting several blocks in the inline style no longer pushes them apart.
- The caret can be seen in the gap between two blocks in the inline style.
- An image on a line of its own, straight after a line of text or before one, is drawn as an image of its own and not as part of the sentence.
