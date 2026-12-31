# How your notes are kept

Your notes are ordinary files in an ordinary folder. This page says what is on disk, how the app saves, and what happens when something else changes your notes at the same time.

## Plain files

- A note is a `.md` file. Files ending `.markdown` are listed as notes too. Other files are ignored, and so are files and folders whose names start with a full stop. Symbolic links are not followed.
- Notes are UTF-8. Whatever line endings a file uses are kept. A byte order mark at the start and a missing line break at the end are kept too.
- YAML front matter, the block between `---` lines at the top of a note, is changed only by what you do: adding, renaming or removing a [tag](finding-and-linking.md#tags-in-front-matter), moving a note on a [board](writing-notes.md#notes-as-a-board), or putting back an earlier version.
- Nothing is kept in a database.
- Tags are the `#tag` words in a note's text, and the names under `tags:` in its front matter. The app reads them and keeps no list of its own on disk. A note has a tag only because its file says so. See [Finding and linking](finding-and-linking.md#tags).

Because they are plain files, the same notes open in any other editor. You can keep the folder in iCloud Drive, OneDrive, Dropbox or Google Drive, or under git.

## Folders and names

A notes folder might look like this:

```
Russ.MD/
├── Daily/
│   ├── 2026-12-18.md
│   └── 2026-12-19.md
├── Inbox/
│   └── Call with Sam.md
├── Work/
│   └── Projects/
│       └── Project kickoff.md
├── AI/
│   └── Instructions.md
└── assets/
    └── 2026/
        └── 12/
            └── 2026-12-19-143212.png
```

| Folder | What it holds |
|--------|---------------|
| `Daily/` | One note a day, named by its date. You can change the folder's name in Settings |
| `Inbox/` | Notes made by capture and the quick entry box, and new notes made while you were looking at **Today**, **All notes** or **Inbox** |
| `assets/` | Images you paste, drop or fetch, in a folder for each year and month. It is not shown in the sidebar |
| `AI/` | Notes made by assistants, and your instructions note. Only there if you use [AI access](ai-assistants.md). You can change its name |

The rest is your own folders, as deep as you like.

A note's title is its first `# ` heading, or its first line if it has no heading. Its file is named after the title and renamed when you change the heading in the app. [Writing notes](writing-notes.md#titles-and-file-names) has the rules.

## Saving

There is no Save command. The app saves a note less than a second after you stop typing, and again when you move to another note.

Every save goes to a temporary file beside the note, which is then given the note's name. So a crash or a sync service never sees half a note. The temporary file has a name that starts with a full stop, and is there only for a moment.

If the app is stopped in the middle of a save, the note is whole and the temporary file may be left behind. The next time the app starts, a leftover that has lain untouched for ten minutes is moved to the Trash, not deleted.

Moving a note to the Trash, in the app, moves it into the app's own Trash, in `~/Library/Application Support/Russ.MD/Trash`, with the images that go with it. Nothing goes into your notes folder for this. A note stays in the Trash until you choose **Delete Now…** or **Empty Trash…**, and the app asks first. See [The Trash](writing-notes.md#the-trash).

## When something else changes a note

The app watches your notes folder. A note that is added, changed, moved or deleted by another program, such as a sync service or another editor, shows up in the sidebar and the note list with no refresh.

```mermaid
flowchart TD
    change["A file changes on disk"] --> isopen{"Is it the open note?"}
    isopen -- "No" --> refresh["The sidebar and note list update"]
    isopen -- "Yes" --> unsaved{"Unsaved edits in the app?"}
    unsaved -- "No" --> reload["The note reloads in place"]
    unsaved -- "Yes" --> conflict["Both versions are kept"]
```

If you have the note open and it changes on disk while you have edits that are not saved yet, neither version is thrown away. The version on disk is shown, and your version is saved beside it as `Title (conflict 2026-12-19 14.32).md`. A message above the note says so, with two buttons:

- **Compare** shows the whole note with the differences marked. Lines with a **−** are only in the note, and lines with a **+** are only in your version. **Keep This Note** leaves the note as it is, and **Use My Version** puts your version in it. Either way the copy then goes to the Trash, from which you can put it back. `⌘Z` takes your version out of the note again. Press `esc` to decide later.
- **Show My Version** opens the copy, which is an ordinary note.

If you closed the message, right-click the copy in the note list and choose **Compare with Original**.

A file that you rename or move outside the app is respected. The app only renames a file to follow its heading when you change the heading in the app, and does not rewrite links for a change made outside it.

## Notes in a sync service

A sync service may list a note without having downloaded it. Such a note is shown with a cloud beside its date. It is listed by its file name and is not read, so that opening the app does not download your whole folder. Search and the palette find it by its name only, and links inside it are not counted or rewritten, until you have opened it.

Opening it fetches it. The note says **Downloading this note from the cloud…** while it waits, and says why if it fails.

This has been tried with iCloud Drive. It has not been tried with other sync services.

## What the app keeps elsewhere

The app's own state is never in your notes folder. No index, cache or hidden file is kept there. It is in two places:

| Place | What is in it |
|-------|---------------|
| `~/Library/Application Support/Russ.MD/` | `settings.json`, your settings. `folds.json`, the headings you have folded. `window.json`, the window's size, place and column widths, and whether note info is shown. `pins.json`, which notes are pinned. `folders.json`, the icons, colours and descriptions you have given folders, and which folders and tags are shown as boards, with their columns. `last-note.json`, the note you last had open. `capture-draft.md` and `capture-draft-title.txt`, text left in the capture panel or quick entry box. `themes/`, your own themes. `activity.jsonl`, the list of changes made by assistants. `backups/`, copies of an assistant's configuration file made by Connect. `Trash/`, what you have deleted, until you empty it. `History/`, [earlier versions](finding-and-linking.md#earlier-versions-of-a-note) of your notes, each a compressed copy you can open from the Finder |
| `~/Library/Caches/Russ.MD/` | A PDF while it is being made, in `exports/`, and what the PDFs and pictures in your notes say, in `File text/`, so that a [search](finding-and-linking.md#in-pdfs-and-pictures) can look in them. Only your account on the Mac can open that folder |

**Settings → Notes folder** shows both folders, and has a **Show in Finder** button for each.

The search index, which makes search fast, is held in memory only, and so is the list of tags in the sidebar, which is worked out when the index is built. Both are rebuilt when the app starts.

## Changing your notes folder

**Settings → Notes folder → Change…** points the app at another folder. It never moves or copies notes. The notes in the old folder stay where they are, and you can go back to them by choosing that folder again. Pins are remembered for each folder.

## Your own backups

Russ.MD does not back up your notes. They are files, so any backup you already use for your Mac covers them. The [earlier versions](finding-and-linking.md#earlier-versions-of-a-note) it keeps are for undoing a change. They are not a backup: they are on the same disk, each Mac has its own, and they do not include images.
