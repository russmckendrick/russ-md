<picture class="app-icon">
  <source media="(prefers-color-scheme: dark)" srcset="/icons/ink-blue-dark.svg">
  <img src="/icons/ink-blue-default.svg" width="128" height="128" alt="The Russ.MD app icon">
</picture>

# Russ.MD

Markdown notes for the Mac, kept as plain files in a folder you choose.

```bash
brew install --cask russmckendrick/tap/russ-md
```

<p class="meta">Version {{version}} · macOS 15 or later on Apple silicon · <a href="https://github.com/russmckendrick/russ-md/releases/latest">Disk image</a> · <a href="/releases/">What changed</a></p>

<picture class="shot">
  <source media="(prefers-color-scheme: dark)" srcset="/images/today-dark.png">
  <img src="/images/today-light.png" width="1600" height="1014" alt="Russ.MD showing today's note: the sidebar, the list of notes, and the note with its week strip, tasks and a code block">
</picture>

<!-- sheet -->

## What it does

### Writing

- Notes are saved as you type, as `.md` files. There is no database.
- The editor shows the markdown lightly styled. `⌘B`, `⌘I` and `⌘L` make text bold, italic or a task.
- An image pasted or dropped into a note is saved in the folder's `assets/` and linked from the note.

### Reading

- `⌘E` shows the note rendered: tables, highlighted code, task boxes you can tick, images and Mermaid diagrams in the theme's colours.
- A note can be exported as a web page or a PDF.

### Through the day

- The app opens on today's note, `Daily/YYYY-MM-DD.md`. A week strip and a month calendar move between days.
- `⌃⌥Space` in any app opens a small capture panel. What you type goes into today's note under the time, or into `Inbox` as a new note.
- An icon in the menu bar opens a quick entry box that does the same.

### Finding and linking

- `⌘K` jumps to a note by its title or runs a command. `⇧⌘F` searches every note, and `⌘F` the open one.
- `[[Wiki links]]` connect notes, and renaming or moving a note updates the links to it.
- A `#tag` in a note or its front matter lists the note under that tag in the sidebar.

### Looks

- Paper Light and Paper Dark follow the system's appearance. Thirteen other themes are included, from Dracula to Solarized, and a theme of your own is a file of nine colours.
- The Paper themes take one of seven accents, and while the app runs the notebook in the Dock is the same colour. Choose one here and this page's links follow it.

{{notebooks}}

### AI assistants

- `russmd-mcp`, which comes with the app, lets an assistant such as Claude Desktop or Claude Code use your notes.
- It is off until you turn it on. You choose whether an assistant may only read, may add notes or may edit them, and which folders stay private. Settings lists every change an assistant has made.

## Your notes

- Each note is a file in a folder you pick, in iCloud Drive, Dropbox, Documents or anywhere else, so the same notes open in any other editor.
- The app keeps nothing of its own in that folder. Its settings are in `~/Library/Application Support/Russ.MD/`.
- A save writes a temporary file and renames it over the note, so a crash cannot leave half a note. Front matter is never changed, and line endings are kept.
- A deleted note goes to the app's own Trash and stays there until you empty it.

## Help

- The [guide](/guide/) explains each part of the app, starting with [getting started](/guide/getting-started/).
- [Troubleshooting](/guide/troubleshooting/) has what to try when something does not work.
- To report a problem or ask a question, open an issue on [GitHub](https://github.com/russmckendrick/russ-md/issues).
