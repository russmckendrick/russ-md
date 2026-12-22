# Importing from Bear

Russ.MD can bring your notes over from [Bear](https://bear.app/), with their images, attachments, dates, tags and links. It works from a file that you save from Bear. Your notes in Bear are not opened or changed.

## Save your notes from Bear

In Bear on your Mac, do one of these:

- **Everything:** choose **File → Backup Notes…**, which saves one `.bear2bk` file.
- **Some notes:** select them, choose **File → Export Notes…** and the **TextBundle** format.

An export as markdown can be imported too, with its attachments, but it does not say which notes were archived or link notes by Bear's own addresses.

## Import them

1. In Russ.MD, choose **File → Import from Bear…**. It is also in the command palette, which `⌘K` opens.
2. Choose the backup, the exported notes, or a folder of them.
3. Look at what was found. Nothing has been written yet.
4. Choose **Import**, or press `↩`.

There are two choices:

| Choice | When it is on |
|--------|---------------|
| **Make folders from tags** | A note goes in a folder named after its first tag, so a note tagged `#work/plans` goes in `work/plans`. The tag stays in the note |
| **Bring archived notes** | Notes you archived in Bear come too, in a folder called `Archive` |

The notes go in a new folder called `Bear`. If you already have one, the folder is `Bear 2`, and so on. No note you have is changed. If you do not like the result, move that folder to the Trash and import again. The images stay in `assets`, and importing the same ones again does not make second copies.

## What changes in the notes

Most of a note is the same markdown in both apps. These are rewritten:

| In Bear | In Russ.MD |
|---------|------------|
| `==highlight==` | `<mark>highlight</mark>` |
| `~underline~` | `<u>underline</u>` |
| `#two words#` | `#two-words` |
| `[[Note/Heading]]` | `[[Note#Heading]]` |
| A link that starts `bear://` and opens a note | A wiki link to that note |
| A callout with a title of its own | The callout, with the title in bold on its first line |
| An image | The same image, kept in `assets` |
| A PDF or another file | The same file, kept in `assets` and [shown as a card](writing-notes.md#other-files) |
| A note with no title | A note named for its day, such as "Note from Sunday 2 July 2023" |

Text in code is left as it is. A tag that is only a number, such as `#2024`, stays in the text but is not a tag in Russ.MD, where a tag has at least one letter.

## What is left out

The window lists these before you import:

- Notes in Bear's trash.
- Locked notes, which Bear keeps encrypted.
- Notes with nothing in them.
- Files that no note shows.
- Images and files that a note shows but the export does not have. Open the note in Bear to see whether it still has them.

Pins and the width you gave an image are not brought.

If the window says the file is a copy of Bear's database, it was probably saved on an iPhone or iPad. Save the notes from Bear on a Mac as above.
