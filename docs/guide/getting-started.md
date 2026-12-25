# Getting started

This page covers what Russ.MD needs, where your notes go the first time you open it, and what the parts of the window are for.

## What you need

Russ.MD needs macOS 15 or later on a Mac with Apple silicon.

## Installing

Russ.MD is installed with [Homebrew](https://brew.sh), from a cask in the author's tap:

```bash
brew install --cask russmckendrick/tap/russ-md
```

Homebrew downloads the disk image from the GitHub Release and puts `Russ.MD.app` in your Applications folder. The app is signed with a Developer ID and notarised by Apple, so it opens without a warning.

It also gives you a command, `russmd`, for [using your notes from a terminal](from-a-terminal.md).

Open the app from your Applications folder. Opening at login only works for the installed app, and it is unavailable in a copy that macOS runs from a temporary place, such as a disk image or Downloads.

macOS may ask whether Russ.MD can use the folder your notes are in, such as Documents, Desktop, Downloads, a folder kept by a sync service, a network volume or a removable one. Allow it. The app cannot read or save your notes without it.

### Updating

Russ.MD looks for a new release when it opens and once a day, and you can ask it to with **Russ.MD → Check for Updates**. When it finds one by itself it tells you in a macOS notification; the first time, macOS asks whether Russ.MD may send them. When you asked, the answer comes in an alert, even when you already have the latest version. Either way, a row at the bottom of the sidebar says **Update available** until the update is done. Click it to see what you can do.

If you installed it with Homebrew, Homebrew updates it. **Copy Command**, on the notification or the alert, copies the command:

```bash
brew upgrade --cask russ-md
```

If you downloaded the disk image yourself and put the app in place, **Install Update** downloads the new version, checks that it is the file the release describes and that it is signed by the same developer and notarised by Apple, and puts it in place of the old one. The row in the sidebar shows how far it has got. When it is done, it says **Restart to update**, and a notification offers **Restart**; either starts the new version, saving what you have open first. If something does not check out, the app you have is left as it is. This needs an account that can write to the folder the app is in.

Looking by itself can be turned off in Settings → General → Updates.

### Removing

To remove the app:

```bash
brew uninstall --cask russ-md
```

Adding `--zap` to that also deletes the app's settings and caches from `~/Library`. Your notes folder is never touched. See [How your notes are kept](how-notes-are-kept.md#what-the-app-keeps-elsewhere) for what those are.

### Licences

Russ.MD is MIT licensed. It is built from open-source Rust crates, each under its own licence, and their notices are in the app, in `Russ.MD.app/Contents/Resources/THIRD-PARTY-NOTICES.txt`. **Russ.MD → About Russ.MD** shows the app's version, with a link to the website, russ.md.

## Choosing your notes folder

The first time you open the app it asks **Where should your notes live?** It explains that notes are plain `.md` files in a folder you choose, and that you can change the folder later in Settings.

Under that are the places it found on your Mac. It only offers places that exist:

| Choice | The folder it uses |
|--------|--------------------|
| **iCloud Drive** | `Russ.MD` in your iCloud Drive |
| **OneDrive** | `Russ.MD` in each OneDrive account, one row per account |
| **Dropbox** | `Russ.MD` in your Dropbox |
| **Google Drive** | `Russ.MD` in My Drive, one row per account |
| **On this Mac** | `~/Documents/Russ.MD` |
| **Choose…** | Any folder, including an existing folder of markdown files |

Each row shows the full path under its name. Picking a place makes a folder called `Russ.MD` inside it. **Choose…** opens the macOS folder panel, and the folder you pick there is used as it is, so you can point the app at a folder of markdown files you already have.

You can change the folder later in **Settings → Notes folder**. Changing it never moves or copies notes: the ones in the old folder stay where they are. See [Themes and settings](themes-and-settings.md#notes-folder).

## Your first note

The app opens on today's note. It makes the note the first time it is needed, with the date as its heading. Start typing and it is saved for you. [Daily notes and capture](daily-notes-and-capture.md) says more about it.

To write a note of your own, press `⌘N`. [Writing notes](writing-notes.md) covers the rest.

## The window

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/today-dark.png">
    <img src="../images/today-light.png" alt="The main window with the sidebar on the left, the note list in the middle and the note on the right">
  </picture>
</p>

The window has three columns.

### The sidebar

The sidebar is on the left.

- **Today** shows today's note, with the daily notes in the list. The arrow at the end of the row opens a month calendar. See [Daily notes and capture](daily-notes-and-capture.md).
- **All notes** lists every note. It shows how many there are.
- **Inbox** lists the notes in the `Inbox` folder, and shows how many when there are any.
- **Folders** is the tree of folders in your notes folder, as they are on disk, apart from `assets`, where images are kept. Click a folder to list its notes. Folders that hold other folders have an arrow to open them.
- **Tags** starts closed. The app remembers whether you left Folders and Tags open. Tags lists the tags your notes use. It is under the folders, and it is there only when at least one note has a tag. Click a tag to list its notes. See [Tags](finding-and-linking.md#tags).

At the foot of the sidebar, **Trash** lists the notes and folders you have deleted, so you can put them back or delete them for good. See [The Trash](writing-notes.md#the-trash). The button at the top of the sidebar, beside the window buttons, opens the Settings window.

### The note list

Click **Folders** or **Tags** to open or close the section. Choosing a tag in a note opens Tags.

The note list is in the middle. It shows the notes in whatever the sidebar has selected, the most recently edited first. Each shows its title, the start of its text and a date. A note that a sync service has not downloaded yet has a cloud beside its date.

At the top is the name of what the list shows, such as **All notes** or a folder. Click it to choose the [order of the list](writing-notes.md#the-order-of-the-list). Beside it are a search button, which opens the command palette as `⌘K` does, and a button that makes a new note. [Finding and linking](finding-and-linking.md) says how search works.

Notes you pin move to the top, under a **PINNED** label, with the rest under **NOTES**. With nothing pinned the list has no labels.

### The note

The note is on the right, on a solid page.

- A daily note shows its date between arrows for the previous and next day. Click the date to open that month in the sidebar. Other notes show their path.
- Beside it is where the open note is, such as `Daily / 2026-12-20`, and the **Source**, **Inline** and **Read** switch. The path is hidden when space is tight. The button with three dots at the end opens the note's menu, with **Share…**, **Show Note Info** and the exports.
- Below is the note. Messages about the note, such as a conflict or a finished export, appear above it with a button where there is something to do.

### Showing and hiding columns

| To do this | Press |
|------------|-------|
| Hide or show the sidebar | `⌘\` |
| Leave the note alone in the window (focus mode), and come back | `⇧⌘\` |
| Make the window full screen, and come back | `⌃⌘F` |

**View** has an item for each column and for focus mode, named for what it would do next: **Hide Sidebar** or **Show Sidebar**, **Hide Note List** or **Show Note List**, **Enter Focus Mode** or **Exit Focus Mode**. Leaving focus mode brings back the columns that were showing when you went in.

Drag the right-hand edge of the sidebar or the note list to make it wider or narrower, and double-click the edge to put it back to its first width. The window's size and place, the widths and which columns are showing are remembered.

### A note in its own window

Double-click a note in the list to open it in a window of its own. **Open in New Window** in its right-click menu and **File → Open Note in New Window** do the same. You can have as many of these windows as you like.

The window has the note, its views, and the buttons to share it and for its menu. Links, tags, search and new notes open in the main window. A note is edited in one window at a time, so the main window shows **Show Window** in its place. Close the note's window with `⌘W` to have the note back there.

These windows are not opened again when you next start the app.

## The menus

| Menu | What is in it |
|------|---------------|
| **Russ.MD** | **About Russ.MD**, **Settings…**, **Services**, **Hide Russ.MD**, **Hide Others**, **Show All**, **Quit Russ.MD** |
| **File** | **New Note**, **New from Template**, **New Folder**, **Quick Capture**, **Open Note in New Window**, **Close Window**, **Share…**, **Export as Web Page…**, **Export as PDF…**, **Print…**, **Import from Bear…**, **Import Links…**, **Pin Note** or **Unpin Note**, **Rename Note**, **Duplicate Note**, **Add Tag…**, **Move to Trash**, **Empty Trash** |
| **Edit** | **Undo**, **Redo**, **Cut**, **Copy**, **Paste**, **Select All**, **Add Image from Address…**, **Find in Note…**, **Find and Replace…**, **Find Next**, **Find Previous**, **Search All Notes…** |
| **Format** | **Bold**, **Italic**, **Highlight**, **Strikethrough**, **Code**, **Link**, **Toggle Task** |
| **View** | **Switch Between Edit and Read**, **Edit as Source**, **Edit Inline**, **Read Note**, **Make Text Bigger**, **Make Text Smaller**, **Actual Size**, the sidebar, note list and focus mode items, **Sort Notes By**, and the calendar and full screen items |
| **Go** | **Go to Note or Command…**, **Follow Link**, **Today**, **Previous Day**, **Next Day** |
| **Window** | **Minimise**, **Zoom**, and **Russ.MD** to open the window again after it has been closed |
| **Help** | **Russ.MD Guide**, **Keyboard Shortcuts**, **Troubleshooting** and **Release Notes**, which open in your browser |

An item that needs something typed before it does anything ends in an ellipsis. An item that cannot be used where you are is dimmed. Every key is in [Keyboard shortcuts](keyboard-shortcuts.md).

The menus have not yet been looked at on screen. Their items were checked in tests.

## Closing the window

Closing the window with `⌘W` does not quit the app. It keeps running so that the capture shortcuts and the menu bar icon keep working. Bring the window back by clicking the Dock icon, pressing `⌃⌥T`, choosing **Window → Russ.MD**, or choosing **Open Russ.MD** from the menu bar icon's menu. Quit with `⌘Q`.
