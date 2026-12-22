# Troubleshooting

Problems you might meet, and what to do about each. The words in bold are the words the app uses.

## The capture shortcut does nothing

If another app has taken `⌃⌥Space`, or the shortcut you chose, a message appears in the main window: **The shortcut ⌃⌥Space is in use by another app**. It says **Choose another in Settings, under Shortcuts.** The same row in **Settings → Shortcuts** says **In use by another app, or by another copy of Russ.MD**.

Open **Settings → Shortcuts**, click **Press keys…** on the row, and press other keys. A shortcut needs `⌃` or `⌥`, or a function key. See [Daily notes and capture](daily-notes-and-capture.md#changing-the-shortcuts).

If Russ.MD is not running, the shortcut does nothing. Quitting with `⌘Q` stops it. Closing the window does not.

## The window has gone but the app is still running

That is how it is meant to work, so that capture is always ready. To bring the window back, click the app's icon in the Dock, press `⌃⌥T`, choose **Window → Russ.MD**, or choose **Open Russ.MD** from the menu bar icon's menu. To quit, press `⌘Q`.

## The menu bar icon is not there

It can be turned off. Turn on **Show Russ.MD in the menu bar** in **Settings → Shortcuts**. See [Daily notes and capture](daily-notes-and-capture.md#the-menu-bar-icon).

## My notes are not where I expect

Open **Settings → Notes folder**. **Current folder** shows the folder the app is reading, and how many notes it holds. **Reveal in Finder** shows it. If it is the wrong one, **Change…** points the app somewhere else. Changing the folder never moves your notes, so the ones in the old folder are exactly where they were.

If the app opens with **No folder has been chosen yet**, choose one from **Settings → Notes folder → Change…**.

Notes made by capture and the quick entry box are in the `Inbox` folder, and daily notes are in `Daily`. See [How your notes are kept](how-notes-are-kept.md#folders-and-names).

## A note has been renamed

The file name follows the note's first heading, a couple of seconds after you stop typing. Daily notes are the exception: they keep their date. See [Writing notes](writing-notes.md#titles-and-file-names).

## This note was changed outside Russ.MD while you were editing it

Another program changed the note on disk while you had edits that were not saved yet. Neither version has been lost. **Compare** shows what differs and lets you keep one of the two. **Show My Version** opens your version, which was saved beside the other as `Title (conflict 2026-12-19 14.32).md`. See [How your notes are kept](how-notes-are-kept.md#when-something-else-changes-a-note).

## A note shows a cloud, or cannot be downloaded

A sync service has listed the note without downloading it. Open it and the app asks for it. **Downloading this note from the cloud…** shows while it waits. If it fails, the message starts **This note could not be downloaded from the cloud.** and says why. Check that the sync service is running and has a connection, then open the note again.

Until a note has been downloaded, search finds it by its name only. See [How your notes are kept](how-notes-are-kept.md#notes-in-a-sync-service).

## Search does not find a word I know is there

Search looks for every word you type, in any order, so a misspelt word finds nothing. Try fewer words. A note in the cloud that has not been downloaded is found by its name only. If you search the moment the app opens, it may say **Reading the notes…** while it reads them. Wait a moment.

## A tag does not show up

- The `#` must be at the start of a line, or after a space, `(` or an emphasis mark. `C#` and `page#section` are not tags.
- The name needs a letter, so `#123` is not a tag.
- A `#` in a code block, in inline code, in a link or in a wiki link is not a tag, and neither is one after a backslash.
- A tag with spaces in it, `#two words#`, is not read.
- In front matter, a tag has to be under the key `tags` or `tag`. It shows as a chip above the title in the read view and the inline style; the source style shows the front matter as written.
- The **TAGS** section is in the sidebar only when at least one note has a tag.

See [Finding and linking](finding-and-linking.md#tags).

## An image will not go in

- **“…” is not an image** means the file is named as an image but does not hold one, or an address gave something else. Open the picture in Preview and export it as PNG or JPEG.
- Images over 25 MB are refused.
- For **Add Image from Address…**, use an `https` address. macOS may refuse plain `http`.
- The read view and exports show an image only if the file is in your notes folder. The app puts the images it adds in `assets`.

See [Writing notes](writing-notes.md#images).

## A diagram shows its source instead

Mermaid could not draw the diagram, and the read view shows the text with the reason underneath. Fix the diagram's text in the edit view. In the inline style the reason is shown under the text as you type, and goes when the diagram can be drawn. See [Reading and exporting](reading-and-exporting.md#diagrams).

## Exporting fails

- **There is no note to export** means no note is open. Open one, then export it.
- **Could not export “Title” as a PDF** is followed by the reason. A PDF is made one at a time, so if one is already being made, the app says **A PDF is already being made**. Wait for it, then try again.
- **The image cannot be saved**, with **It is not a file in the notes folder**, means the image you tried to save from the read view does not come from a file in your notes folder.

See [Reading and exporting](reading-and-exporting.md#exporting).

## This link cannot name a note

A wiki link is read by its own marks, so a link whose name contains `#`, `|`, `[` or `]` cannot name a file or a folder. Take those marks out of the name. [Finding and linking](finding-and-linking.md#wiki-links) has the rules.

## The editor is slow in a very long note

Inline still parses the note when its text changes. If typing slows down in a very long note, choose **Source** at the top of the note.

## The text is too small, too big or the window too clear

- `⌘0` goes back to the normal text size. **Settings → Editor** has **Size** and **Line width**.
- **Settings → Appearance → Window → Glass** sets how see-through the window is. 100% is solid. If **Reduce Transparency** is turned on in macOS, the window is solid whatever you set.

## A theme of mine is not listed

Under **Settings → Appearance → Your own themes**, a file the app could not use is listed by name with the reason. The usual causes are a missing colour, a colour not written as `#rrggbb`, a file that is not valid JSON, or a file name that a built-in theme already has. For that last one the app says **Give the file another name**. See [Themes and settings](themes-and-settings.md#your-own-themes).

## Open at login is dimmed or says it did not work

- **Only the installed app can be opened at login** means this copy is not the installed one.
- **macOS is running this copy from a temporary place** means the app is running from a disk image or the Downloads folder. Move Russ.MD to your Applications folder and open it from there.
- **macOS is waiting for you to allow this in System Settings → General → Login Items** means macOS wants your approval. Click **Login Items…**.
- **macOS did not make the change** is followed by macOS's own reason.

Opening at login has not yet been tried for real.

## An assistant cannot see my notes

Check each of these in **Settings → AI access**:

- **Let AI assistants use your notes** is on.
- The note is not in a private folder.
- The level allows what you asked. **Read only** cannot make or change a note.
- The assistant has been told. For Claude Desktop, quit it and open it again after **Connect**.
- The row under **Connect** does not say **Set up to start another copy of the server**. If it does, click **Repair**.
- The app does not say that `russmd-mcp` was not found beside it. The program is part of the app, and it needs to stay in the same place.

See [AI assistants](ai-assistants.md).

## macOS asks whether Russ.MD may use a folder

macOS asks before an app reads folders such as Documents, iCloud Drive or a drive that you can take away. Say yes to the folder your notes are in. If you said no, allow it in System Settings, under Privacy & Security, and open the app again. The app has not yet been seen asking, so what macOS shows may differ from this.
