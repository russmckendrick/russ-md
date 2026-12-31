# AI assistants

Russ.MD can open your notes to AI assistants such as Claude Desktop and Claude Code. An assistant can then answer from your notes, and write what it learns back into them as ordinary notes. You decide how much it may do, and which folders it never sees.

AI access is off until you turn it on. Russ.MD does not call an AI model itself and needs no API key. It makes your notes available to the assistants you already use.

> [!NOTE]
> AI access has been tried with the installed app through the **Claude Desktop** and **Claude Code** connections. At **Read and add** an assistant in the Claude app read, searched and added to the notes, and was refused every path outside the notes folder. At **Full editing** one replaced text and ticked a todo. The **Read only** level has so far been tried only with scripted clients that speak to it as an assistant would. The Connect buttons show you every change before they make it.

## How it works

The app comes with a second program, `russmd-mcp`, that speaks the [Model Context Protocol](https://modelcontextprotocol.io/) to assistants. An assistant starts it when it needs your notes and talks to it. It works on your notes folder directly, so it works whether or not Russ.MD is open. When the app is open, anything an assistant writes appears at once, the way a change from a sync service does.

The program opens no network port and sends nothing anywhere itself. But anything an assistant reads from your notes is sent to that assistant's provider. Settings says so, and says that Russ.MD itself sends it nowhere else.

## Turning it on

1. Open **Settings → AI access**.
2. Turn on **Let AI assistants use your notes**. It says **Off until you turn it on. While it is off an assistant is offered nothing**.

Turning it on makes the instructions note, described below, if it is not there.

The other groups in the pane take effect at once. Nothing needs the app to be restarted or an assistant to be connected again, because the program reads your settings before every request. If the settings file is missing or cannot be read, access is off.

## What an assistant can do

**What an assistant can do** has three levels, and you pick one. Each includes the ones before it.

| Level | What the assistant can do |
|-------|---------------------------|
| **Read only** | Search, list and read notes |
| **Read and add** | Also create notes, add todos, save links and add to the end of existing notes. Nothing already written can be changed |
| **Full editing** | Also replace text, tick todos, move them on the board, and move or rename notes |

**Read and add** is the level you start at once access is on.

In plain terms, at **Read only** an assistant can search the text of your notes, read a note or part of one, list your notes and folders, with any descriptions you have given the folders, read a day's daily note, see which notes link to a note, list your todos, when they are due, how often they repeat and their column on [the board](daily-notes-and-capture.md#the-board), and list your tags. A search that starts a word with `#`, such as `#work`, finds only the notes with that tag, as the app's own search does. It can find and read the pages you have saved to [Links](saving-links.md) as well. At **Read and add** it can also add an entry or a todo to today's note, save a web page to Links, make a new note, and add text to the end of a note or of one heading's section. At **Full editing** it can also replace one passage of text with another, tick or untick a todo or put it in another column of the board, and move a note or give it a new title.

**No level lets an assistant delete a note.** Russ.MD also keeps what a note said before each change an assistant makes, so you can see what it changed and put it back. See [Earlier versions of a note](finding-and-linking.md#earlier-versions-of-a-note). An assistant cannot see or change these earlier versions.

An assistant is only offered the tools its level allows. Change the level and the offer changes with it.

### Signed entries

When an assistant adds an entry to today's note, the heading carries its name after the time:

```markdown
## 14:32 · Claude

Remember that the start moved to the 8th.
```

So it is always clear who wrote what. Known assistants are written as their makers write them, such as Claude, Claude Code, Cursor, Codex and VS Code. An assistant in the Claude app, such as its Code tab, connects through the Claude Desktop connection and is signed Claude. One that gives no name is signed Assistant.

## Private folders

**Private folders** lists every folder in your notes folder, each with a switch that keeps it from assistants. An assistant never lists, searches or reads a private folder, whatever it may do elsewhere.

- A folder inside a private one is shown as private with it, and says **Inside a private folder**. Change it at the folder above.
- A private folder that is no longer in your notes folder stays listed, and says **Not in the notes folder now**, so you can let it go.
- If you move or rename a private folder in the app, it stays private at its new place.

A tag that only notes in a private folder have is not listed for an assistant, and a search for it finds nothing.

Files and folders whose names start with a full stop, such as `.git`, are never listed, read or written by an assistant.

## The assistant's folder and the instructions note

**The assistant’s folder** is where an assistant puts a note when you have not told it where. Its **Folder name** is `AI` to begin with. A new name changes where assistants write from then on. It does not rename a folder that is already there, and it makes nothing.

Under **Instructions** is a note called `Instructions.md` in that folder. Its text is handed to every assistant when it connects. This is where you say, in your own words, how your notes are organised and how you want them used: what belongs in the daily note, what to remember, what to leave alone.

The app makes the note with starting text you can edit. The button beside it says **Create** when the note is not there and **Open** when it is. **Open** shows it in the main window. The app never replaces a note you have written, and no assistant can change this one, at any level, because it is your voice to every assistant that connects.

## Connecting an assistant

**Connect** has a row for each assistant the app can set up: **Claude Desktop** and **Claude Code**. Each row says where it stands:

| The row says | What it means |
|--------------|---------------|
| **Looking…** | The app is checking |
| **Not found on this Mac** | The assistant is not installed here |
| **Not connected** | It is installed, and Russ.MD is not set up in it. The button is **Connect** |
| **Connected** | It is set up. The button is **Disconnect** |
| **Set up to start another copy of the server**, then the command | Its entry starts a different copy of the program, as one left by an app that has since been moved would. The buttons are **Repair** and **Disconnect** |

Nothing happens when you press **Connect**, **Disconnect** or **Repair**. The pane first shows the change it would make, under the row, with two buttons: **Connect** or **Disconnect** to make it, and **Cancel** to put it away. Nothing is written or run until you press the second button.

- For **Claude Desktop**, the change is an entry called `russmd` merged into its configuration file, `~/Library/Application Support/Claude/claude_desktop_config.json`. The pane shows the entry and the file's path. The rest of the file is kept, and a copy of the file as it was is kept with Russ.MD's settings. Afterwards the row says to quit Claude Desktop and open it again.
- For **Claude Code**, the change is a `claude mcp add` command run for you at user scope, shown as the command that will be run. If the `claude` command cannot be found, the pane says so and shows the line to run yourself in a terminal. Afterwards the row says that Claude Code has it from its next session.
- **Disconnect** takes the entry out again, in the same way.

The app writes the full path of the `russmd-mcp` that sits beside it, so the app does not need to be running for an assistant to use your notes. If the program cannot be found beside the app, the pane says so and there is nothing to connect to.

For any other assistant, **Another assistant** has a **Copy** button that copies the configuration. Cursor, VS Code and most others take this in their own configuration.

## Changes made by assistants

**Changes made by assistants**, near the top of the pane, is a month with the number of changes made on each day. Click a day to list its changes under the calendar, newest first. The arrows go to other months, and **Today** comes back to this one. A long day shows its latest 12 and a button for the rest. The app keeps about the last 10,000 changes.

Each change has the time, the assistant's name, what it did and the note. What it did reads as **Added an entry to**, **Created**, **Added to**, **Changed text in**, **Ticked or unticked a todo in**, **Moved a todo on the board in** or **Moved**. Click the note's name to open it in the main window. A change made while the pane is open appears within a few seconds. Until there is one, the pane says **No assistant has changed anything yet**.

The changes made to one note are also in its [note info](finding-and-linking.md#note-info), under **History**.

## What keeps this safe

- The program reads and writes only inside your notes folder. It resolves every path, symbolic links included, and compares the result with your notes folder, and refuses anything outside it.
- The level is checked on every request, by the program itself. It does not rely on the assistant behaving.
- Writes are atomic and never change a note's front matter.
- The program treats the text of a note as text. It never acts on anything written in a note. An assistant reading the note might, so keep the level at **Read and add** unless you need more, and look at the list of changes now and then.
- These limits are for what an assistant does through the access you give it here. An assistant that can run commands on your Mac, as Claude Code can, could read the files in your notes folder itself, or use the [`russmd` command](from-a-terminal.md), which does what you could do yourself. What such an assistant may run is decided in its own settings.
