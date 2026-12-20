# Russ.MD

A native macOS app for writing and reading markdown notes kept as plain `.md` files in a folder you choose. It is written in Rust on [GPUI](https://gpui.rs/) with the [GPUI Kit](https://gpui-kit.com) component library.

The app is at an early stage. It asks where your notes should live, then shows the folder tree, the note list and the selected note, and keeps up with changes made to the folder by other programs. A note can be written in it: the markdown source is lightly styled, changes are saved by themselves, misspelt words are underlined, and notes and folders can be created, renamed, moved and sent to the Trash. `⌘E` switches to the read view, which shows the note rendered: tables, highlighted code, images, checkboxes that can be ticked, links, and Mermaid diagrams drawn in the theme's colours. The app opens on today's note, `Daily/YYYY-MM-DD.md`, which it makes the first time it is needed, and the week strip across the top of the note moves between days. While the app is running, `⌃⌥Space` in any app opens a small capture panel: `⌘↩` adds what you typed to today's note under the time, `⌥⌘↩` saves it as a note in `Inbox`, and `Esc` closes the panel and keeps the text. `⌃⌥T` brings the window forward on today's note. The app also puts its icon in the menu bar: a click on it opens a quick entry box, with an optional title, that saves a new note to `Inbox` or adds to today's note, and a right click shows a short menu. The app keeps running when its window is closed, so the shortcuts and the icon go on working; `⌘Q` quits. Settings (`⌘,`) changes the theme, the accent, the notes folder, whether spelling is checked, the two shortcuts and whether the icon is shown; the font, size and line width of a note (`⌘+`, `⌘−` and `⌘0` change the size too); the name of the daily notes' folder; whether the app reopens the last note in place of today's; and whether it opens at login, which only the installed app can do, not a copy run from its disk image or from Downloads, and which has not yet been tried with one. There are fifteen themes: Paper Light and Paper Dark, and thirteen familiar ones from Dracula to Solarized. A theme that is not among them can be added as a small JSON file of nine colours; Settings → Appearance opens the folder it goes in, where a note sets out the format. Things can be found: `⌘K` opens a palette that jumps to a note by its title or runs a command, `⌘⇧F` searches the text of every note, and `⌘F` finds within the open note. Notes link to each other with `[[wiki links]]`: typing `[[` offers the notes there are, `⌥↩` or a `⌘` click follows a link, a link to a note that does not exist makes it, and renaming or moving a note rewrites the links that point at it. An image pasted into a note, dropped on it from Finder or added by its web address (Edit → Add Image from Address…) is saved into `assets/` in the notes folder and linked from the note, and the links to images and notes are kept right when a note is moved. File → Export as Web Page… and Export as PDF… write the open note as one self-contained HTML file or as a PDF, with its diagrams drawn, in Paper Light unless Settings says to use the current theme. AI assistants can be given the notes folder: Settings → AI access turns it on, off by default, sets whether an assistant may only read, may also add, or may edit, keeps chosen folders private, connects Claude Desktop and Claude Code after showing the change it will make to their configuration, and lists every change an assistant has made. The assistant talks to `russmd-mcp`, a second program beside the app that speaks the Model Context Protocol; it has been tested with scripted clients and has not yet been tried from a real Claude Desktop or Claude Code. The sidebar ends in a Calendar row, which opens a month calendar of the daily notes, and a Settings row. A folder is moved by dragging it on to another, and notes can be pinned to the top of the note list. The sidebar and the note list can be dragged wider or narrower and hidden: `⌘\` hides the sidebar and `⌘⇧\` leaves the note alone in the window, which opens next time as it was left. In the editor `⌘L` makes or ticks a task and `⌘B` and `⌘I` make bold and italic. Settings → Editor also offers an experimental inline style, in which the note is drawn as it reads, block by block, and the block being typed in shows its markdown: a link can be followed with a click and shows where it goes when the pointer rests on it, and a selection has a small formatting bar. It is slow to type in in a very long note, and has not yet been tried with a real input method or a writing tool. In both views drawn code has a title bar with its language, Copy and Edit, and a diagram or an image shows Save while the pointer is over it. A note that iCloud Drive or another sync client has not downloaded yet is marked with a cloud and fetched when it is opened; this has been tested with stand-in files and not yet against a real sync service. The menu bar has what a Mac app is expected to have, and every control is named for VoiceOver and other assistive software; the menus have not yet been looked at on screen, and VoiceOver has not yet been listened to. It follows the macOS settings Reduce Transparency, Increase Contrast and Reduce Motion. It can be assembled into `Russ.MD.app`, and a workflow on GitHub signs and notarises it when asked to, which it first did on 20 December 2026; no release has been made yet. What it is going to do, and in what order, is in the [development plan](docs/development/plan.md). How it will look is in the [design document](docs/development/design.md).

## Building

You need macOS 15 or later, the Xcode Command Line Tools and Rust 1.100 or later. Full Xcode is not needed.

Do not run a development build against your real notes. Write a sample folder under `target/` and point the app at it, with its settings kept under `target/` as well:

```bash
scripts/sample-notes.sh
```

```bash
cargo run -p russmd-app -- --notes target/sample-notes --data-dir target/dev-data
```

The sample folder has a note for each thing worth looking at: "Read view tour" and "Diagrams" show everything the read view draws, "Links tour" has every kind of wiki link, and "Long note" is there for scrolling. `scripts/many-notes.sh` writes 3,000 generated notes to `target/many-notes`, for seeing how search behaves on a large folder.

`--theme paper-dark`, `--theme dracula` or the id of any other theme picks a theme for that run, `--glass 85` tries a different opacity for the window's glass for that run (the saved value, 70% unless it has been changed, is in Settings → Appearance), `--increase-contrast` draws that run as it is drawn when macOS Increase Contrast is on, and `--settings` opens the Settings window at launch. None of these is written to the settings file.

A running copy registers the two shortcuts with macOS, for every app, until it quits. Two copies cannot both have them: the second says which it could not set, in a callout and in Settings → Shortcuts, and otherwise runs as usual. `--no-hotkeys` runs a copy without them. `--now 2026-12-19T23:59:40` starts that run's clock at the moment given, for trying what happens at midnight. A development build does not look at the real configuration of Claude Desktop or Claude Code, so Settings → AI access shows both as not found; `--clients-home <folder>` names a folder to stand in for your home folder when the Connect buttons are being tried. A development build keeps its settings apart from an installed copy's: without `--data-dir` they go in `~/Library/Application Support/Russ.MD Dev/`, and it refuses to use the installed app's folder. Without `--notes` the app shows the first-run folder choice, which offers the real iCloud Drive, OneDrive, Dropbox, Google Drive and Documents folders it finds, so leave that for a release build.

```bash
cargo test
```

```bash
cargo clippy --all-targets
```

## The app bundle

`scripts/bundle.sh` makes a release build and assembles `target/bundle/Russ.MD.app`, with the MCP server inside it, signed for this Mac only. `scripts/dmg.sh` packs it in a disk image, and `scripts/verify.sh` checks either. They need only the Command Line Tools and write only under `target/`.

```bash
scripts/bundle.sh
```

```bash
scripts/verify.sh
```

A release build behaves as the installed app does, with your real settings, so run it from a terminal with the options above and not from the Finder:

```bash
target/bundle/Russ.MD.app/Contents/MacOS/russmd --notes target/sample-notes --data-dir target/dev-data --clients-home target/dev-home --no-hotkeys
```

The format check, clippy and the tests are run on this Mac before each push, and not on GitHub. On GitHub a workflow started by hand builds the app, signs it with a Developer ID and has Apple notarise it; it first did so on 20 December 2026. Pushing a version tag such as `v0.1.0` runs the release workflow, which builds the same way, publishes a GitHub Release and updates the Homebrew cask. No release has been made yet. [docs/development/release.md](docs/development/release.md) has the detail, including the secrets that workflow needs.

## Layout

```
russ-md/
├── .github/     the workflows: a signed build started by hand, and a release started by a tag
├── assets/      the mark and the app icon artwork (brand/)
├── crates/
│   ├── core/    everything that is not UI; no GPUI dependency
│   ├── app/     the GPUI window (binary: russmd)
│   └── mcp/     the MCP server for AI assistants (binary: russmd-mcp)
├── packaging/   what goes into Russ.MD.app that is not a program: Info.plist and the icon
├── scripts/     sample-notes.sh writes a sample notes folder under target/; bundle.sh, dmg.sh and verify.sh make and check the app bundle
├── spikes/      throwaway experiments from milestone 0, in their own Cargo workspace
└── docs/development/
```

Working rules for contributors and coding agents are in [AGENTS.md](AGENTS.md).

## Licence

MIT. See [LICENSE](LICENSE).
