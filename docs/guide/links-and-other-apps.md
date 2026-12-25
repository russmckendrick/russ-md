# Links and other apps

Russ.MD can be reached from Finder, the Dock, Spotlight, Shortcuts and any app that opens links.

## Opening a markdown file

In Finder, right-click a markdown file and choose **Open With → Russ.MD**. A file whose name ends in `.md` or `.markdown` can also be dropped on the note in the window.

- A file in your notes folder is shown.
- For a file anywhere else, the app asks whether to add a copy to your Inbox. The file itself is not changed. Russ.MD only edits notes in your notes folder.

Russ.MD does not make itself the app that opens markdown files. To choose that, select a markdown file in Finder, press `⌘I`, pick Russ.MD under **Open with** and click **Change All…**.

## Spotlight

Your notes are ordinary files, so Spotlight finds them by what is in them, if it indexes the place they are kept.

## The Dock

Right-click the icon in the Dock for **New Note**, **Today’s Note**, **Quick Capture**, **Add a Todo…** and **Save a Link…**. They work with the window closed.

## Links to the app

An address that starts with `russmd://` opens something in the app. Right-click a note and choose **Copy Link** to get the one for that note. Paste it into a calendar entry, a task or another note.

| Address | What it does |
|---------|--------------|
| `russmd://today` | Shows today's note |
| `russmd://todo` | Shows the Todo page |
| `russmd://open?note=Work/Project%20kickoff` | Shows a note, by its path or its name |
| `russmd://search?text=budget` | Searches all notes |
| `russmd://capture?text=Call%20Sam` | Opens the capture panel with the text in it |
| `russmd://add-todo?text=Call%20Sam` | Opens the box that adds a todo, with the text in it |
| `russmd://save-link?url=https%3A%2F%2Fexample.com&title=Example&note=Read%20this` | Opens the box that [saves a link](saving-links.md). `title` and `note` can be left out |

Spaces and other marks in the text are written as in a web address: a space is `%20` and a new line is `%0A`.

A web page can hold one of these links too, so none of them saves or changes anything by itself. What `capture`, `add-todo` and `save-link` bring waits in the box until you press the key that saves it. Text you had already typed there is kept, with the new text after it.

A link to a note stops working if the note is renamed or moved.

## Shortcuts

In the Shortcuts app, add the **Open URLs** action with one of the addresses above. For text that comes from earlier in the shortcut, put it through **URL Encode** first. Russ.MD has no actions of its own in Shortcuts.
