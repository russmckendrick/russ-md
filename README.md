# Russ.MD

A native macOS app for writing and reading markdown notes kept as plain `.md` files in a folder you choose. It is written in Rust on [GPUI](https://gpui.rs/) with the [GPUI Kit](https://gpui-kit.com) component library.

The app is at an early stage. It asks where your notes should live, then shows the folder tree, the note list and the selected note, and keeps up with changes made to the folder by other programs. A note can be written in it: the markdown source is lightly styled, changes are saved by themselves, misspelt words are underlined, and notes and folders can be created, renamed, moved and sent to the Trash. `⌘E` switches to the read view, which shows the note rendered: tables, highlighted code, images, checkboxes that can be ticked, links, and Mermaid diagrams drawn in the theme's colours. Settings (`⌘,`) changes the theme, the accent, the notes folder and whether spelling is checked. The daily note, quick capture and search are not built yet. What it is going to do, and in what order, is in the [development plan](docs/development/plan.md). How it will look is in the [design document](docs/development/design.md).

## Building

You need macOS 15 or later, the Xcode Command Line Tools and Rust 1.100 or later. Full Xcode is not needed.

Do not run a development build against your real notes. Write a sample folder under `target/` and point the app at it, with its settings kept under `target/` as well:

```bash
scripts/sample-notes.sh
```

```bash
cargo run -p russmd-app -- --notes target/sample-notes --data-dir target/dev-data
```

The sample folder has a note for each thing worth looking at: "Read view tour" and "Diagrams" show everything the read view draws, and "Long note" is there for scrolling.

`--theme paper-light` or `--theme paper-dark` picks a theme for that run, `--glass 85` tries a different opacity for the window's glass for that run (the saved value, 70% unless it has been changed, is in Settings → Appearance), and `--settings` opens the Settings window at launch. None of these is written to the settings file. A development build keeps its settings apart from an installed copy's: without `--data-dir` they go in `~/Library/Application Support/Russ.MD Dev/`, and it refuses to use the installed app's folder. Without `--notes` the app shows the first-run folder choice, which offers the real iCloud Drive, OneDrive, Dropbox, Google Drive and Documents folders it finds, so leave that for a release build.

```bash
cargo test
```

```bash
cargo clippy --all-targets
```

## Layout

```
russ-md/
├── crates/
│   ├── core/    everything that is not UI; no GPUI dependency
│   ├── app/     the GPUI window (binary: russmd)
│   └── mcp/     the MCP server for AI assistants (binary: russmd-mcp, a placeholder for now)
├── scripts/     sample-notes.sh writes a sample notes folder under target/
├── spikes/      throwaway experiments from milestone 0, in their own Cargo workspace
└── docs/development/
```

Working rules for contributors and coding agents are in [AGENTS.md](AGENTS.md).

## Licence

MIT. See [LICENSE](LICENSE).
