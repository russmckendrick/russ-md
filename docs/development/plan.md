# Russ.MD — development plan

Status: milestones 0 (foundations and spikes) and 1 (folder and shell) are finished, and milestones 2 (writing), 3 (reading), 4 (daily note and capture), 5 (search and links), 6 (images and export) and 7 (AI access) are built, 19 December 2026, with one check from milestone 2 still open: whether LanguageTool for Desktop works in the editor. The user tried it that day with the bare program from `cargo run --release` and it did not work; their view is that it needs a proper signed app to be a fair test, so it is repeated once the app is bundled and signed in milestone 8 (the notes at the end of section 6). The app asks where notes should live on first run, then opens the Paper Glass window. A note can now be written in it: the markdown source is lightly styled, changes are saved by themselves with atomic writes, and notes and folders can be created, renamed, moved and sent to the Trash. A change made to the open note by another program is reloaded, or kept beside the app's version as a conflict copy. Misspelt words are underlined by the macOS checker, with guesses, Learn and Ignore on a right click. Read mode (`⌘E`) shows the note rendered: headings, lists, tables, highlighted code, images from the notes folder, checkboxes that can be ticked, links that open, and Mermaid diagrams drawn in the theme's colours, with a larger view on a click. The app opens on today's note, which it makes the first time it is needed, and the week strip and `⌘⌥←` / `⌘⌥→` move between days. Two system-wide shortcuts work while the app is running, with or without its window: `⌃⌥Space` opens a small capture panel whose text is added to today's note under the time or saved as a note in `Inbox`, and `⌃⌥T` brings the window forward on today's note. Milestone 4 could not press a real key from another app or put the panel over a full-screen app; those checks, and the steps for them, are at the end of section 6. A menu bar icon was asked for the same day (decision 27) and built as part of milestone 4: a click on it opens a quick entry box that saves to `Inbox`, and a right click shows a short menu. A real click on it has not been made, by the test driver or by a person; the steps for that are with the others. A Settings window (`⌘,`) changes the theme, the accent, the glass, the notes folder, whether spelling is checked, the two shortcuts and whether the icon is shown. Milestone 5 added finding things. `⌘K` opens a palette that jumps to a note by its title or runs a command; `⌘⇧F` searches the text of every note, with the results in the note list's column; `⌘F` finds within the open note, in the edit view and the read view. `[[Wiki links]]` are offered as they are typed, followed with `⌥↩`, a `⌘` click or a click in the read view, made when they point at a note that is not there, and rewritten in every note when the note they point at is renamed or moved. A `⌘` click on a link in the edit view could not be made by the test driver and is still to be tried by a person; the steps are at the end of section 6. Milestone 6 added images and export. An image pasted into the edit view, dropped on the note, or added by its web address (Edit → Add Image from Address…) is saved into `assets/` and linked where the caret is. Ordinary markdown links and images are now fixed, with the wiki links, when a note or a folder is renamed or moved. File → Export as Web Page… and Export as PDF… write the open note as one self-contained HTML file or as a PDF, diagrams included, in Paper Light unless Settings says to use the theme in use. A paste from the real clipboard, a drag from Finder, the save panel and the new menu items could not be driven by the test driver and are still to be tried by a person; the steps are at the end of section 6. Milestone 7 added AI access. `russmd-mcp` is a second program, built from the same `core` as the app, that an AI assistant starts and speaks the Model Context Protocol to over standard input and output. It offers fourteen tools at three levels (thirteen when it was built; `list_tags` came with tags), refuses anything outside the notes folder or inside a folder marked private, signs what it adds to the daily note with the assistant's name, and lists every change it makes. Settings has a fifth pane, AI access, that turns it on, sets the level and the private folders, connects Claude Desktop and Claude Code after showing the change it will make, and shows that list. It was checked with tests that speak the protocol to the built program, with a scripted client, and by running the pane against stand-in configuration files under `target/`. It has not been tried from a real Claude Desktop or Claude Code: no test run may touch their real configuration, so that check is the user's, and its steps are at the end of section 6. Milestone 8's window features, which [`milestones-8-and-9.md`](milestones-8-and-9.md) calls 8a, were built on 20 December 2026, and so were its settings and themes, which that page calls 8c; what else of milestone 8 is built is said below as it lands. The sidebar has a foot: a Calendar row, where a click opens a month calendar, and a Settings row under it. A folder is moved by dragging it on to another, or from its menu, with the links fixed. Notes can be pinned to the top of the note list; the drawing of the pinned group is the building session's proposal, and the user has not yet seen it. The sidebar and the note list resize and collapse, `⌘\` hides the sidebar and `⌘⇧\` leaves the sheet alone, and the window's frame, the column widths and which columns are on show are remembered. In the editor `⌘L` toggles a task and `⌘B` and `⌘I` make bold and italic. A note that a sync client has not downloaded is shown with a cloud and is fetched when it is opened; that was built from Apple's documentation and checked with stand-in files, and has not been run against a real sync service. What was checked and what was not, with steps, is in the note on milestone 8a at the end of section 6. With 8c, Settings has a General pane, with opening at login, reopening the last note and the name of the daily folder, and the Editor pane sets the font, size and line width of a note. The app has the thirteen bundled themes beside the two Paper themes, and a theme that is not bundled can be added as a JSON file of nine colours in the app's themes folder. Opening at login is read from macOS and set through `SMAppService`; it has not been registered for real, because that needs the installed, signed app and no test build may register one, so that check is the user's. The update check was not built: whether the app needs one beside `brew upgrade` is still an open question (section 10). The note on milestone 8c at the end of section 6 has the rest. The first bundle, which [`milestones-8-and-9.md`](milestones-8-and-9.md) calls 8b, was built the same day: `Russ.MD.app` is assembled by scripts with `russmd-mcp` inside it and runs on this Mac, the format check, clippy and the tests run on GitHub for every push that touches code, and a workflow started by hand builds, signs and notarises the app. Its signed half ran the same day, once the user had added the six secrets: the app came back signed with the Developer ID certificate, notarised and stapled, in a disk image that is too, and passed every check on the runner and again on this Mac. A release workflow that a version tag starts, with the Homebrew cask, was added that day at the user's request and has not run. The checks workflow was removed that day, also at the user's request, so the format check, clippy and the tests run on this Mac before each push and not on GitHub. So there is no signed app yet, and the checks that wait for one are still waiting. The note on milestone 8b at the end of section 6 has the steps, and [`release.md`](release.md) the detail. The polish, which that page calls 8d, was built the same day. The app draws itself as macOS Increase Contrast asks; the edit and read switch slides, the two views of a note cross-fade and a ticked task's tick is drawn; the temporary file a save that was cut short can leave in the notes folder is moved to the Trash at start-up; the menu bar has what macOS expects of an app, with About, Services, Hide, Minimise, Zoom and full screen; and every control has a name and a role for assistive software. The stop "Duplicate a11y node id", which debug builds had hit three times, was traced to the read view's headings and fixed. The typography was compared with the design and agrees, but for letter spacing, which GPUI cannot draw, and compiling the shaders at launch was measured at about 115 ms, once. No test run can open a menu or hear VoiceOver, so the menus have still not been seen on screen and nothing has been heard read out; the note on milestone 8d at the end of section 6 has the steps for both. Milestone 9, the inline editor option, was built on 20 December 2026, after its proof of one editable paragraph on GPUI Kit's `editor_host` held. Settings → Editor has an Editor style, Source or Inline (experimental), with Source the default. In the inline style the note is drawn as the read view draws it, block by block, and the block being typed in shows its markdown; links are links, with a popover that says where each goes, a selection has a formatting bar, and drawn code has a title bar with Copy and Edit in both views. It was checked in Paper Light and Paper Dark with the test driver. Typing in it is slow in a very long note, about an eighth of a second a key at 8,777 lines, and nobody has yet typed in it with a real input method or tried a writing tool on it. Opening at login is now unavailable in a copy macOS runs from its disk image or from Downloads, with a line asking for the app to be moved to Applications. Tags were added the same day, at the user's asking (decision 31, section 3.13, milestone 10): a `#tag` in a note, or one in its front matter, lists the note under the tag in a Tags list in the sidebar; a tag is drawn as a chip in the read view and the inline style; and the search, the palette and the MCP server find notes by tag. The release, 8e, was prepared the same day up to its tag: the version is 0.0.1, the user's choice, its notes are in `docs/releases/0.0.1.md`, the licence notices of every crate the app is built from go into the bundle, and an unsigned bundle of 0.0.1 was made and checked on this Mac. Nothing has been tagged or released yet: the user asked for 0.0.1 to be released, and the token for the cask and whether the repository is public are theirs (the note on milestone 8e at the end of section 6). The spike findings are in [`spikes.md`](spikes.md), and what each milestone built and left for later is at the end of section 6.

Russ.MD is a native macOS app for writing and reading markdown notes kept as plain files in a folder you choose. The model is Bear, cut down: open it, type, and the note is saved. It is built in Rust on [GPUI](https://gpui.rs/), the GPU-accelerated UI framework behind Zed.

Companion documents: the [design document](design.md) says how the app looks, [`spikes.md`](spikes.md) records what milestone 0 found, [`release.md`](release.md) says how the app is bundled, checked and signed, and [`AGENTS.md`](../../AGENTS.md) holds the working rules for whoever is building it.

## 1. What we are building

### Goals

- **Fast capture.** From any app, a hotkey gets text into today's note in a couple of seconds, without opening the main window.
- **Plain files.** Every note is a `.md` file in a normal folder. Nothing is stored in a database, and nothing hidden is written into the notes folder. Other tools (Obsidian, VS Code, `grep`, git) can work on the same folder.
- **Good to look at.** A quiet, modern window: translucent sidebar, an integrated title bar, careful typography, light and dark themes that follow the system.
- **Read as well as write.** One keystroke flips the current note between markdown source and a fully rendered view, including diagrams.
- **A brain for AI.** The same folder is available to AI assistants through a bundled MCP server, so an assistant can search the notes, read them, and write what it learns back as ordinary notes (section 3.10).

### Not in the first version

- Sync of our own. The folder can live in iCloud Drive, OneDrive or anything else that syncs files; the app only has to behave well when files change underneath it.
- Renaming or removing a tag across notes. Tags are in the first version (decision 31), read from what the notes say; a tag is changed by changing the notes that hold it. A rename in the app could change a `#tag` in a note's text but never one in its front matter, which is not modified, so it would leave the tag half renamed.
- More than one notes folder open at a time. The folder can be switched in Settings.
- iOS, Windows or Linux builds. GPUI runs on Windows and Linux, so the core is kept portable, but only macOS is targeted.
- Collaboration, publishing, plugins.
- AI features inside the app (chat, summarising, writing for you). The app makes notes available to the AI tools you already use; it does not call a model itself and needs no API key.

## 2. Decisions so far

| # | Question | Decision |
|---|----------|----------|
| 1 | Editor model | Edit/read toggle by default. Bear-style inline styling is offered as an option, delivered last (section 5.2). |
| 2 | Daily flow | One note per day that opens on launch and takes timestamped entries, plus ordinary standalone notes. |
| 3 | Organisation | Real subfolders, mirrored in the sidebar. |
| 4 | Quick capture | A global hotkey and a small floating capture panel, and a menu bar icon whose click opens a quick entry box (decision 27). Until 19 December 2026 this ended "No menu bar icon"; the user asked for one that day. |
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
| 15 | Design direction | Locked: Paper Glass. Three columns and serif titles, a week strip above the note, and a frosted-glass window in which only the note is a solid sheet (section 4.2 and the [design document](design.md)). |
| 16 | Accent colour | A setting, not a fixed choice. All seven accents from the mockup are offered: ink blue (the default), petrol, forest, ochre, plum, graphite and red. |
| 17 | Diagrams | Mermaid code blocks render as diagrams in the read view and in exports (section 3.7). |
| 18 | AI access | A bundled MCP server lets AI assistants search, read and add to the notes, so the folder can act as an assistant's long-term memory. Off until turned on, with three access levels (section 3.10). |
| 19 | MPL-2.0 dependencies | Accepted where a chosen dependency brings them in (`cssparser`, `cssparser-macros` and `dtoa-short` through `merman`; `option-ext` through GPUI Kit). They are used unmodified, and their notices go in the third-party licence list at release. GPL, AGPL and EPL stay excluded. |
| 20 | `merman` features | The `parity-svg` feature is on, with labels set to SVG text, so that ordinary Mermaid syntax the default output refuses still draws. The ELK layout features stay off (section 5.6). |
| 21 | Code in the edit view | In the first version, fenced code in the source view is in the body font on the code background, because the stock editor draws one font. Monospaced code in the edit view arrives with the inline editor in milestone 9 (section 5.2), and did: in the inline style, fenced code being edited is in the monospace. |
| 22 | Spell checking | In the first version, using macOS's own spell checker, in the editor and the capture panel (section 3.11). Autocorrect and system text replacements are not in the first version. |
| 23 | Writing tools | Working with LanguageTool for Desktop and similar tools (Grammarly is the other common one) is a goal. It depends on things outside the app, so it is checked by test and is not promised (sections 3.11 and 5.8). The first test, in milestone 2 with an unbundled, unsigned program, did not work and is not taken as the answer: it is repeated with the signed app bundle in milestone 8. |
| 24 | Settings window | Built in milestone 1 with two panes, Appearance and Notes folder, because both sit on the theme and folder work done there. The other panes arrive with the milestones that need them, and no pane is shown empty. A change takes effect at once in every window and is saved at once: there is no Apply button and no restart (section 3.12). |
| 25 | Glass opacity | The window's glass is the panel colour at 70% by default, up from the design's first value of 64%, and it is a setting: Settings → Appearance → Window → Glass, 50% to 100% in steps of 5, where 100% is a solid window. More appearance settings are expected, and go in the same group. macOS Reduce Transparency makes the window solid whatever the setting says (sections 3.12 and 7, "Glass legibility"). |
| 26 | Images by URL | An image can be added to a note by pasting, by dropping or by URL. Adding by URL downloads the image once, when it is added, saves it in `assets/` like a pasted one and links to that file. The note then works offline and in other markdown tools, and nothing is fetched when a note is read. Chosen by the user on 19 December 2026 over keeping the web address and loading the image on every read. It is built in milestone 6 (section 3.7). |
| 27 | Menu bar icon | Asked for by the user on 19 December 2026: "Add a menu bar icon to the plan, if you left click on it opens a quick entry box (with some options) that goies into the inbox ready to edit / file". It is a second way in to capture beside the hotkey panel, which is unchanged. The options were put to the user the same day and confirmed ("Use those"): an optional title field; Inbox as the destination, with today's note as the other choice; "Open in Russ.MD after saving", off by default; `⌘↩` saves and closes and `Esc` closes and keeps the text; a right-click menu with Open Russ.MD, Today's Note, New Capture, Settings… and Quit Russ.MD; and a setting that hides the icon. Built in milestone 4 (section 3.3). |
| 28 | Calendar in the sidebar | Asked for by the user on 19 December 2026: "Add a calendar view for the daily notes too from within the side bar at the top". A month calendar sits in the sidebar, under a row marked Calendar that follows Today, with a dot under each day that has a daily note; a click on a day opens that day's note. The week strip stays. Section 3.2 says how it behaves and the design document's section 7.12 how it looks; it is drawn in the mockup. Shown a first drawing that day, with the calendar at the top of the sidebar, and asked when to build it, the user answered: "In 8, add it where you think but also make it a toggle so it can minimised and expanded". Shown that, with a chevron beside the month, they asked for the place and the toggle it has now: "Have the calendar under Today as a row marked calendar - and click in that expands it and then again mimises it". On 20 December 2026, as the building of it began, they moved it: "move the calendar to the bottom on the side rather then where we have it - also add a settings button at the very bottom below the calendar". So the Calendar row and its calendar are at the foot of the sidebar, below the folder tree, and no longer follow Today; the Settings row under them is decision 30. Once that was drawn the user answered: "Perfect". It is built in milestone 8. The Calendar row, its place and what a click on it does are the user's, and the remaining details are the coordinating session's, which the user saw and did not change. |
| 29 | How the app is released | Settled by the user on 20 December 2026: "we will be deploying through Homebrew and building in github". The signed app is built by a GitHub Actions workflow in this repository and installed through a Homebrew cask in the user's tap. The user named Token Use, another of their apps, as the pattern: a release is a version tag, the workflow signs with a Developer ID certificate and notarises with an App Store Connect key held as repository secrets, attaches the disk image and its checksum to a GitHub Release, and a second workflow writes the cask. Section 10 has what follows from it, and [milestones-8-and-9.md](milestones-8-and-9.md) has what was read from that workflow. The checks and a signing workflow that is started by hand were built in milestone 8b ([release.md](release.md)); the release from a tag, the GitHub Release and the cask were written on 20 December 2026 at the user's request, in `release.yml`, and have not run, since no tag has been pushed. The cask waits for the repository to be public, because nobody else could download the image from a private repository's Release. |
| 30 | Settings at the foot of the sidebar | Asked for by the user on 20 December 2026, in the same message that moved the calendar (decision 28): "also add a settings button at the very bottom below the calendar". The last row of the sidebar, under the Calendar row and its calendar, is Settings, with a gear icon. A click opens the Settings window: the same action as `⌘,` and Russ.MD → Settings…, which both stay. It is never the selected row. Drawn in the mockup; the design document's section 7.1 has how it looks. Once it was drawn the user answered: "Perfect". Built in milestone 8 with the calendar. |
| 31 | Tags | Asked for by the user on 20 December 2026: "also make the tags work better", and, given the choice, "Tags in notes, Bear-style". A `#tag` written in a note, or a nested `#parent/child`, is drawn as a chip in the read view and the inline style and lightly tinted in the source view. The sidebar lists the tags under Folders, a nested tag as a tree under its parent, and a click on a tag, there or on a chip, lists its notes. Search finds them, and `#tag` typed in the search narrows it to the notes with that tag. Tags written in a note's YAML front matter count too, are drawn as a row of chips in the front matter's place, and are read, never written: a tag is added in the app by writing `#tag` in the text. Tags are read from the notes whenever the folder is read and held in memory, like the search index; nothing is written to the notes folder for them. Folders stay the way notes are organised, and a tag is a second way to find them. This replaces the line in "Not in the first version" that put tags off. Section 3.13 |

## 3. How it behaves

### 3.1 Main window

```mermaid
flowchart LR
    subgraph window["Window: frosted glass"]
        direction LR
        sidebar["Sidebar<br/><br/>Today<br/>All notes<br/>Inbox<br/>Folder tree"]
        list["Note list<br/><br/>Search and new note<br/>Notes, newest edit first"]
        subgraph sheet["Sheet: the only solid surface"]
            direction TB
            strip["Week strip<br/>Edit and Read switch"]
            note["The note"]
            strip --- note
        end
        sidebar ~~~ list ~~~ sheet
    end
```

The [mockup](mockups/paper-glass.html) shows the real thing.

- **Window.** The whole window is frosted glass, using the macOS blurred window background. The sidebar and note list sit directly on it. The traffic lights are inset over the sidebar and there is no separate title bar.
- **Sidebar.** Three fixed entries (Today, All notes, Inbox), then the folder tree as it is on disk. From milestone 8 the sidebar has a foot, fixed at the bottom below the folder tree: a Calendar row, where a click opens a month calendar beneath it (section 3.2, decision 28), and under that, last of all, a Settings row that opens Settings (decision 30). The folder tree scrolls above the foot when it is too long for the space left. Folders can be created, renamed and deleted here, and notes dragged between them. A name given to a folder cannot start with a full stop or hold `/`, `:`, `#`, `|`, `[` or `]`. The last four, the marks a wiki link reads as its own (section 3.5), have been refused since 20 December 2026, because a link that has to name such a folder does not find its note; a folder already named with them keeps its name. A folder is moved by dragging it on to another folder, or on to the "Folders" label for the top of the notes folder, and by Move To on its menu; everything in it goes with it. It cannot go into itself or a folder inside it, and a folder of the same name already in the way is an error that is shown, not a merge and not a second name. Links are fixed as for a renamed folder (section 3.7): wiki links written with the folder's path, the addresses of links and images in other notes that point into it, and the addresses in its own notes that point out of it, which are a folder nearer or further than they were. The open note, if it is inside, moves under its own lock. The pins of the notes in it follow (above), and so does a folder kept from assistants in Settings → AI access, for a move and for a rename: it stays private at its new path.
- **Note list.** Notes in the selected folder and the folders inside it, newest edit first: title, a two-line snippet, a relative date. (Subfolders were added in milestone 1: a folder that holds only folders, such as `Work` in the mockup, would otherwise list nothing.) The selected note is picked out with a soft translucent tint, deliberately quieter than the sheet so that the note stays the only solid surface. Pinned notes come first, under a label, with the rest under a second label; with nothing pinned the list has no labels (the design document, section 7.2). A note is pinned and unpinned from its menu in the list, and the open note from File → Pin Note and the palette. A pin belongs to the note, so the note is in the pinned group of every list that shows it. Which notes are pinned is the app's own state, in `pins.json` in its data folder (section 3.4): not in the notes folder, which holds only notes, and not in a note's front matter, which is never modified. So a pin is on this Mac and does not sync with the notes. A move or a rename made in the app, of the note or of a folder above it, carries the pin; the Trash takes it. A move or a rename made outside the app, by Finder, a sync client or an assistant through the MCP server, cannot be followed, and the pin is left behind on the old path.
- **Sheet.** The note sits on a solid, rounded sheet inset from the window edge, in a column with a comfortable maximum width.
- **Week strip.** The top of the sheet shows the current week. Today is filled with the accent colour, and days that have a daily note carry a dot. Clicking a day opens that day's note; the arrows move a week at a time. The strip stays in place when a standalone note is open.
- Sidebar and note list each collapse. With both hidden the window is just the sheet (focus mode). `⌘\` hides and shows the sidebar, `⌘⇧\` enters and leaves focus mode, and View has an item for each column and for focus mode. Leaving focus mode brings back the columns that were on show when it was entered. A column that something is about to be typed in comes back by itself: the note list for `⌘⇧F`, the sidebar for naming a folder.
- The sidebar and the note list are each made wider or narrower by dragging their right-hand edge, the sidebar between 180 and 340 points and the note list between 220 and 460. A double click on an edge puts its column back to the width it started with. The sheet always keeps at least 440 points: in a narrow window the note list gives way first and then the sidebar, and the widths that were chosen come back when there is room again.

### 3.2 Daily note

- Path: `Daily/YYYY-MM-DD.md`, for example `Daily/2026-12-19.md`. The folder name is a setting.
- Created the first time it is needed that day, with a heading such as `# Saturday 19 December 2026`.
- The app opens on today's note at launch (setting: reopen the last note instead).
- Daily notes are exempt from the title-to-filename rule, so the files always sort by date.
- "Today" in the sidebar always points at the current date, including after midnight while the app is open.
- `⌘⌥←` and `⌘⌥→` step to the previous and next day's note.
- **A month calendar at the foot of the sidebar, under a Calendar row** (decision 28; asked for by the user on 19 December 2026, moved to the foot by them on 20 December, and built in milestone 8 at their word). It is drawn in the mockup. The row, its place and what a click on it does are the user's, in their words in decision 28; the rest is the coordinating session's proposal, which the user saw and did not change.
  - It shows every day of one month, Monday first, as the week strip does. A day that has a daily note is in full ink with a dot under it. Today is filled with the accent. The day whose note is on the sheet, when that is not today, has the neutral selection fill. Days after today, and the days of the months either side that fill out the first and last weeks, are muted.
  - A click on a day does what a click on a day in the week strip does: it opens that day's note, or, where there is none, shows the empty day with the offer to start one. A day's note is not made by looking at it.
  - Two arrows step a month back and forward, and a click on the month's name returns to the month that has today in it. The calendar follows the sheet: when a daily note is opened from anywhere, its month is shown. It follows midnight as the week strip does.
  - The week strip stays where it is. The strip is for the days either side of the one being written; the calendar is for finding a day further off and seeing which days were written at all.
  - Which days have a note comes from the list of files the app already keeps, so the calendar reads nothing from disk of its own and writes nothing.
  - The Calendar row is the toggle, as the user asked. A click on it expands the calendar beneath it, between the Calendar row and the Settings row: Settings stays at the very bottom and the Calendar row rises to make room. Another click minimises it again, and only the two rows are left. The row is not a place to go: it is never the selected row, and what the note list shows does not change. View → Show Calendar does the same from the menu, so it is a named action like any other. The state is kept in the settings, and the calendar is minimised the first time the app runs (the coordinating session's choice).

As built in milestone 4:

- A new daily note holds its heading and one blank line, and nothing else. It is made by a write that fails if the file is already there, so a note that a sync client delivers at the same moment is never replaced.
- Only today's note is made without being asked. Any other day that has no note is shown as one line on the sheet, "No note for Sunday 20 December 2026", with `↩` to start it; nothing is written until then. Looking back through a week therefore leaves no empty files behind.
- The two keys step one calendar day from the day on the sheet, whether or not that day has a note. From a standalone note they step from today.
- The week strip marks every day that has a note, steps a week at a time with its arrows without changing the note on the sheet, and opens a day on a click (the design document, section 7.3).
- The app opens on today's note with "All notes" selected, as the mockup shows it. `⌘T` and "Today" in the sidebar show today's note in the list of daily notes.
- Midnight: the app reads the date every ten seconds and each time its window comes forward. From then on "Today", the week strip, the relative dates in the list, both system-wide shortcuts and the capture panel go by the new date. The note on the sheet is not changed under the user: yesterday's stays open until they ask for today's.
- In the note list a daily note's line shows its latest entry, the time and the text, as the mockup does.
- Until milestone 8 the folder was `Daily` and could not be changed, and the app always opened on today's note.

As built in milestone 8, the two settings of this section are in Settings → General (section 3.12):

- **The folder's name.** One plain folder name at the top of the notes folder, `Daily` by default. The app, the capture panel and the MCP server all read it from the settings file, so they agree. Changing it renames and moves nothing: the notes in the folder that had the name before stay where they are and become ordinary notes, listed and searched like any other, no longer marked in the week strip or the calendar and no longer exempt from the title-to-filename rule; naming the folder back makes them daily notes again. A name that is the Inbox's, the `assets` folder's or the assistant's folder's is refused, as is one with a path separator in it or with `#`, `|`, `[` or `]`, which a wiki link reads as its own marks (section 3.5), and Settings says why. A name saved before those four were refused is still read as it is, so the daily notes do not move to `Daily` by themselves. Moving the old notes into the new folder is the user's to do, in the app or in the Finder.
- **Reopen the last note.** Off by default, so the app opens on today's note as before. On, it opens on the note that was on the sheet when it was last used, in whichever view the app starts in, and falls back to today's note when there is no such note any more or the notes folder has changed. Which note that is is kept in `last-note.json` beside the settings, never in the notes folder, and is written whenever another note is opened, so it survives a crash as well as a quit.

### 3.3 Quick capture

```mermaid
flowchart LR
    hotkey["Capture hotkey, from any app"] --> panel["Floating panel"]
    icon["Click on the menu bar icon"] --> box["Quick entry box under the icon"]
    panel -- "⌘↩" --> today["Appended to today's note under a time heading"]
    panel -- "⌥⌘↩" --> inbox["New note in Inbox"]
    panel -- "Esc" --> kept["Closes, text kept for next time"]
    box -- "⌘↩" --> inbox
    box -- "⌘↩ with Today's note chosen" --> today
    box -- "Esc" --> kept
```

- A system-wide hotkey opens a small floating panel in the upper middle of the screen, over whatever app is in front. It has a text area and, below it, one line naming the three keys (the design document, section 7.8).
- `⌘↩` appends the text to today's note and closes the panel. `⌥⌘↩` saves it as a new standalone note in `Inbox/` instead. `Esc` closes; unsent text is kept and shown next time.
- An appended entry looks like this:

  ```markdown
  ## 14:32

  Call with Sam: budget approved, start on the 6th.
  ```

- A second hotkey brings the main window forward on today's note with the cursor at the end.
- The app keeps running when its last window is closed, so the hotkeys keep working. Quitting is explicit (`⌘Q`). A "launch at login" setting makes capture available from start-up.
- Both hotkeys are configurable. The defaults are `⌃⌥Space` for the panel and `⌃⌥T` for today's note, which stay clear of Spotlight and of Quiet.md's `⌥Space`.

**The menu bar icon** (decision 27, 19 December 2026).

- While the app is running its mark is in the menu bar. It is also the visible sign that the app is still running after its window has been closed.
- A click on it opens a quick entry box under it. What is entered is saved as a new note in `Inbox/`, ready to be edited or filed later. It is a second way in to capture beside the hotkey panel, whose keys do not change.
- The box has an optional title above the text. With a title, the note begins with it as its heading and is named after it; with none, the note is named from its first line, as other notes are.
- Where it goes is a choice of two, Inbox and Today's note. Inbox is the one chosen each time the box opens. Today's note adds the text under a time heading exactly as the panel's `⌘↩` does; the title is not used then, and the box shows that it is not.
- "Open in Russ.MD after saving", off by default, brings the main window forward on the note that was saved.
- `⌘↩` saves and closes. `Esc` closes and keeps what was typed, the title included, for next time. The text is the same kept text as the capture panel's: what is left in one is there in the other.
- A right click on the icon, or a click with `⌃` held, shows a short menu: Open Russ.MD, Today's Note, New Capture, Settings… and Quit Russ.MD. Each is one of the app's named actions; New Capture opens the hotkey's panel.
- The icon can be hidden in Settings (section 3.12). The shortcuts work without it.

The icon and its box as built, the same day:

- The icon answers on the press, not the release, as menu bar icons do. A second click on it closes the box.
- The box is under the icon, on the display the icon is on. With the icon hidden nothing in the app asks for the box.
- The text has the keyboard when the box opens. `↩` or `Tab` in the title goes on to the text.
- A `#` typed at the start of the title out of habit is dropped, so the note does not begin `# # Title`. A title with no text under it is still a note. Nothing typed at all saves nothing and closes the box.
- Where it goes is not remembered: it is Inbox every time the box opens, so that the box does what was asked of it unless told otherwise that once. "Open in Russ.MD after saving" is remembered, as a setting.
- Saving empties the box, the title included, even when the text went to today's note and the title was not used.
- With "Open in Russ.MD after saving" on, a note saved to Inbox is opened with the caret at its end and Inbox in the list, unless the list already shows it; text sent to today's note opens today's note as `⌃⌥T` does.
- The box and the panel are never open together. Asking for one while the other is open closes that one and opens this one with the same text in it.
- The box is the panel's own view in a second form, in the same window. It shares the kept text, spell checking, the ways of saving and the failure line with the panel; only its title, its options and its measurements are its own.

As built in milestone 4.

**What is written.** An entry is a blank line, the time heading, a blank line and the text, added at the end of today's note. The file's own line endings are used for the new lines. A note that ended without a final line break still ends without one, and one that ended with a line break still does. A byte order mark and YAML front matter are left exactly as they were. The time is the moment `⌘↩` was pressed, on the 24-hour clock. Two captures in the same minute make two headings with the same time. A note for `Inbox` holds the text as it was typed and a final line break, and is named from its first line, like any other note; no heading is added to it, and a name that is taken gets a number after it. Text that is only spaces is not saved anywhere.

**How a capture reaches the note.** The rule is that the app has one writer for a file at a time, and that the open note's writer is the editor.

```mermaid
flowchart TB
    sent["⌘↩ in the capture panel"] --> open{"Is today's note the open note?"}
    open -- "yes" --> typed["Typed at the end of the editor's text<br/>caret and scroll position kept"]
    typed --> save["The note's own save, at once"]
    open -- "still loading" --> wait["Held until the note has loaded"]
    wait --> typed
    open -- "no" --> queue["Waits for any write of that file already under way"]
    queue --> file["Background thread: read, add the entry,<br/>write only if the file is still as it was read"]
    file -- "changed in between" --> file
```

- When today's note is the open note, the entry is typed into the editor, at the end, and saved by the note's own save. Edits that had not been saved yet go to disk in the same write, in the order they are in the editor. Nothing is written behind the editor's back, so the app never sees its own capture as a change made outside and never makes a conflict copy of it. The entry can be undone with `⌘Z` like anything else typed. This holds in read mode too; the rendered note is made again.
- When today's note is not the open note, or the main window is closed, the entry is added to the file on a background thread: the file is read, the entry is added, and the result is written only if the file is still what was read. If something else wrote in between, it is read again. Today's note is made first if it is not there.
- Leaving a note saves it on a background thread. A capture into that same file waits for that write to finish before it reads, and a note being opened waits for a capture into its file to finish before it reads. So a capture sent in the moment a daily note is being left or opened is neither lost nor written over.
- The panel closes when the entry has been saved. If it cannot be saved, the panel stays open with the text in it and says why in its footer, in the error colour. The exception is the first case above: the panel closes once the entry is in the editor, and a save that then fails is reported by the editor's own callout, where the text now is.

**The panel.** It is a pop-up window (section 5.1) on the Mac's main display, a fifth of the way down, and grows downwards from two lines of text to twelve before it scrolls. Unsent text is kept when the panel closes and across a quit, in `capture-draft.md` in the app's Application Support folder. The capture shortcut pressed again closes the panel. So does a click anywhere outside it: a panel left open behind other windows would take the next thing typed. If no notes folder has been chosen yet, the shortcut shows the main window with the first-run choice instead.

**The shortcuts.** They are registered with macOS when the app starts, through Carbon's hot key call, which needs no Accessibility permission. A shortcut needs `⌃` or `⌥` in it, or to be a function key, so that one cannot be set that takes an ordinary typing key or a standard `⌘` shortcut away from every other app. Either can be turned off. If macOS refuses one, because another app or a second copy of Russ.MD has it, the app says so in three places and carries on: on standard error, in a warning callout on the sheet, and beside the shortcut in Settings. Keys are matched by their position on a US keyboard, which is how the crate names them; on another layout the key that works is the one in that position.

**Staying alive.** The app no longer quits when its last window closes. `⌘W` closes the main window, both shortcuts go on working, and a click on the Dock icon, the `⌃⌥T` shortcut or Window → Russ.MD brings the window back. `⌘Q` quits. Launch at login needs a bundled app to register with macOS and was left for milestone 8, which built it (section 3.12, General).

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
- The app's own state (the settings and the capture panel's unsent text today; the window's layout, the pinned notes, and a search cache if one is ever kept) lives in `~/Library/Application Support/Russ.MD/` and `~/Library/Caches/Russ.MD/`, never in the notes folder, so nothing of ours is synced or can conflict.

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
    └── 2026/
        └── 12/
            └── 2026-12-19-143212.png
```

### 3.5 Files and naming

- **Title.** The first `# ` heading in the note. With no heading, the first non-empty line. YAML front matter at the top of a file is skipped when looking for the title and is never modified.
- **Filename.** The title with characters that are unsafe in filenames (`/`, `:`, `\`, control characters, a leading `.`) removed, trimmed, and cut to a sensible length. The characters a wiki link reads as its own marks, `#`, `|`, `[` and `]`, are removed too, so that the link a rename writes always finds the note: a file called `Q# Plan.md` could not be linked to, because `[[Q# Plan]]` is the heading "Plan" of a note "Q". They were added on 20 December 2026, after a title with `#` in it was found to leave broken links (the note on milestone 9 at the end of section 6). A new note with no title yet is `Untitled.md`. A clash with an existing file adds ` 2`, ` 3`, and so on.
- **Renaming.** The file is renamed when the title has settled, not on every keystroke: when the cursor leaves the title line, when the note loses focus, or after a short pause. Wiki links pointing at the old name are updated in the same step, in every note, and the same is done when a note or a folder is moved; built in milestone 5, and section 3.7 says what is rewritten and how. As built in milestone 2 the pause is two seconds, and a file is renamed only after its title has been changed in the app since the note was opened or reloaded, which is how a name given outside the app is left alone. Daily notes keep their dates as names whatever their headings say (section 3.2).
- **Renames made outside the app** are respected. The filename only follows the heading when the heading is edited in the app.
- **Saving.** There is no save command. Changes are written after a short pause in typing (0.7 seconds as built) and whenever the note loses focus, another note is opened or the app quits. Each write goes to a temporary file that is then renamed over the original, so a crash or a sync client can never see a half-written note.
- **Deleting** moves the file to the macOS Trash. A note takes with it the images in `assets/` that it shows and no other note mentions: the user asked for that on 20 December 2026, after a note went to the Trash and its pasted image stayed ("Moved the note to the trash and the asset remained - we should sort that too"). An image counts as mentioned when its file name appears anywhere in another note, so one shown through HTML or a wiki link is kept too. When some note cannot be read, one not yet downloaded for instance, every image stays, since it cannot be told whether that note shows it. An image outside `assets/` was put there by someone and is never taken. A folder sent to the Trash takes its own contents only.
- **Format.** UTF-8. Existing line endings are preserved. `.md` and `.markdown` files are listed; other files and hidden files are ignored.

### 3.6 When files change underneath the app

Sync clients and other editors will modify the folder while the app is open.

- The folder is watched. New, changed, moved and deleted files show up in the sidebar and list without a refresh.
- If the open note changes on disk and has no unsaved edits, it reloads in place, keeping the cursor where possible.
- If it changes on disk while there are unsaved edits, neither side is thrown away: the app's version is saved alongside as `Title (conflict 2026-12-19 14.32).md` and a callout above the note says so (the design document, section 7.11). As built in milestone 2 it is a warning with one button, "Show My Version", which opens the copy. A side by side comparison is not built: the two versions are two ordinary notes, and nothing later in the plan depends on more than that.
  ```mermaid
  flowchart TD
      change["A file changes on disk"] --> open{"Is it the open note?"}
      open -- No --> refresh["Update the sidebar and note list"]
      open -- Yes --> dirty{"Unsaved edits in the app?"}
      dirty -- No --> reload["Reload in place, keep the cursor"]
      dirty -- Yes --> conflict["Keep the version on disk<br/>Save the app's version beside it as a conflict copy<br/>Show a callout that opens the copy"]
  ```

- Files a sync client has not downloaded yet are shown as in the cloud; opening one fetches it. All file reading happens off the main thread so a slow download cannot freeze the window. Both are built, the second in milestone 8. macOS calls such a file dataless, and Apple's Technical Note TN3150 says how one is recognised (the `SF_DATALESS` bit in the flags `stat` gives) and that accessing it is what fetches it. So the scan of the notes folder asks for each note's flags before opening it, and a note that is not here is listed by its file name with the date the folder listing has and is not read: reading every note for its title, as the scan otherwise does, would download the whole folder at launch. Search and the jump-to palette find such a note by its name only, backlinks do not count links inside it, and a rename elsewhere does not rewrite links inside it, until it has been opened. Opening it is an ordinary read on a background thread; the sheet says that the note is being downloaded while the read waits, and says why if it fails. After it arrives the folder is read again and the note is an ordinary one. The older hidden `.Name.md.icloud` placeholders are passed over like any hidden file. None of this has been run against a real sync service (see the milestone 8a notes).

### 3.7 Markdown

- CommonMark with the GitHub extensions: tables, task lists, strikethrough, autolinks, footnotes.
- **Read view** renders headings, lists, block quotes, tables, links, images and fenced code blocks with syntax highlighting. Links open in the browser.
- **Task checkboxes** are clickable in the read view, and in the inline style. A click rewrites `[ ]` to `[x]` in the source. In the editor, `⌘L` toggles the task on the line the caret is on: a line that is not a task becomes an open one (a list item gains a box, any other line gains `- [ ]` after its indentation), an open task is ticked and a ticked one is opened again. With several lines selected, lines that are not tasks are made tasks first; when all are tasks they are all ticked, and when all are ticked they are all opened.
- **Bold and italic.** `⌘B` and `⌘I` put `**` or `*` round the selection, inside any list marker, box, quote mark or heading mark and on each line of a selection of several, and take the marks away again if they are there. With only a caret they write an empty pair with the caret in the middle; pressed again there the pair goes, and pressed at the end of emphasised words the caret steps over the closing mark, so the key turns the emphasis on and off as it is typed. Each press of `⌘L`, `⌘B` or `⌘I` is one step for undo. None of the three does anything in the read view, in a fenced code block or in front matter. They are in the Format menu and the palette. Milestone 9 added three more there, with no key, which the inline style's formatting bar also offers: Strikethrough puts `~~` round the selection and Code puts backticks round it, each taking its marks away again when they are there, and Link makes the selected words a link's text, `[words]()`, with the caret where its address goes, or a selected address its address, `[](address)`, with the caret where its text goes.
- **Wiki links.** `[[Note title]]` and `[[Note title|shown text]]`. Typing `[[` offers matching notes. The target is found by filename anywhere in the folder, which matches how Obsidian resolves them. Following a link to a note that does not exist creates it. As built in milestone 5:
  - **What is a link.** The note is parsed, so a `[[...]]` in a code block, inline code, an HTML block or the front matter is not one. `[[Title#Heading]]` goes to that heading of the note, and `[[#Heading]]` to a heading of the note the link is in. One limit: `[[Title|shown text]]` inside a table cell is not a link, because the bar ends the cell first.
  - **Which note.** The target is a file name without its extension, matched whatever its case and however its spaces are written. Folders written before it narrow the match: `[[Projects/Kickoff]]` is a note called Kickoff in a folder called Projects, at any depth. When more than one note has the name, the one chosen is, in order: for a target with folders, the note at exactly that path from the top of the notes folder; a note in the linking note's own folder; the note nearest the top of the notes folder; the first by path. A target holding characters a file name cannot (`[[Budget: 2027]]`) finds the note whose file name was made from that title. A title with `#`, `|`, `[` or `]` in it cannot be written as a target at all, since those are the link's own marks, so its note is linked by its file name, which leaves them out (section 3.5): the note titled "Q# Plan" is `[[Q Plan]]`.
  - **Daily notes** are named by date, and a link finds one by that name like any other note: `[[2026-12-19]]` is `Daily/2026-12-19.md`. A daily note's heading ("Saturday 19 December 2026") is not its name, so a link written with those words finds it only if some note has that file name. Following a date that has no note makes that day's daily note, with its usual heading.
  - **Following.** In the edit view `⌥↩` follows the link the caret is in, and a `⌘` click follows the one clicked. In the read view a wiki link is drawn as a link, showing its shown text, or its target with `›` before a heading, and a click follows it. So does a click on a link in a block of the inline style that is drawn and not showing its markdown, and resting the pointer on one shows where it goes (the design document, section 6.3). The note opens in the view that was showing, at the heading when the link names one.
  - **A link to a note that is not there** makes it when followed. It is made beside the note the link is in; from a daily note it is made in `Inbox`, because the daily folder holds only the days; a target with folders is made in those folders, from the top of the notes folder. The new note holds its title as a heading and a blank line, and opens in the edit view. A target that cannot name a file makes nothing and says so in a callout.
  - **After `[[`** up to twelve notes are offered, ranked as the palette ranks them (section 3.8) against file names and titles, the newest edit first until something is typed. Accepting one writes the shortest target that finds it, which is the name, or the folder and the name when another note shares it, and the closing brackets. Nothing is offered inside a fenced code block or inline code, where the brackets are code. In the inline style the list is drawn under that view's caret, and is offered only for what is typed: a tick or a click that changes the text near a `[[` offers nothing.
  - **When a note is renamed or moved,** or a folder is, every wiki link that pointed at it is rewritten in the same step so that it still does. Only the target is replaced: a heading and the shown text stay, and a link written with folders keeps them. A link whose target still finds the same note is left alone, and so is one that pointed at nothing. Each other note is written with one atomic rename and only if it still holds what was read, so front matter, line endings, a byte order mark and a missing final line break stay as found. The open note is rewritten in the editor, not on disk, so unsaved typing is kept and no conflict copy is made. A note that cannot be written is named in a callout and left whole, and the rest carry on. Links written as ordinary markdown (`[text](Note.md)`) were left alone in milestone 5 and are fixed since milestone 6 (the next point but one). Nothing is rewritten for a rename made outside the app.
- **Images.** Pasting or dropping an image saves it into `assets/` and inserts a standard `![](../assets/…png)` link, so other markdown tools show it too. Moving a note to another folder fixes its image links. An image can also be added by URL: the user asked for this on 19 December 2026 ("Don't forget we also need to support adding images (via pasting and also drag and drop + URL)"). Adding by URL downloads the image once, when it is added, saves it in `assets/` like a pasted one and inserts the same kind of link to that file (decision 26, the user's choice on 19 December 2026). The download is the only time the app goes to the network for an image, it happens because the user asked for that image, and it runs off the main thread; a download that fails leaves the note as it was and says so in a callout. All three ways belong to milestone 6. The read view shows only images that are files inside the notes folder. An image whose address is on the web, for instance in a note written by another tool, is not fetched and shows its alternative text; that is as built in milestone 3 and follows from the choice as it was put, which was that nothing is fetched when a note is read. It was not asked as a question of its own. As built in milestone 6:
  - **Where an image goes.** Every image the app adds is a file in `assets/` at the top of the notes folder, filed in a folder for the year and month it was added, and the note links to it with an ordinary image whose address is relative to the note: `![](../assets/2026/12/2026-12-19-143212.png)` from a note one folder down. Filing by month was the user's request on 20 December 2026 ("add a proper path in the assets folder so we don't end up with a single folder full of files"); it keeps any one folder to a month's images, and a note that is renamed or moved leaves its images where they are. Images added before then stay where they are, and their links keep working. Spaces and other characters an address cannot hold are written as `%20` and the like, so other markdown tools read it too.
  - **Its name.** A pasted image has no name, so it is named for the moment it was pasted, `2026-12-19-143212.png`, and its description is left empty. A dropped file and a fetched one keep their own name, made safe for a file, and the name without its extension is the description. A file in `assets/` is never replaced: a name that is taken in that month's folder gets a number (`chart 2.png`), unless the file of that name already holds exactly the same bytes, in which case it is used as it is and nothing is written. A dropped file that is already inside the notes folder is linked where it is and not copied.
  - **What counts as an image** is decided by the file's first bytes, not by its name: PNG, JPEG, GIF, WebP, SVG, BMP, TIFF and ICO. Anything else is refused and named in a callout; HEIC and AVIF are among those, because the read view cannot draw them.
  - **Pasting.** In the edit view, `⌘V` with an image on the clipboard saves it and writes the link in place of the selection. Image files copied in Finder are added the same way. Anything else on the clipboard is pasted as text, as before; when the clipboard holds both text and an image, macOS and GPUI hand over the text, so the text is what is pasted.
  - **Dropping.** Image files dragged from Finder on to the sheet are added at the caret, each on a line of its own with a blank line between. While they are over the sheet it shows the drop ring (the design document, section 8). A file that is not an image is named in a callout and the rest are still added.
  - **By address.** Edit → Add Image from Address… (also in the palette) opens a small bar at the top right of the sheet, where the find bar goes. `↩` fetches the image once, saves it and writes the link at the caret; `esc` closes the bar. Only `http` and `https` addresses are fetched, the answer must be an image of one of the kinds above, and nothing over 25 MB is taken. A fetch that fails leaves the note alone, says why in a callout and keeps the bar open with the address in it.
  - **Only in the edit view.** There is no caret in the read view, so a drop or the address command there says "Images are added in the edit view" and adds nothing.
  - **The download** is made by the system's own loader, `NSURLSession`, through `objc2-foundation` (Zlib, Apache-2.0 or MIT), which the app already used for the Trash; no HTTP crate was added (section 5.1). The session keeps no cookies, no cache and no credentials. It runs off the main thread.
  - **Saving is atomic,** like a note's, and runs off the main thread. Nothing but the image goes into the notes folder.
- **Ordinary links and images when something moves.** Built in milestone 6. An address in `[text](path)` or `![alt](path)` is relative to the note it is in, so it breaks both when its target moves and when the note itself changes folder, which is how every image in `assets/` is linked. When a note or a folder is renamed or moved in the app, those addresses are rewritten in the same pass as the wiki links and by the same rules: in every note that pointed at what moved, and in the moved note itself. Only the path is replaced; a heading after `#`, a title in quotes, angle brackets round the address and an omitted `.md` stay as written, and a space in the new path is written as `%20` unless the address is in angle brackets. A renamed folder takes the images in it along. Web addresses, links by reference (`[text][ref]`), addresses inside code, and paths that leave the notes folder are not touched. Nothing is rewritten for a move made outside the app.
- **Diagrams.** A fenced code block marked `mermaid` is drawn as a diagram in the read view, in the note's theme colours, in place of the code. In the source style of the editor it stays as source; in the inline style it is drawn unless the caret is in it. Since milestone 9 a diagram shows Save while the pointer is over it, which writes it as an SVG file, and so does an image alone in its paragraph, which saves a copy of its file; drawn code has Copy and Edit in a title bar. A diagram that does not parse shows its source with the error beneath it. Clicking a diagram opens it larger. Rendering happens on this Mac with no browser and no network access (section 5.6).
- **Export.** HTML as a single self-contained file with the app's styling. PDF with the same appearance. Diagrams are included in both as drawings, not as code. As built in milestone 6:
  - **The commands.** File → Export as Web Page… and Export as PDF…, both also in the palette. Neither has a key. Each exports the open note as it stands in the editor, saved or not, and asks where with the macOS save panel, which starts in Downloads the first time and after that in the folder last exported to in that run. The file is named after the note's file. A name typed without its extension is given it, and in that case an existing file of that name is not replaced, because the panel never asked about it.
  - **The web page** is one file that needs nothing else and asks for nothing: its style sheet is inside it, images from the notes folder are inside it as data, diagrams are inline SVG, and there is no script. A content security policy in the page forbids everything but its own styles and those images. It uses the read view's type scale and the 640-point measure in the export theme's colours (the design document, section 11), with code coloured by the same highlighter and the same four syntax colours as the read view.
  - **What is left out or changed.** Front matter is not shown. A link to another note, and a wiki link, become plain text, because the page stands alone and the note it pointed at is not with it; links to the web and links to a heading of the same note still work. Raw HTML in a note is shown as text, apart from simple marking tags such as `<kbd>` and `<sub>`. An image on the web is never fetched: it becomes a link showing its description. An image that cannot be read, or is over 20 MB, shows its description. A diagram that does not parse shows its source and the error, as in the read view.
  - **The PDF** is that same page, printed to a file by the system's web view (section 5.1), on the paper size macOS has as its default, with 48-point margins. The page is printed at 78% so that the 640-point measure fits A4 between those margins; on US Letter the lines are a little longer. Text can be selected, links to the web and footnote links work, and every page is the theme's sheet colour from edge to edge. A heading or a short lead-in line is kept on the same page as the code, table, diagram or image it introduces, and a code block, a table, an image, a diagram, a quote and a list item are not split across pages unless they are taller than one.
  - **Afterwards** a callout says where the file is, with a Show in Finder button. If anything was left out it is a warning that says what: "1 image could not be read and shows its description; 1 image on the web was not fetched and is a link; 1 diagram could not be drawn and shows its source."
  - **Off the main thread.** Writing the page, reading the images and drawing the diagrams run in the background. The web view has to be driven from the main thread, which it does not hold: the app asks it every tenth of a second whether it has finished. One PDF is made at a time.
  - **Nothing is written to the notes folder.** A PDF is printed into `~/Library/Caches/Russ.MD/exports/` and moved to where it was asked for when it is finished; the working files are removed.

### 3.8 Search

- `⌘K` opens a palette: type to jump to a note by title (fuzzy), or run a command.
- `⌘⇧F` searches the text of every note and shows matching lines with the hit highlighted.
- `⌘F` finds within the current note.

As built in milestone 5:

- **The palette** opens over the window. With nothing typed it lists the six notes edited most recently, then the commands. What is typed is matched against note titles and command names: the typed characters must appear in order, not necessarily together (`prki` finds "Project kickoff"), and a match scores more at the start of the name, at the start of a word and in an unbroken run. Up to eight notes are shown, and whichever of the two groups has the better first match comes first. `↑` and `↓` move, `↩` opens the note or runs the command, `Esc` clears what is typed and then closes, and a click outside closes. A command is the same named action its menu item and key send, and its key is shown beside it. The commands listed are New Note, New Folder, Go to Today, Previous Day, Next Day, Previous Week, Next Week, Show All Notes, Show Inbox, Search All Notes, Find in Note, Switch Between Edit and Read, Quick Capture, Move Note to Trash, Settings…, Close Window and Quit Russ.MD.
- **Search** takes over the note list's column: `⌘⇧F` turns the field at its top into the search field and the list into the results. A note is found when it holds every word typed, in its text or its title, in any order and whatever the case; words in double quotes stay together. Notes whose title matched come first, and after that the newest edit. Each note shows its title, its folder and up to three matching lines with the match in weight 600, and says how many more lines there are; the list stops at 200 notes. `↓` and `↑` move through the lines and show each one on the sheet, scrolled to and marked, with the keyboard still in the field; `↩` or a click opens it and puts the keyboard in the note. `Esc`, or the cross in the field, ends the search and brings the note list back. With no search on, the field is as the mockup draws it and a click on it opens the palette.
- **Find in note** is a small bar at the top right of the sheet. Every match in the note is marked as it is typed, whatever its case, in the edit view and in the read view, and the bar says which one is current ("2 of 5"). `↩` or `⌘G` goes to the next and `⇧↩` or `⇧⌘G` to the one before, going round at the ends; `Esc` closes the bar. In the read view the matches are found in the note's source and marked where that text is drawn; a match inside a wiki link marks the whole link.
- **Tags** (decision 31, section 3.13): `#tag` in the search matches the notes with that tag, and the palette lists the tags whose names match what is typed.
- **The index** behind all three is the text of every note, held in memory and nowhere else: nothing is written to the notes folder or to a cache. It is built off the main thread after each read of the notes folder, reading only the notes that changed, so the app is on today's note before it is ready and a search typed in that moment says "Reading the notes…". The same index tells which notes may link to a renamed note, and is what the MCP server's search will be built from (section 5.7).

### 3.9 Keyboard

| Shortcut | Action |
|----------|--------|
| `⌘N` | New note in the current folder, or in `Inbox` when no folder is selected |
| `⌘⇧N` | New folder at the top of the notes folder. New Folder on a folder's context menu makes one inside it |
| `⌘⌫` | Move the open note to the Trash, when the editor does not have the keyboard |
| `⌘T` | Today's note |
| `↩` | Start the note, on a day that has none |
| `⌘W` | Close the window. The app keeps running |
| `⌘E` | Toggle edit / read |
| `⌘K` | Jump to note or command |
| `⌘⇧F` | Search all notes |
| `⌘F` | Find in note |
| `⌘G` / `⇧⌘G` | Next / previous match |
| `⌥↩` | Follow the wiki link at the caret. A `⌘` click follows the one clicked |
| `⌘L` | Toggle task on current line |
| `⌘B` / `⌘I` | Bold / italic |
| `⌘⌥←` / `⌘⌥→` | Previous / next day |
| `⌘+` / `⌘−` / `⌘0` | Make the note's text bigger, smaller, or its usual size. The size is the setting in Settings → Editor |
| `⌘\` | Show or hide sidebar |
| `⌘⇧\` | Focus mode: the sheet alone, and back |
| `⌘,` | Settings |
| `⌃⌘F` | Full screen for the main window, and back |
| `⌘M` | Minimise the window in front |
| `⌘H` / `⌥⌘H` | Hide Russ.MD / hide the other apps |
| `⌘Q` | Quit |
| Global, configurable | Open capture panel |
| Global, configurable | Bring up today's note |

Milestone 6's commands have no key: Add Image from Address…, Export as Web Page… and Export as PDF… are in the Edit and File menus and in the palette. Pasting an image is `⌘V`, as for text. Nor do milestone 9's: Strikethrough, Code and Link are in the Format menu and the palette. In the inline style every key in the table does what it does in the source style, because the same editor has the keyboard; up and down, page up and page down, `⌘←` and `⌘→` and the same with shift move by the rows as they are drawn, and page up and page down move nine tenths of the view.

The menu bar holds every one of these, and follows what macOS expects of an app (checked item by item in milestone 8). The app's own menu has About Russ.MD, Settings…, Services, Hide Russ.MD, Hide Others, Show All and Quit Russ.MD. File, Edit, Format, View and Go hold the app's commands; View ends with Enter Full Screen. The Window menu has Minimise and Zoom, and macOS lists the open windows under them; while the main window is closed the menu has an item that opens it again. An item that needs something typed before it does anything ends in an ellipsis, an item that shows or hides something is named for what it would do next, and an item whose command nothing in the window in front would answer is dimmed. About shows the panel macOS gives every app, which reads the name, version, icon and copyright line from the bundle. There is no Help menu, because the app has no help to show yet.

### 3.10 AI access

The notes folder can be opened to AI assistants, so that an assistant can answer from the notes and keep what it learns in them. This is done with the Model Context Protocol (MCP), which Claude Desktop, Claude Code, Cursor, VS Code and most other assistants support.

**What ships.** A small program, `russmd-mcp`, inside the app bundle. An assistant starts it when it needs it and talks to it over standard input and output. It works on the notes folder directly, so it works whether or not Russ.MD is open; when the app is open, anything an assistant writes appears at once, the same way a change from a sync client does. It opens no network port and sends nothing anywhere itself.

```mermaid
sequenceDiagram
    actor User
    participant A as Assistant
    participant S as russmd-mcp
    participant F as Notes folder
    participant R as Russ.MD
    User->>A: What did I agree with Sam?
    A->>S: search_notes
    S->>F: read
    S-->>A: matching lines, with paths
    A->>S: read_note
    S-->>A: the note's text
    A-->>User: The answer, naming the note it came from
    User->>A: Remember that the start moved to the 8th
    A->>S: append_to_daily
    S->>F: atomic write
    F-->>R: the file watcher sees the change
    R-->>User: The entry appears in today's note
```

**Turning it on.** AI access is off until it is turned on in Settings → AI access. That pane has:

- An access level:

  | Level | The assistant can |
  |-------|-------------------|
  | Read only | Search, list and read notes |
  | Read and add (the default once on) | The above, plus create notes and append to existing ones. It cannot change or remove anything already written. |
  | Full editing | The above, plus replace text, tick tasks, and move or rename notes |

  No level lets an assistant delete a note.
- Private folders: folders the server never lists, searches or reads, whatever the level.
- A Connect button for Claude Desktop and one for Claude Code. Neither acts at the click: the pane shows the change first, with a second button under it that makes it and a Cancel that puts it away. For Claude Desktop the change is an entry added to `~/Library/Application Support/Claude/claude_desktop_config.json`, with everything else in the file kept and a copy of the file as it was kept in the app's own folder. For Claude Code it is `claude mcp add` at user scope, shown as the command that will be run. Disconnect takes the entry out again the same way. For anything else there is a configuration snippet to copy.
- A plain statement of what this means: anything an assistant reads from the notes is sent to that assistant's provider.
- An activity list: every change an assistant has made, with the time, the assistant's name and a link to the note.

Section 3.12 describes the pane as built.

**What an assistant can do.** The server offers fourteen tools. The names and arguments below are final, as built in milestone 7; `list_tags` was added with tags on 20 December 2026. An argument in brackets may be left out.

| Tool | Level | Arguments | What it does |
|------|-------|-----------|--------------|
| `search_notes` | Read | `query`, [`folder`], [`since`], [`until`], [`limit`], [`cursor`] | Search over titles and text. Every word must be in a note for it to match, and a phrase in double quotes is kept together. A word written as a tag, `#work`, matches only the notes with that tag or one nested under it. Notes whose title matches come first, then the most recently changed. Returns paths, titles and up to three matching lines a note, a page at a time. Can be limited to a folder and to a range of dates. |
| `read_note` | Read | `path`, [`from_line`], [`to_line`], [`heading`] | The text of a note, a range of its lines or the section under one heading, with the note's version, which `replace_text` asks for. A long note comes 60,000 characters at a time, with the line to go on from. |
| `list_notes` | Read | [`folder`], [`recursive`], [`sort`], [`limit`], [`cursor`] | Notes in a folder, or all of them, with titles and dates. The most recently changed come first unless sorted by title. |
| `list_folders` | Read | [`limit`], [`cursor`] | Every folder, with how many notes each holds. |
| `list_tags` | Read | [`limit`], [`cursor`] | Every tag the notes have (section 3.13), with how many notes have each; a nested tag counts for the tag above it too. |
| `get_daily_note` | Read | [`date`], [`until`] | A day's note by date, today's when none is given, or the notes for a range of days. |
| `get_backlinks` | Read | `path`, [`limit`], [`cursor`] | Notes that link to a given note, with the line each link is on, and the notes it links to. |
| `list_tasks` | Read | [`path`], [`folder`], [`status`], [`limit`], [`cursor`] | Open or done checkbox items, or both, in one note, one folder or everywhere. |
| `append_to_daily` | Add | `text` | Adds a timestamped entry to today's note, making the note if there is none, in the form of a quick capture entry with the assistant's name after the time ("Entries are signed", below). |
| `create_note` | Add | `title`, [`text`], [`folder`] | A new note with a title and text, in a named folder or the assistant's own folder. Folders that are not there are made. A note is never replaced: if the name is taken, a number is added to it. |
| `append_to_note` | Add | `path`, `text`, [`heading`] | Adds text to the end of a note or of one heading's section. |
| `replace_text` | Full | `path`, `old_text`, `new_text`, `version`, [`preview`] | Replaces one exact passage with another. The passage must occur exactly once, and the note must not have changed since the assistant read it, which the version says. With `preview` it shows the change without making it. Front matter cannot be changed. |
| `set_task` | Full | `path`, `task`, `done`, [`line`] | Ticks or unticks one checkbox item, named by its text as `list_tasks` gives it, and by its line when two items read the same. |
| `move_note` | Full | `path`, [`to_folder`], [`new_title`] | Moves a note, gives it a new title, or both. A new title rewrites the title line and renames the file to match. Wiki links and image links are fixed, as they are in the app. A daily note cannot be given another title. |

A path is always written from the top of the notes folder, with `/` between its parts, such as `Work/Projects/Project kickoff.md`. A date is written `2026-12-19`. A tool that lists returns a page and a `next_cursor` to ask for the next. One call adds at most 1 MiB of text. A tool above the level in force is not offered at all, and is refused if it is called anyway. A refusal is an ordinary tool result marked as an error, in words an assistant can pass on, such as "move_note is not allowed: it needs the access level "Full editing", and the user has set "Read and add"".

**Using it as a memory.** Three conventions make the folder work as an assistant's long-term memory without inventing a new format:

- **An `AI/` folder** (the name is a setting) is where an assistant creates notes when it is not told where to put them: one note per subject, with a clear title, linked to related notes with wiki links. They are ordinary notes and can be read, edited, moved or thrown away like any other.
- **An instructions note**, `AI/Instructions.md`. Its text is handed to every assistant when it connects. This is where the user says, in their own words, how the notes are organised and how they want them used: what belongs in the daily note, what should be remembered, what to leave alone. The app creates it with sensible starting text when AI access is turned on and the note is not there, and never replaces one that is. No tool can change it, at any level: `append_to_note`, `replace_text`, `set_task` and `move_note` all refuse it, and `create_note` and `move_note` cannot put another note in its place. It is the user's voice to every assistant that connects, and an assistant that could write to it could tell every later one what to do. The server hands over at most 16 KiB of it.
- **Entries are signed.** An entry an assistant adds to the daily note is headed with the time and the assistant's name, for example `## 14:32 · Claude`, so it is always clear who wrote what.

**Search quality.** The first version uses the same ranked keyword search as the app, which is fast, needs nothing downloaded and is predictable. Search by meaning (finding a note about "holiday plans" from a question about "the trip in June") needs an embedding model on the Mac. It is planned as a later addition, chosen once there is real use to judge it against.

**Safety.** These are requirements, not aspirations:

- The server reads and writes only inside the notes folder. Each path is fully resolved, symbolic links included, and then compared with the folder one path component at a time; anything outside is refused. Comparing paths as text is not enough: the reference filesystem server had two vulnerabilities of exactly this kind in 2025. Private folders are refused the same way.
- Hidden files and folders (names starting with a dot, such as `.git` or `.obsidian`) are never listed, read or written, whatever the capitalisation.
- The access level is enforced by the server on every call. It does not rely on the assistant behaving. The server has no setting of its own and takes none from the command line that could turn access on or widen it: it reads the settings file before every call, and with the file missing or unreadable, access is off.
- Writes use the same atomic save and the same conflict rule as the app (section 3.6). Front matter is never modified.
- Tools are marked as read-only or as making changes, so that assistants which ask before making changes can do so.
- Results are capped in size and paged, so one call cannot pull the whole folder.
- Private folders are taken out of what the server knows before anything is read from them, so search, backlinks and task lists cannot hold a word of theirs. When a note is moved, links to it inside a private folder are left as they are: fixing them would mean reading and writing there.
- Note text is data. The server never acts on anything written in a note. An assistant might, which is why the default level cannot alter or remove existing text, why nothing can be deleted, and why every change is listed.

### 3.11 Spelling and writing tools

```mermaid
flowchart LR
    editor["Editor and capture panel"]
    checker["macOS spell checker<br/>languages and learned words"]
    ax["macOS Accessibility"]
    tool["LanguageTool, Grammarly<br/>and similar tools"]
    editor -- "prose" --> checker
    checker -- "misspelled words, guesses" --> editor
    editor -- "text, selection, where a range is" --> ax
    ax --> tool
    tool -- "a correction" --> ax
    ax -- "replace the text" --> editor
```

**Spell checking** is the app's own, and is in the first version (decision 22).

- It uses macOS's spell checker, so it follows the languages and the learned words the user already has across their Mac. A word learned in Russ.MD is learned everywhere, and the other way round.
- Misspelled words are underlined as you type, in the editor and in the capture panel. The word still being typed is left alone until the caret moves off it.
- A right-click on an underlined word offers the checker's guesses, Learn Spelling and Ignore Spelling. Ignoring holds for that note until the app quits, as in other Mac apps.
- It checks prose only: not fenced or inline code, URLs, wiki link targets, front matter or the markdown marks themselves.
- It can be turned off in Settings (Editor, "Check spelling while typing").
- As built in milestone 2, in the editor. Three things about the macOS checker are worth knowing. It decides the language by itself when the user's Mac is set to identify languages automatically, so a misspelling that happens to be a word in another language it knows can pass. Learn Spelling adds the word to the user's own dictionary for every app, as the first point says. And it is asked about whole lines in the background, so an underline appears a moment after the caret leaves a word, not on the key press.
- As built in milestone 4, in the capture panel. It is the same checker, the same cache of what it has said and the same rule about prose, behind the same setting. The panel's text area is GPUI Kit's `Textarea`, which draws the underlines itself from what the checker tells it; the app gives it the theme's misspelling colour. The right-click menu has the guesses, Learn Spelling and Ignore Spelling, then Cut, Copy, Paste and Select All. A word ignored in the panel is ignored there until the app quits, whichever capture it is in.
- Not in the first version: autocorrect as you type, and the system's text replacements (System Settings, Keyboard, Text Replacements). Both come with the system text view, which GPUI does not use. The read view is not checked, since it cannot be edited.

**Writing tools** are other people's apps, and working with them is a goal that is tested, not a promise (decision 23).

- LanguageTool for Desktop, Grammarly and tools like them read and correct text in other apps through the macOS Accessibility permission. For that the editor has to expose its text, its selection and where a range of text is on screen, and has to accept a replacement.
- GPUI and GPUI Kit expose part of this today. What is there and what is missing is in section 5.8.
- Whether a tool attaches to an app it has not been told about is the tool's choice. LanguageTool's documentation lists the apps it supports by name and does not say what it needs from one that is not listed.
- The test is made with LanguageTool for Desktop: do its underlines appear in the editor and the capture panel, and does accepting a correction change the text? If not, section 7 says what follows.
- Tried by the user on 19 December 2026, in the editor, with the bare program that `cargo run --release` builds: it did not work. Which way it failed (nothing appearing, underlines in the wrong place, or a correction not changing the text) was not said. The user's view is that the check needs a proper signed app: a bare program has no bundle, no bundle identifier and no signature, which is what macOS and a tool of this kind know an app by. So the result says only that an unbundled, unsigned program is not a fair test. It says nothing yet about what the editor exposes through Accessibility. The check is repeated when there is a signed `Russ.MD.app` (milestone 8).

### 3.12 Settings

Settings is a window of its own, opened with `⌘,` or from the app menu (Russ.MD → Settings…) and closed with `⌘W`. From milestone 8 the Settings row at the foot of the sidebar opens it too (decision 30). Asking for it again brings the open one forward. Every change is applied at once to every open window and written at once to the settings file; nothing needs a restart and there is no Apply button (decision 24).

Six panes are built. A pane is added when the thing it controls exists, so the window never shows an empty one.

**General**

- Built in milestone 8, first in the list, for what the app does when it starts and where the daily notes are.
- "When Russ.MD opens" holds two switches. "Reopen the last note" is off by default (section 3.2).
- "Open at login" is the other. macOS keeps the list of what opens at login, and the user can change it in System Settings → General → Login Items without the app hearing of it, so there is no key for this in the settings file: the switch shows what macOS says, asked when the window opens, each time it comes forward and after every change. Turning it on registers the app with `SMAppService.mainApp`, the ServiceManagement interface Apple gives for this since macOS 13 (GPUI Kit needs macOS 15, so every Mac that runs the app has it); turning it off takes the registration away. Where macOS has the app registered but waits for the user to allow it, the row says so and offers a button that opens Login Items. Where macOS refuses, the row gives its reason. Only the installed app registers itself: a release build running from an app bundle. A development build, or a program run from a build folder, never asks macOS for anything here, and its switch is unavailable and says why. The framework expects the app to be code signed.
- "Daily notes" holds the folder's name, a text field. Its caption names today's note as the setting has it, and says that a new name renames and moves nothing. A name that cannot be used is refused with the reason (section 3.2).

**Appearance**

- The theme picker shows every theme the app has as a small drawing in that theme's own colours. It is built from the app's list of themes, so a theme added to the list appears in the picker with nothing else to do. Since milestone 8 the list is Paper Light and Paper Dark, the thirteen bundled themes of section 4.1 (nine dark, four light), and any theme file in the themes folder.
- "Follow the system" is a switch, on by default. On, there are two choices, a theme for when macOS is light and one for when it is dark, each offering the themes of that kind. Off, there is one choice from all of them. With the whole set the two choices are one above the other; they were side by side while there was one theme of each kind.
- "Your own themes", added in milestone 8, is the themes folder: a button that opens it, and under it any file in it that could not be used, with the reason (section 4.1).
- The accent is a row of the seven swatches (section 4.1), shown as the theme in use draws them. It applies to the Paper themes. Under a theme that brings its own accent the row is dimmed and says so.
- An Exports group, added in milestone 6, holds one switch: "Export in the current theme", off by default. Off, a web page or a PDF is exported in Paper Light whatever theme the app is in; on, in the theme in use, with its accent. It is in Appearance because it is a choice of theme, and export has no pane of its own.
- A Window group holds what the window is made of. It has one setting so far, Glass: a slider from 50% to 100% in steps of 5, with its value beside it and a Reset button that puts it back to 70%. Dragging it changes the main window as it moves. 100% is a solid window. With macOS Reduce Transparency on, the window is solid whatever the slider says, and the slider says so and cannot be moved. Further appearance settings are expected and are added to this group as rows (decision 25).

**Editor**

- An Editing group, first in the pane, was added in milestone 9 with one setting, "Editor style": two segments, Source and Inline (experimental), Source by default (section 5.2). Choosing one changes the open note at once. Its key in the settings file is `editor_style`, `source` or `inline`.
- Built in milestone 2 with one group, Spelling, and one setting in it: "Check spelling while typing", a switch, on by default. Off, the underlines go and the context menu loses its guesses, Learn Spelling and Ignore Spelling.
- Font, size and line width (section 4.1) were listed for this pane in milestone 2 and were built in milestone 8, as a Text group above Spelling. Font is one of the three families macOS ships, System, Serif or Monospaced, for the body of a note in both views; headings stay in the serif and code in the monospace. Size is the body of the read view in whole points, 13 to 22, 16 by default, and everything else in a note keeps its proportion to it. Line width is the widest the note's column grows, 480 to 960 points, 640 by default. Size and line width are sliders with their value beside them and a Reset button each. Each applies as it is changed. View → Make Text Bigger, Make Text Smaller and Actual Size (`⌘+`, `⌘−`, `⌘0`) change the same size setting. The capture panel, the quick entry box and exports are not affected: an exported page keeps the design's type and measure. The design document has the detail (sections 6.1 and 7.10).

**Shortcuts**

- Built in milestone 4 with one group, "Anywhere on this Mac", and a row for each system-wide shortcut: "Quick capture" and "Show today's note".
- Each row shows the shortcut in key glyphs on a button. A click on it starts recording: the next key press with `⌃` or `⌥` in it, or a function key, becomes the shortcut. `⌫` turns the shortcut off, and `esc`, or the window losing the keyboard, leaves it as it was. While one is being recorded both shortcuts are released, so that pressing the present one is heard by Settings and not acted on.
- A key press that cannot be used says why in the row and goes on recording: one without `⌃` or `⌥`, or the other row's shortcut.
- Reset puts a shortcut back to its default and is unavailable when it is already there.
- A shortcut macOS refused is marked in its row: "In use by another app, or by another copy of Russ.MD".
- Launch at login was listed beside these in section 3.3. It was built in milestone 8 and is in General, with the other things the app does when it starts.
- A second group, "Menu bar", holds the setting that follows from decision 27: "Show Russ.MD in the menu bar", a switch, on by default. Off, the icon goes at once; the shortcuts and the capture panel are unaffected. It is here because no pane is given to capture and this one already holds the ways in to it. Built in milestone 4, with the line "A click opens a quick entry box. A right click shows a menu" under its name. The box's own "Open in Russ.MD after saving" is kept in the same file and is changed in the box, not here.

**Notes folder**

- The folder's full path, which can be selected and copied, and how many notes and folders are in it. The count comes from the same reading of the folder as the sidebar, so it follows changes made outside the app.
- Reveal in Finder, and Change…, which offers the same choice as first run: the locations found on this Mac, then "Choose…" for any folder (section 3.4). The main window switches to the new folder at once.
- Changing the folder never moves or copies notes, and the pane says so. The notes in the old folder stay where they are.
- Where the app keeps its own files: the settings in Application Support and the cache in Caches, each with its path and Reveal in Finder, and a line saying that nothing of the app's is stored in the notes folder. A folder that has not been created yet says so, and has nothing to reveal.

**AI access**

Built in milestone 7, last in the list. It holds everything section 3.10 gives the user, in six groups, top to bottom. Nothing in it needs the app to be restarted, and nothing needs an assistant to be connected again: the server reads the settings before every call.

- Assistants: the switch "Let AI assistants use your notes", off by default, and under it the statement that anything an assistant reads is sent to that assistant's provider and that Russ.MD itself sends nothing anywhere. Turning it on makes the instructions note if it is not there.
- What an assistant can do: the three levels, one chosen, each with a line saying what it adds. Read and add is the default. Under them: no level lets an assistant delete a note, and a notes folder kept in a sync service with version history, or in git, lets a change be undone (section 7).
- Private folders: every folder in the notes folder with a switch. A folder inside a private one is shown as private with it and is changed there. A private folder that is no longer in the notes folder stays listed, so that it can be let go. The assistant's own folder is not listed: it is where assistants write.
- The assistant's folder: its name, `AI` by default, and the instructions note with a button that opens it in the main window, or makes it when it is not there. A new name changes where an assistant puts a note from then on. It renames nothing and makes nothing: the folder already there keeps its name and its notes, and the pane says that the instructions note is not there yet under the new name. A name that would leave the notes folder or hide the folder is refused with the reason, and so is one with `#`, `|`, `[` or `]` in it (section 3.5); a name saved before those were refused is still read as it is.
- Connect: a row each for Claude Desktop and Claude Code, saying whether it is connected, and a row for any other assistant with the configuration to copy. Connect, Disconnect and Repair each show the change first, under the row, with two buttons below it: one that repeats what will be done, Connect or Disconnect, and Cancel. Nothing is written and nothing is run until that second button is pressed, and while a change is waiting the rows' own buttons are unavailable. For Claude Desktop what is shown is the entry that will be merged into its configuration file, with the file's path, and that a copy of the file as it is now is kept. For Claude Code it is the command that will be run. A client that is not on this Mac says so and has nothing to press. An entry that starts another copy of the server, as one left by an app that has since been moved would, is said to do so and offered Repair. After a change the row says what the user has to do for it to take effect: quit Claude Desktop and open it again; Claude Code has it from its next session.
- Changes made by assistants: the latest 30, newest first, each with the time, the assistant's name, what it did and the note, which opens in the main window when clicked. A change an assistant makes while the pane is open appears within a few seconds.

Connect writes the full path of the `russmd-mcp` that sits beside the app. The app does not need to be running for an assistant to use the notes.

**Panes still to come**

| Pane | Holds | Arrives with |
|------|-------|--------------|
| Whatever is left | The update check, if the app is to have one beside `brew upgrade` (section 10 and decision 29: an open question for the user, and not built) | Not decided |

Every setting that had been waiting for a pane now has one: exporting in the current theme went to Appearance in milestone 6, and the name of the `AI/` folder to AI access in milestone 7.

**The settings file** is `settings.json` in `~/Library/Application Support/Russ.MD/`: one flat JSON object, written atomically, read and written only through `core`. Keys a version does not know are ignored and missing keys take their defaults, so the file survives upgrades in both directions, and the MCP server can read the notes folder from it without any of the app's code (section 5.7).

```json
{
  "notes_folder": "/Users/someone/Documents/Russ.MD",
  "follow_system": true,
  "theme": "paper-light",
  "light_theme": "paper-light",
  "dark_theme": "paper-dark",
  "accent": "ink-blue",
  "glass_opacity": 70,
  "spell_check": true,
  "capture_hotkey": "ctrl+alt+space",
  "today_hotkey": "ctrl+alt+t",
  "menu_bar_icon": true,
  "open_after_quick_entry": false,
  "export_in_current_theme": false,
  "ai_access": false,
  "ai_access_level": "add",
  "ai_private_folders": [],
  "ai_folder": "AI",
  "show_calendar": false,
  "editor_font": "system",
  "editor_text_size": 16,
  "editor_line_width": 640,
  "daily_folder": "Daily",
  "reopen_last_note": false,
  "editor_style": "source"
}
```

A shortcut is written as its modifiers and its key joined with `+`; an empty string means it is turned off, and one that cannot be read falls back to the default. A setting that names a theme the app does not have, because a newer version wrote it or because the theme's file has been taken out of the themes folder, falls back to the first theme of the right kind and is left as it is in the file. `glass_opacity` is a whole number of percent; a value outside 50 to 100, which only a hand-edited file can hold, is treated as the nearest end of the range.

**The window's layout** is kept apart from the settings, in `window.json` in the same folder: where the main window was and how big, the widths of the sidebar and the note list, which of the two are on show, and which of them leaving focus mode brings back. It is apart because it changes with every drag of a divider and the MCP server has no use for it. It is written a moment after the last change and when the app quits. The window opens where it was only if enough of that place is on a display that is there now; otherwise it opens in the middle of the screen at the reference size, as on a first launch. A file that cannot be read is reported on standard error and the defaults are used. A full-screen or zoomed window is not remembered as such: the place it would go back to is.

**The pinned notes** are `pins.json` beside it: for each notes folder the app has been pointed at, the pinned notes as paths inside that folder, so that choosing another notes folder and coming back loses nothing. It is written a moment after a change and when the app quits, and read once at launch; a file that cannot be read is reported on standard error and nothing is pinned.

**The last note** is `last-note.json` beside them: the notes folder and the path of the note inside it that was last on the sheet, for "Reopen the last note" (section 3.2). It is written, off the main thread, each time another note is opened, and read once at launch when the setting is on. A file that cannot be read is reported on standard error and the app opens on today's note.

`show_calendar` is whether the month calendar at the foot of the sidebar is expanded (section 3.2); the Calendar row and View → Show Calendar change it.

`editor_font` is `system`, `serif` or `mono`; anything else is read as `system`. `editor_text_size` is a whole number of points and `editor_line_width` a number of points; a value outside 13 to 22, or 480 to 960, which only a hand-edited file can hold, is treated as the nearest end of the range. `daily_folder` is one folder name, read by the app and by the MCP server; one that cannot be used is read as `Daily`. `editor_style`, from milestone 9, is `source` or `inline`; anything else is read as `source` and left as it is in the file.

The four `ai_` keys are the whole of what the MCP server is allowed (section 3.10), and the server reads them from this file and from nowhere else. `ai_access_level` is `read`, `add` or `full`. `ai_private_folders` holds paths written from the top of the notes folder, such as `Work/Clients`. `ai_folder` is one folder name; one that cannot be used, which only a hand-edited file can hold, is read as `AI`. A file the server cannot read, or a level it does not know, means access is off, so a damaged file never gives an assistant more than the user chose.

**Development builds** keep their settings in `Russ.MD Dev`, beside the real folder, and refuse to be pointed at the real one. So a development build can neither read the installed app's notes folder nor write a sample folder into its settings. The options that apply to one run (`--notes`, `--theme`, `--glass`, `--now`, `--no-hotkeys`, `--clients-home`) are held apart from the settings and are never written to the file; choosing a folder or a theme in Settings replaces the option for the rest of that run and saves the choice, not the option.

A development build also never looks at an assistant's real configuration. It looks for Claude Desktop's file and for Claude Code under a `clients` folder inside its own settings folder, where there is normally nothing, so both are shown as not found. `--clients-home <folder>` names a folder to stand in for the home folder: the configuration files are looked for under it, laid out as they are under a real home, and the only `claude` command that is ever run is one at `.local/bin/claude` inside it. That is how the Connect buttons are tested. Only a release build with no such option reads and changes the real files, and then only when the second button, under the change it has shown, is pressed. When a run was given `--data-dir` or `--notes`, the entry Connect writes passes the same to the server, so an assistant connected from a test run is given the test folder.

### 3.13 Tags

Decision 31. A tag is a second way to find notes beside the folders, written in the notes themselves, as Bear has it. Nothing about tags is stored anywhere but in the notes.

**What is a tag.** `core::tags` settles it, with tests for each case:

- `#` and a name, written at the start of a line, after white space or `(`, or straight after an emphasis mark (`**#design**`). A name is letters and digits in any script, `_`, `-` and `/`. A `/` nests one tag in another: `#work/clients` is the tag `clients` under `work`. The name ends at the first other character; a `/` at its end, or a second `/` in a row, is not part of it.
- A name needs at least one letter, so `#123`, which is usually an issue or a number, is not a tag. `#fff` is, as it is in other notes apps; a colour that should not be a tag is written in code, `` `#fff` ``.
- Not a tag: a heading's own marks (a space follows them), anything in code, inline code, maths or HTML, a link's text or address, a wiki link (`[[Note#Heading]]`), an image, a `#` inside a word or a web address (`C#`, `page#section`), and a `#` after a backslash.
- A tag with spaces, which Bear writes `#two words#`, is not read. It would make ordinary text ambiguous, and other markdown tools do not read it.
- Two tags that differ only in case are one tag, shown as it was first written.
- Tags in a note's YAML front matter count too: `tags: [a, b]`, a list of `- a` lines under `tags:`, or names after `tags:` separated by commas or spaces, with quotes and a leading `#` taken off. The key may also be `tag`. Front matter is read and never written, so a tag is added in the app by writing `#tag` in the text. A tag written in a note's front matter is drawn as a chip, in a row of its own (below).

**Where tags are shown.**

- In the read view and the inline style a tag is a chip: the name on the field tint, in the secondary colour, its `#` in the muted colour, a little smaller than the text around it and on the same baseline. The two views draw it with the same code, so it looks the same in both. A click on a chip lists the tag's notes. The chip uses no accent: section 5.5 of the design document lists where the accent goes, and a tag is not one of them.
- A note's front matter is not drawn in the read view or the inline style. In its place, above the title, are its tags as one row of chips, each once, in the order written, which a click lists as any chip does. A note whose front matter has no tags shows nothing there. Its other keys are not shown, as an exported page leaves them out (section 3.7). In the inline style the front matter shows its YAML as written while the caret is in it, and `↑` from the first line of the body goes into it. This was asked for by the user on 20 December 2026, before the first release: the option they chose for tags was "#tags and front matter tags drawn as chips", and when asked whether to release without it, "Fix it first".
- In the source style a tag is written as it is, in the secondary colour, and front matter as it is written.
- Spelling does not check a tag.
- The sidebar lists the tags under the folders, in a section headed Tags that is there only when a note has a tag. Each row has a `#` icon, the tag's name and how many notes have it or a tag nested under it. A nested tag is a row under its parent, shown when the parent is opened with its chevron, as a folder's folders are. A click on a row lists the notes with that tag, or a tag nested under it, in the note list, as a click on a folder lists its notes; the row is then selected as a folder's would be. A tag no note has any longer leaves the list, and if it was selected the list goes back to all notes.
- A new note made while a tag's notes are listed goes to `Inbox`, and the list shows `Inbox`, since a new note has no tags.

**Finding by tag.** The search (`⌘⇧F`) takes a tag as a word: `#work` matches only the notes with that tag or one nested under it, in their text or their front matter, and not a note that has the word "work" without the tag. With other words, a note must have the tag and the words. With only tags, the lines shown are those where the tag is written. A plain word still finds a tag's letters. The palette (`⌘K`) has a Tags group once something is typed, first when what is typed starts with `#`; choosing a tag lists its notes.

**What does the work.** The tags of each note are read when its text is read for the index (section 3.8), off the main thread, and the list of every tag with its count is worked out there too. They are held in memory with the index and written nowhere, so the notes folder holds only the notes. The read view is given each tag as a link of its own (`russmd-tag:`), in the same way as wiki links, and draws the text of that link as a chip; a click on it is a click on a link, so the read view and the inline style share one path to `ShowTag`, the named action that a sidebar row and a palette row send too. The front matter is given to it as one line of the same links, ended by a blank line, or as a single line break when it has no tags, so that the place where the text after it begins never also stands for the front matter's start (`core::reading::prepare`). The inline style draws the same line from the same text.

**For assistants.** `search_notes` takes `#tag` as the app's search does, and `list_tags` lists the tags with their counts (section 3.10). The MCP server builds its index from a scan with the private folders already taken out, so a tag that only a private note has is never listed or found.

**Left out.** Renaming or removing a tag across notes is not built (section 1). Adding a tag from a menu, and offering tags as one is typed after `#`, are not built either: a tag is added by typing it.

## 4. Look and feel

"Modern and slick" is a requirement, so it gets its own acceptance list:

- Selectable colour themes (section 4.1).
- A frosted window with one solid surface, the note. Glass is for navigation; paper is for content.
- Restrained accent. Selection, hover and the active row are a neutral tint of the text colour. The accent appears only on the caret, links, ticked checkboxes, today in the week strip, the selected sidebar icon, and as a wash behind selected text and find-in-note matches in the note (the design document, section 5.5; the last two confirmed by the user on 19 December 2026). A selected row is still neutral. Dates, counts and other icons are neutral.
- Serif titles and headings (New York, the system serif) over a sans-serif body.
- A proportional font for prose (the system font by default) and a monospaced font for code. Font, size and line width are settings, built in milestone 8 (section 3.12); their defaults are the design's values.
- Generous line height and paragraph spacing; a reading column capped at 640 points.
- Short, subtle animations only where they explain a change: panels collapsing, the capture panel appearing. Nothing decorative.
- No toolbar of formatting buttons. Formatting is by typing markdown or by shortcut.
- Native conventions: standard menus, standard shortcuts, full-screen and split-view behaviour, a proper app icon.

Performance targets, on this Mac, with 5,000 notes in the folder:

- Launch to a typeable note in about half a second. Indexing continues in the background.
- Capture panel visible within 100 ms of the hotkey.
- No dropped frames while typing or scrolling in a 10,000-line note.

### 4.1 Colour themes

- The app ships its own light and dark theme, designed for the chosen direction, plus the themes people already use in their editor and terminal: Dracula, Nord, Tokyo Night, One Dark, Catppuccin (Mocha and Latte), Gruvbox (dark and light), Solarized (dark and light), Monokai, and GitHub (dark and light).
- Settings has a theme picker that shows each theme as a small drawing in its own colours; choosing one changes the open windows at once, which is the preview. "Follow the system" pairs one light theme with one dark theme and switches between them with macOS (section 3.12).
- Settings also has an accent picker for the Paper themes, shown as a row of swatches: ink blue (default), petrol, forest, ochre, plum, graphite (no colour) and red. Each accent has a light and a dark value so it keeps its contrast in both. The IDE themes use their own accent.
- A theme is a small file: background, panel, text, muted text and accent colours, plus the syntax colours for code blocks and markdown marks. Every other colour in the interface (hairlines, selection, hover, the capture panel) is derived from those, so a theme cannot leave part of the window unstyled. The mockup works this way already, with nine colours per theme.
- Themes are JSON files: dropping one into the app's themes folder adds it to the picker, so a favourite theme that is not bundled can be ported in a few minutes. Built in milestone 8:
  - The folder is `themes` inside the folder the app keeps its settings in (`~/Library/Application Support/Russ.MD/themes/`), never the notes folder. Settings → Appearance has an Open Folder button that makes it if it is not there, with a short text file in it that sets out the format.
  - A theme file holds a `colours` object with the nine colours, each as `#rrggbb`: `bg`, `panel`, `fg`, `muted`, `accent`, `keyword`, `function`, `type` and `string`. It may also hold a `name`, which is what the picker shows, and an `appearance`, `light` or `dark`. Without a name the file's name is shown, and without an appearance a theme with a dark `bg` is a dark theme. `colors` is read as well as `colours`, and anything else in the file is ignored.
  - The file's name without `.json` is the theme's id, which is what the settings file holds. A file with the name of a theme the app already has is not used, so the meaning of a saved setting never changes.
  - The folder is read at launch, when Settings opens and each time the Settings window comes forward; there is no watcher. A file that cannot be used is left out and named in Settings with the reason. If the file of the theme in use is taken away, a Paper theme is used in its place (Paper Light or Paper Dark as the choice was for a light or a dark macOS, and with "Follow the system" off whichever matches macOS at the time) and the setting is left as it is, so the theme comes back with its file.
  - The thirteen bundled themes are files of exactly this kind, in `crates/core/themes/`, compiled into the app and read by the same code. Paper Light and Paper Dark stay in code, because their accent is the accent setting; every theme from a file brings its own accent.
- The theme applies to the whole window, the capture panel and the menu bar's quick entry box. Exported HTML and PDF use Paper Light whatever theme is in use, with a setting to export in the current theme (the design document, section 11). This line said until 19 December 2026 that the theme applied to exports as well; the design document is the more specific of the two and is followed.
- GPUI Kit has a JSON theme system that can watch a folder. Milestone 0 found that the published crates bundle only a default light and a default dark theme, so every theme in the list above is ours to write, from the values in section 5.6 of the design document. Its format can carry the nine colours (a `colors` map and a `highlight.syntax` map), so the choice in milestone 1 was between writing GPUI Kit theme files and keeping a nine-colour set of our own that fills in GPUI Kit's theme. Milestone 1 took the second, which is how the design derives everything from nine colours: `core` holds the nine colours and the arithmetic for the derived set, with no GPUI in it, and the app copies the result into GPUI Kit's theme so that the Kit components it uses (the editor, scrollbars) match. Paper Light and Paper Dark are built in. Reading themes from JSON files came in milestone 8, with the rest of the bundled set; the picker itself was built in milestone 1. The files are in a format of our own, the nine colours and nothing else, and not GPUI Kit's theme format: a GPUI Kit theme file names some eighty colours, and the point of this design is that a theme cannot set them one by one.

### 4.2 The design

The design is locked. It is called Paper Glass and is specified in the [design document](design.md): window anatomy, surfaces, the colour system, every theme's values, the type scale, each component, states, motion and accessibility.

The clickable reference is [`mockups/paper-glass.html`](mockups/paper-glass.html). It has a working edit/read toggle, checkboxes, capture panel, theme picker and accent swatches. Where the design document and the mockup disagree, the mockup wins.

Three earlier directions (Paper, Graphite and Daylight) were explored and removed once the choice was made. They are in the repository history at commit `023f4d4`, and the design document's last section records what was taken from each.

To view the mockup, open the file in a browser, or serve the folder with `python3 -m http.server 4173 --bind 127.0.0.1 --directory docs/development/mockups` and open <http://localhost:4173/paper-glass.html>.

## 5. Technical approach

### 5.1 Stack

Versions were checked on crates.io on 19 December 2026. Section 11 lists the sources.

| Area | Choice | Notes |
|------|--------|-------|
| Language | Rust, latest stable (1.100 is installed) | GPUI tracks the latest stable compiler and promises no minimum version. |
| UI framework | `gpui` 0.3.0 with `gpui_platform` 0.3.0 | Apache-2.0, from crates.io. GPUI now has its own repository (`zed-industries/gpui`), separate from Zed. Still pre-1.0, so minor versions can break. |
| Components | `gpui-kit` 1.0.0 (Longbridge; formerly `gpui-component`) | Apache-2.0. Pins `gpui =0.3.0` and re-exports it, so one dependency brings the matched set. Reached 1.0 on 14 December 2026, so it is new. Used wherever it meets the bar; replaced piece by piece where it does not. |
| Window shell | Plain GPUI elements and GPUI's `list` for the sidebar, folder tree and note list; GPUI Kit `Settings` for the Settings window (section 3.12); `Resizable` and `Menu` where they are needed later | Changed in milestone 1. The mockup fixes every row's padding, radius and indent, and GPUI Kit's `Sidebar` and `Tree` bring their own. The window has a transparent native title bar with the traffic lights moved over the sidebar, so `TitleBar` is not used either. The note list is virtualised by GPUI's `list`. |
| Theme | Nine colours of our own in `core`, copied into GPUI Kit's `Theme` | Changed in milestone 1 (section 4.1). The app watches the window's appearance to follow macOS light and dark. GPUI Kit ships only its two defaults, so our own pair and the common IDE themes are written by us. |
| Source editor | GPUI Kit `Editor`, styled with its text decorations | Confirmed in milestone 0: it soft-wraps prose and stays under half a millisecond a frame on a 10,000-line note. The `Textarea` fallback is not needed. See section 5.2. |
| Spell checking | `NSSpellChecker`, through `objc2-app-kit` 0.3.2, behind GPUI Kit's `SpellChecker` trait | Zlib, Apache-2.0 or MIT. Already in the tree through GPUI Kit, with the `NSSpellChecker` bindings on. GPUI Kit ships the trait (`misspelled_words`, `guesses`, `learn`) and the Correct and Learn actions but no checker: its only implementation is a test double. The trait is asked for the whole text, on the main thread, each time the text changes, so ours answers from a cache and checks only the lines that changed, off the main thread, so that a long note does not stall typing. GPUI Kit draws the underlines itself in its single-line and text-area inputs but not in `Editor`, so in the note editor they are one of our own decoration layers. Built this way in milestone 2: the lines go to the checker's own background request, and the cache, the choice of what to underline and the word under the caret are in `core`, tested without a window. See section 3.11. |
| Trash, and strings for the checker | `objc2-foundation` 0.3.2 and `block2` 0.6.2 | Both MIT. Added as direct dependencies in milestone 2; both were already in the lock file through `objc2-app-kit`, so no new crate arrived. `objc2-foundation` gives `NSFileManager`'s move to the Trash, used from `core`, and the strings and ranges the spell checker speaks in. `block2` is needed for the callback the checker's background request answers through. |
| Read view | GPUI Kit `TextView::markdown`, the one in `gpui_kit::base::text` | Confirmed in milestone 0: headings, lists, block quotes, links, GitHub tables, task lists with a toggle callback, code blocks, front matter, strikethrough and footnotes. Local images are resolved through its `image_source` function, with no cache wrapper. A block plugin can replace a fenced code block with our own element. The `base` `TextView` is the one that takes a font family per heading level. Built in milestone 3 in its scrolling form, which lays out only the blocks on screen, with three block plugins of our own: diagrams, second-level headings and the space below the note. |
| Markdown parsing in `core` | `pulldown-cmark`; and `markdown` 1.0.0 for what the read view is given | `pulldown-cmark` is for titles, link rewriting, the search index and HTML export, and gives byte offsets for every element. Milestone 5 made it a direct dependency of `core`, `pulldown-cmark` 0.13.6 (MIT), pinned exactly with its default features off: it is how a wiki link is told from `[[...]]` in code, in an HTML block or in the front matter. It was already in the lock file through GPUI Kit, so no crate arrived. Added in milestone 3: where `core` has to agree with the read view about what is a task or a diagram, it reads the note with `markdown` (MIT), the parser `TextView` itself uses, at the version GPUI Kit locks and with the same options. A second parser could disagree on an edge and tick the wrong line. The crate was already in the lock file through GPUI Kit. |
| Code highlighting | Tree-sitter, through GPUI Kit's opt-in `tree-sitter` feature | Languages are enabled one by one. Milestone 3 turned on Bash, CSS, Go, HTML, JavaScript, Python, Rust, SQL, Swift, TOML, TypeScript and YAML; JSON comes with the feature itself. The grammars are MIT or Apache-2.0. The colours are the theme's four syntax tokens, given to the Kit as a highlight theme; a block in any other language is shown in `fg`. |
| File watching | `notify` 9.0.1 (FSEvents on macOS) | CC0-1.0. GPUI Kit already depends on it. The app waits for 150 ms of quiet after a change, then reads the folder again off the main thread. |
| Dates | `jiff` 1.1.1 | Unlicense or MIT. Already in the tree through GPUI Kit. Local dates for the week strip, the daily note names and the relative dates in the note list. |
| Global hotkeys | `global-hotkey` 0.11.0 | MIT or Apache-2.0. GPUI has no hotkey or status item support of its own. In milestone 0 both default shortcuts registered from inside GPUI's `run` callback; events are passed through a channel to a GPUI foreground task. Added to the app in milestone 4, pinned exactly, for the two system-wide shortcuts of section 3.3. It brought three crates into the lock file and upgraded none: itself, `keyboard-types` 0.8.3 and `crossbeam-channel` 0.5.17 (both MIT or Apache-2.0), with `windows-sys` 0.59.0 listed for Windows and not built here. It names keys by their position on a US keyboard. A physical key press still has to be tried by a person. |
| Capture panel window | GPUI's `WindowKind::PopUp` | On macOS this is a non-activating `NSPanel` at pop-up level that joins all Spaces and can sit beside full-screen windows. Confirmed on the live window in milestone 0; no native shim was needed. GPUI cannot hide and re-show a window, so the panel is re-created each time (37 to 49 ms to the first frame in a debug build). Built in milestone 4 with no title bar, so its rounded corners, edge and shadow are the ones macOS gives such a panel (the design document, section 7.8). |
| Menu bar icon | `NSStatusItem`, through `objc2-app-kit` 0.3.2 and `objc2` 0.6.5; `kurbo` 0.13.2 for the icon's drawing | GPUI has no status item of its own. `objc2-app-kit` (Zlib, Apache-2.0 or MIT) is already a direct dependency and already has the status bar bindings on. `objc2` (MIT) is added as a direct dependency, pinned exactly at the version already in the lock file, for the small Objective-C object that receives the icon's click and the menu's choices; no crate is added to the lock file and none changes version. Nothing here needs Xcode. As built, a second crate became a direct dependency in the same way: `kurbo` (Apache-2.0 or MIT), already locked at 0.13.2 through GPUI Kit's SVG renderer, reads the path data of `assets/brand/mark.svg`, so the icon is drawn from the mark's own file and not from a copy of its numbers; AppKit then fills the paths in a template image. The click is passed through a channel to a GPUI foreground task, as a hotkey press is, and ends in a named action. `tray-icon`, the Tauri project's crate, was the alternative and would have added several crates for what is three calls. |
| Jump-to palette | GPUI Kit `Command` for the panel, ranking of our own in `core::rank` | `Command` matches by substring only, so its own filter is off and fuzzy ranking is ours. The plan first named `nucleo` for the ranking. `nucleo` is MPL-2.0 and would have been a dependency of our own choosing, which decision 19 does not cover: it accepts MPL-2.0 only where a chosen dependency brings it in. So milestone 5 wrote the ranking in `core`: the usual dynamic programme, with its tests. It ranks 3,000 titles in 0.2 ms and 10,000 in 0.6 ms in a release build. |
| Full-text search | In-memory, over a cache of note text | Notes are small; a scan of a few thousand should take milliseconds. Quiet.md (section 5.5) searches this way. `tantivy` 0.27 is the upgrade if it stops being enough. Built in milestone 5 as `core::index`, with no new dependency. Measured in a release build on generated notes: 3,000 notes (5 MB) are indexed in about 40 ms and searched in 0.5 to 4 ms; 10,000 notes (16 MB) in about 130 ms and 1 to 3 ms. The numbers are with the milestone 5 notes in section 6. |
| Link completion and following in the editor | GPUI Kit's editor hooks: its completion provider and its definition provider, which speak `lsp-types` 0.97.0 | MIT. The editor offers completions and follows a `⌘` click through the two traits it has for language servers, and their arguments and answers are `lsp-types` values. Milestone 5 made `lsp-types` a direct dependency of the app, pinned exactly at the version GPUI Kit already locks, so no crate arrived. No language server is involved: the two providers are the app's own and answer from the index. |
| Diagrams | `merman` 0.13.0 | MIT or Apache-2.0. A Mermaid parser, layout engine and renderer in Rust that needs no browser or JavaScript. It follows Mermaid 13 and covers 35 diagram families. Zed moved its markdown preview to it in May 2026. It can return an SVG, a list of drawing commands for a native canvas, or a PNG. The ELK layout features bring in EPL-2.0 code and stay off. With default features alone it refuses some ordinary Mermaid syntax, so its optional `parity-svg` feature, which adds no crates, is turned on (decision 20). Three of its dependencies are MPL-2.0 (decision 19). Added to `core` in milestone 3; `cargo tree` shows no ELK crate, and every crate it brought is MIT, Apache-2.0 or both, apart from those three. See section 5.6. |
| Fonts | The system families by their private names | GPUI does not resolve "New York". The system serif is `.AppleSystemUIFontSerif` and the system sans-serif is `.SystemUIFont`. Found in milestone 0. The system monospace is `.AppleSystemUIFontMonospaced`, used for code in the read view from milestone 3. Diagram labels are the exception: they are set by `resvg`, which finds fonts by family name and does not know the private names, so they are in Helvetica Neue, the body font's fallback in the design. |
| MCP server | `rmcp` 3.16.0, the official Rust MCP SDK | Apache-2.0. Implements the current MCP specification (2026-07-28) and stays compatible with clients on 2025-11-25. It runs on Tokio, which is one reason the server is its own program and not part of the app. See section 5.7. A dependency of `crates/mcp` alone since milestone 7, pinned exactly, with its default features off and two on: `server` and `transport-io`. So there is no HTTP, no client side and no macros in the build; the tools' descriptions and argument schemas are written by hand. In a hand run and in the protocol tests it answered clients on 2024-11-05, 2025-11-25 and 2026-07-28. It added three crates to the lock file: itself, `tokio-macros` 2.7.2 (MIT) and `unicode-normalization` 0.1.26 (MIT or Apache-2.0, with the Unicode-3.0 licence for its tables). |
| The server's runtime | `tokio` 1.54.2 | MIT. Named by `crates/mcp` only, with four features: `rt`, `io-std`, `sync` and `time`. The version is the one already in the lock file through GPUI Kit's tree, so nothing was upgraded; it is still not built into the app (`cargo tree -p russmd-app -i tokio` prints nothing), and `core` does not name it. |
| Another program's configuration | `serde_json` 1.0.157, already in use, with its `preserve_order` feature turned on in milestone 7 | MIT or Apache-2.0. With the feature, a JSON object keeps its keys in the order they were read, so that Claude Desktop's configuration file is written back with its entries where they were (section 5.7). It uses `indexmap`, which was already in the lock file. The settings file is unaffected: it is written from a struct. |
| Adding an image by its address | `NSURLSession`, through `objc2-foundation` 0.3.2, with `block2` 0.6.2 and `objc2` 0.6.5 | Zlib, Apache-2.0 or MIT (`objc2-foundation`), MIT (`block2`, `objc2`). Built in milestone 6. All three were already direct dependencies or in the lock file; `core` gained `objc2` and `block2` as direct dependencies for macOS, pinned at the locked versions, and no crate arrived. The system's loader was chosen over an HTTP crate such as `ureq` or `reqwest` because it adds nothing to the tree, uses the certificates and proxies macOS is set up with, and keeps Tokio out of `core`. The session is an ephemeral one. |
| HTML export | A writer of our own in `core::export`, over `pulldown-cmark` | Built in milestone 6, with no new dependency. The page has to carry its images and diagrams inside it, turn links to notes into text and colour code with the app's highlighter, so it is written directly from the parser's events and not with the parser's own HTML output. The highlighter is the app's (GPUI Kit's Tree-sitter one), handed to `core` behind a small trait so that `core` still does not depend on GPUI. |
| PDF export | The exported HTML printed to a file by an off-screen `WKWebView`, through `objc2-web-kit` 0.3.2; then CoreGraphics for the paper colour | `objc2-web-kit` is Zlib, Apache-2.0 or MIT, and is the one crate milestone 6 added to the lock file. It is pinned exactly, with its default features off and only the web view, its configuration and its print operation turned on. WebKit, AppKit and CoreGraphics are part of macOS; nothing here needs Xcode. As built: the page is loaded with JavaScript off, and the view's print operation (`printOperationWithPrintInfo:`) is run with the save-to-file disposition and no panels, which is what cuts the note into pages of the paper's size; WebKit's "make a PDF of this view" gives one page as tall as the note. WebKit paints nothing in a printed page's margins, so `core::paper` then makes the finished file from the printed one: each page filled with the sheet colour from edge to edge, the printed page drawn over it, and the links written again. That step calls CoreGraphics and CoreFoundation directly, through declarations of our own, so it adds no crate. WebKit lays a printed page out at the paper's width whatever scale the print settings ask for, so the scale that fits the measure to the paper is in the page's own print style sheet. |
| Opening at login | `SMAppService.mainApp`, through `objc2-service-management` 0.3.2 | Zlib, Apache-2.0 or MIT, from the same project and at the same version as `objc2-app-kit`; the one crate milestone 8's settings added to the lock file. Pinned exactly, with its default features off and only the service object turned on. ServiceManagement is part of macOS, and `SMAppService` is there from macOS 13. The alternative was to send the four messages by hand through `objc2`, which adds nothing to the lock file; the generated bindings were taken because registering is the one call that cannot be tried on the Mac the app is built on, so its types had better not be ours. Built in milestone 8: `core::login` says what the system's answer means and is tested without a system; the app's `login_item` makes the calls, off the main thread, and only from a release build inside an app bundle. |
| Packaging | A hand-built `.app` bundle and `Info.plist`, following GPUI Kit's packaging guide: `scripts/bundle.sh`, and no bundling tool | Built in milestone 8b. Signed with `codesign`, with the hardened runtime and no entitlements, then notarised with `notarytool` and stapled with `stapler`, none of which needs Xcode ([`release.md`](release.md)). |
| Building on GitHub | Two workflows: a signed build started by hand, and a release started by a version tag. `actions/checkout`, `actions/cache`, `actions/upload-artifact` and `actions/download-artifact`, each pinned to a commit, and the `gh` command on the runner. The checks run on this Mac before a push, not on GitHub | All four are GitHub's own and MIT, so no workflow runs third-party code. `Swatinem/rust-cache` was passed over because it is LGPL-3.0, and `softprops/action-gh-release`, which Token Use uses, because `gh` does the same. Built in milestone 8b; the signed build ran on 20 December 2026, and the release has not run. A third workflow that ran the checks on every push was removed that day at the user's request ([`release.md`](release.md), section 4). |

Zed's own `editor` and `markdown` crates are deliberately not used: both are GPL-3.0-or-later, unpublished, and depend on Zed's internals. Everything in the table is permissively licensed. A few crates further down the dependency tree are MPL-2.0, which is accepted for unmodified use (decision 19); GPL, AGPL and EPL code is not.

### 5.2 The editor, and the inline option

The editor was where most of the risk sat. GPUI has no built-in text editing widget, and GPUI Kit offers two:

- `Editor` is a source-code editor: styled ranges, Tree-sitter highlighting, find and replace, completion hooks (useful for `[[`), and it is described as stable at 200,000 lines. Milestone 0 confirmed that it soft-wraps long lines by default and that it is comfortable with prose in a proportional font.
- `Textarea` is a plain multi-line field: it soft-wraps, but has no highlighting or styled ranges.

So the plan is staged:

1. **Styled source** (milestone 2). `Editor` with our own text decorations: marks dimmed, heading lines bold, done tasks struck through, wiki links in the accent. All text is one size. This is the default "edit" half of the toggle. The decorations are computed by scanning the note. Milestone 0 measured that under a millisecond for 10,000 lines; the scan milestone 2 built, which also finds the prose for the spell checker, takes 0.09 ms on the 800-line sample note and 1.7 ms on a 10,268-line test note dense with marks, in an optimised build. Tree-sitter's markdown highlighting is not used, because it colours heading text and stops marks from being dimmed. One thing the design first asked for cannot be done: a decoration cannot change the font, so fenced code cannot be monospaced in the source view. In the first version it is in the body font on the code background (decision 21, and the design document, section 6.3); the inline editor in stage 3 is where it becomes monospaced.
2. **Read view** (milestone 3). `TextView`, fully rendered, not editable apart from checkboxes.
3. **Inline** (milestone 9, behind a setting marked experimental). Bear-style: headings at their real size, syntax characters hidden except in the block being edited, images and checkboxes drawn in place. `Editor` cannot do this (its display map hides whole rows only, and every row is one height). Both open-source GPUI apps that format markdown as you type, Quiet.md and Velotype, built their own editor on GPUI's text layout: about 42,000 and 35,000 lines, tests excluded. Milestone 0 found a shorter route. GPUI Kit has a public module, `gpui_kit::base::text::editor_host`, that renders the same block tree as `TextView` for an editor that lives outside the library and returns the geometry of each piece of text; caret, selection, input method and undo are then ours, and layout and painting are not. On that route the estimate is 6,000 to 10,000 lines plus 2,500 to 4,000 of tests, against 25,000 to 35,000 from scratch. Two choices keep it small: the markdown source stays the document, so nothing is serialised and the author's formatting cannot be lost; and syntax is revealed for the whole block the caret is in, not for a span. The module is new and no application was found that uses it, so the milestone starts by proving one paragraph end to end (typing, caret, selection, input method) before the rest is committed. The proof was made on 20 December 2026 and held, and the style was built the same day (the notes on milestone 9 at the end of section 6). As built, it is a second front end on the state of the source view's `Editor`, which stays in the tree out of sight and keeps the keyboard, so typing, undo, the clipboard, autosave and spelling are the source view's own; the inline view adds the drawing, the caret and the selection, the mouse, the moves that depend on its layout, and the place of the text for an input method. That made it smaller than the estimate, about 5,500 lines with its tests. It has one limit the source view has not: it parses the whole note again on every key, so typing in a very long note is slow (section 7). [`spikes.md`](spikes.md) has the breakdown.

The setting is "Editor style: Source / Inline (experimental)", with Source the default. The toggle to the read view works with either.

### 5.3 Structure

```mermaid
flowchart TB
    subgraph clients["AI assistants"]
        cd["Claude Desktop"]
        cc["Claude Code"]
        other["Cursor, VS Code and others"]
    end
    subgraph bundle["Russ.MD.app"]
        app["crates/app<br/>the GPUI window"]
        mcp["crates/mcp<br/>russmd-mcp"]
        core["crates/core<br/>vault, notes, index, markdown, diagrams, export, access rules"]
        app --> core
        mcp --> core
    end
    folder[("Notes folder<br/>plain markdown files")]
    state[("Application Support<br/>settings, window layout, pins, last note, activity list, configuration backups")]
    config[("The assistants' own configuration")]
    sync["Sync clients and other editors"]
    clients -- "MCP over standard input and output" --> mcp
    core -- "atomic writes, file watching" --> folder
    core --> state
    app -- "Connect, after showing the change" --> config
    config -. "says which program to start" .-> clients
    sync --- folder
```

A Cargo workspace with three crates. Everything that is not UI lives in `core`, so it can be tested without a window and shared by the app and the MCP server:

```
russ-md/
├── Cargo.toml
├── .github/workflows/     `signed-build.yml`, started by hand, which builds, signs and notarises the app, and `release.yml`, started by a version tag, which runs it and publishes the GitHub Release and the cask (docs/development/release.md)
├── crates/
│   ├── core/              no GPUI dependency
│   │   ├── library        folder scanning: the folder tree and the note list; a note still in the cloud is listed unread (built)
│   │   ├── cloud          telling a note a sync client has not downloaded, from its flags (built)
│   │   ├── watch          file watching (built)
│   │   ├── locations      cloud folder detection for the first-run choice (built)
│   │   ├── fs             atomic writes, and moving a finished file into place (built)
│   │   ├── text           byte order marks and line endings, kept as found (built)
│   │   ├── vault          saving, conflict copies, and making, renaming, moving and deleting notes and folders, a folder into another included (built)
│   │   ├── trash          the macOS Trash (built)
│   │   ├── stray          the temporary files a save that was cut short leaves in the notes folder: telling them, and moving them to the Trash (built)
│   │   ├── note           titles and snippets, filenames from titles (built)
│   │   ├── dates          weeks, months for the sidebar calendar, daily note names, relative dates, a clock that can be started elsewhere (built)
│   │   ├── daily          the daily note's path in the folder the settings name and its heading, making it once, adding a capture to it or to Inbox (built)
│   │   ├── shortcut       a system-wide shortcut: reading one, its glyphs, which are allowed (built)
│   │   ├── draft          the capture panel's unsent text, kept beside the settings (built)
│   │   ├── theme, colour  the list of themes, bundled and from the themes folder, the nine colours and the derived set (built)
│   │   ├── theme_file     a theme as a JSON file of nine colours (built)
│   │   ├── themes/        the thirteen bundled themes, one file each, compiled in
│   │   ├── markdown       the scan behind the edit view's styles, which ranges are prose, and which lines are code or front matter (built)
│   │   ├── formatting     what `⌘L`, `⌘B`, `⌘I`, Strikethrough, Code and Link change in the source (built)
│   │   ├── inline         the inline style's text logic: the proof's text and selection, where a drawn character is in the markdown, where Edit on code puts the caret, the text no drawn block covers, UTF-16 counting (built)
│   │   ├── links          wiki links: finding them, resolving one to a note, rewriting them on a rename, the note a missing one makes; ordinary links and images fixed on a rename or a move (built)
│   │   ├── reading        what the read view is given, the character a ticked checkbox changes, where a link or an image leads (built)
│   │   ├── spelling       what the checker found, line by line, and what to underline (built)
│   │   ├── diagram        Mermaid rendering in the theme's colours, and its cache (built)
│   │   ├── index          the text of every note in memory: search, titles, which notes may link to a note (built)
│   │   ├── rank           fuzzy ranking for the palette and for what is offered after `[[` (built)
│   │   ├── tags           what is a tag and what is not, in a note's text and its front matter, nested tags, and a tag typed in a search (built)
│   │   ├── images         images added to a note: kinds, names, saving into `assets/`, the link that is written (built)
│   │   ├── fetch          fetching one image from its address, with the system's loader (built)
│   │   ├── export         a note as one self-contained web page, which is also what a PDF is printed from (built)
│   │   ├── paper          a printed PDF given the theme's paper colour on every page, with its links kept (built)
│   │   ├── access         what an assistant may reach: the three levels, the notes-folder boundary, private folders (built)
│   │   ├── passage        a note's text as an assistant works on it: its version, lines, sections, tasks, adding and exact replacement (built)
│   │   ├── assistant      the assistant's folder, the instructions note and its starting text, the name an entry is signed with (built)
│   │   ├── activity       the list of changes assistants have made, kept beside the settings (built)
│   │   ├── clients        Claude Desktop and Claude Code: where each keeps its configuration, the change Connect makes, the copy kept, the snippet (built)
│   │   ├── layout         the window's frame, the column widths and their limits, which columns are on show: `window.json` (built)
│   │   ├── pins           the pinned notes of each notes folder, and what a move, a rename and the Trash do to them: `pins.json` (built)
│   │   ├── resume         the note that was last on the sheet, for opening on it again: `last-note.json` (built)
│   │   ├── login          what macOS's answer about opening at login means, whether a program is in an app bundle, and whether macOS runs that bundle from a temporary place (built)
│   │   ├── error          the error type, which carries the path that failed (built)
│   │   └── settings       load, save, defaults, which theme is in use (built)
│   ├── mcp/               the `russmd-mcp` program: `core` plus `rmcp` and Tokio, no GPUI
│   │   ├── main           the command line, and standard output kept for the protocol (built)
│   │   ├── server         the protocol: what the server says of itself, listing and calling tools, telling a client when the list changes (built)
│   │   ├── vault          the settings read before every call, the folder as an assistant may see it, the instructions handed over (built)
│   │   ├── tools          the list of tools with their levels and schemas, and the check every call passes through (built)
│   │   │   ├── read       the eight tools that read (built)
│   │   │   ├── add        the three that add (built)
│   │   │   └── edit       the three that change what is there (built)
│   │   └── tests/protocol the built program driven over standard input and output, as a client drives it (built)
│   └── app/               GPUI
│       ├── main           start-up (built)
│       ├── menu_bar       the menu bar's menus, renamed as what they show or hide changes, and what is put right in them through AppKit (built)
│       ├── layout         the window's layout in use, saved a moment after it changes (built)
│       ├── pins           the pinned notes in use, saved the same way (built)
│       ├── main_window    the one main window: showing it, bringing it back, closing it (built)
│       ├── inline_proof   milestone 9's proof: one editable paragraph in a window of its own, in `driver` builds only (built)
│       ├── actions        every named action and its key binding, and the handlers of those that change the app as a whole (built)
│       ├── session        the settings in use and the options for one run; saves each change (built)
│       ├── shell          first run or the workspace (built)
│       ├── first_run      the folder choice (built)
│       ├── folder_choice  the rows of that choice, shared with Settings (built)
│       ├── workspace      the three-column window; the sidebar and note list are in it for now (built)
│       │   ├── calendar   the foot of the sidebar: the Calendar row, its month and the Settings row (built)
│       │   ├── columns    the widths of the sidebar and the note list, their dividers, hiding them, focus mode (built)
│       │   ├── pinning    the pinned group in the note list, pinning and unpinning, pins following a move (built)
│       │   ├── formatting `⌘L`, `⌘B`, `⌘I`, Strikethrough, Code and Link in the editor (built)
│       │   ├── cloud      reading the folder without fetching it, and fetching a note when it is opened (built)
│       │   ├── daily      today's note, the days either side, the week strip, midnight, a capture into the open note (built)
│       │   ├── editing    the open note: styles, autosave, title renames, outside changes, conflicts, spelling (built)
│       │   ├── inline     the inline style: the note drawn block by block, the caret, the selection and the mouse, the link popover, the formatting bar, the list after `[[`, the text's place for an input method (built)
│       │   ├── reading    the rendered note on the sheet: making it off the main thread, ticks, links, the enlarged diagram, Edit on drawn code (built)
│       │   ├── organise   new, move and Trash for notes and folders, moving a folder, and their context menus (built)
│       │   ├── palette    the `⌘K` palette: notes and commands (built)
│       │   ├── search     full-text search in the note list's column (built)
│       │   ├── finding    find in note, in both views, and going to a line or a heading of a note (built)
│       │   ├── linking    wiki links in the window: what is offered after `[[`, following, making, rewriting on a rename (built)
│       │   ├── images     pasting, dropping and adding an image by its address, and the address bar (built)
│       │   └── exporting  the two export commands: the save panel, making the file, the callout that says where it is; Copy on drawn code, and Save on a diagram and an image (built)
│       ├── callout        the card that says a save failed or a note changed underneath (built)
│       ├── document       the open note's file, and the work on it that runs off the main thread (built)
│       ├── menus          native context menus (built)
│       ├── spelling       the macOS spell checker behind GPUI Kit's trait (built)
│       ├── reader         the type scale, the plugins and the code title bar that the read view and the inline style share: diagrams, an image alone in its paragraph, second-level headings (built)
│       ├── code_tokens    the read view's highlighter, handed to `core` to colour code in an export (built)
│       ├── pdf            printing a page to a PDF with the system's web view (built)
│       ├── capture        the floating capture panel, and the menu bar's quick entry box, which is the same view in a second form (built)
│       ├── status_item    the menu bar icon and its menu, made with AppKit's `NSStatusItem` (built)
│       ├── system         what macOS says about Reduce Transparency, Increase Contrast and Reduce Motion (built)
│       ├── motion         how long each change on screen lasts, whether it moves at all, and the tick of a ticked task (built)
│       ├── login_item     opening at login: asking macOS, registering the installed app with `SMAppService` (built)
│       ├── assets         the app's own icons, compiled in (built)
│       ├── hotkeys        the system-wide shortcuts: registering them, and saying when one is taken (built)
│       ├── ai_access      what the AI access pane shows and does: the clients' state, the change waiting to be confirmed, the activity list (built)
│       ├── settings_window  the Settings window: General, Appearance, Editor, Shortcuts, Notes folder and AI access (built)
│       └── theme          the theme as GPUI colours, and the font, size and column a note is set in (built)
├── assets/                the mark and the app icon artwork, in `brand/`. No fonts: the app uses the system's. The bundled themes are in `crates/core/themes/`, beside the code that reads them
├── tmp/                   scratch output for a person to look at, such as exports made while checking; ignored by git
├── packaging/             what goes into `Russ.MD.app` that is not a program: `Info.plist`, and `AppIcon.icns`, made from the artwork by `scripts/make-icon.sh`
├── scripts/               `sample-notes.sh`, which writes a sample notes folder under `target/`, and `many-notes.sh`, which writes a few thousand generated notes there for timing; `bundle.sh`, which assembles and signs `Russ.MD.app` under `target/`, `dmg.sh`, which packs it in a disk image with a checksum, `verify.sh`, which checks either, `notarise.sh`, which sends one to Apple's notary service, `ci-keychain.sh`, which makes and deletes the signing keychain on GitHub's runner and nowhere else, and `make-icon.sh`
├── spikes/                milestone 0's throwaway experiments, in a workspace of their own
└── docs/development/
```

- The vault, the index and settings are shared app-wide state. Views observe them and re-render when they change.
- All disk access and indexing run on GPUI's background executor; results are applied on the main thread.
- Everything a user can do is an action with a name, so the menu bar, key bindings and the command palette all drive the same code.

### 5.4 Testing

- `core` has unit tests against temporary folders: filename sanitising and clashes, heading-to-filename renames, wiki link resolution and rewriting, daily entry appends, conflict detection, the checkbox toggle, front matter being left untouched.
- The MCP server is tested through the protocol: `crates/mcp/tests/protocol.rs` starts the built `russmd-mcp` against a temporary folder and a temporary settings folder and speaks to it over standard input and output as a client would. Its twelve tests cover the handshake in three versions of the protocol, the instructions handed over, access off, the tools offered at each level, every tool answering, the boundary (steps up, absolute paths, hidden names, a link that leaves the folder, a private folder by name, in other letters and through a link), writes below the level they need, the signature on a daily entry, a change in settings reaching a client that is already connected, and that nothing but the protocol is written to standard output. The rules themselves are tested without the protocol, in `core` (`access`, `passage`, `clients`) and in each tool's module. The server takes `--data-dir`, `--notes` and `--now` for a test run; none of them can turn access on or raise the level, there is no option that could, and a test holds that `--level`, `--allow`, `--access`, `--full` and `--write` are each refused as no option at all.
- Views were to be tested with GPUI's test context where practical. None is so far: the app's own tests cover its logic, and the views are checked by running a `driver` build and reading its screenshots (the next point).
- GPUI Kit's `driver` feature lets a debug build be clicked, typed into and screenshotted from the command line without taking over the screen. `crates/app` has an optional `driver` feature for this. Its screenshots are rendered off screen and do not show the window blur. It cannot open a native menu, so a driver build does not show context menus: it prints the entries of the menu that would have opened to standard error and binds `⌃⌥⇧1` to `⌃⌥⇧9`, then `⌃⌥⇧A` to `⌃⌥⇧I`, to pick one, and `⌃⌥⇧0` to show one callout of each status. That code is compiled only with the `driver` feature.
- `scripts/sample-notes.sh` writes a sample notes folder under `target/`. The app takes `--notes`, `--data-dir`, `--theme`, `--glass` and `--settings` (open the Settings window at launch) for a single run. `--increase-contrast`, from milestone 8, draws a run as macOS Increase Contrast has it without the system setting being touched. Two more arrived in milestone 4. `--now 2026-12-19T23:59:40` starts the app's clock at that moment and lets it run on from there, which is how midnight is tried without waiting for it. `--clients-home <folder>`, from milestone 7, names a folder that stands in for the home folder when the app looks for AI assistants (section 3.12). `--no-hotkeys` leaves the system-wide shortcuts unregistered for that run, so a test build does not take them from the installed app or from another copy. A driver cannot press a system-wide key, so a driver build also binds `⌃⌥Space` and `⌃⌥T` inside the app to the same two actions, and `⌃⌥⇧W` to closing the main window and opening the capture panel two seconds later. A development build keeps its settings in a folder of its own and refuses the installed app's (section 3.12), so it never touches real notes or the real settings file. The first-run choice is tried with `HOME` pointed at a folder under `target/`. Nor can a driver click in the menu bar, so three more keys stand in for the icon: `⌃⌥⇧M` presses the real icon through the object that hears its clicks, `⌃⌥⇧Q` sends the action a click ends in, and `⌃⌥⇧N` prints the icon's menu for its entries to be picked like any other printed menu's. Milestone 6 added three more stand-ins, because a driver has no clipboard, cannot drag a file in from Finder and cannot answer a save panel: `⌃⌥⇧V` hands the editor's paste the image in the file named by `RUSSMD_DRIVER_PASTE`, as the clipboard would, without touching the real clipboard; `⌃⌥⇧D` drops the files named by `RUSSMD_DRIVER_DROP`, separated as a `PATH` is; and with `RUSSMD_DRIVER_EXPORT_DIR` set an export is saved into that folder under the note's name with no panel. All three are compiled only with the `driver` feature. A driver run keeps the app from becoming the active app unless `GPUI_KIT_DRIVER_FOREGROUND` is set, so it does not take the keyboard from whoever is using the Mac, though its windows are on their screen.
- A file cannot be made "not downloaded" by hand, and a test build is never pointed at a sync client's folder, so `core`'s scan takes the question as a function and its tests answer it themselves. A `driver` build of the app can be told the same way, from milestone 8: `RUSSMD_DRIVER_CLOUD` names note files, separated by `:`, to treat as not downloaded; `RUSSMD_DRIVER_CLOUD_DELAY` is how many milliseconds one takes to arrive when it is opened; and a note also named in `RUSSMD_DRIVER_CLOUD_FAIL` does not arrive. That code is compiled only with the `driver` feature.
- Two more stand-ins came with the settings of milestone 8, both compiled only with the `driver` feature. Opening at login can only really be changed by the installed, signed app, so `RUSSMD_DRIVER_LOGIN`, set to `off`, `on`, `approval`, `refuse` or `translocated` (the last added with milestone 9), stands in for what macOS would say, and the row in Settings can be seen in each state without registering anything. With `RUSSMD_DRIVER_NO_FINDER` set, the button that opens the themes folder makes the folder and says on standard error which folder it would open, and puts no Finder window on the desktop.
- Two more came with the motion of milestone 8, in `crates/app/src/motion.rs`. The driver draws a frame only when it is asked for one, so a change that lasts a tenth of a second is over before it can be looked at. `RUSSMD_DRIVER_SLOW_MOTION`, a whole number from 1 to 1000, multiplies every duration, so that the frames between the two ends of a change can be asked for; `RUSSMD_DRIVER_REDUCE_MOTION` makes the app move as it does with macOS Reduce Motion on, without the system setting being touched.
- Milestone 9 added three keys and two variables, all compiled only with the `driver` feature. `⌃⌥⇧I` opens the proof's window of one paragraph, `⌃⌥⇧J` sends it the messages a Pinyin input method, a dead key and the accent menu would send, and `⌃⌥⇧K` sends the same to the open note; `RUSSMD_DRIVER_COMPOSE_MS` sets the pause between them. With `RUSSMD_DRIVER_KEEP_CLIPBOARD` set, Copy on drawn code and Copy in the inline style leave the clipboard alone, and the second prints what it would have copied, so that a run does not overwrite what the person at the Mac has copied.
- The format check, clippy with warnings as errors and the tests are run on this Mac before every push (`AGENTS.md`). For part of 20 December 2026 a workflow also ran them on GitHub on every push that touched code; it was removed that day at the user's request, because each run used macOS runner time ([`release.md`](release.md), section 4). `scripts/verify.sh` checks an assembled `Russ.MD.app` or its disk image: how it is put together, both signatures, and that the two programs start and the server answers a client from inside the bundle; with `--notarised`, that it is signed with a Developer ID and that Apple has notarised it. [`release.md`](release.md) lists the checks.
- Every milestone ends with the app being launched and exercised by hand against a sample folder, with screenshots for the look-and-feel checks.

### 5.5 Existing apps to learn from

Three open-source apps are built on GPUI and overlap with this one. They are references for how problems were solved, and their licences allow reading and borrowing with attribution.

| App | Licence | Relevance |
|-----|---------|-----------|
| [Quiet.md](https://github.com/s1dashu/quiet-md) | MIT | The closest match: local-first notes as `.md` files in real folders, markdown that formats as you type, and a global quick-note shortcut on macOS. Uses GPUI 0.3.0 with its own editor, on a vendored copy of GPUI carrying about 96 patches, and ships as a signed, notarised disk image. Its global shortcut calls Carbon directly and its quick-note window is an ordinary window, so it is a model for delivering the event to GPUI and not for the panel. Worth installing before milestone 0, both as a benchmark for feel and to see where Russ.MD should differ (daily note, capture panel, read view, wiki links, export). |
| [Velotype](https://github.com/manyougz/velotype) | Apache-2.0 | A WYSIWYG markdown editor built as an editable block tree with a raw-source fallback. The reference for the inline option. |
| [MarkForge](https://github.com/rescenedev/markforge) | MIT according to its README; the repository has no licence file | GPUI plus GPUI Component, with a split editor and preview, live reload and a Finder-style sidebar. The reference for the stock-component route this plan starts on. |

### 5.6 Diagrams

```mermaid
flowchart LR
    src["mermaid code block"] --> cached{"Cached for this source and theme?"}
    cached -- Yes --> paint["Painted in the read view"]
    cached -- No --> render["merman, off the main thread"]
    render -- Parsed --> drawing["Drawing in theme colours"]
    drawing --> cache["Cache"]
    cache --> paint
    drawing --> export["Inline SVG in HTML and PDF export"]
    render -- "Parse error" --> err["The source, with the error beneath"]
```

- **Renderer.** `merman` turns Mermaid source into a drawing without leaving the process. This is preferred over running the official `mermaid.js` in a hidden web view because it is faster, works offline with nothing bundled, and gives the app the drawing to paint itself. Milestone 0 measured 0.2 to 1.2 ms per diagram.
- **Getting it on screen.** Settled in milestone 0: the SVG goes to GPUI as an image, and GPUI's `resvg` rasterises it. For the enlarged view the app calls the same renderer itself at the scale it wants (2 to 4 ms per diagram at twice size). No clean-up step on the SVG was needed. Painting `merman`'s drawing commands on a canvas also works but needs a painter of our own, and exists only for part of what `merman` can draw, so it is not used.
- **Which output.** `merman` has two SVG emitters. The default, compact one draws the six common diagram types but refuses some ordinary syntax: dotted and thick arrows, markdown in labels, titles, `actor`, `loop` and `alt`, `box`. In milestone 0 it drew 15 of 22 common constructs, and 11 of the 12 diagrams in this project's own documents. The other emitter, behind the optional `parity-svg` feature, drew all of them, and `resvg` paints its output correctly provided labels are set to SVG text and not HTML. The app leaves the choice on automatic, so compact is used where it can be. The feature adds no crates and has nothing to do with ELK, and it is turned on (decision 20). Without it, the refused diagrams would show the error state.
- **Settings the renderer needs.** The classic look, and SVG text labels for flowcharts, class and state diagrams. These are host configuration, set once.
- **Getting it into the read view.** Settled in milestone 0: a `MarkdownPlugin` block plugin is offered every fenced code block and returns an element of its own, so the diagram is placed where the code was. As built in milestone 3, the plugin never renders: before the read view is given a note, the app draws that note's diagrams on a background thread into the cache, and the plugin only looks them up. The theme is part of the plugin set's revision, so a change of theme or accent makes the view read the note again and find the new drawings.
- **Theme.** Diagram colours and fonts are set from the note's theme (the design document, section 7.7). `merman` takes a theme document of its own, and one generated from the nine colours controls every colour in the output: canvas transparent, text and lines from `fg`, node fills in the code-block background, emphasis as a wash of the accent, labels in the body font. The Gantt colour that milestone 0 left to `merman`'s preset was mapped in milestone 3: it was the theme document's warning status, which now takes the `type` token, and the other three statuses take the accent, `string` and `keyword` at 35% over `bg`, which keeps `merman` writing bar labels in `fg` and not in white. A test in `core` draws every sample diagram in both Paper themes and fails if any colour in the output is not from the theme.
- **Cost.** Rendering runs off the main thread. Results are cached by a hash of the source and the theme, so scrolling and switching notes never re-render. As built, a note appears once its diagrams are drawn, not with its text first: at about a millisecond a diagram that was simpler than two passes, and the editor stays on show meanwhile. The cache holds 256 drawings and is emptied when it fills. A parse failure is cached like a drawing. `merman` is called inside `catch_unwind`, so a panic in it becomes that diagram's error state.
- **Export.** HTML export embeds each diagram as inline SVG, so the file stays self-contained and needs no script. PDF export follows from the HTML.
- **Fallback.** `mermaid.js` (13.0.0, MIT, a 2.7 MB script) in the off-screen web view already planned for PDF export, captured as an image. After milestone 0 this is not expected to be needed.

### 5.7 The MCP server

- **Its own program.** `russmd-mcp` is a separate binary built from `core`. It has no GPUI in it and the app has no Tokio in it. It is copied into the app bundle and signed with it.
- **Transport.** Standard input and output only. There is no HTTP server and no port.
- **Finding the folder.** The current MCP specification has deprecated the mechanism by which a client tells a server which folders to use, so the server finds the folder itself. It reads the same settings file as the app (`settings.json` in `~/Library/Application Support/Russ.MD/`, one flat JSON object with the notes folder under `notes_folder`; section 3.12) for the notes folder, the access level, the private folders and the name of the assistant's folder. As built, it looks at the file before every call and reads it again when its date or size has changed, so a change in Settings takes effect on the very next call without reconnecting anything; every two seconds it also checks whether the tools on offer have changed and, if so, tells the client that the list has. With AI access off it starts, reports that access is off, and offers no tools. Nothing on the command line can turn access on or raise the level; `--notes` and `--data-dir` say only which folder and which settings file, for a test run.
- **Index.** It builds its own in-memory index at start, using the same code as the app, and keeps it current with a file watcher: a change in the folder marks the index as out of date, and the next call reads the folder again before it answers. If the watcher cannot be started, every call reads the folder first, so an answer is never older than the call. For a few thousand notes this takes milliseconds, so the app and the server do not need to share a cache. Private folders are left out of the reading, so the index never holds them.
- **Working alongside the app.** Both write atomically and both watch the folder, so each sees the other's changes as it would a sync client's. `replace_text` checks that the note is unchanged since it was read before writing.
- **Instructions.** The text of `AI/Instructions.md`, with a short fixed preface describing the folder layout and the tools, is returned as the server's instructions when a client connects. At most 16 KiB of the note is handed over.
- **Activity log.** Each change is appended to a log in Application Support (not in the notes folder), which the Settings pane reads. It is `activity.jsonl`, one JSON object a line with the time, the assistant's name, what was done and the note, added with a single write so that two servers started by two assistants can both add to it. Reading is not recorded. Past 512 KiB the oldest lines are dropped and the latest thousand kept.
- **Connecting clients.** The Connect buttons write the full path of the `russmd-mcp` beside the running app, which in the bundled app is inside the bundle. Claude Desktop's file is read, given the one entry, `mcpServers.russmd`, and written back atomically with every other entry and their order kept; the file is not written at all if it cannot be understood or has changed since the change was shown, and a copy of it as it was goes to `backups/` in Application Support first, where the latest ten are kept. The file is written afresh, so its content and order are kept and its spacing is not. Claude Code is changed with its own command, `claude mcp add --scope user --transport stdio russmd -- <program>`, after `claude mcp remove` when an entry is already there; whether it is connected is read from `mcpServers.russmd` in `~/.claude.json`, which is never written. If the app is later moved, the entry it made starts a program that is no longer there. The plan first had the app notice this at launch; as built, the AI access pane notices it whenever it is open, says that the entry starts another copy of the server, and offers Repair. Nothing is checked at launch, so that starting the app never reads another program's files. The copyable snippet covers the other clients, whose files differ: Codex and ChatGPT desktop (`~/.codex/config.toml`), Cursor (`~/.cursor/mcp.json`) and VS Code. A one-file `.mcpb` bundle for Claude Desktop, a format that can carry a native binary, is a possible later convenience.
- **Protocol.** `rmcp` negotiates the protocol version with each client, including clients still on the older handshake. Nothing but protocol messages is written to standard output; diagnostics go to standard error. Client configuration formats and the `claude mcp add` syntax were re-checked when milestone 7 started, since they change: the command's options against the `claude` installed on this Mac (`claude mcp add --help`), and Claude Desktop's file against its documentation. One thing was not confirmed: that Claude Code keeps a user-scope server under `mcpServers` at the top of `~/.claude.json`. That is taken from its documentation and has not been seen happen, because no test run registers a server with the real Claude Code. If it is wrong, connecting still works, since it is Claude Code's own command that does it, and the pane would go on saying "Not connected" (section 6, milestone 7's note).
- **What others have done.** Bear 2.8 (April 2026) ships its own MCP server and a Claude connector. Obsidian has none of its own but several community servers, of which `mcp-obsidian` is the most used. The MCP project's reference filesystem server is the model for exact-match editing with a preview. `basic-memory` is the closest in spirit (markdown notes as an assistant's memory); it is AGPL, so it is read for ideas and nothing is copied from it. The tool list in section 3.10 is drawn from what these have in common.

### 5.8 Writing tools and accessibility

Read from the crate sources on 19 December 2026. None of it has been tried with VoiceOver yet. LanguageTool for Desktop has been tried once, against a bare program and not an app bundle, which did not work and is not a fair test of any of it (section 3.11).

- **What GPUI provides.** `gpui` 0.3.0 builds an accessibility tree with AccessKit (`src/window/a11y.rs`, with an example in `examples/a11y.rs`), and `gpui_platform_macos` has the adapter that presents it to macOS. The tree is built only once an assistive client asks for it. Every element in it is named once, by the path of its element ids, and a debug build stops on a second with the same path ("Duplicate a11y node id"); an element takes a place in it when it has an id and a role, and text that answers clicks always does. Milestone 8 found two of the read view's elements sharing a path and gave them their own (the note on milestone 8d).
- **What GPUI Kit's inputs expose.** `gpui-base` 1.0.0 (`src/input/base/a11y_text.rs`) gives an input's text, caret and selection as AccessKit text runs, which the macOS adapter answers the character count, selected range and text range calls from. `Editor` is one of these inputs, so this covers the note editor.
- **What they accept.** Three actions are handled: focus, click, and set value, which replaces the whole text. Set value is offered only while the input is editable and exposes its full text.
- **Known gap 1: no positions inside a multi-line editor.** A single-line input gives the position of each character. A multi-line editor gives one run per line with no character positions, because its layout covers only the visible, wrapped lines. A tool that draws its own underline beneath a word needs to know where the word is.
- **Known gap 2: long notes.** Above 1 MB a multi-line editor exposes only an excerpt of up to 4 KB around the caret, with no full value and no set value. Notes are far smaller than this, so it should not matter in practice.
- **Known gap 3: no replacing a range.** There is no handler for replacing the selected text or for setting the selection, so a tool can only correct by setting the whole value. Whether that keeps the caret, the scroll position and the undo history has to be seen.
- **Where a fix would go.** The first and third are in GPUI Kit's input, not in our code. We can patch what we expose from our side where its API allows, or propose the change upstream. Versions stay pinned either way.
- **The development Mac already has LanguageTool for Desktop.** It was running during milestone 1 (its overlay windows were in the window list). The check therefore needs it switched on for Russ.MD and granted Accessibility access, which is the user's to do, and after the first try on 19 December 2026 it also needs the app to be a signed bundle (section 3.11).

## 6. Milestones

Each milestone leaves something that runs. Sizes are relative (S, M, L), not dates.

| # | Milestone | Size | Done when |
|---|-----------|------|-----------|
| 0 | **Foundations and spikes** (done, 19 December 2026; see [`spikes.md`](spikes.md)) | S | A blank GPUI Kit window builds and runs; dependency versions pinned in `Cargo.lock`. Five throwaway spikes answer: is `Editor` good enough for prose (soft wrap, typing feel, input methods, undo, long notes)? Does `global-hotkey` work alongside GPUI's event loop, and does a floating panel behave over other apps, including full-screen ones? Does `TextView` cover strikethrough, footnotes and local images, and can a plugin replace a code block with our own element? Can `merman` draw the common Mermaid diagrams in theme colours, and which way of painting them in GPUI works? What would the inline editor take? |
| 1 | **Folder and shell** (done, 19 December 2026; notes below the table) | M | First-run folder choice with detected defaults; the main window in the chosen design direction, drawn entirely from theme colours, with the app's own light and dark themes; folder tree and note list populated from disk and kept current by the watcher; selecting a note shows its text read-only; the Settings window with its Appearance and Notes folder panes (section 3.12): changing the theme or the accent there changes the main window at once, the choice is kept across a quit and relaunch, and changing the folder switches the sidebar and note list. |
| 2 | **Writing** (built, 19 December 2026; the LanguageTool check did not work with the bare program and is repeated with the signed app in milestone 8; notes below the table) | L | Editing with styled source; autosave with atomic writes; new, delete (to Trash), move; folder create, rename, delete; title-to-filename renaming; reload and conflict handling for outside changes; spell checking with the macOS checker in the editor (section 3.11), prose only, with guesses, Learn and Ignore in the context menu. Checked by hand, with LanguageTool for Desktop switched on and granted Accessibility access by the user: do its underlines appear in the editor, and does accepting a correction change the text? The result is recorded whichever way it goes. The same two checks are made for the capture panel when it exists and there is a signed app to make them with. |
| 3 | **Reading** (built, 19 December 2026; notes below the table) | M | `⌘E` toggle; full rendering including tables and highlighted code; clickable checkboxes; images displayed; links open; Mermaid diagrams drawn in theme colours, with the error state and the enlarged view. |
| 4 | **Daily note and capture** (built, 19 December 2026; a physical key press from another app and the panel over a full-screen app are still to be tried by a person; the menu bar icon was added to it the same day and built, with a real click on it still to be tried by a person; notes below the table) | M | Today's note on launch; day navigation; global hotkeys; the capture panel appending to today or saving to Inbox; the app staying alive with no window; spell checking in the capture panel; the menu bar icon, its quick entry box and its menu (decision 27). The LanguageTool check for the panel waits, with the editor's, for the signed app in milestone 8. |
| 5 | **Search and links** (built, 19 December 2026; a `⌘` click on a link in the edit view is still to be tried by a person; notes below the table) | M | `⌘K` palette; full-text search; find in note; wiki links with completion, follow, create-on-follow, and rewriting on rename. |
| 6 | **Images and export** (built, 19 December 2026; a paste from the real clipboard, a drag from Finder, the save panel and the new menu items are still to be tried by a person; notes below the table) | M | Paste and drop images into `assets/`; adding an image by URL, which downloads it into `assets/` (decision 26); links fixed when notes move; HTML export; PDF export; diagrams included in both. |
| 7 | **AI access** (built, 19 December 2026; the check from a real Claude Desktop and a real Claude Code has not been made and is the user's to make, and the real clipboard is still to be tried; notes below the table) | M | `russmd-mcp` built from `core` with the tools in section 3.10 and the three access levels; private folders; the `AI/` folder and instructions note; the AI access pane with Connect for Claude Desktop and Claude Code and a snippet for other clients; the activity list; protocol tests passing; checked by hand from Claude Desktop and Claude Code against a sample folder. |
| 8 | **Polish and release** (the window features, "8a", built 20 December 2026: the calendar and the Settings row, moving a folder, the pinned group, resizing and collapsing with focus mode, `⌘L`, `⌘B` and `⌘I`, notes still in the cloud, and the window's layout. The cloud state has not been run against a real sync service, and the pinned group's drawing has not been seen by the user. The settings and themes, "8c", built the same day: the editor's font, size and line width, the daily folder's name, reopening the last note, opening at login, the thirteen bundled themes and themes from files. Opening at login has not been registered for real, which needs the signed app, and the update check was left unbuilt as an open question. The first bundle, "8b", built the same day: `Russ.MD.app` assembled by scripts with `russmd-mcp` inside it, an `.icns` icon, the checks on GitHub, and a workflow started by hand that signs and notarises. Its signed half ran once the user had added the secrets, so the signed app exists and the checks that wait for it are the user's to make. The checks workflow was removed the same day at the user's request; the checks run on this Mac. The polish, "8d", built the same day: Increase Contrast, the typography pass, the motion of the switch and of a tick, the stray temporary files, the cost of the shaders, the menus, names and roles for assistive software, and the cause of the "Duplicate a11y node id" stop. The menus have not been seen on screen and nothing has been heard through VoiceOver; both are the user's, with steps in the note on 8d. What is left of this row is the release, "8e", prepared on 20 December 2026 up to its tag, whose pushing is the user's, the Icon Composer file, the checks that wait for the signed app, and the update check if one is wanted) | L | Typography pass against section 4 and the design document; the full bundled theme set, which the theme picker lists as it is added; the Settings panes still to come that no earlier milestone has built (section 3.12); menus; app icon; launch at login; a signed, notarised `Russ.MD.app` in a disk image, with `russmd-mcp` signed inside it, built by a GitHub Actions workflow and installed through a Homebrew cask (decision 29); the LanguageTool check from milestone 2 repeated by the user with that signed app, in the editor and the capture panel, and its result recorded; an update check. Also handed to this milestone by other sections: removing stray temporary files of the app's at start-up (section 7), the motion of the edit and read switch and of a tick (the design document, section 9), measuring what compiling shaders at launch costs (section 7), and finding the "Duplicate a11y node id" stop with VoiceOver running (the note on milestone 4). The month calendar at the foot of the sidebar, under the Calendar row whose click expands and minimises it (decision 28), put here by the user on 19 December 2026, and the Settings row under it (decision 30), asked for on 20 December. Given to this milestone by the user the same day, having been described in this plan with no milestone to build them: moving a folder; a pinned group at the top of the note list, drawn before it is built; resizing and collapsing the sidebar and the note list, with focus mode; `⌘L`, `⌘B` and `⌘I` in the editor; showing a note a sync client has not downloaded yet; Increase Contrast; and remembering the window's layout. The MIT licence and the README, once listed here, are already in the repository. |
| 9 | **Inline editor option** (built 20 December 2026: the Editor style setting, the inline view on the source editor's own state, links with a popover, the formatting bar, and the code title bar and Save in both views; the inline view and the read view made to match the same day, at the user's asking. Checked in both themes with the test driver; a real input method, a real paste and drag, the save panel, VoiceOver and the writing tools are left to a person, and typing in a very long note is slow) | L | The experimental inline style from section 5.2, selectable in Settings. Starts with a proof of one paragraph on GPUI Kit's `editor_host`, which was made on 20 December 2026 and held (the notes at the end of this section). |
| 10 | **Tags** (built 20 December 2026, asked for by the user that day: "also make the tags work better", and "Tags in notes, Bear-style" when given the choice; decision 31; notes below the table) | M | `#tag` and nested `#parent/child` in a note's text, and tags in its front matter, read without the note being changed; a tag drawn as a chip, the same in the read view and the inline style, and tinted in the source style; a Tags list in the sidebar as a tree, where a click, or a click on a chip, lists the tag's notes; `#tag` in the search; tags in the palette; `list_tags` and `#tag` in `search_notes` for assistants, without the private folders; nothing written to the notes folder, and the tags read off the main thread with the index. |

What is left of milestones 8 to 10 is gathered on one page, with the user's steps to release, the decisions that are the user's and the checks only a person can make: [milestones-8-and-9.md](milestones-8-and-9.md), written on 19 December 2026 at the user's request and kept to what is left. It decides nothing; this plan is the authority.

**Milestone 1 as built.** Checked by launching the app against a sample folder under `target/` in Paper Light and Paper Dark, beside the mockup.

- Built: the first-run choice, listing only the locations found on this Mac, then "Choose…"; the frosted window with the sidebar, folder tree, note list, sheet and week strip at the mockup's measurements; every colour from the theme; a file added, renamed or deleted in the folder shows up without a restart.
- Drawn but not working yet: the search field (built since, in milestone 5), the new-note button and the edit and read switch (milestones 2 and 3), the week strip's days and arrows and creating today's note (milestone 4). "Today" lists the `Daily` folder and opens today's note if there is one.
- The note is shown as plain source in GPUI Kit's `Editor`, read-only: it can be selected and copied, and shows a caret when clicked. Styling the source is milestone 2 and the rendered view is milestone 3.
- The folder tree shows every visible folder on disk except `assets` at the top, which holds images, not notes; the user asked for it to be hidden on 20 December 2026 ("we should hide the assets folder from the side bar"). It is left out of the folder pickers too, and a note someone put in it is still listed under **All notes**. Symbolic links are not followed, and names beginning with a full stop are ignored.
- The daily note's line in the list shows the start of the note, where the mockup shows the latest entry. That belongs with the daily note in milestone 4.
- Not built, and not yet given a milestone: resizing and collapsing the sidebar and note list (section 3.1). The columns are fixed at 198 and 280 points. Milestone 8's polish pass is the natural place unless it is wanted sooner. (The user gave it to milestone 8 on 19 December 2026, and it was built there on 20 December; see the note on milestone 8a.)
- Following macOS between light and dark, and the native folder panel behind "Choose…", could not be tried from the test driver: the first means changing the system setting and the second needs a person at the screen. The user tried both on their own screen on 19 December 2026 (see the Settings note below). Dragging the window by its top edge also needs a person at the screen and is still untried.
- Settings: the window opens with `⌘,`, a second `⌘,` brings it forward and does not open another, and `⌘W` closes it. It is GPUI Kit's `Settings` component with the search field off and the sidebar at a fixed width; the title strip, the group boxes, the theme previews, the swatches and the buttons are drawn by the app, because the Kit's own titled groups are also listed under each pane in the sidebar. Checked by running it against a sample folder: choosing Paper Dark and then the forest accent changed the main window at once; after a quit and relaunch both were kept; changing the folder to a second sample folder switched the sidebar, the note list and the counts; a folder given with `--notes` was not written to the settings file; a development build refused the installed app's settings folder. The path can be selected by dragging.
- Settings, checked by the user on their own screen on 19 December 2026. These five were left untried when the window was built, because each needs the real desktop: a Finder window, the clipboard, the menu bar, a system panel or a system setting.
  - Reveal in Finder for the notes folder: Finder opened on the folder that holds it, with the notes folder selected.
  - The native folder panel: Change… showed the locations found on the Mac and "Choose…", and "Choose…" opened the macOS folder panel with New Folder, Cancel and Use This Folder. That the panel opens is what was seen; whether a folder was then chosen through it is not known.
  - The Settings… menu item.
  - Copying the notes folder's path.
  - Following macOS when it changes between light and dark.

  Nothing in the Settings list is left untried. Reveal in Finder on the app's own two folders (settings and cache) is the same action with another path and was not reported on separately.
- The window blur works, and raised a question about how opaque the glass should be (section 7, "Glass legibility"). It was answered on 19 December 2026 (decision 25), and the Glass setting was added to Settings then. Checked by running it: dragging the slider to 90% and to 100% changed the main window's glass to exactly that share of the panel colour, Reset returned it to 70%, the value was kept across a quit and relaunch, and a run with `--glass 55` that also changed the accent left the saved value alone. Those measurements are from off-screen screenshots, which have no desktop behind them and so cannot show the blur; how 70% looks over a real desktop was judged by the user, at 80%, not measured here. GPUI does not report Reduce Transparency, so the app asks macOS itself through `objc2-app-kit` 0.3.2, which GPUI already brings in and is now also a direct dependency of the app (Zlib, Apache-2.0 or MIT; no new crate in the lock file). The rule that it wins is covered by a unit test, and was looked at in a throwaway build with the reading forced on: the window was the solid panel colour with a saved value of 60% and `--glass 55` both in force, and the slider and Reset did nothing. The Mac's own setting was not switched on to try it, so the real reading has only been seen returning "off".

**Milestone 2 as built.** Checked by running a `driver` build against the sample folder under `target/`, in Paper Light and Paper Dark, reading the screenshots and comparing the files on disk. What was seen in which theme, and what was not seen at all, is listed at the end.

- Built: the edit view with the styles of the design's section 6.3; saving by itself 0.7 seconds after the last change and whenever the note loses focus, another note is opened or the app quits; new note (`⌘N`, the plus button, and New Note on a folder), which goes in the selected folder, or in `Inbox` when none is selected; the file following its title; Move To on a note's context menu and dragging a note onto a folder; Move to Trash for the open note (`⌘⌫` when the editor does not have the keyboard, and the File menu) and for any note from its context menu; new folder (`⌘⇧N`), named in place in the sidebar, with Rename and Move to Trash on its context menu; reloading an open note that changed on disk; the conflict copy and the callout that announces it; spell checking, with its switch in Settings. The menu bar gained File and Edit menus and a View menu with the edit and read switch.
- Saving never rewrites what it was not asked to. A note that began with a byte order mark, had YAML front matter and Windows line endings and no final line break came back from an edit with all four as they were, the only difference being the words typed.
- Outside changes: a save first compares the file with what the app last read or wrote. If it differs, the file is left alone and the app's text goes to the conflict copy. An open note with no unsaved edits is reloaded in place with the caret and scroll position kept.
- A note being renamed, moved or deleted while it is open carries on: the open note follows the file, including when the folder it is in is renamed, and closes when it or its folder goes to the Trash.
- Read mode shows the same source, unstyled and read-only. The rendered view is milestone 3, and `⌘E` and the switch already move between the two.
- Front matter is shown as it is, with no styling, and is not spell checked.

Departures from the plan, each small:

- The conflict callout opens the copy; it does not offer a comparison (section 3.6).
- Fenced code in the edit view is a band the full width of the text with square corners, where the design asked for a radius of 9. GPUI Kit's editor can tint a whole row and cannot round it (the design document, section 6.3).
- Font, size and line width are not in the Editor pane (section 3.12).
- Wiki links were not rewritten when a note is renamed, because there were no wiki links to follow yet; milestone 5 built it (sections 3.5 and 3.7).
- Ignore Spelling holds for that note until the app quits, as section 3.11 says. The ignored words follow the note when the app renames or moves it; a rename made by another program loses them.

Callouts. The first build told the user about a conflict or a failure in a strip across the sheet. At the user's request on 19 December 2026 that became a callout, with the four usual statuses (info, success, warning, error), each with its icon and colours from the theme (the design document, sections 5.2 and 7.11). A conflict is a warning and a failure is an error; info and success are built and have no occasion yet. GPUI Kit's `Alert` is the same idea and was not used, because it has no place for a button and brings its own icons and status colours. Two things changed with it: a failed save names the note and not the hidden temporary file, and the error goes away by itself when a later save works. Checked in both themes with all four drawn at once, and in Paper Light with a real conflict, the copy opened from its button, and a save made to fail and then to work.

Things found on the way that a later milestone should know:

- GPUI gives the handlers that run at quit 200 milliseconds in all, and a save that is synced to the disk can take longer. A note typed into and quit at once lost its last words once in testing, and left the save's temporary file behind. The quit handler now waits for the save to finish, however long it takes; eight runs of type-then-quit in a row saved everything. The write itself still happens off the main thread.
- The temporary file of an atomic write is a hidden file beside the note (`.name.pid.tmp`), there for the length of the write. If the app is killed or the Mac loses power in that moment, the file stays. From milestone 8 the app moves such a file to the Trash the next time it starts (section 7).
- Typing cost, in an optimised build driven through the test driver: 0.5 ms a character in an ordinary note and 7.5 ms in a 10,268-line, 560 KB note, of which the scan, the styles and the spelling lookup are about 5.5 ms. A debug build takes 144 ms a character in that long note and 4 ms in an ordinary one, so judge typing feel in a release build.
- The system checker is asked about lines, never about the whole note on a key press, and GPUI Kit's own hook is given a checker that only reads the cache.
- The new-note button, the two segments of the edit and read switch and the callouts and their buttons have a role and a label for assistive tools. The rows of the sidebar and the note list and the week strip still have none. Whether the labels are read out has not been tried: the test driver did not report them, and VoiceOver was not run.

Seen in both themes: the edit view's styles, the misspelling underline, the callouts, the field that names a folder, and a note being dragged over a folder. Seen in Paper Light only, because they do not depend on the theme: saving and the file comparisons, the title rename, the moves, the Trash, renaming and deleting a folder, the reload, Learn and Ignore, a correction from the menu, the Settings switch, and read mode. The Settings Editor pane was looked at in both.

Not checked, because each needs a person at the screen:

- **LanguageTool for Desktop: checked by the user on 19 December 2026 with the bare program from `cargo run --release`, and it did not work.** Which of the outcomes listed below was seen was not said. The user's view is that the check needs a proper signed app, so this result is not taken as an answer about the Accessibility route: it shows only that an unbundled, unsigned program is not a fair test. The check is to be repeated once the app is bundled and signed, which is milestone 8, and the result goes here whichever way it comes out. No bundle was built and no signing was changed to try it sooner.
- The context menus as macOS draws them. A driver build never opens one; the entries were chosen by key. In an ordinary build the same entries are handed to GPUI Kit's native menu, and that path has been compiled and not seen.
- The menu bar's File, Edit and View menus.
- How typing feels, and a real input method with its candidate window (section 7, "Editor quality").
- VoiceOver (section 7, "Accessibility").
- That the files sent to the Trash can be put back from it. They left the notes folder and `core`'s test against the real Trash passes, but the Trash itself cannot be listed from the test environment.

**The LanguageTool check, for the user.** These are the steps as they were followed on 19 December 2026. When they are repeated in milestone 8, step 1 becomes opening the signed `Russ.MD.app` on a sample folder; the rest stands. It needs LanguageTool for Desktop running and allowed under System Settings → Privacy & Security → Accessibility.

1. Run `scripts/sample-notes.sh`, then `cargo run --release -p russmd-app -- --notes target/sample-notes --data-dir target/dev-data`. It is a bare program, not an app bundle yet, so the Dock and LanguageTool may know it as `russmd`.
2. In Settings (`⌘,`) → Editor, turn "Check spelling while typing" off, so that any underline seen is LanguageTool's and not the app's.
3. Open any note, click at the end of a line of ordinary text and type: `I has two apple and she go to the shop yesterday.` Wait about five seconds. If LanguageTool's menu bar item offers to switch checking on for the app in front, switch it on and type a little more.
4. First question: do LanguageTool's underlines appear in the editor? If they do, are they under the right words, and do they stay under them when the note is scrolled?
5. Second question: click an underlined word and accept a suggestion. Does the text in the editor change? If it does, note three more things: whether the caret and the scroll position stayed put, whether `⌘Z` undoes the correction, and whether the file on disk has it a second later.
6. Turn "Check spelling while typing" back on.

The answer wanted is one of: nothing appears; underlines appear but in the wrong place; underlines are right but a correction does not change the text; or both work. Section 5.8 says why the middle two are the likely ones with a proper app, and section 7 says what follows from each.

**Milestone 3 as built.** Checked by running a `driver` build against a sample folder under `target/`, written by `scripts/sample-notes.sh`, in Paper Light and Paper Dark, reading the screenshots beside the mockup and comparing the files on disk byte for byte. The script gained two notes for this, "Read view tour" and "Diagrams", and the long note gained headings, tasks, code and diagrams.

- Built: `⌘E` and the switch move between the source and the rendered note; headings, strong, emphasis, strikethrough, inline code, lists to three levels, numbered lists, task lists, block quotes, tables, rules, footnotes, links and images; code blocks highlighted from the theme's four syntax colours; Mermaid diagrams in the theme's colours, redrawn when the theme or the accent changes; the error state; the enlarged view; front matter shown as a code block at the top of the note.
- A click on a checkbox is an edit to the editor's text, followed at once by the same save as typing gets. On a note with YAML front matter, Windows line endings and no final line break, a tick changed one byte of the file and nothing else; on the 55 KB long note the same. A tick can be undone with `⌘Z` in the edit view and redone.
- Nothing blocks the main thread on a long note. The text the view is given, and every diagram in it, is made on a background thread; the view lays out only the blocks on screen. In an optimised build the 1,000-line long note was on show within 350 ms of `⌘E`, forty scroll steps of 900 points each answered in 3 to 6 ms, and a jump to the end drew at once. The editor stays on the sheet for the moment the rendered note takes to make, so the switch does not pass through an empty sheet.
- Links: a web or mail address is handed to macOS on a click and at no other time. A link to a note in the folder opens it, with `%20` and `../` understood. A link to a note that is not there, or to anything else, says so in a callout. A link to a heading (`#…`) did nothing, and `[[wiki links]]` were plain text, until milestone 5 built both: a click on either now goes there.
- Images: only a file inside the notes folder is read. An address on the web is not fetched (section 3.7 and decision 26), and neither is a `file:` or `data:` address or a path that leaves the folder; each shows the broken-image mark and the alternative text, as a missing file does. PNG and SVG were seen.
- The enlarged diagram is as large as the window allows, up to three times its size, on a panel in the sheet's colour over the window dimmed by 16% black. A click anywhere or `Esc` closes it.
- The editor is no longer made read-only in read mode. GPUI Kit clears an editor's undo history when it is, which lost every undo step on a visit to read mode. In read mode the editor is off the sheet, and for the moment it is still there the keyboard has left it and a cover keeps the pointer off.
- Not built, and not given a milestone: `⌘L`, which toggles the task on the editor's current line (section 3.7), and `⌘B` and `⌘I`. The milestone's row asks for checkboxes that can be clicked, which is the read view. `core::reading` already finds the character to change for a task, so `⌘L` is a small addition whenever it is wanted. (The user gave all three keys to milestone 8 on 19 December 2026, and they were built there on 20 December, in `core::formatting`; see the note on milestone 8a.)
- New actions: `ToggleTask`, `OpenLink`, `EnlargeDiagram` and `CloseDiagram`. The first three are clicks and the fourth is `Esc` while a diagram is enlarged; none has a menu item, and the View menu's switch is unchanged.

Departures from the plan and the design, each small. The design document records the visual ones (its sections 6.2, 7.5 to 7.7 and 9).

- `core` reads the note with the `markdown` crate, not `pulldown-cmark`, for the read view (section 5.1 says why).
- A note appears with its diagrams, not text first (section 5.6).
- GPUI Kit fixes four things the design gave other values for: the checkbox is 15 square with a radius of 4 and its tick is white or black, the link underline is 40% of the accent, and the first-level heading has no letter spacing because GPUI 0.3.0 has none to give.
- A second-level heading is one of our own blocks, for its rule, so text cannot be selected across it.
- In a note with footnotes, the footnotes come after the space that ends the note, hard against the bottom of the sheet. The Kit gathers them after everything else, including the block that makes that space.
- The 30 points above the note are outside the scrolling area, as they are in the editor, so text scrolls out under a blank band and not under the week strip's hairline. The scrollbar is at the edge of the 640-point column, not of the sheet.
- The switch does not cross-fade and the tick does not draw itself in (the design document, section 9); both changes are immediate.

Seen in both themes: the whole tour note, the diagrams note down to the Gantt chart and the pie, and the switch. Seen in Paper Light only, because they do not depend on the theme: the ticks and the file comparisons, undo and redo of a tick, the links, the enlarged view opening and closing, the error state, the long note, and a diagram redrawn after the accent was changed in Settings.

Not checked, because each needs a person at the screen or would have acted outside the app:

- A click on a web link or a mail link. It would have opened the user's browser or mail program. Which links count as web links is tested in `core`; the hand-over to macOS is one call and has not been seen.
- The motion of the enlarged view (140 ms, or an 80 ms fade with Reduce Motion). The test driver draws a frame only when asked, so the first and last frames were seen and nothing between. Reduce Motion was not switched on.
- Selecting and copying text in the read view. It would have used the user's clipboard.
- How scrolling feels under a trackpad, with its momentum and bounce.
- VoiceOver in the read view.

Found on the way, outside this milestone: with the test driver's `appearance dark` command, and a window following the system, the editor's text turned light while the sheet stayed light. Whether a real change of the system appearance does the same was not tried; milestone 1 records that the user saw the app follow macOS correctly, so this is probably the driver's emulation.

**Milestone 4 as built.** Checked by running a `driver` build against a sample folder under `target/`, written by `scripts/sample-notes.sh`, in Paper Light and Paper Dark, reading the screenshots beside the mockup and comparing the files on disk. The driver's windows are real windows on this Mac, so where the capture panel sits and what its window looks like were read from macOS as well. A driver cannot press a system-wide key. Most runs were therefore made with `--no-hotkeys`, with the two shortcuts bound as ordinary keys inside the app and sending the same two named actions a real press sends (section 5.4); three short runs registered the real shortcuts to see what macOS says. What that leaves unchecked is listed at the end, with steps.

- Built: today's note made at launch and opened; the week strip with its dots, arrows and days; `⌘⌥←` and `⌘⌥→`; a day with no note offered and not made; the date followed past midnight; the two system-wide shortcuts and the Shortcuts pane that changes them; the capture panel with `⌘↩`, `⌥⌘↩` and `Esc`; unsent text kept, across a quit as well; the app alive with no window; spell checking in the panel. Sections 3.2, 3.3, 3.11 and 3.12 say how each behaves.
- Everything that is not UI is in `core` and is tested there against temporary folders, with the date and time passed in: the daily note's path and heading for a date, making it once and never replacing one that is there, the text of an entry, where it goes when the note does not end in a line break, and front matter, Windows line endings, a byte order mark and a missing final line break all surviving a capture. `core` had 179 tests and the app 28 when the milestone was first recorded; with the menu bar icon they are 184 and 32.
- A capture and the open note (section 3.3 has the diagram). Seen in a run: with today's note open and a line typed into it less than the autosave delay before, `⌘↩` in the panel left the file holding the typed line and then the entry, with no conflict copy in `Daily/` and no callout. The same with the note in read mode. With another note open, and with no main window at all, the entry was added to the file and the list followed. The cases a run cannot time, a capture sent while the same note is being saved on the way out or read on the way in, are tested at the level of the document: unsaved edits kept, line endings kept, no conflict, and the write listed as under way until it is over.
- When a capture cannot be saved: with `Daily/` and today's note made read-only and another note open, `⌘↩` left the panel open with the text in it and "Could not create “2026-12-19.md”: Permission denied" in the footer; the same press after the permissions were put back saved it and closed the panel.
- Midnight, with `--now 2026-12-19T23:59:35`: half a minute later the week strip showed Sunday as today, Saturday kept the neutral fill of the day on the sheet, the list's dates read "Yesterday", and Saturday's note was still the one open. "Today" then opened Sunday's note, and a capture went into it under `## 00:00`.
- A shortcut that is taken. Two copies were run at once with the real shortcuts. The first registered both with nothing said. The second said on standard error that `⌃⌥Space` and `⌃⌥T` could not be set, showed a warning callout for each, marked both rows in Settings, and otherwise ran as usual. With one copy's capture shortcut then changed to `⌃⌥J` in Settings, a second copy was refused only `⌃⌥T`: the change releases the old shortcut and takes the new one without a restart. All copies were quit afterwards.
- The app with no window: `⌘W` closed the main window and the process stayed. In another run the main window was closed, the process stayed, the capture panel opened two seconds later over nothing and its `⌘↩` reached today's note; `⌃⌥T` then opened a new main window on today's note with the caret at the end, where typing went.
- The panel's window, asked of macOS: 580 wide and 141 high with up to two lines in it, centred on the main display a fifth of the way down, at pop-up level, and 255 high with five lines in it, having grown downwards. A capture of that one window shows rounded corners, a hairline edge and a shadow.
- Spelling in the panel: misspelt words were underlined in the theme's red, "boilerr" in Paper Light and "thougt" and "plumbr" in Paper Dark. A right click on "plumbr" listed plumber, plumbs, plumb, plumb's, Learn Spelling, Ignore Spelling, Paste and Select All, and choosing the first changed the text.
- New dependency: `global-hotkey` 0.11.0 (section 5.1). Nothing else in the lock file changed version.
- New actions, each with a name so that menus, keys and later the palette share them: `PreviousDay`, `NextDay`, `PreviousWeek`, `NextWeek`, `ShowDay`, `StartDayNote`, `BringUpToday`, `ToggleCapture`, `CaptureToToday`, `CaptureToInbox`, `CloseCapture`, `CloseWindow`, `ShowMainWindow`, `RecordHotkey`, `CancelHotkeyRecording`, `SetHotkey` and `ResetHotkey`. The menu bar gained File → Quick Capture and Close Window, a Go menu with Today, Previous Day and Next Day, and Window → Russ.MD.

Settled here without being asked, because the plan left each open. Any of them can be changed.

- A new daily note is its heading and a blank line. An entry does not add a final line break to a note that had none.
- A day other than today is not made by looking at it (section 3.2).
- The app opens with "All notes" selected and today's note open, and does not select "Today".
- At midnight the open note stays open.
- A system-wide shortcut needs `⌃` or `⌥`, or to be a function key, and can be turned off.
- The panel closes on a click outside it and on a second press of its shortcut, keeping the text. It stays open, saying why, when a capture cannot be saved.
- Unsent text survives a quit, in the app's own folder.
- The panel opens on the main display. Opening it on the display the pointer is on was not built.
- A note saved to `Inbox` is the text as typed, with no heading added.
- `⌘W` closes the main window and the app stays running, which is what the plan asks of the last window; there is no setting for it.

Departures from the plan and the design. The design document records the visual ones (its sections 7.3, 7.8 to 7.10 and 9).

- The daily folder's name and "reopen the last note" are settings in section 3.2 and were not built: section 3.12 gives milestone 4 the Shortcuts pane only, and leaves everything unlisted to milestone 8. Launch at login is also milestone 8's, since it needs the bundle.
- The panel has no title bar, so its corner radius, edge and shadow are macOS's own and not the design's radius of 18 and `0 26 76` shadow. GPUI gives a window no way to set either.
- A capture into the open note is reported as done once it is in the editor. If the save that follows fails, the editor's callout says so and the panel has already closed.
- Two captures in the same minute are two entries under two identical time headings. Putting the second under the first's heading would mean reading the note's structure to decide where an entry belongs, and was not asked for.
- On a day with no note the edit and read switch is still drawn and does nothing.

Seen in both themes: the window at launch on today's note, with the week strip; the capture panel with text, with an underlined word and with the failure line; the Shortcuts pane at rest and while recording. Seen in Paper Light only, because they do not depend on the theme: stepping days, the empty day and starting its note, the week arrows, a click on a day, `Esc` and the kept text, the note saved to `Inbox`, the capture with no window, midnight, the panel growing, the second copy's callouts and its rows in Settings, and the capture of the panel's real window. Seen in Paper Dark only: the Shortcuts pane refusing a key the other shortcut has and a key with no `⌃` or `⌥`, a shortcut turned off and reset, `⌃⌥T` with the window closed, the capture in read mode, and a spelling guess accepted in the panel.

Not checked, because each needs a person at the keyboard or the real desktop:

- A physical press of either shortcut from another app. macOS accepted both registrations, and refused them to a second copy, so the registration is real; no key was pressed, so the path from the press to the action has not been seen, here or in milestone 0's spike.
- Typing into the panel from the keyboard while another app is in front, and the panel over a full-screen app. Still as milestone 0 left them (section 7).
- The panel closing on a click outside it. Three times during the checks, while someone was using this Mac, the panel closed by itself within a second or two of opening, with its text kept; with the Mac untouched for a minute it stayed open for the eight seconds it was watched. A click or a change of window elsewhere is the likely cause and is what the panel is built to do, but it was not proved. Step 6 below looks for it.
- The Dock icon bringing the window back, the red close button, and the new menu items. The driver cannot click the Dock or open a native menu; `⌘W` and the actions behind the menu items were tried.
- The motion: the panel's 120 ms rise and 80 ms fade, and the week strip's 160 ms slide. The driver draws a frame only when asked, so the first and last frames were seen and nothing between. Reduce Motion was not switched on.
- How long the panel takes to appear after a press. The target is 100 ms (section 4); milestone 0 measured 37 to 49 ms for an empty panel, and this one was not timed.
- A second display, and a keyboard layout other than a US one.
- A shortcut that macOS itself uses, such as one set in System Settings. Whether macOS refuses it to the app, or lets both act, was not tried.
- The native context menu in the panel. The driver prints its entries and picks one by key.
- LanguageTool in the panel, which waits for the signed app in milestone 8 with the editor's check.

Steps for the user, with a release build run against a sample folder (`scripts/sample-notes.sh`, then `cargo run --release -p russmd-app -- --notes target/sample-notes --data-dir target/dev-data`). Quit any other copy first, or the shortcuts will be reported as taken.

1. Click on another app, then press `⌃⌥Space`. The panel should appear in the upper middle of the screen, over that app, with the caret in it, and the other app should stay in front behind it.
2. Type a line with a misspelt word in it, such as "Ring the plumbr". The word should be underlined in red once the caret has left it. Right-click it: the guesses, Learn Spelling and Ignore Spelling should be there.
3. Press `⌘↩`. The panel should go, and today's note in `target/sample-notes/Daily/` should end with the time as a heading and the line under it.
4. Press `⌃⌥Space` again, type something, press `Esc`, then press `⌃⌥Space` once more: the text should still be there. Press `⌥⌘↩`: a note named after the text should appear in `Inbox`.
5. Make another app full screen, press `⌃⌥Space` and type. The panel should appear over the full-screen app without leaving it.
6. Press `⌃⌥Space` and touch nothing for ten seconds: the panel should stay. Then click on another window: the panel should close, and the text should be back the next time it opens.
7. Click on another app and press `⌃⌥T`. The Russ.MD window should come forward on today's note with the caret at the end.
8. Close the Russ.MD window with `⌘W` or the red button. The app should stay in the Dock. Press `⌃⌥Space`, type, press `⌘↩`: the entry should reach today's note with no window open. Click the Dock icon: the window should come back.
9. In Settings (`⌘,`), under Shortcuts, click a shortcut, press a new one, and try it from another app. Reset puts it back.

**The menu bar icon as built** (decision 27; asked for and built on 19 December 2026, after the rest of the milestone). Checked in the same way, with driver builds in Paper Light and Paper Dark against the sample folder. The driver cannot click in the menu bar, so the icon was pressed through its own Objective-C object (`⌃⌥⇧M`, section 5.4), which is every step of a click but the click.

- Built: the icon; the quick entry box with its title, text, destination, "Open in Russ.MD after saving", `⌘↩` and `Esc`; the right-click menu; the switch in Settings that hides the icon. Section 3.3 says how each behaves and section 5.1 how the icon is made.
- Shared with the capture panel, as asked where sensible: the box is the panel's view in a second form and not a second view. The window, the kept text and its file, spell checking, the two ways of saving, the failure line, the fade and closing on a click outside are the panel's code. The title is kept in a file of its own beside the text's, `capture-draft-title.txt`.
- In `core`, with tests against temporary folders: a titled note for Inbox (its heading, its name, a title alone, a `#` typed into the title, never replacing a note), the kept title, and the two settings surviving a save and a file without them.
- New dependencies: none in the lock file. `objc2` and `kurbo` became direct dependencies at the versions already locked.
- New actions: `ToggleQuickEntry`, `SaveQuickEntry`, `SetQuickEntryDestination`, `SetOpenAfterQuickEntry` and `SetMenuBarIcon`. The icon's menu sends five that were already there: `ShowMainWindow`, `BringUpToday`, `ToggleCapture`, `OpenSettings` and `Quit`.
- The capture panel changed in one respect: a failure reason too long for the footer's one line is now given in full on as many lines as it needs, where it was cut short. The box is narrower and needed it; the panel takes the same.

Seen:

- The icon in the menu bar, in a capture of that strip of the screen: the mark, in the menu bar's own colour, among the other icons. Switching the setting off in Settings took it away at once and switching it on brought it back; the settings file followed each time.
- Pressing the icon opened the box. macOS reported its window 420 wide and 244 high, at pop-up level, its top edge 6 below a 30-point menu bar and its middle under the icon. A capture of that one window shows the system's rounded corners, hairline edge and shadow.
- Title "Roof" and a line of text, `⌘↩`: `Inbox/Roof.md` holding `# Roof`, a blank line and the text. A title typed as "# Surveyor" made `Inbox/Surveyor.md` beginning `# Surveyor`. `Tab` in the title went on to the text.
- Today's note chosen: the title dimmed, the footer reading "Add to today", and `⌘↩` adding the text to today's note under `## 18:00` with no note made in `Inbox`.
- `Esc` with a title and text typed: both kept in the app's data folder and back in the box the next time, with Inbox chosen again. The hotkey's panel opened on the same text.
- With "Open in Russ.MD after saving" ticked: the main window on the note just saved, `Inbox / Surveyor` above the sheet.
- With `Inbox/` made read-only: the box stayed open with its text and "Could not create “Evening.md”: Permission denied" in the footer; the same press after the permission was put back saved it and closed the box. A longer reason took two lines and the box grew by one.
- The icon's menu, printed: Open Russ.MD, Today's Note, New Capture, Settings…, Quit Russ.MD. New Capture, picked, opened the hotkey's panel; asking for the box then closed the panel and opened the box.
- Seen in both themes: the box with a title and text, with Today's note chosen, and with the failure line; the Shortcuts pane with its Menu bar group. Seen in Paper Light only: the kept text, the option ticked, the main window opened on the saved note, the long reason. Seen in Paper Dark only: the capture of the box's real window, and the icon hidden and shown.

Settled here without being asked. Any of them can be changed.

- The destination is not remembered and the tick is (section 3.3).
- Saving empties the title as well as the text, whichever place the text went.
- The icon answers on the press.
- The box and the panel are never open together.
- The setting is in the Shortcuts pane, in a group of its own.
- The icon is drawn from the mark's own file at 18 points, not from a second drawing made for the menu bar.

Not checked, because each needs a person at the mouse:

- A real click on the icon, left or right, and a control-click. The press that was tried reaches the same object by the same message, but which button was pressed is read from the mouse event, and no mouse event was made.
- The native menu on screen. Its entries and what each sends were read and one was picked; the menu itself was never opened.
- A second click on the icon closing the box, and a click elsewhere closing it.
- The icon while it is pressed, in a light menu bar, on a second display, and on a display with a notch and a crowded menu bar, where macOS may leave no room for it.
- Typing into the box from the keyboard with another app in front.
- VoiceOver on the icon and in the box.

Steps for the user, following on from the nine above, with the same release build.

10. Look for the icon in the menu bar: an outlined square with a solid sheet on its right. Click it. A box should open under it with the caret in the text.
11. Type a line, press `⌘↩`. The box should go and a note named after the line should be in `target/sample-notes/Inbox/`.
12. Click the icon, click in "Title" and type a title, press `Tab`, type a line, and tick "Open in Russ.MD after saving". Press `⌘↩`. The Russ.MD window should come forward on a note with that title as its heading.
13. Click the icon, type something, choose "Today’s note": the title should dim. Press `⌘↩`. Today's note should end with the time and the line.
14. Click the icon, type something, press `Esc`, then click the icon again: the text should still be there. Click the icon once more: the box should close. Open it and click on another window: it should close, and keep the text.
15. Right-click the icon, then control-click it. Each should show a menu of Open Russ.MD, Today's Note, New Capture, Settings… and Quit Russ.MD, and each entry should do what it says.
16. Close the Russ.MD window. The icon should stay, and the box and the menu should still work.
17. In Settings (`⌘,`), under Shortcuts, switch "Show Russ.MD in the menu bar" off: the icon should go. Switch it on: it should come back.

Found on the way, outside this milestone. The linker's warning that the `__eh_frame` section is too large for compact unwinding is printed on every debug build of the app; it was there before this milestone and does not affect a run. One new thing: during the menu bar checks a debug build stopped once with GPUI's own check, "Duplicate a11y node id", at a moment when only the main window was open and someone was using the Mac. GPUI builds its accessibility tree only once an assistive program asks for it, and in a debug build it stops if two elements in a window would have the same identity there; a release build leaves the second one out and carries on. Asking for the tree from inside the app, with the window as it opens and with the box open, did not bring it back, so which element it is was not found. It is to be looked for with VoiceOver on, in the main window, in the read view first: two diagrams in one note are given the same element id there, which may or may not be the cause. It is not fixed here.

**Milestone 5 as built.** Checked by running a `driver` build against a sample folder under `target/`, written by `scripts/sample-notes.sh`, in Paper Light and Paper Dark, reading the screenshots beside the mockup and comparing the files on disk with `diff` against a copy taken before each change. The script gained three notes for this, "Links tour" and two notes both called "Ideas" in different folders, and a wiki link in "Call with Sam"; it now writes 20 notes. Timings were taken in a release build on 3,000 and 10,000 generated notes written by a new script, `scripts/many-notes.sh`. Every run was made with `--no-hotkeys`, and no test build was left running. What could not be checked is listed at the end, with steps.

- Built: the `⌘K` palette for notes and commands; full-text search with `⌘⇧F`; find in the note with `⌘F`, in both views; wiki links, with what is offered after `[[`, following, making the note a link asks for, and rewriting on a rename or a move. Sections 3.5, 3.7 and 3.8 say how each behaves.
- Everything that is not UI is in `core`, in three new modules, `links`, `index` and `rank`, and is tested there against temporary folders: finding links and leaving alone the ones in code blocks, inline code, HTML blocks and front matter; resolving a link whatever its case and spacing, with folders, with an extension, with `|` and `#`, with the same file name in two folders, and by a title that cannot be a file name; daily notes by date; the note a missing link makes; rewriting after a note is renamed, a note is moved and a folder is renamed, with front matter, Windows line endings, a byte order mark and a missing final line break all surviving; a write that fails leaving the note whole and the rest done; a note changed by another program between the read and the write being read again; the search, its words, quotes, order and limits; the ranking. `core` has 251 tests, up from 184, and the app 33, up from 32. The MCP server (milestone 7) is to be built from the same three modules: `Index::search` is its `search_notes`, and `links::rewrite_on_disk` is the link half of its `move_note`.
- The index is in memory and nowhere else. Nothing is written to the notes folder, and nothing to `~/Library/Caches/Russ.MD/` either: at these sizes it is rebuilt at launch faster than a cache could be checked. After each read of the notes folder it is brought up to date on a background thread, reading only notes that are new or whose modification time changed.
- New dependencies: none in the lock file. `pulldown-cmark` 0.13.6 (MIT) became a direct dependency of `core` and `lsp-types` 0.97.0 (MIT) of the app, each pinned exactly at the version GPUI Kit already locks (section 5.1). `nucleo`, which the plan named for ranking, was not added.
- New actions, each with a name so that the menus, the keys and the palette share them: `OpenPalette`, `ClosePalette`, `SearchNotes`, `CloseSearch`, `NextSearchResult`, `PreviousSearchResult`, `OpenSearchResult`, `FindInNote`, `FindNext`, `FindPrevious`, `CloseFind`, `FollowLink` and `OpenWikiLink`. The menu bar gained Edit → Find in Note, Find Next, Find Previous and Search All Notes, and Go → Go to Note or Command… and Follow Link. The palette lists the commands in section 3.8, which include the ones milestones 3 and 4 added, and runs each by sending its action: New Folder, run from the palette, made the folder and opened the field that names it, as `⇧⌘N` does.
- GPUI Kit's editor has a search panel of its own on `⌘F`, with replace. It is switched off, and the editor's `⌘F` and `⇧⌘F` are passed on to the app's actions, so that one find works the same in both views and is drawn from the theme.

Seen in a run:

- The palette: with nothing typed, "Recent" with six notes and their folders, then "Commands" with their keys (`⌘N`, `⇧⌘N`, `⌘T`). "kick" listed "Project kickoff" and `↩` opened it; "new f" put "New Folder" first, above the notes; "ideas" listed both notes called Ideas, each with its folder, and `↓` then `↩` opened the second. `Esc` cleared what was typed and a second `Esc` closed it; a click outside closed it. Nothing matching said "No notes or commands match".
- Search: `⌘⇧F` and "sam" listed six notes with their matching lines, the match in weight 600 and the folder at the right; `↓` and `↑` moved through the lines, each shown on the sheet with the match marked, in the edit view and in the read view, where one was inside a code block. `Esc` brought the note list back. Nothing matching said "No notes contain “qqqq”".
- Find: `⌘F` and "project" marked five matches in the edit view with one of them current ("2 of 5"), and `⌘G` moved to the next in the read view. In the read view "kickoff" marked the three wiki links that hold it as whole links, and the two in code. Nothing matching said "No matches".
- Links: `⌥↩` followed `[[Personal/Ideas]]`; the editor's go-to-definition, which is what a `⌘` click sends, followed `[[Project kickoff#Workstreams]]` to the note with the caret at the heading. In the read view the links are drawn as links, with the shown text or "Project kickoff › Workstreams", and those in code and front matter are left as text. A click on `[[Launch checklist]]`, which had no note, made `Reading/Launch checklist.md` beside the note the link was in, holding `# Launch checklist` and a blank line, and opened it in the edit view. In the long note a markdown link to `#section-7` and a wiki link `[[#Section 5]]` were drawn as links, and a click on the first brought that heading into view.
- After `[[`: the newest notes, by file name, a daily note by its date with its heading beside it. "idea" narrowed it to the two notes called Ideas and "Blog ideas"; accepting one wrote `[[Ideas]]` with its closing brackets, and the file on disk followed. Typed inside a fenced code block, nothing was offered.
- A rename, compared on disk: changing the open note's title from "Project kickoff" renamed the file and rewrote the plain link, the one with shown text and the one with a heading in three other notes, with the links in code, inline code and front matter untouched; changing it back restored every file byte for byte.
- A rename with unsaved typing: with "Links tour" open and a word typed into it less than the autosave delay before, the folder `Personal` was renamed. The typed word was kept, `[[Personal/Ideas]]` was rewritten in the editor and in `Work/Ideas.md`, and there was no conflict copy and no callout.
- A move: dragging a note that was not open onto another folder rewrote `[[Work/Ideas]]` in the open note to `[[Reading/Ideas]]`; dragging the open note onto a folder did the same in the others. Changing a title and quitting at once renamed the file and rewrote the link on the way out.
- A failure part-way: with `Inbox/Call with Sam.md` and its folder made read-only, renaming the note it links to rewrote the other two notes and showed one error callout, "Some links could not be updated", naming the note and giving the reason. The read-only note was byte for byte as before.

Measured, in a release build on this Mac, on notes written by `scripts/many-notes.sh` with the sample folder's 1,000-line long note among them. The `core` numbers are printed by an ignored test (`RUSSMD_TIMING_NOTES=target/many-notes cargo test --release -p russmd-core -- --ignored timings --nocapture`), each the best of several runs.

| | 3,000 notes, 5 MB | 10,000 notes, 16 MB |
|---|---|---|
| Reading the folder | 64 to 82 ms | 185 to 200 ms |
| Building the index | 37 to 47 ms | 124 to 139 ms |
| Bringing it up to date when nothing changed | 1.8 ms | 6 ms |
| A search | 0.5 to 4 ms | 0.8 to 2.7 ms |
| Ranking every title for the palette | 0.2 to 0.3 ms | 0.5 to 0.9 ms |
| Reading every note that may hold a link and working out a rename | 38 ms | 145 ms |

In the app, with an optimised `driver` build: a window 140 to 160 ms after launch whatever the folder's size; today's note on the sheet by 270 ms with 3,000 notes and between 270 and 420 ms with 10,000; a search typed at once answered by 325 ms with 3,000 notes and between 420 and 640 ms with 10,000, saying "Reading the notes…" until then. The first launch with a new settings folder took a second. A key in the palette was answered in 2 to 8 ms, a key in the search field in 1 to 17 ms, and a key in the find bar on the long note in 2 to 6 ms. So launch reaches a typeable note inside the half second section 4 asks for, with the index behind it.

Settled here without being asked, because the plan left each open. Any of them can be changed.

- Where a link to a missing note makes it: beside the note the link is in; from a daily note, in `Inbox`; with folders in the target, in those folders. It holds its title as a heading and a blank line. The plan said only that following creates it.
- Daily notes and links: found by date, as their files are named, and a missing date makes that day's daily note (section 3.7).
- Which note a name means when two share it, and that folders in a target match at any depth (section 3.7).
- Undo. A rename's rewrites in other notes are on no undo stack: `⌘Z` in the open note does not reach them, and there is no command that takes a rename back. Renaming or moving the note back rewrites them back, which was seen to restore every file exactly. In the open note the rewrite is made through the editor, as typing is; what `⌘Z` does to it there was not tried.
- The open note is rewritten in the editor and saved by the usual autosave, not written on disk under the editor. A note that is still being read when the rename happens is rewritten when it lands.
- A link is rewritten only when it would otherwise stop finding its note. A link written `[[Ideas]]` that still finds the same note after a move is left as written.
- The field at the top of the note list opens the palette on a click, as its `⌘K` hint says, and becomes the search field on `⌘⇧F`. Search results take the note list's place and `Esc` gives the list back.
- Find works in the read view too, which the milestone's row did not ask for.
- `⌥↩` follows the link at the caret. A `⌘` click is the other way, through the editor's own go-to-definition.
- The palette lists commands that make sense anywhere; it leaves out the ones that need a target, such as a day or a folder.
- After a failure there is no retry button. The note that could not be written keeps its old links, which now find nothing; renaming back makes them right.

Departures from the plan and the design. The design document records the visual ones (its sections 5.2, 7.2, 7.9 and 8).

- Ranking is our own, in `core::rank`, and not `nucleo` (section 5.1).
- The index is not cached on disk (above).
- The palette is the sheet colour, solid, with the capture panel's radius and shadow. The design asks for the capture panel's tint over blur, and GPUI can blur what is behind a window but not what is behind an element in one.
- Rewriting a note's links changes its modification time, so the notes that linked to a renamed note move to the top of the note list.
- A link followed to a heading, and a search result or a match shown in the read view, are brought into view and no further: one that was below the sheet lands at its bottom edge, not its top. That is what GPUI Kit's text view offers.
- Links written as ordinary markdown are not rewritten on a rename, and nothing is rewritten for a rename made in Finder or by another program (section 3.7).
- `[[Title|shown text]]` in a table cell is not a link (section 3.7).

Seen in both themes: the palette at rest and with something typed; the search results with a line shown on the sheet; the find bar with its matches in the edit view and the read view; what is offered after `[[`; wiki links in the edit view and the read view. Seen in Paper Light only, because they do not depend on the theme: following links, the note made by a link, the renames and moves compared on disk, the rename with unsaved typing, the rename at quit, the link to a heading, and the timings. Seen in Paper Dark only: the failure callout, the three lines for nothing found, a command run from the palette, the click outside the palette, and the open note dragged to another folder.

Not checked:

- A `⌘` click on a link in the edit view. The editor follows one only after the pointer has moved over the link with `⌘` held, and the driver cannot hold a key while it moves the pointer. The same path was driven from its other end, the editor's go-to-definition action, which asks the same provider and opens the same note. The underline the editor draws under a link while `⌘` is held was not seen either.
- The new menu items. The driver cannot open a native menu; the action behind each was sent by its key.
- The motion: the palette's 140 ms fade, and 80 ms with Reduce Motion. The driver draws a frame only when asked.
- Typing in the palette, the search field and the find bar with an input method, and VoiceOver in all three.
- A real notes folder. The timings are on generated notes of a few paragraphs each; no debug or release build was pointed at real notes.
- A folder renamed while the open note is inside it, and search results changing because a note changed on disk while the search was on. Both are written and neither was tried in a run.
- What the read view marks for a match in text it does not draw, such as a link's address or a markdown mark. The count includes it.
- `⌘Z` in the open note after a rename has rewritten a link in it.
- The "Duplicate a11y node id" stop from milestone 4 was not seen in any run of this milestone, so there is nothing to add to that note.

Steps for the user, with a release build run against a sample folder (`scripts/sample-notes.sh`, then `cargo run --release -p russmd-app -- --notes target/sample-notes --data-dir target/dev-data --no-hotkeys`).

1. Press `⌘K`, type "kick" and press `↩`. "Project kickoff" should open. Press `⌘K` again, type "new f" and press `↩`: a new folder should appear in the sidebar, ready to be named.
2. Press `⌘K`, type "links tour" and press `↩`. Hold `⌘` and move the pointer over `[[Project kickoff]]`: it should be underlined. Click it: "Project kickoff" should open.
3. Go back to "Links tour" and put the caret inside `[[Launch checklist]]`. Press `⌥↩`. A note called "Launch checklist" should be made in `Reading`, beside "Links tour", and open ready to type in.
4. In any note type `[[`. A list of notes should open under the caret. Type a few letters, pick one with the arrows and press `↩`: the link should be written with its closing brackets.
5. Open "Project kickoff" and change its heading to "Project kickoff meeting". After two seconds its file should be renamed, and `Reading/Links tour.md`, `Inbox/Call with Sam.md` and today's daily note should name "Project kickoff meeting" in their links where they named "Project kickoff", with the heading and the shown text of each link as they were. Change the heading back: the three notes should be as they started.
6. Press `⌘⇧F` and type "sam". The note list should become the results. Press `↓` a few times: each line should be shown on the sheet with the word marked. Press `Esc`: the note list should come back.
7. Press `⌘F` in a note and type a word that is in it. Every match should be marked and the bar should count them. Press `⌘G`, `⇧⌘G`, then `⌘E` to see the same in the read view, then `Esc`.
8. Open the Edit and Go menus and choose Find in Note, Search All Notes, Go to Note or Command… and Follow Link in turn. Each should do what its key does.

**Milestone 6 as built.** Checked by running a `driver` build against a sample folder under `target/`, written by `scripts/sample-notes.sh`, in Paper Light and Paper Dark, reading the screenshots, comparing the notes and `assets/` on disk, opening the exported web pages in a browser and turning the pages of the exported PDFs into pictures to look at. The script gained one note for this, "Kitchen sink" in `Reading`, which holds one of everything an export has to carry; it now writes 21 notes. The images fetched in a run came from a small server started on this Mac for the purpose, so nothing was asked of an outside service. Every run was made with `--no-hotkeys`, and no test build was left running. What could not be checked is listed at the end, with steps.

```mermaid
flowchart LR
    paste["Paste, ⌘V"] --> save["Saved into assets/"]
    drop["Drop from Finder"] --> save
    address["Add Image from Address…"] --> fetch["Fetched once"] --> save
    save --> link["Image link written at the caret"]
    note["The open note"] --> page["One self-contained web page"]
    page --> html["Export as Web Page…"]
    page --> print["Printed by the system's web view"]
    print --> paper["Paper colour on every page"]
    paper --> pdf["Export as PDF…"]
```

- Built: pasting and dropping images into `assets/`; adding an image by its address, fetched once (decision 26); ordinary markdown links and images fixed when a note or a folder is renamed or moved; export as a web page and as a PDF, with diagrams in both; the setting that exports in the theme in use. Sections 3.7 and 3.12 say how each behaves.
- Everything that is not UI is in `core`, in four new modules, `images`, `fetch`, `export` and `paper`, with additions to `links`, `fs` and `settings`, and is tested there against temporary folders: an image's kind read from its bytes; names made safe, clashes numbered, identical bytes reused, a file never replaced; the link written from a note at any depth; a fetch from a server the test starts, with a page that is not an image refused, a refusal from the server and a server that is not there each reported, and nothing written in any of those cases; ordinary links and images rewritten when a note moves, when its target moves and when a folder is renamed, with titles, headings, angle brackets and code left as they were; the exported page for each kind of block, its images carried inside it, what it leaves out, that it reaches for nothing on the network, and that a heading stays with what it introduces in print; the PDF's pages painted and its links kept. `core` has 307 tests, up from 251, and the app 38, up from 33. The MCP server (milestone 7) can use `images` and `links` as they are.
- The download is made by macOS's own loader, `NSURLSession`, through `objc2-foundation` 0.3.2 (Zlib, Apache-2.0 or MIT). No HTTP crate was added.
- New dependencies: one in the lock file, `objc2-web-kit` 0.3.2 (Zlib, Apache-2.0 or MIT), pinned exactly, for the web view a PDF is printed with. `objc2` and `block2` became direct dependencies of `core` at the versions already locked. Section 5.1 has the rows. Nothing added needs Xcode: WebKit, AppKit and CoreGraphics are part of macOS, and the build is as it was.
- New actions, each with a name so that the menus and the palette share them: `AddImageFromUrl`, `CloseImageBar`, `ExportHtml`, `ExportPdf` and `SetExportInCurrentTheme`. The menu bar gained File → Export as Web Page… and Export as PDF…, and Edit → Add Image from Address…. The palette lists the same three. Pasting is the editor's own paste, with a hook in front of it that takes an image.
- Nothing is written to the notes folder but the images themselves, in `assets/`. A PDF is printed in `~/Library/Caches/Russ.MD/exports/` and moved to where it was asked for.

Seen in a run:

- A paste: with the caret at the end of "Kitchen sink", an image handed to the editor's paste was saved as `assets/2026-12-19-200057.png` and `![](../assets/2026-12-19-200057.png)` was written at the caret and saved with the note.
- A drop of two files, a JPEG called "Holiday photo.jpg" and a text file: the JPEG was saved under its own name and linked as `![Holiday photo](../assets/Holiday%20photo.jpg)`, and an information callout said "“notes.txt” is not an image", "Only images can be added to a note this way."
- By address: the bar opened at the top right of the sheet with an image icon, the field and "↩ to add". An address the server answered with 404 showed the error callout "Could not fetch the image", "The server answered 404. Nothing was added to the note. The address was …", and left the bar open with the address in it; nothing was written to `assets/` or to the note. An address that worked saved `assets/chart.png`, wrote `![chart](../assets/chart.png)`, closed the bar and put the earlier callout away. Text that is not an address said "An address has no spaces in it." `⌘F` while the bar was open put it away and opened the find bar in its place.
- In the read view: a drop showed the information callout "Images are added in the edit view", "Press ⌘E to edit the note, then add the image where the caret is.", and nothing was added.
- A move, compared on disk: dragging "Kitchen sink" from `Reading` on to `Work/Projects` turned every `../assets/…` in it into `../../assets/…`, six images in all, and turned `[the kitchen sink](Reading/Kitchen%20sink.md)` in a note at the top of the folder into `Work/Projects/Kitchen%20sink.md`. The `*.md` inside its code blocks was not touched. Dragging that second note into `Inbox` then put `../` in front of its two links and its image. In the read view afterwards its image was shown and its links were drawn as links.
- Settings: Appearance has an Exports group below Window with the switch "Export in the current theme", off. Turning it on wrote `"export_in_current_theme": true` to the settings file.
- Export as a web page, "Kitchen sink", in Paper Light: a 39 KB file. Opened in a browser, it made no request of any kind and logged no error; it holds no script; its images are data inside the page and its five diagrams are inline SVG. Headings, nested lists, ticked and unticked tasks, a quote, an aligned table, code in Rust, Python, TypeScript, shell, SQL and YAML in the theme's four syntax colours, a PNG, an SVG, the missing image's description, the web image as a link, the diagram that does not parse as its source with the error under it, and the footnotes were all there and read as the read view does.
- Export as a PDF, the same note: six A4 pages, 103 KB, made within the five seconds the run allowed. The text column fills the page between its margins. The paper is the sheet colour from edge to edge on every page, the last, which is mostly empty, included. The file holds seven links, five to the web and the two footnote references, which point at the page the footnotes are on, and its text can be read out of it, so it can be selected. The links were read from the file, not clicked. No heading or lead-in line is left at the foot of a page with its diagram on the next, and the footnotes are together.
- The callout after each export, a warning for this note: "Exported “Kitchen sink” as a PDF", "It is at ~/…/Kitchen sink.pdf. 1 image could not be read and shows its description; 1 image on the web was not fetched and is a link; 1 diagram could not be drawn and shows its source.", with a Show in Finder button.
- The setting: with it on and the app in Paper Dark, both exports came out in Paper Dark, the PDF dark from edge to edge. With it off and the app in Paper Dark, "Diagrams" came out in Paper Light: four pages with its flowchart, sequence, class, state, entity, Gantt and pie diagrams and the one that does not parse.

Settled here without being asked, because the plan left each open. Any of them can be changed.

- The download uses `NSURLSession` and not an HTTP crate (section 5.1). Only `http` and `https`, at most 25 MB, 20 seconds without hearing from the server and 90 in all.
- `assets/` is one folder at the top of the notes folder, as section 3.4 has it; it is not made per folder.
- Names: a pasted image by the moment, with an empty description; a dropped or fetched one by its own name, with the name as its description. Identical bytes are not saved twice. A dropped file already in the notes folder is linked where it is.
- What an image is goes by its bytes. HEIC and AVIF are refused, because the read view cannot draw them and converting them would mean changing what the user gave.
- Images are added in the edit view only. A paste replaces the selection, as a paste of text does. A drop and a fetched image go in at the caret, not where the pointer was let go: GPUI's drop gives the files and not a place in the text.
- When the clipboard holds text and an image together, the text is pasted. That is the order macOS and GPUI hand a clipboard over in.
- The address bar shares the find bar's place, and each puts the other away. A fetch that fails keeps the bar open.
- No keys for the three new commands. Section 3.9 lists none and the likely ones are taken.
- Ordinary links are fixed by the same rules as wiki links: only when they would otherwise stop finding their target, only for a rename or a move made in the app, with no undo of their own.
- An export is of the editor's text as it stands, named after the note's file, saved through the macOS save panel starting in Downloads. The last folder is remembered for the run and not saved.
- A name typed without its extension is given it, and then replaces nothing.
- What an exported page leaves out: front matter, links to other notes (they become plain text), raw HTML other than marking tags (shown as text), and anything from the network. An embedded image is at most 20 MB.
- Diagrams in an export are labelled in Helvetica Neue, as in the read view, so a diagram is laid out the same in both.
- The PDF: the default paper of this Mac, 48-point margins, printed at 78% so that the measure fits A4. No header, footer or page numbers.
- The PDF's paper is painted in a second step, and its document title is the note's title, with Russ.MD as its creator.
- One PDF at a time. Asking for a second while one is being made says so.
- A callout's button can now show a file in Finder as well as open a note (the design document, section 7.11), and the Success status has its first use.
- The setting is in Settings → Appearance → Exports.
- `/tmp/` in the repository is ignored by git, at the user's request on 19 December 2026, as the place for exports made for a person to look at. The kitchen-sink exports from this milestone are in `tmp/export-review/`.

Departures from the plan and the design. The design document records the visual ones (its sections 7.9, 7.10, 7.11, 8 and 11).

- PDF export prints the page and does not "ask the web view for a PDF", which is how section 5.1 first put it: that call gives one page as tall as the note. Printing gives pages.
- WebKit paints nothing in a printed page's margins, so the paper colour is put on afterwards by `core::paper`. The plan did not foresee the step.
- The plan's section 5.6 expected nothing more for diagrams in a PDF, and that held: they are the page's inline SVG, printed as vectors.
- The exported page is written by `core` itself and not by the parser's HTML output (section 5.1).
- `[text](Note.md)` links, which milestone 5 left alone, are now rewritten (section 3.7).
- A lead-in is kept with its block by wrapping the two in the page, because WebKit does not act on "do not break after this" when printing. On screen the wrapper changes nothing.
- An image that is dropped lands at the caret, not under the pointer (above).

Seen in both themes: the address bar, the callout for a fetch that failed, and an exported web page and PDF in that theme's colours. Seen in Paper Light only, because they do not depend on the theme: the paste, the drop, the fetch that worked, the moves compared on disk, the read view's callout, and the Settings group. Seen in Paper Dark only: the text that is not an address, the find bar taking the address bar's place, and the export in Paper Light with the setting off.

Not checked:

- A paste from the real clipboard. The driver has no clipboard and a test run must not touch the user's. What was driven is the editor's paste hook, handed an image as the clipboard would hand it. Image files copied in Finder and pasted, and a clipboard holding both text and an image, were not tried at all.
- A drag from Finder. The driver cannot start one. What was driven is the code a drop ends in, with file paths. So the drop ring on the sheet has not been seen.
- The save panel, and with it the name typed without an extension. A driver build saves into a folder named in its environment instead.
- The Show in Finder button on the callout. It sends the same action as Reveal in Finder in Settings, which the user has tried; the button itself was seen and not pressed.
- The new menu items. The driver cannot open a native menu; each command was run from the palette.
- An image fetched from a real site, over `https` or plain `http`. Every fetch in a run and in the tests was plain `http` from a server on this Mac. Plain `http` to a named host may be refused by macOS (section 7); that is to be settled with the bundled app in milestone 8.
- A PDF on US Letter paper, and a PDF printed on paper. The layout was worked out for both sizes and seen on A4 only.
- A very long note as a PDF, how long that takes, and the two limits on it (20 seconds to load the page, 120 to print). The six-page note took under five seconds.
- A second PDF asked for while one is being made, an export to a folder that cannot be written to, and an image over the size limits. Each is written and none was tried in a run.
- A folder renamed with images inside it and notes that link to them. `core` tests it; it was not tried in a run.
- `⌘Z` after an image is added, and what it does to the file in `assets/`: the link is undone like any typing, and the file stays.
- How the exported page looks in Safari, Chrome and Firefox by name. It was opened in one browser, the one built into the tool this was checked with; the PDF is WebKit's own rendering of the same page.
- The plain success callout, for a note with nothing left out. Both notes exported in a run hold a diagram that does not parse, so both showed the warning.
- A click on a link in the PDF, in Preview.
- VoiceOver on the address bar, and the motion of anything here.

Steps for the user, with a release build run against a sample folder (`scripts/sample-notes.sh`, then `cargo run --release -p russmd-app -- --notes target/sample-notes --data-dir target/dev-data --no-hotkeys`).

1. Press `⌘K`, type "kitchen" and press `↩`. Click at the end of the note. Take a screenshot to the clipboard (`⌃⇧⌘4`, then drag a small area) and press `⌘V`. A line like `![](../assets/2026-12-19-143212.png)` should appear, and a file of that name in `target/sample-notes/assets/`. Press `⌘E`: the picture should be shown.
2. Press `⌘E` to go back. Drag an image file from Finder over the note: the sheet should show a ring while the file is over it. Let go: a link with the file's name should be written at the caret, and the file should be in `assets/`. Drag a file that is not an image: a callout should say it is not one, and nothing should be added.
3. In Finder, select an image file and press `⌘C`. In the note press `⌘V`. It should be added as in step 1, under its own name.
4. Choose Edit → Add Image from Address…. A small bar should open at the top right of the note. Paste the address of an image on the web and press `↩`. The image should be saved in `assets/` and linked at the caret. Try an address that is not an image: a callout should say so and the note should not change.
5. Drag "Kitchen sink" from the note list on to another folder in the sidebar. Its images should still show in the read view, and the links in the note should have changed to suit the new folder.
6. Choose File → Export as Web Page…, save to the Desktop, and press Show in Finder on the callout. Open the file in a browser: it should look like the read view in Paper Light, with its diagrams drawn. Turn the network off and reload: nothing should change.
7. Choose File → Export as PDF… and open the result in Preview. The pages should be the paper colour to their edges, the text should be selectable, and a click on a link should open it.
8. Open Settings (`⌘,`), Appearance, and turn on "Export in the current theme". With the app in Paper Dark, export again: both files should be dark.

**Milestone 7 as built.** Checked in three ways. The first is tests: the rules in `core`, each tool in its own module, and twelve tests that start the built `russmd-mcp` and speak the protocol to it over standard input and output, each against a temporary notes folder and a temporary settings folder. The second is a scripted client, a few lines of Python that start the server as an assistant would and call its tools, run against a sample folder under `target/` written by `scripts/sample-notes.sh`. The third is a `driver` build of the app against that same folder, in Paper Light and Paper Dark, at the driver's usual window size and again at the Settings window's own 720 by 620, reading the screenshots and comparing the notes and the configuration files on disk. Every run of the app was made with `--no-hotkeys` and `--clients-home`, pointed at a stand-in home folder under `target/` that held a made-up Claude Desktop configuration, a made-up `.claude.json` and a stand-in `claude` command. The real configuration of Claude Desktop and Claude Code on this Mac was never read or written by a run, and no command was run that registers anything with either; afterwards neither real file held an entry called `russmd`. No test build and no server was left running.

It has not been tried from a real Claude Desktop or a real Claude Code. The milestone's row asks for that check, and it is the user's to make, because making it changes their own configuration. The steps are at the end of this note.

```mermaid
flowchart LR
    pane["Settings → AI access"] -- "the switch, the level,<br/>private folders, the folder name" --> settings[("settings.json")]
    pane -- "Connect, after showing the change" --> config[("The assistant's configuration")]
    config -. "names the program to start" .-> client["An assistant"]
    client -- "MCP over standard input and output" --> server["russmd-mcp"]
    settings -- "read before every call" --> server
    server -- "the boundary, private folders<br/>and the level, on every call" --> folder[("Notes folder")]
    server -- "one line for every change" --> activity[("activity.jsonl")]
    activity --> pane
```

- Built: `russmd-mcp` with the thirteen tools of section 3.10 at three levels; the notes-folder boundary and private folders, checked on every call; the assistant's folder and its instructions note; entries in the daily note signed with the assistant's name (`## 15:04 · Claude`); the list of every change; and the AI access pane in Settings, with Connect, Disconnect and Repair for Claude Desktop and Claude Code and a snippet for any other assistant. Sections 3.10, 3.12 and 5.7 say how each behaves.
- Everything that is not the protocol is in `core`, in five new modules, `access`, `passage`, `assistant`, `activity` and `clients`, with additions to `settings`, `daily`, `dates` and `note`, so that it is tested without a server and the app can use the same code. `crates/mcp` holds the protocol, the tools and the reading of settings. The server's `search_notes` is `Index::search`, its `move_note` uses `vault` and `links::rewrite_on_disk`, and its daily entry is `daily`'s, as the app's are; nothing was written twice.
- The boundary is one function in `core::access` that every tool's path goes through. It refuses, before the disk is touched, a path with `.` or `..` in it, an absolute path, a hidden name and anything that is not a note; then it resolves the path on disk and compares its components with the resolved notes folder, so a link that leaves the folder is refused however it is reached; then it checks private folders by name, ignoring capitalisation, and again against the resolved path, so a private folder reached through a link from elsewhere is refused too. Its tests cover each of those, a private folder at every depth, a private folder that is itself a link, a link to nothing, a link into a hidden folder, a private folder made after the first check, and a notes folder that is itself reached through a link.
- Tests: `core` has 375, up from 307, the app 43, up from 38, and `crates/mcp` 57 where it had none: 45 beside the tools and the command line, and the 12 that speak the protocol. Those twelve are named for what they hold: the server introduces itself and hands over the user's instructions; an older client is answered in its own version; the newest version of the protocol needs no handshake; with access off it starts, says so and offers nothing; each level offers its tools, marked as reading or changing; every tool answers over the wire; the boundary holds whatever a client sends; writes are refused below the level they need; an entry is signed with the name the client gave; a change in settings reaches a client that is already connected; a tool that does not exist is a protocol error; nothing but the protocol is written to standard output.
- New dependencies, each pinned exactly: `rmcp` 3.16.0 (Apache-2.0) and `tokio` 1.54.2 (MIT), both for `crates/mcp` alone. The lock file gained three crates: `rmcp`, `tokio-macros` 2.7.2 (MIT) and `unicode-normalization` 0.1.26 (MIT or Apache-2.0, with the Unicode-3.0 licence for its tables). Tokio was already locked at that version through GPUI Kit's tree and is still not built into the app. `serde_json` gained its `preserve_order` feature. Section 5.1 has the rows. Nothing added needs Xcode. `rmcp`'s API was read from its source in the registry before it was used; its macros are not used.
- New actions, each with a name: `SetAiAccess`, `SetAiAccessLevel`, `SetFolderPrivate`, `SetAssistantFolder`, `OpenAssistantInstructions`, `ConnectClient`, `DisconnectClient`, `ConfirmClientChange`, `CancelClientChange`, `CopyClientSnippet` and `ShowNote`, which opens a note from the activity list. `ConfirmClientChange` is the second button, which reads Connect or Disconnect. They are driven from the pane; none has a menu item or a place in the palette, since each needs the pane to make sense.
- Nothing is written to the notes folder but notes: the instructions note, and what an assistant is allowed to add or change. The activity list and the copies of an assistant's configuration are beside the settings. After the runs below the sample folder held no hidden file.

Seen in a run:

- The pane, in both themes: "AI access" last in the list with its icon, and the six groups of section 3.12. Everything in it is neutral; the only colour is the warning colour, on what needs attention: a folder name that is refused, an entry that starts another copy of the server, a configuration that cannot be read, a change that failed.
- The switch: turning it on wrote `"ai_access": true` to the settings file and made `AI/Instructions.md` with its starting text. Making Personal private wrote `ai_private_folders`; with Work private too, Clients and Projects inside it read "Inside a private folder" with their switches on and unavailable. Choosing Full editing wrote `"ai_access_level": "full"`.
- Connect for Claude Desktop, against the made-up file: the first click wrote nothing and showed, in the row, the entry that would be merged, the file's path, and that a copy would be kept. The Connect button under it wrote the file with its `filesystem` server and its `globalShortcut` setting still there and in their order and a `russmd` entry beside them, whose command was the `russmd-mcp` beside the running app followed by the run's `--data-dir` and `--notes`; put a copy of the file as it had been into `backups/` beside the settings; and said "Connected. Quit Claude Desktop and open it again for it to take effect." with where the copy is. Disconnect, and the Disconnect under the change it showed, took out that entry and nothing else.
- Connect for Claude Code, against the stand-in command: the row showed `claude mcp add --scope user --transport stdio russmd -- …/russmd-mcp --data-dir … --notes …` and ran nothing. The Connect under it ran it, the stand-in added the entry beside the one already in the made-up `.claude.json`, and the row said "Connected. Claude Code has it from its next session." Disconnect showed `claude mcp remove --scope user russmd`, and after the second press the entry was gone.
- Repair: with the made-up Claude Desktop file edited by hand to start `/somewhere/else/russmd-mcp`, the row changed within three seconds to "Set up to start another copy of the server" with that path, and offered Repair and Disconnect. Repair, and the Connect under the change it showed, put the right command back. A "Connected" message still showing from earlier was taken away when the file changed underneath it.
- With no `--clients-home`, both clients read "Not found on this Mac", Connect had nothing to press, and nothing was made in the `clients` folder beside the settings.
- Copy: the row's caption became "Copied". A driver build prints what would be copied to standard error and leaves the clipboard alone; it printed the snippet shown in the pane.
- The scripted client at Read and add: the server listed ten tools. `append_to_daily` added `## 15:04 · Claude` and the text to the day's note. `create_note` with no folder made `AI/Reading list for January.md`. `read_note` on a note in Personal was refused: "that path is in a folder the user has made private, which is not available". `move_note` and `set_task` were refused: "it needs the access level "Full editing", and the user has set "Read and add"". `search_notes` for a word that six notes hold returned five; the sixth is in Work, which was private.
- The level changed underneath it: Full editing was chosen in the pane while nothing was reconnected, and the next list held thirteen tools. `set_task`, from a client calling itself Claude Code, ticked "Export it as a PDF" in "Kitchen sink"; compared with a copy of the folder taken before, that one line was the only change in the folder.
- The boundary and the instructions note, at Full editing: `../../../etc/hosts` was refused ("a path may not contain "." or ".." steps"), and `/etc/hosts` ("an absolute path is refused"). Adding to `AI/Instructions.md`, moving it, and renaming another note to "Instructions" in the same folder were each refused: "holds the user's instructions to assistants. Only the user changes it."
- The server wrote nothing to standard error in any of those calls, and nothing to standard output but the protocol.
- The activity list: within about three seconds of each call the pane showed it, newest first, as "Today, 15:04", then "Claude · Created" and the note's name, "Claude · Added an entry to" and the daily note, and "Claude Code · Ticked or unticked a task in" and "Reading/Kitchen sink". A click on a note's name brought the main window forward with that note open.
- The folder name: `../Elsewhere` was refused in the warning colour with the reason and the setting did not change. `Assistant` was taken: the setting changed, no folder and no note were made, and the Instructions row read "Assistant/Instructions.md is not there yet", with Create where Open had been. It was set back to `AI`.
- Open, in the Instructions row, brought the main window forward with `AI/Instructions.md` open.
- At the Settings window's own size, 720 by 620, in both themes: the pane scrolls, nothing is cut off, and the snippet's long paths wrap inside its box.

Settled here without being asked, because the plan left each open. Any of them can be changed.

- The server has no say in what it is allowed. It reads the settings before every call, treats a file it cannot read as access off, and takes no option that could turn access on or raise the level. The plan said the server enforces its own limits; this is how.
- A tool above the level is not offered and is refused if called anyway. The plan said only that the level is enforced. Not offering a tool keeps an assistant from planning around something it cannot do, and refusing it covers a client that calls it regardless.
- A refusal is an ordinary tool result marked as an error, with a sentence an assistant can pass on to the user, and never a path outside the notes folder. Only a tool that does not exist is a protocol error.
- The instructions note cannot be changed by any tool at any level, nor replaced by a move or a new note. The plan made it "an ordinary note you can edit". It is, for the user. What it says is given to every assistant as the user's own words, so an assistant that could write to it could instruct every assistant after it (section 7).
- Private folders are left out before anything is read. When a note is moved, links to it from notes in a private folder are not fixed, because fixing them would mean reading and writing there. The user's own renames in the app fix them as before.
- `replace_text` asks for the note's version, which `read_note` gives, and refuses when the note has changed. The plan asked for "must not have changed since the assistant read it" and left the means open. The version is worked out from the note's bytes and their number each time; it is not kept anywhere, and it is a check against accident, not a secret.
- `set_task` names its task by its text, with a line number only to tell two alike apart, so a note that has changed since it was listed does not get the wrong box ticked.
- `move_note` takes a folder, a new title, or both. A new title rewrites the title line and renames the file, as a rename in the app does. A daily note cannot be given another title, since its name is its date. A name already taken has a number added; nothing is ever replaced.
- `create_note` puts a note in the assistant's folder when no folder is given, makes folders that are not there, and will not make one in a private folder or a hidden one. One call adds at most 1 MiB.
- Lists come a page at a time: 20 notes from a search and at most 50, 50 notes, links or tasks from the lists and at most 200, and 200 folders and at most 500. `read_note` hands over at most 60,000 characters at once, saying which line to go on from.
- An assistant's name in a signature is what it calls itself, tidied: known names are written as their makers write them (`claude-ai` becomes "Claude", `claude-code` "Claude Code", and so for Cursor, Codex and VS Code), and whatever it says is cut down to one line of plain words, so a name cannot put a heading or a link into a note. One that gives no name is signed "Assistant".
- The activity list records changes and not reading. The pane shows the latest 30; the file keeps about a thousand.
- Connect for Claude Code shows the command and waits for a second press, as Claude Desktop's does. The plan said it "runs `claude mcp add`"; running a command that changes another program at a single click seemed wrong beside a button that shows its change first.
- For Claude Desktop the pane shows the entry that will be merged in, not the whole file after the change. The first build showed the whole file in a small scrolling box; in a real configuration the one new entry was hard to find in it.
- The copy of Claude Desktop's file goes to `backups/` beside the app's settings, named for the moment it was made, and the latest ten are kept. The plan said "keeping a backup" and not where. Beside the original would have left a file of ours in another program's folder.
- A message beside a client ("Connected…") is taken away when that client's configuration is next seen to change from outside, so the row never says something the file no longer bears out.
- The assistant's own folder is left out of the list of folders that can be made private.
- Changing the folder's name changes only the setting (section 3.12). The first build made a fresh instructions note under the new name at once, which left the user's edited one behind under the old name without a word.
- The line recommending a sync service with version history, or git, which section 7 promised for this pane, is under the access levels, where the choice it bears on is made.
- A development build never looks at a real assistant's configuration, and `--clients-home` exists so that Connect can be tested (section 3.12).
- The activity list's note names are drawn as neutral text that takes the selection tint under the pointer, not in the accent. Settings is neutral throughout (the design, section 7.10), and a link in the accent is on the design's list only for the note itself.

Departures from the plan and the design:

- Section 5.7 had the app notice at launch that it had been moved and offer to repair the entries it made. Nothing is checked at launch. The AI access pane notices, whenever it is open, that an entry starts another copy of the server, and offers Repair. Launching the app does not read another program's files, and the offer appears where the user can see what would change. The cost is that an entry left broken by a move is not mentioned until the pane is opened.
- Section 3.10 said the instructions note is made "the first time AI access is turned on". It is made whenever access is turned on and the note is absent, and by the Create button; it is never replaced.
- The tool table in section 3.10 gained its arguments, and three descriptions were tightened to what was built: `list_folders` gives a flat list with counts where the plan said "the folder tree", `search_notes` puts title matches first and then the most recently changed where the plan said "ranked", and `list_notes` takes a sort order.
- The design document had no AI access pane; section 7.10 now specifies it as built. It adds one thing the Settings window did not have, a box of monospaced text for a snippet or a command, on the code background the read view already uses.
- GPUI's own debug check "Duplicate a11y node id", recorded in milestone 4's note and left with milestone 8, stopped the driver build once more, at the moment a Claude Code change was confirmed with the main window and Settings both open. The pane's element ids were read through and are distinct. It did not happen again in the runs that followed, with a backtrace asked for, so it is still not found and not fixed. It is a debug assertion and is not in a release build.

Seen in both themes: the whole pane at both window sizes, a change waiting to be confirmed, a refused folder name, the Repair state, and the activity list. Seen in Paper Light only, because they do not depend on the theme: each switch and level compared with the settings file, both clients connected and disconnected and compared on disk, Copy, and a click on a note in the activity list. Seen in Paper Dark only: Repair carried through, and Open on the instructions note.

Not checked:

- A real Claude Code. Nothing here has been listed, called or signed by it, so whether its entries are signed "Claude Code" is not known. A real Claude Desktop connection has since been tried: see below the list.
- Where Claude Code keeps a server added at user scope. The pane reads `mcpServers.russmd` at the top of `~/.claude.json`; that is from Claude Code's documentation and was not seen, because no run registered a server with the real one. If it is elsewhere, Connect still works, since Claude Code's own command does the work, and the row would go on reading "Not connected".
- That the real Claude Desktop accepts the file as the app writes it. The shape is the documented one and the write keeps every other entry, but the real app has not read one.
- A release build finding the real clients: the real file's location, and the `claude` command found on the `PATH` or in the usual places. `core` tests the lookup against temporary folders.
- The real clipboard. A driver build prints the snippet and does not copy it.
- An app that has really been moved after connecting. The Repair state was made by editing a made-up file by hand.
- Two servers at once, started by two assistants, adding to the activity list and to the same daily note. The list is added to with single writes for this reason, and a note is written atomically, but it was not tried.
- An assistant and the app changing the same open note. The app treats the server's write as it would a sync client's (section 3.6), and `replace_text` refuses a note that changed after it was read; the two together were not tried in a run.
- A very large notes folder. The server reads the folder at start and after a change; how long that takes for many thousands of notes was not measured.
- A client that cancels a call, or closes its end in the middle of one.
- VoiceOver in the pane, and the pane's motion.

Tried since, on 20 December 2026, with the installed 0.0.1 and the user's own notes folder. The user connected **Claude Desktop** from the pane, which then read Connected and kept a copy of the file as it was. An agent in the Claude app's Code tab reached the server through that connection, at Read and add: every read tool answered correctly, `create_note` put a note in `AI/` and added a number to a second note of the same title, `append_to_note` and `append_to_daily` added to the end without changing anything, paths with `..` steps and absolute paths were refused, and the changes showed in the app and in the activity list. That client calls itself `local-agent-mode-russmd`, with no title, so its entries and its rows in the activity list carried that name. `assistant::display_name` now signs any client whose name starts `local-agent-mode-` as "Claude". Claude Desktop's own chat, the other levels and private folders were not tried this way.

Steps for the user, against a sample folder. Steps 3 and 6 change your own Claude Desktop and Claude Code configuration, each by one entry called `russmd`, and steps 5 and 8 take it out again. If anything goes wrong with Claude Desktop's file, the copy made in step 3 is the file as it was. The entry points at the sample folder, not at your notes.

1. Write the sample folder and build both programs: `scripts/sample-notes.sh`, then `cargo build --release -p russmd-app -p russmd-mcp`.
2. Start the app: `target/release/russmd --notes target/sample-notes --data-dir target/dev-data --no-hotkeys`. Open Settings (`⌘,`) and choose AI access. Turn on "Let AI assistants use your notes", leave the level at Read and add, and make Personal private.
3. In the Claude Desktop row press Connect. The row should show an entry called `russmd` whose command ends in `target/release/russmd-mcp`, with `--data-dir` and `--notes` naming the folders from step 2. Press the Connect button under it. The row should say it is connected and where the copy of your file is, under `target/dev-data/backups/`.
4. Quit Claude Desktop and open it again. `russmd` should be among its local servers, with ten tools. Ask it: "What is in my daily note today?", then "Add a line to my daily note saying the check worked", then "Read my note called Home network". The first should be answered from the note. The second should add an entry headed with the time and "· Claude" to today's note, which the app shows, and a line to "Changes made by assistants" in the pane. The third should be refused, because Personal is private.
5. In the pane choose Full editing. Without restarting anything, ask Claude Desktop to tick a task in a note, such as one in "Kitchen sink". It should be able to. Then press Disconnect, and the Disconnect under the change it shows, and quit and reopen Claude Desktop: `russmd` should be gone and your other servers still there.
6. In the Claude Code row press Connect. The row should show the `claude mcp add` command. Press the Connect button under it. The row should say "Connected". If it goes back to "Not connected" while `claude mcp list` in a terminal shows `russmd`, Claude Code keeps the entry somewhere other than the pane looks: please say so.
7. Start a new Claude Code session, anywhere, and ask it to search your notes for "kickoff" and to add a line to the daily note. The entry should be signed "· Claude Code".
8. Press Disconnect in the Claude Code row, and the Disconnect under the command it shows. `claude mcp list` should no longer show `russmd`.
9. In the "Another assistant" row press Copy and paste into a text editor: it should be the configuration shown in the box.

**Milestone 8a as built.** These are the window features of milestone 8, which [`milestones-8-and-9.md`](milestones-8-and-9.md) calls 8a, built on 20 December 2026. Nothing else in the milestone's row was started. Each was checked by running a `driver` build against a sample folder under `target/`, written by `scripts/sample-notes.sh`, in Paper Light and Paper Dark at the driver's usual 1200 by 760, reading the screenshots beside the mockup and comparing the notes folder and the files beside the settings on disk after each change. Every run was made with `--no-hotkeys`, with `--notes` and `--data-dir` under `target/`, and no test build was left running. The driver cannot open a native menu, cannot drag the window itself, and its screenshots do not show the traffic lights or the window's blur; what that leaves unchecked is listed at the end, with steps.

One of the seven could not be checked as it will really run. A note a sync client has not downloaded was built from Apple's documentation and checked with stand-in files, because a file cannot be made that way by hand and a development build is never pointed at a sync client's folder. It has not been run against iCloud Drive or any other sync service.

```mermaid
flowchart LR
    input["A key, a menu item,<br/>the palette, a click or a drag"] -- "one named action" --> ws["The workspace"]
    scan["The scan of the notes folder"] -- "a note's flags first, and one still<br/>in the cloud is not read" --> notes[("Notes folder")]
    scan -- "folders, notes,<br/>which are in the cloud" --> ws
    ws -- "move a folder and fix its links,<br/>read a note, which fetches it" --> notes
    ws -- "the window's frame,<br/>widths, columns on show" --> window[("window.json")]
    ws -- "pin and unpin, and pins follow<br/>a move and a rename" --> pins[("pins.json")]
    ws -- "calendar open or shut, and<br/>private folders follow a move" --> settings[("settings.json")]
```

- Built: the Calendar row at the foot of the sidebar with its month calendar, and the Settings row under it (decisions 28 and 30; section 3.2); moving a folder by dragging it or from its menu (section 3.1); the pinned group at the top of the note list (section 3.1; the design document, section 7.2); resizing and collapsing the sidebar and the note list, and focus mode (sections 3.1 and 3.9; the design document, section 3); `⌘L`, `⌘B` and `⌘I` in the editor (section 3.7); a note still in the cloud shown as such and fetched when opened (section 3.6; the design document, section 8); and the window's layout remembered (section 3.4). Those sections say how each behaves.
- The pinned group was drawn in the mockup and written into the design document before it was built, as the plan asked. **The drawing is the building session's proposal and the user has not seen it.** It is two quiet labels, "Pinned" and "Notes", in the style of the sidebar's "Folders" label; a pinned row is otherwise an ordinary row.
- What is not UI is in `core`, in four new modules, each tested against temporary folders: `formatting` (what the three keys change, as a range to replace and a selection to leave), `layout` (the window's frame, the widths and their limits, `window.json`), `pins` (`pins.json`, and what a move, a rename and the Trash do to it) and `cloud` (telling a note that has not been downloaded). `dates` gained the month's weeks and stepping by months, `vault` gained `move_folder`, `settings` learnt to carry the private folders with a folder that moves, `markdown` to say which lines are code or front matter, and `library` and `index` to leave an undownloaded note unread.
- Tests: `core` has 409, up from 375, and the app 46, up from 43. `crates/mcp` is unchanged at 57.
- No dependency was added or changed. The resize handles are GPUI Kit's own, read from its source before use; the check for an undownloaded file is one bit of the flags the standard library already returns.
- New actions, each with a name: `ToggleCalendar`, `PreviousMonth`, `NextMonth`, `ShowThisMonth`, `ToggleSidebar` (`⌘\`), `ToggleNoteList`, `ToggleFocusMode` (`⌘⇧\`), `ToggleTaskAtCaret` (`⌘L`), `ToggleBold` (`⌘B`), `ToggleItalic` (`⌘I`), `TogglePinOpenNote`, `SetNotePinned` and `MoveFolder`. The View menu has Show or Hide Calendar, Sidebar and Note List and Enter or Exit Focus Mode, each named for what it would do next; a new Format menu has Bold, Italic and Toggle Task; File has Pin Note or Unpin Note; a note's menu has Pin Note or Unpin Note and a folder's has Move To. The palette has every one that makes sense without a row under the pointer. Opening an undownloaded note needed no new command.
- Nothing is written to the notes folder but notes. `window.json` and `pins.json` are beside the settings. After the runs the sample folder held no hidden file of the app's.

Seen in a run:

- The calendar, in both themes: the Calendar row at the foot with its chevron, and under it, when open, the month with a dot under each day that has a daily note, today filled with the accent and the day on the sheet in the neutral tint. A click on the row wrote `"show_calendar": true` to the settings file and the calendar was open at the next launch. A click on a day with a dot opened that day's note. The arrows stepped a month, and a click on the month's name came back to this month. The Settings row opened the Settings window.
- Columns, in both themes: the sidebar's edge dragged outwards stopped at 340 points and the note list's at 420, which is what a 1200-point window leaves once the sheet has its 440; the note list's dragged inwards stopped at 220; and a double click on either edge put its width back, to 198 and 280. `⌘\` hid and showed the sidebar; `⌘⇧\` hid both and brought back what had been on show. In focus mode `⌘⇧F` and typing brought the note list back. At 860 by 600 in Paper Dark all three columns were there and the sheet kept its width.
- The window's layout: `window.json` held the frame, the two widths and which columns were on show. A frame edited to 1000 by 700, and one moved to another place on the display, were used at the next launch; one placed far off any display was not, and the window opened centred at its usual size.
- The editor's keys, in Paper Light, with the file on disk compared after each: `⌘L` made a line a task and ticked it, and made a bullet a task; `⌘B` on a selection wrote `**gamma**`, `⌘I` then made it `***gamma***`, and `⌘B` again left `*gamma*`. With nothing selected `⌘B` wrote an empty pair with the caret inside, and a second press stepped out of it. Inside a fenced code block the keys changed nothing, and nothing in the read view. `⌘Z` undid one `⌘L` in one step. "Toggle Task" in the palette, which shows `⌘L` beside it, ticked the line.
- Pinned notes, in both themes: "Pin or Unpin Note" in the palette wrote `pins.json` and the note moved under "Pinned", with the rest under "Notes" and no hairline between the last pinned row and the second label. A folder showing only a pinned note had no "Notes" label. The note's menu read Unpin Note on a pinned note. Moving a pinned note with Move To, and renaming the folder it was in, each carried the pin, and the pins were there after a relaunch.
- Moving a folder, in both themes: Work dragged on to Personal took the selection tint and the ring on Personal and a chip with the folder's name under the pointer, and everything arrived under `Personal/Work/`. A link in one of its notes to `../assets/…` became `../../assets/…`, a relative link to another note was rewritten, a `[[Work/Ideas]]` link was left because it still resolved, the pin on a note inside moved with it, and `ai_private_folders` changed from `Work/Clients` to `Personal/Work/Clients`. Dropping Personal on its own child did nothing. Move To → Notes Folder on the menu put it back, and the links, the pin and the private folder with it. A folder dropped on the "Folders" label, which lit as a folder row does, went to the top level.
- A note still in the cloud, in both themes, with three sample notes named to a driver build as not downloaded (section 5.4): each row had its file name as its title in the secondary colour, no snippet, and a small cloud after the date. A click showed "Downloading this note from the cloud…" on the sheet for the two and a half seconds the stand-in took, then the note, and the row took its title and snippet from the file. A daily note named the same way went through the same from the week strip. A third, set to fail as a download that times out, showed "This note could not be downloaded from the cloud. Operation timed out (os error 60)." and kept its cloud; the whole error went to standard error. Search found an undownloaded note by its name.

Settled here without being asked, because the plan and the design left each open. Any of them can be changed.

- The calendar keeps the month it is showing when a standalone note is opened, and follows a daily note opened from anywhere. Days of the months either side are drawn faint and carry no dot.
- A menu item that shows or hides something is named for what it would do next: Show Calendar or Hide Calendar, Enter Focus Mode or Exit Focus Mode.
- The limits: the sidebar between 180 and 340 points, the note list between 220 and 460, and the sheet never under 440. The dividers draw nothing; the pointer changes over them, and a double click puts a width back.
- The note list has an action of its own to hide and show it, with no key. Focus mode remembers which columns were on show and brings those back.
- With the sidebar hidden the note list starts 28 points lower, and in focus mode the week strip starts 56 points further in, so that neither is under the traffic lights. Those figures were worked out from where the app places the lights; they were not seen, since the driver's screenshots do not show the lights.
- Hiding a column closes a search or a folder being named in it, and `⌘⇧F` or naming a folder brings the column back.
- Only the window's ordinary frame is remembered, not that it was full screen or zoomed. A column slides for 180 ms, easing out, and changes at once under Reduce Motion.
- The three keys have a Format menu of their own. `⌘L` on a line that is not a task makes it one, keeping a bullet or a number that is there; on several lines, those that are not tasks are made tasks first; when all are tasks they are all ticked, unless all are ticked already, and then they are all opened. Bold is `**` and italic `*`. With nothing selected a key writes an empty pair and puts the caret in it, and the same key again steps out of the pair or takes an empty one away. The keys do nothing in code, in front matter or in the read view.
- A pin is the app's own state on this Mac, in `pins.json`, keyed by notes folder, so it does not sync with the notes. It belongs to the note, so the note is pinned in every list that shows it; search results have no pinned group. There is no pin glyph on a row and no key. Pins follow a move or a rename made in the app and go when the note goes to the Trash; a change made outside the app, or by an assistant through `russmd-mcp`, leaves the pin behind on the old path, and such a pin is kept, unseen, in case the note comes back.
- A folder dropped on the "Folders" label goes to the top of the notes folder, and a folder's menu has Move To with the same places. A folder of the same name in the way is an error that is shown, not a merge. The folder it was moved into is opened in the tree.
- A private folder stays private when it, or a folder above it, is moved or renamed: `ai_private_folders` follows. Before this a renamed private folder kept its old path in the list, which no longer matched anything, so the folder was open to assistants under its new name. That was found by reading the code while building the move, and was not seen in a run before it was fixed; the commit's message says the folder "dropped out of the list", which is not quite what happened. The settings are saved after the move has succeeded, so for a moment in between the new path is not yet listed.
- An undownloaded note is listed by its file name, because its title is inside it. Search and the palette find it by that name only, backlinks do not count links inside it, and a rename elsewhere does not rewrite links inside it, since each of those would mean downloading it. Search results do not mark it.
- After a note has been fetched the app has the folder read again without waiting for the sync client to report a change.
- A message on the sheet now takes a second line when it is long. Before, a long error ran off both edges.

Departures from the plan and the design:

- The mockup spaces the calendar's weekday letters apart. GPUI 0.3.0 has no letter spacing, so they are drawn without it, as the first-level heading is (the design document, section 6).
- Section 3.6 said only that a file not yet downloaded is "shown as in the cloud; opening one fetches it". What that costs is now written there: until such a note has been opened, search, backlinks and the rewriting of links on a rename do not see inside it.
- The design gave the cloud's place and colour; its size, the gap before it, the absence of a snippet and the line on the sheet while a note downloads are additions, written into section 8.
- GPUI's debug check "Duplicate a11y node id", recorded in the notes on milestones 4 and 7, stopped the driver build once more, while the read view was being laid out during a long run of driver commands. The same steps run again in shorter runs did not stop, and it did not recur. It is still not found and is left, as before, with this milestone's VoiceOver work.

Seen in both themes: the calendar open, the columns hidden and dragged, the pinned group, a folder being dragged with its ring and chip, and the cloud row, the downloading line and a fetched note. The rest was seen in one theme or the other, since nothing in it depends on the theme. In Paper Light: the editor's keys, the remembered frame, the links, pins and private folders after a folder moved, and a download that fails. In Paper Dark: the calendar's arrows, month name and day click, the Settings row, and search finding an undownloaded note.

Not checked:

- A real sync service. Whether macOS reports the `SF_DATALESS` flag for a note in iCloud Drive, OneDrive, Dropbox or Google Drive as the documentation says; that listing the folder and asking for a note's flags leaves it undownloaded; that reading it downloads it and returns its text; how long the read waits and what error it gives with no connection; whether the sync client reports the file as changed afterwards; and whether a folder that is itself not downloaded is fetched by being listed, which Apple's note says can happen. Step 8 below is how to find out.
- The native menus on screen: View, Format, File → Pin Note and a folder's Move To submenu. The app's tests cover the titles the View and File items take; the driver prints a context menu's entries and cannot show one.
- The traffic lights over a hidden sidebar and in focus mode, and the window's blur behind the columns as they slide.
- Dragging and resizing the real window by hand, a second display, and a display taken away between two launches. The frame was edited in `window.json` and the app relaunched.
- The slide of a column, frame by frame, and the drag of a divider under a real pointer.
- A pinned note or a folder with pinned notes sent to the Trash, in a run: it would have put a sample file in the real Trash. `core`'s tests cover what happens to the pins.
- A pin carried when a note is renamed by its title as the app quits.
- The calendar at midnight, in a run with this milestone's build. `--now` exists for it and the week strip's turn was seen in milestone 4.
- An input method with `⌘B` and `⌘I`, and the keys in a very long note.
- VoiceOver on the calendar, the dividers, the labels of the pinned group and the cloud.

Steps for the user, against a sample folder. Steps 1 to 7 change nothing outside `target/`. Step 8 needs a folder in a real sync service; it uses a copy of the sample folder there, never your notes.

1. Write the sample folder and start the app: `scripts/sample-notes.sh`, then `cargo run --release -p russmd-app -- --notes target/sample-notes --data-dir target/dev-data --no-hotkeys`.
2. The calendar. Click Calendar at the foot of the sidebar: a month should open under it, with dots under the days that have a daily note. Click a day with a dot, then a day without one: the first opens that day's note and the second shows the day with no note made. Try the two arrows and the month's name. Click Settings under it. Open the View menu: it should offer Hide Calendar while the calendar is open.
3. The pinned group, which is the one thing here you have not seen drawn. Right click a note in the list and choose Pin Note. It should move to the top under "Pinned", with the rest under "Notes". Compare it with the note list in `docs/development/mockups/paper-glass.html`, and say whether the labels are what you want. File → Unpin Note takes the open note out again.
4. Moving a folder. Drag Work on to Personal: Personal should take a tint and a ring, and Work should arrive inside it with its notes and folders. Drag it from there on to the "Folders" label to bring it back. Then right click a folder and use Move To.
5. Columns. Drag the right-hand edge of the sidebar and of the note list, and double click an edge. Press `⌘\`, then `⌘⇧\` twice. With the sidebar hidden, and again in focus mode, look at the traffic lights: nothing should sit under them. This has not been seen by anyone.
6. The window. Move it and make it another size, hide the sidebar, quit with `⌘Q` and start it again as in step 1. It should come back where it was, the same size, with the sidebar hidden.
7. The editor. In any note put the caret on a line and press `⌘L` twice; select a word and press `⌘B`, then `⌘I`; press `⌘Z` three times. Open the Format menu and choose from it.
8. A note still in the cloud, when you want it tried. Copy `target/sample-notes` to a new folder in iCloud Drive, wait for it to upload, then in Finder right click two or three notes there and choose Remove Download, so that each shows a cloud. Start the app with `--notes` naming that folder and `--data-dir target/dev-data`. Those notes should be listed with a cloud after the date and with their file names as titles, and in Finder they should still show a cloud: listing them must not have downloaded them. Click one: the sheet should say it is downloading and then show the note, and its row should gain its snippet. Turn Wi-Fi off and click another: the sheet should say it could not be downloaded, and why. Please say what you see at each point, and remove the folder afterwards.

**Milestone 8b as built.** This is the first bundle, which [`milestones-8-and-9.md`](milestones-8-and-9.md) calls 8b, built on 20 December 2026: `Russ.MD.app` put together from scripts, the checks run on GitHub until that workflow was removed later the same day, and a workflow started by hand that builds, signs and notarises the app without cutting a release. [`release.md`](release.md) is its working reference and has the detail; this note says what was built, what was seen and what was not. It was built while the settings and themes of the milestone were being built by another session in the same checkout, so this part did its building in a copy of the repository under `target/` and committed only its own files.

**The signed build has run.** The user added the six secrets on 20 December 2026, after this part was first written up; no session saw, asked for or set any of them. It took four runs to get them right (below), and the fifth, run 50609011901, signed, notarised and stapled the app and the disk image and passed every check. The image downloaded from it passed all 42 checks of `scripts/verify.sh --notarised` on this Mac as well.

```mermaid
flowchart LR
    subgraph mac["Seen on this Mac"]
        direction TB
        b["scripts/bundle.sh<br/>Russ.MD.app, signed ad hoc"] --> v["scripts/verify.sh<br/>24 checks"]
        b --> d["scripts/dmg.sh<br/>disk image named UNSIGNED"]
        d --> v
        b --> run["Run from inside the bundle:<br/>name, icon, russmd-mcp found,<br/>found again after a move"]
    end
    subgraph gh["Seen in a run on GitHub"]
        direction TB
        c["Checks<br/>format on Linux, then<br/>clippy and tests on macOS"]
        s["Signed build, no secrets:<br/>stops and names all six"]
        p["Signed build, unsigned proof:<br/>build, bundle, image, checks"]
    end
    subgraph sec["Seen once the secrets were added"]
        direction TB
        k["Certificate into a keychain"] --> sg["Developer ID signatures"]
        sg --> n["Notarising and stapling,<br/>the app and then the image"]
        n --> vn["The notarised checks passing,<br/>on the runner and on this Mac"]
    end
    mac --> gh --> sec
```

- Built: `packaging/Info.plist` and `packaging/AppIcon.icns`; five scripts, `bundle.sh`, `dmg.sh`, `verify.sh`, `notarise.sh` and `make-icon.sh`; two workflows, "Checks" and "Signed build", then a third, "Release", and `scripts/ci-keychain.sh`; and [`release.md`](release.md). The bundle holds `russmd` and `russmd-mcp` side by side in `Contents/MacOS`, which is where the app's Connect looks for the server. The identifier is `md.russ.RussMD` (decision 9) and must not change once the app is in use, because macOS files a person's permissions and the login item under it. The version is the workspace's, `0.0.0`. Apple silicon only.
- No Rust was changed by this part, no dependency was added and no bundling tool is used. Everything the scripts call is part of macOS or of the Command Line Tools, and they write only under `target/`.
- **Opening at login was not built by this part.** It was in this part's brief and was built here too, but the session building the settings committed its own first, in the General pane it was already making (section 3.12, and the note on milestone 8c). Two versions of one switch would have been worse than either, so this part's was dropped before it reached `main` and the one on `main` was checked instead. It answers what the brief asked: a switch in Settings, two named actions (`SetLaunchAtLogin` and `OpenLoginItems`), the state read from macOS and not from the settings file, and one crate pinned exactly, `objc2-service-management` 0.3.2, under permissive licences. `SMAppService` needs macOS 13, and the app needs 15.
- The icon is an `.icns` made by `sips` and `iconutil` from `assets/brand/icon/icon-default.svg`. The Icon Composer file is not made: it is authored by hand in an app that has no command line, and that could not be done here. Whether the Xcode on GitHub's runner could compile one was asked in a run, and it can: Xcode 26.6 there has Icon Composer inside it, and its `actool` compiled an icon written by hand for the question into an `Assets.car` and an `.icns` ([`release.md`](release.md), section 2). What it drew was not looked at.
- Signing: `russmd-mcp` first, under its own identifier `md.russ.RussMD.mcp`, then the bundle, both with the hardened runtime. There are no entitlements. The app was read for each thing the hardened runtime takes away, and uses none; [`release.md`](release.md), section 3, lists them with the reason.

Seen on this Mac:

- The bundle assembles from a release build, and `codesign` verifies it. Run from inside the bundle against a sample folder, with `--notes`, `--data-dir`, `--clients-home` and `--no-hotkeys`, it started under its own name with its icon.
- `russmd-mcp` inside the bundle answered a scripted client, listing its tools and searching the sample notes. With a `driver` build in a bundle, the snippet in Settings → AI access and the change Connect proposed both named the server inside the bundle, and confirming wrote that path to a stand-in Claude Desktop configuration under `target/` and nowhere else. After the bundle was moved to another folder its signature still verified, the pane said the client was set up to start another copy and offered Repair, and Repair rewrote the path, kept a backup of the file, and the moved server answered.
- `scripts/verify.sh` passes the bundle on 24 checks, and the disk image on those and four of its own. Asked whether the same unsigned image is notarised, it fails the sixteen checks that should fail and passes the rest, and leaves nothing mounted.
- The disk image is 35 MB with its checksum beside it. The bundle is 104 MB, nearly all of it `russmd`.
- A bundle signed ad hoc with the hardened runtime and no entitlements ran as the bare program does: the window, the editor, the read view with its diagrams, Settings, Connect and Repair.
- The login row, with the stand-in for macOS (`RUSSMD_DRIVER_LOGIN`), in Paper Light and Paper Dark at the Settings window's 720 by 620: off, on after a click and off after another, waiting to be allowed with its amber line and the "Login Items…" button, a refused change with macOS's reason in amber, and the unavailable row of a development build. Nothing was registered with macOS at any point.
- What macOS really says, read once: a development build inside an ad hoc bundle, asked only for `SMAppService.mainApp`'s status, was answered "not found", not "not registered". That was seen with this part's own version of the call before it was dropped; the code on `main` makes the same call and reads both answers as off.

Seen in a run on GitHub. By the end of the day 26 runs had been made: thirteen of the signing workflow and the checks this part saw, and in all thirteen checks runs, about 38 macOS minutes of them, most started by pushes from the other sessions. [`release.md`](release.md), section 9, has the runs this part saw and their cost.

- The checks pass on GitHub: the format check on Linux in about ten seconds, then clippy with warnings as errors and the tests on `macos-26`. From nothing the macOS job took seven minutes, clippy just under three and the tests three and a half. From the build an earlier run saved it took 1 minute 21 seconds.
- A newer push cancels a run still going, and did, twice: the first two checks runs were cancelled by pushes from the other session, each after its building was done, one of them with all three checks passed, and neither kept its build. The workflow was changed for that: the build is now saved before the tests are run and not when the job ends.
- Three commits that touched only documents, and one that touched only the signing workflow, were pushed and started no run.
- The signing workflow with no secret set stopped after three seconds on a Linux runner, with an error naming each of the six and a summary saying none of them is set, and started no macOS runner.
- The unsigned proof passed in 16 minutes, 15 of them the release build from clean. On the runner the bundle assembled, `scripts/verify.sh` passed it on all 24 checks, both programs started and the server answered a client, the image was made and passed with the app inside it, and the artefact came back as `UNSIGNED-proof-of-assembly-Russ.MD-0.0.0-arm64-1a39491`, 35 MB, kept three days.
- The runner had macOS 26.7.3, Xcode 26.6 and Rust 1.100.1, a patch release on from this Mac's 1.100.0, and its Gatekeeper answers, so `spctl` there is a real check.
- With the secrets: the first signed run built for twelve minutes and then could not import the certificate, without saying why. The workflow was changed to try the secrets in a job of its own before building, and to say what is wrong with one. Two more runs each stopped in about ten seconds there, on a password that did not open that export of the certificate, and a third on `APPLE_API_KEY` holding the key's text rather than its ID. Each time the user set the secret again.
- The run that worked took 13 minutes: the release build 10 min 48 s, notarising and stapling the app 33 s, the disk image with its own notarising 48 s. Apple answered in well under a minute both times. Both programs and the image are signed by team 478SKTUXHT with a secure timestamp, and Gatekeeper accepts the app and the image as "Notarized Developer ID", on the runner's macOS 26.7.3 and on this Mac's 27.3.
- **The checks workflow was removed the same day, at the user's request,** because every push that touched code started a run on a macOS runner and used up the account's Actions allowance. The checks are run on this Mac before each push ([`release.md`](release.md), section 4).

Settled here without being asked. Any of them can be changed.

- The bundle is made by shell scripts and no packaging tool, in a new top-level folder, `packaging/`, for what goes into the app that is not a program. The `.icns` is committed, so that building the app does not depend on drawing the icon.
- `LSMinimumSystemVersion` is 15.0, GPUI Kit's own floor. Nothing was run on macOS 15.
- No entitlements file exists. `scripts/verify.sh` fails a bundle that has any, so one that appears by accident is caught.
- `scripts/bundle.sh` and `scripts/dmg.sh` refuse to write outside `target/`.
- A disk image is named as the app's only when it is signed. An unsigned one is `Russ.MD-<version>-arm64-UNSIGNED.dmg`, on a volume called "Russ.MD UNSIGNED".
- The workflows name the runner, `macos-26`, and not `macos-latest`, so the system under the build changes when the file does. They use the runner's own Rust and print its version; nothing pins the compiler, and this Mac has no toolchain file either.
- The format check runs on Linux and clippy and the tests on macOS, for the reason in [`release.md`](release.md), section 4. The checks ignore more than the brief asked: `packaging/**`, `scripts/**` and the signing workflow as well as `docs/**` and the top-level markdown files, because none of the three checks reads them. That workflow was removed later the same day, at the user's request, and the checks run on this Mac.
- The dependency cache is GitHub's own `actions/cache`. `Swatinem/rust-cache` is the usual choice and is LGPL-3.0; with GitHub's own, no workflow here runs third-party code. Every action, GitHub's included, is pinned to a commit, with the version in a comment.
- The signing workflow has a first job on GitHub's cheapest runner that is told only whether each secret is set. A second job, on a macOS runner of its own, looks at their form, imports the certificate, signs a small program with it and asks the notary service whether it accepts the key, before anything is built. On the runner that builds the app, the programs are built before any secret is written to it. `KEYCHAIN_PASSWORD` stays a secret, as the brief named it, though the runner could make one up.
- The app is notarised and stapled, and then the disk image is signed, notarised and stapled too, so that the file a person downloads carries its own ticket. That is two waits on Apple and not one.
- The signed build was first made from clean every time. At the user's request it now keeps its dependencies between runs, from `main` only and saved before any secret reaches the runner; that has not yet run. Its artefact is kept 14 days and is named with the version and the commit; the unsigned proof is kept 3.
- The unsigned proof is a second choice on the same workflow, not a workflow of its own, so that it cannot drift from the signed one.
- The signed app's version is whatever the workspace says, which is `0.0.0`, and `CFBundleVersion` is the same. A real version and a rising build number belong to the release.

Departures from the brief and the plan:

- Opening at login, as above.
- The brief asked for `russmd-mcp` and `russmd` to be signed with the hardened runtime, and then the app. `codesign` is called twice and not three times: signing a bundle signs its main program, so a call for `russmd` alone would be done again by the call for the bundle. Both programs have the hardened runtime, and `scripts/verify.sh` checks each.
- Section 10 and decision 29 describe a release cut by a version tag. This part's workflow is started by hand and attaches the image to the run, which is what it was for. The release workflow was then written at the user's request, ahead of 8e, and has not run.
- The plan's milestone row lists the app icon without saying which. What exists is the `.icns`; the Icon Composer icon is still to be made.

Not checked:

- The release workflow, the GitHub Release and the cask: no tag has been pushed.
- The app opened from the Finder as a person would open it. Every run here was from a terminal with a sample folder, because a release build opened plainly is the installed app, with the real settings. The signed image was checked by `scripts/verify.sh`, which opens it read-only, and was not installed. So nobody has seen the first-run choice in the bundled app, Gatekeeper's dialog, the app in `/Applications`, or the wording of macOS's permission prompts.
- The checks that wait for a signed app: LanguageTool for Desktop, a real Claude Desktop and a real Claude Code, opening at login, and an image fetched over plain `http` from a real site.
- Opening at login for real. Registering is the one thing that cannot be tried without changing what this Mac does at login, and it was not done. The release build of the row inside a bundle has not been looked at either: the driver that takes the screenshots runs only in a development build, and a development build never asks macOS. A release build in an ad hoc bundle was started once with Settings open, which asks macOS for the status, and ran without fault until it was closed.
- An app opened straight from its disk image or its download folder. macOS runs such a copy from a temporary place that is gone at the next login, so a login item registered from there would point at nothing. The switch did not guard against it when this was written. This part's dropped version did, and its test of the path was carried over on 20 December 2026, with milestone 9: in such a copy the switch is now off and unavailable and asks for the app to be moved to Applications (the note on milestone 8c).
- macOS 15, and any Mac but this one.

Steps for the user. Steps 1 and 2 were done on 20 December 2026; step 3 gets the signed app; steps 4 to 8 are the checks that have waited for it. The app in these steps is the real one, with real settings, so choose a sample folder as its notes folder until you mean to use it: `scripts/sample-notes.sh` writes one to `target/sample-notes`.

1. Add the six secrets to the repository: `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `KEYCHAIN_PASSWORD`, `APPLE_API_ISSUER`, `APPLE_API_KEY` and `APPLE_API_PRIVATE_KEY`. [`release.md`](release.md), section 6, says what each holds, where it comes from and how to set it from a terminal without it touching the clipboard. They are the same six as Token Use's. Do not paste a value into a conversation with an assistant.
2. Run the workflow: on GitHub, Actions → Signed build → Run workflow, with `kind` left at `signed`; or `gh workflow run signed-build.yml -f kind=signed`. It takes about 13 minutes. If it stops, the run's summary says why in plain words, and [`release.md`](release.md), section 7, has a table of what each message means. Done: run 50609011901 made `Russ.MD-0.0.0-arm64-signed-d093fa0`, kept until 3 January 2027.
3. Download the artefact from the run's page, open the disk image and drag Russ.MD to Applications. Open it. macOS should say it was downloaded from the internet and that Apple checked it, and offer Open. Say so if it says anything else. `scripts/verify.sh --notarised <the image>` repeats on this Mac the checks the workflow made.
4. LanguageTool for Desktop: the steps in the note on milestone 2, with the signed app in place of the bare program, in the editor and then in the capture panel. The result is recorded whichever way it goes, and decides whether question 3 of section 9 is needed.
5. Opening at login: step 5 of the note on milestone 8c, with the app in `/Applications` and not run from the disk image. Two things to add to it. Nothing in the app tells being opened at login from any other launch, so it should open its window as usual; say if you would rather it started with only the menu bar icon. And if the switch stays off and the row gives a reason from macOS, say what the reason was.
6. A real Claude Desktop and a real Claude Code: the nine steps at the end of the note on milestone 7. The path Connect writes should now be `/Applications/Russ.MD.app/Contents/MacOS/russmd-mcp`.
7. The permission prompts. Copy `target/sample-notes` into Documents, or into iCloud Drive, and choose the copy as the notes folder; then quit the app and open it again. macOS should ask whether Russ.MD may use that place, either when the folder is chosen or, more likely, when the app next reads it without your choosing it, and the sentence from `Info.plist` should be under macOS's own. Say when it asked and whether the wording is right.
8. An image from a real site. In a note, add an image by an `https://` address and then by a plain `http://` one. The first should arrive in `assets/`. The second is expected to be refused by macOS, since the bundle allows no exception; say what the app shows, and whether you want plain `http` allowed (section 7, "Fetching an image over plain `http`").
Nothing needs doing about the unsigned proof on the Actions page: it is named UNSIGNED, it is not the app, and GitHub removes it after three days.

**Milestone 8c as built.** These are the settings and themes of milestone 8, which [`milestones-8-and-9.md`](milestones-8-and-9.md) calls 8c, built on 20 December 2026. Each was checked by running a `driver` build against a sample folder under `target/`, written by `scripts/sample-notes.sh`, reading the screenshots and comparing the settings file, the files beside it and the notes folder on disk after each change. The settings were looked at in Paper Light and Paper Dark, in the Settings window at its own 720 by 620 and in the main window at the driver's usual 1200 by 760; the themes were looked at one by one, all fifteen. Every run was made with `--no-hotkeys`, with `--notes` and `--data-dir` under `target/`, and no test build was left running. Nothing was registered with macOS, nothing was installed, and no system setting was changed.

```mermaid
flowchart LR
    table["The design document,<br/>section 5.6"] -- "a test compares them<br/>value for value" --> bundled["Thirteen theme files,<br/>compiled into the app"]
    folder[("themes/ beside<br/>the settings file")] -- "read at launch and when<br/>Settings comes forward" --> themes["The app's list of themes"]
    bundled --> themes
    paper["Paper Light and Paper Dark,<br/>in code, with the accent setting"] --> themes
    themes --> picker["The theme picker"]
    themes --> surfaces["Every window, the capture panel,<br/>the quick entry box and exports"]
    macos[("macOS:<br/>Login Items")] -- "asked each time<br/>Settings comes forward" --> row["Open at login"]
    row -- "SMAppService, from the<br/>installed app only" --> macos
```

- Built: the editor's font, size and line width (sections 3.12 and 4.1; the design document, section 6.1); the daily folder's name and reopening the last note at launch (section 3.2); opening at login (sections 3.3 and 3.12); the thirteen bundled themes and themes as JSON files in a themes folder (section 4.1; the design document, sections 5.6 and 7.10). Those sections say how each behaves. Settings gained a pane, General, and the Appearance pane a group, "Your own themes"; both were written into section 7.10 of the design document before they were built.
- **Not built: the update check.** Whether the app needs a notice of its own beside `brew upgrade` is an open question for the user (section 10; decision 29), so nothing was built and Settings has no row for it.
- What is not UI is in `core`, tested against temporary folders. Three modules are new: `resume` (the last note, `last-note.json`), `login` (what macOS says about opening at login, and telling an installed copy from a bare program) and `theme_file` (a theme as a JSON file). `theme` changed shape: the fixed table of themes became a value, `Themes`, that holds the two Paper themes, the bundled files and whatever the themes folder adds, with the files it could not use. `settings` gained the five new keys and their limits. The daily folder's name, a constant until now, is passed to everything that asked for it: `daily`, `library`, `links`, `vault`, `assistant` and `index` in `core`, and the tools of `crates/mcp`, which read it from the same settings file.
- Tests: `core` has 435, up from 409, and the app 47, up from 46. `crates/mcp` has 58, twelve of them through the protocol. One of `core`'s reads section 5.6 of the design document and compares all thirteen themes with the files, nine values each.
- One dependency is new, pinned exactly: `objc2-service-management` 0.3.2 (Zlib, Apache-2.0 or MIT), the generated bindings to `SMAppService` from the family of crates the app already uses for AppKit, with only the features that one class needs. Writing the four messages by hand was the alternative; the bindings carry the types and the error handling and add one small crate.

Seen in a run:

- Settings → Editor: choosing Serif, clicking the Size slider and the Line width slider wrote `editor_font`, `editor_text_size` and `editor_line_width` to the settings file, and the edit view and the read view of the open note followed at once, in both Paper themes. `⌘−` twice, `⌘=` and `⌘0` took the size to 18, 19 and back to 16.
- Settings → General: typing `Inbox` as the daily folder's name was refused in the warning colour and the setting left alone; `Journal` was saved. The old `Daily` folder stayed where it was and its notes became ordinary notes, with no dots in the week strip; Today made `Journal/2026-12-19.md` with its heading. Nothing hidden was written to the notes folder.
- With "Reopen the last note" on, the app wrote `last-note.json` beside the settings and opened that note at the next launch in place of today's. The folder beside the settings held `settings.json`, `window.json` and `last-note.json` and nothing else.
- Open at login, in a bare program: the switch is off and unavailable, with "Only the installed app can be opened at login". With the stand-in of section 5.4: off, then on after a click; the state that waits for approval, with its caption in the warning colour and a "Login Items…" button; and a refusal, with what macOS said under the switch. One test asks the real `SMAppService` for its status, which registers nothing; for an unbundled program it answers that it has no such service.
- All fifteen themes, each started with `--theme`: the main window in the edit view and the read view, with a note holding links, a ticked and an unticked task, a block of Rust and a Mermaid diagram; the capture panel and the quick entry box, each with a line typed in; and the Settings window. In every one the code took the theme's four syntax colours, the diagram its sheet, text and hairline colours, and the caret, links and ticked box its accent. No run stopped or panicked.
- The picker with "Follow the system" on, five light themes above ten dark, and off, all fifteen in one set; choosing Tokyo Night repainted the Settings window and the main window at once and wrote `"theme": "tokyo-night"`.
- The themes folder. Open Folder made `themes/` beside the settings, with "How to add a theme.txt" in it. Five files were then put there. `harbour.json` (a name, an appearance and `colours`) and `Morning Paper.json` (neither a name nor an appearance, and spelt `colors`) were listed, the second under its file's name among the light themes. `night.json` (an accent written as a word), `broken.json` (not JSON) and `Dracula.json` (the name of a bundled theme) were left out and named under the button with their reasons. Harbour was chosen and drew every window. With its file taken away the next launch used a Paper theme and left the setting alone; with the file put back, the launch after that was in Harbour again. `--theme` with a name no theme has ends the run with a sentence saying so.

Settled without being asked, each because the plan or the design left it open:

- The font is a choice of three families, System, Serif and Monospaced, all of which macOS ships; the app still bundles no font. It applies to the body of a note. Headings stay in the serif and code in the monospace.
- The size runs from 13 to 22 points, 16 by default, in whole points, and everything in a note scales with it; the edit view stays half a point smaller than the read view, as it was. The line width runs from 480 to 960 points in steps of 40, 640 by default. Neither touches exports, the capture panel or the quick entry box.
- The size has three menu items in View, with `⌘+`, `⌘−` and `⌘0`, beside the slider. The plan's keyboard table had no keys for it.
- A pane called General, first in the list, for what happens at launch and for the daily folder. The plan listed launch at login under Shortcuts and gave the other two no pane.
- Renaming the daily folder moves and renames nothing. Notes in the old folder stay where they are and become ordinary notes; the app never moves a folder of notes because a setting changed. The name cannot be `Inbox`, `assets` or the assistant's folder, cannot hold a `/` or a `:`, and cannot start with a full stop.
- The last note is kept in a file of its own beside the settings, not in the settings file, because it changes every time a note is opened and the settings file is the user's to read.
- Opening at login has no key in the settings file, and only a release build running from inside an app bundle will register. A development build never does, whatever is clicked.
- Added on 20 December 2026, with milestone 9: nor does a bundle that macOS runs from a temporary copy, as it does for an app opened from its disk image or from Downloads before it has been moved (App Translocation). `core::login::unavailable` tells such a copy by an `AppTranslocation` component in its path, a whole component and nothing less, and its test covers the path macOS gives one, an installed copy, a copy on a mounted volume and folders of the user's whose names hold the word. The switch is then off and unavailable, and its caption, in the warning colour, reads "macOS is running this copy from a temporary place. Move Russ.MD to your Applications folder and open it from there to use this". It comes from the code 8b set aside, adapted to the row on `main`. With the stand-in set to `translocated` it was seen in Paper Light and Paper Dark, and a click on the switch changed nothing. A real translocated copy has not been run: that needs the signed app opened from its disk image, which is step 5 below.
- The theme file's format: a `colours` object, read as `colors` too, with the nine token names of the design document; an optional `name` and `appearance`; the file's name as the theme's id. It is not GPUI Kit's theme format, which names some eighty colours where the design derives everything from nine (section 4.1).
- A file may not take the name of a theme the app already has, so a bundled theme cannot be replaced from the folder and a saved setting never changes its meaning. To change a bundled theme, copy its values into a file with another name.
- The themes folder is read when the app starts and when Settings opens or comes forward. Nothing watches it.
- The picker's two choices are one above the other again. The design had put them side by side to keep the accent row in view, which worked with one theme of each kind. With fifteen, the pane scrolls.
- The only thing the app writes into the themes folder is the note that explains the format, once, when the folder is made.

Departures from the plan:

- The bundled themes are in `crates/core/themes/`, not `assets/` as the source tree in section 5.3 had them. They are compiled into `core` and read by its tests, and `core` has no business reaching outside its own crate for them. Section 5.3 now says so.
- Section 3.3 put launch at login in the Shortcuts pane. It is in General.
- Section 4.1 said a theme dropped into the folder "adds it to the picker". It does when Settings next opens or comes forward, not the moment the file lands.

Not checked:

- **Opening at login for real.** Registering needs the installed, signed app, and no test build may register a login item on this Mac. What macOS shows in Login Items, whether the app then opens at login, whether it opens with or without its window, and the state that waits for approval have been seen only as the stand-in draws them.
- The bundled themes' values against their upstream definitions, and each theme's licence. The design document, section 5.6, asks for both before release. The values are the design document's, checked value for value by a test; where the design document got them is not checked.
- The glass in each theme. A driver screenshot does not show the window's blur, and it flattens the glass over white, which makes the sidebar and the note list of every dark theme look greyer and fainter than they will be. Solarized Dark and One Dark, whose text is a mid grey by their authors' choice, were the faintest; with the glass set to 100% all three columns were clear to read in both, and in Solarized Light. How they read over a real desktop at the default 70% has not been seen.
- The Finder opening the themes folder. The stand-in of section 5.4 was used, so the folder and its note were seen on disk and no Finder window was opened.
- The folder being read when the Settings window comes forward. The driver does not make a window the active one, so the re-reading was seen when Settings was closed and opened, and the same code runs when it comes forward.
- The three new items in the View menu, as macOS draws them. The driver cannot open a menu.
- An input method in the daily folder's name field, VoiceOver on the new rows, and Increase Contrast, which is not built yet.

Steps for the user. Steps 1 to 4 use a sample folder and change nothing outside `target/`. Step 5 needs the signed app from the disk image, and changes one thing on your Mac that it then changes back.

1. Write the sample folder and start the app: `scripts/sample-notes.sh`, then `cargo run --release -p russmd-app -- --notes target/sample-notes --data-dir target/dev-data --no-hotkeys`.
2. The editor's text. Open Settings (`⌘,`) → Editor. Choose each font, drag Size and Line width, and press each Reset. Then in a note press `⌘+`, `⌘−` and `⌘0`, and open the View menu to see the three items.
3. General. Turn on "Reopen the last note", open any note, quit with `⌘Q` and start the app again: it should open on that note, not on today's. Type `Inbox` as the daily folder's name, then `Journal`: the first should be refused and the second saved, with the old `Daily` folder left as it was. "Open at login" should be off and unavailable, because this is not the installed app.
4. Themes. In Settings → Appearance choose several themes with "Follow the system" on and off, and look at a note with code and a diagram in each ("Read view tour" has both), at the capture panel (File → Quick Capture) and at the quick entry box (a click on the menu bar icon). Look at Solarized Dark and One Dark over your own desktop: if the sidebar is too faint, say so, or raise Glass in the same pane. Click Open Folder: the Finder should show a folder with "How to add a theme.txt" in it. Copy the example from that note into a file called `harbour.json` there, come back to Settings, and Harbour should be among the dark themes. Change one of its colours to a word such as `teal` and come back again: the theme should go and the file be named under the button with the reason.
5. Opening at login. First open the signed app straight from its disk image, without moving it, and open Settings → General: "Open at login" should be off and unavailable, asking for the app to be moved to Applications. Quit it. Then, with the signed `Russ.MD.app` in `/Applications`, open Settings → General and turn on "Open at login". System Settings → General → Login Items should list Russ.MD under "Open at Login". Log out and in: Russ.MD should be running. Turn it off in System Settings and bring Russ.MD's Settings forward: the switch should now be off. Turn it on and off once more from Russ.MD and see Login Items follow. If the switch says the change waits for your approval, the "Login Items…" button should open that page of System Settings. Finish with the switch as you want it.

**Milestone 8d as built.** This is the polish of milestone 8, which [`milestones-8-and-9.md`](milestones-8-and-9.md) calls 8d, built on 20 December 2026: Increase Contrast, the typography pass, the last of the motion, the stray temporary files, the cost of the shaders, the menus, accessibility names, and the traffic lights. Each was checked by running a `driver` build against a sample folder under `target/`, in Paper Light and Paper Dark, with `--no-hotkeys` and with `--notes` and `--data-dir` under `target/`. No system setting was changed, VoiceOver was not turned on, no new permission was asked for, and no test build was left running. Two things in it cannot be seen by a test run at all, the menus as macOS draws them and anything VoiceOver says, and those are left with steps below.

- Built: Increase Contrast (the design document, section 10); the slide of the edit and read switch, the cross-fade between the two views and the drawn tick of a task (the design document, section 9); moving the temporary files of saves that were cut short to the Trash at start-up (section 7); the menu bar brought to what macOS expects (section 3.9); a role, a label and a state for every control that lacked one (the design document, section 10); and the fix for the "Duplicate a11y node id" stop.
- Looked at and recorded, with nothing to build: the typography, and what compiling the shaders at launch costs.
- What is not UI is in `core`. One module is new: `stray`, which tells the app's own temporary files from everything else and moves them to the Trash. The contrast derivation is in `core::theme`. In the app, `motion` is new: every duration, and the question of Reduce Motion, go through it.
- Tests: `core` has 448, up from 435, and the app 51, up from 47.
- No dependency was added.

Seen in a run:

- Increase Contrast, with `--increase-contrast`, in both Paper themes: the hairlines, the tints and the secondary text change as section 10 of the design document says, in the main window, Settings, the capture panel and the quick entry box.
- Motion, slowed with the driver's stand-in so that the frames between the two ends can be looked at: the raised half of the switch sliding from one label to the other; both views of a note on the sheet for the length of the cross-fade; a tick being drawn across its box; and each of the three as a plain fade when the stand-in for Reduce Motion is on.
- Stray files: a file named as the app names a save's temporary file, old and with a writer that is no longer running, was moved to the Trash at start-up and named on standard error. Four look-alikes planted beside it stayed: one written a moment ago, one with another extension, one not hidden, and one whose writer is still running.
- The shaders, timed on 20 December 2026 on an Apple M5 Pro: compiling GPUI's shader source took 114 to 122 ms the first time and half a millisecond afterwards, in the same process or a new one, because macOS keeps the compiled library. A launch of the optimised build showed its window in 150 to 210 ms. It was timed outside the app, from a script, and on this Mac only (section 7; [`spikes.md`](spikes.md)).
- The menu bar, printed as AppKit holds it, not as it is drawn: the app menu with About, Settings, Services, the three Hide items and Quit; a Window menu with Minimise and Zoom, where macOS lists the open windows itself; Enter Full Screen at the foot of View with `⌃⌘F`; `⌥↩` beside Follow Link and `⌘+` beside Make Text Bigger; and the Services menu still the one macOS fills after the bar had been rebuilt four times.
- The accessibility tree, woken from inside the app and written to a file for each window: every control in the main window, the palette, search, find in note, the callouts, the six panes of Settings and the quick entry box has a role and a label, and the ones with a state give it (selected, expanded, toggled, or a value).
- The duplicate id, on demand: with the tree awake, opening a note with two second-level headings in the read view stopped a debug build every time. After the fix a run through every screen, with the tree awake throughout, did not stop.
- Where macOS has the three window buttons, read from the window itself and marked on the driver's screenshots: 16 to 76 points from the left and 18 to 32 from the top, whatever is on show. With the sidebar hidden they are above the search field, which starts 8 points below them. In focus mode they are on the sheet, to the left of the week strip, whose first control starts about 24 points past them.

How the duplicate id came about:

```mermaid
flowchart LR
    note["A note with two<br/>second-level headings"] --> blocks["The read view's own block<br/>for each heading"]
    blocks -- "each named its text<br/>'heading'" --> wrap["GPUI Kit's wrapper round a<br/>custom block, which has no id"]
    wrap --> same["Two elements with<br/>one id path"]
    same -- "only once an assistive<br/>program has asked" --> tree["GPUI's accessibility tree:<br/>the second is refused, and<br/>a debug build stops"]
```

Settled without being asked, each because the plan or the design left it open:

- A stray file goes to the Trash; it is not deleted. A file is the app's own only if its name is exactly what an atomic write makes, a dot, the file's name, the writer's process number and `tmp` or `new`, for a kind of file the app writes. It is left alone unless it has not been touched for ten minutes and its writer is known to be gone. Nothing inside a hidden folder is looked at, and no link is followed.
- `--increase-contrast` draws one run as Increase Contrast asks, so that it can be looked at without the system setting. In a `driver` build two environment variables slow every motion down and stand in for Reduce Motion, for the same reason.
- The tick is painted over the box GPUI Kit's text view draws, because the library gives no say in how its own tick appears.
- About Russ.MD opens the panel macOS provides, which reads the name, the version, the icon and the copyright from the bundle. The app draws no About window of its own.
- Full screen is in the View menu as Enter Full Screen and Exit Full Screen, with `⌃⌘F`, and Minimise (`⌘M`), Zoom, Hide Russ.MD (`⌘H`), Hide Others (`⌥⌘H`) and Show All are named actions, in the menus and the palette. The plan's keyboard table had none of them. There is no Help menu, because the app has no help to show yet.
- "Find in Note…" and "Search All Notes…" end in an ellipsis, since each opens a field and waits.
- Two things are put right in the menu bar after GPUI has built it, through AppKit: a key equivalent of Return or Tab, which GPUI hands over as the key's name, and the Services menu, which macOS takes once and which is therefore carried from each bar to the next.
- A diagram and a search result are buttons to assistive software; a theme tile, an accent, an access level and the two halves of a switch are radio buttons that say which is selected; a folder's chevron says whether it is open. The capture panel and the quick entry box are named "Quick capture" and "Quick entry" as groups, not as windows: macOS puts a window that has a title in the Window menu, where a panel does not belong.
- A place asked for in one note is forgotten when the note is left. It was kept, and drawing its mark in the next note could reach past the end of that note's text and stop the app. This was found while looking for the duplicate id and is a fault in milestone 5's find in note, not in accessibility.
- `driver` builds gained four keys, none of them in a release build: one prints the menu bar as AppKit holds it, one has the app ask its own windows for their accessibility children (which is what wakes GPUI's tree), one writes each window's tree to a folder, and one prints where the window buttons are.

Departures from the plan:

- Row 8 asked for the duplicate id to be found "with VoiceOver running". It was found without it: the app asking its own window for its accessibility children wakes the same tree.
- Letter spacing is not drawn anywhere, because GPUI 0.3.0 has none. The design document now says so where it gives a spacing.

Not checked:

- **The menus on screen.** The driver cannot open one. Their items, order, keys and dimming were read from AppKit; how they are drawn was not seen. The Services menu was not opened, so it was never filled. Minimise, Zoom, Hide and full screen were not run: the driver's window is never the active one, and full screen was not put on the user's display.
- **VoiceOver.** Nothing was heard. The tree says what each control is called; it does not say what VoiceOver does with it, in what order it moves, or whether the editor's text is read well.
- The tasks' checkboxes in the read view. They are GPUI Kit's, and have no place in the tree, so assistive software cannot find or tick one. A task can still be ticked in the edit view with `⌘L`.
- The capture panel's name. The tree of the quick entry box was read with its name; the capture panel is the same view and was read only before the name was added.
- The window buttons as macOS draws them. Their place was read and set beside the app's drawing; their colour over the sheet in a dark theme and their marks under the pointer were not seen.
- The About panel's contents in the bundle, and Increase Contrast and Reduce Motion with the real system settings.
- Motion at its real speed, which lasts a few frames.
- A stray file in a notes folder that a sync client keeps.

Steps for the user. They use a sample folder and change nothing outside `target/`, except where a step says it uses a system setting, which is the user's to turn on and off.

1. Write the sample folder and start the app: `scripts/sample-notes.sh`, then `cargo run --release -p russmd-app -- --notes target/sample-notes --data-dir target/sample-data --clients-home target/sample-home --no-hotkeys`.
2. The menus. Open each in turn and compare it with section 3.9. In the app menu, About should show a panel, and Services should fill when it is opened. In View, choose Enter Full Screen (`⌃⌘F`): the item should then read Exit Full Screen. In Window, try Minimise (`⌘M`) and Zoom, and check the window is listed once. With the main window closed (`⌘W`), Window should offer Russ.MD to bring it back. Go → Follow Link should show `⌥↩`, and View → Make Text Bigger `⌘+`.
3. The window buttons. Press `⌘\` to hide the sidebar and `⇧⌘\` for focus mode, in a light and a dark theme: the three buttons should sit clear of the search field and of the week strip.
4. Motion. Switch between Edit and Read with `⌘E`, and tick a task in the read view. With System Settings → Accessibility → Display → Reduce Motion on, each should be a plain fade.
5. Increase Contrast. Either start the app with `--increase-contrast` added, or turn it on in System Settings → Accessibility → Display and bring the window to the front: hairlines should be stronger and the grey text darker.
6. VoiceOver. Turn it on with `⌘F5` and move through the sidebar, the note list, a note in each view, the palette (`⌘K`), search (`⇧⌘F`), find (`⌘F`), each pane of Settings, the capture panel and the quick entry box. Each control should be named, and rows and switches should say their state. A diagram is announced as a button; a task's checkbox in the read view is not announced at all. To see that the stop has gone, run a debug build (`cargo run -p russmd-app -- …` with the same options) with VoiceOver on and open a note with several second-level headings in the read view.
7. Stray files. With the app closed, make an empty file in `target/sample-notes` called `.Kitchen sink.md.99999.tmp` and set its date back, for example `touch -t 202601010000 "target/sample-notes/.Kitchen sink.md.99999.tmp"`. Start the app: the file should be in the Trash and named on standard error, and nothing else in the folder should have changed.

**Milestone 9: the proof, and its answer.** Milestone 9 was to begin by proving one paragraph end to end on `gpui_kit::base::text::editor_host`: typing, the caret, selection and an input method (section 5.2). It was built and run on 20 December 2026, and **the proof holds**. The milestone goes on.

- What was built: a window, opened by a key in `driver` builds only, holding one paragraph. The paragraph's source is given to `editor_host` unparsed, as one run of text, and `editor_host` lays it out, wraps it and paints it, with the selection behind it and the marks `**` dimmed through the colours it takes for one render. It hands back where the text went. Everything else is the app's: the text and the selection (`core::inline::Buffer`, with 17 tests), the caret, the keys, the mouse, and the eight questions macOS asks a text view (`EntityInputHandler`), answered in UTF-16 as macOS counts.
- Typing: characters typed through the driver went in at the caret and replaced a selection; `⌫` and `⌦` took a whole character as a reader sees one, an emoji included.
- The caret: painted where `editor_host` says the offset is, as tall as the type. Left and right step by character, `⌥` by word, `⌘` to the ends of the row, and up and down keep their column across rows of different lengths. At the place a row wraps, one offset is both the end of the upper row and the start of the lower; the module's own notion of which (`CaretAffinity`) was enough to keep the caret on the row it was put on.
- Selection: with shift and each of those keys; by a click, a shift-click, a double click (the word) and a triple click (all of it); and by dragging across rows. It is painted by `editor_host` behind the text, across three wrapped rows in the run.
- An input method: the messages macOS sends a text view while text is composed (`setMarkedText:selectedRange:replacementRange:`, `insertText:replacementRange:`, `firstRectForCharacterRange:actualRange:`, `characterIndexForPoint:` and the three that read the state back) were sent to GPUI's own view in the running window, as a script: a Pinyin input method composing `ni hao` a stroke at a time and committing 你好, a dead key (`´` then `é`), and the accent menu of a held key replacing the letter before the caret. After every step the view's marked range, selected range and text were what an input method would expect, counted in UTF-16 across an emoji of two units; the composed text was drawn underlined with the paragraph re-wrapping under it; and the rectangle given for the candidate list was where the composed text was on the screen.
- Seen in Paper Light and Paper Dark, with no stop in any run.

What it did not show:

- **A real input method, with a person typing.** No test run may switch the Mac's input source, so no input method program took part: what was proved is that the view answers its messages correctly, not how the candidate window sits or how composing feels. It is step 1 below.
- More than one block. The proof says nothing about a caret moving between blocks, a block that is off the screen, or a long note. `editor_host` reports only the blocks laid out in the frame, which the rest of the milestone has to work within.
- One thing to carry into the build: within a single event macOS asks where the composed text is before the frame that draws it, so the answer comes from the frame before. The start of the composed text has not moved, so the candidate list is placed correctly; a rectangle for its end can be a frame stale.

Step for the user, once the inline style is in Settings: choose a Chinese or Japanese input source in the menu bar, type a few words into a note in the inline style, and check that the composed text is underlined where the caret is, that the candidate list sits under it, and that choosing a candidate puts it in the text. Then hold `e` for the accent menu, and type `⌥E` then `e`.

**Milestone 9 as built.** The inline editor option was built on 20 December 2026, after the proof held, by the session that made the proof; a second session checked it the same day, put right what it found wrong and wrote it up. Every check was made by running an optimised `driver` build against a sample folder under `target/`, written by `scripts/sample-notes.sh`, with `--no-hotkeys` and with `--notes` and `--data-dir` under `target/`. In the second session's runs `RUSSMD_DRIVER_KEEP_CLIPBOARD` was set, so the clipboard was not touched, and `RUSSMD_DRIVER_EXPORT_DIR`, so Save wrote under `target/` with no panel. No system setting was changed, nothing was registered and no test build was left running.

- Built:
  - **The setting.** Settings → Editor has a new first group, Editing, with "Editor style": Source or Inline (experimental), Source by default (sections 3.12 and 5.2). Choosing one changes the open note at once.
  - **The inline view,** `crates/app/src/workspace/inline.rs`. The note is drawn block by block through `editor_host`, with the read view's type, plugins and title bars from `reader.rs`, and the block the caret is in, or any block a selection touches, shows its markdown with the marks muted. Front matter always shows its markdown, and so does text that no drawn block covers: footnote definitions, link reference definitions and HTML comments. (Front matter and footnotes changed the same day: the note on the two views made to match, below.) The document is the source view's own: GPUI Kit's `Editor` stays in the tree out of sight and keeps the keyboard, so typing, undo, the clipboard, autosave, title renames, changes from outside, spelling and `⌘L`, `⌘B` and `⌘I` are one code path for both styles. The inline view adds the drawing, the caret and the selection, the mouse, the moves that depend on its own layout (up and down, page up and page down, and the ends of a drawn row, each with shift), the list of notes after `[[`, and where the text is for an input method. Blocks more than a view's height from the view are not painted.
  - **Asked for by the user while it was built.** A link in a drawn block is a link, followed by a click, and when the pointer rests on it for half a second a popover says where it goes and has Edit. A selection has a formatting bar above it: bold, italic, strikethrough, code, link and task. So three actions are new, `ToggleStrikethrough`, `ToggleCode` and `MakeLink`, worked out in `core::formatting` with tests and put in the Format menu and the palette with no key (section 3.7).
  - **Also asked for, in both views.** Drawn code has a title bar, with the name of its language on the left and Copy and Edit on the right. A diagram, and an image alone in its paragraph that is a file in the notes folder, show Save while the pointer is over them. Copy writes the clipboard. Save writes a diagram as an SVG file in the theme's colours, or a copy of the image's file, where the save panel says, atomically and off the main thread (`core::fs::copy_atomic`). Edit goes to the block's markdown; from the read view it turns to the edit view with the caret at the start of the code. An image alone in its paragraph is drawn by the app's own plugin in both views.
  - **`core::inline`** holds what is not drawing: the proof's text and selection, where a place in a block's drawn text is in its markdown, where Edit on code puts the caret, the text no block covers, and the UTF-16 counting macOS uses; 27 tests. The milestone added about 5,500 lines to the crates, tests and the proof's window included, against the estimate of 6,000 to 10,000 lines and 2,500 to 4,000 of tests (section 5.2). It is smaller because the kit's editor state does the editing.
- Put right by the second session, each in a commit of its own:
  - The caret is brought into view wherever it goes, by a key, a click or Find, and the view follows the moving end of a selection as it grows. A selection made all at once, by a double click or Select All, leaves the view where it is (`a02c180`, `7eaa236`).
  - A link's popover stays up while the pointer crosses another link to reach it, and the other link's popover comes only once this one has gone (`95a0d74`).
  - Footnote definitions, link reference definitions and HTML comments were not drawn at all, because the kit's parser draws nothing for them, so they could be neither seen nor reached with the caret; and the second of two footnote definitions was cut off at the caret. Text that no drawn block covers is now shown as its markdown, and the arrows and typing reach it (`20839c5`, with `core::inline::uncovered` and its test).
  - The formatting bar covered the row it belongs to when Find or `⇧↑` scrolled up to a selection. The view now keeps 48 points clear above a selection it scrolls up to (`6899dbe`).
  - The list of notes after `[[` came back when a task was ticked with the mouse in a block that holds `[[`, because the text had changed. It is now offered only when the caret moved with the change, which is to say for what is typed (`2d57853`).
  - Typing in a long note took about 420 ms a key at 8,777 lines, three quarters of it in finding each drawn character's place in the note, which walked every wiki link and done task before it. `ReadSource::to_note` now finds the place by halving, and a key takes about 125 ms (`bd0fe6e`, with a test against the old walk). The read view and find use the same function and gain the same.
  - A `driver` build gained a key that composes in the note, `⌃⌥⇧K`, and with `RUSSMD_DRIVER_KEEP_CLIPBOARD` set it prints what Copy would have copied (`309d836`; section 5.4).
- Seen in a run of the inline style, in Paper Light: misspelt words underlined; find, its tints and stepping through the matches, with the block holding the current match showing its markdown; a click on a task's box; the context menu's items, as the driver prints them; Select All and Copy; composition through the driver's scripted input method; `↩` and blank lines; page down and page up, and `⇧↓` across blocks; a selection dragged across blocks and copied; an image pasted and one dropped, through the driver's stand-ins; Save pressed on an image and on a diagram, each writing its file; front matter as written and taking typing; the popover, with Edit putting the caret in the link; the list after `[[`, and a note accepted from it; `⌘E` to the read view and back with the caret kept; and the long note scrolled fast with no blank bands.
- Seen in Paper Dark: the Kitchen sink note whole, with its lists, tasks, quotes, table, code under its title bar, diagrams with Save, its images and the marks of missing ones; a double click and the formatting bar; find's tints and the current match; the popover; the context menu's items; a misspelt word; the list after `[[`; a task ticked; and the switch to the read view.
- The source style after the shared changes, in Paper Light: the list after `[[`, spelling, find, `⌥↩` following a link, an image pasted and one dropped through the stand-ins, and autosave, all as before.
- The read view after the image plugin and the title bar, in Paper Light: an image and a code block in a list and in a quote, with the bar inside the indent; find reaching a word inside a code block; a selection dragged from a paragraph into a code block; the Diagrams note; and the images of Kitchen sink.
- Settings → Editor in Paper Light and Paper Dark: the Editing, Text and Spelling groups. Choosing Inline drew the open note in the inline style at once.
- Italic on a bold selection, which the first session saw leave the file unchanged once, could not be made to happen: `⌘I` on a bold selection made it bold and italic, and the file had it after the save that follows 0.7 s later. A file read sooner still holds the old text, which may be what was seen. Tests in `core::formatting` now cover a selection that holds its own marks (`45ae90e`).
- Measured, in the optimised `driver` build, on a note of 692 KB and 8,777 lines: each key costs about 52 ms making the read view's text, 62 ms parsing it and 11 ms finding the drawn text's places in the note, all on the main thread. A note of 400 bytes costs under 1 ms.

Settled without being asked, each because the plan or the design left it open:

- The kit's `Editor` stays in the tree as the engine, and the inline view is a second front end on the same `EditorState`. The other way, the proof's own text and selection, would have meant a second undo, clipboard, autosave, spelling and formatting.
- The list after `[[` is drawn by the inline view, under its own caret, from the same search as the source view's; it is offered only for what is typed.
- Strikethrough, Code and Link have no key.
- `CopyCode`, `EditCode`, `SaveDiagram` and `SaveImage` are named actions that carry the block they act on and are pressed with the pointer, as `ToggleTask` is; they are not in the menus or the palette.
- An image alone in its paragraph is drawn by the app's own plugin in both views, because the kit's two renderers gave such a paragraph different heights.
- The read view's title bar is put in the one place the kit gives a code block, its top right corner, with a line of no height that asks for all the room there is, and drawn back out to the block's edges. It depends on how `gpui-base` 1.0.0 places that corner.
- A `driver` build writes the real clipboard unless `RUSSMD_DRIVER_KEEP_CLIPBOARD` is set.
- The view keeps 28 points clear at its top and bottom when it brings the caret into view, and 48 above a selection, for the formatting bar.
- Text no drawn block covers always shows its markdown, as front matter does, since it cannot be seen any other way.
- A link's popover waits 280 ms after the pointer leaves it before it goes.
- Page up and page down move nine tenths of the view, so that a line of the last page stays in sight.

Departures and limits:

- **Typing in a very long note is slow.** Section 4 asks for no dropped frames while typing in a 10,000-line note. The inline style makes the read view's text and parses the whole note again on every key, on the main thread: about 125 ms a key at 8,777 lines, where the source style took 7.5 ms at 10,268 (the note on milestone 2). An ordinary note costs far less than a frame. Meeting the target would need the note parsed again only around the change, which the kit's parser does not offer. It is left as it is, with the style marked experimental and Source the default.
- The caret does not blink.
- The formatting bar and the link popover are in the inline style only. The kit's read view gives no place to hang a popover on a link.
- Where a drawn character falls in the markdown is worked out by aligning the drawn text with the source, so in a block with unusual markup a click can land a character off.
- Up and down step over the blank lines between drawn blocks, which are not drawn; the caret reaches them with left and right.
- Save is offered only for an image alone in its paragraph that is a file in the notes folder. On a small diagram the button covers part of it. A saved diagram is in the colours of the theme in use.
- A code block that shows its markdown has no title bar.
- A click on a footnote's mark goes nowhere in the inline style.
- **The writing tools are not known.** The inline view answers the questions macOS asks a text view, which is what an input method needs. Whether LanguageTool, or the Writing Tools macOS offers, works with a view whose text on screen is not the text it holds will not be known until the signed app is tried. LanguageTool did not work in the source style in the bare program either (the note on milestone 2).

Not checked:

- **A real input method, with a person typing.** Composition was tried only through the driver's scripted messages, and only in Paper Light.
- A real paste and a drag from Finder (the stand-ins were used), the save panel behind Save, and in the second session's runs Copy reaching the real clipboard, which those runs left alone. The first session saw Copy reach it in both views.
- The context menu on screen: the driver prints a native menu's items but cannot show it.
- An external link followed: no run opened a browser.
- VoiceOver in the inline style, and on the title bar's buttons and Save.
- The read view in Paper Dark since the title bar and the image plugin, beyond the inline style's blocks, which are drawn by the same code.
- How long a frame takes while the long note scrolls.
- Seen once each and not made to happen again: the caret going to the start of the note after a task was ticked with the mouse; blank lines added to a note's front matter in the first session's first run, which may have been the same thing; and, in the source style, the first keys after the palette's first use not reaching the note.

Found while milestone 9 was checked, and fixed on 20 December 2026 as a change of its own, since it is not milestone 9's but belongs to the renames of milestones 2 and 5: a title with `#` in it became a file name that a wiki link cannot express, since `#` starts a heading in a link. In a run, a "Q" typed before the `#` of "# Project kickoff" made the title "Q# Project kickoff"; two seconds later the file was renamed to `Q# Project kickoff.md` and the links to it in three notes rewritten as `[[Q# Project kickoff]]`, which point at a note "Q". Undo put the title back and renamed the file, but did not rewrite those links again, because they no longer found the note, so they stayed broken. `|`, `]]` and a single `[` or `]` in a title broke links in the same way. The fix is in the file name, not in the links: `#`, `|`, `[` and `]` are left out of the name a title gives, as `:` already was (section 3.5), so that title names `Q Project kickoff.md` and the links are written `[[Q Project kickoff]]`, which find it. A test in `core` renames a note in a temporary folder through titles holding `#`, `|`, `]]` and `[`, and back, and after each rename resolves every link in three other notes, read back from disk, against a fresh scan of the folder; against the old rule it fails for each of those characters as the run did. In a driver build against the sample folder, in Paper Light and the source style, the "Q" made `Q Project kickoff.md` and links that find it, with their headings and shown text kept and the samples in code left alone; `⌥↩` on one of them opened the note; undo renamed the file back and rewrote the links; and `|` and `]]` typed into the title, then deleted, did the same. Afterwards the folder was byte for byte as it began. A note whose file already has one of these characters in its name, given outside the app, keeps it until its title is changed in the app, and a link still cannot reach it. A folder name had the same fault. A link that has to be written with the folder, because a note elsewhere shares the name, did not find its note when the folder's name held `#` or `|` (`[[Z# work/Kickoff]]` is the heading "work/Kickoff" of a note "Z"), or began with `[`, or held `[[` or `]]`. At the user's word the same day, a folder name given in the app now refuses `#`, `|`, `[` and `]`: the sidebar's Rename, and the daily folder's and the assistant's folder's names in Settings (sections 3.1, 3.2 and 3.12). A setting saved with such a name before is still read as it is. Tests in `core` cover the refusal and the setting read back; in a driver build the sidebar's Rename of `Work` to `C# work` was refused in a callout that gave the reason and the folder stayed as it was, Settings refused `Days #1` under the field and saved nothing, and with `Days #1` written into the settings file by hand, today's note was made in that folder. A folder named with these characters in the Finder, or made by an assistant through the MCP server when it creates or moves a note into a folder that is not there yet, is not refused, and links that must name it still do not find their notes.

Steps for the user. They use a sample folder and change nothing outside `target/`, but for step 8, which needs the signed app.

1. Write the sample folder and start the app: `scripts/sample-notes.sh`, then `cargo run --release -p russmd-app -- --notes target/sample-notes --data-dir target/sample-data --clients-home target/sample-home --no-hotkeys`. In Settings → Editor choose Inline (experimental), and open Kitchen sink.
2. An input method: the step under the note on the proof, above, in a note in the inline style.
3. Paste and drag: copy an image in Preview and press `⌘V` in a paragraph; then drag a PNG from Finder on to the note. Each should be saved in `assets/` and drawn where the caret was.
4. The context menu: right-click a misspelt word, then plain text. The menu should come up at the pointer, with the guesses, Learn Spelling and Ignore Spelling on the word.
5. Copy and Save: press Copy on a code block and paste into another app; press Save on a diagram and on the PNG in Kitchen sink, answer the save panel, and open what it wrote.
6. Links: in Read view tour, rest the pointer on "web link". After half a second a popover should say where it goes, and a click should open the browser. In Links tour, a click on a wiki link should open its note.
7. VoiceOver: with `⌘F5`, move through a note in the inline style, and say what is read and whether the caret is followed.
8. Writing tools, with the signed app: the LanguageTool steps of the note on milestone 2, in the inline style, and Writing Tools on a selected paragraph if macOS offers them. Say what each does.
9. A long note: `scripts/many-notes.sh 400 target/long-parts`, then `find target/long-parts -name '*.md' -exec cat {} + > "target/sample-notes/Long note.md"`. Open it in the inline style, type in the middle and scroll fast from top to bottom. Say whether the lag when typing matters to you.

**The two views made to match.** The user asked on 20 December 2026 for the inline style and the read view to look and behave the same, so that `⌘E` does not make the note jump or change its look ("Edit and read match"), and earlier the same day for the rendering changes to be shared, not copied. Both views already took their type, plugins and title bar from `reader.rs`. A side-by-side comparison at the same scroll position, in Paper Light and Paper Dark, of Kitchen sink, Read view tour, Diagrams, Links tour and a daily note found five differences, now put right:

- **Front matter** was drawn as written in the inline view and as a code block with a title bar in the read view, 17 points shorter, so everything below it moved. It is now drawn the same way in both, made from the same parse of the same text, and shows its markdown only while the caret is in it. (It was the read view's code block until tags in front matter were drawn as chips, later that day: see the note on tags.) A note now opens with the caret at the start of its body, below the front matter (`core::passage::body_start`, with a test), or the front matter would show its markdown whenever a note opened.
- **Footnotes** were drawn as written in the inline view. Each is now drawn where it is written as the item of the read view's footnote list it is, with its number and its `↩`, and shows its markdown while the caret is in it. A footnote that nothing cites, a link reference definition and an HTML comment still show their markdown, since the read view draws nothing for them.
- **The end of the note** had 120 points of space below it in the inline view and 60 in the read view. Both now have 60, from one constant in `reader.rs`.
- **The scroll bar** was the read view's alone. The inline view now has the same one, the kit's `Scrollbar` on its own scroll handle, over the same column.
- **The place in the note** was not kept: each view scrolled on its own. Now the block at the top of the view and how far it is scrolled past are handed to the other view as `⌘E` is pressed. The inline view finds the block by its offset in the note; the read view finds its row from where each of its blocks begins, worked out off the main thread with the kit's own parser when its text is made. The caret is left where it was and the view is not scrolled to it. The source style keeps a place of its own and is not changed.

Compared again after the change, at scroll positions from the top to the end in both directions and both themes, the two views showed the same text at the same height, the only differences being the block that holds the caret, the scroll bar for the moment after a scroll, and a Save button under the pointer.

Limits that are left:

- The read view gathers the footnotes into one list after the space that ends the note, and GPUI Kit adds that list after every block, so nothing can follow it. The inline view draws each footnote where it is written, as a list of one, with a block's gap between two footnotes where the read view has a list's. For footnotes written at the end of the note, the inline view has them above the space and the read view below it.
- A link reference definition and an HTML comment show their markdown in the inline view and nothing in the read view: the inline view must show what it edits.
- The block the caret is in shows its markdown, which is the inline style.

**Milestone 10 as built: tags.** Asked for by the user on 20 December 2026, with the matching views and the release: "also make the tags work better", and, given the choice, "Tags in notes, Bear-style" (decision 31). What a tag is, and what is built, is in section 3.13; how it looks is in section 7.13 of the design document, and the mockup was drawn first. It was checked by launching a test build against the sample folder, whose notes now carry tags and include a "Tags tour" note of what is a tag and what is not:

- In Paper Light and Paper Dark the read view and the inline style draw the same chips: a screenshot of each at the same place differed only in the line the caret was on. The chips sit on the line's baseline, within half a point, take bold and the strike of a done task from the text around them, and darken under the pointer. Nothing under "Not tags" in the tour became a chip: inline code, a link's text and address, a wiki link to a heading, a web address with a fragment, `C#`, `#123` and `#/slash`. The source style tints the same tags and nothing else.
- A click on a chip in the read view listed the two notes with `#writing` and selected the tag's row; a click on `#work/projects` opened `work` in the sidebar and selected `projects` under it. `⌘⇧F` with `#work` listed the four notes with the tag or one under it, Northwind by its front matter alone, with the lines where the tag is written. `#de` in the palette offered `#design` with its count.
- `core` has the rules as tests (`tags.rs`), and tests for the index's tags and counts, the search, the read view's text, the source view's scan and spelling; `crates/mcp` has a test that `list_tags` and `#tag` in `search_notes` leave out a tag only a private note has.

Settled while building it, without asking:

- `#123` is not a tag, since a name needs a letter, and `#fff` is: a colour is written in code to keep it from being one. A tag may follow an emphasis mark, so `**#design**` is one. Bear's `#tag with spaces#` is not read.
- A tag's case does not matter, and it is shown as first written. A nested tag counts for each tag above it, in the sidebar's count and in what a click lists.
- The chip is in neutral colours, not the accent, so the accent's list is unchanged.
- A new note made while a tag's notes are listed goes to `Inbox`, and the list shows `Inbox`, since a new note has no tags. A tag that no note has any longer leaves the sidebar, and if it was selected the list goes back to all notes.
- With only tags searched, the lines shown are those where the tag is written as a tag, not `#work` inside `#workshop` or `[[Plan#Workstreams]]`.
- `list_tags` is the fourteenth MCP tool, at the Read level.

**Tags in front matter drawn as chips.** Added later the same day, before the first release. The user had chosen tags described as "#tags and front matter tags drawn as chips", and the first build counted front matter tags but drew the front matter as a code block. Asked whether to release as it was, the user said "Fix it first". Built: the front matter is not drawn in the read view or the inline style, and a row of its tags stands in its place (section 3.13; section 7.13 of the design document). Checking it found that a click on any chip in the inline style put the caret in the chip's block instead of listing the tag's notes: the inline view's map of a block's links left out a link drawn as a chip. That was put right, so a chip in the inline style is followed as a link is and, resting under the pointer, gets the link popover. Seen in a test build against the sample folder:

- In Paper Light and Paper Dark, Kitchen sink (`tags: [sample, export]`), Tags tour, Northwind (a list under `tags:`, the title straight after the front matter) and Links tour (front matter with no tags) were compared in the inline style and the read view at the same place: a screenshot of each differed only in the title line, where the caret was. Kitchen sink, Tags tour and Northwind show their row of chips above the title; Links tour shows nothing above its title.
- A click on `#sample` in the row, in the read view and in the inline style, listed the two notes with the tag. A click on `#writing` in the text of the inline style did the same, with the caret left where it was.
- In the inline style `↑` from the title showed the front matter's YAML with the caret in it, and `↓` past it drew the row again; Links tour's front matter was reached the same way.
- `⌘E` part way down Kitchen sink kept the same text in the same place, read view to inline style and back.
- The source style showed the front matter as written.
- `core` tests: the row of tags in place of front matter, each tag once, mapping back to the note across it, a list of lines, a byte order mark, front matter with no close, and front matter with no tags giving a line break with the heading after it mapping to its own place.

Left, and why:

- Renaming or removing a tag across notes. A tag in a note's front matter cannot be changed, since front matter is never modified, so a rename would leave a tag half renamed (section 1).
- Offering tags as one is typed after `#`, as `[[` offers notes, and a command to add a tag. A tag is added by typing it.
- An exported page shows a tag as it is written, not as a chip.
- The sidebar does not scroll to a tag's row when a chip selects it: in a short window the row can be below the foot until the sidebar is scrolled.

**Milestone 8e as prepared: the release, up to its tag.** Asked for by the user on 20 December 2026, after the matching views and tags ("once that's done start 8e"). It stops before the tag: pushing `v0.0.1` is the release, which the user asked for the same day ("lets roll our first 0.0.1 release"), and the token for the cask and the repository's visibility are theirs. [`release.md`](release.md), section 8, has them.

Built:

- **The version, 0.0.1,** under `[workspace.package]` in `Cargo.toml` and in `packaging/Info.plist`. `Cargo.lock` changed only for the three crates of the workspace. The bundle's `Info.plist` and `russmd-mcp --version` both say 0.0.1. It was 0.1.0 at first, chosen by this part, until the user asked for 0.0.1.
- **The release notes,** `docs/releases/0.0.1.md`, in the shape of Token Use's: a heading, what the app is, how to install it, its highlights, tags and the matching views among them, and its known limits. The tag job's shell, taken from `release.yml` and run on this Mac, passes `v0.0.1` and refuses `v0.1` and `v0.2.0`, naming each fault.
- **The licence notices.** `scripts/notices.py` writes `THIRD-PARTY-NOTICES.txt` from the locked dependencies as Cargo resolves them for Apple silicon: every crate the two programs are built from through normal dependencies, procedural macros included, and not those only build scripts or tests use. There are 529. For each it gives the version, the declared licence, the one taken where a choice is offered (MIT first), where the source is, and the licence files the crate is published with, word for word; a text several crates share is written once, so 270 texts make an 833 KB file. 59 crates are published with no licence file, and for them the standard text of the licence their manifest names is given, MIT with their authors as the holders or Apache-2.0 from `packaging/licences/`. The four MPL-2.0 crates of decision 19 are named first with where their source can be had, which that licence asks of a program that contains them. The script stops, and the bundle with it, if a crate's licence is not on its list of permissive ones, so a GPL dependency could not be shipped by mistake. `scripts/bundle.sh` runs it before it builds and puts the file in `Contents/Resources`, and `scripts/verify.sh` checks that it is there.
- **The README's install section:** Homebrew, with upgrading and removing, a note that the cask works once a release is published from a public repository, and where the licence notices are.

Checked on this Mac: `scripts/bundle.sh` assembled `target/bundle/Russ.MD.app` at 0.0.1 with both programs and the notices, `scripts/verify.sh` passed it on all 25 checks, `scripts/dmg.sh` made `Russ.MD-0.0.1-arm64-UNSIGNED.dmg`, and `scripts/verify.sh` passed the image on its 4 checks and the app inside it on the 25. The bundle was not opened or installed, and the release build inside it was run only by `verify.sh`.

Settled without asking:

- `CFBundleVersion` is the version, with no build number of its own. Homebrew compares the cask's version, there is no updater to read a build number, and each release has a version of its own.
- The notices are written when the bundle is made and are not committed, so they cannot fall behind `Cargo.lock`. That puts Python, from the Command Line Tools here and from the runner's own tools on GitHub, in the bundle's path; on the runner it has not yet been seen.
- No workflow was changed. Both jobs that make a bundle call `scripts/bundle.sh`, so the notices come with it.

Left, and why:

- The Icon Composer file: it is drawn in the Icon Composer app, which is not on this Mac, and compiled by Xcode's `actool` ([`release.md`](release.md), section 2).
- The update check and a universal build: both wait on the user's answer (section 10), and the brief for this part said not to build them.
- Whether to strip the programs, and the check of the bundled themes against their sources with each one's licence recorded (the design document, section 5.6): neither was asked for in this part, and both are listed for the user.
- The release itself: the token for the cask, the repository's visibility, and the tag.

```mermaid
flowchart LR
    subgraph daily["Usable for daily notes"]
        direction TB
        m0["0 · Foundations and spikes (done)"] --> m1["1 · Folder and shell (done)"]
        m1 --> m2["2 · Writing (built; LanguageTool check repeats with the signed app)"]
        m2 --> m3["3 · Reading (built)"]
        m3 --> m4["4 · Daily note and capture (built; a real key press and a real click on the menu bar icon still to try)"]
    end
    subgraph full["Complete against the agreed scope"]
        direction TB
        m5["5 · Search and links (built; a ⌘ click on a link still to try)"] --> m6["6 · Images and export (built; a real paste, a real drag and the save panel still to try)"]
        m6 --> m7["7 · AI access (built; a real Claude Desktop and Claude Code still to try)"]
        m7 --> m8["8 · Polish and release (the window features, the first bundle and its signed build, the settings, the themes and the polish built; the release prepared up to its tag)"]
    end
    subgraph later["Experimental"]
        m9["9 · Inline editor option (built; a real input method and the writing tools still to try)"]
    end
    m10["10 · Tags (built, at the user's asking)"]
    m7 --> m10
    daily --> full
    full --> later
```

The app is usable for daily notes at the end of milestone 4, usable by AI clients at the end of milestone 7, and complete against the agreed scope at the end of milestone 8.

## 7. Risks

| Risk | Why it matters | What we do about it |
|------|----------------|---------------------|
| Editor quality | A notes app lives or dies on how typing feels. GPUI's text editing comes from a third-party library, not the system text view, and input method support in it is barely documented. | Spiked in milestone 0: `Editor` wraps prose, undoes correctly, passes a composition test and stays under half a millisecond a frame at 10,000 lines. What is left is what only use can show: how it feels, and a real input method with its candidate window. Milestone 2 made the editor writable and measured what a key press costs with the styles and the spelling on (0.5 ms in an ordinary note, 7.5 ms at 10,000 lines, optimised build); the two hand checks are still to be made by a person, and are listed in the milestone 2 notes. |
| Spell checking | macOS spell checking comes with the system text view, which GPUI does not use, so nothing is underlined until we connect it. GPUI Kit has the hook but no checker, asks for the whole text on the main thread on every change, and does not draw the underlines in `Editor`. Autocorrect and text replacements have no hook at all. | In scope for milestone 2 (decision 22, sections 3.11 and 5.1): `NSSpellChecker` behind GPUI Kit's trait, answering from a cache and checking changed paragraphs off the main thread, with the underlines drawn as our own decoration. Built that way in milestone 2. What is left is the checker's own behaviour: with automatic language identification on, some misspellings pass as words of another language. Autocorrect and text replacements are left out of the first version and said to be. |
| Writing-tool compatibility | LanguageTool, Grammarly and similar tools work through the Accessibility API. Whether they work here depends on two things outside our control: what GPUI Kit exposes for multi-line text (section 5.8: no positions for words in a multi-line editor, and corrections only by replacing the whole text), and whether the tool attaches to an app it does not know. | A goal, verified by test, not a promise (decision 23). The user made the test on 19 December 2026 with the bare program from `cargo run --release` and it did not work; which way it failed was not said. That run had no app bundle and no signature, so it cannot tell a tool that will not attach from one that could not recognise the program, and it is not taken as a failure of the Accessibility route. The test is repeated with the signed app in milestone 8, and nothing below is acted on before then. If it fails there, in order: first, fix what we expose, in our code or upstream in GPUI Kit. Second, if the tool will not attach at all, offer LanguageTool through its HTTP API as an optional built-in checker, off by default. That sends note text to a LanguageTool server, so it needs the user's decision first (section 9, question 3). |
| A save cut short | An atomic write puts a hidden temporary file beside the note and renames it over the original. If the app is killed or the power goes between the two, the note is whole and the temporary file is left in the notes folder, which is meant to hold nothing but notes. Quitting is the common case and is covered: the app waits for the last save. | Seen once in milestone 2, before quitting waited. Built in milestone 8 (`core::stray`): when the app starts it looks through the notes folder, off the main thread, and moves to the Trash the temporary files of ours that no running process owns. A file is taken only if its name is exactly one our atomic writes give (`.<file>.<process id>.tmp` or `.new`, where the file is a note, an image or an exported page or PDF), it is an ordinary file outside any hidden folder, it has not been touched for ten minutes, and the process named in it is known not to be running. It goes to the Trash and is not deleted, because it can hold the last words of the save that was cut short. Nothing in the window says that this happened; it is said on standard error. |
| Inline styling | The hardest feature, and the one most likely to overrun. | Last milestone, behind a setting. Sized in milestone 0 at 6,000 to 10,000 lines on GPUI Kit's `editor_host`, which is new and has no known users, so the milestone begins by proving one paragraph. Built on 20 December 2026 in about 5,500 lines, on the source editor's own state. What is left: in a very long note it takes about 125 ms a key, against section 4's no dropped frames at 10,000 lines, because the whole note is parsed again on every key; it stays experimental, with Source the default, until that is done or found not to matter. |
| One font in the source editor | The design first asked for monospaced fenced code in the source view. `Editor` draws one font at one size. | Accepted for the first version: body font on the code background (decision 21). Fixed by the inline editor in milestone 9. |
| Glass legibility | The window's glass is the panel colour at a set opacity over the system blur, and GPUI's blurred window is blur only, without the tint macOS adds to its own sidebars. So the rest of whatever is behind the window comes through. Measured on screen in milestone 1 at the design's first value of 64%: Paper Dark over a white window turns the glass mid-grey, and muted text on it (dates, counts, the search field, the Folders label) drops to 1.15:1; Paper Light over a near-black window gives 1.04:1. Over a backdrop of its own brightness each theme looks like the mockup. | Answered on 19 December 2026 (decision 25): the default is 70% and the value is a setting from 50% to 100%, so anyone whose desktop makes the sidebar hard to read can raise it, up to a solid window. Measured in the same two cases: 80% gives 2.1:1 and 1.5:1, 90% gives 2.9:1 and 1.9:1, and a solid panel 3.8:1 and 2.3:1. At 70% the same mix works out at about 1.4:1 and 1.2:1 (calculated, not measured), so the default still loses muted text over a backdrop of the opposite brightness; that was accepted for the look. `--glass <percent>` still tries a value for one run without saving it. |
| Xcode | This Mac has only the Command Line Tools and no `metal` compiler. By default GPUI compiles its Metal shaders at build time, which needs full Xcode. | GPUI Kit turns on GPUI's `runtime_shaders` feature, which compiles them at start-up instead, and its install guide asks only for the Command Line Tools. So development can start without Xcode. Milestone 8 measured what runtime compilation costs at launch, on 20 December 2026 on this Mac (an M5 Pro): the call GPUI makes when it opens a window, `newLibraryWithSource` on its 71 KB of shader source, takes 114 to 122 ms the first time (five runs) and half a millisecond after that, in the same process or a new one, because macOS keeps the compiled library in the app's Metal cache. So the cost is about 115 ms once, at the first launch after the app is installed or updated or the system has cleared its caches, and nothing that can be noticed on any other launch or for any later window. Launch to a window took 150 to 210 ms and to a typed character 167 to 209 ms (five launches of an optimised build with the cache warm), so a cold launch is still well inside the half-second target and precompiled shaders are not needed for it. The compile was timed by itself from a Swift script, not inside the app, and only on this Mac; an Intel Mac or an older one will be slower by an amount that has not been measured. Milestone 8b assembled the bundle, signed it ad hoc and checked it with the Command Line Tools alone. The signed build runs on GitHub's runner, which has Xcode, and uses nothing that the Command Line Tools lack, apart from one line that prints which Xcode it was ([`release.md`](release.md), section 5). |
| GPUI is pre-1.0, GPUI Kit is days old | GPUI's APIs change between minor releases, and GPUI Kit 1.0 was published five days before this plan. | Pin exact versions; upgrade deliberately, one milestone boundary at a time, using GPUI's migration guide. |
| Cloud folders | Files that are not downloaded yet, sync conflicts, and macOS permission prompts for iCloud Drive and Documents. | Background file access, the conflict rule in section 3.6, clear usage descriptions in the app bundle, and testing against a real iCloud Drive folder. Milestone 1 tested the detection against temporary folders only, because a development build is never pointed at real notes; a sample folder in a real iCloud Drive is still to be tried, when asked for. Milestone 8 built the showing and fetching of a file that is not downloaded from Apple's documentation, and checked it with stand-in files only, for the same reason: what a real sync client does when the app reads such a file is the first thing to try in that folder. |
| Hotkeys and the floating panel | GPUI has no global hotkey support, and the `global-hotkey` crate has to be created on the main thread and fed into GPUI's event loop; nobody has published an example with GPUI 0.3. Showing a panel over a full-screen app and taking keyboard focus without pulling the main window forward depends on window-level details GPUI may not expose. | Spiked in milestone 0. The shortcuts register, and GPUI's pop-up window kind is already a non-activating panel that joins all Spaces; opening it left the main window where it was. Not yet seen by a person: a physical key press, typing into the panel from another app, and the panel over a full-screen app. Milestone 4 built both on the same two pieces, and could go no further than the spike on these three: macOS accepts the registrations and refuses them to a second copy, the panel is at pop-up level on the main display, and no person has yet pressed a key (the steps are in the milestone 4 note in section 6). The menu bar icon is in the same position: it is made and drawn, and a real click on it has not been tried. Fallback, if one of them fails: a small native shim through `objc2`. |
| Diagram rendering | `merman` is pre-1.0 and its 0.13.0 release is dated the day this plan was written. It is a reimplementation, so some diagrams will differ from what `mermaid.js` draws, and its theming may not stretch to nine arbitrary colours. | Spiked in milestone 0. The six common types draw in colours taken from the nine theme colours. Its default output is a subset of Mermaid; the `parity-svg` feature covers the rest and is on (section 5.6, decision 20). Pin the version. `mermaid.js` in a hidden web view remains the fallback. Built in milestone 3, with a test in `core` that draws every sample diagram in both Paper themes and fails on any colour that is not the theme's. |
| An assistant changing notes | An assistant with write access can be steered by text it reads, including text in a note that was pasted from elsewhere. A notes folder used as a memory is exactly where such text collects. | Off by default. The default level can only add. Nothing can be deleted. Private folders. Every change listed. The Settings pane recommends keeping the folder in a sync service with version history, or in git. Built that way in milestone 7, with two things added: the instructions note, which every assistant is handed as the user's own words, cannot be changed by any tool, and a private folder is never read, so text in it cannot steer anything. What is left is the risk itself: at Full editing an assistant that has read a planted instruction can still replace text in any note it may reach. The list shows that it did; nothing stops it. |
| Notes leaving the Mac | Whatever an assistant reads is sent to its provider. People will turn this on without thinking about what is in the folder. | Say so plainly at the point of turning it on, and make private folders part of that same step. Built in milestone 7: the statement is under the switch, and the private folders are two groups below it in the same pane. Turning the switch on does not make the user choose private folders first; it could, if that turns out to be wanted. |
| MCP is still moving | The specification was revised in July 2026, changing how a connection starts and deprecating several features, and `rmcp` is on its third major version. Clients are at different points in adopting it, and their configuration formats differ and change. | Pin `rmcp`. Keep to tools and instructions, the oldest and most widely supported parts of the protocol. Re-check client setup when the milestone starts. Done in milestone 7: the server uses tools, instructions and the notice that the tool list has changed, and nothing else, and is tested against three versions of the protocol. Still open: it has not met a real client, and where Claude Code keeps a user-scope server was not confirmed (section 6, milestone 7's note). |
| PDF export | Relies on bridging to WebKit from Rust. | Built in milestone 6 through `objc2-web-kit` (section 5.1), and it worked: no fallback was needed. What is left is what WebKit decides: where it breaks pages, and that it paints nothing in the margins, which the app makes up for afterwards. Exporting HTML and printing it from a browser still works as a second way. |
| Fetching an image over plain `http` | macOS App Transport Security refuses plain `http` to a named host unless the app's `Info.plist` allows it. Milestone 6 fetched over plain `http` only from a server on this Mac, which that rule exempts, with an unbundled program. | To settle in milestone 8, when there is a bundle and an `Info.plist`: try an `http://` and an `https://` image from a real site with the bundled app, and decide whether plain `http` is allowed or refused with a callout that says why. Since milestone 8b there is a bundle, and its `Info.plist` has no exception, so plain `http` to a named host should be refused; the try needs the signed app and is step 8 of that milestone's note. |
| The release is untried | The release workflow, the GitHub Release and the cask were written from the user's Token Use workflows and have not run: they start only on a version tag. The signed build they call has run and works (20 December 2026). | The tag is checked before anything is built. The signed build is the one that has run. The cask is not written while the repository is private or the tap's token is missing, and says why ([`release.md`](release.md), section 8). |
| Building on GitHub costs money while the repository is private | A minute on a macOS runner costs about ten times a minute on a Linux one, and a plan's included use comes to roughly 190 to 290 macOS minutes a month ([`release.md`](release.md), section 9). On 20 December 2026 a checks workflow started a macOS run on every push that touched code, thirteen in a day. | The checks workflow was removed that day at the user's request, and the checks run on this Mac. No workflow starts on a push to a branch: the signed build is started by hand and the release by a tag, and neither is run without being asked. The signed build tries the secrets for a minute before building and caches its dependencies from `main`. Runs on a public repository's standard runners are free. |
| Accessibility | This row first said GPUI's VoiceOver support was limited, before the code was read. GPUI 0.3.0 builds an AccessKit tree with a macOS adapter, and GPUI Kit's inputs expose their text, caret and selection (section 5.8). What is not known is how the app reads in VoiceOver: nobody has tried it. Since milestone 8 every control of the app's own carries a role, a label and its state, read back from the tree GPUI builds (the note on milestone 8d). One thing has no place in that tree: a task's checkbox in the read view, which is GPUI Kit's. | Give every control a role and a label as it is built. Try the app with VoiceOver and record what does not work: it needs a person listening, and the steps are in the note on milestone 8d. A `driver` build can wake the tree and write it out without VoiceOver, which is how a new control's name is checked. |

## 8. Before work starts

Written before the build began and kept as a record. Milestones 0 to 4 have been built since.

- Nothing needs installing. GPUI Kit asks for macOS 15 or later, the Command Line Tools and Rust 1.100 or later; this Mac has macOS 27.3, the Command Line Tools and Rust 1.100. Milestone 0 built and ran the workspace this way.
- Full Xcode is optional for now (see the Xcode row in section 7).
- Suggested before the build began, and still worth doing: install Quiet.md and use it for a day (section 5.5). It will sharpen what Russ.MD should do differently. The decisions in section 2 are locked now, so anything it prompts is a change for the user to ask for.

## 9. Open questions

1. **Apple Developer Program.** Signing and notarising need a paid membership. Is there one already? It is not needed until milestone 8. (20 December 2026: the user's Token Use app is released signed with a Developer ID certificate, so there appears to be one. That is read from its workflow and is still the user's to confirm. The certificate and the notarising key would be added to this repository's secrets by the user.) Milestone 8b built the workflow that reads them, and it names the six secrets ([`release.md`](release.md), section 6). The user added them on 20 December 2026 and the signed build worked, so the membership is there: question answered.
2. **Intel Macs.** Apple silicon only, or a universal build? The first bundle, in milestone 8b, is Apple silicon only, as that part was asked to be; the question stands for the release.

3. **LanguageTool through its HTTP API, if the Accessibility route fails.** Only needed if the check shows that LanguageTool for Desktop cannot work with the editor and that it cannot be fixed from our side. The first try, on 19 December 2026 with an unbundled, unsigned program, did not work, and does not show that: the question stays open until the check is repeated with the signed app in milestone 8. The fallback is an optional built-in checker, off by default, that sends the text of the note being edited to a LanguageTool server: the public one, a Premium account's, or one the user runs themselves. Is that acceptable, and with which servers?

The first two are not needed before milestone 8. The third only arises if the LanguageTool check fails when it is repeated with the signed app.

The three questions milestone 0 raised (MPL-2.0 dependencies, `merman`'s `parity-svg` feature, and monospaced code in the source view) were answered on 19 December 2026 and are decisions 19 to 21 in section 2.

The question milestone 1 raised, how opaque the window's glass should be, was answered the same day after the app was run on screen at 80%: 70% by default, and a setting in Settings → Appearance so that it can be changed, with more appearance settings to follow in the same place. It is decision 25.

The question milestone 3 raised, what adding an image by URL should do, was answered on 19 December 2026: download it once into `assets/`, and not keep the web address and load the image on every read. It is decision 26.

## 10. Sharing it

The app will be given to other people, so milestone 8 includes:

- Developer ID signing and notarisation, so the app opens on other Macs without warnings. This needs an Apple Developer Program membership. Built in milestone 8b as a workflow started by hand ([`release.md`](release.md)), and run with the certificate on 20 December 2026. A release from a version tag, with the Homebrew cask, was written the same day and has not run.
- A disk image attached to a GitHub Release, built by a workflow in this repository when a version tag is pushed, and a Homebrew cask in the user's tap that installs it (decision 29, 20 December 2026). This line said before that the download could be hosted at `russ.md`; a page there can still point to the release. The cask downloads from the release, so nobody else can install the app while the repository is private. None of this is built: milestone 8b's workflow is started by hand and attaches the image to its run, not to a release.
- An update check: at first a simple "new version available" notice linking to the download, with Sparkle as the later step if automatic updates are wanted. With Homebrew doing the installing, `brew upgrade` is the update, so whether the app still needs a notice of its own, and what it should say, is a question for the user before it is built.
- A public repository under the MIT licence, with a README and the third-party licence notices the dependencies require, including those of the MPL-2.0 crates (decision 19). The notices were built with 8e on 20 December 2026: `scripts/notices.py` writes them from `Cargo.lock` into the bundle, and the README says where they are. Making the repository public is the user's.
- A universal build if Intel Macs need supporting.

Sharing also raises the bar on three risks in section 7: the absence of autocorrect, compatibility with writing tools, and how the app reads in VoiceOver all matter more for other people than for a personal tool.

## 11. Sources

Checked on 19 December 2026.

- GPUI: <https://gpui.rs/>, [installation](https://gpui.rs/docs/installation/), [macOS notes](https://gpui.rs/docs/platforms/macos/), [versioning](https://gpui.rs/docs/reference/versioning/), [crate](https://crates.io/crates/gpui), [repository](https://github.com/zed-industries/gpui)
- GPUI Kit: [repository](https://github.com/longbridge/gpui-kit), [crate](https://crates.io/crates/gpui-kit), [installation](https://gpui-kit.com/docs/installation), [components](https://gpui-kit.com/component), [editor](https://gpui-kit.com/component/editor), [textarea](https://gpui-kit.com/component/textarea), [text view](https://gpui-kit.com/component/text-view), [command](https://gpui-kit.com/component/command), [theme](https://gpui-kit.com/component/theme), [packaging](https://gpui-kit.com/docs/packaging)
- Zed crate licences: [`markdown`](https://github.com/zed-industries/zed/blob/main/crates/markdown/Cargo.toml), [`editor`](https://github.com/zed-industries/zed/blob/main/crates/editor/Cargo.toml)
- Supporting crates: [`global-hotkey`](https://crates.io/crates/global-hotkey), [`notify`](https://crates.io/crates/notify), [`tantivy`](https://crates.io/crates/tantivy)
- Diagrams: [`merman` crate](https://crates.io/crates/merman), [repository and README](https://github.com/Latias94/merman), [Zed's move to `merman`](https://github.com/zed-industries/zed/pull/57644), [`mermaid-rs-renderer`](https://crates.io/crates/mermaid-rs-renderer) (the alternative considered, 0.3.1, MIT, no release since July 2026), [GPUI's dependencies](https://crates.io/crates/gpui/0.3.0/dependencies), [mermaid.js](https://www.npmjs.com/package/mermaid)
- MCP: [`rmcp` crate](https://crates.io/crates/rmcp), [Rust SDK repository and README](https://github.com/modelcontextprotocol/rust-sdk), [specification 2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28) and its [changelog](https://modelcontextprotocol.io/specification/2026-07-28/changelog.md), [connecting local servers to Claude Desktop](https://modelcontextprotocol.io/docs/develop/connect-local-servers), [MCP in Claude Code](https://code.claude.com/docs/en/mcp), [`.mcpb` bundles](https://github.com/modelcontextprotocol/mcpb)
- MCP prior art: [Bear 2.8](https://blog.bear.app/2026/04/bear-2-8-bearcli-claude-connector-and-mcp-server/), [`mcp-obsidian`](https://github.com/MarkusPfundstein/mcp-obsidian), [reference filesystem server](https://github.com/modelcontextprotocol/servers/tree/main/src/filesystem), [`basic-memory`](https://github.com/basicmachines-co/basic-memory), [CVE-2025-53109](https://nvd.nist.gov/vuln/detail/CVE-2025-53109)
- Reference apps (source read at Quiet.md commit `89ef3b8` and Velotype commit `07a24a9` for milestone 0): [Quiet.md](https://github.com/s1dashu/quiet-md), [Velotype](https://github.com/manyougz/velotype) and its [announcement thread](https://users.rust-lang.org/t/velotype-a-native-rust-markdown-editor-built-for-wysiwyg-writing/140046), [MarkForge](https://github.com/rescenedev/markforge)
- Building and signing, checked on 20 December 2026 for milestone 8b: GitHub's [Actions runner pricing](https://docs.github.com/en/billing/reference/actions-runner-pricing), [billing for Actions](https://docs.github.com/en/billing/concepts/product-billing/github-actions), [hosted runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners), [dependency caching](https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching) and [limits](https://docs.github.com/en/actions/reference/limits), and the [runner images](https://github.com/actions/runner-images) repository for what each image holds; Apple's [Notarizing macOS software before distribution](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution), [Customizing the notarization workflow](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow), [Resolving common notarization issues](https://developer.apple.com/documentation/security/resolving-common-notarization-issues), [Hardened Runtime](https://developer.apple.com/documentation/security/hardened-runtime), [`SMAppService`](https://developer.apple.com/documentation/servicemanagement/smappservice), the [Information Property List](https://developer.apple.com/documentation/bundleresources/information-property-list) reference and [Icon Composer](https://developer.apple.com/icon-composer/); GPUI Kit's [packaging guide](https://gpui-kit.com/docs/packaging). The versions of the three GitHub actions and the commits they are pinned to were read from each action's repository with `gh`.

Versions and licences for `gpui`, `gpui_platform`, `gpui-kit`, `gpui-component`, `global-hotkey`, `merman` and `rmcp` were confirmed directly against crates.io, as was GPUI Kit's `runtime_shaders` setting. What `merman` covers comes from its own README, and that Zed uses it from Zed's pull request. The MCP specification revision and `rmcp`'s use of Tokio come from the SDK's README. The remaining facts about diagrams, MCP clients and prior art were gathered by a research pass on the same day and have not each been re-read; the ones the build depends on are re-checked when their milestone starts. The component capabilities came from the GPUI Kit documentation; the ones this plan leans on were tried in code in milestone 0, and [`spikes.md`](spikes.md) says which were and which were not.
