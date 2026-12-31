<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/website/banner-dark.svg">
    <img src="assets/brand/website/banner.svg" width="560" alt="Russ.MD">
  </picture>
</h1>

<p align="center">Markdown notes for the Mac, kept as plain files in a folder you choose.</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/today-dark.png">
    <img src="docs/images/today-light.png" alt="Russ.MD showing today's note: the sidebar, the list of notes, and the daily note with day controls, todos and a code block">
  </picture>
</p>

Russ.MD is a native macOS app for keeping notes through the day and reading them back. Each note is an ordinary markdown file in a folder you pick, so the same notes open in any other editor, can live in iCloud Drive or another sync service, and stay readable whatever happens to the app. It is written in Rust on [GPUI](https://gpui.rs/) with the [GPUI Kit](https://gpui-kit.com) component library.

The [user guide](docs/guide/README.md) explains how to use it, page by page, and [the documentation](docs/README.md) says where everything else is. The website, [russ.md](https://russ.md), has the download, [a short page about the app](https://russ.md/about) and [tools for working with markdown](https://russ.md/tools).

> [!NOTE]
> Russ.MD is new. See [Status](#status) for what has and has not been tried.

## Features

**Writing**

- Notes are saved as you type, as plain `.md` files. Nothing is kept in a database.
- Choose **Source** for Markdown with syntax colours and line numbers, **Inline** to edit formatted text, or **Read** to see the finished page. The views keep the same section in sight.
- `⌘B`, `⌘I` and `⌘L` make text bold, italic or a todo. Misspelt words are underlined by the macOS spelling checker, and your macOS text replacements work as you type.
- An image or any other file pasted into a note, or dropped on it from the Finder, is saved into the folder's `assets/`, filed by year and month, and linked from the note. A PDF is shown as a card with its first page.
- In the Inline view, flowcharts, sequence, state, class and entity relationship diagrams and mind maps are edited where they are drawn, and kept in the note as Mermaid text.
- Callouts and emoji are written as on GitHub: `> [!TIP]` and `:tada:`. A formula goes between dollar signs, in LaTeX's notation, and is drawn.
- Start a note from a template: four are ready-made, and you can change them and make your own in Settings. One can be the layout of each new daily note.
- In [Source](docs/guide/writing-notes.md#folding-headings), the arrows beside the line numbers fold headings, front matter and code blocks. [Compare the open and folded editor](docs/development/mockups/pro.html#source).
- **File → Import from Bear…** brings in a backup or an export from Bear.

**Reading**

- `⌘E` shows the note rendered: headings, tables, highlighted code with a Copy button, todo boxes you can tick, images, and [Mermaid](https://mermaid.js.org/) diagrams drawn in the theme's colours.
- A note can be exported as a single web page, a PDF or a Word document.

**Through the day**

- The app opens on today's note, `Daily/YYYY-MM-DD.md`, and makes it the first time it is needed. The arrows above the note move between days. The arrow beside Today in the sidebar opens a calendar of what you wrote, by the week or the month.
- `⌃⌥Space` in any app opens a small capture panel. What you type is added to today's note under the time, or saved as a new note in `Inbox`.
- An icon in the menu bar opens a quick entry box that does the same. The app keeps running when its window is closed, so both keep working.

- Todo gathers the open todos of every note. Give one a day, a time or a repeat, such as `due:friday at:15:30 every:week`, and macOS reminds you of it. Week gives each day room for its todos. Month shows a calendar with the full agenda below. A board has them in columns of your own, and dragging one writes `status:doing` in its line.
- A folder or a tag can be shown as a board too, with a column for each `status` in its notes' front matter.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/todo-dark.png">
    <img src="docs/images/todo-light.png" alt="The Todo page, with what is overdue, due today and coming up above the other todos">
  </picture>
</p>

**In a terminal**

- `russmd add` and `russmd todo` add to today's note, `russmd todos` and `russmd done` list and tick, and `russmd search` searches. They take piped text and can write JSON.
- `russmd save` keeps a web page in Links.
- `russmd` on its own opens the sidebar, the list and the note in the terminal, in Pro Dark or the theme you choose for it in Settings → Terminal. Follow links, tick and date todos, start a note from a template, and use the keyboard or the mouse.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/terminal-dark.png">
    <img src="docs/images/terminal-light.png" alt="The terminal version, with the sidebar, the daily notes and today's note side by side">
  </picture>
</p>

**Finding and linking**

- `⌘K` jumps to any note by its title or runs any command. `⇧⌘F` searches the text of every note, and `⌘F` finds within the open one.
- `⇧⌘F` looks in the PDFs and pictures your notes show too, scans and screenshots included. They are read on your Mac, and nothing is sent anywhere.
- A search can be kept in the sidebar under a name of its own.
- `![[A note]]` on a line of its own shows that note there.
- `[[Wiki links]]` connect notes. Typing `[[` offers the notes there are, and renaming or moving a note updates every link that points to it.
- Notes can be tagged as in Bear. A `#tag` in a note, a nested `#work/clients`, or a tag in its front matter lists the note under that tag in the sidebar. A tag is drawn as a chip that lists its notes when clicked, and a note's front matter is drawn as a row of its tags with its other fields under them. `#tag` in the search finds the notes with that tag.
- Links keeps web pages as cards with a picture and a description, in collections. Save one with `⌃⌥L` in any app, with a bookmark in your browser, or from a card in a note. Each is a markdown file, and links share tags with your notes.
- Explore is a map of the notes and the links between them, with an area of its own colour for each folder. Click a note to bring it and the notes it is linked to closer, or double-click it to open it.
- `⇧⌘I` shows a note's contents, figures, links and history.
- Russ.MD keeps what a note said before each change, on this Mac only. You can see which lines and words changed and who changed them, and put an earlier version back.
- Notes live in ordinary folders. Folders can be dragged into one another, and each can have an icon, a colour and a description. Notes can be pinned to the top of the list.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/explore-dark.png">
    <img src="docs/images/explore-light.png" alt="Explore showing the notes as a map, each folder an area of its own colour with contour lines round its notes">
  </picture>
</p>

**Looks**

- Pro Light and Pro Dark, made for the app, follow the system's appearance. Thirteen familiar themes, from Dracula to Solarized, are included, and a theme of your own is a small file of nine colours.
- Every theme can use its own accent or one of seven. While the app runs, the notebook in the Dock is the same colour.
- Hide the sidebar and note list independently in the toolbar. Source has its own font, size and appearance, line numbers, visible [fold arrows](docs/guide/writing-notes.md#folding-headings) and cursor position. `⌘\` hides the sidebar and `⇧⌘\` leaves the note alone in the window.
- It follows Reduce Transparency, Increase Contrast and Reduce Motion, and its controls are labelled for VoiceOver.

**AI assistants**

- AI assistants such as Claude Desktop and Claude Code can be given your notes through `russmd-mcp`, a [Model Context Protocol](https://modelcontextprotocol.io/) server that comes with the app.
- It is off until you turn it on in Settings → AI access. You choose whether an assistant may only read, may also add notes, or may edit them, and you can keep folders private.
- Settings lists every change an assistant has made.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/diagram-dark.png">
    <img src="docs/images/diagram-light.png" alt="The read view drawing a Mermaid flowchart in the theme's colours">
  </picture>
</p>

## Install

Russ.MD needs macOS 15 or later on a Mac with Apple silicon. It is installed with [Homebrew](https://brew.sh), from a cask in the author's tap:

```bash
brew install --cask russmckendrick/tap/russ-md
```

Homebrew downloads the disk image from the GitHub Release and puts `Russ.MD.app` in your Applications folder. The app is signed with a Developer ID and notarised by Apple, so it opens without a warning.

The app tells you when a new version is out. Homebrew updates it:

```bash
brew upgrade --cask russ-md
```

A copy installed from the disk image by hand updates itself from **Russ.MD → Check for Updates**.

To remove it:

```bash
brew uninstall --cask russ-md
```

Adding `--zap` to that also deletes the app's settings and caches from `~/Library`. Your notes folder is never touched.

On first launch the app asks where your notes should live. It offers the iCloud Drive, OneDrive, Dropbox, Google Drive and Documents folders it finds, or any folder you choose, and it can be changed later in Settings.

## Keyboard shortcuts

| Keys | What they do |
|------|--------------|
| `⌘N` | New note |
| `⇧⌘N` | New folder |
| `⌘T` | Today's note |
| `⌥⌘←` `⌥⌘→` | The day before, the day after |
| `⌘E` | Switch between writing and reading |
| `⌘B` `⌘I` | Bold, italic |
| `⌘L` | Make a todo, or tick it |
| `⌥↩` | Follow the link at the caret (or `⌘`-click it) |
| `⌘K` | Go to a note or run a command |
| `⇧⌘F` | Search every note |
| `⌘F` `⌘G` `⇧⌘G` | Find in the note, next, previous |
| `⌘+` `⌘−` `⌘0` | Larger text, smaller text, the usual size |
| `⌘\` | Show or hide the sidebar |
| `⇧⌘\` | Focus mode: the note alone |
| `⌘⌫` | Move the open note to the Trash, when the text does not have the focus (in the text it deletes to the start of the line) |
| `⌘,` | Settings |
| `⌃⌥Space` | Open the capture panel, from any app |
| `⌃⌥T` | Bring up today's note, from any app |
| `⌃⌥A` | Add a todo, from any app |
| `⌃⌥L` | Save a link, from any app |

In the capture panel, `⌘↩` adds the text to today's note, `⌥⌘↩` saves it as a note in `Inbox`, and `Esc` closes the panel and keeps the text for next time. The four shortcuts that work from any app can be changed in Settings → Shortcuts.

## How your notes are kept

- A note is a `.md` file. Its title is its first heading, and the file is named after it.
- Daily notes go in `Daily/`, captures in `Inbox/` and images in `assets/`. The daily folder's name can be changed.
- The app keeps nothing of its own in your notes folder: no index, no database, no settings. Its settings are in `~/Library/Application Support/Russ.MD/` and its caches in `~/Library/Caches/Russ.MD/`.
- Every save writes the new version to a hidden temporary file beside the note and then renames it over the original, so a crash cannot leave half a note. A temporary file left behind by a crash is moved to the Trash the next time the app starts. A file's line endings are kept.
- Tags are read from a note's text and its front matter each time the folder is read, and kept only in memory. A tag is added by typing it in the note. The front matter is changed only by what you do: adding, renaming or removing a tag, or moving a note on a board, and then only the tag or the status.
- Changes made by other programs show straight away. If a note changes on disk while it has unsaved edits in the app, both versions are kept.
- A note that iCloud Drive or another sync service has not downloaded yet is marked with a cloud and fetched when you open it.

## Status

Russ.MD works as described above, and the format check, clippy and the tests pass. Some parts have so far been tried only in tests or with stand-ins:

- The inline style with an input method or a writing tool such as LanguageTool. Typing in it is also slow in a very long note.
- VoiceOver on formulas, on the calendar of todos and when editing a diagram.
- The bookmark that saves a page to Links, in Chrome. It works in Safari.

The [development plan](docs/development/plan.md) has the whole picture: what is built, what has been checked, and what comes next.

## Building from source

You need macOS 15 or later, the Xcode Command Line Tools and Rust 1.100 or later. Full Xcode is not needed.

Do not run a development build against your real notes. Write a sample folder under `target/` and point the app at it:

```bash
scripts/sample-notes.sh
```

```bash
cargo run -p russmd-app -- --notes target/sample-notes --data-dir target/dev-data
```

The sample folder has a note for each thing worth looking at: "Read view tour" and "Diagrams" show everything the read view draws, "Links tour" has every kind of wiki link, and "Long note" is there for scrolling. `scripts/many-notes.sh` writes 3,000 notes to `target/many-notes` for trying search on a large folder.

These options apply to one run and are not saved:

| Option | What it does |
|--------|--------------|
| `--notes <folder>` | The notes folder |
| `--data-dir <folder>` | Where the run keeps its settings and its caches |
| `--theme <id>` | A theme, such as `pro-dark` or `dracula` |
| `--glass <percent>` | The opacity of the window's glass |
| `--increase-contrast` | Draw as when macOS Increase Contrast is on |
| `--settings` | Open the Settings window at launch |
| `--no-hotkeys` | Leave the two shortcuts that work from any app unregistered |
| `--now <time>` | Start the clock at a moment, such as `2026-12-19T23:59:40` |
| `--clients-home <folder>` | A folder to stand in for your home folder when trying AI access's Connect buttons |

A development build keeps its settings apart from an installed copy's, in `~/Library/Application Support/Russ.MD Dev/` when `--data-dir` is not given, and never reads the real Claude Desktop or Claude Code configuration. Without `--notes` it shows the first-run choice of folder, which offers your real folders, so leave that for a release build.

Run the checks on your Mac before pushing. Nothing runs them on GitHub.

```bash
cargo fmt --check
```

```bash
cargo clippy --all-targets
```

```bash
cargo test
```

### The command

```bash
cargo run -p russmd-cli -- --notes target/sample-notes --data-dir target/dev-data
```

opens the terminal version on the sample folder, and `todos`, `add` and the rest go after the `--`. A development build of it uses the development settings, as the app does.

### The app bundle

`scripts/bundle.sh` makes a release build and assembles `target/bundle/Russ.MD.app`, with the MCP server, the command and the Share menu's extension inside it and the licence notices of every crate it is built from, signed for this Mac only. `scripts/dmg.sh` packs it in a disk image and `scripts/verify.sh` checks either. They need only the Command Line Tools, whose Python writes the licence notices, and write only under `target/`.

```bash
scripts/bundle.sh
```

A release build behaves as the installed app does, with your real settings, so run it from a terminal with the options above rather than from the Finder:

```bash
target/bundle/Russ.MD.app/Contents/MacOS/russmd --notes target/sample-notes --data-dir target/dev-data --clients-home target/dev-home --no-hotkeys
```

Signed and notarised builds are made on GitHub: one workflow is started by hand, and pushing a version tag such as `v0.0.1` runs the release workflow, which publishes a GitHub Release and updates the Homebrew cask. [docs/development/release.md](docs/development/release.md) has the detail.

### Repository layout

```
russ-md/
├── .github/     the workflows: a signed build started by hand, and a release started by a tag
├── assets/      the mark and the app icon artwork (brand/)
├── crates/
│   ├── core/    everything that is not UI; no GPUI dependency
│   ├── app/     the GPUI window (binary: russmd)
│   ├── mcp/     the MCP server for AI assistants (binary: russmd-mcp)
│   ├── cli/     the russmd command and the terminal version (binary: russmd-cli)
│   ├── share/   Russ.MD in the Share menu of other apps (binary: russmd-share)
│   └── web/     the diagram editor of the tools on russ.md, as WebAssembly
├── docs/
│   ├── guide/         the user guide
│   ├── development/   the plan, the design, the release guide and the mockups
│   └── images/        the screenshots in this README
├── packaging/   what goes into Russ.MD.app that is not a program: Info.plist, the icon, a licence text
├── scripts/     sample folders under target/, and making and checking the app bundle
└── spikes/      throwaway experiments from the first milestone, in their own Cargo workspace
```

## Documentation

- [Documentation](docs/README.md): where to find each document, for using the app and for working on it.
- [User guide](docs/guide/README.md): how to use the app, page by page, from installing it to every keyboard shortcut.
- [Development plan](docs/development/plan.md): what the app does, the decisions behind it, and the milestones.
- [Design document](docs/development/design.md) and [the Pro window preview](docs/development/mockups/pro.html): how it looks and why.
- [Release guide](docs/development/release.md): how the app is bundled, signed, notarised and released.
- [AGENTS.md](AGENTS.md): working rules for contributors and coding agents.

## Licence

MIT. See [LICENSE](LICENSE).

The app is built from open-source Rust crates, each under its own licence: MIT, Apache-2.0 and others like them, and, for four crates used unmodified, the Mozilla Public License 2.0. Their notices are in the app, in `Russ.MD.app/Contents/Resources/THIRD-PARTY-NOTICES.txt`, which `scripts/notices.py` writes from `Cargo.lock` when the app is bundled. The thirteen familiar themes are other people's work, and the notices say whose.
