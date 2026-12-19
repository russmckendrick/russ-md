# Russ.MD — development plan

Status: draft for review, 19 December 2026. No code has been written yet.

Russ.MD is a native macOS app for writing and reading markdown notes kept as plain files in a folder you choose. The model is Bear, cut down: open it, type, and the note is saved. It is built in Rust on [GPUI](https://gpui.rs/), the GPU-accelerated UI framework behind Zed.

## 1. What we are building

### Goals

- **Fast capture.** From any app, a hotkey gets text into today's note in a couple of seconds, without opening the main window.
- **Plain files.** Every note is a `.md` file in a normal folder. Nothing is stored in a database, and nothing hidden is written into the notes folder. Other tools (Obsidian, VS Code, `grep`, git) can work on the same folder.
- **Good to look at.** A quiet, modern window: translucent sidebar, an integrated title bar, careful typography, light and dark themes that follow the system.
- **Read as well as write.** One keystroke flips the current note between markdown source and a fully rendered view.

### Not in the first version

- Sync of our own. The folder can live in iCloud Drive, OneDrive or anything else that syncs files; the app only has to behave well when files change underneath it.
- Tags. Organisation is by real folders. Tags can be added later without changing the file format.
- More than one notes folder open at a time. The folder can be switched in Settings.
- iOS, Windows or Linux builds. GPUI runs on Windows and Linux, so the core is kept portable, but only macOS is targeted.
- Collaboration, publishing, plugins, AI features.

## 2. Decisions so far

| # | Question | Decision |
|---|----------|----------|
| 1 | Editor model | Edit/read toggle by default. Bear-style inline styling is offered as an option, delivered last (section 5.2). |
| 2 | Daily flow | One note per day that opens on launch and takes timestamped entries, plus ordinary standalone notes. |
| 3 | Organisation | Real subfolders, mirrored in the sidebar. |
| 4 | Quick capture | A global hotkey, and a small floating capture panel. No menu bar icon. |
| 5 | Storage | A folder the user picks, with detected defaults offered for iCloud Drive, OneDrive and similar. |
| 6 | File naming | The first heading becomes the filename; the file is renamed when the heading changes. |
| 7 | Extras | All of them: full-text search, pasted images, clickable task checkboxes, `[[wiki links]]`, code block highlighting, PDF and HTML export. |
| 8 | Distribution | Shared with other people: signed, notarised and downloadable (section 10). |
| 9 | Name | Russ.MD (the `russ.md` domain is owned). Bundle identifier `md.russ.RussMD`. |
| 10 | Hotkeys | Nothing on this Mac needs avoiding. Defaults: `⌃⌥Space` for the capture panel, `⌃⌥T` for today's note. Both configurable. |
| 11 | Capture entry format | A `## 14:32` heading per entry. |
| 12 | Standalone captures | A fixed `Inbox/` folder. |
| 13 | Licence | Open source under MIT. It is the simplest permissive licence, it is compatible with everything in the stack, and it matches the closest reference app. |
| 14 | Colour themes | Selectable, with the common IDE and terminal themes included (section 4.1). |
| 15 | Design direction | Paper Glass: Paper's three-column layout and serif titles, with a week strip above the note and a frosted-glass window in which only the note is a solid sheet (section 4.2). |
| 16 | Accent colour | A setting, not a fixed choice. All seven accents from mockup D are offered: ink blue (the default), petrol, forest, ochre, plum, graphite and red. |

## 3. How it behaves

### 3.1 Main window

```
┌──────────────┬────────────────────┬──────────────────────────────────────┐
│ ● ● ●        │  Search        ⌘K  │ ╭──────────────────────────────────╮ │
│              │ ╭────────────────╮ │ │ ‹ M  T  W  T  F  S  S ›  Edit│Read│ │
│  Today       │ │ Saturday 19 De…│ │ │  14 15 16 17 18 ⓳ 20             │ │
│  All notes   │ │ 14:32 Call wit…│ │ ├──────────────────────────────────┤ │
│  Inbox       │ ╰────────────────╯ │ │                                  │ │
│              │ Project kickoff    │ │  Saturday 19 December 2026       │ │
│ FOLDERS      │ Agreed the scope…  │ │                                  │ │
│ ▸ Daily      │ ────────────────── │ │  09:15 ───────────────────────── │ │
│ ▾ Work       │ Reading list       │ │  Sketched the capture panel…     │ │
│     Clients  │ Three books to…    │ │                                  │ │
│     Projects │ ────────────────── │ │  - [x] Global hotkey             │ │
│ ▸ Personal   │ Friday 18 Decem…   │ │  - [ ] Remember unsent text      │ │
│              │                    │ ╰──────────────────────────────────╯ │
└──────────────┴────────────────────┴──────────────────────────────────────┘
   sidebar          note list             the note, on a solid sheet
        (both on the frosted window)
```

- **Window.** The whole window is frosted glass, using the macOS blurred window background. The sidebar and note list sit directly on it. The traffic lights are inset over the sidebar and there is no separate title bar.
- **Sidebar.** Three fixed entries (Today, All notes, Inbox), then the folder tree as it is on disk. Folders can be created, renamed, moved and deleted here, and notes dragged between them.
- **Note list.** Notes in the selected folder, newest edit first: title, a two-line snippet, a relative date. The selected note is picked out with a soft translucent tint, deliberately quieter than the sheet so that the note stays the only solid surface. A pinned group sits at the top.
- **Sheet.** The note sits on a solid, rounded sheet inset from the window edge, in a column with a comfortable maximum width.
- **Week strip.** The top of the sheet shows the current week. Today is filled with the accent colour, and days that have a daily note carry a dot. Clicking a day opens that day's note; the arrows move a week at a time. The strip stays in place when a standalone note is open.
- Sidebar and note list each collapse. With both hidden the window is just the sheet (focus mode).

### 3.2 Daily note

- Path: `Daily/YYYY-MM-DD.md`, for example `Daily/2026-12-19.md`. The folder name is a setting.
- Created the first time it is needed that day, with a heading such as `# Saturday 19 December 2026`.
- The app opens on today's note at launch (setting: reopen the last note instead).
- Daily notes are exempt from the title-to-filename rule, so the files always sort by date.
- "Today" in the sidebar always points at the current date, including after midnight while the app is open.
- `⌘⌥←` and `⌘⌥→` step to the previous and next day's note.

### 3.3 Quick capture

- A system-wide hotkey opens a small floating panel in the upper middle of the screen, over whatever app is in front. It has a text area and nothing else.
- `⌘↩` appends the text to today's note and closes the panel. `⌥⌘↩` saves it as a new standalone note in `Inbox/` instead. `Esc` closes; unsent text is kept and shown next time.
- An appended entry looks like this:

  ```markdown
  ## 14:32

  Call with Sam: budget approved, start on the 6th.
  ```

- A second hotkey brings the main window forward on today's note with the cursor at the end.
- The app keeps running when its last window is closed, so the hotkeys keep working. Quitting is explicit (`⌘Q`). A "launch at login" setting makes capture available from start-up.
- Both hotkeys are configurable. The defaults are `⌃⌥Space` for the panel and `⌃⌥T` for today's note, which stay clear of Spotlight and of Quiet.md's `⌥Space`.

### 3.4 Notes folder

- First launch asks where notes should live, offering only locations that exist on this Mac:

  | Option | Path |
  |--------|------|
  | iCloud Drive | `~/Library/Mobile Documents/com~apple~CloudDocs/Russ.MD` |
  | OneDrive (one row per account) | `~/Library/CloudStorage/OneDrive-*/Russ.MD` |
  | Dropbox | `~/Library/CloudStorage/Dropbox*/Russ.MD` or `~/Dropbox/Russ.MD` |
  | Google Drive | `~/Library/CloudStorage/GoogleDrive-*/My Drive/Russ.MD` |
  | On this Mac | `~/Documents/Russ.MD` |
  | Choose… | Any folder, including an existing folder of markdown files |

  On this Mac today, iCloud Drive is present and nothing is mounted under `~/Library/CloudStorage`, so the list would be iCloud Drive, On this Mac and Choose.
- The folder can be changed later in Settings. Changing it never moves or copies notes.
- The app's own state (settings, window layout, search cache) lives in `~/Library/Application Support/Russ.MD/` and `~/Library/Caches/Russ.MD/`, never in the notes folder, so nothing of ours is synced or can conflict.

Layout inside the folder:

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
└── assets/
    └── 2026-12-19-143212.png
```

### 3.5 Files and naming

- **Title.** The first `# ` heading in the note. With no heading, the first non-empty line. YAML front matter at the top of a file is skipped when looking for the title and is never modified.
- **Filename.** The title with characters that are unsafe in filenames (`/`, `:`, `\`, control characters, a leading `.`) removed, trimmed, and cut to a sensible length. A new note with no title yet is `Untitled.md`. A clash with an existing file adds ` 2`, ` 3`, and so on.
- **Renaming.** The file is renamed when the title has settled, not on every keystroke: when the cursor leaves the title line, when the note loses focus, or after a short pause. Wiki links pointing at the old name are updated in the same step.
- **Renames made outside the app** are respected. The filename only follows the heading when the heading is edited in the app.
- **Saving.** There is no save command. Changes are written after a short pause in typing and whenever the note loses focus. Each write goes to a temporary file that is then renamed over the original, so a crash or a sync client can never see a half-written note.
- **Deleting** moves the file to the macOS Trash.
- **Format.** UTF-8. Existing line endings are preserved. `.md` and `.markdown` files are listed; other files and hidden files are ignored.

### 3.6 When files change underneath the app

Sync clients and other editors will modify the folder while the app is open.

- The folder is watched. New, changed, moved and deleted files show up in the sidebar and list without a refresh.
- If the open note changes on disk and has no unsaved edits, it reloads in place, keeping the cursor where possible.
- If it changes on disk while there are unsaved edits, neither side is thrown away: the app's version is saved alongside as `Title (conflict 2026-12-19 14.32).md` and a banner offers to compare.
- Files a sync client has not downloaded yet are shown as in the cloud; opening one fetches it. All file reading happens off the main thread so a slow download cannot freeze the window.

### 3.7 Markdown

- CommonMark with the GitHub extensions: tables, task lists, strikethrough, autolinks, footnotes.
- **Read view** renders headings, lists, block quotes, tables, links, images and fenced code blocks with syntax highlighting. Links open in the browser.
- **Task checkboxes** are clickable in the read view. A click rewrites `[ ]` to `[x]` in the source. In the editor, `⌘L` toggles the task on the current line.
- **Wiki links.** `[[Note title]]` and `[[Note title|shown text]]`. Typing `[[` offers matching notes. The target is found by filename anywhere in the folder, which matches how Obsidian resolves them. Following a link to a note that does not exist creates it.
- **Images.** Pasting or dropping an image saves it into `assets/` and inserts a standard `![](../assets/…png)` link, so other markdown tools show it too. Moving a note to another folder fixes its image links.
- **Export.** HTML as a single self-contained file with the app's styling. PDF with the same appearance.

### 3.8 Search

- `⌘K` opens a palette: type to jump to a note by title (fuzzy), or run a command.
- `⌘⇧F` searches the text of every note and shows matching lines with the hit highlighted.
- `⌘F` finds within the current note.

### 3.9 Keyboard

| Shortcut | Action |
|----------|--------|
| `⌘N` | New note in the current folder |
| `⌘T` | Today's note |
| `⌘E` | Toggle edit / read |
| `⌘K` | Jump to note or command |
| `⌘⇧F` | Search all notes |
| `⌘F` | Find in note |
| `⌘L` | Toggle task on current line |
| `⌘B` / `⌘I` | Bold / italic |
| `⌘⌥←` / `⌘⌥→` | Previous / next day |
| `⌘\` | Show or hide sidebar |
| `⌘⇧\` | Focus mode |
| `⌘,` | Settings |
| Global, configurable | Open capture panel |
| Global, configurable | Bring up today's note |

## 4. Look and feel

"Modern and slick" is a requirement, so it gets its own acceptance list:

- Selectable colour themes (section 4.1).
- A frosted window with one solid surface, the note. Glass is for navigation; paper is for content.
- Restrained accent. Selection, hover and the active row are a neutral tint of the text colour. The accent appears only on the caret, links, ticked checkboxes, today in the week strip and the selected sidebar icon. Dates, counts and other icons are neutral.
- Serif titles and headings (New York, the system serif) over a sans-serif body.
- A proportional font for prose (the system font by default) and a monospaced font for code. Font, size and line width are settings.
- Generous line height and paragraph spacing; a reading column capped at about 720 points.
- Short, subtle animations only where they explain a change: panels collapsing, the capture panel appearing. Nothing decorative.
- No toolbar of formatting buttons. Formatting is by typing markdown or by shortcut.
- Native conventions: standard menus, standard shortcuts, full-screen and split-view behaviour, a proper app icon.

Performance targets, on this Mac, with 5,000 notes in the folder:

- Launch to a typeable note in about half a second. Indexing continues in the background.
- Capture panel visible within 100 ms of the hotkey.
- No dropped frames while typing or scrolling in a 10,000-line note.

### 4.1 Colour themes

- The app ships its own light and dark theme, designed for the chosen direction, plus the themes people already use in their editor and terminal: Dracula, Nord, Tokyo Night, One Dark, Catppuccin (Mocha and Latte), Gruvbox (dark and light), Solarized (dark and light), Monokai, and GitHub (dark and light).
- Settings has a theme picker with a live preview. "Follow the system" pairs one light theme with one dark theme and switches between them with macOS.
- Settings also has an accent picker for the Paper themes, shown as a row of swatches: ink blue (default), petrol, forest, ochre, plum, graphite (no colour) and red. Each accent has a light and a dark value so it keeps its contrast in both. The IDE themes use their own accent.
- A theme is a small file: background, panel, text, muted text and accent colours, plus the syntax colours for code blocks and markdown marks. Every other colour in the interface (hairlines, selection, hover, the capture panel) is derived from those, so a theme cannot leave part of the window unstyled. The mockups work this way already, with nine colours per theme.
- Themes are JSON files. Dropping one into the app's themes folder adds it to the picker, so a favourite theme that is not bundled can be ported in a few minutes.
- The theme applies to the whole window, the capture panel and exported HTML and PDF.
- GPUI Kit has a JSON theme system that watches a folder, and bundles more than twenty themes. Milestone 0 checks which of the list above it already includes and whether its format can be used as it is.

### 4.2 Design directions

Clickable mockups are in [`mockups/`](mockups/index.html). Each shows the same notes at the same window size, with a working edit/read toggle, checkboxes, capture panel and theme picker.

**The chosen direction is [D · Paper Glass](mockups/d-paper-glass.html)**, a mix of the first three. It is the reference for how the app should look, and section 3.1 describes it.

| Direction | Layout | Character |
|-----------|--------|-----------|
| [D · Paper Glass](mockups/d-paper-glass.html) (chosen) | A's three columns on a frosted window; the note on a solid sheet under C's week strip | Paper's warmth and serif titles with a much quieter accent. |
| [A · Paper](mockups/a-paper.html) | Three columns: folders, a note list with snippets, the note | Warm and familiar, closest to Bear. Serif titles, a cream page, a red accent. |
| [B · Graphite](mockups/b-graphite.html) | Two panes: a file tree with notes inside their folders, and the note; command bar on top, status bar below | A precise, keyboard-first tool. Monospaced source, dark by default. |
| [C · Daylight](mockups/c-daylight.html) | A frosted-glass side column (folders as chips, notes as cards) and the note as a floating sheet under a week strip | Built around the daily note. Rounded, airy, the most custom. |

The Paper theme was reworked for D. The original used its red accent for selection, dates, icons and headings, which made it the loudest thing in the window. D keeps the accent to a few small marks. The seven accents in the mockup (ink blue, petrol, forest, ochre, plum, graphite and the original red) all ship as choices in Settings, with ink blue as the default.

To view them with working links and previews, start the `mockups` preview server defined in `.claude/launch.json`, or run `python3 -m http.server 4173 --bind 127.0.0.1 --directory docs/development/mockups` and open <http://localhost:4173>. Each file also opens on its own in a browser.

## 5. Technical approach

### 5.1 Stack

Versions were checked on crates.io on 19 December 2026. Section 11 lists the sources.

| Area | Choice | Notes |
|------|--------|-------|
| Language | Rust, latest stable (1.100 is installed) | GPUI tracks the latest stable compiler and promises no minimum version. |
| UI framework | `gpui` 0.3.0 with `gpui_platform` 0.3.0 | Apache-2.0, from crates.io. GPUI now has its own repository (`zed-industries/gpui`), separate from Zed. Still pre-1.0, so minor versions can break. |
| Components | `gpui-kit` 1.0.0 (Longbridge; formerly `gpui-component`) | Apache-2.0. Pins `gpui =0.3.0` and re-exports it, so one dependency brings the matched set. Reached 1.0 on 14 December 2026, so it is new. Used wherever it meets the bar; replaced piece by piece where it does not. |
| Window shell | GPUI Kit `Sidebar`, `Tree`, `VirtualList`, `Resizable`, `TitleBar`, `Settings`, `Menu` | `TitleBar` keeps the native traffic lights. |
| Theme | GPUI Kit `Theme` and `ThemeRegistry` | JSON themes loaded from a watched folder, with `Theme::sync_system_appearance` to follow light and dark. We ship our own pair plus the common IDE themes (section 4.1). |
| Source editor | GPUI Kit `Editor`, with `Textarea` as the fallback | See section 5.2. |
| Read view | GPUI Kit `TextView::markdown` | Documented: headings, lists, block quotes, links, images, GitHub tables, task lists with a toggle callback, highlighted code blocks, front matter, a plugin API. Local images need an image cache wrapper. Strikethrough and footnotes are not documented and are checked in milestone 0. |
| Markdown parsing in `core` | `pulldown-cmark` | For titles, link rewriting, the search index and HTML export. Gives byte offsets for every element. |
| Code highlighting | Tree-sitter, through GPUI Kit's opt-in `tree-sitter` feature | Languages are enabled one by one. |
| File watching | `notify` (FSEvents on macOS) | GPUI Kit already depends on it. |
| Global hotkeys | `global-hotkey` 0.11.0 | MIT or Apache-2.0. GPUI has no hotkey or status item support of its own. No public example pairs this crate with GPUI 0.3, so it is a milestone 0 spike. |
| Jump-to palette | GPUI Kit `Command` for the panel, `nucleo` for ranking | `Command` matches by substring only, so fuzzy ranking is ours. |
| Full-text search | In-memory, over a cache of note text | Notes are small; a scan of a few thousand should take milliseconds. Quiet.md (section 5.5) searches this way. `tantivy` 0.27 is the upgrade if it stops being enough. |
| PDF export | Render the exported HTML in an off-screen `WKWebView` and ask it for a PDF | Uses what macOS already ships. |
| Packaging | A hand-built `.app` bundle and `Info.plist`, following GPUI Kit's packaging guide | Signing and notarising use the standard `codesign`, `notarytool` and `stapler` steps if needed (section 10). |

Zed's own `editor` and `markdown` crates are deliberately not used: both are GPL-3.0-or-later, unpublished, and depend on Zed's internals. Everything in the table is permissively licensed, which keeps the licensing of Russ.MD itself an open choice.

### 5.2 The editor, and the inline option

The editor is where most of the risk sits. GPUI has no built-in text editing widget, and GPUI Kit offers two that each cover half of what prose needs:

- `Editor` is a source-code editor: Tree-sitter highlighting (including markdown), find and replace, completion hooks (useful for `[[`), and it is described as stable at 200,000 lines. Soft wrapping of long lines is not documented.
- `Textarea` is a plain multi-line field: it soft-wraps, but has no highlighting or styled ranges.

So the plan is staged:

1. **Styled source** (milestone 2). `Editor` with markdown highlighting: headings coloured and bold, emphasis shown in weight, syntax characters dimmed, code in monospace. All text is one size. This is the default "edit" half of the toggle. It depends on `Editor` wrapping prose acceptably, which milestone 0 tests. If it does not, the first version edits in `Textarea` (wrapped, unstyled) and styling arrives with stage 3.
2. **Read view** (milestone 3). `TextView`, fully rendered, not editable apart from checkboxes.
3. **Inline** (milestone 8, behind a setting marked experimental). Bear-style: headings at their real size, syntax characters hidden except on the line being edited, images and checkboxes drawn in place. `Editor` cannot do this (its decorations are paint-only, with no inline widgets), so it means our own block editor on GPUI's text layout. Both open-source GPUI apps that format markdown as you type, Quiet.md and Velotype, built their own editor; Velotype's author reports hand-building input method support and about 37,000 lines of code. It is scheduled last so that it cannot hold up a usable app, and milestone 0 includes a short spike to size it.

The setting is "Editor style: Source / Inline (experimental)". The toggle to the read view works with either.

### 5.3 Structure

A Cargo workspace with two crates, so that everything that is not UI can be tested without a window:

```
russ-md/
├── Cargo.toml
├── crates/
│   ├── core/              no GPUI dependency
│   │   ├── vault          folder scanning, watching, atomic writes, cloud folder detection
│   │   ├── note           titles, filenames, rename rules
│   │   ├── daily          today's note, appending entries
│   │   ├── markdown       parsing, wiki links, task toggling, link rewriting
│   │   ├── index          titles, text cache, link graph, search
│   │   ├── export         HTML, PDF
│   │   └── settings       load, save, defaults
│   └── app/               GPUI
│       ├── main           start-up, menus, actions, key bindings
│       ├── workspace      the three-column window
│       ├── sidebar        folder tree
│       ├── note_list
│       ├── editor         source view (later: inline view)
│       ├── reader         rendered view
│       ├── capture        floating panel, global hotkeys
│       ├── palette        jump-to and full-text search
│       ├── settings_ui
│       └── theme
├── assets/                icon, fonts, bundled themes
└── docs/development/
```

- The vault, the index and settings are shared app-wide state. Views observe them and re-render when they change.
- All disk access and indexing run on GPUI's background executor; results are applied on the main thread.
- Everything a user can do is an action with a name, so the menu bar, key bindings and the command palette all drive the same code.

### 5.4 Testing

- `core` has unit tests against temporary folders: filename sanitising and clashes, heading-to-filename renames, wiki link resolution and rewriting, daily entry appends, conflict detection, the checkbox toggle, front matter being left untouched.
- Views are tested with GPUI's test context where it is practical (opening a note, toggling modes, the capture flow).
- Every milestone ends with the app being launched and exercised by hand against a sample folder, with screenshots for the look-and-feel checks.

### 5.5 Existing apps to learn from

Three open-source apps are built on GPUI and overlap with this one. They are references for how problems were solved, and their licences allow reading and borrowing with attribution.

| App | Licence | Relevance |
|-----|---------|-----------|
| [Quiet.md](https://github.com/s1dashu/quiet-md) | MIT | The closest match: local-first notes as `.md` files in real folders, markdown that formats as you type, and a global quick-note shortcut on macOS. Uses GPUI 0.3.0 directly with its own editor, and ships as a signed, notarised disk image. Worth installing before milestone 0, both as a benchmark for feel and to see where Russ.MD should differ (daily note, capture panel, read view, wiki links, export). |
| [Velotype](https://github.com/manyougz/velotype) | Apache-2.0 | A WYSIWYG markdown editor built as an editable block tree with a raw-source fallback. The reference for the inline option. |
| [MarkForge](https://github.com/rescenedev/markforge) | MIT | GPUI plus GPUI Component, with a split editor and preview, live reload and a Finder-style sidebar. The reference for the stock-component route this plan starts on. |

## 6. Milestones

Each milestone leaves something that runs. Sizes are relative (S, M, L), not dates.

| # | Milestone | Size | Done when |
|---|-----------|------|-----------|
| 0 | **Foundations and spikes** | S | A blank GPUI Kit window builds and runs; dependency versions pinned in `Cargo.lock`. Four throwaway spikes answer: is `Editor` good enough for prose (soft wrap, typing feel, input methods, undo, long notes)? Does `global-hotkey` work alongside GPUI's event loop, and does a floating panel behave over other apps, including full-screen ones? Does `TextView` cover strikethrough, footnotes and local images? What would the inline editor take? |
| 1 | **Folder and shell** | M | First-run folder choice with detected defaults; the main window in the chosen design direction, drawn entirely from theme colours, with the app's own light and dark themes; folder tree and note list populated from disk and kept current by the watcher; selecting a note shows its text read-only. |
| 2 | **Writing** | L | Editing with styled source; autosave with atomic writes; new, delete (to Trash), move; folder create, rename, delete; title-to-filename renaming; reload and conflict handling for outside changes. |
| 3 | **Reading** | M | `⌘E` toggle; full rendering including tables and highlighted code; clickable checkboxes; images displayed; links open. |
| 4 | **Daily note and capture** | M | Today's note on launch; day navigation; global hotkeys; the capture panel appending to today or saving to Inbox; the app staying alive with no window. |
| 5 | **Search and links** | M | `⌘K` palette; full-text search; find in note; wiki links with completion, follow, create-on-follow, and rewriting on rename. |
| 6 | **Images and export** | M | Paste and drop images into `assets/`; links fixed when notes move; HTML export; PDF export. |
| 7 | **Polish and release** | L | Typography pass against section 4; the full bundled theme set and the theme picker; Settings window; menus; app icon; launch at login; a signed, notarised `Russ.MD.app` in a disk image; an update check; the MIT licence and a README in the repository. |
| 8 | **Inline editor option** | L | The experimental inline style from section 5.2, selectable in Settings. |

The app is usable for daily notes at the end of milestone 4 and complete against the agreed scope at the end of milestone 7.

## 7. Risks

| Risk | Why it matters | What we do about it |
|------|----------------|---------------------|
| Editor quality | A notes app lives or dies on how typing feels. GPUI's text editing comes from a third-party library, not the system text view, and input method support in it is barely documented. | Spike it first (milestone 0). If `Editor` falls short for prose, fall back to `Textarea`, then to an editor of our own on GPUI's text layout, which the inline option needs anyway. |
| No system spell check | macOS spell checking and autocorrect come with the system text view, which GPUI does not use. Out of the box there will be no red underlines. | Accept for the first version. Bridging `NSSpellChecker` is possible and is listed as follow-up work. |
| Inline styling | The hardest feature, and the one most likely to overrun. | Last milestone, behind a setting, sized by a spike. |
| Xcode | This Mac has only the Command Line Tools and no `metal` compiler. By default GPUI compiles its Metal shaders at build time, which needs full Xcode. | GPUI Kit turns on GPUI's `runtime_shaders` feature, which compiles them at start-up instead, and its install guide asks only for the Command Line Tools. So development can start without Xcode. Milestone 7 measures what runtime compilation costs at launch; if it threatens the half-second target, install Xcode and build releases with precompiled shaders. |
| GPUI is pre-1.0, GPUI Kit is days old | GPUI's APIs change between minor releases, and GPUI Kit 1.0 was published five days before this plan. | Pin exact versions; upgrade deliberately, one milestone boundary at a time, using GPUI's migration guide. |
| Cloud folders | Files that are not downloaded yet, sync conflicts, and macOS permission prompts for iCloud Drive and Documents. | Background file access, the conflict rule in section 3.6, clear usage descriptions in the app bundle, and testing against a real iCloud Drive folder from milestone 1. |
| Hotkeys and the floating panel | GPUI has no global hotkey support, and the `global-hotkey` crate has to be created on the main thread and fed into GPUI's event loop; nobody has published an example with GPUI 0.3. Showing a panel over a full-screen app and taking keyboard focus without pulling the main window forward depends on window-level details GPUI may not expose. | Spike both in milestone 0. Quiet.md has a working global shortcut on GPUI 0.3 to learn from. Fallback: a small native shim through `objc2`. |
| PDF export | Relies on bridging to WebKit from Rust. | Fallback: export HTML and open it in the browser to print. |
| Accessibility | GPUI's VoiceOver support is limited. | Noted as a known limitation for now. |

## 8. Before work starts

- Nothing needs installing. GPUI Kit asks for macOS 15 or later, the Command Line Tools and Rust 1.100 or later; this Mac has macOS 27.3, the Command Line Tools and Rust 1.100. The repository is empty and ready.
- Full Xcode is optional for now (see the Xcode row in section 7).
- Worth doing first: install Quiet.md and use it for a day (section 5.5). It will sharpen what Russ.MD should do differently, and it may change some answers in section 2.

## 9. Open questions

1. **Apple Developer Program.** Signing and notarising need a paid membership. Is there one already? It is not needed until milestone 7.
2. **Intel Macs.** Apple silicon only, or a universal build?

Neither is needed before milestone 7, so nothing is blocking a start.

## 10. Sharing it

The app will be given to other people, so milestone 7 includes:

- Developer ID signing and notarisation, so the app opens on other Macs without warnings. This needs an Apple Developer Program membership.
- A disk image download, which can be hosted at `russ.md`.
- An update check: at first a simple "new version available" notice linking to the download, with Sparkle as the later step if automatic updates are wanted.
- A public repository under the MIT licence, with a README and the third-party licence notices the dependencies require.
- A universal build if Intel Macs need supporting.

Sharing also raises the bar on two risks in section 7: the missing spell check and the limited VoiceOver support matter more for other people than for a personal tool.

## 11. Sources

Checked on 19 December 2026.

- GPUI: <https://gpui.rs/>, [installation](https://gpui.rs/docs/installation/), [macOS notes](https://gpui.rs/docs/platforms/macos/), [versioning](https://gpui.rs/docs/reference/versioning/), [crate](https://crates.io/crates/gpui), [repository](https://github.com/zed-industries/gpui)
- GPUI Kit: [repository](https://github.com/longbridge/gpui-kit), [crate](https://crates.io/crates/gpui-kit), [installation](https://gpui-kit.com/docs/installation), [components](https://gpui-kit.com/component), [editor](https://gpui-kit.com/component/editor), [textarea](https://gpui-kit.com/component/textarea), [text view](https://gpui-kit.com/component/text-view), [command](https://gpui-kit.com/component/command), [theme](https://gpui-kit.com/component/theme), [packaging](https://gpui-kit.com/docs/packaging)
- Zed crate licences: [`markdown`](https://github.com/zed-industries/zed/blob/main/crates/markdown/Cargo.toml), [`editor`](https://github.com/zed-industries/zed/blob/main/crates/editor/Cargo.toml)
- Supporting crates: [`global-hotkey`](https://crates.io/crates/global-hotkey), [`notify`](https://crates.io/crates/notify), [`tantivy`](https://crates.io/crates/tantivy)
- Reference apps: [Quiet.md](https://github.com/s1dashu/quiet-md), [Velotype](https://github.com/manyougz/velotype) and its [announcement thread](https://users.rust-lang.org/t/velotype-a-native-rust-markdown-editor-built-for-wysiwyg-writing/140046), [MarkForge](https://github.com/rescenedev/markforge)

Versions and licences for `gpui`, `gpui_platform`, `gpui-kit`, `gpui-component` and `global-hotkey` were confirmed directly against crates.io, as was GPUI Kit's `runtime_shaders` setting. The component capabilities come from the GPUI Kit documentation and have not been tried in code; that is what milestone 0 is for.
