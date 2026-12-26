# Russ.MD — development plan

Status as of 26 December 2026. Milestone 23 and its [Pro refinements](pro.md) are built. The [window preview](mockups/pro.html) shows the current app in Pro Light and Pro Dark. The [brand sheet](mockups/brand.html) shows the Pro wordmark and the seven notebook colours with Graphite as the default.

The design record below preserves decisions in their original order. Decision 75 incorporates the follow-up changes to navigation, calendars, Links, Explore and themes.

The [verification record](pro.md#verification-on-26-december-2026) separates driver checks from manual work still outstanding.

Earlier work: milestones 0 (foundations and spikes) and 1 (folder and shell) are finished, and milestones 2 (writing), 3 (reading), 4 (daily note and capture), 5 (search and links), 6 (images and export) and 7 (AI access) are built, 19 December 2026, with one check from milestone 2 that stayed open until 0.0.3: whether LanguageTool for Desktop works in the editor. Repeated by the user with the signed 0.0.2 on 20 December 2026, it still did not; the cause was found the same day in what the editor exposes through Accessibility (section 5.8). The fix was brought in that day: patched copies of two of GPUI Kit's dependencies in `vendor/`, made by `scripts/vendor.sh` from the published crates and patch files, and a change in our code. With it LanguageTool's underlines appear under the right words in the source editor, and a word replaced through Accessibility changes only that word. The inline style and the capture panel need more (section 5.8), and accepting a suggestion in LanguageTool itself is for the user to try. With the signed 0.0.3, installed from Homebrew, the user reported the same day: "Upgraded, LanguageTool works now"; whether that took in accepting a suggestion was not said. The user tried it that day with the bare program from `cargo run --release` and it did not work; their view is that it needs a proper signed app to be a fair test, so it is repeated once the app is bundled and signed in milestone 8 (the notes at the end of section 6). The app asks where notes should live on first run, then opens the Paper Glass window. A note can now be written in it: the markdown source is lightly styled, changes are saved by themselves with atomic writes, and notes and folders can be created, renamed, moved and sent to the Trash. A change made to the open note by another program is reloaded, or kept beside the app's version as a conflict copy. Misspelt words are underlined by the macOS checker, with guesses, Learn and Ignore on a right click. Read mode (`⌘E`) shows the note rendered: headings, lists, tables, highlighted code, images from the notes folder, checkboxes that can be ticked, links that open, and Mermaid diagrams drawn in the theme's colours, with a larger view on a click. The app opens on today's note, which it makes the first time it is needed, and the daily header arrows and `⌘⌥←` / `⌘⌥→` move between days. Two system-wide shortcuts work while the app is running, with or without its window: `⌃⌥Space` opens a small capture panel whose text is added to today's note under the time or saved as a note in `Inbox`, and `⌃⌥T` brings the window forward on today's note. Milestone 4 could not press a real key from another app or put the panel over a full-screen app; those checks, and the steps for them, are at the end of section 6. A menu bar icon was asked for the same day (decision 27) and built as part of milestone 4: a click on it opens a quick entry box that saves to `Inbox`, and a right click shows a short menu. A real click on it has not been made, by the test driver or by a person; the steps for that are with the others. A Settings window (`⌘,`) changes the theme, the accent, the glass, the notes folder, whether spelling is checked, the two shortcuts and whether the icon is shown. Milestone 5 added finding things. `⌘K` opens a palette that jumps to a note by its title or runs a command; `⌘⇧F` searches the text of every note, with the results in the note list's column; `⌘F` finds within the open note, in the edit view and the read view. `[[Wiki links]]` are offered as they are typed, followed with `⌥↩`, a `⌘` click or a click in the read view, made when they point at a note that is not there, and rewritten in every note when the note they point at is renamed or moved. A `⌘` click on a link in the edit view could not be made by the test driver and is still to be tried by a person; the steps are at the end of section 6. Milestone 6 added images and export. An image pasted into the edit view, dropped on the note, or added by its web address (Edit → Add Image from Address…) is saved into `assets/` and linked where the caret is. Ordinary markdown links and images are now fixed, with the wiki links, when a note or a folder is renamed or moved. File → Export as Web Page… and Export as PDF… write the open note as one self-contained HTML file or as a PDF, diagrams included, in Pro Light unless Settings says to use the theme in use. A paste from the real clipboard, a drag from Finder, the save panel and the new menu items could not be driven by the test driver and are still to be tried by a person; the steps are at the end of section 6. Milestone 7 added AI access. `russmd-mcp` is a second program, built from the same `core` as the app, that an AI assistant starts and speaks the Model Context Protocol to over standard input and output. It offers fourteen tools at three levels (thirteen when it was built; `list_tags` came with tags), refuses anything outside the notes folder or inside a folder marked private, signs what it adds to the daily note with the assistant's name, and lists every change it makes. Settings has a fifth pane, AI access, that turns it on, sets the level and the private folders, connects Claude Desktop and Claude Code after showing the change it will make, and shows that list. It was checked with tests that speak the protocol to the built program, with a scripted client, and by running the pane against stand-in configuration files under `target/`. It has not been tried from a real Claude Desktop or Claude Code: no test run may touch their real configuration, so that check is the user's, and its steps are at the end of section 6. Milestone 8's window features, which [`milestones-8-and-9.md`](milestones-8-and-9.md) calls 8a, were built on 20 December 2026, and so were its settings and themes, which that page calls 8c; what else of milestone 8 is built is said below as it lands. The sidebar has a foot: a Calendar row, where a click opens a month calendar, and a Settings row under it. A folder is moved by dragging it on to another, or from its menu, with the links fixed. Notes can be pinned to the top of the note list; the drawing of the pinned group is the building session's proposal, and the user has not yet seen it. The sidebar and the note list resize and collapse, `⌘\` hides the sidebar and `⌘⇧\` leaves the sheet alone, and the window's frame, the column widths and which columns are on show are remembered. In the editor `⌘L` toggles a task and `⌘B` and `⌘I` make bold and italic. A note that a sync client has not downloaded is shown with a cloud and is fetched when it is opened; that was built from Apple's documentation and checked with stand-in files, and has not been run against a real sync service. What was checked and what was not, with steps, is in the note on milestone 8a at the end of section 6. With 8c, Settings has a General pane, with opening at login, reopening the last note and the name of the daily folder, and the Editor pane sets the font, size and line width of a note. The app has the thirteen bundled themes beside the two Pro themes, and a theme that is not bundled can be added as a JSON file of nine colours in the app's themes folder. Opening at login is read from macOS and set through `SMAppService`; it has not been registered for real, because that needs the installed, signed app and no test build may register one, so that check is the user's. The update check was not built: whether the app needs one beside `brew upgrade` is still an open question (section 10). The note on milestone 8c at the end of section 6 has the rest. The first bundle, which [`milestones-8-and-9.md`](milestones-8-and-9.md) calls 8b, was built the same day: `Russ.MD.app` is assembled by scripts with `russmd-mcp` inside it and runs on this Mac, the format check, clippy and the tests run on GitHub for every push that touches code, and a workflow started by hand builds, signs and notarises the app. Its signed half ran the same day, once the user had added the six secrets: the app came back signed with the Developer ID certificate, notarised and stapled, in a disk image that is too, and passed every check on the runner and again on this Mac. A release workflow that a version tag starts, with the Homebrew cask, was added that day at the user's request and has not run. The checks workflow was removed that day, also at the user's request, so the format check, clippy and the tests run on this Mac before each push and not on GitHub. So there is no signed app yet, and the checks that wait for one are still waiting. The note on milestone 8b at the end of section 6 has the steps, and [`release.md`](release.md) the detail. The polish, which that page calls 8d, was built the same day. The app draws itself as macOS Increase Contrast asks; the edit and read switch slides, the two views of a note cross-fade and a ticked task's tick is drawn; the temporary file a save that was cut short can leave in the notes folder is moved to the Trash at start-up; the menu bar has what macOS expects of an app, with About, Services, Hide, Minimise, Zoom and full screen; and every control has a name and a role for assistive software. The stop "Duplicate a11y node id", which debug builds had hit three times, was traced to the read view's headings and fixed. The typography was compared with the design and agrees, but for letter spacing, which GPUI cannot draw, and compiling the shaders at launch was measured at about 115 ms, once. No test run can open a menu or hear VoiceOver, so the menus have still not been seen on screen and nothing has been heard read out; the note on milestone 8d at the end of section 6 has the steps for both. Milestone 9, the inline editor option, was built on 20 December 2026, after its proof of one editable paragraph on GPUI Kit's `editor_host` held. As of 21 December 2026, at the user’s request, the switch above the note offers Source, Inline and Read. Inline is no longer experimental. Source remains the default. In the inline style the note is drawn as the read view draws it, block by block, and the block being typed in shows its markdown; links are links, with a popover that says where each goes, a selection has a formatting bar, and drawn code has a title bar with Copy and Edit in both views. It was checked in Paper Light and Paper Dark with the test driver. Long notes now use background parsing and measured block heights. Live input methods and writing tools still need checking in Inline. Opening at login is now unavailable in a copy macOS runs from its disk image or from Downloads, with a line asking for the app to be moved to Applications. Tags were added the same day, at the user's asking (decision 31, section 3.13, milestone 10): a `#tag` in a note, or one in its front matter, lists the note under the tag in a Tags list in the sidebar; a tag is drawn as a chip in the read view and the inline style; and the search, the palette and the MCP server find notes by tag. The release, 8e, was prepared the same day up to its tag: the version is 0.0.1, the user's choice, its notes are in `docs/releases/0.0.1.md`, the licence notices of every crate the app is built from go into the bundle, and an unsigned bundle of 0.0.1 was made and checked on this Mac. 0.0.1 was released that day through the release workflow and the Homebrew tap, 0.0.2, 0.0.3 and 0.0.4 followed it the same day, 0.0.5 on 21 December 2026, 0.0.6, 0.0.7, 0.0.8 and 0.0.9 on 22 December 2026, 0.0.10 on 24 December 2026, and 0.0.11 on 25 December 2026 (the notes at the end of section 6). Todos were added the same day, at the user's asking (decision 33, section 3.14, milestone 11): a new daily note has a `## Todo` section under its date; a Todo row under Inbox opens one page of every open task in every note, grouped by note, with a switch for the completed ones; and a todo is added to today's note from that page, from a third system-wide shortcut, `⌃⌥A`, or from the menu bar box. Updates were added the same day, also at the user's asking (decision 34, section 3.15, milestone 12): the app looks for the latest GitHub Release when it opens, once a day and on request; a copy installed by hand downloads it, checks it and replaces itself, and a copy Homebrew installed is given the `brew` command. Help with tables was asked for the same day (section 3.16). Milestone 13, the help in the text, was built on 21 December 2026 at the user's go-ahead: Insert Table, `⇥`, `⇧⇥` and `↩` in a table, a Table submenu, a paste from a spreadsheet, Convert to Table and Tidy Table, in both editor styles. Milestone 14, a grid in the inline style, was built the same day, when the user asked for it: in the inline style a table stays drawn as a grid while it is edited, each cell showing its own markdown, with the bars and the row of dashes hidden. Milestone 15, editing diagrams where they are drawn, was asked for and built on 22 December 2026 (decision 47, section 3.26): in the inline style six kinds of Mermaid diagram are edited in the drawing, and every other kind as source with the drawing under it. Milestone 16, the `russmd` command and the version of the app that runs in a terminal, was asked for and built on 24 December 2026 (decision 52, section 3.30). Milestone 17, a section for saved web links, was asked for, drawn and planned on 25 December 2026 (decision 56, section 3.31); all its parts, the link files, the page with its settings, collections with shared tags, the ways of saving a link from outside, finding one from elsewhere in the app, the reader, its highlights and dead link checks, were built the same day, and the bookmark has still to be tried in Safari and Chrome by the user. Highlights in notes, `==like this==`, were asked for and built the same day (decision 57, section 3.7). The spike findings are in [`spikes.md`](spikes.md), and what each milestone built and left for later is at the end of section 6. Milestones 20 (finishing off todos, a more forgiving search and three small gaps) and 21 (six more gaps, and three columns in the terminal) were built on 25 December 2026; neither has been tried in a signed app. Milestone 22, search in the text of PDFs and pictures, was planned the same day (decision 71, section 3.34). Three of its four parts are built: reading files and keeping their text, search in the app, and `russmd search` with the terminal version. Assistants cannot search that text yet. Opening and saving markdown files outside the notes folder was asked for and built on 26 December 2026 (decision 72, section 3.35). Open Recent for them, and their windows coming back at the next launch, followed the same day (decision 74).

Russ.MD is a native macOS app for writing and reading markdown notes kept as plain files in a folder you choose. The model is Bear, cut down: open it, type, and the note is saved. It is built in Rust on [GPUI](https://gpui.rs/), the GPU-accelerated UI framework behind Zed.

Companion documents: the [design document](design.md) says how the app looks, [`search-by-meaning.md`](search-by-meaning.md) weighs a feature that is not built, [`spikes.md`](spikes.md) records what milestone 0 found, [`release.md`](release.md) says how the app is bundled, checked and signed, and [`AGENTS.md`](../../AGENTS.md) holds the working rules for whoever is building it.

## 1. What we are building

### Goals

- **Fast capture.** From any app, a hotkey gets text into today's note in a couple of seconds, without opening the main window.
- **Plain files.** Every note is a `.md` file in a normal folder. Nothing is stored in a database, and nothing hidden is written into the notes folder. Other tools (Obsidian, VS Code, `grep`, git) can work on the same folder.
- **Good to look at.** A quiet, modern window: translucent sidebar, an integrated title bar, careful typography, light and dark themes that follow the system.
- **Read as well as write.** One keystroke flips the current note between markdown source and a fully rendered view, including diagrams.
- **A brain for AI.** The same folder is available to AI assistants through a bundled MCP server, so an assistant can search the notes, read them, and write what it learns back as ordinary notes (section 3.10).

### Not in the first version

- Sync of our own. The folder can live in iCloud Drive, OneDrive or anything else that syncs files; the app only has to behave well when files change underneath it.
- Renaming or removing a tag across notes. The first version read tags and changed none (decision 31). It was built on 22 December 2026 (decision 46, section 3.13).
- More than one notes folder open at a time. The folder can be switched in Settings.
- iOS, Windows or Linux builds. GPUI runs on Windows and Linux, so the core is kept portable, but only macOS is targeted.
- Collaboration, publishing, plugins.
- AI features inside the app (chat, summarising, writing for you). The app makes notes available to the AI tools you already use; it does not call a model itself and needs no API key.

## 2. Decisions so far

| # | Question | Decision |
|---|----------|----------|
| 1 | Editor model | Source, Inline and Read share the note switch, as requested on 21 December 2026. `⌘E` returns from Read to the last editor (section 5.2). |
| 2 | Daily flow | One note per day that opens on launch and takes timestamped entries, plus ordinary standalone notes. |
| 3 | Organisation | Real subfolders, mirrored in the sidebar. |
| 4 | Quick capture | A global hotkey and a small floating capture panel, and a menu bar icon whose click opens a quick entry box (decision 27). Until 19 December 2026 this ended "No menu bar icon"; the user asked for one that day. |
| 5 | Storage | A folder the user picks, with detected defaults offered for iCloud Drive, OneDrive and similar. |
| 6 | File naming | The first heading becomes the filename; the file is renamed when the heading changes. |
| 7 | Extras | All of them: full-text search, pasted images, clickable task checkboxes, `[[wiki links]]`, code block highlighting, PDF and HTML export. |
| 8 | Distribution | Shared with other people: signed, notarised and downloadable (section 10). |
| 9 | Name | Russ.MD (the `russ.md` domain is owned). Bundle identifier `md.russ.RussMD`. |
| 10 | Hotkeys | Nothing on this Mac needs avoiding. Defaults: `⌃⌥Space` for the capture panel, `⌃⌥T` for today's note. Both configurable. A third, `⌃⌥A` for adding a todo, came with decision 33. |
| 11 | Capture entry format | A `## 14:32` heading per entry. |
| 12 | Standalone captures | A fixed `Inbox/` folder. |
| 13 | Licence | Open source under MIT. It is the simplest permissive licence, it is compatible with everything in the stack, and it matches the closest reference app. |
| 14 | Colour themes | Selectable, with the common IDE and terminal themes included (section 4.1). |
| 15 | Design direction | Paper Glass, amended in stages by decision 75. Three columns and serif titles, a date with day arrows on daily notes, and a frosted-glass window in which only the note is a solid sheet (section 4.2 and the [design document](design.md)). |
| 16 | Accent colour | A setting, not a fixed choice. All seven accents from the mockup are offered: ink blue (the default), petrol, forest, ochre, plum, graphite and red. On 22 December 2026 the user asked for the accent to be settable "for all themes", showing "the theme default and them our selection": the setting starts at the theme's own accent, and one chosen in its place is used in every theme (section 4.1). |
| 17 | Diagrams | Mermaid code blocks render as diagrams in the read view and in exports (section 3.7). |
| 18 | AI access | A bundled MCP server lets AI assistants search, read and add to the notes, so the folder can act as an assistant's long-term memory. Off until turned on, with three access levels (section 3.10). |
| 19 | MPL-2.0 dependencies | Accepted where a chosen dependency brings them in (`cssparser`, `cssparser-macros` and `dtoa-short` through `merman`; `option-ext` through GPUI Kit). They are used unmodified, and their notices go in the third-party licence list at release. GPL, AGPL and EPL stay excluded. |
| 20 | `merman` features | The `parity-svg` feature is on, with labels set to SVG text, so that ordinary Mermaid syntax the default output refuses still draws. The ELK layout features stay off (section 5.6). `core`'s `all-diagrams` feature turns the default features on for the app; the module on the website has only the kinds that can be edited there (section 3.26). |
| 21 | Code in the edit view | In the first version, fenced code in the source view is in the body font on the code background, because the stock editor draws one font. Monospaced code in the edit view arrives with the inline editor in milestone 9 (section 5.2), and did: in the inline style, fenced code being edited is in the monospace. |
| 22 | Spell checking | In the first version, using macOS's own spell checker, in the editor and the capture panel (section 3.11). Autocorrect and system text replacements are not in the first version. |
| 23 | Writing tools | Working with LanguageTool for Desktop and similar tools (Grammarly is the other common one) is a goal. It depends on things outside the app, so it is checked by test and is not promised (sections 3.11 and 5.8). The first test, in milestone 2 with an unbundled, unsigned program, did not work and is not taken as the answer: it is repeated with the signed app bundle in milestone 8. Repeated by the user with the signed 0.0.2 on 20 December 2026, it still did not work. The cause is in what the editor exposes, not in LanguageTool refusing an app it does not know: section 5.8 has the gaps and the fix. The fix departs from building every dependency from crates.io: two of GPUI Kit's dependencies, `gpui-base` and `accesskit_macos`, are built from patched copies in `vendor/` (section 5.1). That is because what was missing is inside them, where our code cannot reach, and the user chose patches kept as files over forks, so that GPUI Kit can still be updated until the fixes are released upstream. |
| 24 | Settings window | Built in milestone 1 with two panes, Appearance and Notes folder, because both sit on the theme and folder work done there. The other panes arrive with the milestones that need them, and no pane is shown empty. A change takes effect at once in every window and is saved at once: there is no Apply button and no restart (section 3.12). |
| 25 | Glass opacity | The window's glass is the panel colour at 70% by default, up from the design's first value of 64%, and it is a setting: Settings → Appearance → Window → Glass, 50% to 100% in steps of 5, where 100% is a solid window. More appearance settings are expected, and go in the same group. macOS Reduce Transparency makes the window solid whatever the setting says (sections 3.12 and 7, "Glass legibility"). |
| 26 | Images by URL | An image can be added to a note by pasting, by dropping or by URL. Adding by URL downloads the image once, when it is added, saves it in `assets/` like a pasted one and links to that file. The note then works offline and in other markdown tools, and nothing is fetched when a note is read. Since decisions 50 and 51 a pasted link is fetched for too, once. Chosen by the user on 19 December 2026 over keeping the web address and loading the image on every read. It is built in milestone 6 (section 3.7). |
| 27 | Menu bar icon | Asked for by the user on 19 December 2026: "Add a menu bar icon to the plan, if you left click on it opens a quick entry box (with some options) that goies into the inbox ready to edit / file". It is a second way in to capture beside the hotkey panel, which is unchanged. The options were put to the user the same day and confirmed ("Use those"): an optional title field; Inbox as the destination, with today's note as the other choice; "Open in Russ.MD after saving", off by default; `⌘↩` saves and closes and `Esc` closes and keeps the text; a right-click menu with Open Russ.MD, Today's Note, New Capture, Settings… and Quit Russ.MD; and a setting that hides the icon. Built in milestone 4 (section 3.3). On 21 December 2026 the user asked for the box's starting choices to be set in Settings: "Lets add the option to be able to choose the default for quick add, this should be the default order but we should let the user choose via a quick add section of the settings", naming Today's note, Todo and Inbox in that order, and then "they should choose if open should be on or off by default, off is the default". So the destinations are shown in that order, the box opens on Today's note until another is chosen in Settings → Quick add, and "Open in Russ.MD after saving" starts as that pane says, off by default. |
| 28 | Calendar in the sidebar | Asked for by the user on 19 December 2026: "Add a calendar view for the daily notes too from within the side bar at the top". A month calendar sits in the sidebar, under a row marked Calendar that follows Today, with a dot under each day that has a daily note; a click on a day opens that day's note. On 21 December 2026 the user replaced the week with a date and previous and next day arrows on daily notes only. The month stays in the sidebar. Section 3.2 says how it behaves and the design document's section 7.12 how it looks; it is drawn in the mockup. Shown a first drawing that day, with the calendar at the top of the sidebar, and asked when to build it, the user answered: "In 8, add it where you think but also make it a toggle so it can minimised and expanded". Shown that, with a chevron beside the month, they asked for the place and the toggle it has now: "Have the calendar under Today as a row marked calendar - and click in that expands it and then again mimises it". On 20 December 2026, as the building of it began, they moved it: "move the calendar to the bottom on the side rather then where we have it - also add a settings button at the very bottom below the calendar". So the Calendar row and its calendar are at the foot of the sidebar, below the folder tree, and no longer follow Today; the Settings row under them is decision 30. Once that was drawn the user answered: "Perfect". It is built in milestone 8. The Calendar row, its place and what a click on it does are the user's, and the remaining details are the coordinating session's, which the user saw and did not change. Decision 37 replaced the row and its place. |
| 29 | How the app is released | Settled by the user on 20 December 2026: "we will be deploying through Homebrew and building in github". The signed app is built by a GitHub Actions workflow in this repository and installed through a Homebrew cask in the user's tap. The user named Token Use, another of their apps, as the pattern: a release is a version tag, the workflow signs with a Developer ID certificate and notarises with an App Store Connect key held as repository secrets, attaches the disk image and its checksum to a GitHub Release, and a second workflow writes the cask. Section 10 has what follows from it, and [milestones-8-and-9.md](milestones-8-and-9.md) has what was read from that workflow. The checks and a signing workflow that is started by hand were built in milestone 8b ([release.md](release.md)); the release from a tag, the GitHub Release and the cask were written on 20 December 2026 at the user's request, in `release.yml`, and have not run, since no tag has been pushed. The cask waits for the repository to be public, because nobody else could download the image from a private repository's Release. |
| 30 | Settings at the foot of the sidebar | Asked for by the user on 20 December 2026, in the same message that moved the calendar (decision 28): "also add a settings button at the very bottom below the calendar". The last row of the sidebar, under the Calendar row and its calendar, is Settings, with a gear icon. A click opens the Settings window: the same action as `⌘,` and Russ.MD → Settings…, which both stay. Decision 55 moved it to the top of the sidebar. It is never the selected row. Drawn in the mockup; the design document's section 7.1 has how it looks. Once it was drawn the user answered: "Perfect". Built in milestone 8 with the calendar. |
| 31 | Tags | Asked for by the user on 20 December 2026: "also make the tags work better", and, given the choice, "Tags in notes, Bear-style". A `#tag` written in a note, or a nested `#parent/child`, is drawn as a chip in the read view and the inline style and lightly tinted in the source view. The sidebar lists the tags under Folders, a nested tag as a tree under its parent, and a click on a tag, there or on a chip, lists its notes. Search finds them, and `#tag` typed in the search narrows it to the notes with that tag. Tags written in a note's YAML front matter count too, are drawn as a row of chips in the front matter's place, and are read, never written, except when the user renames or removes a tag (decision 46): a tag is added in the app by writing `#tag` in the text. Tags are read from the notes whenever the folder is read and held in memory, like the search index; nothing is written to the notes folder for them. Folders stay the way notes are organised, and a tag is a second way to find them. This replaces the line in "Not in the first version" that put tags off. Section 3.13 |
| 32 | The app's own Trash | Asked for by the user on 20 December 2026: "also add trash managment", then, given the choice between a list of what had gone to the macOS Trash and a Trash of the app's own, "App's own Trash", and: "Let the user manually delete the trash and have a trash section (with icon) between the calendar and settings on the side bar". A note or a folder that is deleted moves into a Trash in the app's own folder on this Mac, not the macOS Trash, and stays there until the user deletes it: there is no emptying after a set time. A Trash row with a bin icon sits at the foot of the sidebar, between the Calendar row and the Settings row, and lists what is in it, latest first. From there an item can be read, put back where it was, or deleted now, and the whole Trash emptied; deleting asks first. Section 3.5 |
| 33 | Todos | Asked for by the user on 20 December 2026: "1. Quick add an item - lets add a quick add - this should add it to the top of the current days note - all daily notes should have a Todo section at the top 2. Todo view - we should add a Todo section to the main menu, it should show all todo's on a single page with options to show and hide completed ones". Given the choices, they took three ways to add one: a system-wide shortcut of its own, `⌃⌥A` by default and changeable in Settings, that opens a one-line box where `↩` adds and closes; a field at the top of the Todo page; and Todo as a third choice in the menu bar box beside Inbox and Today's note. They did not take a command in the app's menus. The Todo page lists every `- [ ]` in every note, grouped under its note, daily notes newest first and then the others; ticking one writes it back to its note, and a click on a note's name opens it. A new daily note is made with a `## Todo` section under its date; an older one gets the section only when a todo is added to it. Section 3.14 |
| 34 | Updates | Asked for by the user on 20 December 2026: "GPUI has update support - can we use it downloading and update if it was install directly or show an update is available if installed via homebrew". GPUI and GPUI Kit have no updater of their own; the nearest is a community crate, `gpui-updater-core` (MIT or Apache-2.0). Its network code is fixed to `ureq` with `rustls` and `aws-lc-rs`, a second HTTP and TLS stack of about 140 crates, one of them C, and the app has kept such a stack out (decision 26). Given the choice, the user took code of our own on the system's loader, following that crate's way of putting an update in place. So: the app asks GitHub for the latest release; a copy installed by hand downloads its disk image, checks it, swaps itself and restarts; a copy the Homebrew cask installed is told and given `brew upgrade --cask russ-md`. Section 3.15 has the detail. As first built, everything about an update was said in a callout above the note. The user changed that the same day: "Think we should move these to proper native notifications", then, of the callouts, "they are pinned in the editor window which is not really the place for them", and, of the split proposed in answer, "yes, go ahead with that split". So a release the app finds by itself is said in a macOS notification, an answer to Check for Updates in the system's alert, and the download, the install and Restart in a row at the foot of the sidebar; callouts are kept for what is about the open note (the design document, sections 7.11 and 7.15). |
| 35 | The rest of macOS | On 22 December 2026 the user asked what the app lacked to feel like "a premium native macOS application", and had the third pass of the answer built: sharing, printing, dragging notes out, opening files from Finder, `russmd://` links, a Dock menu and notes in windows of their own. The last changes the design's fourth principle, which was one window. Section 3.17 |
| 36 | Callouts, emoji and better exports | Asked for by the user on 22 December 2026: "lets add in note GitHub style call outs", "lets add and use more icons - github emjoii style" and, of the exports, "they need some TLC - they are functional but don't wow me". Sections 3.18, 3.19 and 3.7, and sections 7.17 and 11 of the design document. |
| 37 | The calendar opens from Today | On 22 December 2026 the user said of the calendar at the foot of the sidebar: "Not feeling it - thoughts?" Shown three drawings, a strip of the week, a month shaded by how much was written, and a popover opened from the Today row, they chose: "Popover from Today". So the month is no longer a part of the sidebar: a chevron at the end of the Today row opens it over the window, and it is gone once a day is chosen. The Calendar row at the foot is removed, and with it the `show_calendar` setting. This replaces the place and the toggle in decision 28; what the month shows is as it was. Section 3.2 and the design document, section 7.12. |
| 38 | Importing from Bear | Asked for by the user on 22 December 2026: "Bear - Think we can write an importer ?", and, once told what it would do, "Build the importer". It reads a backup or an export the user saves from Bear, never Bear's own database, shows what it found before anything is written, and puts the notes in a new folder, so that no note already there can be changed. Section 3.20 and the design document, section 7.18. |
| 39 | Files in notes | On 22 December 2026, after importing their own notes from Bear, the user said: "Think we need to handle non-image types better - PDF embed, SVG embed (and also dragging of files into the note to add them) thoughts?", and then: "For ones which we can not display inline - have a nice "file" view?". A PDF shows its first page on a card, a HEIC or AVIF photo is drawn, and any other file is a card with its name, kind and size. Any file can be dropped on a note or pasted in it, and goes in `assets/` as an image does. Section 3.21 and the design document, section 7.19. |
| 40 | Images and files stay drawn in the inline style | On 22 December 2026 the user said: "Images and inline editing in inline mode is terrible - it feels a little meh as we switch to the RAW mark down - is there a better way of handling this which means that images and content doesn't jump all over the place ? this also applys to non-rendered file types". So one with a line to itself is an exception to showing the markdown of the block the caret is in: it is selected where it stands, with a small bar for its description. Section 3.21 and the design document, section 6.3. |
| 41 | Icons and descriptions for folders | Asked for by the user on 22 December 2026: "custom icons for folders !!! find a compatible icon library and embed them then let the user add icons (and also meta data like desicrtiptions etc etc) for each folder", and, once told the choices, "Build it". The icons are Lucide's, which GPUI Kit already brings, so there is no new dependency. While it was being built the user added: "Lets have custom colors from the accents to them too". A folder can have an icon, a colour for it from the seven accents, and a description, kept in the app's own folder and never in the notes folder. Section 3.22 and the design document, section 7.20. |
| 42 | A note info overlay | Asked for by the user on 22 December 2026, after ideas borrowed from Bear were offered: "I like the idea of an overlay showing a ToC, Stats and over data (like history)", "Overlay bottom right", and then "maybe also show AI interactions? and a mini map - it should also be easily hidden and openable". It is inside the window, in tabs, at the user's word, and history was dates and not copies of earlier versions, until decision 45 the same day. Section 3.23 and the design document, section 7.21. |
| 43 | The Explore page | Asked for by the user on 22 December 2026: "One of the biggest selling points of obsidian is its deep links and views etc etc - what can we borrow ?", then "I like the idea of some sort explorer - what do you suggest?" and "we need to wow the user". Shown three mockups, they chose "Constellation only": a map of every note and the links between them, and any note in the middle with those it is linked to round it. While it was being built they asked for it to be fast with thousands of notes, for a zoom "so the user can get their bearings", for the folders at its foot to filter, for the wheel to zoom and the right button to drag, and for the Links tab of note info to be a small version of it. Section 3.24 and the design document, section 7.22. |
| 44 | What is dropped, and what is still wanted | On 22 December 2026, when a roadmap was written after 0.0.7, the user was asked whether three things not built were still wanted: renaming or removing a tag across notes, a universal build for Intel Macs, and the Icon Composer file. They answered "Dropped", and then "Lets keep Tag renaming". So the app stays Apple silicon only and keeps its `.icns` icon, and renaming a tag was built with note history (decision 46). Sections 1, 3.13, 9 and 10. |
| 45 | Earlier versions of a note | Asked for by the user on 22 December 2026: "think we could add git like tracking of changes using something like git ? will allow us track the history and also roll back notes?", with the rule that "it should be kept local". Given research that favoured compressed copies in the app's own folder over a git repository, and what the feature would do, they answered "Plan it". The app keeps earlier versions of each note on this Mac, shows what has changed since, and can put one back. While it was being planned they asked for "a nice interface to it too" and "a history / diff section in the info panel". Restoring brings back a version's front matter too. It replaces the end of decision 42, that history is dates and not copies. The look was drawn in three choices and the user answered "Your recommendations": changes in colour, the tab as a list, and the comparison as one text. Built on 22 December 2026. Section 3.25. |
| 46 | Conflicts and tags come with note history | On 22 December 2026, while decision 45 was being planned, the user asked: "anything in the roadmap which make sense during this plan ?" Told that two things did, comparing a conflict copy with its note and renaming or removing a tag across notes (decision 44), they answered "Ok, lets add all of that well". Both are parts of the same work, after history itself. Asked whether renaming a tag may change it in front matter too, they left it to the plan: "Front matter - not too fussed - so knock yourself out". So it may, for that command only and touching nothing but the tag, which is an exception to decision 31. Built the same day. Sections 3.6, 3.13 and 3.25. |
| 47 | Diagrams are edited where they are drawn | On 22 December 2026 the user asked: "Diagrams !!! Lets create a full on inline editor please - i assume there is a libary we can drop in and use - what you think?" There was none to use: the visual Mermaid editors are web pages, `mermaid.js` in a web view would bring its ELK layout (EPL) with it, and the flow chart crates for GPUI need GPUI 0.2. Told that it could be built on `merman`, which the app has already, with flowcharts first, then sequence diagrams, then state, class and entity relationship diagrams, and the source with a drawing under it for every other kind, and that Mermaid would go on deciding where each box is put, they answered "Do all of the things please", and while it was being built "Add mind map to the list of types too". Built the same day. They then asked: "and also port the functionality over to the webtool", so the Diagrams tool on russ.md edits the same way. Section 3.26. |
| 48 | Animated images play | On 23 December 2026 the user put a terminal recording, an SVG made by their own `terminal-svg`, in a note and found that it did not move: "Add an animated SVG to one of my notes - but its rendered static - anything we need to do". It was worse than still: every frame is hidden until its moment, so it was an empty window. Told that it could play with no web view, that only a drawing that steps from frame to frame would, and that long ones needed a limit, they answered "Build it". GIFs, which did not play either, came with it. While it was being built they asked for "animated PNGs / WebPs etc" too. Section 3.27. |
| 49 | A video is a card with a still | On 23 December 2026 the user asked: "Can we also add MP4 and other video formats with a proper player? or do you think that is a step too far?" Told that a player in the note would be a step too far for now, needing sound, controls and a macOS view laid over a note that scrolls, and that a card with a still from the video, its length and a button to open it would not, they answered "Add video cards". Section 3.21. |
| 50 | A video on the web is a card | On 23 December 2026 the user asked: "Can we add previews for youtube liknks etc etc ?" They were offered a card made from a title and a picture fetched once and saved with the note, for YouTube and Vimeo first, and asked when to fetch: only when they ask, or when a link is pasted. They chose "When I paste a link". So this, and decision 51, are the only things the app fetches for a note without being asked each time; decision 26 stands, and nothing is fetched when a note is read. Section 3.28. |
| 51 | Any web page is a card | On 23 December 2026, with the video cards built, the user asked: "Add cards for ordinary web pages too - use the OG if there is one - OG on the left and meta data on the tight" (they put "tight" right to "right" in their next message). It is made when a link is pasted, as decision 50 has it. Section 3.29. |
| 52 | A command and a terminal version | On 24 December 2026 the user asked, of two of their other apps: "look at azdocs and ssl-toolkit - note how we are shipping a CLI - think we can use the CLI to add to the daily note, todos etc etc ? also a nice TUI version ?" Told that it could be a small program of its own inside the app, built on `core`, with the terminal version kept small and notes edited in the user's own editor, they answered "Build both", as one milestone, the commands first. Section 3.30, and the design document, section 7.24. |
| 53 | A Terminal pane in Settings, and a dark terminal | On 24 December 2026 the user saw the terminal version in Paper Light and asked: "think we should default to dark more though - its a little too much", with "theme selection for the CLI in the GUI" and an option to install the command, in a "dedicated terminal section in the settings put all of the config in there". So the terminal version has a theme of its own, Paper Dark by default, which replaces what decision 52 had: the app's theme. Section 3.30. |
| 54 | Cards from quick capture | On 25 December 2026 the user said: "quick entry for things like YouTube links don't generate the preview - i would like it to". Until then an address pasted in the capture panel or the quick entry box stayed an address. It now becomes a card once the entry is saved. Later that day a web page's address they had added from the menu bar stayed a link, which is what a typed one did, and they asked: "Can we do the same for normal links?" So in quick capture any address on a line of its own becomes a card, typed or pasted: saving the entry is what asks for it. In the editor decision 50 stands, and only a pasted address is fetched. Either way it is fetched once. Section 3.28. |
| 55 | Quieter window chrome | On 25 December 2026 the user showed Bear's window: "think we should adjust our slightly with two glass for the side bars and adopt its layout - its a little less cluttered than ours". Shown a drawing, they answered: "Build all of it", "Two glass tones, new list header, Settings at the top, one sheet menu". The sidebar's glass is a tone deeper than the rest and the hairline beside it went. The note list is headed by the name of what it shows, which opens the order menu, with buttons for search and a new note. Settings moved from the foot of the sidebar to beside the window buttons, which replaces the place decision 30 gave it. Info and Share are in the menu of the button with three dots. The design document, sections 4, 7.1, 7.2 and 7.3. |
| 56 | Links | On 25 December 2026 the user asked: "New feature time - Links !!! can you create a the ability to have a links directory - think https://raindrop.io this should be its own decicated section and step away from the markdown editing". Asked five questions, they agreed that each link is one markdown file and that links and notes share their tags; asked for a bookmark for the browser ("can we have a javascript bookmarklet?") and for "Save to Links" on a card in a note; and had nothing to import. Shown a drawing with a choice of layouts, they answered: "Sidebar, click opens": collections take the place of Folders in the sidebar while Links is on show, and a click on a card opens the page. They added: "Also - add "Collections"", "groups of links etc etc", and: "Add a config option for where collections go please" and "Default to top". So collections are along the top of the page unless the setting puts them in the sidebar. A saved link is fetched for once, as a pasted one is (decisions 50 and 51). Section 3.31, and the design document, section 7.25. |
| 57 | Highlights | On 25 December 2026, while highlights in saved pages were being built, the user asked: "Also - add highlights to normal markdown etc we can have that across the app - come up with a standard markdown code for it please". CommonMark has none. `==words==` was chosen, because Obsidian, Typora, iA Writer, Bear and Pandoc read it already, so a note keeps its meaning outside the app. See section 3.7. |
| 58 | Due dates in todos | On 25 December 2026 the user asked: "Review the road map - anything more we can add at the moment?" Offered small gaps, due dates and templates, they answered: "2 and 3 plus Small gaps please  - no need to show me just crack on". A day is written in the todo's own line as `due:2026-12-28`, because a note must go on meaning the same in any other app, and it can be typed as a word. Reminders and repeats followed (decision 61). Section 3.14. |
| 59 | Templates | Asked for in the same message. A template is a note in a folder, not a thing of the app's own, so it can be written and read like any other. The daily note's layout can be one. The user added: "The templates should have their own dedicated section in the settings menu", and of the first pane, a list and a table: "Settings for the templates look terrible". So each is drawn there as a small page. Section 3.32. |
| 60 | Five small gaps | The same message. Find and replace in a note (section 3.8), tags offered after `#` (3.13), the text of saved pages searched from Links and found in while reading (3.31), a Help menu (3.9), and tools for an assistant to add a todo and save a link (3.10). |
| 61 | Reminders and repeating todos | On 25 December 2026, offered what was left of the road map, the user answered "Done 1 > 4", the first of which was reminders and repeats, and added: "Do forget to use the native notifications we already have setup", corrected to "Don't even". So a reminder is one of the app's own notifications (section 3.15), and nothing runs when the app does not. How often a todo comes round, and its time, are written in its line, as its day is. Section 3.14. |
| 62 | Maths | The second of the four in "Done 1 > 4". Formulas are written in LaTeX's notation between dollar signs, as GitHub, Obsidian and Pandoc have it, and drawn by RaTeX, an MIT port of KaTeX in Rust, with KaTeX's fonts (SIL Open Font License) inside the app. The drawing is made by our own code, because RaTeX's looks through the system's fonts each time. `crates/web` has none of it. Section 3.33. |
| 63 | Search by meaning | The third. Written up and not built: [search-by-meaning.md](search-by-meaning.md) has the models, their sizes and licences, what macOS's own can do, and what it means for privacy. It recommends a test before anything is built. |
| 64 | Finishing off todos | On 25 December 2026, asked what else could be added, the road map's remaining small things were offered in three sets and the user answered "Do 1,2 and 3". The first: putting a reminder off, one ahead of its time, and the Todo page as a calendar (section 3.14). Putting off is on the notification, for 10 minutes or an hour, and is kept with the app's data and not in the note. How long ahead is one setting for every todo with a time, so there is no more to write in a note. |
| 65 | Other forms of a word, and slips, in search | The second of the three in "Do 1,2 and 3". The word search finds `invoice` for `invoices`, and the nearest word there is for one that is in no note, and says so (section 3.8). It is done with rules for English and a count of slips, with no dictionary and nothing to download. It is the step that [search-by-meaning.md](search-by-meaning.md) says to take before any model. |
| 66 | Tags from a menu, a folder's template, and formulas in headings | The third of the three in "Do 1,2 and 3". A note's menu has Tags, for one note or for several (section 3.13). What is added goes in the note's text as `#tag`, never in front matter, so the rule that the app does not write front matter by itself has no new exception; taking a tag off changes front matter where the tag is there, which is removing a tag, as decision 46 has it, for the notes chosen and no others. A folder can have a template that its new notes begin from (section 3.22). A formula in a second-level heading is drawn (section 3.33). |
| 67 | Six gaps | Asked "Any more gaps?", the answer on 25 December 2026 was a list of six, and the user said "Do all 6". They are milestone 21: quick capture on the screen in use (section 3.3), the Todo calendar by week and todos with no day on it (section 3.14), links brought in from Raindrop and browsers (section 3.31), saved searches (section 3.8), a note shown inside another (section 3.7) and folding headings (section 3.7). |
| 68 | Three columns in the terminal | On 25 December 2026, while the six gaps were being built, the user asked: "Anything we can add to the terminal version too?" and then "Do a quick pass of the tui it's a little basic think we can have the thre columns etc etc". The terminal version has the app's sidebar, list and note side by side (section 3.30) in place of its three pages. |
| 69 | Six more things in the terminal | Offered a list on 25 December 2026, after 0.0.12 was tagged, the user said: "Do all the terminal ones please". The terminal version follows links and lists what links to a note, ticks and dates todos, begins a note from a template, saves a web page and takes the mouse (section 3.30). It can now ask a web page for its title, by the same rules as the app, so the command is no longer without the network. |
| 70 | Pictures in the terminal | The user said on 25 December 2026: "Think in certain terminal types we can display images - I use ghostty". A note's images and diagrams are drawn in Ghostty and kitty, through Kitty's graphics protocol with its Unicode placeholders, and named in every other terminal (section 3.30) |
| 71 | Text in PDFs and pictures, before any AI in the app | On 25 December 2026 the user asked what was missing, and thought of "AI integration with API keys and local clients". Told that small AI actions on a note would be worth having and would reverse a line in section 1, and that text in PDFs and pictures not being searchable was the largest gap without AI, they answered: "Non-AI gaps first", "Plan text search in PDFs and images, and leave AI for later". So section 1 stands: the app calls no model of its own. Section 3.34 and milestone 22. Of the parts it was planned in, the user chose the reading first: "Build reading first". |
| 72 | Markdown files outside the notes folder | The user asked on 26 December 2026: "standalone editor - think we can edit outside the notebook folder? how would you approach it?", and was told that this reverses the rule of section 3.17 that such a file is never edited where it is. They answered: "Build stage one", "Open and save outside files in their own window; no image adding yet". A file from elsewhere is opened and saved where it is, in a window of its own. It is not a note: the notes folder, its index, its history and AI access know nothing of it (section 3.35) |
| 73 | Colour in the source view | The user asked on 26 December 2026: "For the source - for all think we can add code highlighting?", then "I mean HTML and Markdown in the source view are highlighted". The source view colours headings, link text, addresses, inline code, HTML and fenced code in the theme's syntax colours (the design document, section 6.3). `core::markdown::colour` finds them, and the colours lie under the scan's own styles; fenced code is read by the highlighter the read view uses, a block read again only when its text changes. The inline style is unchanged. A fenced block inside a quotation is not coloured, since the scan does not treat it as a block. The user then asked: "also back port the HTML and code coloring t the TUI as well". The terminal version shows a note drawn and never its source, so there it is the code blocks that are coloured, `html` ones by `core::markdown::colour`. It reads the others with the grammar crates GPUI Kit brings, at the same versions, added to `crates/cli` (all MIT); its rules for Rust, Go, JavaScript and TypeScript are the grammars' own, not the Kit's, so a word may be coloured in one and not the other |
| 74 | Open Recent, and outside windows at launch | Asked what to build next for files outside the notes folder, on 26 December 2026, the user chose "Recent and reopen": Open Recent, and their windows brought back at launch, with no images. Section 3.35. |
| 75 | Pro interface | See the [scope](pro.md) and [window layouts](mockups/pro.html). Keep native window controls, independent columns, the separate Settings window and a flush content pane. Pro replaces Paper. Explore now selects in place with a link inspector. This decision supersedes conflicting details of earlier designs. |
| 76 | Writing in the terminal version | On 26 December 2026 the user asked of the terminal version: "Is there a better editor we can drop in?" Told that this would change decision 52, which left notes to the user's own editor, and shown four widgets, they answered: "Try tui-textarea-2", "Build it in on a branch, test with long notes, and keep your own editor on E". `e` writes in the note in its own column, and `E` hands it to `$VISUAL` or `$EDITOR` as `e` did. Section 3.30 |

## 3. How it behaves

### 3.1 Main window

```mermaid
flowchart LR
    subgraph window["Main window"]
        direction LR
        sidebar["Sidebar<br/><br/>Today<br/>All notes<br/>Inbox<br/>Todo, Links, Explore<br/>Folders, searches and tags<br/>Trash"]
        list["Note list<br/><br/>Name and order, search, new note<br/>Notes, in the order chosen"]
        subgraph sheet["Content pane"]
            direction TB
            strip["Note header<br/>Source, Inline and Read"]
            note["The note"]
            strip --- note
        end
        sidebar ~~~ list ~~~ sheet
    end
```

Compare the [four column layouts](mockups/pro.html#today) using the same daily note.

- **Window.** macOS draws the traffic lights over the first visible column. Settings sits at the top right of the sidebar. The sidebar and note list use two tones of glass. Opaque content reaches the outer edges of the window.
- **Sidebar.** Today, All notes, Inbox, Todo, Links and Explore sit above folders, saved searches and tags. Trash remains at the foot. All notes restores the last note when leaving Todo, Links or Explore.
- **Note list.** Notes in the selected folder and the folders inside it, by date edited unless another order is chosen (date created or name, each either way round, remembered for each folder, each tag and All notes in `settings.json`, as the user asked on 22 December 2026): title, a two-line snippet, a relative date. (Subfolders were added in milestone 1: a folder that holds only folders, such as `Work` in the mockup, would otherwise list nothing.) The selected note is picked out with a soft translucent tint, deliberately quieter than the sheet so that the note stays the only solid surface. Pinned notes come first, under a label, with the rest under a second label; with nothing pinned the list has no labels (the design document, section 7.2). A note is pinned and unpinned from its menu in the list, and the open note from File → Pin Note and the palette. A pin belongs to the note, so the note is in the pinned group of every list that shows it. Which notes are pinned is the app's own state, in `pins.json` in its data folder (section 3.4): not in the notes folder, which holds only notes, and not in a note's front matter, which is never modified. So a pin is on this Mac and does not sync with the notes. A move or a rename made in the app, of the note or of a folder above it, carries the pin; the Trash takes it. A move or a rename made outside the app, by Finder, a sync client or an assistant through the MCP server, cannot be followed, and the pin is left behind on the old path.
- **The daily notes in the list.** Asked for by the user on 22 December 2026: "the dailly file view - this should keep things in date order with new to old etc", and then "Add month dividers too". Under Today and the daily folder the notes are in order of the day each is for, never of the last edit, newest first unless turned round, with a label for each month. The direction is the only choice the list offers: "make sure that daily only has date and assending / desending".
- **Several notes.** `⌘`-click, `⇧`-click, `⇧↑`, `⇧↓` and `⌘A` select more than one note. No note is open then, and Move To, a drag, Pin, Duplicate and Move to Trash act on all of them as one step. Not in the Trash, nor in search results.
- **Sheet.** The note fills its pane. Inline and Read centre the saved reading width or use full width within the margins. Source fills the pane. Scrollbars stay at the pane edge.
- **Note header.** The first two buttons toggle the sidebar and list. An open daily note has a calendar button between day arrows. Other notes show their path. Source, Inline, Read and the note menu are at the right.
- Sidebar and note list each collapse. With both hidden the window is just the sheet (focus mode). `⌘\` hides and shows the sidebar, `⌘⇧\` enters and leaves focus mode, and View has an item for each column and for focus mode. Leaving focus mode brings back the columns that were on show when it was entered. A column that something is about to be typed in comes back by itself: the note list for `⌘⇧F`, the sidebar for naming a folder.
- The sidebar and the note list are each made wider or narrower by dragging their right-hand edge, the sidebar between 180 and 340 points and the note list between 220 and 460. A double click on an edge puts its column back to the width it started with. The sheet always keeps at least 440 points: in a narrow window the note list gives way first and then the sidebar, and the widths that were chosen come back when there is room again.

### 3.2 Daily note

- Path: `Daily/YYYY-MM-DD.md`, for example `Daily/2026-12-19.md`. The folder name is a setting.
- Created the first time it is needed that day, with a heading such as `# Saturday 19 December 2026`.
- The app opens on today's note at launch (setting: reopen the last note instead).
- Daily notes are exempt from the title-to-filename rule, so the files always sort by date.
- "Today" in the sidebar always points at the current date, including after midnight while the app is open.
- `⌘⌥←` and `⌘⌥→` step to the previous and next day's note.
- **A month calendar, in a popover under the Today row** (decisions 28 and 37). Asked for by the user on 19 December 2026 and built in milestone 8 at the foot of the sidebar; moved to a popover on 22 December, at their choice.
  - It shows every day of one month, Monday first. A day that has a daily note is in full ink with a dot under it. Today is filled with the accent. The day whose note is on the sheet, when that is not today, has the neutral selection fill. Days after today, and the days of the months either side that fill out the first and last weeks, are muted.
  - A click on a day opens that day's note, or, where there is none, shows the empty day with the offer to start one. A day's note is not made by looking at it.
  - Two arrows step a month back and forward, and a click on the month's name returns to the month that has today in it. The calendar follows the sheet: when a daily note is opened from anywhere, its month is shown. It follows midnight when showing the current month.
  - Which days have a note comes from the list of files the app already keeps, so the calendar reads nothing from disk of its own and writes nothing.
  - The chevron at the end of the Today row opens it and closes it; the rest of the row still goes to today. View → Show Calendar and the calendar button above an open daily note open it too, first showing the sidebar if that is hidden. It opens on the month of the day on the sheet, or on this month. Choosing a day, `esc`, a click anywhere outside it or hiding the sidebar closes it, and the keyboard goes back to where it was. That click outside does nothing else, as with a menu. Whether it is open is not kept: the app always starts with it closed.

As built in milestone 4:

- A new daily note holds its heading and one blank line, and nothing else. Since milestone 11 it holds its heading, a blank line, `## Todo` and a blank line (decision 33, section 3.14); a daily note made before then is left as it is. It is made by a write that fails if the file is already there, so a note that a sync client delivers at the same moment is never replaced.
- Only today's note is made without being asked. Any other day that has no note is shown as one line on the sheet, "No note for Sunday 20 December 2026", with `↩` to start it; nothing is written until then. Looking back through a week therefore leaves no empty files behind.
- The two keys step one calendar day from the day on the sheet, whether or not that day has a note. From a standalone note they step from today.
- The arrows beside the date use the same actions as `⌘⌥←` and `⌘⌥→`, including when the day on the sheet has no note yet.
- The app opens on today's note with "All notes" selected, as the mockup shows it. `⌘T` and "Today" in the sidebar show today's note in the list of daily notes.
- Midnight: the app reads the date every ten seconds and each time its window comes forward. From then on "Today", the calendar, the relative dates in the list, both system-wide shortcuts and the capture panel go by the new date. The note on the sheet is not changed under the user: yesterday's stays open until they ask for today's.
- In the note list a daily note's line shows its latest entry, the time and the text, as the mockup does.
- Until milestone 8 the folder was `Daily` and could not be changed, and the app always opened on today's note.

As built in milestone 8, the two settings of this section are in Settings → General (section 3.12):

- **The folder's name.** One plain folder name at the top of the notes folder, `Daily` by default. The app, the capture panel and the MCP server all read it from the settings file, so they agree. Changing it renames and moves nothing: the notes in the folder that had the name before stay where they are and become ordinary notes, listed and searched like any other, no longer marked in the calendar and no longer exempt from the title-to-filename rule; naming the folder back makes them daily notes again. A name that is the Inbox's, the `assets` folder's or the assistant's folder's is refused, as is one with a path separator in it or with `#`, `|`, `[` or `]`, which a wiki link reads as its own marks (section 3.5), and Settings says why. A name saved before those four were refused is still read as it is, so the daily notes do not move to `Daily` by themselves. Moving the old notes into the new folder is the user's to do, in the app or in the Finder.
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
- Both hotkeys are configurable. The defaults are `⌃⌥Space` for the panel and `⌃⌥T` for today's note, which stay clear of Spotlight and of Quiet.md's `⌥Space`. A third, `⌃⌥A`, opens a box that adds a todo (decision 33, section 3.14).

**The menu bar icon** (decision 27, 19 December 2026).

- While the app is running its mark is in the menu bar. It is also the visible sign that the app is still running after its window has been closed.
- A click on it opens a quick entry box under it. What is entered is saved as a new note in `Inbox/`, ready to be edited or filed later. It is a second way in to capture beside the hotkey panel, whose keys do not change.
- The box has an optional title above the text. With a title, the note begins with it as its heading and is named after it; with none, the note is named from its first line, as other notes are.
- Where it goes is a choice of three, Today's note, Todo and Inbox, in that order. Each time the box opens it is on the one chosen in Settings → Quick add, Today's note unless another has been chosen there; until 21 December 2026 it was always Inbox. A choice made in the box holds for that entry only. Today's note adds the text under a time heading exactly as the panel's `⌘↩` does; the title is not used then, and the box shows that it is not.
- "Open in Russ.MD after saving" brings the main window forward on the note that was saved. Whether it is ticked when the box opens is set in Settings → Quick add, off by default. Ticking it in the box holds for that entry only; until 21 December 2026 ticking it there changed the setting.
- `⌘↩` saves and closes. `Esc` closes and keeps what was typed, the title included, for next time. The text is the same kept text as the capture panel's: what is left in one is there in the other.
- A right click on the icon, or a click with `⌃` held, shows a short menu: Open Russ.MD, Today's Note, New Capture, Settings… and Quit Russ.MD. Each is one of the app's named actions; New Capture opens the hotkey's panel.
- The icon can be hidden in Settings (section 3.12). The shortcuts work without it.
- Since milestone 11 the choice is of three: Inbox, Today's note and Todo. Todo adds each line of the text to today's note as a todo, in its Todo section (section 3.14); the title is not used, as with Today's note.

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

**The panel.** It is a pop-up window (section 5.1) on the display the pointer is on (the main one until 25 December 2026), a fifth of the way down, and grows downwards from two lines of text to twelve before it scrolls. Unsent text is kept when the panel closes and across a quit, in `capture-draft.md` in the app's Application Support folder. The capture shortcut pressed again closes the panel. So does a click anywhere outside it: a panel left open behind other windows would take the next thing typed. If no notes folder has been chosen yet, the shortcut shows the main window with the first-run choice instead.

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

- **Title.** The first `# ` heading in the note. With no heading, the first non-empty line, passing over lines that are only HTML tags or comments, which open many a README; a line of HTML with words in it gives the words. YAML front matter at the top of a file is skipped when looking for the title, and is modified only when the user renames or removes a tag (section 3.13) or puts back an earlier version (section 3.25).
- **Filename.** The title with characters that are unsafe in filenames (`/`, `:`, `\`, control characters, a leading `.`) removed, trimmed, and cut to a sensible length. The characters a wiki link reads as its own marks, `#`, `|`, `[` and `]`, are removed too, so that the link a rename writes always finds the note: a file called `Q# Plan.md` could not be linked to, because `[[Q# Plan]]` is the heading "Plan" of a note "Q". They were added on 20 December 2026, after a title with `#` in it was found to leave broken links (the note on milestone 9 at the end of section 6). A new note with no title yet is `Untitled.md`. A clash with an existing file adds ` 2`, ` 3`, and so on.
- **Renaming.** The file is renamed when the title has settled, not on every keystroke: when the cursor leaves the title line, when the note loses focus, or after a short pause. Wiki links pointing at the old name are updated in the same step, in every note, and the same is done when a note or a folder is moved; built in milestone 5, and section 3.7 says what is rewritten and how. As built in milestone 2 the pause is two seconds, and a file is renamed only after its title has been changed in the app since the note was opened or reloaded, which is how a name given outside the app is left alone. Daily notes keep their dates as names whatever their headings say (section 3.2).
- **Rename and Duplicate**, on a note's menu, were added on 22 December 2026. Rename changes the title line and then the file, so the file name still follows the title. A daily note has no Rename. Duplicate writes "Title copy" as both.
- **Undo.** Added on 22 December 2026. `⌘Z` with the keyboard in the sidebar or the list takes back the last move, rename, duplicate or move to the Trash, and `⇧⌘Z` does it again. These jobs run one at a time (`workspace/filing`): one that depends on links waits until the last one's links are rewritten and the folder has been read again. Each keeps what is needed to go back, in memory, for 50 steps, and later moves carry those paths with them. An item deleted from the app's Trash is dropped from the steps. In the editor `⌘Z` is about its text, as before.
- **Creation dates.** An atomic write makes a new file, which lost the original's creation date. Since 22 December 2026 the date is carried over. Notes saved before then keep the later date.
- **Renames made outside the app** are respected. The filename only follows the heading when the heading is edited in the app.
- **Saving.** There is no save command. Changes are written after a short pause in typing (0.7 seconds as built) and whenever the note loses focus, another note is opened or the app quits. Each write goes to a temporary file that is then renamed over the original, so a crash or a sync client can never see a half-written note.
- **Deleting** moves a note or a folder into the app's own Trash, a folder called `Trash` beside the settings, and not into the macOS Trash (decision 32). Nothing is written into the notes folder for it. Each item goes into a folder of its own there with a record of where it came from, when, and the images that went with it; the Trash row at the foot of the sidebar lists the items of the notes folder in use, latest first, so that each notes folder keeps its own, as pins do. Selecting an item draws it on the sheet, read-only, with its images and diagrams, under a bar that says where it was and has Put Back and Delete Now. **Put Back** moves the item and its images to where they were; when that name has been taken since, the item takes a free one, ` 2` and so on, as a new note does, and the callout says so. **Delete Now** removes one item and **Empty Trash** (File menu, the palette, the Trash row's menu and the button over the list) removes them all, each after a native alert, because it cannot be undone. Nothing is deleted any other way: the user asked for the Trash to be emptied by hand only. A note a sync client has not downloaded is read first, so that it is fetched before it moves. When the notes folder is on another disk from the app's own folder, a rename cannot move the item, and it goes to the macOS Trash instead, as before, with a callout that says so. A note and a folder can be dragged on to the Trash row too. A note takes with it the images in `assets/` that it shows and no other note mentions: the user asked for that on 20 December 2026, after a note went to the Trash and its pasted image stayed ("Moved the note to the trash and the asset remained - we should sort that too"). An image counts as mentioned when its file name appears anywhere in another note, so one shown through HTML or a wiki link is kept too. When some note cannot be read, one not yet downloaded for instance, every image stays, since it cannot be told whether that note shows it. An image outside `assets/` was put there by someone and is never taken. A folder sent to the Trash takes its own contents only. Before 20 December 2026 deleting used the macOS Trash, and items sent there then stay there.
- **Format.** UTF-8. Existing line endings are preserved. `.md` and `.markdown` files are listed; other files and hidden files are ignored.

### 3.6 When files change underneath the app

Sync clients and other editors will modify the folder while the app is open.

- The folder is watched. New, changed, moved and deleted files show up in the sidebar and list without a refresh.
- If the open note changes on disk and has no unsaved edits, it reloads in place, keeping the cursor where possible.
- If it changes on disk while there are unsaved edits, neither side is thrown away: the app's version is saved alongside as `Title (conflict 2026-12-19 14.32).md` and a callout above the note says so (the design document, section 7.11). As built in milestone 2 it is a warning with one button, "Show My Version", which opens the copy. Since 22 December 2026 it has a second button before that one, **Compare**, which shows the two sides as one text with what differs marked (decision 46; section 3.25).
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

**Source in the Pro window.** The [Source preview](mockups/pro.html#source) shows the daily note with its Markdown, code colours, active line and cursor position. The gutter counts logical lines. Fold candidates come from heading ranges, front matter and fenced blocks. The down arrow is visible at rest. Folding the section hides its last body line too, keeps the next heading visible and changes the arrow to point right. A folded code block retains its closing fence. The [folded preview](mockups/pro.html#source-folded) shows the gap in numbering. The fold changes the display only. Inline and Read keep their heading controls on hover for open sections and always visible for folded ones.


- CommonMark with the GitHub extensions: tables, task lists, strikethrough, autolinks, footnotes.
- **Read view** renders headings, lists, block quotes, tables, links, images and fenced code blocks with syntax highlighting. Links open in the browser. In a dark theme, a `<picture>` with a `<source>` for a dark colour scheme shows that image, in the read view and the inline style, asked for by the user on 26 December 2026 (`core::reading::dark_pictures`). Sources for other media are not used, and exports are as before.
- **Task checkboxes** are clickable in the read view, and in the inline style. A click rewrites `[ ]` to `[x]` in the source. In the editor, `⌘L` toggles the task on the line the caret is on: a line that is not a task becomes an open one (a list item gains a box, any other line gains `- [ ]` after its indentation), an open task is ticked and a ticked one is opened again. With several lines selected, lines that are not tasks are made tasks first; when all are tasks they are all ticked, and when all are ticked they are all opened.
- **Bold and italic.** `⌘B` and `⌘I` put `**` or `*` round the selection, inside any list marker, box, quote mark or heading mark and on each line of a selection of several, and take the marks away again if they are there. With only a caret they write an empty pair with the caret in the middle; pressed again there the pair goes, and pressed at the end of emphasised words the caret steps over the closing mark, so the key turns the emphasis on and off as it is typed. Each press of `⌘L`, `⌘B` or `⌘I` is one step for undo. None of the three does anything in the read view, in a fenced code block or in front matter. They are in the Format menu and the palette. Milestone 9 added three more there, with no key, which the inline style's formatting bar also offers: Strikethrough puts `~~` round the selection and Code puts backticks round it, each taking its marks away again when they are there, and Link makes the selected words a link's text, `[words]()`, with the caret where its address goes, or a selected address its address, `[](address)`, with the caret where its text goes. Where an empty pair would be read as something else, `====` under a paragraph (a heading) or `~~~~` on a line of its own (a code fence), it is written with a selected space in it, which typing replaces.
- **Highlights** (decision 57). `==words==` is drawn with ochre at 30% behind the words, in Source, Inline, Read, the comparison with an earlier version, an exported page or PDF, and the terminal. `⇧⌘H` puts the marks on and takes them off as `⌘B` does its own, and Highlight is in the Format menu, the palette and the inline style's bar. `core::marker` has the rules, and every view goes by it but the Kit's text view, which has the same ones in `patches/gpui-base/0009-highlight-marks.patch`; a test holds the two to the same cases.
  - The marks pair as `~~` does: the first is up against the word after it and the second against the word before it, both in one paragraph, and in the same link or emphasis if they are in one. Bold, links and code can be inside. In code they are code.
  - One rule more keeps code that is not marked as code from changing. In `x==1 and y==2` both marks have a letter or digit on their outer side and there is a space between them, and that is no highlight. `un==believ==able` is one.
  - `<mark>` in a note, which is what an import from Bear wrote until now, is drawn the same. The import now leaves `==` as it is.
  - A saved page's highlights (section 3.31) are not kept this way. The text of the page is the page's and can be fetched again, which would lose them, so they are quotations in a section of their own.
- **Wiki links.** `[[Note title]]` and `[[Note title|shown text]]`. Typing `[[` offers matching notes. The target is found by filename anywhere in the folder, which matches how Obsidian resolves them. Following a link to a note that does not exist creates it. As built in milestone 5:
  - **What is a link.** The note is parsed, so a `[[...]]` in a code block, inline code, an HTML block or the front matter is not one. `[[Title#Heading]]` goes to that heading of the note, and `[[#Heading]]` to a heading of the note the link is in. One limit: `[[Title|shown text]]` inside a table cell is not a link, because the bar ends the cell first.
  - **Which note.** The target is a file name without its extension, matched whatever its case and however its spaces are written. Folders written before it narrow the match: `[[Projects/Kickoff]]` is a note called Kickoff in a folder called Projects, at any depth. When more than one note has the name, the one chosen is, in order: for a target with folders, the note at exactly that path from the top of the notes folder; a note in the linking note's own folder; the note nearest the top of the notes folder; the first by path. A target holding characters a file name cannot (`[[Budget: 2027]]`) finds the note whose file name was made from that title. A target ending in `.md` or `.markdown` names that file when there is one, and is otherwise a title that happens to end that way: `[[Russ.MD]]` is the note `Russ.MD.md`. That was found on 20 December 2026, when links to the project's own front page, written through the MCP server, found nothing; a rename keeps such a link a title, and following one to a missing note makes a note of that title, unless the ending is written in lower case as an extension. A title with `#`, `|`, `[` or `]` in it cannot be written as a target at all, since those are the link's own marks, so its note is linked by its file name, which leaves them out (section 3.5): the note titled "Q# Plan" is `[[Q Plan]]`.
  - **Daily notes** are named by date, and a link finds one by that name like any other note: `[[2026-12-19]]` is `Daily/2026-12-19.md`. A daily note's heading ("Saturday 19 December 2026") is not its name, so a link written with those words finds it only if some note has that file name. Following a date that has no note makes that day's daily note, with its usual heading.
  - **Following.** In the edit view `⌥↩` follows the link the caret is in, and a `⌘` click follows the one clicked. In the read view a wiki link is drawn as a link, showing its shown text, or its target with `›` before a heading, and a click follows it. So does a click on a link in a block of the inline style that is drawn and not showing its markdown, and resting the pointer on one shows where it goes (the design document, section 6.3). The note opens in the view that was showing, at the heading when the link names one.
  - **A link to a note that is not there** makes it when followed. It is made beside the note the link is in; from a daily note it is made in `Inbox`, because the daily folder holds only the days; a target with folders is made in those folders, from the top of the notes folder. The new note holds its title as a heading and a blank line, and opens in the edit view. A target that cannot name a file makes nothing and says so in a callout.
  - **After `[[`** up to twelve notes are offered, ranked as the palette ranks them (section 3.8) against file names and titles, the newest edit first until something is typed. Accepting one writes the shortest target that finds it, which is the name, or the folder and the name when another note shares it, and the closing brackets. Nothing is offered inside a fenced code block or inline code, where the brackets are code. In the inline style the list is drawn under that view's caret, and is offered only for what is typed: a tick or a click that changes the text near a `[[` offers nothing.
  - **A note shown inside another** (decision 67, built 25 December 2026; `core::embed`). `![[Note]]` alone on a line, from the first column and with an empty line or the end of the note on each side, is drawn as a card: the note's title as a link to it, then its text without its front matter and title. `![[Note#Heading]]` is the section under the heading, and shown text after `|` stands for the title. Anywhere else, or when there is no such note or heading, it is the link it was before.
    - The file holds the link and nothing more. What is shown comes from the index, so nothing is read from the disk to draw it, a note that has not been downloaded stays a link, and the card is made again when the index is and what it shows is no longer the same.
    - It is one block. The text the read view is given has a quotation in the link's place that begins with the marker of the card, and the whole of it stands for the link, so a click in it in the inline style shows the link's markdown and nothing in it can be changed by mistake. A task in it is ticked in its own note.
    - Its links and pictures are written as the note that shows it needs them. A note shown inside another shows none itself, only links to them, so two that name each other do not go round. At most 24 KB of a note is shown, then a link to the rest, and at most 40 notes in one.
    - An exported page, a PDF and what is printed have the text written out in a frame. In the terminal it is a quotation. The MCP server gives a note as it is written, so a private folder is not shown through another note.
  - **When a note is renamed or moved,** or a folder is, every wiki link that pointed at it is rewritten in the same step so that it still does. Only the target is replaced: a heading and the shown text stay, and a link written with folders keeps them. A link whose target still finds the same note is left alone, and so is one that pointed at nothing. Each other note is written with one atomic rename and only if it still holds what was read, so front matter, line endings, a byte order mark and a missing final line break stay as found. The open note is rewritten in the editor, not on disk, so unsaved typing is kept and no conflict copy is made. A note that cannot be written is named in a callout and left whole, and the rest carry on. Links written as ordinary markdown (`[text](Note.md)`) were left alone in milestone 5 and are fixed since milestone 6 (the next point but one). Nothing is rewritten for a rename made outside the app.
- **Images.** Pasting or dropping an image saves it into `assets/` and inserts a standard `![](../assets/…png)` link, so other markdown tools show it too. Moving a note to another folder fixes its image links. An image can also be added by URL: the user asked for this on 19 December 2026 ("Don't forget we also need to support adding images (via pasting and also drag and drop + URL)"). Adding by URL downloads the image once, when it is added, saves it in `assets/` like a pasted one and inserts the same kind of link to that file (decision 26, the user's choice on 19 December 2026). The download is the only time the app goes to the network for an image, it happens because the user asked for that image, and it runs off the main thread; a download that fails leaves the note as it was and says so in a callout. All three ways belong to milestone 6. The read view shows only images that are files inside the notes folder. An image whose address is on the web, for instance in a note written by another tool, is not fetched and shows its alternative text; that is as built in milestone 3 and follows from the choice as it was put, which was that nothing is fetched when a note is read. It was not asked as a question of its own. As built in milestone 6:
  - **Where an image goes.** Every image the app adds is a file in `assets/` at the top of the notes folder, filed in a folder for the year and month it was added, and the note links to it with an ordinary image whose address is relative to the note: `![](../assets/2026/12/2026-12-19-143212.png)` from a note one folder down. Filing by month was the user's request on 20 December 2026 ("add a proper path in the assets folder so we don't end up with a single folder full of files"); it keeps any one folder to a month's images, and a note that is renamed or moved leaves its images where they are. Images added before then stay where they are, and their links keep working. Spaces and other characters an address cannot hold are written as `%20` and the like, so other markdown tools read it too.
  - **Its name.** A pasted image has no name, so it is named for the moment it was pasted, `2026-12-19-143212.png`, and its description is left empty. A dropped file and a fetched one keep their own name, made safe for a file, and the name without its extension is the description. A file in `assets/` is never replaced: a name that is taken in that month's folder gets a number (`chart 2.png`), unless the file of that name already holds exactly the same bytes, in which case it is used as it is and nothing is written. A dropped file that is already inside the notes folder is linked where it is and not copied.
  - **What counts as an image** is decided by the file's first bytes, not by its name: PNG, JPEG, GIF, WebP, SVG, BMP, TIFF and ICO. Since 22 December 2026 anything else can be added too, as a file (section 3.21). A file whose name says it is one of these kinds and whose contents say otherwise is refused and named in a callout.
  - **In a capture.** The user asked on 20 December 2026: "Allow pasting of images / assets into the quick add please". An image pasted into the capture panel, the menu bar's quick entry box or the quick add box for a todo, or image files copied in Finder and pasted there, are saved into `assets/` in the same way and linked where the caret is; anything else on the clipboard is pasted as text. Which note the text will go into is not known until it is saved, so the link is written from the top of the notes folder, `![](assets/2026/12/2026-12-20-101500.png)`, and when the text is saved each such link is written as the note it goes into needs it: `../assets/…` for today's note, its Todo section or a note in `Inbox/`. Only image links into `assets/` written that way are changed; the rest of the text is saved as it was typed. The image is saved when it is pasted, so one pasted into a capture that is then thrown away stays in `assets/`, as one pasted into a note and deleted again does. Files copied with an image that are not images are left out and named in the footer, where a failed save is, and so is an image that could not be saved. Checked with a driver build on sample notes under `target/`, in Paper Light and Paper Dark, through the driver's stand-in for the clipboard; a paste from the real clipboard and from Finder has not been tried.
  - **Pasting.** In the edit view, `⌘V` with an image on the clipboard saves it and writes the link in place of the selection. Image files copied in Finder are added the same way. Anything else on the clipboard is pasted as text, as before; when the clipboard holds both text and an image, macOS and GPUI hand over the text, so the text is what is pasted.
  - **Dropping.** Image files dragged from Finder on to the sheet are added at the caret, each on a line of its own with a blank line between. While they are over the sheet it shows the drop ring (the design document, section 8). Since 22 December 2026 they go where they are dropped, after the block under the pointer, and any kind of file can be dropped (section 3.21). One that cannot be added is named in a callout and the rest are still added.
  - **By address.** Edit → Add Image from Address… (also in the palette) opens a small bar at the top right of the sheet, where the find bar goes. `↩` fetches the image once, saves it and writes the link at the caret; `esc` closes the bar. Only `http` and `https` addresses are fetched, the answer must be an image of one of the kinds above, and nothing over 25 MB is taken. A fetch that fails leaves the note alone, says why in a callout and keeps the bar open with the address in it.
  - **Only in the edit view.** There is no caret in the read view, so a drop or the address command there says "Images are added in the edit view" and adds nothing.
  - **The download** is made by the system's own loader, `NSURLSession`, through `objc2-foundation` (Zlib, Apache-2.0 or MIT), which the app already used for the Trash; no HTTP crate was added (section 5.1). The session keeps no cookies, no cache and no credentials. It runs off the main thread.
  - **Saving is atomic,** like a note's, and runs off the main thread. Nothing but the image goes into the notes folder.
- **Ordinary links and images when something moves.** Built in milestone 6. An address in `[text](path)` or `![alt](path)` is relative to the note it is in, so it breaks both when its target moves and when the note itself changes folder, which is how every image in `assets/` is linked. When a note or a folder is renamed or moved in the app, those addresses are rewritten in the same pass as the wiki links and by the same rules: in every note that pointed at what moved, and in the moved note itself. Only the path is replaced; a heading after `#`, a title in quotes, angle brackets round the address and an omitted `.md` stay as written, and a space in the new path is written as `%20` unless the address is in angle brackets. A renamed folder takes the images in it along. Web addresses, links by reference (`[text][ref]`), addresses inside code, and paths that leave the notes folder are not touched. Nothing is rewritten for a move made outside the app.
- **Diagrams.** A fenced code block marked `mermaid` is drawn as a diagram in the read view, in the note's theme colours, in place of the code. In the source style of the editor it stays as source; in the inline style it is drawn unless the caret is in it. Since milestone 9 a diagram shows Save while the pointer is over it, which writes it as an SVG file, and so does an image alone in its paragraph, which saves a copy of its file; drawn code has Copy and Edit in a title bar. A diagram that does not parse shows its source with the error beneath it. Clicking a diagram opens it larger. Rendering happens on this Mac with no browser and no network access (section 5.6).
- **Export.** HTML as a single self-contained file with the app's styling. PDF with the same appearance. Diagrams are included in both as drawings, not as code. As built in milestone 6:
  - **The commands.** File → Export as Web Page… and Export as PDF…, both also in the palette. Neither has a key. Each exports the open note as it stands in the editor, saved or not, and asks where with the macOS save panel, which starts in Downloads the first time and after that in the folder last exported to in that run. The file is named after the note's file. A name typed without its extension is given it, and in that case an existing file of that name is not replaced, because the panel never asked about it.
  - **The web page** is one file that needs nothing else and asks for nothing: its style sheet is inside it, images from the notes folder are inside it as data, diagrams are inline SVG, and there is no script. A content security policy in the page forbids everything but its own styles and those images. It uses the read view's type scale and the 640-point measure in the export theme's colours (the design document, section 11), with code coloured by the same highlighter and the same four syntax colours as the read view.
  - **Redesigned** on 22 December 2026; section 11 of the design document has the look. Above the note are the day its file was changed and the minutes it takes to read, a long note has a list of its sections, tags are chips, and the pages of a PDF are numbered, which `core::paper` draws with CoreText.
  - **What is left out or changed.** Front matter is not shown. A link to another note, and a wiki link, become plain text, because the page stands alone and the note it pointed at is not with it; links to the web and links to a heading of the same note still work. Raw HTML was shown as text apart from simple marking tags, until 26 December 2026, when a README with a centred heading exported as its tags: now the tags that lay out or mark text, `<a>` and `<img>` among them, are written out again with only alignment, sizes and safe addresses, the others are still shown as typed, and a dark page takes a `<picture>`’s dark image. An image on the web is never fetched: it becomes a link showing its description. An image that cannot be read, or is over 20 MB, shows its description. A diagram that does not parse shows its source and the error, as in the read view.
  - **The PDF** is that same page, printed to a file by the system's web view (section 5.1), on the paper size macOS has as its default, with 48-point margins. The page is printed at 78% so that the 640-point measure fits A4 between those margins; on US Letter the lines are a little longer. Text can be selected, links to the web and footnote links work, and every page is the theme's sheet colour from edge to edge. A heading or a short lead-in line is kept on the same page as the code, table, diagram or image it introduces, and a code block, a table, an image, a diagram, a quote and a list item are not split across pages unless they are taller than one.
  - **Afterwards** a notification says where the file is, with a Show in Finder button; where notifications cannot be shown, in a development build, the system's alert says it, with the same button. A callout said it until 20 December 2026 (decision 34). If anything was left out the text also says what: "1 image could not be read and shows its description; 1 image on the web was not fetched and is a link; 1 diagram could not be drawn and shows its source."
  - **Off the main thread.** Writing the page, reading the images and drawing the diagrams run in the background. The web view has to be driven from the main thread, which it does not hold: the app asks it every tenth of a second whether it has finished. One PDF is made at a time.
  - **Nothing is written to the notes folder.** A PDF is printed into `~/Library/Caches/Russ.MD/exports/` and moved to where it was asked for when it is finished; the working files are removed.

- **Folding headings** (decision 67, built 25 December 2026; `core::folds`). In Inline and Read a heading can be folded, so that what is under it, up to the next heading of its level or above, is not drawn. An arrow before the heading does it, and so do `⌥⌘[` and `⌥⌘]`, View → Headings and the palette, which also fold and open every heading.
  - What is folded is the app's own state, in `folds.json` beside `pins.json`, by notes folder and then by note. It does not sync, and nothing is written to the note. It follows a note that is moved or renamed in the app. A folded heading is known by its level, its words and which it is of those that say the same, so it stays folded as the text round it changes, and one that is reworded opens.
  - The caret is never where nothing is drawn. Folding a heading over it takes it to the heading. Whatever goes to a place under a folded heading opens it: a key, Find, a link to a heading, a search result, Undo or note info. `↑` and `↓` step over what is folded.
  - The note's title is not folded, and nor is a heading with nothing under it or one in a quotation or a list. The Source style shows the file and folds nothing. An exported page and what is printed are the whole note.
  - The blank lines before the next heading stay, so the spacing does. In Read a footnote's text and a link's address stay too, since the rest of the note uses them.

### 3.8 Search

- `⌘K` opens a palette: type to jump to a note by title (fuzzy), or run a command.
- `⌘⇧F` searches the text of every note and shows matching lines with the hit highlighted.
- `⌘F` finds within the current note, and `⌥⌘F` replaces in it.

As built in milestone 5:

- **The palette** opens over the window. With nothing typed it lists the six notes edited most recently, then the commands. What is typed is matched against note titles and command names: the typed characters must appear in order, not necessarily together (`prki` finds "Project kickoff"), and a match scores more at the start of the name, at the start of a word and in an unbroken run. Up to eight notes are shown, and whichever of the two groups has the better first match comes first. `↑` and `↓` move, `↩` opens the note or runs the command, `Esc` clears what is typed and then closes, and a click outside closes. A command is the same named action its menu item and key send, and its key is shown beside it. The commands listed are New Note, New Folder, Go to Today, Previous Day, Next Day, Previous Week, Next Week, Show All Notes, Show Inbox, Search All Notes, Find in Note, Switch Between Edit and Read, Quick Capture, Move Note to Trash, Settings…, Close Window and Quit Russ.MD.
- **Search** takes over the note list's column: `⌘⇧F` puts a search field in the place of the name at its top and turns the list into the results. A note is found when it holds every word typed, in its text or its title, in any order and whatever the case; words in double quotes stay together. Notes whose title matched come first, and after that the newest edit. Each note shows its title, its folder and up to three matching lines with the match in weight 600, and says how many more lines there are; the list stops at 200 notes. `↓` and `↑` move through the lines and show each one on the sheet, scrolled to and marked, with the keyboard still in the field; `↩` or a click opens it and puts the keyboard in the note. `Esc`, or the cross in the field, ends the search and brings the note list back. With no search on, the search button beside the name opens the palette.
- **Other forms and slips** (decision 65, built 25 December 2026; `core::words`). A word matches another form of itself: the regular English endings, `s`, `es`, `ies`, `ed` and `ing`, are taken off both and what is left is compared, a whole word at a time. In each group, those whose title matched and the rest, notes with the words as typed come first. When nothing is found, each word that is in no note is taken for a slip, and the nearest word in the notes is looked for in its place: one slip is forgiven in four to seven letters and two in more, where a slip is a letter left out, added, changed or swapped with the next, and the first letter must be right. The results say "Nothing for “budgte”. Showing “budget”". A word in double quotes is looked for as it is and never put right. The app, `russmd search`, the terminal app and `search_notes` all have it; the assistants' index is made without the private folders, so a slip cannot find a word that is only in one. A set of 24 searches that found nothing before is kept as a test, and each now has its note first. Over 5,000 notes the slowest takes 26 ms.
- **When a note was changed** (decision 67, built 25 December 2026). `changed:` and `today`, `yesterday`, `week`, `month`, `year`, a day as `2026-12-25` or a month as `2026-12` keeps to the notes last changed then. A week is the last seven days with today. It goes by the file's own time, as the list's order does. Anything else after `changed:` is a word like any other, and so is all of it in double quotes. It is in the index, so `russmd search` and the MCP server's `search_notes` have it too.
- **Kept searches** (decision 67). A bookmark in the search field keeps what is typed, under a name asked for in a sheet. They are a section of the sidebar, Searches, between Folders and Tags, which is there only when there are some, and are in the palette. One is its words: two cannot have the same, and keeping one again renames it. They are in the settings and not with the notes folder's own state, since they are words and hold nothing from the notes. Choosing one searches afresh; typing something else leaves it. In the terminal version `s` goes through them.
- **Find in note** is a small bar at the top right of the sheet. Every match in the note is marked as it is typed, whatever its case, in the edit view and in the read view, and the bar says which one is current ("2 of 5"). `↩` or `⌘G` goes to the next and `⇧↩` or `⇧⌘G` to the one before, going round at the ends; `Esc` closes the bar. In the read view the matches are found in the note's source and marked where that text is drawn; a match inside a wiki link marks the whole link.
- **Find and replace** (decision 60, built 25 December 2026) is the find bar with a second line: a field, Replace and All. What is typed goes in as it is; there is no pattern language and no matching of case. Replacing types into the editor, so it is saved, undone and kept in the history like anything else typed, and Replace All is one step of undo. It works in both editor styles. From the read view it goes to the editor first, and it is not offered for a saved page or where nothing can be typed.
- **Tags** (decision 31, section 3.13): `#tag` in the search matches the notes with that tag, and the palette lists the tags whose names match what is typed.
- **The index** behind all three is the text of every note, held in memory and nowhere else: nothing is written to the notes folder or to a cache. It is built off the main thread after each read of the notes folder, reading only the notes that changed, so the app is on today's note before it is ready and a search typed in that moment says "Reading the notes…". The same index tells which notes may link to a renamed note, and is what the MCP server's search will be built from (section 5.7).

### 3.9 Keyboard

| Shortcut | Action |
|----------|--------|
| `⌘N` | New note in the current folder, or in `Inbox` when no folder is selected |
| `⌘⇧N` | New folder at the top of the notes folder. New Folder on a folder's context menu makes one inside it |
| `⌘⌫` | Move the open note, or the selected ones, to the Trash, when the editor does not have the keyboard |
| `⌘Z` / `⇧⌘Z` | In the sidebar and the note list, undo and redo the last move, rename, duplicate or move to the Trash |
| `⇧↑` / `⇧↓`, `⌘A`, `esc` | In the note list: select one more note, every note, or one again |
| `⌘T` | Today's note |
| `↩` | Start the note, on a day that has none |
| `⌘W` | Close the window. The app keeps running |
| `⌘E` | Toggle edit / read |
| `⌘K` | Jump to note or command |
| `⌘⇧F` | Search all notes |
| `⌘F` | Find in note |
| `⌥⌘F` | Find and replace in note |
| `⌥⌘[` / `⌥⌘]` | Fold the heading the caret is under, or open the one it is on |
| `⌘G` / `⇧⌘G` | Next / previous match |
| `⌥↩` | Follow the wiki link at the caret. A `⌘` click follows the one clicked |
| `⌘L` | Toggle task on current line |
| `⌘B` / `⌘I` | Bold / italic |
| `⌘⌥←` / `⌘⌥→` | Previous / next day |
| `⌘⌥1` / `⌘⌥2` / `⌘⌥3` | Give the keyboard to the sidebar / the note list / the note |
| `⇥` / `⇧⇥`, arrows, `↩`, letters | In the sidebar and the note list: the next or previous column, move through the rows, open the row, go to the row whose name begins with what is typed |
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

The menu bar holds every one of these, and follows what macOS expects of an app (checked item by item in milestone 8). The app's own menu has About Russ.MD, Settings…, Services, Hide Russ.MD, Hide Others, Show All and Quit Russ.MD. File, Edit, Format, View and Go hold the app's commands; macOS supplies the Full Screen item at the end of View. The app keeps its ⌃⌘F shortcut and palette command. The Window menu has Minimise and Zoom, and macOS lists the open windows under them; while the main window is closed the menu has an item that opens it again. An item that needs something typed before it does anything ends in an ellipsis, an item that shows or hides something is named for what it would do next, and an item whose command nothing in the window in front would answer is dimmed. About opens an About window of the app's own: the notebook and the word mark from the website, the version, a link to the website, russ.md, and the copyright line, in the theme. `⌘W` or `Esc` closes it. It replaced the panel macOS gives every app on 20 December 2026, at the user's request, because that panel can show only the app's icon and its name as plain text (the design document, section 14.2). The Help menu, added on 25 December 2026 (decision 60), has the guide, Keyboard Shortcuts, Troubleshooting and Release Notes, each a page in the browser. Until then there was none, because the app had no help to show.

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

**What an assistant can do.** The server offers sixteen tools. The names and arguments below are final, as built in milestone 7; `list_tags` was added with tags on 20 December 2026, and `add_todo` and `save_link` on 25 December 2026 (decision 60). An argument in brackets may be left out.

| Tool | Level | Arguments | What it does |
|------|-------|-----------|--------------|
| `search_notes` | Read | `query`, [`folder`], [`since`], [`until`], [`limit`], [`cursor`] | Search over titles and text. Every word must be in a note for it to match, and a phrase in double quotes is kept together. A word written as a tag, `#work`, matches only the notes with that tag or one nested under it. Notes whose title matches come first, then the most recently changed. Returns paths, titles and up to three matching lines a note, a page at a time. Can be limited to a folder and to a range of dates. |
| `read_note` | Read | `path`, [`from_line`], [`to_line`], [`heading`] | The text of a note, a range of its lines or the section under one heading, with the note's version, which `replace_text` asks for. A long note comes 60,000 characters at a time, with the line to go on from. |
| `list_notes` | Read | [`folder`], [`recursive`], [`sort`], [`limit`], [`cursor`] | Notes in a folder, or all of them, with titles and dates. The most recently changed come first unless sorted by title. |
| `list_folders` | Read | [`limit`], [`cursor`] | Every folder, with how many notes each holds and the description the user has given it, if any (section 3.22). |
| `list_tags` | Read | [`limit`], [`cursor`] | Every tag the notes have (section 3.13), with how many notes have each; a nested tag counts for the tag above it too. |
| `get_daily_note` | Read | [`date`], [`until`] | A day's note by date, today's when none is given, or the notes for a range of days. |
| `get_backlinks` | Read | `path`, [`limit`], [`cursor`] | Notes that link to a given note, with the line each link is on, and the notes it links to. |
| `list_tasks` | Read | [`path`], [`folder`], [`status`], [`limit`], [`cursor`] | Open or done checkbox items, or both, in one note, one folder or everywhere, each with the day it is `due` if it has one. Those of templates are given only when their folder or one of them is asked for. |
| `append_to_daily` | Add | `text` | Adds a timestamped entry to today's note, making the note if there is none, in the form of a quick capture entry with the assistant's name after the time ("Entries are signed", below). |
| `add_todo` | Add | `text`, [`due`] | Adds one todo to the Todo section of today's note, making the note if there is none. The day is a date or a word (section 3.14), and a word that is no day is refused. |
| `save_link` | Add | `address`, [`title`], [`note`], [`tags`], [`collection`] | Saves a web page to Links (section 3.31). A page saved already is named and left as it is. The server does not ask the page for anything, so the card has only what the assistant gave until the user presses Fetch Again. |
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

**Search quality.** The first version uses the same ranked keyword search as the app, which is fast, needs nothing downloaded and is predictable. Search by meaning (finding a note about "holiday plans" from a question about "the trip in June") needs an embedding model on the Mac. It is planned as a later addition, chosen once there is real use to judge it against. The choices are written up in [search-by-meaning.md](search-by-meaning.md) (decision 63).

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
- Tried again by the user on 20 December 2026 with the signed 0.0.2 installed from Homebrew: LanguageTool's menu listed Russ.MD with "Beta support" and checking on, and no underline appeared in the source editor. The cause was found the same day, and it is not the bundle. LanguageTool asks the app for its focused element and was given the window, so it saw no text; and had it reached the editor, it would have been given no position for any word, so it could not have drawn an underline. Section 5.8 has the detail. A prototype that closes those gaps, built outside the repository, made LanguageTool's underlines appear under the right words in the source editor, including on the second row of a wrapped line. The fix was brought into the repository the same day (section 5.8) and checked again with a driver build: the same underlines, and replacing a word through the same Accessibility calls a tool uses changed just that word in the saved note. Accepting a suggestion in LanguageTool itself is for the user to try. The inline style and the capture panel need more work (section 5.8).
- Tried by the user on 20 December 2026 with the signed 0.0.3 installed from Homebrew, the first release with the fix: "Upgraded, LanguageTool works now". Whether accepting a suggestion was tried was not said. The inline style and the capture panel are still not reached.

### 3.12 Settings

Settings is a window of its own, opened with `⌘,` or from the app menu (Russ.MD → Settings…) and closed with `⌘W`. The Settings button at the top of the sidebar opens it too (decisions 30 and 55). Asking for it again brings the open one forward. Every change is applied at once to every open window and written at once to the settings file; nothing needs a restart and there is no Apply button (decision 24).

Eleven panes are built. A pane is added when the thing it controls exists, so the window never shows an empty one.

**General**

- Built in milestone 8, first in the list, for what the app does when it starts and where the daily notes are.
- "When Russ.MD opens" holds two switches. "Reopen the last note" is off by default (section 3.2).
- "Open at login" is the other. macOS keeps the list of what opens at login, and the user can change it in System Settings → General → Login Items without the app hearing of it, so there is no key for this in the settings file: the switch shows what macOS says, asked when the window opens, each time it comes forward and after every change. Turning it on registers the app with `SMAppService.mainApp`, the ServiceManagement interface Apple gives for this since macOS 13 (GPUI Kit needs macOS 15, so every Mac that runs the app has it); turning it off takes the registration away. Where macOS has the app registered but waits for the user to allow it, the row says so and offers a button that opens Login Items. Where macOS refuses, the row gives its reason. Only the installed app registers itself: a release build running from an app bundle. A development build, or a program run from a build folder, never asks macOS for anything here, and its switch is unavailable and says why. The framework expects the app to be code signed.
- "Daily notes" holds the folder's name, a text field. Its caption names today's note as the setting has it, and says that a new name renames and moves nothing. A name that cannot be used is refused with the reason (section 3.2).
- "History", added with decision 45, holds the switch "Keep earlier versions of notes", how long they are kept, the space they take and **Clear History…** (section 3.25).
- "Updates", added with decision 34, holds the switch "Check for updates automatically", on by default, then the app's version, where an update stands (in the warning colour when something failed), and buttons for what can be done now: Install Update or Copy Command, Restart, Try Again, Release Notes and Check Now (section 3.15). A copy that cannot be updated has the switch unavailable and says why.

**Appearance**

- The theme picker shows every theme the app has as a small drawing in that theme's own colours. It is built from the app's list of themes, so a theme added to the list appears in the picker with nothing else to do. Since milestone 8 the list is Pro Light and Pro Dark, the thirteen bundled themes of section 4.1 (nine dark, four light), and any theme file in the themes folder.
- "Follow the system" is a switch, on by default. On, there are two choices, a theme for when macOS is light and one for when it is dark, each offering the themes of that kind. Off, there is one choice from all of them. With the whole set the two choices are one above the other; they were side by side while there was one theme of each kind.
- "Your own themes", added in milestone 8, is the themes folder: a button that opens it, and under it any file in it that could not be used, with the reason (section 4.1).
- The accent is a row of swatches (section 4.1): the accent the theme in use brings, then the seven that can take its place in every theme.
- An Exports group, added in milestone 6, holds one switch: "Export in the current theme", off by default. Off, a web page or a PDF is exported in Pro Light whatever theme the app is in; on, in the theme in use, with its accent. It is in Appearance because it is a choice of theme, and export has no pane of its own.
- A Window group holds what the window is made of. It has one setting so far, Glass: a slider from 50% to 100% in steps of 5, with its value beside it and a Reset button that puts it back to 70%. Dragging it changes the main window as it moves. 100% is a solid window. With macOS Reduce Transparency on, the window is solid whatever the slider says, and the slider says so and cannot be moved. Further appearance settings are expected and are added to this group as rows (decision 25).

**Editor**

- The switch above the note remembers the editing choice in `editor_style`, `source` or `inline`. The Editor pane no longer repeats it.
- Built in milestone 2 with one group, Spelling, and one setting in it: "Check spelling while typing", a switch, on by default. Off, the underlines go and the context menu loses its guesses, Learn Spelling and Ignore Spelling.
- **Text** sets the font, size and saved width for Inline and Read. Full width preserves the saved measure. **Source** sets the monospaced face, size, appearance, line numbers and cursor position independently. It uses the available pane width. See [the Source gutter](mockups/pro.html#source/light/detail).

**Shortcuts**

- Built in milestone 4 with one group, "Anywhere on this Mac", and a row for each system-wide shortcut: "Quick capture" and "Show today's note". Milestone 11 added a third, "Add a todo", `⌃⌥A` by default, with the line "Opens a box that adds a todo to today’s note".
- Each row shows the shortcut in key glyphs on a button. A click on it starts recording: the next key press with `⌃` or `⌥` in it, or a function key, becomes the shortcut. `⌫` turns the shortcut off, and `esc`, or the window losing the keyboard, leaves it as it was. While one is being recorded both shortcuts are released, so that pressing the present one is heard by Settings and not acted on.
- A key press that cannot be used says why in the row and goes on recording: one without `⌃` or `⌥`, or the other row's shortcut.
- Reset puts a shortcut back to its default and is unavailable when it is already there.
- A shortcut macOS refused is marked in its row: "In use by another app, or by another copy of Russ.MD".
- Launch at login was listed beside these in section 3.3. It was built in milestone 8 and is in General, with the other things the app does when it starts.
- A second group, "Menu bar", holds the setting that follows from decision 27: "Show Russ.MD in the menu bar", a switch, on by default. Off, the icon goes at once; the shortcuts and the capture panel are unaffected. It is here because no pane is given to capture and this one already holds the ways in to it. Built in milestone 4, with the line "A click opens a quick entry box. A right click shows a menu" under its name. The box's own "Open in Russ.MD after saving" was kept in the same file and changed only in the box until 21 December 2026, when it moved to the Quick add pane.
- A pane of its own, "Quick add", between Shortcuts and Notes folder, was added on 21 December 2026 at the user's request (decision 27). Its one group, "When the quick entry box opens", has two rows: "Save to", a three-segment switch reading Today’s note, Todo and Inbox, Today's note by default; and "Open in Russ.MD after saving", a switch, off by default. Both say how the menu bar's quick entry box starts; a choice made in the box holds for that entry only.

**Notes folder**

- The folder's full path, which can be selected and copied, and how many notes and folders are in it. The count comes from the same reading of the folder as the sidebar, so it follows changes made outside the app.
- Reveal in Finder, and Change…, which offers the same choice as first run: the locations found on this Mac, then "Choose…" for any folder (section 3.4). The main window switches to the new folder at once.
- Changing the folder never moves or copies notes, and the pane says so. The notes in the old folder stay where they are.
- Where the app keeps its own files: the settings in Application Support and the cache in Caches, each with its path and Reveal in Finder, and a line saying that nothing of the app's is stored in the notes folder. A folder that has not been created yet says so, and has nothing to reveal.

**Terminal**

- Built on 24 December 2026 (decision 53), for everything the app has to say about the command of section 3.30.
- "The russmd command" says whether a terminal finds the command and has a button, Install… or Remove…, with four lines of what to type.
- "Theme" holds the switch "Use the app's theme", off by default, and while it is off the theme picker of Appearance with every theme in one set. The keys are `terminal_follows_app` and `terminal_theme`.

**AI access**

Built in milestone 7, last in the list. It holds everything section 3.10 gives the user, in six groups, top to bottom. Nothing in it needs the app to be restarted, and nothing needs an assistant to be connected again: the server reads the settings before every call.

- Assistants: the switch "Let AI assistants use your notes", off by default, and under it the statement that anything an assistant reads is sent to that assistant's provider and that Russ.MD itself sends it nowhere else. Turning it on makes the instructions note if it is not there.
- What an assistant can do: the three levels, one chosen, each with a line saying what it adds. Read and add is the default. Under them: no level lets an assistant delete a note, and what a note said before an assistant changed it is kept and can be put back (section 3.25). With earlier versions turned off, the line says that they are not being kept and where to turn them on. Until 22 December 2026 it recommended a sync service with version history, or git (section 7).
- Private folders: every folder in the notes folder with a switch. A folder inside a private one is shown as private with it and is changed there. A private folder that is no longer in the notes folder stays listed, so that it can be let go. The assistant's own folder is not listed: it is where assistants write.
- The assistant's folder: its name, `AI` by default, and the instructions note with a button that opens it in the main window, or makes it when it is not there. A new name changes where an assistant puts a note from then on. It renames nothing and makes nothing: the folder already there keeps its name and its notes, and the pane says that the instructions note is not there yet under the new name. A name that would leave the notes folder or hide the folder is refused with the reason, and so is one with `#`, `|`, `[` or `]` in it (section 3.5); a name saved before those were refused is still read as it is.
- Connect: a row each for Claude Desktop and Claude Code, saying whether it is connected, and a row for any other assistant with the configuration to copy. Connect, Disconnect and Repair each show the change first, under the row, with two buttons below it: one that repeats what will be done, Connect or Disconnect, and Cancel. Nothing is written and nothing is run until that second button is pressed, and while a change is waiting the rows' own buttons are unavailable. For Claude Desktop what is shown is the entry that will be merged into its configuration file, with the file's path, and that a copy of the file as it is now is kept. For Claude Code it is the command that will be run. A client that is not on this Mac says so and has nothing to press. An entry that starts another copy of the server, as one left by an app that has since been moved would, is said to do so and offered Repair. After a change the row says what the user has to do for it to take effect: quit Claude Desktop and open it again; Claude Code has it from its next session.
- Changes made by assistants: the latest 30, newest first, each with the time, the assistant's name, what it did and the note, which opens in the main window when clicked. A change an assistant makes while the pane is open appears within a few seconds.

Connect writes the full path of the `russmd-mcp` that sits beside the app. The app does not need to be running for an assistant to use the notes.

**Panes still to come.** None.

Every setting that had been waiting for a pane now has one. The update check, the last of them, went to General with decision 34: exporting in the current theme went to Appearance in milestone 6, and the name of the `AI/` folder to AI access in milestone 7.

**The settings file** is `settings.json` in `~/Library/Application Support/Russ.MD/`: one flat JSON object, written atomically, read and written only through `core`. Keys a version does not know are ignored and missing keys take their defaults, so the file survives upgrades in both directions, and the MCP server can read the notes folder from it without any of the app's code (section 5.7).

```json
{
  "notes_folder": "/Users/someone/Documents/Russ.MD",
  "follow_system": true,
  "theme": "pro-light",
  "light_theme": "pro-light",
  "dark_theme": "pro-dark",
  "accent_choice": null,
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
  "editor_font": "system",
  "editor_text_size": 16,
  "editor_line_width": 640,
  "daily_folder": "Daily",
  "reopen_last_note": false,
  "editor_style": "source"
}
```

A shortcut is written as its modifiers and its key joined with `+`; an empty string means it is turned off, and one that cannot be read falls back to the default. A setting that names a theme the app does not have, because a newer version wrote it or because the theme's file has been taken out of the themes folder, falls back to the first theme of the right kind and is left as it is in the file. `glass_opacity` is a whole number of percent; a value outside 50 to 100, which only a hand-edited file can hold, is treated as the nearest end of the range.

**The window's layout** is kept apart from the settings, in `window.json` in the same folder: where the main window was and how big, the widths of the sidebar and the note list, which of the two are on show, which of them leaving focus mode brings back, and whether note info is shown and on which tab. It is apart because it changes with every drag of a divider and the MCP server has no use for it. It is written a moment after the last change and when the app quits. The window opens where it was only if enough of that place is on a display that is there now; otherwise it opens in the middle of the screen at the reference size, as on a first launch. A file that cannot be read is reported on standard error and the defaults are used. A full-screen or zoomed window is not remembered as such: the place it would go back to is.

**The pinned notes** are `pins.json` beside it: for each notes folder the app has been pointed at, the pinned notes as paths inside that folder, so that choosing another notes folder and coming back loses nothing. It is written a moment after a change and when the app quits, and read once at launch; a file that cannot be read is reported on standard error and nothing is pinned. `folders.json`, the icons and descriptions of folders (section 3.22), is kept the same way.

**The Trash** is the folder `Trash` beside them (section 3.5, decision 32): a folder for each item, named by when it was deleted, holding `entry.json`, the record of where it came from, and under `files/` the note or folder and its images at the paths they had. It is read off the main thread when the app starts and after every change to it, and an item whose record cannot be read is left alone and reported on standard error.

**The last note** is `last-note.json` beside them: the notes folder and the path of the note inside it that was last on the sheet, for "Reopen the last note" (section 3.2). It is written, off the main thread, each time another note is opened, and read once at launch when the setting is on. A file that cannot be read is reported on standard error and the app opens on today's note.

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
- Tags in a note's YAML front matter count too: `tags: [a, b]`, a list of `- a` lines under `tags:`, or names after `tags:` separated by commas or spaces, with quotes and a leading `#` taken off. The key may also be `tag`. Front matter is written only when the user renames or removes a tag (below), so a tag is added in the app by writing `#tag` in the text. A tag written in a note's front matter is drawn as a chip, in a row of its own (below).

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

**Renaming and removing a tag.** Decisions 44 and 46, built on 22 December 2026. It came after note history (section 3.25), so that a version of every note it changes is kept first. The change to a note's text is `core::retag`, and the sheet is section 7.23 of the design document.

- **Where.** **Rename Tag…** and **Remove Tag…** in the menu of a tag's row in the sidebar, and in the palette while a tag's notes are listed. Both are named actions.
- **Seen before it is done.** A sheet takes the new name and says how many notes would change, with the lines that would, before and after. A name that `core::tags` would not read as a tag is refused with the reason. If the new name is a tag already, the sheet says that the two become one.
- **Tags under it go with it.** Renaming `work` to `job` makes `#work/clients` into `#job/clients`. Removing `work` removes `#work/clients` too, and the sheet says so. Two spellings that differ only in case are one tag, so both are changed.
- **In the text** only what `core::tags` finds is changed, so a `#` in code or in a link is left alone. Removing takes out the `#`, the name and one space beside it. What comes out is read again before it is used: it must have exactly the tags that were meant, and the same headings, lists, quotations and other blocks as before. A note that would not, such as one with the line `#work - and so on`, which would become a list, is left alone and named in the sheet.
- **In front matter** it is changed too (decision 46). The rule is that front matter is read and never written, and this command is the one exception to it: without it a tag would be left half renamed, still in the sidebar under its old name. Only the tag's own characters under `tags` or `tag` are changed, in whichever of the three forms it is written, and every other byte is left as it is: order, spacing, comments, quotes and line endings. A tag that would then be there twice is written once. A name that YAML would take for something else, such as `true` or `1e3`, is put in quotes. If a note's front matter cannot be changed that exactly, the whole note is left alone and named. A list of lines loses the line, `tags: [work]` becomes `tags: []`, and the key stays.
- **How it is done.** Off the main thread, as one job in the queue that moves and renames use (`workspace/filing`). Each note is one atomic write, only if it still holds what the sheet read, and an open note is changed through its editor, with what has been typed in it since. A file is not renamed for it, even if the tag is in the title, and a wiki link to a heading with the tag in it is not rewritten. The selected tag, the tags open in the sidebar and the order chosen for a list go to the new name once no note has the old one.
- **What could not be done** is said in one callout with the notes named: those that changed meanwhile, and those that could not be written. A note a sync client has not downloaded is not fetched, and the sheet says how many were not looked at.
- **Going back.** `⌘Z` in the sidebar takes the whole rename back, as it does a move. A note edited since is left as it is and named; its version from before is in its history.
- **Assistants** have no tool for it.

**Tags from a menu** (decision 66, built 25 December 2026; `core::retag`, `workspace/tagging/adding.rs`).

- **Where.** **Tags** in the menu of a note or of several selected ones, with the twelve tags most used and any the notes have. One that every note has is ticked. Choosing one that is not puts it in the notes without it, and choosing a ticked one takes it off them all. **Add Tag…**, there, in the File menu and in the palette, opens a sheet where a name is typed, with the tags that match under it.
- **Where it is written.** In the note's text: at the end of its last line that has tags and nothing else, or in a line of its own at the end. The note is read again before it is used, as for a rename, and one where the tag would not be a tag, such as one that ends in a code block with no end, is left alone and named in a callout.
- **Taking one off** takes that tag and not those nested under it, from the text and the front matter. The line it was alone on at the end goes too, so adding a tag and taking it off leaves the file as it was.
- **How it is done.** As a rename is: one job in the filing queue, an open note through its editor, a version kept first, and `⌘Z` in the sidebar or the list takes it back. A note that has not been downloaded is left and named.
- **Left out:** links, which have a field for tags of their own.

**Offered while typing** (decision 60, built 25 December 2026). After `#` and a letter the tags in use are offered in the editor's own list, those that begin with what is typed first and then the most used, each with how many notes and links have it. It is the list that offers notes after `[[`, in both editor styles. Nothing is offered in code, in a heading's marks or for a number.

### 3.14 Todos

Decision 33. A todo is a task written in a note, `- [ ] Call the plumber`, as markdown already has it. Nothing about todos is stored anywhere but in the notes.

**The Todo section.** A new daily note is made with a `## Todo` heading under its date, and an empty line under that. A heading counts as the Todo section if its text is Todo, To do, To-do or Todos, in any case and at any level, so a section the user wrote themselves is used. The section runs to the next heading at its level or above.

**Adding a todo.** There are three ways, and each adds to today's note, made first if it is not there:

- The field at the top of the Todo page, "Add a todo for today". `↩` adds it and empties the field.
- A system-wide shortcut, `⌃⌥A` by default, changeable or turned off in Settings → Shortcuts like the other two. It opens a box with one line in it, "Add a todo for today", placed as the capture panel is. `↩` adds the todo and closes the box; `esc` closes it and keeps the text until the app quits.
- Todo, the third choice in the menu bar's quick entry box. Each line of the text becomes a todo.

Typed text has a `- ` or `- [ ]` that was written out of habit taken off, and each non-empty line becomes `- [ ] ` and the line. Where it goes:

- Into the Todo section, first in its list, with that list's bullet, so the latest todo is at the top; several typed at once keep the order they were typed in. The user asked for this the same day, once the first build had put them last: "put new todos at the top of the list". Text in the section above the list stays above it. A section with no list gets the first item under its heading, after any text in it.
- With no Todo section, one is made: `## Todo` and the item, under the note's level-one title if that is its first line, or else at the top of the body, after any front matter. So an older daily note gets the section only when a todo is added to it.

The write follows the capture's rule of one writer per file (section 3.3): if today's note is the open note, the todo is typed into the editor at that place, can be undone, and is saved by the note's own save, with the caret moved along if it was below; otherwise the file is read, changed and written on a background thread, only if it is still what was read. Front matter, a byte order mark and the file's line endings are kept.

**The Todo page.** A Todo row sits in the sidebar under Inbox, with a checklist icon and the count of open todos. A click on it, Go → Todo or "Show Todo" in the palette puts the Todo page on the sheet, and the note list lists the notes that have a todo.

- The page has the title Todo, a "Show completed" checkbox at the right, a line such as "33 to do, in 7 notes", the field, and then one group for each note: today's note first, then the other daily notes newest first, then every other note in the order the note list has them. A group is headed with the note's title and, beside it, "Today" or the folder it is in; a click on the title opens the note.
- Every task in the note is listed, wherever it is written, not only those under a Todo section, each with its checkbox and its text with the marks taken off. A done one is struck through in the muted colour.
- The Todo title, summary, Show completed and entry field stay at the top while the groups scroll below. Ticking a task updates the count and starts saving immediately. A completed row stays on screen through its animation, even when it was the last open task in the group. Unticking in Todo, Inline or Read reverses the stroke and keeps the reopened task visible. Reduce Motion uses a fade.
- "Show completed" is off by default and is a setting. Off, done todos are hidden, and so is a note with none left open. With nothing to list the page says "No todos yet. Add one above, or write - [ ] in any note", or "Everything is done" when only done ones are hidden.
- Ticking a box writes `[x]` or `[ ]` back into its note at once, through the editor if that note is open, or else on a background thread that checks the line is still the same text. If the line has changed, a callout says "The todo could not be changed" and the folder is read again.
- The tasks are read with each note's text for the index (section 3.8), off the main thread, and held in memory with it.

**Due dates** (decision 58, built 25 December 2026). A todo can say what day it is due, at the end of its line or anywhere in it:

```markdown
- [ ] Call the plumber due:2026-12-28
```

- **The form** is the one todo.txt uses. The one the Tasks plugin for Obsidian writes, `📅 2026-12-28`, is read as well and stays as it is when its day is changed. Nothing is stored anywhere else, and no priority or start is read.
- **Words.** Where a todo is added, in the Todo page's field, the box, the menu bar, `russmd todo` or an assistant's tool, `due:today`, `due:tomorrow`, `due:next-week` (its Monday) and the names of the days, whole or in three letters, become the date as it is saved. A day's name is the next one after today. In a note the days are offered after `due:` and the date is written; a word left there is left alone, because the app does not change what somebody typed.
- **The Todo page** puts Overdue, Due today and Upcoming first, by day and then in the page's order, each todo with its note's name under it. A todo shown there is not shown again under its note. A done one goes back to its note. Upcoming has every later day, not a week.
- **Changing it.** A click on the day, or on a calendar that comes up beside a todo that has none, opens a native menu: today and the seven days after it, and No Due Date. It writes that one line, by the path that ticking uses, and undoes the same way.

**The calendar** (decision 64, built 25 December 2026; `core::todo::by_day`, `workspace/todos/month.rs`). A switch in the Todo page's header, beside Show completed, has the page as a list or as a calendar, and the choice is a setting. The palette has both.

- It is a month or a week (decision 67, the same day), as a second switch says, Monday first, on the whole width of the sheet, with the field above it. Each day has the todos due on it: those with a time first, in order. What does not fit is "3 more", which opens a menu of the day's todos.
- One that repeats is also on the days it will come round, faint and with the repeat mark. Those cannot be moved: they are worked out from the todo as it is now, as ticking it would.
- An overdue one is on the day it was due. Those with no day are in a row under the days, seven at most with the number of the rest, and are dragged from there to a day. One dropped on the row loses its day. The count goes to the list.
- A click on a todo opens its note, and a right click has Mark as Done and the menu of days and repeats. Dragging one to another day changes its day, by the path the menu uses.
- A click on a day puts its date in the field, with the caret before it. The todo goes in today's note, as any added there does.
- Week lists all seven days, with Today and the arrows moving by weeks. Month repeats scheduled days from the current month below the grid. Both agendas let task names wrap and link to the source notes.
- **Left out:** a single day as a view, and hours.

**Times and repeats** (decision 61, built 25 December 2026; `core::due`, `core::repeat`).

```markdown
- [ ] Water the plants due:2026-12-25 at:08:00 every:friday
```

- **A time** is `at:` and a time with a colon, and counts only beside a day. `at:3pm` is saved as `at:15:00` where a todo is added, and one given a time and no day is given today. On one day, those with a time come first, in its order.
- **How often** is `every:` and `day`, `weekday`, `week`, `month`, `year`, the name of a day, or a number and one of those, `2-weeks`. They are offered after `every:` in a note. One given no day where it is added is given its first.
- **Ticking one** writes the next above it, with the same text and sub-items left where they are, in the same save and the same step of undo. Its day is the first after the one it had that has not passed; months are counted from the day it had, so one on the 31st that was missed for two months is still on the 31st. One whose next is in February is written on the 28th, and goes on from there. Unticking takes the next away if it is still as it was written. `repeat::follow` does both from the note's text before and after, and every way of ticking goes through it: the Todo page, Inline, Read, `⌘L`, `russmd done`, the terminal app and `set_task`. A box ticked by typing the `x` writes nothing: the app does not change what somebody types.
- The marks are not checked for spelling.

**Reminders** (decision 61; `core::remind` says what and when, `app::reminders` says it).

- **The day's** is given once a day at the time in Settings, 09:00 by default, if anything is due that day or overdue. **One with a time** has its own then, or 5 to 60 minutes before, as Settings says (decision 64). It is said once, and says how long is left.
- **Putting one off** (decision 64). A todo's has Mark as Done, Remind Me in 10 Minutes and Remind Me in an Hour, and the day's has the last. One put off is said again even past midnight, unless its todo has been done or changed.
- They are the app's own notifications (section 3.15). A click shows the Todo page. One is withdrawn when its todo is ticked.
- **Only while the app is running.** It runs with its window closed. The main window's todos are used while it is open; while it is closed the folder is read every five minutes, off the main thread. What was missed while it was quit is said when it opens, on the same day; an earlier day's is overdue and in the day's. Nothing is handed to macOS to be said later, because a todo can change in another app before then.
- What has been said that day, and what is put off and until when, is in `reminders.json` with the app's data, never in the notes folder.
- Left out: how long ahead for one todo and not another.

```mermaid
flowchart TD
    notes["Notes folder"] --> window["Main window's index"]
    notes --> own["Read every five minutes<br/>while the window is closed"]
    window --> todos["Todos with a day"]
    own --> todos
    todos --> look["Look at the clock<br/>every ten seconds"]
    look --> due{"Due and not yet said?"}
    due -->|"yes"| post["Notification"]
    post --> done["Mark as Done ticks it in its note"]
    post --> later["Put off for 10 minutes or an hour"]
    later --> look
    done --> notes
```

**For assistants.** The MCP server already had `list_tasks` and `set_task` (section 3.10). A daily note it makes has the Todo section too, since the app and the server make it from the same code. `add_todo` was added on 25 December 2026.

### 3.15 Updates

Decision 34. Releases are a signed and notarised disk image on a GitHub Release with its SHA-256 beside it, and the cask installs the same image (decision 29), so an update is looked for at <https://api.github.com/repos/russmckendrick/russ-md/releases/latest>, through the system's loader, as an image added by its address is fetched (decision 26). The release's disk image is the one named `Russ.MD-<version>-arm64.dmg`, and its checksum the file named the same with `.sha256` after it; a tag that is not three whole numbers, a draft or a pre-release is not offered.

**When it looks.** A few seconds after the app opens and once a day after that, while "Check for updates automatically" is on (it is by default), and whenever Check for Updates is chosen, from the app menu or the palette. Only an installed copy looks: a release build running from an app bundle. A development build, and a copy macOS is running from a temporary place, say why instead.

**Two kinds of install.** A copy the cask put in place is told apart by Homebrew's own record of the cask, `Caskroom/russ-md` under `/opt/homebrew` or `/usr/local`, and by being in an Applications folder. It is Homebrew's to update: the app says the release is out and offers Copy Command, which puts `brew upgrade --cask russ-md` on the clipboard. Any other copy updates itself.

**Updating itself.** Install Update downloads the image into `~/Library/Caches/Russ.MD/Updates/`, with its progress shown, and checks it against the published checksum; an image that does not match is not kept. The image is mounted read-only and its `Russ.MD.app` must be the release's version, have a valid signature (`codesign --verify --deep --strict`), be signed by the team that signed the installed app, and be one that Gatekeeper would open (`spctl --assess`). Only then is it copied beside the installed app with `ditto` and swapped in by two renames, the old one moved aside and deleted once the new one is in place; if anything fails the installed app is left as it was. The image is deleted afterwards. Restart quits the app the way Quit does, saving what is open, and opens the new copy. A copy in a folder the account cannot write to says so and points to the release page. The way it is put in place follows `gpui-updater-core`; no code is taken from it.

**What is shown.** Nothing about an update is shown above the note (decision 34, as changed on 20 December 2026; the design document, section 7.15).

- **A release the app found by itself** is said in a macOS notification, "Russ.MD 0.0.5 is available", with Install Update, or Copy Command for a copy Homebrew installed. One found by Check for Updates is said in the system's alert, with that button, Release Notes and Later.
- **A row at the foot of the sidebar**, above Trash, is there from the moment a release is found until it is installed: "Update available" with the version, which a click answers with the same alert; "Downloading" with how much; "Installing"; "Restart to update", which a click restarts; and "Update failed", which a click answers with why. So a notification that was missed, or that the user has turned off, loses nothing.
- **An update that is installed** is said in a notification with Restart, as well as in the row.
- **An install that failed** is said in an alert, with Try Again and Open Release Page.
- **"Russ.MD is up to date"** and a look that failed are said in an alert, and only when Check for Updates was chosen. A look the app made by itself that failed is not said.
- macOS shows an app's notifications only when it runs from its bundle and the user has allowed them; it asks the first time one is posted. A development build is not in a bundle: there the row is all there is for a release found by itself, and what a notification would say about an export is said in an alert.
- The same notifications carry reminders of todos (section 3.14).
- Settings → General has an Updates group with the switch, the version and where things stand, and the buttons (section 3.12).

### 3.16 Tables

Asked for by the user on 20 December 2026: "TABLES - They are a pain in the arse to enter and edit - how would make it less painfull". Given a proposal in two stages, the user asked for it to be planned and not built, and on 21 December 2026 said to build it: "OK, lets build this go go go". Milestone 13, the first stage, was built that day, and milestone 14, the second, the same day when the user said: "Build milestone 14". The section has no decision in section 2.

A table stays a GitHub table in the note, as section 3.7 has it: a header row, the row of dashes with any `:` for alignment, then the rows, with `|` between cells. Nothing about a table is stored anywhere else.

**What is hard now.** In the source style a table is its pipes and dashes, and nothing helps with them. The row of dashes has to be typed, moving from cell to cell is by hand, adding a column means editing every row, and a table copied from a spreadsheet arrives as text separated by tabs. Only the read view, the inline style's drawn blocks and the export draw it as a grid.

**Stage 1: help in the text (milestone 13).** It works in the source style and in the inline style, where the table being edited shows its markdown (section 5.2).

- **Moving between cells.** While the caret is in a table, `⇥` goes to the next cell, selecting its text, and `⇧⇥` to the one before. `⇥` in the last cell adds a row. `↩` starts a row below with the caret in its first cell; `↩` on the last row, when it is empty, takes the row away and leaves the table, with a blank line after it and the caret on the line after that, so that what is typed there is not a row. `↩` on an empty row in the middle adds a row, as on any other; the proposal had any empty row leave the table, which would have sent the caret past the rows below it. `⇧↩` breaks the line as it does elsewhere. Outside a table, and while notes are offered after `[[`, these keys do what they did before. This is how Emacs's Org mode and Obsidian's Advanced Tables plugin work; no code is taken from either.
- **Insert Table**, in the Format menu and the palette, puts a header row of two cells, the row of dashes and two empty rows on a line of their own, with the caret in the first cell.
- **A Table submenu in the Format menu**, also in the palette and on a right click in a table: Insert Row Above, Insert Row Below, Insert Column Left, Insert Column Right, Delete Row, Delete Column, Move Row Up, Move Row Down, Move Column Left, Move Column Right, and Align Column Left, Centre and Right, which write the `:` marks. The header row and the row of dashes cannot be deleted or moved below the body. These have no keys at first; any that are given one later must be clear of section 3.9.
- **Pasting a table.** Text on the clipboard whose lines are separated by tabs, with the same number of cells on each, is what Numbers, Excel and Google Sheets put there. Pasted outside a table and outside code it becomes a table, its first line the header, with the caret after its last cell; two lines are needed, so that a line of text with a tab in it is pasted as text. Pasted inside a table, one line is enough, and its cells fill the table from the caret, with rows and columns added as needed. A line break in a cell, which a table cannot hold, becomes a space. A `|` in a pasted cell is written `\|`. A paste that is not like that is pasted as text, as now.
- **Convert to Table** turns selected lines of comma or tab separated text into a table, reading quotes as CSV does. A short line is given empty cells.
- **Where it works.** A table at the left edge, or indented in a list. A table in a block quote is left alone, since its lines start with `>`, and so is a table-like run of lines in a fenced code block, which `pulldown-cmark` does not read as a table.
- **Spacing.** A command writes a row it adds or changes with one space either side of each cell's text, and leaves the spacing of the other rows as it found it. The source style uses the note's proportional font, which a decoration cannot change (decision 21), so padding cells with spaces would not line the columns up in the app; it would only line them up in another editor or on GitHub, and would rewrite every row of the table on every key. So padding is a command of its own, Tidy Table, which pads each column to its widest cell, by characters, and writes the row of dashes to match. Whether the app should tidy a table by itself, and when, is for the user to say once stage 1 has been used.

**How it is built.** The text logic is a `core` module of its own, `table`, with unit tests: finding the table and the cell at the caret, the edits above as changes to the source with where the caret goes after each, the paste and the conversion, and Tidy Table. It reads a table as `pulldown-cmark` does, so a `|` in inline code or escaped as `\|` is not a cell's edge, and a line that is not part of the table is never touched. Line endings are kept as found (section 3.7), and front matter is never changed. Every command is a named action, so the menu, the palette and the keys share one path, and each edit is one step of undo.

**Stage 2: a grid in the inline style (milestone 14).** In the inline style a table stays drawn as a grid while it is being edited, as Bear does, with a caret in a cell, the pipes hidden, and the Table commands and the keys of stage 1 working on the grid. It builds on stage 1's `table` module and on the inline style's own caret and selection (section 5.2). `editor_host` gives the geometry of each cell: a paragraph in a table's cell that is given a leaf key reports where it was laid out, as any other does, which a test in the Kit shows.

As built:

- **What a cell shows.** Each cell shows its own markdown, as the block being edited does elsewhere in the inline style: `**bold**` with its marks dimmed, a link as its brackets and address, and an escaped bar as `\|`. Only the bars, the spaces round a cell's text and the row of dashes are hidden. The alignment the row of dashes gives a column is kept. A table in a block quote, which stage 1 leaves alone, shows its markdown as before.
- **Where the caret can be.** `table::cells_at` gives, for each cell, the stretch of the note its text is and all of the note between its bars. The caret is kept in a cell's text: a key that moves it on to a bar, into the spaces round a cell or on to the row of dashes, as `→` at the end of a cell does, moves it on to the start of the next cell, and a move the other way to the end of the cell before (`table::snap`). A space typed at the end of a cell is not moved past: the cell is drawn with it until it is moved away from.
- **Moving.** `↑` and `↓` go to the cell above or below, keeping to the column, and leave the table from its first or last row. A click on a cell puts the caret where it was clicked, in a table being edited or not: the cells of a drawn table are found from its markdown and given keys of their own, so a click does not land at the start or the end of the table. `⌘←` and `⌘→` go to the start and the end of the cell.
- **Typing.** What is typed goes into the cell's markdown. `⌫` at the start of a cell and `⌦` at its end do nothing, so that two cells are not run together by taking the bar between them, and a `|` typed in a cell is written `\|`, so that it stays in its cell. `⇥`, `⇧⇥` and `↩` do what they do in stage 1, and so do the Table commands, from the menu, the palette or a right click.
- **Not stopped.** A selection that runs over more than one cell can still be typed over or deleted, which takes the bars in it, as it does in the source style; undo puts them back.

### 3.17 The rest of macOS

Built on 22 December 2026 (decision 35).

- **Share.** The system's Share menu (`NSSharingServicePicker`), given the notes as files: from a button above the note, File → Share… and a note's menu. What has been typed is saved first.
- **Print.** `⌘P` prints the page an export would make, in Pro Light with a white ground, with the system's print panel as a sheet on the window. It goes the way a PDF export goes (`pdf`), without the limit on how long it may take, since the user is answering the panel.
- **Dragging out.** A note, the selected notes or a folder dragged out of the window is a file drag. GPUI allows only a copy, so nothing leaves the notes folder this way.
- **Files from Finder.** The bundle declares markdown files with the rank `Alternate`: it is offered in Open With and does not become the default by being installed. A file in the notes folder is shown. Any other opens in a window of its own and is saved where it is (section 3.35). Until 26 December 2026 an alert offered to add a copy to `Inbox/` instead. A markdown file dropped on the window is treated the same way.
- **`russmd://` addresses**: `today`, `todo`, `open?note=`, `search?text=`, `capture?text=` and `add-todo?text=`. A web page can open one, so none of them writes: `capture` and `add-todo` fill a box that the user saves or not, after whatever was left unsent there. A note is looked for among the notes there are, by path and then as a wiki link's target is, so an address cannot name another file. What it brings is cut at 64 KiB and loses its control characters. `core::address` reads them. An address opened while the app starts waits for the notes folder to be read.
- **The Dock menu**: New Note, Today’s Note, Quick Capture and Add a Todo…, which work with no window open.
- **A note in its own window**: a double click in the list, Open in New Window in its menu, or File → Open Note in New Window. The window is a workspace with the sheet alone (`note_window`, `workspace/alone`). Its rules:
  - A note is edited in one window at a time. While it has a window, the main window's sheet says so and offers to show it. Opening it again, or following a link to it, brings its window forward. When the window closes, the main window takes the note back if its sheet was about it.
  - Finding and filing belong to the main window. Links to other notes, tags, folders, search, the palette and new notes go to it, and it is opened if it was closed.
  - Moves, renames, copies and deletions all go through the main window's one queue, so `⌘Z` there takes them back. Before a job, what is typed in every note's window is saved. A window whose note is moved or renamed follows it, and one whose note is deleted closes.
  - A window saves its note when another comes to the front, so that two windows do not both hold unsaved text. If a file is changed under unsaved text all the same, a conflict copy is kept, as in section 3.6.
  - A capture or a todo for a note in its own window is written to its file, and the window shows it.
  - These windows are not opened again at the next launch, and their places are not remembered.
- **Spotlight** needs nothing of the app. macOS indexes the text of a `.md` file with its own importer, which `mdimport -t` on a sample note showed, so an index of our own would only repeat it.
- **Shortcuts** has no actions of the app's own. They need App Intents, which are written in Swift and need `appintentsmetadataprocessor`, a part of full Xcode that this Mac does not have. The Open URLs action with a `russmd://` address does the same work.

### 3.18 Callouts in notes

Built on 22 December 2026. `core::callout` holds the five kinds, their colours and icons, and what Format → Insert Callout does to the source.

- The views draw them with GPUI Kit's block surfaces, registered in `reader::extensions`, so Read, Inline and the Trash share one card. The Kit's limits are the app's: the marker is alone on its line, and a callout inside a list or a quotation stays a quotation. One with nothing in it draws nothing.
- An export has the same card, from the parser's own support for the markers.
- A marker is not a note's title and is not in its snippet, and its spelling is not checked.

### 3.19 Emoji

Built on 22 December 2026. The names are those of GitHub, from the `emojis` crate (MIT or Apache-2.0, with Unicode's data licence), a table compiled into the app.

- The note is never changed: `core::reading` gives the view the emoji in place of the shortcode, with the map back to the source, and an export does the same.
- A shortcode in code, in a bare address, after a backslash or touching a word is text. So is a name GitHub does not have, and a time such as 10:30:45.
- Eight are offered after `:` and two letters, ranked as the palette ranks (section 3.8). `[[`, `> [!` and `:` share one list, which each editor style draws as it did for links.

### 3.20 Importing from Bear

Built on 22 December 2026 (decision 38). `core::bear` reads and writes; `import_window` is the window.

```mermaid
flowchart LR
    source["Backup, export or folder"] --> read["Read every note's text"]
    read --> preview["Show what was found"]
    preview -->|"Import"| place["Give each note its place"]
    place --> files["Save the files it uses"]
    files --> write["Write the note"]
```

- **What is read.** A `.bear2bk` backup, which is a zip with a `.textbundle` folder for each note; `.textbundle` and `.textpack` exports; plain markdown beside its files; and folders or zips of any of these. The iPhone and iPad export holds Bear's database in place of the notes. It is recognised, and the window says to export from a Mac.
- **What is written.** The notes go in `Bear`, or `Bear 2` when there is one, by first tag if that is asked for. A file a note uses goes in `assets/` under the month the note was made. A note keeps its creation and modification dates. Every file is made with `fs::create_atomic`, which replaces nothing.
- **Links.** Every note is given its place first, so a link can be written to one that is still to come, and `links::Names` picks a target that reaches it whatever other notes are called.
- **What is converted** is the table at the top of `core::bear::convert`. Code and front matter are not touched, and everything else is kept byte for byte.
- **Limits.** A file of more than 1 GB is refused, and zips are followed three deep. No name from a zip is used as a path.
- **Attachments.** Bear marks a file shown in a note with `<!-- {"embed":"true"} -->` after it. The mark goes and the file is written as `![name](…)`, which shows it (section 3.21). In an export as markdown a note's files are in a folder of the same name beside it. What is in that folder and is linked from the note is an attachment, whatever its kind: a markdown file there does not become a note, and a zip is not opened.
- **Names.** A note whose heading is empty, which Bear names by a time such as `2023-07-02T160934Z`, is called "Note from Sunday 2 July 2023". A tag that is a colour, such as `#FF4E6B`, names no folder.
- **What to look for** came from Bear's help pages, the [TextBundle specification](http://textbundle.org/spec/) and the Bear importer in [Obsidian's Importer](https://github.com/obsidianmd/obsidian-importer) (MIT); the code is our own. It was tried on backups made up for the purpose, and on 22 December 2026 on an export as markdown of 68 notes that Bear had saved, which is where the two points above came from: all 68 arrived, with every file the export held. The user has since imported a backup that Bear saved. It has not been tried on a TextBundle export that Bear saved, and how a backup marks a locked note is an assumption.

### 3.21 Files in notes

Added on 22 December 2026 (decision 39).

- **What is written.** A file is shown as an image is, with `![name](../assets/2026/12/lease.pdf)`, so the note stays plain markdown and other programs that show files this way understand it. An ordinary link to a file, `[lease](…)`, stays a link.
- **What is shown** is decided by the ending of the name, in `core::attachment`. The kinds of image in section 3.7 are drawn as before, SVG among them. A HEIC or AVIF photo is drawn by macOS. A PDF is a card with its first page, a video a card with a still from it (below), and anything else a card with its name, kind and size. In the middle of a sentence or in a list a file is a small chip with its name.
- **Videos.** Added on 23 December 2026 (decision 49). An MP4, MOV, M4V or 3GP file has a still above its name, and its length beside its size. AVFoundation makes the still, off the main thread, from a tenth of the way in and at most three seconds, because many videos begin with black. It is kept in memory and never written to the disk. MKV, WebM, AVI, MPEG and WMV, which macOS does not read, have the card alone. Nothing plays in the note.
- **A video is never a way to the web.** What reads a video would also follow a movie that says its pictures are somewhere else, or a list of addresses named `.mp4`. So a file has to begin as a movie does (`attachment::is_movie`), and references out of the file are forbidden. Neither gets a still.
- **Opening.** The button on the card of a PDF or a video opens it in the app macOS has for it. Any other file is shown in Finder and not opened, because what opening it would do is not the note's to say. A link to a file does the same.
- **Adding.** Files dropped on a note, or copied in Finder and pasted, are copied to `assets/` under the month, with the rules for names in section 3.7. The original is left where it is. A folder is refused, and so is a file of more than 500 MB.
- **Where a drop is caught.** A clear layer in front of the sheet takes it, because the inline and read views keep the mouse from what is behind them. GPUI also takes nothing to be under the pointer after a key press until the mouse moves, and does not count a drag from Finder, so the layer passes the drag on as a move (`Workspace::dragged_over`). `DropDriverFiles` in a driver build sends the window the events macOS sends for a drag, so it tests both.
- **Markdown in `assets/`** in a folder for a month is a file attached to a note, and is not listed as a note itself. Markdown anywhere else in `assets/` is still a note, as it was.
- **In the inline style** an image or a file with a line to itself stays drawn and is selected whole (decision 40, `workspace/inline/pictures.rs`). What is selected is its markdown in the editor state, so the clipboard, deleting and undo are the editor's. The view widens any selection that ends inside one, and puts what is typed on a line of its own. An image straight after a line of text is in the same paragraph in markdown; the parser patch `0008-image-lines.patch` gives it a block of its own in both views, and the file is not changed.
- **Exports** have the same cards, with the page of a PDF as a picture. The file itself does not go with the page, so a card there has no button.

**Videos were checked** with a driver build in Paper Light and Paper Dark, in the inline and read views: a wide one, a tall one, one with sound and no picture, an MKV, a playlist named `.mp4`, a missing file and one in a line of text. A test makes a still from a video marked as filmed on its side. The page of a web export was looked at. A real opening of a video in another app was not tried: the driver says what it would open.

### 3.22 Icons, descriptions and templates for folders

Added on 22 December 2026 (decision 41).

- **The icons** are the whole of Lucide 1.43.0, 1,818 of them, under the ISC licence with some from Feather under MIT. The drawings are in `gpui-kit-assets`, which was already in the build and in the third-party notices. `crates/core/icons/lucide.tsv` has their names and Lucide's search words, from the same version. The app asks for them under `folder-icons/`, because some of its own icons have the same names.
- **Giving one.** **Customise Folder…** on a folder's menu, or in the palette when a folder is on show, opens a panel with the icons, a search field and a description of up to 300 characters.
- **The colour** is one of the seven accents (design document, section 5.4), as the theme in use shows them, or none, which is the neutral colour the other icons have. It is there for the plain folder too.
- **Where they show.** The icon is on the folder's row in the sidebar. The description is over the note list while the folder is on show, and is the row's tooltip.
- **Where they are kept.** `folders.json`, beside `pins.json`, by notes folder and then by path. They do not sync with the notes.
- **A template** (decision 66, built 25 December 2026). The panel has "New notes begin from", with an empty note and the templates there are (section 3.32). A note made in the folder with `⌘N`, the button or New Note on its menu begins from it. It is for that folder and not the folders in it, and not for the templates' own folder, for collections, for daily notes or for what is captured. It follows its template when that is moved or renamed in the app. If the template has gone the note is an empty one.
- **What they follow.** A move or a rename in the app, of the folder or of one it is in, and the Trash: what a deleted folder had comes back with it, by Put Back or by undo, and goes when it is deleted for good. A folder renamed or moved outside the app is a new folder to it, with the plain icon. A folder that went to the Finder's Trash loses them too.
- **An icon this version does not have,** from a file a later one wrote, is drawn as the plain folder and its name is kept. A colour it does not have is taken as none.
- **Assistants** are given the description by `list_folders`, for the folders they may see. The icon and its colour are not given.

### 3.23 Note info

Added on 22 December 2026 (decision 42). How it looks and moves is in the design document, section 7.21.

- **Showing it.** `⇧⌘I`, the button in the note's header, **View → Show Note Info** or the palette. The same hides it, as does `esc` while the overlay has the keyboard. Whether it is shown, and its tab, are in `window.json`. A note's own window starts without it, and what is done there is not remembered. It is not there on Todo or with no note open.
- **The key** was to be `⌥⌘I`. GPUI Kit binds that to its inspector, which took it before the app could, so it is `⇧⌘I`.
- **Contents and stats** come from one pass over the text in `core` (`overview.rs`), made off the main thread 140 ms after the last change. The words are counted as an export counts them.
- **The map** is painted for the rows in sight only, so its cost does not grow with the note.
- **Going to a place** works in Source, Inline and Read. It moves the view and not the caret.
- **Links** are the notes at the other end of the note's links, both ways, drawn as the Explore page draws them (section 3.24) with their titles only. Until later on 22 December 2026 the tab was a list of the notes that link here, which was empty for a note with links only out of it. The user took that for a fault: "It should replace the links section which is clearly not working".
- **History** is the file's own dates and the entries for the note in `activity.jsonl`, followed back through moves an assistant made. A note renamed in the app or in Finder does not bring those entries with it. Since later the same day the tab also has the earlier versions of the note, which do follow a rename in the app, and a click on one shows what changed (section 3.25). Where an assistant's change has the version from before it, the two are one row.

### 3.24 Explore

Added on 22 December 2026 (decision 43). How it looks and moves is in the design document, section 7.22.

- **Showing it.** The sidebar selects the open note. **Go → Explore** and **Explore Notes** resume the previous view. The note menu, palette and Links tab of note info can start from a specific note.
- **The map** fits connected notes to the available area. The inspector lists unlinked notes separately. Each distinct source and destination pair counts once.
- **The places** are cached per notes folder under the app’s cache directory. The cache holds opaque identifiers, neighbourhood fingerprints and coordinates. Each launch resolves current links from the index. Within a session, text edits reuse unchanged notes’ links. A change to the set of paths makes the app resolve all targets again. Only new notes and notes with changed connections take part in the layout as moving points. The other notes stay fixed in layout space. Fitting the whole map to the window can still change their screen coordinates.
- **Selection** highlights direct links in place. The inspector shows the note, incoming and outgoing links with their context, and a button to open it. Double-clicking a marker opens the note.
- **Zooming** works with or without a selection using a pinch, the wheel of a mouse, `⌘` with two fingers, `=` and `-`, or the buttons at its foot. It keeps what is under the pointer where it is. Two fingers, or either button of a mouse, move it. `0` shows the whole map. `⌘+`, `⌘−` and `⌘0` do the same here, and not the text size.
- **A folder** at the foot fades the notes that are not in it. `esc` clears a selection first, then restores all folders and the whole map.
- **Thousands of notes.** The map is made off the main thread. Draw up to 1,000 background paths, 64 highlighted links and 60 ordinary titles, with fewer labels in dense views. Virtual lists keep every link available in the inspector.
- **Scale checks.** The driver opened synthetic libraries with 5,000 linked notes and 20,000 links, and with 4,999 backlinks to one note. The sample daily note was separate. At 1200 × 760 with motion on, selecting the first inspector row took 23 ms and 18 ms respectively, and zooming took 20 ms and 19 ms. These are single command round trips with the optimised driver, with debug assertions enabled for the app, GPUI Kit and its macros. They exclude the initial scan and layout. With progressive layout and a fresh process, the first screenshot showing the dense map arrived after 179 ms with an empty cache and 119 ms with saved positions. For the hub those figures were 163 ms and 165 ms. These samples include screenshot capture and polling, starting after indexing. Both cached maps matched their finished layouts pixel for pixel.

### 3.25 Earlier versions of a note

Planned and built on 22 December 2026 (decision 45). Two parts came with it: comparing the two sides of a conflict, below, and renaming a tag, in section 3.13 (decision 46).

The app keeps copies of a note as it was before it changed, so that the user can see what changed and go back. The copies are in the app's own folder on this Mac. Nothing is written into the notes folder for them, and the app never sends them anywhere. It is not a backup: it is on the same disk as the app's settings, each Mac has its own, and it covers a note's text and not the images and files the note shows.

**Why it is not git.** The user's question was whether something like git could do this, kept local, and whether there is a Rust implementation. There is: `gix` 0.91.0 (MIT or Apache-2.0). It was measured beside two other ways of keeping copies on 22 December 2026, in an optimised build on this Mac, with 500 made-up notes and 5,000 saves:

| Kept as | On disk | Files | A save | Listing one note's versions |
|---------|---------|-------|--------|-----------------------------|
| A bare git repository, through `gix` | 92 MB, or 3.6 MB after `git gc` | 22,016 | 0.82 ms | 284 ms |
| SQLite with compressed copies | 23 MB | 3 | 0.11 ms | 0.05 ms |
| Plain copies, a folder for each note | 46 MB, or about 24 MB compressed (worked out, not run) | 5,500 | 0.11 ms | 0.10 ms |

None of the three waited for the disk at each save. The listing in git walked every commit with no cache, so it could be made faster.

- Git's size depends on `git gc`. `gix`'s list of features has no equivalent, and the `git` command is not on every Mac.
- Taking old versions out of git, or one that holds something private, means writing every later commit again. A copy in a file of its own is deleted.
- A `.git` folder in the notes folder would break the rule in section 1 that nothing hidden is written there, and people report sync services damaging one.
- `git2`, the other crate, is a binding to libgit2, which is GPL with a linking exception. The project takes permissive licences only.
- SQLite did well, but would be the app's first database, and a copy in a file can be opened without the app.

What git would have given is a history that other git tools can read. Someone who wants that can still keep the notes folder in git themselves.

**When a version is kept.** The app saves 0.7 seconds after the typing stops, so a version for every save would be far too many. A version is what the file held before it is written over. A change by an assistant is never run together with the user's, in either order, or one would be shown as the other's:

```mermaid
flowchart TD
    write["A note is about to be written"] --> who{"Who is writing?"}
    who -- "An assistant, a restore, a tag renamed,<br/>or links rewritten after a rename" --> same
    who -- "The user: typing, a todo, a capture" --> recent{"Is the newest version from the user's<br/>own changes, in the last five minutes?"}
    recent -- Yes --> save["Write the note"]
    recent -- No --> same{"Is this text the same as<br/>the newest version kept?"}
    same -- Yes --> save
    same -- No --> keep["Keep what the file holds now"] --> save
```

- **When the user leaves a note** they have changed, by opening another, closing its window or quitting, its text is kept as well. The last state is then there if another program changes the file while Russ.MD is closed.
- **A change from outside** is seen after it has happened. What the note said before comes from the open note, or from the index, which holds the text of every note it has read. It is kept if it is not the same as what is on disk now. A change made while Russ.MD is closed cannot be caught this way.
- **A note a sync client has not downloaded** is never fetched for this.
- **A version that cannot be kept** does not stop a save, since losing what was just typed would be worse. The app says so once in a callout. For an assistant's change it goes as the activity list does (section 3.10): the change is made, and the assistant is told to tell the user.

**Where they are kept.** In `History` beside the settings, a folder for each notes folder, and in it one for each note:

```
~/Library/Application Support/Russ.MD/History/
└── 41d0…/                              named by a hash of the notes folder's path
    └── 9b1f…/                          named by a hash of the note's path inside it
        ├── note.json                   the notes folder and the path, in words
        ├── versions.jsonl              a line for each version: when it was changed, and who by
        ├── 1766413927104-3f9a1c20….md.gz   the note as it was: milliseconds since 1970, and the start of its SHA-256
        └── 1766414311870-c07be2d4….md.gz
```

- Each version is a whole copy, gzipped, byte for byte what the file held. It can be opened without the app: double-click it in Finder.
- The app and `russmd-mcp` can both keep versions at the same time. Each version is a new file with a name of its own, and a line in `versions.jsonl` is added with a single write, as in `activity.jsonl`. A version with no line is still listed, by its file's name. A second line for the same file takes the place of the first: a version kept as the user left a note has nobody against it until something changes the note.
- The folder's name comes from the note's path, so either program finds it without a list of notes that both would have to write.
- `core` learns who is writing from one place. A job is run inside `history::writing`, and everything in `core` that saves, moves or deletes a note tells the history from there. So a new way of changing a note, or a new tool, has its versions kept without code of its own.

**What it follows.** A move or a rename made in the app or by an assistant, of the note or a folder it is in, and undo of either, as pins do. That includes a file renamed after its title. If the new path already has a history, the two are put together by date.

- A note that goes to the app's Trash takes its history into its Trash entry. Put Back brings it back. Delete Now and Empty Trash delete it for good, with the note.
- A note on another disk goes to the macOS Trash (section 3.5). The app cannot tell when that is emptied, so its history stays until it is old enough to go.
- A note renamed or moved outside the app starts a new history. The old one stays under the old path until it is old enough to go, and a note made there again finds it.

**Seeing them.** The user asked for this on 22 December 2026, while the plan was being written: "We should have a nice interface to it too and offer a history / diff section in the info panel". So it is all reached from the History tab of note info (section 3.23), in two sizes. It is drawn in [`mockups/note-history.html`](mockups/note-history.html). Of the choices there the user took the ones recommended: changes in colour, the tab as a list, and the comparison as one text. **View → Show Earlier Versions** opens the tab, as do the note's menu and the palette:

- **The list.** The versions are on the rail the tab has now, newest first and grouped by day, among the note's dates and the assistants' changes. Each has its time, whose change came after it, and how many lines that change added and took away. Where an assistant's change has the version from before it, the two are one row. The note as it is now is at the top.
- **The diff, in the panel.** A click on a version shows the lines that differ, each with a line either side of it, and how many unchanged lines are left out between them. Within a changed line the words that changed are marked. A switch over it has This change, which is what that one change did, and Since then, which is everything from before it to the note as it is now. It opens on This change. Restore means the same in both: the note goes back to what it was before that change, and the app says how many later changes that undoes. The arrow keys go to the version before and after, and a back button to the list. At its foot are **Restore**, **Copy** and **Open Comparison**.
- **The comparison, on the sheet.** The panel is 304 by 316, which is enough to see what a small change was and not to read a long one. Open Comparison puts the whole note on the sheet with the same lines marked, read-only, under a bar like the one for an item in the Trash, with when the version is from, Restore and Copy. `esc` goes back to the note.

The panel goes down to its map when the pointer leaves it. It does not while a diff is open in it, so that the note can be scrolled beside it. What was added and taken away is told by a mark at the start of the line as well as by colour, and VoiceOver says which it is. Each of these is a named action, in the palette too. Reading a version and comparing it are off the main thread.

What is compared is lines of the file, drawn one by one as the read view would draw each: headings, list items, tasks, quotations, and links by their titles. A table, code and front matter are drawn as they are written, in the monospace, and a diagram is its code, because a line of one means nothing alone. A change that would not show, such as a link sent to another address under the same words, has its line drawn as it is written too. The lines are laid out only as they come into view, so a long note costs no more than a short one.

**Restoring** puts the version's text in the editor in place of what is there, as one edit. The note's own save writes it, and what the note said before is kept as a version first. `⌘Z` takes it back, in the Read view and with the keyboard in the panel as well as in the editor, for as long as the note is open and says just what the restore left; `⇧⌘Z` does it again. The Edit menu calls them Undo Restore and Redo Restore. The file follows its title, and links to it are rewritten, as after any edit of the title. Line endings stay as the file has them now.

A version's front matter comes back with the rest of its text. The rule that front matter is never modified is about changes the app makes by itself. This is the user putting back text the note already had, so it is allowed, and `AGENTS.md` says so.

**How long they are kept.** Everything from the last seven days, then the last version of each day until it is a year old. Older ones are deleted when the app starts and once a day while it runs, off the main thread. The app does this and the MCP server does not.

**In Settings → General,** a History group:

- "Keep earlier versions of notes", on by default. Off, no more are kept, and those there stay until they are old enough or are cleared.
- "Keep them for": one month, six months, one year (the default) or forever.
- How much space they take, and **Clear History…**, which deletes every version for the notes folder in use, and those with notes in the app's Trash, after a native alert. It is in the palette too.

A shorter time takes effect at the next clearing out, at launch or within a day, and not as it is chosen, so that a slip of the pointer deletes nothing.

**Clear This Note's History…** is in the History tab and the palette, also with an alert. It is for text that should not have been in a note, such as a password. It clears every version and not one, because the versions either side usually hold the same text.

**Assistants cannot reach it.** No tool lists, reads, restores or clears versions, at any level. The history holds the text of private folders, and what a user has taken out of a note. The server only adds to it.

**Comparing the two sides of a conflict** (decision 46). Section 3.6 keeps both sides when a note changes on disk under unsaved edits: the note as it is on disk, and the app's version beside it as a conflict copy. The same comparison shows them.

- The callout has **Compare**, beside "Show My Version". That is two buttons, where the design document allowed a callout one (its section 7.11), so that rule changed with it. The callout is out of sight while its own comparison is on the sheet. A conflict copy opened later has the command as **Compare with Original** in its menu, and the palette has **Compare Conflict Copy** for either of the two, while the note it came from is still there. A note with several copies is compared with the latest. The two are matched by the copy's name, which only the app writes in that form.
- The bar over the comparison says which mark is for which side: − for what is only in the note, + for what is only in the user's version. It has **Keep This Note** and **Use My Version**. Use My Version puts the copy's text in the note as Restore does, so what the note held is kept as a version first and `⌘Z` takes it back. The History tab then says "You used your version". After either, the copy goes to the app's Trash, from which it can be put back.
- Closing the comparison changes nothing. Taking some lines from one side and some from the other is not part of it: Copy, and the two notes, are there for that.

**What it is built from.** A `core` module, `history`: keeping, listing, reading, following a move, the Trash, clearing out by age, and the lines that differ. Nearly every change to a note already goes through `vault::save_note`, so a version is kept beside that call, on the thread that does the write. No crate is added to the lock file (section 5.1).

**In what order.**

1. The `core` module, with tests against temporary folders: the five-minute rule, the same text twice, a move on to a path with a history, the Trash and back, clearing out by age across a change of the clocks, two programs keeping versions at once, a full disk.
2. Keeping versions from every place that writes a note, in the app and in `russmd-mcp`, with a test for each.
3. Mockups of the list, the diff in the panel, the comparison on the sheet with its two bars, and the sheet for renaming a tag, for the user to choose from. Drawn on 22 December 2026 in [`mockups/note-history.html`](mockups/note-history.html), and chosen the same day.
4. The list, the diff, the comparison, Restore and Copy.
5. The settings and the two Clear commands. History is complete at this point, and can be released.
6. Comparing the two sides of a conflict.
7. Renaming and removing a tag (section 3.13). The edits are `core`'s, with tests for each form of front matter, nested tags, two tags becoming one, names YAML would misread, Windows line endings, and that no other byte changes.

All seven are built.

**Measured** on 22 December 2026, in an optimised build of `core` alone. Saving a note of 10,012 lines (558 KiB) took 4 to 5 ms, and 9 ms when a version was kept with it, off the main thread. Keeping what 5,000 notes of 3 KiB held before something else changed them all took 24 s at first, because the file that names each note's history was forced to the disk one at a time, and the search index waits for this. It is no longer forced for changes from outside, as their versions were not, and the same took 1.7 s and 3.3 MiB. If that file is lost with the power, it is written again.

**Not checked:** the menu of a tag's row as macOS draws it, since the driver cannot use the right button (section 3.24). Its two commands were run from the palette.

### 3.26 Editing a diagram

Planned and built on 22 December 2026 (decision 47), in the inline style. The source style shows a diagram as text, as it always has.

A diagram stays drawn while it is edited. A click selects it, or the part of it under the pointer, and a bar over it has what can be done. Each edit is a change to the Mermaid text in the note and to nothing else, so undo, saving, sync and earlier versions of the note work as they do for typing, and the note still opens in any other Mermaid editor.

**What can be edited in the drawing.** Six kinds:

| Kind | What can be selected | Besides words, adding and removing |
|------|----------------------|------------------------------------|
| Flowchart | Shapes, lines, subgraphs | Shape, line, direction, reversing a line |
| Sequence | People and boxes, messages, notes | Box or person, kind of arrow, reversing, order |
| State | States, transitions, groups, notes | Direction, reversing |
| Class | Classes, relations, notes | Members, kind of relation, direction, reversing |
| Entity relationship | Entities, relations | Attributes, how many at each end, line, direction, reversing |
| Mind map | Ideas | Shape, order, moving an idea under another |

- **Words.** A double click on a part, `↩` with it selected, or typing with it selected opens a field over it. `↩` keeps what is written, `⇧↩` starts another line and `esc` leaves it as it was. The members of a class and the attributes of an entity have a field of several lines, where `⌘↩` keeps them.
- **Joining.** Dragging from one box to another draws a line between them. In a mind map it moves the idea, and what is under it, to the other.
- **Keys.** `⇥` and `⇧⇥` go through the parts, the arrows go to the nearest part that way, `⌫` removes the part, and `esc` goes back to the whole diagram. With the whole diagram selected the keys do what they do for an image (section 3.21).
- **Where things go is Mermaid's.** A box cannot be dragged to a place. Mermaid has nowhere to write one, and a place kept anywhere else would be lost in every other program.

**What is not understood is not touched.** `core` reads the source line by line. If any line is one it does not know, no part of the diagram can be selected, and it is edited as source. An edit is read again and drawn before it is written to the note. One that Mermaid could not draw, or that would lose part of the diagram, is not made, and the bar says "Mermaid cannot draw that".

**The source, with the drawing under it.** **Source** in the bar shows any diagram's Mermaid text, of these kinds or any other, with the drawing beneath it as it is typed. While the text does not draw, the last drawing stays, faded, under what the parser says. `esc` goes back to the drawing.

**Starting one.** Format → Insert Diagram, and the palette, put a small diagram of any of the six kinds on lines of its own after the caret's line.

**What it is built from.** The `sketch` module in `core` has the reading, the edits and where each part is drawn. The places come from `merman`: its layout for the same source and settings as the drawing, matched to the source by name, with each line followed along the drawing's own path. `workspace/inline/diagrams.rs` in the app has the selection, the bar, the field and the lines. No crate was added.

**Checked** with tests in `core`: every edit offered for every part of a sample of each kind gives a diagram that is drawn whole and can be edited again; each part can be removed and takes nothing else with it; an edit changes only the lines it is about; and the places are where the words are drawn. The app was driven in Paper Light and Paper Dark: selecting, writing, joining, adding, removing, changing a shape, undo, the source with a mistake in it, and a note of 45 KiB.

**On the website.** The Diagrams tool at russ.md/tools/diagrams has the same editor. `crates/web` is `core`'s `sketch` and `diagram` built as WebAssembly, so a diagram is drawn and changed by the same code in both. The page has its own selection, bar, field and keys, in `site/src/tools/board.js`. It has no menu under the right button, as the bar has the same entries, and it uses Pro Light or Pro Dark with its default accent. Gantt charts, pie charts and the rest are drawn and edited as source, as before. [The website's notes](site.md#the-diagram-editor) say how it is built. `core` took three changes for it: comparing two files and encoding a path have a version that is not for Unix, and `merman`'s default features moved behind `all-diagrams`.

**Not checked:** the menus of the bar and the right button as macOS draws them. A test run prints their entries and picks from them by key. Nothing here has been heard in VoiceOver.

### 3.27 Images that play

Added on 23 December 2026 (decision 48).

- **What plays.** A GIF, an animated WebP or PNG, and an SVG whose style sheet steps from one still frame to the next, as a terminal recording does. The image has to have a line to itself. One in a line of text stays still, because GPUI Kit draws it.
- **What does not.** An SVG that glides, turns or fades stays still, and so does one animated with `<animate>` or a script. The renderer reads no animation at all, so `core::flipbook` reads the style sheet and writes the drawing out as it is at each moment. It takes only what needs no guessing: `step-end` timing, one length for the whole, played for ever or once, and keyframes that set nothing but `opacity`, `visibility`, `display`, `fill` or `stroke`.
- **The still picture** is what the drawing asks for under `prefers-reduced-motion`, or else its last frame. For the other kinds it is the first. It shows until the frames are ready, with Reduce Motion on, for a recording too long to play, and on paper: a PDF and a printed note have it in place of the drawing. An exported web page has the file as it is, and the browser plays it.
- **When it stops.** While its window is not the one in use, and when it is scrolled out of sight. It starts from the beginning when it is scrolled back.
- **What it costs.** A frame of a recording is some 6 MB as pixels, and a recording can have more than a hundred. GPUI would keep them all like that, and draw the note again at every refresh of the display. So `film.rs` in the app keeps each frame compressed, unpacks one at a time off the main thread, and has the note drawn again only when the picture changes. On this Mac, with the drawing libraries optimised, the recording the user had (10 frames, 740 by 508) was ready 1.3 seconds after the note was opened and is kept in 1 MB in place of 60. One of 140 frames took 2.6 seconds and 7 MB in place of 360. Until then the still picture shows.
- **Limits.** 1,000 frames, 400 million pixels over all of them, which is 266 frames of the recording the user had, and 128 MB once compressed. Anything over is a still.
- **Fonts inside an SVG** are still not read, as before: the renderer uses the fonts on the Mac. A recording whose prompt has symbols from a Nerd Font needs one installed to show them.
- **An animated PNG** is decoded here, because GPUI shows only its first picture. Most PNGs do not move and may be large, so a file is read only as far as the part that says whether it is animated. One with 16 bits to a colour stays still, as the decoder cannot lay its frames over each other.
- **`image`** 0.25.10 (MIT or Apache-2.0), with its PNG decoder, and `flate2` became direct dependencies of the app, both at the versions already locked.

**Checked** with tests in `core` for the style sheets `terminal-svg` writes and for what is to be left alone, and in the app for the frames of a GIF and an animated PNG. A driver build was run in Paper Light and Paper Dark, in the inline and read views, with a GIF, an animated WebP and PNG, a plain WebP and PNG, a recording that loops, one that plays once, one of 65 frames with a light and a dark palette (the light one is drawn, as before) and one of 140; with Reduce Motion, with the window not in use, with the image selected, and scrolled away and back; and a PDF was made. **Not checked:** pausing and going on again as a real window loses and gets the focus, which the driver cannot do, and printing on paper.

### 3.28 Videos on the web

Added on 23 December 2026 (decision 50).

- **In the note** a card is a picture with a link round it: `[![Me at the zoo](../assets/2026/12/Me%20at%20the%20zoo.jpg)](https://youtu.be/jNQXAC9IVRw "jawed")`. The picture's description is the video's title and the link's title is who made it. Any markdown app shows a picture that can be clicked, and the picture moves, and goes to the Trash, as the note's other images do.
- **When one is made.** When the address of one YouTube or Vimeo video, and nothing else, is pasted on an empty line at the edge of the page, outside code and front matter. Anywhere else it is pasted as the address it is. The address is in the note at once. The card takes its place when the site has answered, with an empty line above and below, as a change of its own: one undo brings the address back, and nothing makes a card of it again but another paste.
- **From quick capture** (decision 54). An address on a line of its own in the capture panel or the quick entry box, typed or pasted, stays an address there. When the entry is saved to today's note or to `Inbox`, the panel closes as before and does not wait; the site is asked then, and the card takes the address's place. In a note that is open it is put in through the editor, so one undo brings the address back; otherwise it is written to the file, as a capture is. A note in `Inbox` that was named for the address is named for the card. Nothing is asked for text that is not sent, or for a todo, whose line holds more than the address. Words handed over by a `russmd://` address are only put in the panel for the user to save or not, so an address among them is treated as any other. What stays a link in section 3.29 stays one here.
- **When none is.** With no connection, for a video the site does not speak for, such as a private one, or when the address has been changed or another note opened by then. The address stays, no picture is saved, and nothing is said: it is what was pasted. A picture that cannot be written to the disk is reported.
- **What is fetched.** Each site has a public address that answers with a video's title, its maker and its picture, with no account and no key. It is asked about the video alone: what else was in the address, such as YouTube's mark for who shared it, stays in the note and is not sent. Then the picture: for YouTube the largest there is, for Vimeo one 960 across, and only from the site's own picture server. There are at most three requests, through the loader that fetches an image by its address (section 3.7), with no cookies. The answer may be 1 MB and a picture 5 MB.
- **What is drawn.** `core::clip` knows the address of a video, so a card is drawn from what is in the note. Any other linked image is drawn by GPUI Kit, as before, unless it is the card of a page (section 3.29). A card whose picture is itself on the web, which another app may have written, has no picture. **Open**, and in the read view a click anywhere on the card, opens the address in the browser. Nothing plays in the note.
- **A line of its own.** Patch 0008 of `gpui-base`, which gives an image on a line of a paragraph a block of its own, now does so for an image with a link round it too, so that what is typed on the line under a card does not take the card apart.
- **Exports.** The card is in a web page and a PDF, and the whole of it is the link, so it has the play mark that a video file's card leaves out.
- **Left out:** a player, and a video's length, which YouTube does not give.

**Checked** with tests in `core` for which addresses are a video, what a site is asked, where a card may go and where it does go once the note has changed, and in the app for which linked images are cards. A driver build pasted real addresses from both sites, in Paper Light and Paper Dark: in the inline and source styles, between a list and a paragraph, in a sentence, and one of a video that is not there; with one undone, one opened from the read view, text typed under one, a picture missing and one on the web. A web page and a PDF were looked at. **Not checked:** a paste from the real clipboard and a real opening in the browser, which the driver stands in for, and a Mac with no connection. Cards from quick capture were checked on 25 December 2026 with tests in `core`, and with a driver build and real addresses: into today's note while it was open for editing, open in the read view, open in a window of its own and not open; into `Inbox`, where the note took the video's name; undone; and in a sentence, where the address stayed.

### 3.29 Web pages

Added on 23 December 2026 (decision 51). When and where a card is made, how it is undone, and what happens when the site does not answer are as for a video (section 3.28).

- **In the note** it is a picture with a link round it, and the link's title begins with the name of the page's server: `[![Token Use](../assets/2026/12/Token%20Use.jpg)](https://tokenuse.app "tokenuse.app · Track AI coding costs locally")`. That title is what tells a card from another linked picture, such as a badge in a README, which is drawn as it was. A page with no picture is a link with such a title and a paragraph to itself: `[Russ.MD](https://russ.md "russ.md · Markdown notes for the Mac")`. In a line of text it is an ordinary link.
- **What is read.** The page is fetched as a browser would ask for it, without cookies, up to 5 MB. `core::page` reads the `<meta>` and `<title>` tags in its head and nothing else: the Open Graph title, description and picture, or else the ones for Twitter, or else the page's own title and description. It is kept as text, with control characters and marks that turn the direction of writing taken out, and cut at 200 and 300 characters. A page in UTF-8 or Windows-1252 is read; one in another encoding stays a link.
- **The picture** is fetched from where the page says, up to 5 MB, and saved in `assets/`. An SVG is not taken. If it does not come, the card has no picture.
- **What stays a link.** An address on this Mac or on a private network. One that seems to hold a key, such as `?token=` or a signature: asking for it could use up a link that works once. One that leads to a page to sign in at, or to a file. The picture's address is held to the first of these too. A name that only turns out to lead to a private address is not caught.
- **What the site learns** is what a visit would tell it: the address, the Mac's address on the internet, and that a program of this name on macOS asked.
- **The list of notes** now shows a link round an image as its words, and a mark written with a backslash as the mark.

**Checked** with tests in `core` for the tags, encodings and addresses above, for the markdown, and for the exported card, and in the app for which links are cards. A driver build pasted real addresses, in Paper Light and Paper Dark: GitHub, russ.cloud, tokenuse.app and Wikipedia, which have pictures; russ.md and example.com, which have none; and Gmail and a PDF, which stay links. One was renamed, one undone, one opened from the read view, and text typed under two. A narrow window, a web page and a PDF were looked at. **Not checked:** a paste from the real clipboard, a real opening in the browser, and a page in an older encoding on the web.

### 3.30 The command and the terminal

Decision 52. `russmd` is a command that adds to the notes and reads them, and with nothing after it, in a terminal, opens a version of the app that runs there.

**The program** is `russmd-cli`, in `crates/cli`. It is built on `core` and never depends on GPUI or Tokio, so it starts at once. It sits beside the other two in `Contents/MacOS`, and the Homebrew cask links it as `russmd`. The app's own program already has that name inside the bundle, which is why the file has another. Someone who installed from the disk image has the app make the link, in Settings → Terminal (decision 53).

**Installing the command.** The app makes a link named `russmd` in `/usr/local/bin`, which is on every shell's path on macOS and which only an administrator can write to. So it runs a fixed script through `osascript`, and macOS shows its own box for the password; the app never sees it. The two paths go to the script as arguments and are quoted there, so nothing in the name of a folder is run. It replaces a link to a copy of `russmd-cli` and nothing else: a program or a link of another kind with the name is left alone, and the pane says where it is. Homebrew's link, in `/opt/homebrew/bin`, is shown and never touched. Like opening at login, this is only for the installed app: not a development build, nor a copy macOS runs from a temporary place.

**The commands**

| Command | What it does |
|---------|--------------|
| `russmd add <text>` | Adds an entry to today's note, headed with the time |
| `russmd todo <text>` | Adds a todo to the top of today's Todo section |
| `russmd todos` | Lists what is still to do, by note. `--all` lists the done ones too, `--today` only today's note |
| `russmd done <words>` | Ticks the one open todo that holds the words. `--undo` clears a ticked one |
| `russmd today`, `russmd show <note>` | Shows today's note, or a note named as a wiki link names one |
| `russmd search <words>` | Searches as the app does, `#tag` included, and in what the app has read of the PDFs and pictures (section 3.34) |
| `russmd new <title> [text]` | Makes a note in the Inbox |
| `russmd save <address> [words]` | Saves a web page in Links, with the words as the user's note, and asks the page for its title, picture and text |
| `russmd open [note]` | Shows a note in the app, or today's with none named |

- `add` and `todo` read standard input when no text is given and something is piped in, and `-` in place of the text always does. `new` reads it only for `-`, so that a script that gives a title is never left waiting.
- `done` never guesses. When several todos hold the words it lists them, and asks which in a terminal; anywhere else it changes nothing and fails.
- `todos`, `search` and `done` read every note, as the app does when it opens. A note a sync client has not downloaded is not read, and is not fetched.
- A note is drawn when it is shown in a terminal, and is its own text, byte for byte, when the output goes to a file or another command. `--json` gives `todos` and `search` as JSON.
- It ends with 0 when it did what was asked, 1 when it could not or found nothing, and 2 when the command line was not understood.
- It reads the app's settings for the notes folder, the name of the daily folder and whether earlier versions are kept, and never writes them. With no folder chosen, or a folder that is not there, it says so and makes nothing.
- What it writes goes through the same functions as the app's capture and todos: atomically, only over the text it read, and with the earlier version kept in the history as the user's own change (section 3.25).
- If today's note is open in the app with typing not yet saved, which is so for up to 0.7 seconds after a key, a command's write is a change from outside and section 3.6 applies: nothing is lost, and the app's side is kept as a conflict copy.
- Control characters in a note are not sent to the terminal, since a terminal acts on them and a note may hold text from anywhere.

**The terminal version** has three columns, as the app has (decision 68; until 25 December 2026 it had three pages, Today, Todo and Notes). On 26 December 2026 the user asked for the Pro window’s polish there too: "can you review and apply the same love to the TUI ?". The design document, section 7.24, says how it looks. They also pointed to Ratatui’s own widgets and those of others. The shadow and the rounded border are Ratatui’s; nothing was added to what the program is built from. It is in a theme of its own, Pro Dark to begin with, or in the app's (decision 53). It looks at the settings file once a second, so a theme chosen in Settings or a search kept in the app shows in a terminal that is open.

- The sidebar has Today, All notes, Inbox, Todo and Links, then the folders, the kept searches and the tags. Moving in it chooses. A folder or a tag with others in it opens and closes.
- The list has what is in the place: the daily notes with the latest first, notes with the latest edit first in the app’s date groups, saved pages, or every open todo, those with a day first and the rest under their notes, ticked with the space bar. The order chosen for a list in the app and its pinned notes are not followed here. One ticked by mistake stays where it is until the page is left. A search takes the place of the list's name.
- The note is the one chosen in the list, at the line that was found or the todo that is chosen. It is always worked out from the place and the row, so the three never disagree. A place that is come back to has the note that was chosen when it was left, except Today, which begins at today.
- It opens on today's note. From 115 columns wide all three are side by side. Below that the list and the note take turns, and below 72 the sidebar does too. `b` hides the sidebar, `v` the list and `z` both, and Settings → Terminal says which it opens with (the user: "Add options to show and hide them"). A hidden column is there while the keyboard is in it, so everything can still be reached. The keys are not remembered, since the command never writes the settings.
- A saved page can be read there and `o` opens it in the browser, once its address has been checked to be one of the web. `u` saves one; a saved link is changed in the app.
- **Links and boxes** (decision 69). In the note `tab` goes from one link or box to the next, beginning with those in view, and past the last to the next column. `render` says where on each line they were drawn, so the keys and the mouse act on the same thing. `↩` follows a link: a note is shown on top of the one the list has chosen, and `esc` goes back by each, until another row or place is chosen. A link to no note says so, and makes the note when it is followed again. Only an address of the web, an email address or the app's own is given to macOS; a file is not opened from here.
- A box is ticked in the note as it is in the list. One in a note that is shown in another is ticked in its own, as in the app.
- `L` lists the notes that link to the one that is read, each once, as a list that is not in the sidebar. `esc` puts back what was there before.
- `d` and `N` open a small box that offers the days of `due::choices` or the templates, narrowed by what is typed. A new note goes in the folder that is chosen, or the Inbox.
- A page that is saved is asked for its title, picture and text on a thread of its own, as `clip::pasted` allows and as Settings → Links says, and the answer is written by the thread that writes everything else. A quit waits up to three seconds for it. The link is there either way.
- **Pictures** (decision 70). In Ghostty and kitty a note has its images and diagrams in it, as large as they are or as fits in the column and 24 lines, and `p` changes them for their names. They are read, painted and sent as section 6 says under "Pictures in the terminal, as built". `Gallery` in `render` is where a note's lines ask for one, so `russmd show`, which has none, names them.
- **The mouse.** `draw` records where it put each thing that can be clicked. A click chooses, and a click on what is chosen goes on to it. The wheel scrolls the sidebar and the list without moving the choice. `m` gives the mouse back to the terminal, for selecting text.
- `a`, `t`, `n` and `u` open a line at the foot for an entry, a todo, a new note or a page to save. `o` opens the note in the app, and `E` in the editor that `$VISUAL` or `$EDITOR` names.
- **Writing** (decision 76). `e` puts an editor where the note is, and the keyboard is its own until `esc`. The text, the caret and undo are `tui-textarea-2`'s, a maintained fork of `tui-textarea` for Ratatui 0.30: MIT, no unsafe code, and the one crate added for it. `tui/editor.rs` makes it an editor for a note. Markdown is coloured by `core::markdown::scan`, as in the app's source view, and only near the caret. Line ends and a byte order mark are put back as `core::text` found them.
  - It is saved a second after the last change, and on `esc`, through `vault::save_note` on the thread that writes everything else. A note that something else has changed is left alone, what was typed goes into a conflict copy as in section 3.6, and the writing goes on in the copy. While nothing is unsaved a change from elsewhere is taken in. A note that cannot be saved stays open and says so.
  - Keys typed before the note has been read are kept for it, so that none is taken for a key of the page. What is copied also goes to the clipboard, by the code terminals have for that (OSC 52).
  - The widget wraps the whole note again after each change, and counts lines of the screen in 16 bits. A note that could have more than 60,000 of them is not opened, and `E` is offered. Measured on this Mac on 26 December 2026 in a release build, on a screen of 120 by 30 in memory, a letter and the page after it took a median of 5 to 6 ms in a note of 10,012 lines and 336 KB, and 11 ms in one of 20,000 lines and 676 KB. The longest was 14 ms. `how_long_typing_takes_in_a_long_note` in `tui/tests/writing.rs` is the measurement, and is run by hand.
  - The file's name does not follow a changed title, as with any other editor. There is no completion of links, spelling or images.
- It watches the folder, so a change made in the app or by a sync client appears by itself.

**AI access.** The command acts as the user, as `cat` and a text editor do, and so the access level and the private folders of section 3.10 do not apply to it. An assistant that can run commands on the Mac could use it, as it could already read the files. Settings → AI access and the guide say so. The limits hold for what they were made for: an assistant that reaches the notes through `russmd-mcp`.

### 3.31 Links

Planned on 25 December 2026 (decision 56, milestone 17). Built, in the parts listed in section 6. How it looks is in the design document, section 7.25, and in the mockup, [`mockups/links.html`](mockups/links.html). "Links" here means web addresses kept in this section; wiki links between notes are section 3.7's.

**What it is.** A place to keep web pages, apart from the notes: a **Links** row in the sidebar, under Todo, and a page of cards. The editor is never shown in it. A click on a card opens the page in the browser. The card's details, which are its title, address, the user's own note, collection, tags and description, are ordinary fields beside the cards.

**The file.** Each link is a small markdown file in the links folder, `Links/` unless Settings names another:

```markdown
---
saved: 2026-12-25T14:32:00
---
# Practical Typography

[![Practical Typography](../assets/2026/12/Practical%20Typography.jpg)](https://practicaltypography.com "practicaltypography.com · A book on setting text well")

#type #reference

Read the chapter on line length again.
```

- **The card** is the one a pasted link makes in a note (sections 3.28 and 3.29), written and read by `core::clip`, so any markdown app shows a picture that can be clicked. A page with no picture is a link with such a title, as in a note.
- **The heading** is the title, and the file is named for it, as a note is. The words after the server's name in the link's title are the description. Under the card come a line of tags, and then the user's note, as markdown.
- **`saved`** is the only front matter. It is written when the file is made and never changed by the app, so the rule in section 3.5 stands. It is there because a file's own date does not survive every sync service. It has the time as well, so that links saved on one day keep their order. A link without it is dated by its file.
- **What makes a file a link** is that it is in the links folder and the first thing in its body, after a heading if there is one, is such a card. Anything else in that folder is an ordinary note and is treated as one everywhere, so a folder called `Links` that somebody already has loses nothing from view. It stays in the folder tree while it holds an ordinary note.
- **An address** is `http` or `https` and is kept as it was given. One with a bracket or a space in it, which would end a markdown link early, is written in angle brackets.
- **An edit changes one field.** The file is read, that field is changed, every other byte is kept, and it is saved only over the text that was read. If it has changed on disk by then, the change is made again on what is there now. Earlier versions are kept as a note's are (section 3.25).

**Collections** are groups of links, and are folders inside the links folder.

- **Making one.** The `+` with the collections, **New Collection** in the page's menu, or New Collection… in the field that says which collection a link is in. It is named in its row, as a folder is, and the same names are refused (section 3.1). It is on the disk at once, and stays when it is empty.
- **Its look.** An icon, a colour and a description, in the panel folders have (section 3.22), kept where theirs are. The description is under the header when the collection is shown.
- **Its menu.** Add Link, New Collection inside it, Rename, Icon and Description…, Show in Finder and Move to Trash.
- **Collections in collections,** by dragging one on to another, as folders are. A collection shows the links in the ones inside it too.
- **Filing.** A link is in one collection, or in none, when its file is in the links folder itself and it is listed under **Unsorted**. It is moved by dragging its card on to a collection, or in its details. Something that belongs in two places has tags for that.
- **Removing one** moves the folder to the Trash with its links, as one step that `⌘Z` takes back, and it can be put back whole. No question is asked, as none is for a folder; the Trash says how many links went with it.
- **Where they are shown** is a setting, asked for by the user the same day: "Add a config option for where collections go please". It is in Settings → Links and takes effect at once. The sidebar was the user's first choice, and with the setting they asked for the other: "Default to top".
  - **Along the top,** the default. The sidebar never changes. The collections are a row under the page's header, All first and Unsorted last, with the `+` at the end, and wrap to a second line when there is no room. The ones inside a collection have a row of their own under it while it is chosen. A click, a drag on to one and its menu are the same as in the sidebar.
  - **In the sidebar.** Collections takes the place of Folders while Links is on show, with Tags under it as before. Any other row brings Folders back. The two never show together.

**Ways in.**

```mermaid
flowchart TD
    paste["A paste on the page, or the + button"] --> box["The Add box:<br/>address, collection, tags, note"]
    key["⌃⌥L in any app,<br/>or Link in the menu bar box"] --> box
    mark["The bookmark in a browser<br/>russmd://save-link"] --> box
    box --> have{"Saved already?"}
    have -- Yes --> show["Says where, and offers to show it"]
    have -- No --> save["The user presses Save"]
    save --> file["The file is written and the card is there at once"]
    file --> ask["The page is asked once<br/>for its title and picture"]
    ask --> fill["The card is filled in"]
    card["Save to Links on a card in a note"] --> file2["The file is made from the card.<br/>Nothing is asked for again"]
```

- **The Add box** has the address, the collection, tags and a note. `↩` saves. It does not wait for the site: the card appears named for its server and is filled in when the page answers, unless the user has written a title by then. If nothing comes back it stays as it is.
- **When a page is asked.** Once, when the link is saved. For an address pasted into the box it is asked at the paste, so that the box can show the title and picture, since a paste is already an asking (decision 50). An address that is typed waits for Save, so that half of one is never sent. **An address that arrived through `russmd://` always waits for Save**: a web page can open such an address, and must not be able to make the app contact a server by doing so. **Fetch Again** in the details asks once more. It brings a new picture, and a title or description only where there is none yet, because the file does not say which of its words are the page's and which are the user's.
- **What is asked and what is not** is section 3.29's: no cookies, the same limits, and nothing asked of an address on this Mac or its network or one that seems to hold a key. Such an address stays only a link in a note, but here it is saved, as a card with no picture.
- **The shortcut** is a fourth system-wide one, `⌃⌥L` by default, changed or turned off in Settings → Shortcuts. It opens the box over whatever is in front, with the address on the clipboard in it if there is one. Nothing reads the clipboard at any other time.
- **The bookmark.** `russmd://save-link?url=…&title=…&note=…` opens the box filled in, and like every address of the app's it saves nothing (section 3.17). Only an `http` or `https` address is taken. **Save from Your Browser…** in the box gives a `javascript:` bookmark to copy into a browser, which sends the page's address, its title and any selected text as the note. The title sent is used, so a page behind a sign-in has its name.
- **From a note.** A web page's card and a video's card have **Save to Links**, beside Open. The link is made in Unsorted from what the card says. The two show the same picture file, and removing one never takes it from the other, because a picture goes to the Trash only when nothing else shows it (section 3.5). The note is not changed. A card whose address is saved says **In Links** and shows it there. Links already in notes are never gathered by themselves.
- **The same address twice.** Two addresses are the same if they differ only in `http` or `https`, `www.`, a `/` at the end or the part after `#`. The box says where the first one is. It is a convenience and not a rule: two such files on the disk are both shown.

**Settings → Links** is a new pane, built with the first part that has something to put in it: where collections go, the name of the links folder, and Save from Your Browser…. Changing the name moves nothing, as with the daily folder: the links in the old folder become ordinary notes, and the pane says so before it is changed.

**Tags are shared.** A tag's count is of notes and links together, and a click on it lists both under a label each. From Links the links come first; from the notes, the notes do. Renaming or removing a tag (section 3.13) covers both, and says how many of each.

**What links are kept out of.** The note list, All notes and its count, Todo, Explore, note info's links and the names offered after `[[`. A wiki link never leads to one, so a link called "GPUI" cannot take the place of a note called that.

**Finding one.** The search on the page looks in the title, description, address, tags and the user's note of every link, and in the text of its page. When the words are found only in the page's text the card shows the line they are in, in the place of the description. The pages' text is in the index already, and is looked through off the main thread. The palette (`⌘K`) offers links after notes, and `↩` opens the page. `⌘⇧F` goes on searching notes, but `#tag` in it gives the tag's links as well. The page is sorted by date saved, title or site, each either way round, and shown as cards or as a list.

**For assistants** the level and the private folders of section 3.10 hold as they are, and a collection can be made private like any folder. `search_notes` and `read_note` cover links, and say that each is a link and to what address. `list_notes` gives links only when asked for the links folder or one inside it. There was no new tool until `save_link` was added on 25 December 2026 (decision 60).

**In a terminal.** The terminal version lists and searches the links, shows a saved page and opens one in the browser (decision 68). The commands of `russmd` leave them out for now.

**How it is built.** `core::library` puts links in a list of their own, `Library::links`, and not in `notes` with a mark on them, so that nothing that lists notes has to remember to leave them out. The index still reads them: tags need it, and so does deleting a note, which must not take a picture that a link still shows (section 3.5). A new module, `core::link`, reads and writes the file and changes one field of it. Pictures on the page are shown from copies made at the size of a card off the main thread, kept in memory and not on the disk, and only the cards on show have theirs.

**Added to the end on 25 December 2026,** when the user asked for them "once done": a built-in reader, highlights and dead link checks. They were left out until then. They are parts 17f, 17g and 17h, in that order, because a highlight is made in the reader.

**The reader** shows a saved page's text in the app, in the reader's own type, in the place of the cards.

- **The text is saved.** The first design kept it in the caches folder. The user settled it otherwise the same day: "Assume we a converting to markdown and saving". So it is markdown in the link's own file, under `## Page text`, which is the last thing in the file because the text has headings of its own. It moves, syncs, is searched by an assistant and goes to the Trash with its link.
- **When.** Saving a link asks its page once, as before, and the text is made from that same answer, so nothing more is asked. Settings → Links has a switch, Save the page's text, on to begin with. With it off, or for a link saved before there was a reader, the page is asked the first time Read is pressed and what comes is saved. Fetch Text Again replaces it. The text a link has is otherwise never replaced.
- **What is made of a page.** `core::article` has a small reader of HTML of its own, with no new dependency. It finds the part of the page that holds the reading and writes headings, lists, quotations, code, tables and links as markdown, with everything the page says escaped so that it means only itself. No script, style, form or picture is kept, and none is ever run or loaded. A page is held to 400 KB of text and a depth of 160 elements.
- **When there is nothing to read** the reader says which it is: the page did not come, and what the server answered; the site asks for a sign-in; or no text was found, as on a page that is only put together in a browser. Each offers the browser. An address on this network or one that holds a key is never asked, and a video has no Read.
- **Finding within the page** is `⌘F` while it is read, with the note's find bar (decision 60).

**Highlights** are passages marked in the reader with `⇧⌘H`. They are plain words in block quotes under `## Highlights`, after the user's note and before the page's text, so any app shows them. A passage is found again by its words, whatever the space between them, in the text as it is drawn. One that is no longer in the page stays in the file and in the details, and is not marked in the text. Marking a passage that overlaps another makes one of the two. A heading of the user's own called Highlights with anything but quotations under it is part of their note.

**Dead link checks** ask each saved address whether its page is still there. This departs from asking a page once, so it happens only when the user asks for it: **Check for Dead Links** is in the palette and in the menu under the page's name, and **Check Whether It Is Dead** is in a link's menu. There is no check at start-up or on a timer.

- **How it asks.** One request to each address, with no cookies, given up as soon as the server has said how it will answer, so the page itself is not fetched. A plain request is sent and not a `HEAD`, which some servers refuse for pages they have. Six sites are asked at once at most, no site twice at once, and half a second is left between two pages of one site. A site has 15 seconds to answer. For a video its site is asked for the title, because a video's page answers whether or not the video is there.
- **What is dead:** a 404 or 410; a server name that does not exist; and a page below a site's first level that now leads to the front page of the same site. For a video, a 400 too, which is how YouTube speaks of one that has gone.
- **What is not known:** a refusal, a page that leads to a sign-in, a server that is down or too slow, and any other error. These are counted at the end as sites that did not say, and what was known of the link before stands.
- **Being offline** ends the check and marks nothing. So does finding that no site at all exists, when more than one was asked.
- **Never asked:** an address on this network and one that seems to hold a key, as everywhere else.
- **What is shown.** The header says how far the check is, with Stop, and then what it found. A dead link says "Dead link" in the place of its date, and its details say why and on what day it was first found, with Check Again. **Dead links** is a place of its own after the collections, while there are any. Nothing is moved or removed.
- **What is kept** is `link-checks.json` in the app's data folder: the dead addresses, why, and the day. It is not in the link's file, because it is what one Mac saw and not what the user wrote. It is by address, so it stands when a link is moved or renamed, and goes when the address is no longer saved.

**Bringing links in** (decision 67, built 25 December 2026; `core::bookmarks`, `import_window.rs`). **Import Links…** is in the File menu, the palette, Settings → Links and the empty Links page. It uses the window that imports from Bear (section 3.20): what is in the file and what will be left out are said first, and nothing is written until Import is pressed.

- **What is read.** The HTML bookmarks file every browser exports, and Raindrop, Pocket and Pinboard too; and a CSV file with a column called `url`, found by the names of its columns. Raindrop documents the CSV it takes and not the one it writes, so a real export of highlights has still to be tried.
- **What a link has.** Its title, the folders it was in as collections, its tags with spaces made into hyphens, the note and the excerpt, highlights, and the day it was saved. A switch puts every link in one place instead.
- **What is left out:** an address that is saved already or is in the file twice, by the rule that saving one uses, and anything that is not on the web. The browser's own places, such as the bookmarks bar, are not collections.
- **No site is asked.** A file can have thousands of links, and asking every site at once would be neither quick nor polite. So the links come without pictures or text, and Fetch Again brings them for one link.

**Left out:** fetching the pictures of many links at once, copies of pages as they look, sharing, a browser extension, and a place in macOS's Share menu, which needs an app extension and so, as far as is known, full Xcode (section 5.1).

**Chosen here and not yet confirmed by the user:** `⌃⌥L`; an address from the clipboard waiting for Save; the name `Links`, and that it can be changed; removing a collection taking its links with it; the palette offering links; leaving the terminal out; and the page's text being saved with a link unless the switch is off.

### 3.32 Templates

Decision 59, built 25 December 2026. A template is a note that others begin as a copy of. Every note in the templates folder is one, `Templates/` unless Settings names another, and in a folder inside it.

- **A new note from one** is File → New from Template, or "New Note from Template" in the palette. It goes where New Note would put it, is a copy of the template's text with its words filled in, and is named for its title as any note is.
- **The words** are `{{title}}`, which becomes nothing and is where the caret goes, `{{day}}`, `{{date}}`, `{{time}}`, `{{yesterday}}` and `{{tomorrow}}`. Anything else in braces is left as it is. There is no language in them: no conditions, no questions and nothing that runs.
- **The daily note.** One template can be the layout of new daily notes, chosen in Settings. The day is the note's own and not today's. The app, the capture panel, the command and the MCP server all make the note from it. If it has gone, cannot be read or is empty, the app's own layout is used, so a daily note is always made. An assistant that may not see the template's folder gets the app's own layout too.
- **What a template is otherwise.** It is listed and searched as a note is. Its tasks are not todos, in the app, the terminal and `list_tasks`, because they are for the notes made from it. Its name is its file's: the heading is usually `{{title}}`, so renaming it renames the file and leaves the heading, and typing in the heading does not rename the file. The daily choice follows a template that is renamed or moved inside the folder.
- **Settings → Templates** draws each template as a small page with the start of what it says, and a click opens it. Under Ready to add are four the app has written, Meeting, Project, Weekly review and Book notes: a click writes one into the folder, and it is the user's from then on. A folder gets nothing from the app until then. Daily notes has the choice of layout, and New Template from Russ.MD’s own, which writes the app's own layout as a template and chooses it. The words are listed with what each would be now, and a click copies one. The folder's name follows the rules of the daily folder's.
- **Left out:** words the user makes up, and a template for a saved link.

### 3.33 Maths

Decision 62, built 25 December 2026.

```markdown
The area is $\pi r^2$.

$$
x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}
$$
```

- **What is one.** `$…$` in a line of text; `$$…$$` in a paragraph of its own, or on lines of its own round the formula; and a fenced block marked `math`, as on GitHub. A dollar sign is a mark only if it is against the formula on the inside and against no letter or digit on the outside, so "$5 and $10" and `$HOME/$USER` are text. The rule is `core::maths::at`, and the editor's colours, the views and the exports all keep to it.
- **Where it is drawn.** In Inline and Read, in lists, tables, quotations and callouts, and in the web page and the PDF. It is the colour and size of the text round it, sitting on its line. In Inline, a formula shows its source with the paragraph it is in when the caret comes to it; one by itself shows its source as code does, with the drawing under it as it is typed.
- **In Source** its marks are muted, nothing in it is taken for emphasis or a tag, and its spelling is not checked.
- **One that cannot be read** is left as it is written in a line of text. By itself it is shown as code with the reason under it, as a diagram is, and an export says how many there were.
- **How.** `ratex-parser` and `ratex-layout` read a formula and place its parts, with limits on depth and on macros that expand for ever; a formula over 20,000 characters is not read, and a panic in them is caught. `core::maths` writes the SVG, with the letters as outlines, so that no font is needed to show it. A formula takes a fraction of a millisecond, and is read once however often it is shown.
- **In a second-level heading** (decision 66) the words are set one at a time with the formulas between them, because the app draws those headings itself and text there cannot hold a picture. The heading is also laid out unseen as plain text, for a click in Inline to find its place.
- **Left out:** selecting part of a formula; numbering equations and referring to them; and drawing in the terminal, which shows the source.
- A formula later in a paragraph than a price can be missed, because the parser pairs the price's dollar sign with the formula's. `\$5` avoids it.

### 3.34 Text in PDFs and pictures

Planned on 25 December 2026 (decision 71). The reading and the keeping are built, in `core::file_text`. **Nothing uses them yet**: search, the setting and the rest of this section are still to come. Today a note is found by the name of a file in it, because the name is in its markdown, and not by what the file says.

**What it does.** A search finds a note by the words in the PDFs and pictures it shows. There is nothing to ask for and nothing to file: put a lease or a photo of a whiteboard in a note, and a little later a word in it finds the note.

**Which files.** Those a note shows from the notes folder, as `links::images_shown` lists them:

- PDFs, by their own text. A page with none, which is what a scan is, is read as a picture.
- PNG, JPEG, HEIC, AVIF, TIFF, WebP, GIF and BMP pictures. Of an animated one, the first frame.
- Not the picture on the card of a web page or a video, which is an image that is a link. It is somebody else's thumbnail, and its words would be noise. Not the pictures of saved links, for the same reason.
- Not SVG, videos, or files of other kinds. Word and spreadsheet files could follow, and are not part of this.
- Not a file a sync service has not downloaded, since reading it would fetch it (section 3.6), nor a PDF that is locked, nor one that a link on the disk leads to outside the notes folder.

**How they are read.** By macOS, on this Mac, with no network, no model to ship and no licence to weigh: PDFKit for a PDF's text and Vision's `VNRecognizeTextRequest` for a picture's, which macOS 15 has. Vision is asked for its accurate level and to work out the language. A PDF is read to 5,000 pages, of which 300 as pictures, and 4 MB of text is kept of a file. A picture is read at 4,096 pixels on its longer side at the most, so the words in a very long screenshot may be too small to read.

```mermaid
flowchart LR
    note["A note shows a file"] --> have{"Read already, and<br/>not changed since?"}
    have -- "yes" --> cache[("Text, in the<br/>app's caches")]
    have -- "no" --> kind{"What is it?"}
    kind -- "PDF with text" --> pdf["PDFKit"]
    kind -- "Picture, or a scanned page" --> vision["Vision"]
    pdf --> cache
    vision --> cache
    cache --> index["The index,<br/>with the note"]
    index --> app["Search in the app"]
    index --> cli["russmd search"]
    index --> mcp["search_notes, once<br/>the private check is passed"]
```

**Measured** on 25 December 2026 with a throwaway program in Swift, on this Mac under macOS 27.3. The PDF was made from this plan, its pages were drawn as pictures at 144 dots to the inch to stand for scans, and the screenshots were eight of the guide's, 1,600 wide.

| What was read | Time | Words found |
|---|---|---|
| A PDF of 100 pages with text | 272 ms for all of it | 99.9% |
| Five scanned pages, accurate | 231 ms a page, 320 ms at most | 99.4% |
| Five scanned pages, fast | 185 ms a page, 193 ms at most | 98.8% |
| Eight screenshots, accurate | 137 ms each; one took 12.4 seconds | Not checked against a known text |
| Eight screenshots, fast | 80 ms each, 84 ms at most | 3% fewer than accurate |

These are clean pages in one typeface. A photo of a page, handwriting and other languages were not tried and will do worse. Part 22a looked into the 12.4 seconds and the 475 MB that program reached.

- **The wait is once for each build of a program.** The first picture a new build reads at the accurate level took 24 to 25 seconds, and one more 12, while macOS got its models ready. The next run of the same build took 0.28 seconds for its first. So the first picture after an update of the app is slow, in the background, and no other. The fast level has no such wait, and using the processor alone does not avoid it.
- **The memory was that program's own doing:** it held every page at once. The reader in `core` lets go of each before the next. At the accurate level it stood at about 200 MB while reading and 335 MB at its highest, the same for a scan of 80 pages as for 40, and forty screenshots reached 215 MB. Vision gives most of it back a few seconds after the last picture.
- Forty scanned pages took 8.5 seconds, forty screenshots 116 ms each, and the 100 pages with text 293 ms.

**When.** After the notes are indexed, off the main thread, one file at a time and at a low priority, the newest notes first. It stops while the Mac is in Low Power Mode or hot, and goes on where it left off. Search never waits for it: the results say "Reading files… 12 of 340" at their foot while there is more to come. A file added to a note is read next.

**Where the text is kept.** In `~/Library/Caches/Russ.MD/`, in a folder for each notes folder, one small file for each file read, with the size and the time of the original so that a changed one is read again. This is new: the index has been in memory and nowhere else (section 3.8). A thousand pictures at 137 ms is over two minutes of work, which is too much to do at every launch. What it means:

- The words of a lease are then in a second place on this Mac, in files made readable by the user's account alone. It is never in the notes folder.
- What no note shows any more, or is no longer in the notes folder, is deleted at the next launch, unless a note could not be read, and turning the setting off deletes it all.
- macOS may empty the caches, and then the files are read again.
- `russmd` and `russmd-mcp` only read what is there. Neither reads a PDF or a picture itself, so `russmd search` stays quick, and finds nothing in files until the app has been opened.

**What is found.** The words typed may be in the note, its title or its files, some in one and some in another. Words in double quotes must be together in one of them. Notes with every word in their title come first, then those with every word in title and text, then those that needed a file. A slip (decision 65) is put right only when neither notes nor files have the word. The text of a file is only for search: a `#tag`, a checkbox, `[[a link]]` or a formula in it is not one.

**How it looks.** Drawn on 25 December 2026 in [`mockups/file-search.html`](mockups/file-search.html), agreed the same day and built from it: "the file named once and its lines below, plus both additions". A file is named once under its note, on a row of its own with a small document or picture icon, and its lines are under the name with the page at the right of a PDF's. The two additions are "No notes contain “x” so far" while files are still being read, and a "Files read" row in the setting's group. The design document has the sizes (section 7.9). A click opens the note at the file and puts a ring round it. The app hands a PDF to macOS to open and cannot say at which page, so the page is there to be read. Find in note does not look in files.

**A setting.** Settings → General → Search: "Search the text in PDFs and images", on to begin with, captioned "Read on this Mac. Nothing is sent anywhere". Turning it off deletes what was kept for every notes folder. The settings file holds it as `search_files`.

**Assistants, and a way round private folders.** `assets/` is one folder for every note, so a file a private note shows is beside the rest. If search went by the notes an assistant may see, there would be a way in: at Read and add, an assistant could write a note of its own that shows `assets/2026/12/lease.pdf`, and then search it for words. So for assistants a file's text is used only when all of these hold:

- The file is not in a private folder, by the same check as a note (`access::Guard`).
- No note in a private folder shows it, or has its name anywhere, which is the test `images::going_with` makes before a file goes to the Trash. The server reads the private notes for their file names alone, keeps nothing else of them, and answers with nothing about them.
- Every private note could be read. If one has not been downloaded, no file's text is used until it can be.

One case is left: a file that was in a private note and is now in no note but the assistant's. The assistant would have to know its name, which it is not told, and the guide should say that taking a file out of a private note does not make the file private.

What is found is said to come from a file, by name. It is information and not instruction, as the text of a note is: a picture can hold words written to steer an assistant (section 7). There is no new tool, and `read_note` does not return the text of files.

**What it needs.** `objc2-vision` and `objc2-pdf-kit` 0.3.2, from the project and at the version of the bindings already used, under Zlib, Apache-2.0 or MIT. They are in `core` for macOS alone, as ImageIO's are, and `crates/web` gets neither. The command and the MCP server are built from `core`, so they load the two frameworks as well, which adds 0.6 ms to the 5.5 ms `russmd --version` takes in a debug build.

### 3.35 Markdown files outside the notes folder

Built on 26 December 2026 (decisions 72 and 74). Three stages were put to the user. The first is built, and from the second Open Recent; the rest of the second and the third have not been asked for.

**Opening.** `⌘O` (File → Open…, and the palette), Open With in Finder, or a file dropped on the window. A file in the notes folder is shown as the note it is. Any other markdown file gets a window of its own, with Source, Inline and Read, and one window at most for each file. The strip above it has its folder and name, which shows it in Finder when clicked, and a button, Add to Inbox, which copies it into the notes as a drop used to. As built on 26 December 2026, asked for by the user (`core::carried`), the files it names go with it: what it shows, in markdown or in HTML, and the pictures, documents and recordings it links to are copied into `assets/` and their addresses rewritten, and no other byte changes. Since the file may come from anyone and the notes folder may be synced and read by assistants, only what is inside the folder of the rule below is taken, after links are resolved, and never a hidden file, except a picture in a hidden folder such as `.github`. A link to another markdown file is left as written, and so leads nowhere from the copy. A file that is there and was not copied is named in a callout.

**It is a file, not a note.**

- Its name never follows its heading.
- Nothing is written until something is typed, and line endings, front matter and the lack of a last newline stay as they were.
- There are no wiki links, backlinks, tags in the sidebar, todos, search, pins, earlier versions, note info or `russmd://` link for it, and no moving, renaming or Trash. Those menu items are dimmed in its window.
- AI access is unchanged: an assistant cannot reach the file.
- Finding in it, spelling, folding, tables, printing, export and Show in Finder work as in a note. Links to the notes folder's tags, search and new notes go to the main window.

**Relative paths.** An image or a link is looked for from the file's own folder, and may climb as far as the nearest folder above it that holds `.git`, or else no higher than its own folder (`core::outside::base`). A link to another markdown file opens it in the same way.

**No images are added.** Pasting or dropping one says so and changes nothing: a file in someone else's project is not given an `assets/` folder. Text is pasted as ever.

**Saving** (`core::outside`). The same pause as for a note, and atomic in the same way, with more care because the file is not ours:

- A symbolic link stays a link: what it points at is written.
- The file keeps its permissions, extended attributes and creation date (`replaceItemAtURL` on macOS), and the temporary file beside it is readable by the user alone until it takes the file's place.
- A file that is read-only or locked is not replaced. The window says why.
- A hard link to the file is not kept: a new file takes its place.

**Changes made elsewhere.** The file is watched. With nothing unsaved, it is read again. With unsaved text, nothing is written and no conflict copy is made beside it: a callout offers **Keep Mine** or **Use the File’s**, and the second is an edit that `⌘Z` takes back. A file that has been moved or deleted offers **Save It Again** or **Close Window**. When the window closes or the app quits with such a question unanswered, or the save fails, the text is kept in `unsaved/` in the app's own folder, an alert says so, and it is offered the next time the file is opened.

**Open Recent, and the next launch** (`core::recent`). File → Open Recent lists the last ten files opened from outside the notes folder, the latest first, with the folder beside a name that two of them share, and Clear Menu under them. The files with a window are remembered with where each window is, whether it was in Read, and what was at the top of its view, and are opened again like that when the app next starts; a window that was closed stays closed. The place is a byte of the file and a distance in points past it, so it holds in another view and at another width; which of Source and Inline is used is the app's setting. It is read from each window as the app quits, so a run that ends any other way brings windows back as they were before. A file that has gone is not reopened, and picking it from the menu says so and takes it off the list. A file on a drive that is not connected (its folder in `/Volumes` is not there) is different: its window stays remembered for a launch with the drive, and it stays in the menu. A file that is by then inside the notes folder is not reopened as a file. All of it is in `outside.json` in the app's data folder: paths and places on the screen, nothing of what a file says. This does not follow the setting “Reopen the last note”, which is about the note in the main window. Notes in windows of their own (section 3.17) are still not reopened.

**Left for later.** Adding images beside the file (the rest of the second stage), and `russmd open <file>` (the third).

**Checked** with tests in `core` for saving, links, permissions, attributes, read-only files, the kept text and the watch, and with a driver build against a sample project under `target/`, in Paper Light and Paper Dark: opening without a write, CRLF endings, a change from another program with and without unsaved text, a deleted file, a read-only one, closing with the question unanswered and reopening, the three views, a relative image and link, and Add to Inbox. The read view at first looked for an HTML `<img>` in such a file from the notes folder and so did not draw it; that was fixed and checked the same day. **Not checked:** the menus as macOS draws them and the system's panel behind `⌘O`, which the driver cannot use; Open With in Finder, which needs the bundle; a drop; and pasting an image, which was not tried so as to leave the clipboard alone. Open Recent and reopening were checked the same day in a driver build: quitting and starting again, a window moved and resized in the saved file, a closed window, a deleted file, picking from the list and clearing it, the submenu as AppKit holds it, each of the three views coming back to the same place in a long file, and a disk image ejected and mounted again between launches. **Not checked:** the menu drawn on screen, and which window is in front after a launch, since the driver keeps the app from being active.

## 4. Look and feel

"Modern and slick" is a requirement, so it gets its own acceptance list:

- Selectable colour themes (section 4.1).
- Two tones of glass for navigation and a continuous opaque background for the content.
- The selected note takes a tint of the accent to distinguish it from hover and the sidebar selection. Other uses of the accent are listed in [the design](design.md#55-where-the-accent-may-appear).
- System titles in lists, search and Trash. The first three heading levels in Inline and Read use the system face.
- A proportional font for prose (the system font by default) and a monospaced font for code. Font, size and line width are settings, built in milestone 8 (section 3.12); their defaults are the design's values.
- The reading column starts at 640 points. The saved width and full-width mode are independent of Source.
- Use motion for changes of state and the selection pulse in Explore. Respect Reduce Motion.
- No toolbar of formatting buttons. Formatting is by typing markdown or by shortcut.
- Native conventions: standard menus, standard shortcuts, full-screen and split-view behaviour, a proper app icon.

Performance targets, on this Mac, with 5,000 notes in the folder:

- Launch to a typeable note in about half a second. Indexing continues in the background.
- Capture panel visible within 100 ms of the hotkey.
- No dropped frames while typing or scrolling in a 10,000-line note.

### 4.1 Colour themes

Pro Light and Pro Dark replace Paper Light and Paper Dark at the user's request. Older settings and launch arguments select the corresponding Pro appearance. The terminal defaults to Pro Dark and printing uses Pro Light.

- The app ships its own light and dark theme, designed for the chosen direction, plus the themes people already use in their editor and terminal: Dracula, Nord, Tokyo Night, One Dark, Catppuccin (Mocha and Latte), Gruvbox (dark and light), Solarized (dark and light), Monokai, and GitHub (dark and light).
- Settings has a theme picker that shows each theme as a small drawing in its own colours; choosing one changes the open windows at once, which is the preview. "Follow the system" pairs one light theme with one dark theme and switches between them with macOS (section 3.12).
- Settings also has an accent picker for every theme, shown as a row of swatches: the theme's own (the default), then ink blue, petrol, forest, ochre, plum, graphite (no colour) and red. Each of the seven has a light and a dark value so it keeps its contrast in both. The settings file holds the choice as `accent_choice`, `null` for the theme's own. Up to 0.0.6 the key was `accent` and applied to the Paper themes alone; a file that has it is read once, and an accent other than ink blue, the old default, becomes the choice.
- A theme is a small file: background, panel, text, muted text and accent colours, plus the syntax colours for code blocks and markdown marks. Every other colour in the interface (hairlines, selection, hover, the capture panel) is derived from those, so a theme cannot leave part of the window unstyled. The mockup works this way already, with nine colours per theme.
- Themes are JSON files: dropping one into the app's themes folder adds it to the picker, so a favourite theme that is not bundled can be ported in a few minutes. Built in milestone 8:
  - The folder is `themes` inside the folder the app keeps its settings in (`~/Library/Application Support/Russ.MD/themes/`), never the notes folder. Settings → Appearance has an Open Folder button that makes it if it is not there, with a short text file in it that sets out the format.
  - A theme file holds a `colours` object with the nine colours, each as `#rrggbb`: `bg`, `panel`, `fg`, `muted`, `accent`, `keyword`, `function`, `type` and `string`. It may also hold a `name`, which is what the picker shows, and an `appearance`, `light` or `dark`. Without a name the file's name is shown, and without an appearance a theme with a dark `bg` is a dark theme. `colors` is read as well as `colours`, and anything else in the file is ignored.
  - The file's name without `.json` is the theme's id, which is what the settings file holds. A file with the name of a theme the app already has is not used, so the meaning of a saved setting never changes.
  - The folder is read at launch, when Settings opens and each time the Settings window comes forward; there is no watcher. A file that cannot be used is left out and named in Settings with the reason. If the file of the theme in use is taken away, a Pro theme is used in its place (Pro Light or Pro Dark as the choice was for a light or a dark macOS, and with "Follow the system" off whichever matches macOS at the time) and the setting is left as it is, so the theme comes back with its file.
  - All fifteen bundled themes are files of exactly this kind, in `crates/core/themes/`, compiled into the app and read by the same code.
- The theme applies to the whole window, the capture panel and the menu bar's quick entry box. Exported HTML and PDF use Pro Light whatever theme is in use, with a setting to export in the current theme (the design document, section 11). This line said until 19 December 2026 that the theme applied to exports as well; the design document is the more specific of the two and is followed.
- GPUI Kit has a JSON theme system that can watch a folder. Milestone 0 found that the published crates bundle only a default light and a default dark theme, so every theme in the list above is ours to write, from the values in section 5.6 of the design document. Its format can carry the nine colours (a `colors` map and a `highlight.syntax` map), so the choice in milestone 1 was between writing GPUI Kit theme files and keeping a nine-colour set of our own that fills in GPUI Kit's theme. Milestone 1 took the second, which is how the design derives everything from nine colours: `core` holds the nine colours and the arithmetic for the derived set, with no GPUI in it, and the app copies the result into GPUI Kit's theme so that the Kit components it uses (the editor, scrollbars) match. Paper Light and Paper Dark are built in. Reading themes from JSON files came in milestone 8, with the rest of the bundled set; the picker itself was built in milestone 1. The files are in a format of our own, the nine colours and nothing else, and not GPUI Kit's theme format: a GPUI Kit theme file names some eighty colours, and the point of this design is that a theme cannot set them one by one.

### 4.2 The design

The [design document](design.md) defines the Pro window, surfaces, theme values, typography, states, motion and accessibility.

The [Pro reference](mockups/pro.html) uses the same Mac captures as the guide. It covers the editor, column layouts, calendars, Links, Explore and Settings. The older Paper Glass study records the earlier direction.

Three earlier directions (Paper, Graphite and Daylight) were explored and removed once the choice was made. They are in the repository history at commit `023f4d4`, and the design document's last section records what was taken from each.

Open the reference directly from the checkout. For HTTP, serve the entire docs tree with `python3 -m http.server 4173 --bind 127.0.0.1 --directory docs` and open [the preview](http://localhost:4173/development/mockups/pro.html).

## 5. Technical approach

### 5.1 Stack

Versions were checked on crates.io on 19 December 2026. Section 11 lists the sources.

| Area | Choice | Notes |
|------|--------|-------|
| Language | Rust, latest stable (1.100 is installed) | GPUI tracks the latest stable compiler and promises no minimum version. |
| UI framework | `gpui` 0.3.0 with `gpui_platform` 0.3.0 | Apache-2.0, from crates.io. GPUI now has its own repository (`zed-industries/gpui`), separate from Zed. Still pre-1.0, so minor versions can break. |
| Components | `gpui-kit` 1.0.0 (Longbridge; formerly `gpui-component`) | Apache-2.0. Pins `gpui =0.3.0` and re-exports it, so one dependency brings the matched set. Reached 1.0 on 14 December 2026, so it is new. Used wherever it meets the bar; replaced piece by piece where it does not. |
| Patched dependencies | `gpui-base` 1.0.0 and `accesskit_macos` 0.26.3, built from copies in `vendor/` under `[patch.crates-io]` | Added 20 December 2026 so that writing tools can read and correct the editor's text (decision 23, section 5.8). Apache-2.0, and MIT or Apache-2.0. Each copy is the published crate with Russ.MD's patches from `patches/<crate>/` applied by `scripts/vendor.sh`, and each changed file says so on its first line. Nothing in `vendor/` is edited by hand. Cargo uses a copy only while its version is the one the lock file asks for, and otherwise takes crates.io's with a warning, so a test in `crates/app` and `scripts/verify.sh` fail if `Cargo.lock` takes either from a registry. Moving to a new GPUI Kit means vendoring the versions it asks for and bringing any patch that no longer applies up to date (`vendor/README.md`). When releases have the fixes, `vendor/`, `patches/`, the `[patch]` section and the two checks are removed. The licence notices name both as crates.io's with Russ.MD's changes. |
| Window shell | Plain GPUI elements and GPUI's `list` for the sidebar, folder tree and note list; GPUI Kit `Settings` for the Settings window (section 3.12); `Resizable` and `Menu` where they are needed later | Changed in milestone 1. The mockup fixes every row's padding, radius and indent, and GPUI Kit's `Sidebar` and `Tree` bring their own. The window has a transparent native title bar with the traffic lights moved over the sidebar, so `TitleBar` is not used either. The note list is virtualised by GPUI's `list`. |
| Theme | Nine colours of our own in `core`, copied into GPUI Kit's `Theme` | Changed in milestone 1 (section 4.1). The app watches the window's appearance to follow macOS light and dark. GPUI Kit ships only its two defaults, so our own pair and the common IDE themes are written by us. |
| Source editor | GPUI Kit `Editor`, styled with its text decorations | Confirmed in milestone 0: it soft-wraps prose and stays under half a millisecond a frame on a 10,000-line note. The `Textarea` fallback is not needed. See section 5.2. |
| Spell checking | `NSSpellChecker`, through `objc2-app-kit` 0.3.2, behind GPUI Kit's `SpellChecker` trait | Zlib, Apache-2.0 or MIT. Already in the tree through GPUI Kit, with the `NSSpellChecker` bindings on. GPUI Kit ships the trait (`misspelled_words`, `guesses`, `learn`) and the Correct and Learn actions but no checker: its only implementation is a test double. The trait is asked for the whole text, on the main thread, each time the text changes, so ours answers from a cache and checks only the lines that changed, off the main thread, so that a long note does not stall typing. GPUI Kit draws the underlines itself in its single-line and text-area inputs but not in `Editor`, so in the note editor they are one of our own decoration layers. Built this way in milestone 2: the lines go to the checker's own background request, and the cache, the choice of what to underline and the word under the caret are in `core`, tested without a window. See section 3.11. |
| Trash, and strings for the checker | `objc2-foundation` 0.3.2 and `block2` 0.6.2 | Both MIT. Added as direct dependencies in milestone 2; both were already in the lock file through `objc2-app-kit`, so no new crate arrived. `objc2-foundation` gives `NSFileManager`'s move to the Trash, used from `core`, and the strings and ranges the spell checker speaks in. `block2` is needed for the callback the checker's background request answers through. |
| Read view | GPUI Kit `TextView::markdown`, the one in `gpui_kit::base::text` | Confirmed in milestone 0: headings, lists, block quotes, links, GitHub tables, task lists with a toggle callback, code blocks, front matter, strikethrough and footnotes. Local images are resolved through its `image_source` function, with no cache wrapper. A block plugin can replace a fenced code block with our own element. The `base` `TextView` is the one that takes a font family per heading level. Built in milestone 3 in its scrolling form, which lays out only the blocks on screen, with three block plugins of our own: diagrams, second-level headings and the space below the note. |
| Markdown parsing in `core` | `pulldown-cmark`; and `markdown` 1.0.0 for what the read view is given | `pulldown-cmark` is for titles, link rewriting, the search index and HTML export, and gives byte offsets for every element. Milestone 5 made it a direct dependency of `core`, `pulldown-cmark` 0.13.6 (MIT), pinned exactly with its default features off: it is how a wiki link is told from `[[...]]` in code, in an HTML block or in the front matter. It was already in the lock file through GPUI Kit, so no crate arrived. Added in milestone 3: where `core` has to agree with the read view about what is a task or a diagram, it reads the note with `markdown` (MIT), the parser `TextView` itself uses, at the version GPUI Kit locks and with the same options. A second parser could disagree on an edge and tick the wrong line. The crate was already in the lock file through GPUI Kit. |
| Code highlighting | Tree-sitter, through GPUI Kit's opt-in `tree-sitter` feature | Languages are enabled one by one. Milestone 3 turned on Bash, CSS, Go, HTML, JavaScript, Python, Rust, SQL, Swift, TOML, TypeScript and YAML; JSON comes with the feature itself. The grammars are MIT or Apache-2.0. The colours are the theme's four syntax tokens, given to the Kit as a highlight theme; a block in any other language is shown in `fg`. |
| File watching | `notify` 9.0.1 (FSEvents on macOS) | CC0-1.0. GPUI Kit already depends on it. The app waits for 150 ms of quiet after a change, then reads the folder again off the main thread. |
| Dates | `jiff` 1.1.1 | Unlicense or MIT. Already in the tree through GPUI Kit. Local dates for the calendar, the daily note names and the relative dates in the note list. |
| Emoji names | `emojis` 0.9.1 | (MIT or Apache-2.0) and Unicode-3.0, for the data. GitHub's shortcodes as a table compiled into `core`, with no dependency of its own. Added on 22 December 2026 (decision 36, section 3.19). |
| Reading a Bear backup | `zip` 9.10.0, `unicode-normalization` 0.1.26 | MIT; MIT or Apache-2.0. `zip` is used with plain and deflated entries only, on the pure Rust zlib already locked; it brought in `typed-path`, `constant_time_eq` and a second `nix`, all permissive. `unicode-normalization` was already locked. `tempfile`, until then used only by tests, holds a zip that is inside a zip. Added on 22 December 2026 (decision 38, section 3.20). |
| Earlier versions of a note | `flate2` 1.1.11, `similar` 2.7.0 | MIT or Apache-2.0; Apache-2.0. For section 3.25: gzip, and which lines differ. Both are already in the lock file at these versions, `flate2` through `zip` among others and `similar` through GPUI Kit, so they became direct dependencies of `core` and no crate arrived. `gix` 0.91.0, `git2` 0.22.0 and `rusqlite` 0.44.0 were looked at and not taken; the section says why. |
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
| The command and the terminal version | `clap` 4.6.10, `clap_complete` 4.6.12 and `ratatui` 0.30.2 over `crossterm` 0.29.0 | MIT or Apache-2.0, and MIT for the last two. For `crates/cli` alone, pinned exactly. `ratatui` has its default features off and its `crossterm` backend and layout cache on. Notes are read with `pulldown-cmark`, as `core` reads them. No Tokio: one thread reads and writes, and one draws. The crates the three programs are built from went from 540 to 587, all of them under licences on the list. |
| Another program's configuration | `serde_json` 1.0.157, already in use, with its `preserve_order` feature turned on in milestone 7 | MIT or Apache-2.0. With the feature, a JSON object keeps its keys in the order they were read, so that Claude Desktop's configuration file is written back with its entries where they were (section 5.7). It uses `indexmap`, which was already in the lock file. The settings file is unaffected: it is written from a struct. |
| Adding an image by its address | `NSURLSession`, through `objc2-foundation` 0.3.2, with `block2` 0.6.2 and `objc2` 0.6.5 | Zlib, Apache-2.0 or MIT (`objc2-foundation`), MIT (`block2`, `objc2`). Built in milestone 6. All three were already direct dependencies or in the lock file; `core` gained `objc2` and `block2` as direct dependencies for macOS, pinned at the locked versions, and no crate arrived. The system's loader was chosen over an HTTP crate such as `ureq` or `reqwest` because it adds nothing to the tree, uses the certificates and proxies macOS is set up with, and keeps Tokio out of `core`. The session is an ephemeral one. |
| Maths | `ratex-parser`, `ratex-layout`, `ratex-types`, `ratex-font` and `ratex-katex-fonts` 0.1.16, and `ttf-parser` 0.25.1 | MIT, and MIT or Apache-2.0 for the last; the fonts are under the SIL Open Font License 1.1, whose text is in the third-party notices. Behind `core`'s `maths` feature, which `crates/web` leaves off |
| HTML export | A writer of our own in `core::export`, over `pulldown-cmark` | Built in milestone 6, with no new dependency. The page has to carry its images and diagrams inside it, turn links to notes into text and colour code with the app's highlighter, so it is written directly from the parser's events and not with the parser's own HTML output. The highlighter is the app's (GPUI Kit's Tree-sitter one), handed to `core` behind a small trait so that `core` still does not depend on GPUI. |
| PDF export | The exported HTML printed to a file by an off-screen `WKWebView`, through `objc2-web-kit` 0.3.2; then CoreGraphics for the paper colour | `objc2-web-kit` is Zlib, Apache-2.0 or MIT, and is the one crate milestone 6 added to the lock file. It is pinned exactly, with its default features off and only the web view, its configuration and its print operation turned on. WebKit, AppKit and CoreGraphics are part of macOS; nothing here needs Xcode. As built: the page is loaded with JavaScript off, and the view's print operation (`printOperationWithPrintInfo:`) is run with the save-to-file disposition and no panels, which is what cuts the note into pages of the paper's size; WebKit's "make a PDF of this view" gives one page as tall as the note. WebKit paints nothing in a printed page's margins, so `core::paper` then makes the finished file from the printed one: each page filled with the sheet colour from edge to edge, the printed page drawn over it, and the links written again. That step calls CoreGraphics and CoreFoundation directly, through declarations of our own, so it adds no crate. WebKit lays a printed page out at the paper's width whatever scale the print settings ask for, so the scale that fits the measure to the paper is in the page's own print style sheet. |
| A still from a video | macOS's own AVFoundation, through `objc2-av-foundation` and `objc2-core-media` 0.3.2 | Zlib, Apache-2.0 or MIT, from the same project as `objc2-app-kit`, pinned exactly, with only what makes a still turned on. They brought `objc2-core-audio` and `objc2-core-audio-types` into the lock file, under the same licences. Added on 23 December 2026 (decision 49) |
| First page of a PDF, and HEIC and AVIF photos | macOS's own CoreGraphics and ImageIO, through `objc2-core-graphics`, `objc2-core-foundation` and `objc2-image-io` 0.3.2 | Zlib, Apache-2.0 or MIT, pinned exactly. The first two were locked already; `objc2-image-io` was added for this. Drawn off the main thread, in `crates/app/src/preview.rs`, and never written to disk |
| The text of PDFs and pictures | macOS's own PDFKit and Vision, through `objc2-pdf-kit` and `objc2-vision` 0.3.2 | Zlib, Apache-2.0 or MIT, from the same project as `objc2-app-kit`, pinned exactly, with only what reads text turned on. They are the two crates it added to the lock file. Added on 25 December 2026 (decision 71), in `core::file_text` |
| Animated images | `image` 0.25.10 and `flate2` 1.1.11 in the app, over GPUI's own decoders | MIT or Apache-2.0. Both were locked already, `image` through GPUI. `image` is the type GPUI takes pixels in, and reads the animated PNG, which GPUI does not. `flate2` keeps the frames small. Section 3.27, added on 23 December 2026 |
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
3. **Inline** (milestone 9, on the switch since 21 December 2026). Bear-style: headings at their real size, syntax characters hidden except in the block being edited, images and checkboxes drawn in place. `Editor` cannot do this (its display map hides whole rows only, and every row is one height). Both open-source GPUI apps that format markdown as you type, Quiet.md and Velotype, built their own editor on GPUI's text layout: about 42,000 and 35,000 lines, tests excluded. Milestone 0 found a shorter route. GPUI Kit has a public module, `gpui_kit::base::text::editor_host`, that renders the same block tree as `TextView` for an editor that lives outside the library and returns the geometry of each piece of text; caret, selection, input method and undo are then ours, and layout and painting are not. On that route the estimate is 6,000 to 10,000 lines plus 2,500 to 4,000 of tests, against 25,000 to 35,000 from scratch. Two choices keep it small: the markdown source stays the document, so nothing is serialised and the author's formatting cannot be lost; and syntax is revealed for the whole block the caret is in, not for a span. The module is new and no application was found that uses it, so the milestone starts by proving one paragraph end to end (typing, caret, selection, input method) before the rest is committed. The proof was made on 20 December 2026 and held, and the style was built the same day (the notes on milestone 9 at the end of section 6). As built, it is a second front end on the state of the source view's `Editor`, which stays in the tree out of sight and keeps the keyboard, so typing, undo, the clipboard, autosave and spelling are the source view's own; the inline view adds the drawing, the caret and the selection, the mouse, the moves that depend on its layout, and the place of the text for an input method. That made it smaller than the estimate, about 5,500 lines with its tests. It has one limit the source view has not: it parses the whole note again on every key, so typing in a very long note is slow (section 7). [`spikes.md`](spikes.md) has the breakdown.

The note switch offers Source, Inline and Read. Source is the default. Both editors share one buffer and undo history. The switch, View menu and palette use the same action. The app keeps the existing `editor_style` preference, and `⌘E` toggles the chosen editor and Read.

On 21 December 2026 the user asked to promote Inline and review the editor and window. [The review](inline-review.md) records the changes and remaining limitations.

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
        cli["crates/cli<br/>russmd-cli, linked as russmd"]
        core["crates/core<br/>vault, notes, index, markdown, diagrams, export, access rules"]
        app --> core
        mcp --> core
        cli --> core
    end
    web["crates/web<br/>the diagram editor on russ.md"]
    web --> core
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

A Cargo workspace. Everything that is not UI lives in `core`, so it can be tested without a window and shared by the app, the MCP server and the command:

```
russ-md/
├── Cargo.toml
├── .github/workflows/     `signed-build.yml`, started by hand, which builds, signs and notarises the app, and `release.yml`, started by a version tag, which runs it and publishes the GitHub Release and the cask (docs/development/release.md)
├── crates/
│   ├── core/              no GPUI dependency
│   │   ├── library        folder scanning: the folder tree and the note list; a note still in the cloud is listed unread (built)
│   │   ├── cloud          telling a note a sync client has not downloaded, from its flags (built)
│   │   ├── watch          file watching (built)
│   │   ├── outside        saving a markdown file from outside the notes folder, and keeping unsaved text (built)
│   │   ├── locations      cloud folder detection for the first-run choice (built)
│   │   ├── fs             atomic writes, and moving a finished file into place (built)
│   │   ├── text           byte order marks and line endings, kept as found (built)
│   │   ├── vault          saving, conflict copies, and making, renaming, moving and deleting notes and folders, a folder into another included (built)
│   │   ├── trash          the macOS Trash, for stray files and a notes folder on another disk (built)
│   │   ├── deleted        the app's own Trash: moving a note or a folder and its images in, listing, putting back, deleting one, emptying (built)
│   │   ├── stray          the temporary files a save that was cut short leaves in the notes folder: telling them, and moving them to the Trash (built)
│   │   ├── note           titles and snippets, filenames from titles (built)
│   │   ├── dates          weeks, months for the calendar, daily note names, relative dates, a clock that can be started elsewhere (built)
│   │   ├── daily          the daily note's path in the folder the settings name and its heading, making it once, adding a capture to it or to Inbox (built)
│   │   ├── shortcut       a system-wide shortcut: reading one, its glyphs, which are allowed (built)
│   │   ├── draft          the capture panel's unsent text, kept beside the settings (built)
│   │   ├── theme, colour  the list of themes, bundled and from the themes folder, the nine colours and the derived set (built)
│   │   ├── theme_file     a theme as a JSON file of nine colours (built)
│   │   ├── themes/        the thirteen bundled themes, one file each, compiled in
│   │   ├── markdown       the scan behind the edit view's styles, which ranges are prose, and which lines are code or front matter (built)
│   │   ├── formatting     what `⌘L`, `⌘B`, `⌘I`, Strikethrough, Code and Link change in the source (built)
│   │   ├── table          milestone 13: the table and cell at the caret, the Table commands, a pasted or converted table, Tidy Table (built)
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
│   │   ├── file_text      what the PDFs and pictures in the notes say: which to read, having macOS read them, keeping it in the caches (built; not used yet, section 3.34)
│   │   ├── export         a note as one self-contained web page, which is also what a PDF is printed from (built)
│   │   ├── paper          a printed PDF given the theme's paper colour on every page, with its links kept (built)
│   │   ├── access         what an assistant may reach: the three levels, the notes-folder boundary, private folders (built)
│   │   ├── passage        a note's text as an assistant works on it: its version, lines, sections, tasks, adding and exact replacement (built)
│   │   ├── assistant      the assistant's folder, the instructions note and its starting text, the name an entry is signed with (built)
│   │   ├── address        reading and writing `russmd://` addresses (built)
│   │   ├── link           milestone 17: a saved web page's file, read, written and changed one field at a time, and found by the text of its page (built)
│   │   ├── due            the day a todo is due: reading it, changing it, and days typed as words (built)
│   │   ├── template       notes and daily notes begun from a template, and the ready-made ones (built)
│   │   ├── activity       the list of changes assistants have made, kept beside the settings (built)
│   │   ├── clients        Claude Desktop and Claude Code: where each keeps its configuration, the change Connect makes, the copy kept, the snippet (built)
│   │   ├── layout         the window's frame, the column widths and their limits, which columns are on show: `window.json` (built)
│   │   ├── pins           the pinned notes of each notes folder, and what a move, a rename and the Trash do to them: `pins.json` (built)
│   │   ├── folders        the icon, its colour and the description of each folder, and what a move, a rename and the Trash do to them: `folders.json` (built)
│   │   ├── folder_icons   the names of the icons a folder can have, and searching them (built)
│   │   ├── flipbook       the frames of an SVG that steps from one to the next, and how long each lasts (built)
│   │   ├── overview       a note's headings, figures and the rows of its map (built)
│   │   ├── explore        the notes and the links between them, and a place for each on the map (built)
│   │   ├── history        earlier versions of a note: keeping, listing, reading, following a move, clearing out by age (section 3.25)
│   │   ├── compare        which lines and words differ between two texts
│   │   ├── compared       those lines as the diff and the comparison draw them
│   │   ├── timeline       the rows of the History tab: versions, assistants' changes and dates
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
│   ├── cli/               the `russmd-cli` program, which the cask links as `russmd`: `core` plus clap and Ratatui, no GPUI and no Tokio
│   │   ├── main           the command line, and whether to run a command or the terminal version
│   │   ├── args           what the command line can say
│   │   ├── notes          the one place the notes folder is read and written, as the user
│   │   ├── commands       what each command does
│   │   ├── print          what the commands print, as text and as JSON
│   │   ├── look           the theme as a terminal can show it, or the terminal's own colours
│   │   ├── render         a note drawn as lines of styled text
│   │   ├── tui            the terminal version: its loop and the thread that reads and writes
│   │   │   ├── app        its state, and what each key does
│   │   │   ├── draw       its pages
│   │   │   └── input      a line being typed
│   │   └── tests/commands the built program run as a script runs it
│   └── app/               GPUI
│       ├── main           start-up (built)
│       ├── menu_bar       the menu bar's menus, renamed as what they show or hide changes, and what is put right in them through AppKit (built)
│       ├── layout         the window's layout in use, saved a moment after it changes (built)
│       ├── pins           the pinned notes in use, saved the same way (built)
│       ├── folders        the folders' icons and descriptions in use, saved the same way (built)
│       ├── main_window    the one main window: showing it, bringing it back, closing it (built)
│       ├── inline_proof   milestone 9's proof: one editable paragraph in a window of its own, in `driver` builds only (built)
│       ├── actions        every named action and its key binding, and the handlers of those that change the app as a whole (built)
│       ├── session        the settings in use and the options for one run; saves each change (built)
│       ├── shell          first run or the workspace (built)
│       ├── film           images that play in a note: reading their frames, and showing one after another (built)
│       ├── first_run      the folder choice (built)
│       ├── folder_choice  the rows of that choice, shared with Settings (built)
│       ├── workspace      the three-column window; the sidebar and note list are in it for now (built)
│       │   ├── calendar   the month calendar's popover, and the foot of the sidebar (built)
│       │   ├── columns    the widths of the sidebar and the note list, their dividers, hiding them, focus mode (built)
│       │   ├── pinning    the pinned group in the note list, pinning and unpinning, pins following a move (built)
│       │   ├── formatting `⌘L`, `⌘B`, `⌘I`, Strikethrough, Code and Link in the editor (built)
│       │   ├── cloud      reading the folder without fetching it, and fetching a note when it is opened (built)
│       │   ├── daily      today's note, the days either side, the date controls, midnight, a capture into the open note (built)
│       │   ├── editing    the open note: styles, autosave, title renames, outside changes, conflicts, spelling (built)
│       │   ├── inline     the inline style: the note drawn block by block, the caret, the selection and the mouse, the link popover, the formatting bar, the list after `[[`, the text's place for an input method (built)
│       │   ├── reading    the rendered note on the sheet: making it off the main thread, ticks, links, the enlarged diagram, Edit on drawn code (built)
│       │   ├── organise   new, move, rename, duplicate and Trash for notes and folders, and their context menus (built)
│       │   ├── filing     the queue those jobs run in, and undo and redo (built)
│       │   ├── picking    several notes selected at once (built)
│       │   ├── sorting    the order of the note list and its menu (built)
│       │   ├── header     the path above the note and the button for its menu (built)
│       │   ├── trashed    the Trash row, its list, an item on the sheet, Put Back, Delete Now and Empty Trash (built)
│       │   ├── palette    the `⌘K` palette: notes and commands (built)
│       │   ├── search     full-text search in the note list's column (built)
│       │   ├── finding    find in note, in both views, and going to a line or a heading of a note (built)
│       │   ├── explore    the Explore page: its map, the inspector, and what note info draws its links with (built)
│       │   ├── linking    wiki links in the window: what is offered after `[[`, following, making, rewriting on a rename (built)
│       │   ├── alone      the workspace of a note's own window, and what the main window shows in the note's place (built)
│       │   ├── asked      what an address or an opened file asks of the window, sharing, and copying a note's address (built)
│       │   ├── outside    the window of a markdown file from outside the notes folder (built)
│       │   ├── images     pasting, dropping and adding an image by its address, and the address bar (built)
│       │   ├── updating   the update row at the foot of the sidebar (built)
│       │   └── exporting  the two export commands: the save panel, making the file, saying where it is; Copy on drawn code, and Save on a diagram and an image (built)
│       ├── callout        the card that says a save failed or a note changed underneath (built)
│       ├── notices        what is not about the open note: macOS notifications and the system's alert (built)
│       ├── updates        looking for, downloading and installing an update, off the main thread (built)
│       ├── update_notices what is said about an update, and where (built)
│       ├── document       the open note's file, and the work on it that runs off the main thread (built)
│       ├── menus          native context menus (built)
│       ├── spelling       the macOS spell checker behind GPUI Kit's trait (built)
│       ├── reader         the type scale, the plugins and the code title bar that the read view and the inline style share: diagrams, an image alone in its paragraph, second-level headings (built)
│       ├── code_tokens    the read view's highlighter, handed to `core` to colour code in an export (built)
│       ├── note_window    the windows with one note in them: which notes have one, opening them, and word between them and the main window (built)
│       ├── opening        `russmd://` addresses and files macOS asks the app to open (built)
│       ├── sharing        the system's Share menu (built)
│       ├── pdf            printing a page to a PDF or on paper with the system's web view (built)
│       ├── capture        the floating capture panel, and the menu bar's quick entry box, which is the same view in a second form (built)
│       ├── status_item    the menu bar icon and its menu, made with AppKit's `NSStatusItem` (built)
│       ├── dock_icon      the running app's Dock icon: the notebook in the accent chosen, light or dark (built)
│       ├── system         what macOS says about Reduce Transparency, Increase Contrast and Reduce Motion (built)
│       ├── motion         how long each change on screen lasts, whether it moves at all, and the tick of a ticked task (built)
│       ├── login_item     opening at login: asking macOS, registering the installed app with `SMAppService` (built)
│       ├── assets         the app's own icons, compiled in (built)
│       ├── hotkeys        the system-wide shortcuts: registering them, and saying when one is taken (built)
│       ├── ai_access      what the AI access pane shows and does: the clients' state, the change waiting to be confirmed, the activity list (built)
│       ├── settings_window  the Settings window: General, Appearance, Editor, Shortcuts, Notes folder and AI access (built)
│       ├── about_window   the About window: the website's notebook and word mark, the version, the link to russ.md (built)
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
- `scripts/sample-notes.sh` writes a sample notes folder under `target/`. The app takes `--notes`, `--data-dir`, `--theme`, `--glass`, `--settings` (open the Settings window at launch) and `--about` (open the About window at launch, added with that window) for a single run. `--increase-contrast`, from milestone 8, draws a run as macOS Increase Contrast has it without the system setting being touched. Two more arrived in milestone 4. `--now 2026-12-19T23:59:40` starts the app's clock at that moment and lets it run on from there, which is how midnight is tried without waiting for it. `--clients-home <folder>`, from milestone 7, names a folder that stands in for the home folder when the app looks for AI assistants (section 3.12). `--no-hotkeys` leaves the system-wide shortcuts unregistered for that run, so a test build does not take them from the installed app or from another copy. A driver cannot press a system-wide key, so a driver build also binds `⌃⌥Space` and `⌃⌥T` inside the app to the same two actions, and `⌃⌥⇧W` to closing the main window and opening the capture panel two seconds later. A development build keeps its settings in a folder of its own and refuses the installed app's (section 3.12), so it never touches real notes or the real settings file. The first-run choice is tried with `HOME` pointed at a folder under `target/`. Nor can a driver click in the menu bar, so three more keys stand in for the icon: `⌃⌥⇧M` presses the real icon through the object that hears its clicks, `⌃⌥⇧Q` sends the action a click ends in, and `⌃⌥⇧N` prints the icon's menu for its entries to be picked like any other printed menu's. Milestone 6 added three more stand-ins, because a driver has no clipboard, cannot drag a file in from Finder and cannot answer a save panel: `⌃⌥⇧V` hands the editor's paste the image in the file named by `RUSSMD_DRIVER_PASTE`, as the clipboard would, without touching the real clipboard (milestone 13 made a file ending `.tsv` or `.txt` go as text, as a spreadsheet's cells would); `⌃⌥⇧D` drops the files named by `RUSSMD_DRIVER_DROP`, separated as a `PATH` is; and with `RUSSMD_DRIVER_EXPORT_DIR` set an export is saved into that folder under the note's name with no panel. All three are compiled only with the `driver` feature. A driver run keeps the app from becoming the active app unless `GPUI_KIT_DRIVER_FOREGROUND` is set, so it does not take the keyboard from whoever is using the Mac, though its windows are on their screen.
- A file cannot be made "not downloaded" by hand, and a test build is never pointed at a sync client's folder, so `core`'s scan takes the question as a function and its tests answer it themselves. A `driver` build of the app can be told the same way, from milestone 8: `RUSSMD_DRIVER_CLOUD` names note files, separated by `:`, to treat as not downloaded; `RUSSMD_DRIVER_CLOUD_DELAY` is how many milliseconds one takes to arrive when it is opened; and a note also named in `RUSSMD_DRIVER_CLOUD_FAIL` does not arrive. That code is compiled only with the `driver` feature.
- Two more stand-ins came with the settings of milestone 8, both compiled only with the `driver` feature. Opening at login can only really be changed by the installed, signed app, so `RUSSMD_DRIVER_LOGIN`, set to `off`, `on`, `approval`, `refuse` or `translocated` (the last added with milestone 9), stands in for what macOS would say, and the row in Settings can be seen in each state without registering anything. With `RUSSMD_DRIVER_NO_FINDER` set, the button that opens the themes folder makes the folder and says on standard error which folder it would open, and puts no Finder window on the desktop. A third came with Settings → Terminal: `RUSSMD_DRIVER_COMMAND` names a folder whose `homebrew` and `local` stand in for `/opt/homebrew/bin` and `/usr/local/bin`, and with it macOS is never asked for an administrator.
- `⌘O` shows the system's panel, which the driver cannot answer, so a `driver` build opens the file named in `RUSSMD_DRIVER_OPEN` instead.
- Two more came with the motion of milestone 8, in `crates/app/src/motion.rs`. The driver draws a frame only when it is asked for one, so a change that lasts a tenth of a second is over before it can be looked at. `RUSSMD_DRIVER_SLOW_MOTION`, a whole number from 1 to 1000, multiplies every duration, so that the frames between the two ends of a change can be asked for; `RUSSMD_DRIVER_REDUCE_MOTION` makes the app move as it does with macOS Reduce Motion on, without the system setting being touched. A third, `RUSSMD_DRIVER_IN_FRONT`, came on 23 December 2026: the driver's window is never the one in use, where images do not play, and this takes it to be.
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
- **Editing in the drawing.** Built on 22 December 2026 (decision 47, section 3.26). `merman` gives the layout as JSON for the same request that makes the SVG. The two agree once the corner of the SVG's `viewBox` is taken off. The layout has the points a line is led through and not the curve drawn round them, so the curve is read from the SVG.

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

Read from the crate sources on 19 December 2026, and checked against LanguageTool for Desktop 3.4.2 on 20 December 2026. None of it has been tried with VoiceOver yet. The checks on 20 December used a small native test app bundled under Russ.MD's identifier, which answered LanguageTool's questions as our editor does, one gap at a time, and a driver build of Russ.MD bundled the same way, on sample notes under `target/`. The tools, runs and screenshots are in `target/ax-probe/`, which is not committed.

- **What GPUI provides.** `gpui` 0.3.0 builds an accessibility tree with AccessKit (`src/window/a11y.rs`, with an example in `examples/a11y.rs`), and `gpui_platform_macos` has the adapter that presents it to macOS. The tree is built only once an assistive client asks for it. Every element in it is named once, by the path of its element ids, and a debug build stops on a second with the same path ("Duplicate a11y node id"); an element takes a place in it when it has an id and a role, and text that answers clicks always does. Milestone 8 found two of the read view's elements sharing a path and gave them their own (the note on milestone 8d).
- **What GPUI Kit's inputs expose.** `gpui-base` 1.0.0 (`src/input/base/a11y_text.rs`) gives an input's text, caret and selection as AccessKit text runs, which the macOS adapter answers the character count, selected range and text range calls from. `Editor` is one of these inputs, so this covers the note editor.
- **What they accept.** Three actions are handled: focus, click, and set value, which replaces the whole text. Set value is offered only while the input is editable and exposes its full text.
- **Known gap 1: no positions inside a multi-line editor.** A single-line input gives the position of each character. A multi-line editor gives one run per line with no character positions, because its layout covers only the visible, wrapped lines. A tool that draws its own underline beneath a word needs to know where the word is. Confirmed on 20 December 2026: `AXBoundsForRange` answers a zero rectangle for every range in the editor and the capture panel. With the test app, LanguageTool read the text and asked for positions in every run, drew underlines whenever the positions were real, and drew nothing when they were zero. This alone stops the underlines once LanguageTool reaches the editor.
- **Known gap 2: long notes.** Above 1 MB a multi-line editor exposes only an excerpt of up to 4 KB around the caret, with no full value and no set value. Notes are far smaller than this, so it should not matter in practice.
- **Known gap 3: no replacing a range.** There is no handler for replacing the selected text or for setting the selection, so a tool can only correct by setting the whole value. Whether that keeps the caret, the scroll position and the undo history has to be seen. In detail: setting `AXSelectedTextRange` is accepted by AccessKit's macOS adapter and then dropped, because GPUI Kit's input handles no `SetTextSelection`; and the adapter (`accesskit_macos` 0.26.3, and the newest, 0.27.3) does not offer a settable `AXSelectedText`, which Apple's header lists as required of every editable text element.
- **Gap 4, found on 20 December 2026: the focused element.** LanguageTool's first question is the application's `AXFocusedUIElement`. AppKit answers it with the window itself: GPUI's view is the first responder but not an accessibility element, so the window never asks it, and AccessKit answers only a client that asks the view. LanguageTool then has no text, and logs that it found no selection. This, not the positions, is why nothing at all happened on 20 December. It is in GPUI's window classes, and our code can fix it: `forward_window_focus` in `crates/app/src/system.rs` adds `accessibilityFocusedUIElement` to GPUI's `GPUIWindow` and `GPUIPanel` classes at launch, answering with AccessKit's focused element and otherwise with AppKit's own answer.
- **Not a gap for LanguageTool: `AXVisibleCharacterRange`.** AccessKit's adapter does not offer it, although Apple's header says a text area must. The test app drew LanguageTool's underlines with it withheld, so it is not needed for that, but the fix adds it.
- **The inline style.** The focused element is the hidden 320 by 120 editor at the top of the sheet (`workspace/inline.rs`), so its positions are those of text no one sees. With the prototype, LanguageTool lists its suggestions in the inline style but draws its underlines at the top of the sheet. The input would need its positions from our inline view, which takes a hook in GPUI Kit's input and a mapping from source to screen in our view.
- **The capture panel.** GPUI tells AccessKit whether its view has focus only when the window's key status or first responder changes. The panel opens already key, so AccessKit never hears that it has focus and gives no focused element. A fix belongs in `gpui_platform_macos` (setting the current focus state when the adapter is made), or in our code by having the key status reported again; the second was tried in the prototype, did not work, and was left out.
- **Where a fix would go.** The first and third are in GPUI Kit's input, not in our code. We can patch what we expose from our side where its API allows, or propose the change upstream. Versions stay pinned either way. Our code cannot put positions into the node the tool reads: the runs are built inside GPUI Kit's input, even though `range_to_bounds` is public.
- **The prototype, 20 December 2026.** Built first in a scratch copy of the workspace, outside the repository, with `[patch.crates-io]` pointing at patched copies of two crates. In the source style LanguageTool's underlines appeared under the right words.
- **The fix, brought in on 20 December 2026.** The user chose patched copies in the repository, kept so that GPUI Kit can still be updated: each copy in `vendor/` is the published crate with patch files from `patches/<crate>/` applied by `scripts/vendor.sh`, and nothing there is edited by hand (section 5.1, `vendor/README.md`). Five patches, each a named change with a header saying what it fixes. In `gpui-base` 1.0.0 (Apache-2.0): a multi-line input gives the runs of its laid-out lines their positions, from the previous frame's layout while it still matches the text, split into one run per visual row at soft wraps; it handles `SetTextSelection`, mapping a run and character back to the text; and it handles `ReplaceSelectedText` as one undoable edit that is saved like typing. In `accesskit_macos` 0.26.3 (MIT or Apache-2.0): `AXVisibleCharacterRange`, and a settable `AXSelectedText` sent as `ReplaceSelectedText`. In our code, `forward_window_focus` (gap 4). Checked with a driver build bundled under Russ.MD's identifier, on sample notes under `target/`, with LanguageTool 3.4.2 running: in the source style its underlines appeared under the right words, including "kickoff" on the second row of a wrapped line, and its panel listed the suggestions. Replacing "Testig" with "Testing" through `AXSelectedTextRange` and `AXSelectedText`, asked from inside the app by a test hook added to a scratch copy of the repository, changed only that word in the saved note, left the caret after it, and LanguageTool's other underlines moved with their words. With the patches, all 2,197 of `gpui-base`'s own library tests pass, two new ones among them, run in a copy outside the repository with its `test-support` feature. Whether LanguageTool sets `AXSelectedText` when a suggestion is accepted, or pastes, has not been seen; if it pastes, the `accesskit_macos` patches may not be needed. (Patches 0004 to 0007 of `gpui-base` came later and serve the inline style and the read view; `vendor/README.md` says what each does.) The patches are what would be offered upstream to GPUI Kit and AccessKit, which waits until the user asks; when a release has them, they and the copies are removed.
- **The development Mac already has LanguageTool for Desktop.** It was running during milestone 1 (its overlay windows were in the window list). The check therefore needs it switched on for Russ.MD and granted Accessibility access, which is the user's to do, and after the first try on 19 December 2026 it also needs the app to be a signed bundle (section 3.11). On 20 December 2026 it was running with Accessibility access and listed Russ.MD with "Beta support", which is its general handling for apps it has no parser of its own for. It checks an app it knows by bundle identifier: the test app under Russ.MD's identifier was checked without anything being switched on for it.

## 6. Milestones

Each milestone leaves something that runs. Sizes are relative (S, M, L), not dates.

| # | Milestone | Size | Done when |
|---|-----------|------|-----------|
| 0 | **Foundations and spikes** (done, 19 December 2026; see [`spikes.md`](spikes.md)) | S | A blank GPUI Kit window builds and runs; dependency versions pinned in `Cargo.lock`. Five throwaway spikes answer: is `Editor` good enough for prose (soft wrap, typing feel, input methods, undo, long notes)? Does `global-hotkey` work alongside GPUI's event loop, and does a floating panel behave over other apps, including full-screen ones? Does `TextView` cover strikethrough, footnotes and local images, and can a plugin replace a code block with our own element? Can `merman` draw the common Mermaid diagrams in theme colours, and which way of painting them in GPUI works? What would the inline editor take? |
| 1 | **Folder and shell** (done, 19 December 2026; notes below the table) | M | First-run folder choice with detected defaults; the main window in the chosen design direction, drawn entirely from theme colours, with the app's own light and dark themes; folder tree and note list populated from disk and kept current by the watcher; selecting a note shows its text read-only; the Settings window with its Appearance and Notes folder panes (section 3.12): changing the theme or the accent there changes the main window at once, the choice is kept across a quit and relaunch, and changing the folder switches the sidebar and note list. |
| 2 | **Writing** (built, 19 December 2026; the LanguageTool check did not work with the bare program, nor on 20 December with the signed 0.0.2; the cause and the fix are in section 5.8, and with the signed 0.0.3 the same day the user reported that it works in the source editor; notes below the table) | L | Editing with styled source; autosave with atomic writes; new, delete (to Trash), move; folder create, rename, delete; title-to-filename renaming; reload and conflict handling for outside changes; spell checking with the macOS checker in the editor (section 3.11), prose only, with guesses, Learn and Ignore in the context menu. Checked by hand, with LanguageTool for Desktop switched on and granted Accessibility access by the user: do its underlines appear in the editor, and does accepting a correction change the text? The result is recorded whichever way it goes. The same two checks are made for the capture panel when it exists and there is a signed app to make them with. |
| 3 | **Reading** (built, 19 December 2026; notes below the table) | M | `⌘E` toggle; full rendering including tables and highlighted code; clickable checkboxes; images displayed; links open; Mermaid diagrams drawn in theme colours, with the error state and the enlarged view. |
| 4 | **Daily note and capture** (built, 19 December 2026; a physical key press from another app and the panel over a full-screen app are still to be tried by a person; the menu bar icon was added to it the same day and built, with a real click on it still to be tried by a person; notes below the table) | M | Today's note on launch; day navigation; global hotkeys; the capture panel appending to today or saving to Inbox; the app staying alive with no window; spell checking in the capture panel; the menu bar icon, its quick entry box and its menu (decision 27). The LanguageTool check for the panel waits, with the editor's, for the signed app in milestone 8. |
| 5 | **Search and links** (built, 19 December 2026; a `⌘` click on a link in the edit view is still to be tried by a person; notes below the table) | M | `⌘K` palette; full-text search; find in note; wiki links with completion, follow, create-on-follow, and rewriting on rename. |
| 6 | **Images and export** (built, 19 December 2026; a paste from the real clipboard, a drag from Finder, the save panel and the new menu items are still to be tried by a person; notes below the table) | M | Paste and drop images into `assets/`; adding an image by URL, which downloads it into `assets/` (decision 26); links fixed when notes move; HTML export; PDF export; diagrams included in both. |
| 7 | **AI access** (built, 19 December 2026; since tried by the user from a real Claude Desktop and a real Claude Code; the real clipboard is still to be tried; notes below the table) | M | `russmd-mcp` built from `core` with the tools in section 3.10 and the three access levels; private folders; the `AI/` folder and instructions note; the AI access pane with Connect for Claude Desktop and Claude Code and a snippet for other clients; the activity list; protocol tests passing; checked by hand from Claude Desktop and Claude Code against a sample folder. |
| 8 | **Polish and release** (the window features, "8a", built 20 December 2026: the calendar and the Settings row, moving a folder, the pinned group, resizing and collapsing with focus mode, `⌘L`, `⌘B` and `⌘I`, notes still in the cloud, and the window's layout. The cloud state has not been run against a real sync service, and the pinned group's drawing has not been seen by the user. The settings and themes, "8c", built the same day: the editor's font, size and line width, the daily folder's name, reopening the last note, opening at login, the thirteen bundled themes and themes from files. Opening at login has not been registered for real, which needs the signed app, and the update check was left unbuilt as an open question. The first bundle, "8b", built the same day: `Russ.MD.app` assembled by scripts with `russmd-mcp` inside it, an `.icns` icon, the checks on GitHub, and a workflow started by hand that signs and notarises. Its signed half ran once the user had added the secrets, so the signed app exists and the checks that wait for it are the user's to make. The checks workflow was removed the same day at the user's request; the checks run on this Mac. The polish, "8d", built the same day: Increase Contrast, the typography pass, the motion of the switch and of a tick, the stray temporary files, the cost of the shaders, the menus, names and roles for assistive software, and the cause of the "Duplicate a11y node id" stop. The menus have not been seen on screen and nothing has been heard through VoiceOver; both are the user's, with steps in the note on 8d. What is left of this row is the release, "8e", prepared on 20 December 2026 up to its tag, whose pushing is the user's, the Icon Composer file, the checks that wait for the signed app, and the update check if one is wanted) | L | Typography pass against section 4 and the design document; the full bundled theme set, which the theme picker lists as it is added; the Settings panes still to come that no earlier milestone has built (section 3.12); menus; app icon; launch at login; a signed, notarised `Russ.MD.app` in a disk image, with `russmd-mcp` signed inside it, built by a GitHub Actions workflow and installed through a Homebrew cask (decision 29); the LanguageTool check from milestone 2 repeated by the user with that signed app, in the editor and the capture panel, and its result recorded; an update check. Also handed to this milestone by other sections: removing stray temporary files of the app's at start-up (section 7), the motion of the edit and read switch and of a tick (the design document, section 9), measuring what compiling shaders at launch costs (section 7), and finding the "Duplicate a11y node id" stop with VoiceOver running (the note on milestone 4). The month calendar at the foot of the sidebar, under the Calendar row whose click expands and minimises it (decision 28), put here by the user on 19 December 2026, and the Settings row under it (decision 30), asked for on 20 December. Given to this milestone by the user the same day, having been described in this plan with no milestone to build them: moving a folder; a pinned group at the top of the note list, drawn before it is built; resizing and collapsing the sidebar and the note list, with focus mode; `⌘L`, `⌘B` and `⌘I` in the editor; showing a note a sync client has not downloaded yet; Increase Contrast; and remembering the window's layout. The MIT licence and the README, once listed here, are already in the repository. |
| 9 | **Inline editor option** (built 20 December 2026: the Editor style setting, the inline view on the source editor's own state, links with a popover, the formatting bar, and the code title bar and Save in both views; the inline view and the read view made to match the same day, at the user's asking. Checked in both themes with the test driver; a real input method, a real paste and drag, the save panel, VoiceOver and the writing tools are left to a person, and typing in a very long note is slow) | L | The experimental inline style from section 5.2, selectable in Settings. Starts with a proof of one paragraph on GPUI Kit's `editor_host`, which was made on 20 December 2026 and held (the notes at the end of this section). |
| 10 | **Tags** (built 20 December 2026, asked for by the user that day: "also make the tags work better", and "Tags in notes, Bear-style" when given the choice; decision 31; notes below the table) | M | `#tag` and nested `#parent/child` in a note's text, and tags in its front matter, read without the note being changed; a tag drawn as a chip, the same in the read view and the inline style, and tinted in the source style; a Tags list in the sidebar as a tree, where a click, or a click on a chip, lists the tag's notes; `#tag` in the search; tags in the palette; `list_tags` and `#tag` in `search_notes` for assistants, without the private folders; nothing written to the notes folder, and the tags read off the main thread with the index. |
| 11 | **Todos** (built 20 December 2026, asked for by the user that day; decision 33; notes below the table) | M | A `## Todo` section in new daily notes; a Todo row and page listing every task in every note, grouped by note, with completed ones shown or hidden; ticking written back; a todo added to today's note from the page, from a system-wide shortcut and from the menu bar box. |
| 12 | **Updates** (built 20 December 2026, asked for by the user that day; decision 34; notes below the table) | M | Looking for the latest GitHub Release when the app opens, daily and on request; a copy installed by hand downloads it, checks it and replaces itself, then restarts; a copy Homebrew installed is given the `brew` command; one callout in the main window and a group in Settings → General. |
| 13 | **Tables in the text** (planned 20 December 2026 and built 21 December 2026, asked for by the user; section 3.16; notes below the table) | M | In the source and inline styles, `⇥`, `⇧⇥` and `↩` move through a table and add rows; Insert Table; a Table submenu that adds, deletes, moves and aligns rows and columns; a paste from a spreadsheet becomes a table; Convert to Table; Tidy Table. The text logic in `core`, tested against sample tables. |
| 14 | **A grid in the inline style** (planned 20 December 2026 and built 21 December 2026, asked for by the user; section 3.16; notes below the table) | L | In the inline style a table stays drawn as a grid while it is edited, with a caret in a cell and the commands of milestone 13 working on it. |
| 15 | **Diagrams in the inline style** (built 22 December 2026, asked for by the user that day; decision 47; section 3.26) | L | A diagram stays drawn while it is edited. In flowcharts, sequence, state, class and entity relationship diagrams and mind maps, each part can be selected, written on, joined, added, changed and removed; every other kind has its source with the drawing under it as it is typed; Insert Diagram. The reading and the edits in `core`, tested against a sample of each kind. |
| 16 | **The command and the terminal** (built 24 December 2026, asked for by the user that day; decision 52; section 3.30; notes below the table) | M | `russmd` adds to the notes and reads them from a shell, and with nothing after it opens a version of the app that runs in a terminal. |
| 17 | **Links** (built 25 December 2026, asked for by the user that day; decision 56; section 3.31; its parts are below the table) | L | A Links row and page of saved web pages, each a markdown file; collections that can be made, named, given an icon, nested and removed, shown along the top or in the sidebar; details edited in fields; links added by a paste, the `+`, `⌃⌥L`, the menu bar box, a bookmark in a browser and Save to Links on a card in a note; tags shared with notes; links kept out of every list of notes. |
| 18 | **Due dates, templates and small gaps** (built 25 December 2026, asked for by the user that day; decisions 58 to 60; notes below the table) | M | A day on a todo, and the Todo page in order of days; notes and daily notes made from templates, with a pane in Settings; find and replace; tags offered; saved pages searched; a Help menu; two tools for assistants. |
| 19 | **Reminders, repeating todos and maths** (built 25 December 2026, asked for by the user that day; decisions 61 to 63; notes below the table) | M | A time and a repeat on a todo, reminders in the app's notifications and a Todos pane; formulas drawn in Inline, Read and exports. Search by meaning written up, not built. |
| 20 | **Finishing off todos, a more forgiving search, and three small gaps** (built 25 December 2026, asked for by the user that day; decisions 64 to 66; notes below the table) | M | Reminders put off or ahead of time, and the Todo page as a calendar; other forms of a word and slips in search; tags from a menu, a template for a folder, and formulas in second-level headings. |
| 21 | **Six gaps** (built 25 December 2026, asked for by the user that day; decisions 67 and 68; notes below the table) | L | Quick capture on the screen in use; the Todo calendar by week, and todos with no day dragged on to it; importing links; saved searches; a note inside a note; folding headings. |
| 22 | **Text in PDFs and pictures** (planned 25 December 2026, asked for by the user that day; parts 22a, 22b and 22c built, the last not; decision 71; section 3.34; its parts are below the table) | M | A note found by the words in the PDFs and pictures it shows, read by macOS on this Mac, in the app, `russmd search` and `search_notes`. |
| 23 | **Mac interface refresh** ([parts 23a to 23k](pro.md), decision 75) | L | Built through 23k. See the linked verification record for outstanding checks. |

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

- **LanguageTool for Desktop: checked by the user on 19 December 2026 with the bare program from `cargo run --release`, and it did not work.** Which of the outcomes listed below was seen was not said. The user's view is that the check needs a proper signed app, so this result is not taken as an answer about the Accessibility route: it shows only that an unbundled, unsigned program is not a fair test. The check is to be repeated once the app is bundled and signed, which is milestone 8, and the result goes here whichever way it comes out. No bundle was built and no signing was changed to try it sooner. Repeated by the user with the signed 0.0.2 on 20 December 2026, it did not work either, and the cause was in what the editor exposes; the fix is in section 5.8, and with it LanguageTool works in the source style.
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
- The panel opens on the main display. Opening it on the display the pointer is on was not built. (Built on 25 December 2026, decision 67.)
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
- The icon is drawn from the mark's own file at 18 points, not from a second drawing made for the menu bar. Since 20 December 2026 the mark itself is drawn for that size (the note on the icon, after milestone 8e).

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
- Undo. Since 22 December 2026 there is a command that takes a rename or a move back (section 3.5). What follows is how it was until then. A rename's rewrites in other notes are on no undo stack: `⌘Z` in the open note does not reach them, and there is no command that takes a rename back. Renaming or moving the note back rewrites them back, which was seen to restore every file exactly. In the open note the rewrite is made through the editor, as typing is; what `⌘Z` does to it there was not tried.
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
- What an exported page leaves out: front matter, links to other notes (they become plain text), HTML that does more than lay out or mark text (shown as typed), and anything from the network. An embedded image is at most 20 MB.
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

When it was built it had not been tried from a real Claude Desktop or a real Claude Code. That check was the user's to make, because making it changes their own configuration, and they have since made it ("Tried with the installed app", below). The steps are at the end of this note.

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

- Built (the calendar has moved since: decision 37): the Calendar row at the foot of the sidebar with its month calendar, and the Settings row under it (decisions 28 and 30; section 3.2); moving a folder by dragging it or from its menu (section 3.1); the pinned group at the top of the note list (section 3.1; the design document, section 7.2); resizing and collapsing the sidebar and the note list, and focus mode (sections 3.1 and 3.9; the design document, section 3); `⌘L`, `⌘B` and `⌘I` in the editor (section 3.7); a note still in the cloud shown as such and fetched when opened (section 3.6; the design document, section 8); and the window's layout remembered (section 3.4). Those sections say how each behaves.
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
- **Not built: the update check.** Whether the app needs a notice of its own beside `brew upgrade` is an open question for the user (section 10; decision 29), so nothing was built and Settings has no row for it. The user answered it later that day, and it was built as milestone 12 (decision 34).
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
- About Russ.MD opens the panel macOS provides, which reads the name, the version, the icon and the copyright from the bundle. The app draws no About window of its own. (Replaced the same day, at the user's request, by an About window of the app's own; section 3.9.)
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
2. The menus. Open each in turn and compare it with section 3.9. In the app menu, About should open the About window with the notebook, the word mark and a link to russ.md, and Services should fill when it is opened. In View, choose Enter Full Screen (`⌃⌘F`): the item should then read Exit Full Screen. In Window, try Minimise (`⌘M`) and Zoom, and check the window is listed once. With the main window closed (`⌘W`), Window should offer Russ.MD to bring it back. Go → Follow Link should show `⌥↩`, and View → Make Text Bigger `⌘+`.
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

- **Long notes.** As of 21 December 2026 Inline prepares large notes in the background when opening them. While typing it updates the source block and offsets immediately, checks the full Markdown in the background and reuses measured heights for distant blocks. Ordinary single-line edits reuse the other lines’ styles and spelling. Simple task lists update independently. The [review](inline-review.md) records timings and cases that still need a full parse.
- The caret blinks briefly while idle unless Reduce Motion is on.
- The formatting bar and the link popover are in the inline style only. The kit's read view gives no place to hang a popover on a link.
- Clicks use parser positions where available. Custom content without source spans still uses alignment.
- Inline and Read preserve soft breaks and blank rows between top-level blocks. Inline gives each of these rows a caret position.
- Save is offered only for an image alone in its paragraph that is a file in the notes folder. On a small diagram the button covers part of it. A saved diagram is in the colours of the theme in use.
- A code block that shows its markdown has no title bar.
- Footnote marks and return links use the reader’s numbered targets. Inline keeps the definitions where they are written.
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

1. Write the sample folder and start the app: `scripts/sample-notes.sh`, then `cargo run --release -p russmd-app -- --notes target/sample-notes --data-dir target/sample-data --clients-home target/sample-home --no-hotkeys`. Choose Inline on the note switch, and open Kitchen sink.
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
- A link reference definition and an HTML comment show their markdown in the inline view and nothing in the read view: the inline view must show what it edits. HTML that is tags and nothing else, such as the `<div align="center">` and `</div>` round many a README's heading, is different: it draws nothing in either view, and shows its markdown in the inline view only while the caret is in it. A note opens with the caret on the blank line after any such tags at its top (and after blocks of HTML alone, such as a logo), so that none of them shows as markup on opening. A picture inside an HTML block with `align` is centred or set right as a browser would (patch `0010` in `patches/gpui-base`).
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

- Renaming or removing a tag across notes. A tag in a note's front matter could not be changed, since front matter was never modified, so a rename would have left a tag half renamed. Built later, with that one exception (decision 46).
- Offering tags as one is typed after `#`, as `[[` offers notes, and a command to add a tag. A tag is added by typing it.
- An exported page showed a tag as it is written, not as a chip, until 22 December 2026.
- The sidebar does not scroll to a tag's row when a chip selects it: in a short window the row can be below the foot until the sidebar is scrolled.

**Milestone 11 as built: todos.** Asked for by the user on 20 December 2026 (decision 33, with their words and their choices). What a todo is, and what is built, is in section 3.14. It was checked with tests and by running a `driver` build against a sample folder under `target/`, written by `scripts/sample-notes.sh`, reading the screenshots and the files on disk.

- In Paper Light the Todo row sat under Inbox with its count, and the page listed today's note first, then the other notes. Adding "Book the meeting room" from the field put `## Todo` and the item under the title of that day's note, which had no section. Ticking "Export it as a PDF" in Kitchen sink wrote `[x]` into the file. "Show completed" showed the done ones struck through and was saved in the settings.
- `⌃⌥A`, sent by the driver, opened the one-line box; "Call the plumber" and `↩` added it to the section, then at the end of the list, and closed the box. Once the user asked for new todos at the top, "Pay the window cleaner" went in first in the list, through the editor with the note open. That check found that the box, opened again with text it had kept, put the caret before that text, so what was typed went in front of it; the caret now goes after it, and "Fix-the" kept and "-gate" typed became "Fix-the-gate". The menu bar box was opened by the driver at its new width, 460, with its three choices on one line; with Todo chosen the title was drawn at 40%, the footer read "⌘↩ Add to today’s todos", and two lines became two todos.
- With today's note open in the editor, "Water the plants" was typed into the editor at the end of its Todo section and saved, with no conflict copy.
- In Paper Dark the page, the row and the Shortcuts pane with its third row were seen.
- `core` has tests for the section's recognition, the insertion in each case (a list, an empty section, no section, a title, front matter, a file with no final line break, other line endings), the typed lines, the ticking, the grouping and the order; the app's and the MCP server's tests were changed for the new daily note.

Settled while building it, without asking:

- A todo was added at the end of the section's list at first, so the list read in the order the todos were added. The user asked the same day for the top instead ("put new todos at the top of the list"), and that is how it is built now: the newest is first.
- The page lists every task in every note, not only those under a Todo section, as the user's choice described.
- The shortcut's box keeps unsent text only until the app quits, not in a file as the capture panel does; it holds one line.
- The menu bar box was widened from 420 to 460 so that its three choices fit on one line.
- The sidebar's count is of open todos.

Left, and why:

- A real `⌃⌥A` pressed in another app, and a real click on the menu bar icon, could not be made by the test driver, as with milestone 4; the steps there apply.
- An MCP tool that adds a todo: not asked for. `append_to_daily` adds text, `set_task` ticks.
- The Todo page and row are not drawn in the mockup; the design document, section 7.14, is their specification.

**Milestone 12 as built: updates.** Asked for by the user on 20 December 2026 (decision 34, with their words and their choice). What is built is in section 3.15. The work is in `core` (`update.rs`) and the app (`updates.rs`, the callout in `workspace/updating.rs`, and the Updates group in Settings). It was checked:

- With tests in `core` against temporary folders and servers on this Mac: versions, GitHub's answer, the checksum file, how the install is told apart (a cask's `Caskroom` folder, a translocated copy, a program outside a bundle), the swap, a folder that cannot be written to, a disk image whose app is the wrong version or unsigned, a file that is not a disk image, a download that matches its checksum and one that does not.
- With two tests run by hand: one installs the signed and notarised image from the signed workflow over a copy of its own app, and one finds the real latest release on GitHub (0.0.3), downloads its 36 MB image, checks it against its `.sha256`, mounts it, passes the version, signature, team and Gatekeeper checks, and swaps it in, all under a temporary folder. No mount was left behind.
- By running a `driver` build with `RUSSMD_DRIVER_UPDATE` standing in for GitHub: in Paper Light the callout that a release is out, Install Update, the download's progress and the installed callout with Restart, and the Updates group in Settings; in Paper Dark the Homebrew callout and group with Copy Command, and a check that failed, quiet when the app looked by itself and said in the callout and in Settings after Check Now; a refused install's callout in Paper Light.

Settled while building it, without asking:

- The checksum is the `.sha256` file the release workflow already publishes, so the workflow is unchanged.
- The menu item is "Check for Updates", without an ellipsis, since the menus keep that for items that ask for something to be typed.
- Looking is on by default; a look the app makes by itself that fails is not shown, and it looks again the next day.
- The command in the callout does not break at the hyphen in the cask's name.

Left, and why:

- A real restart into a new version, and a real install over `/Applications` from a running app, need a release newer than the installed one; the hand-run tests do the same steps under a temporary folder.
- No signature of our own on the release (minisign or similar): it would need a new key held as a secret, which is the user's to add. The checks rest on the checksum, Apple's signature and the signing team, and Gatekeeper.
- The driver cannot find the callout's or Settings' buttons by their labels, so they were clicked by position.

**Changed the same day: notifications, alerts and the sidebar row.** At the user's request (decision 34), what is said about an update, an export and the Trash left the callouts above the note. `notices.rs` posts notifications and shows alerts through GPUI's own calls, which use `UNUserNotificationCenter` and `NSAlert`, so no crate was added; `update_notices.rs` decides what is said about an update and when, once for the app rather than once a window; `workspace/updating.rs` is now the sidebar's row. An export's success is a notification with Show in Finder, and its failures are alerts. Of the Trash, moving something to the Finder's Trash is said in an alert, and Put Back says nothing unless the name was taken, when an alert says what it was put back as, with Open. Callouts keep the save failures, conflicts, shortcuts, images and links, which are about the open note. It was checked:

- With tests: each notification button is known by its id, a file's tag carries its path, a build run from Cargo is not taken to be in a bundle, and the row shows each step and nothing when there is no update.
- By running a `driver` build with `RUSSMD_DRIVER_UPDATE`, which prints each notification and alert to standard error and, with `RUSSMD_DRIVER_ALERT`, answers an alert with the button of that number: a release found by itself posted the notification with Install Update, and the row read "Update available 9.9.9"; a click on the row showed the alert, Install Update was answered, the row read "Downloading 60%" and then "Restart to update", and the notification with Restart was posted. With `homebrew` the notification had Copy Command and the alert gave the command; with `latest` and `failed`, Check for Updates from the palette showed "Russ.MD is up to date" and "Russ.MD could not look for updates"; with `refused` the install's failure was an alert with Try Again and Open Release Page, the row read "Update failed", and each click on it showed that alert once. A PDF exported through the palette was said in a notification and, the build having no bundle, in an alert with Show in Finder; nothing was shown above the note. The row was seen in Paper Light and Paper Dark.

Not checked: a real notification and a real alert on screen. The driver cannot see either, and a development build cannot post a notification at all, so the first notification, macOS's question about allowing them, and the buttons on one, are for the signed app. The steps: with the installed app open, choose Check for Updates from the app menu; the system's alert should say that Russ.MD is up to date. Export a note as a PDF: a notification should say where it is, and Show in Finder on it should show the file. A release found by itself can be seen only once there is a newer release than the one installed.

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
- The update check and a universal build: both wait on the user's answer (section 10), and the brief for this part said not to build them. The update check was built later as milestone 12 (decision 34). The universal build and the Icon Composer file were dropped on 22 December 2026 (decision 44).
- Whether to strip the programs, and the check of the bundled themes against their sources with each one's licence recorded (the design document, section 5.6): neither was asked for in this part, and both are listed for the user.
- The release itself: the token for the cask, the repository's visibility, and the tag.

**The icon rethought.** After 0.0.1 was released on 20 December 2026 the user said the icon did not work: too busy when small, the colour, and the idea. They asked for new directions rather than another round of the old one, chose a notebook from four ([`mockups/icon-rethink.html`](mockups/icon-rethink.html)), asked for it in each accent with the Dock following the accent, and chose an outline of it for the menu bar from four more ([`mockups/menu-bar-mark.html`](mockups/menu-bar-mark.html)). The design document, section 14, describes it, and [`mockups/brand.html`](mockups/brand.html) shows it.

- Built: the mark, the icon in its two appearances and in each of the seven accents, the mono and preview files, four layers for Icon Composer in place of the nine old ones, and `packaging/AppIcon.icns` made again by `scripts/make-icon.sh`, from the graphite notebook. `crates/app/src/dock_icon.rs` sets the running app's Dock icon from the accent and the system's appearance whenever `theme::refresh` runs, through `NSApplication.setApplicationIconImage`, which reads the SVG directly. No dependency was added.
- The bundle's icon is graphite, the user's choice when asked whether it should match the default accent; it was forest at first. So with the default accent, ink blue, the Dock shows a blue notebook while the app runs and a graphite one when it is closed. macOS gives an app no way to change its signed bundle's icon.
- Checked on this Mac: the ten sizes in the `.icns`; every accent in both appearances, drawn by a browser and by AppKit's own SVG reader; the menu bar icon in a driver build, among the other icons in the menu bar. Not seen: the Dock icon of a running build changing with the accent, because no Dock was on screen; the About panel; and the clear and tinted appearances as macOS draws them, which wait on the Icon Composer file.

**0.0.2.** Asked for by the user on 20 December 2026: "OK, roll the next release". It carries the app's own Trash (decision 32), a note's images going to the Trash with it, images filed by month with the assets folder left out of the sidebar, the notebook icon, and entries from the Claude app's agents signed as Claude. Its notes are [`docs/releases/0.0.2.md`](../releases/0.0.2.md). From then on changes are gathered in [`docs/releases/unreleased.md`](../releases/unreleased.md) as they land, at the user's asking: "Moving forward we should track the changes in an unreleased.md file in the releases folder"; [`release.md`](release.md), section 8, has the steps.

**0.0.3.** Asked for by the user on 20 December 2026: "and them roll a release please", once the AGENTS.md lines on the vendored crates were in. It carries LanguageTool for Desktop working in the source editor, through the patched copies of `gpui-base` and `accesskit_macos` in `vendor/` (section 5.8), and wiki links to titles that end in ".md". Its notes are [`docs/releases/0.0.3.md`](../releases/0.0.3.md).

**0.0.4.** Asked for by the user on 20 December 2026: "cut a 0.0.4 release please". It carries todos (decision 33, milestone 11), images pasted into the capture panel, the quick entry box and the todo box, the update check (decision 34, milestone 12), the About window and the Dock icon reopening a closed main window. It is the first release with the update check, so copies of 0.0.3 and earlier are not told of it. Its notes are [`docs/releases/0.0.4.md`](../releases/0.0.4.md).

**0.0.5.** Asked for by the user on 21 December 2026: "cut a 0.0.5 release please". It carries help with tables (milestone 13) and the grid in the inline style (milestone 14), the Source, Inline and Read switch with Inline no longer experimental, full width, faster editing of long notes in Inline, task ticks drawn and reversed in every view, and update, export and Trash messages moved to notifications, alerts and a sidebar row. It is the first release that a copy of 0.0.4 can find and install by itself. Its notes are [`docs/releases/0.0.5.md`](../releases/0.0.5.md).

**0.0.6.** Asked for by the user on 22 December 2026: "lets roll a new release". It carries the three passes over the interface: the sidebar and note list from the keyboard, undo for moves and deletions, an order for each folder, several notes selected at once, and the system integration of section 3.17, with notes in windows of their own. It also has the menu bar box's Quick add settings and the website's guide. Its notes are [`docs/releases/0.0.6.md`](../releases/0.0.6.md).

**0.0.7.** Asked for by the user on 22 December 2026: "We have added a BUNCH of new features - cut a release". It carries callouts and emoji, the redesigned exports, an accent in every theme, the calendar under Today, the import from Bear (section 3.20), files in notes (3.21), folder icons and descriptions (3.22), note info (3.23) and Explore (3.24). At the same request the website's notebook gained an Explore map and callouts, and five screens were added to those `scripts/screenshots.mjs` takes. Its notes are [`docs/releases/0.0.7.md`](../releases/0.0.7.md).

**0.0.8.** Asked for by the user on 22 December 2026: "roll the next release and add diffs to the website". It carries earlier versions of notes and comparing the two sides of a conflict (section 3.25), and renaming and removing a tag (section 3.13). At the same request the website's notebook gained a page with two changes to a note, the About page a paragraph, the guide a picture of the comparison, and `scripts/screenshots.mjs` an eighth screen. Its notes are [`docs/releases/0.0.8.md`](../releases/0.0.8.md).

**0.0.9.** Asked for by the user on 22 December 2026: "cut the 0.0.9 release". It carries editing diagrams where they are drawn (section 3.26). The website's tools, and the diagram editor among them, were deployed before it. Its notes are [`docs/releases/0.0.9.md`](../releases/0.0.9.md).

**0.0.10.** Asked for by the user on 24 December 2026: "roll the next release". It carries the `russmd` command and the terminal version (milestone 16, section 3.30), Settings → Terminal, images that play (3.27), and cards for videos and pasted links (3.28 and 3.29). It is the first release whose bundle holds three programs and whose cask links a command. The download was checked the same day: `scripts/verify.sh --notarised` passed it on all 62 checks, with the command signed and notarised on its own. Its notes are [`docs/releases/0.0.10.md`](../releases/0.0.10.md).

**0.0.11.** Asked for by the user on 25 December 2026: "Roll a release". It carries Links (milestone 17, section 3.31) with its reader, highlights and dead link checks, highlights in notes (section 3.7), cards from quick capture (section 3.28) and the quieter window (decision 55). The download was checked the same day: `scripts/verify.sh --notarised` passed it on all 62 checks, the cask names its checksum, and russ.md has the release and the new guide chapter. Its notes are [`docs/releases/0.0.11.md`](../releases/0.0.11.md).

**0.0.12.** Asked for by the user on 25 December 2026: "Roll the release once folding is done". It carries milestones 18 to 21: templates, tag menus and suggestions, due dates with reminders, repeats and a calendar (section 3.14), maths (3.33), the more forgiving search, imported links, kept searches, notes shown in notes, folded headings (3.7) and the three columns in the terminal (3.30). The download was checked the same day: `scripts/verify.sh --notarised` passed it on all 62 checks, the cask names its checksum, and russ.md has the release and the new pictures. Its notes are [`docs/releases/0.0.12.md`](../releases/0.0.12.md).

**0.0.13.** Asked for by the user on 26 December 2026: "Once done - cut a release please". It carries milestone 22 as far as its third part (section 3.34), the pictures, links, mouse and new keys of the terminal version (3.30), editing markdown files outside the notes folder with Open Recent (3.35), colouring in the source style, and HTML laid out in Inline and in exports. The Release was published the same day, the cask names its checksum and russ.md links to it; the download has not been checked on this Mac. Its notes are [`docs/releases/0.0.13.md`](../releases/0.0.13.md).

**Milestone 13 as built: tables in the text.** Asked for by the user on 20 December 2026 and built on 21 December 2026 at their go-ahead. What is built is in section 3.16.

- The text logic is `core/src/table.rs`, with 20 tests: finding the table and the cell at the caret, every command, the new row and leaving the table, a short row given its cells, a column added before the first of a table without outer bars, alignment, Tidy Table with wide characters, a `\r\n` line kept, nothing done outside a table or in code, Insert Table's blank lines, telling a spreadsheet's text from other text, a paste outside and inside a table, Convert to Table, and the change being only what differs, and a table in a list keeping its indentation.
- A command's change is the smallest replacement that turns the old table into the new, so a line the command did not touch is not rewritten, and it is one step for undo, as the formatting commands' are.
- The app has nineteen named actions, in the Format menu (Insert Table, the Table submenu, Convert to Table), the palette and the right-click menu in a table. `⇥`, `⇧⇥` and `↩` reach the editor state as its `IndentInline`, `OutdentInline` and `Enter`; in a table both editor styles take them first and send `NextTableCell`, `PreviousTableCell` and `NewTableRow`. A paste is offered to the table code before the image code, since a spreadsheet often puts a picture of its cells on the clipboard as well as the text.
- Checked with a `driver` build against a sample folder under `target/`, reading the files on disk and the screenshots: in the source style in Paper Light, `⇥` through the cells and a row added after the last, `↩` for a new row and out of the table from an empty last row, Insert Column Right and Tidy Table from the palette, Insert Table, and a spreadsheet's text pasted through the driver's stand-in, with a `|` in a cell escaped; in the inline style in Paper Dark, the same keys, with the table drawn as a grid once the caret left it; and the right-click menu, which has the Table submenu in a table and not outside one, with Align Left and Delete Row picked from it.
- Not checked: a paste from a real spreadsheet on the real clipboard, the Format menu and its submenu as macOS draws them, and the right-click menu as a native menu. The driver cannot reach any of those. The selection `⇥` makes was not seen in the screenshots, which are drawn while the window is not the active one; the files show the right cells were changed.
- Tidy Table counts characters, as graphemes, so a wide character such as an emoji counts as one and a column with one does not line up in a monospaced font either.

**Milestone 14 as built: a grid in the inline style.** Asked for by the user on 21 December 2026: "Build milestone 14". What is built is in section 3.16.

- `core/src/table.rs` gained `cells_at`, each cell's text and all of the note between its bars, and `snap`, where a caret that is not in a cell's text goes, with two tests.
- In `app/src/workspace/inline.rs` a table is a kind of part of its own. While the caret or the selection is in it, it is drawn as the Kit's `Table`, one keyed paragraph per cell, each showing the note's text of that cell; otherwise it is drawn as the read view draws it, with its cells keyed from its markdown. Finding the caret's place, a click, `↑` and `↓`, the start and end of a row and where an input method's list goes all ask the cell under the caret, as they ask the one leaf of a block that shows its markdown.
- Checked with a `driver` build against the sample folder, reading the files on disk and the screenshots, in Paper Light and Paper Dark: the grid drawn with the caret in a cell; typing, `←` from the start of a cell into the one before, `↑` into the row above, `→` past the last cell, a `|` typed and written `\|`; `⇥` from the last cell adding a row, `↩` for a new row and out of the table from an empty one; `↑` from the paragraph below into the last row; a click on a cell and `↓` into the cell below; a space typed at the end of a cell staying there; a selection in a cell with the formatting bar; Insert Column Right from the palette; Move Row Down and Align Centre from the right-click menu, with the column drawn centred while it was edited; and `⌫` at the start of a cell and `⌦` at the end of one changing nothing.
- Not checked: typing in a cell with a real input method, such as Japanese, and a writing tool on a table. Neither can be driven.

**Pictures in the terminal, as built.** Asked for by the user on 25 December 2026 (decision 70) and built that day, after 0.0.12 was tagged.

- `crates/cli/src/tui/pictures.rs` speaks Kitty's graphics protocol itself, with no new crate for it. A picture is sent once with a number, and is then text: cells of `U+10EEEE` in the colour that is the number, with marks that say which row and column. So it scrolls, is cut off at the edge and goes behind a box as text does.
- Images are read with ImageIO, so every kind macOS knows is drawn. That code moved from the app to `core::picture`, which both use. SVG files and diagrams are painted with `resvg`, at the version GPUI already brings, and no other file or image named in a drawing is read. All of it is on a thread of its own, and until a picture is there its name is shown.
- A file is read again only when it has changed. No more than about 48 pictures are held, and all are taken out of the terminal at the end and while `$EDITOR` has it.
- An image on the web is named, as the app does not fetch one either. PDFs and videos are named too, and a formula is its source.
- Whether a terminal can is read from `TERM` and `TERM_PROGRAM`. The protocol has a question for whether pictures can be drawn, but not for the placeholders, which some terminals that answer yes would show as they are. Inside `tmux`, `screen` and Zellij pictures are named. With `NO_COLOR` they are too.

Checked with tests in `cli`, and by looking at Ghostty 1.4.0 with a drawing, a photo, a diagram and a saved page in a note, in Paper Light and Paper Dark: scrolling, the list of keys over the pictures, `p`, another day and back, `$EDITOR` and back, and the note alone.

**Not checked:** kitty, which is not on this Mac, and Ghostty with its window or text made larger while it runs.

**Six more things in the terminal, as built.** Asked for by the user on 25 December 2026 with "Do all the terminal ones please" (decision 69) and built that day, after 0.0.12 was tagged. What is built is in section 3.30.

Checked with tests in `cli` that press the keys and click on what is drawn, at sizes from 1 by 1 to 240 by 60, and by hand on a copy of the sample notes in a terminal of 130 by 32: a link followed and gone back from, what links to a note, a todo given another day, a note made from a template, and a page of the web saved with its title, picture and text. The mouse was tried through a pseudo-terminal: a click on a place and on a box, the wheel, `m`, and that it is given back at the end.

**Not checked:** the mouse by hand in Terminal, iTerm2 or another terminal, and which key each has for selecting text while a program has the mouse, which is taken from what they say of themselves.

**Tried with the installed app.** The notes on each milestone say what was not checked when it was built, and most are left as they were written. This is what has been tried since, so that the known limits in the next release notes do not list it again. The user keeps a list of these checks and had ticked the ones here by 25 December 2026. A tick says that a thing was tried, not how, or with which release.

- LanguageTool for Desktop in the source editor, and a writing tool on a table
- The Dock icon changing with the accent, and its menu
- The Claude Code connection, with a real Claude Code
- Opening at login
- VoiceOver, and the menus as macOS draws them. This was ticked before the calendar of todos, formulas and links were built, so it does not cover them.
- Notes that iCloud Drive had not downloaded yet
- A `russmd://` link from another app
- Pinching to zoom in Explore, and the menu on a dot there
- Importing a backup that Bear saved

Two more were seen on 25 December 2026 with 0.0.12, while the user's own notes were being brought up to date at their request. Homebrew had linked the `russmd` command to the installed app, and an assistant at Full editing replaced text and ticked a task through the installed `russmd-mcp`.

Still to be tried, of the older ones: opening a markdown file from Finder, dragging a note out to another app, `⌃⌥A` pressed in another app, and typing in a table cell with an input method. The known limits of 0.0.12 have the newer ones.

**Milestone 22 in parts: text in PDFs and pictures.** Planned on 25 December 2026. Each part ends with something that runs.

| Part | What | Done when |
|---|---|---|
| 22a (built, notes below) | Reading and keeping, in `core` | A PDF, a scan and a picture give their text, and it is kept, read again when the file changes and deleted when nothing shows it. Tests make their own files in temporary folders: a PDF with text, one without, a locked one, a damaged one, a picture with no words and one that turns up while another is read. The 12.4 seconds and the memory in section 3.34 are explained, or limited. |
| 22b (built, notes below) | Search in the app | Files are read in the background with typing and scrolling no slower, measured on a sample folder of 1,000 pictures. The result lines, the count at the foot and the setting are drawn, agreed and built, and looked at in Paper Light and Paper Dark. |
| 22c (built, notes below) | `russmd search` | The command and the terminal version find what the app has read, and name the file. |
| 22d | Assistants | `search_notes` has it, with the private check of section 3.34. Tests cover each of its rules, and an assistant that writes a note showing a private note's file and searches for a word in it finds nothing. |

22d is last and can be left out of a release: until it is built `search_notes` is as it is now.

**22a as built,** on 25 December 2026. `core::file_text` has three things: `wanted`, the files the notes in an index show; `Reader`, with `system::System` having macOS read one; and `Store`, which keeps the text in `File text` in the app's caches, in a folder only the user's account can open. They are apart so that the app can read one file at a time off the main thread, stop between pages, and ask again when a note changes. `links::files_shown` is `images_shown` without the pictures that are cards. What was read is kept with the file's size and time, a file changed while it was read is read again, and one that is locked or damaged is remembered so that it is not tried at every launch.

Checked with tests that make their own files in temporary folders: a PDF with text and a blank page, a scan, a locked and a damaged PDF, a picture with words and one without, a long file stopped part of the way, a file that turns up while another is read, links that lead out of the notes folder, a note still in the cloud, and what is forgotten. They read pictures at the fast level, since a new build of the tests would wait half a minute for the accurate one. The test that reads as the app does is run by name, before a release and when the reader changes: `cargo test -p russmd-core reads_as_the_app_does -- --ignored`. It passed.

**22b as built,** on 25 December 2026. `core::file_text::work` has the thread that reads: one, at macOS's utility priority, looking again when the notes change and waiting while the Mac is in Low Power Mode or hot. `core::index` searches the notes and what the thread has kept, and the app's `file_text` module joins the two and tells the windows how far the reading is, at most twice a second. A search on show is made again as files come in, and the line that is selected stays selected.

Measured on this Mac with an optimised build, in a folder of 1,000 screenshots of 1600 by 1000 pixels, each in a note of its own, and one note of 10,012 lines open in Inline with spelling on:

| | Reading off | While reading |
|---|---|---|
| Typing a letter, median | 6.5 and 6.3 ms | 6.4 and 6.0 ms |
| Moving the caret, median | 6.2 and 6.5 ms | 6.2 and 5.9 ms |
| Scrolling, median | 5.8 and 5.4 ms | 5.8 and 5.5 ms |
| A letter typed in the search field, median | 4.9 and 5.0 ms | 4.4 and 4.9 ms |

- All 1,000 were read in about 95 seconds. The app's footprint, the memory Activity Monitor shows, was 240 to 290 MB during it, 348 MB at its highest, and 156 MB after. `ps` shows far more, up to 3.6 GB. Most of that is image buffers Vision has finished with, which do not count towards the footprint and which macOS takes back when it wants to.
- A search of 1,050 files with 17 MB of text between them takes 0.3 to 2.6 ms, and 23 ms when nothing has the word and the nearest one is looked for.

Found on the way, and put right:

- When two copies of a new build started at once, Vision refused every picture. A file that could not be read for a reason of the moment is tried again after a minute, up to three times.
- With `--data-dir` the app still used the real caches folder. It now keeps its caches in the folder it is given.
- In the source style, a result in a note that was not open yet did not scroll to its line. It was so before this part, and for any search.
- The ring is flush with the file in the read view, since the Kit draws nothing outside the column, and gives way to the outline of a file that is selected.

Not tried: Low Power Mode and a hot Mac themselves, a photo of a page, handwriting, and a folder of real notes. Seen in Paper Light and Paper Dark through the driver: the results, the count, the words "so far", the setting on and off, and a note opened at a card, an image and a chip.

**22c as built,** on 25 December 2026, with assistants left as they are ("Add it to russmd search and the terminal version; assistants stay as they are"). `file_text::kept` gives the command what the app has read. It writes nothing and never opens a PDF or a picture, and with the setting off it gives nothing.

- `russmd search` names a file once under its note, by its path in the notes folder, with its lines under it and "page 3" before one from a PDF. `--json` has a `files` list for each note, with a `page` that is `null` for a picture.
- In the terminal version a note has one line in the list. It is the note's own while that is enough. A note that was found only with the help of a file has the file's name and page, and the line under them, so it takes three rows and not two. The note opens where it shows the file, with the file's name marked.
- What the app has read is looked at once a second, on a thread that only reads, so a search that is open in a terminal finds more as the app reads more.
- Neither says that files are still to be read, since only the app knows. Section 3.34 has it that nothing is found in a file before the app has been opened.
- In a release build a search of 1,000 notes took 30 ms without files and 40 ms with the text of 837.

Checked with tests, and in a real terminal in Paper Light and Paper Dark with a development build of the app reading files beside it. Not tried in Ghostty or kitty, where a picture is drawn in place of its name and so has no mark.

**Not checked:** a photo of a page, handwriting, a HEIC, a page stored on its side, a language other than English, and a PDF from a real scanner. Low Power Mode, a hot Mac and a low priority are for whoever calls the reader, so they come with part 22b.

**Milestone 21 as built: six gaps, and three columns in the terminal.** Asked for by the user on 25 December 2026 with "Do all 6" (decisions 67 and 68) and built that day. What is built is in sections 3.3, 3.7, 3.8, 3.14, 3.30 and 3.31.

Checked with tests in `core`, `app` and `cli`, and with the driver on sample folders in Paper Light and Paper Dark: the Todo calendar by week and a todo with no day dragged to one; a file of bookmarks imported; a search kept, renamed and removed; a note and one section of it shown in another, with the shown note changed in the app and from outside while it was on the sheet; and headings folded and opened by the arrow, the keys, the palette, `→` and Find, in Inline and Read. The three columns were looked at in a real terminal, 150 by 40; narrower ones only in tests.

- In a note of 10,000 lines, in a debug build with spelling on, a key typed near the end took 46 ms with every heading open and 48 ms with every heading folded, and a scroll 31 and 41 ms.
- A footnote with text after it was drawn twice in Inline, once as a footnote and once as its markdown. That was older than this milestone and is put right.

**Not checked:** quick capture with a second screen; a file that Raindrop itself exported; the system's panel for choosing a file to import; the Headings submenu as macOS draws it; and VoiceOver.

**Milestone 20 as built: finishing off todos, search and small gaps.** Asked for by the user on 25 December 2026 with "Do 1,2 and 3" (decisions 64 to 66) and built that day. What is built is in sections 3.8, 3.13, 3.14, 3.22 and 3.33.

Checked with tests in `core`, `app`, `cli` and `mcp`, and with the driver on a sample folder in Paper Light and Paper Dark: a reminder ahead of its time, one put off and given again after a restart, as they are printed to standard error; the calendar by month, in a small window, with a todo added on a day, dragged to another and marked done from its menu; a search with a slip and one for another form of a word; a tag added to one note and to two from the sheet, taken off from the menu and taken back with `⌘Z`, the files compared byte for byte; a folder given a template and a note made in it; and headings with formulas in Read and Inline, with a click into one.

- Two saves of what has been said could be made at once, and the older could be the last. That was found with the driver, whose press of a button follows at once. One now waits for the other.

**Not checked:** the notification's buttons in macOS's own menu, which needs the signed app; the Tags submenu as macOS draws it; VoiceOver on the calendar; and Add Tag from a note's own window.

**Milestone 19 as built: reminders, repeating todos and maths.** Asked for by the user on 25 December 2026 (decisions 61 to 63) and built that day. What is built is in sections 3.12, 3.14, 3.15 and 3.33.

Checked with tests in `core`, `mcp` and `cli`, and with the driver at a set time (`--now`) on a sample folder: the day's reminder and one at its time, with the main window open and closed, as they are printed to standard error; Mark as Done, with `RUSSMD_DRIVER_NOTIFICATION`; a repeating todo ticked on the Todo page, in Inline, in Read and with `⌘L`, and undone; `every:` offered; and the Todos pane, in Paper Light and Paper Dark.

Maths was checked with tests in `core` and `app`, and by eye in Paper Light and Paper Dark: formulas in text, a list, a done todo, a table and a quotation, one by itself, two that are wrong, one being edited in Inline, and the PDF. The web page was exported and its structure tested.

**Not checked:** a real notification on screen, its button and a click on it, and macOS asking about them, which need the signed app; and VoiceOver on a formula.

**Milestone 18 as built: due dates, templates and small gaps.** Asked for by the user on 25 December 2026 (decisions 58 to 60) and built that day. What is built is in sections 3.8, 3.9, 3.10, 3.13, 3.14, 3.31 and 3.32.

- `core::due` reads, changes and offers days, and `core::template` fills in a template and draws the outline Settings shows. Neither reads a clock. Everything that makes a daily note takes `daily::Days`, the folder and the layout together, so that no part of the program can make one without the other.
- The find bar is one piece, used by a note, by its second line for replacing and by a page being read.

Checked with tests in `core`, `app`, `mcp` and `cli`, and with the driver on a sample folder in Paper Light and Paper Dark: the Todo page; ticking, adding and changing a day; days and tags offered in the source style, and tags in the inline one; a note made from a template; one of the ready-made ones added; a layout for the daily note made, renamed and used for the next day's; replacing one match and all, and undoing that; the search of pages' text, and finding in a page.

**Not checked:** the Help menu and New from Template opened in the real menu bar, which the driver cannot do, though the pages Help opens answer; replacing in the inline style; and the new tools from a real assistant.

**Milestone 17 in parts: Links.** Planned on 25 December 2026. Each part ends with something that runs, and nothing is shown to the user until part b.

| Part | What it adds | Done when |
|------|--------------|-----------|
| 17a (built) | `core::link` and `Library::links` | A link's file is read, written and changed one field at a time with every other byte kept, tested on files with other line endings, front matter of the user's own, text the app did not write and brackets in the address. An ordinary note in the links folder is still a note. The tests of every list of notes pass with links in the folder. Deleting a note keeps a picture a link shows, and the other way round. |
| 17b (built, notes below) | The page and its settings | The Links row, cards and list, sorting, search, the details, the Trash, adding by a paste and the `+`, and Settings → Links with where collections go and the folder's name: "Make sure the settings for links are actually in the settings". Collections shown, made and named, in both places. Measured with 2,000 links, scrolling and opening, in an optimised build. |
| 17c (built, notes below) | The rest of collections, and tags | Collections given an icon, nested, dragged, removed and put back; tags that list both; renaming a tag in both. |
| 17d (built, notes below) | Ways in from outside | `russmd://save-link` and the bookmark, still to be tried in Safari and Chrome; `⌃⌥L`; Link in the menu bar box; Save to Links on cards in notes. |
| 17e (built, notes below) | The rest | The palette, the assistants' tools, the guide and its screenshots. |
| 17f (built) | A built-in reader | Asked for on 25 December 2026, for after 17e. A page's text saved as markdown in its link's file and read in the app; the switch for it in Settings → Links. |
| 17g (built) | Highlights | Asked for the same day. Passages marked in the reader and kept in the link's file. |
| 17h (built) | Dead link checks | Asked for the same day. Which saved pages have gone, when the user asks. |

**17b as built.** The page is `workspace/saved.rs` in the app, with the details, the Add box and the pictures in modules under it. What the plan did not say:

- A change made in the details is one field of the file, written off the main thread in the order it was made. The title waits for `↩` or for the field to be left, because it names the file, and the rest are saved 800 ms after the last key. A field that is being typed in keeps what is typed when another app changes the file, and the other fields take what the file says now.
- The page's bare keys (`↩`, `space`, `/`, the arrows and `⌘V`) do nothing while a text field on the page has the keyboard.
- **Fetch Again** says so when the page does not answer, or when it is one the app never asks.
- **Save from Your Browser…** came to Settings → Links with the bookmark in 17d. The pane also has the choice between cards and a list.

**Measured** on 25 December 2026 with 2,008 links in an optimised `driver` build, as round trips of one command, of which about 1 ms is the driver's own. The page opened in 14 ms as cards and 19 ms as a list. An arrow key took 2 to 3 ms and 8 ms at worst, and a letter in the search 3 to 4 ms. The app held some 230 MB on opening the page.

**Checked** with tests in `core` for the files, the order, what is saved already and collections, and in the app in Paper Light and Paper Dark on a sample folder: cards, list, search, sorting, the details, a new collection made and named, a link moved to it, the Trash and back, a real page pasted and saved, an address on the local network saved and not asked, a file changed by another app while its details were typed in, and every control of the Settings pane. **Not checked:** VoiceOver, a link kept only in iCloud, and a paste from the real clipboard, which the driver does not read.

**17c as built.**

- A link and a collection are dragged as things of their own, not as a note and a folder. A link goes only on a collection, a collection only on another or on **All**, **Unsorted** or the Links row to come out of the one it is in, and a note or a folder on neither. Otherwise a link let go on a folder would quietly have become an ordinary note. Both can go on the Trash or out of the window.
- A tag chosen from the Links page stays on that page, with its links first and its notes under them. Chosen from anywhere else it is the note list's, with the notes first. A link added on a tag's page has the tag.
- The tags of a link are what is on its line of tags and any in the user's note. Taking the only tag off a link takes the line with it. Two tags that become one are written once there.
- `list_tags` for assistants counted notes only, until 17e.
- **The size of the cards** is set with a slider beside the two views, asked for by the user the same day: "can we make the car view resizeable via a dragable bar ?" It sets the least width of a card, 150 to 420 points and 196 to begin with. Cards still widen to fill the row, the picture keeps its proportion to that size, and the words stay as they are. The first card in sight stays the first. From 270 the pictures are read larger, and fewer of them are kept.

**17h checked** on 25 December 2026 with tests in `core` for what counts as dead, for the pace, for being offline and for what is kept, and in the app in Paper Light and Paper Dark on a sample folder that asked real sites: a whole check, Stop, the check of one link, the Dead links place along the top and in the sidebar, cards, the list and the details. **Not checked:** a Mac that is really offline, and a page that has become its site's front page, outside the tests.

Two things were to be tried before 17d was built on them: what macOS says when the app reads the clipboard at the shortcut, and whether the bookmark works in Safari and Chrome on ordinary sites and on ones with a strict content security policy.

**17d as built.**

- **The clipboard.** On macOS 27.3 a new bundle that asks the system how its reads of the clipboard are treated is told they are allowed (`NSPasteboard.accessBehavior`), so no question is expected. The signed app has not been tried. If macOS refuses, the box opens empty.
- **The bookmark** could not be tried in a browser: the tools here may not click in one. What it runs was run by itself, and the address it makes, with quotes, accents, an emoji and a long selection in it, is read back as it should be. Safari, Chrome and a site with a strict policy are for the user to try. A selection is cut at 4,000 characters.
- **The Add box is a view of its own,** which the Links page shows over the window and the shortcut shows in the capture panel's window, so there is one of it. It works with the main window closed: the notes folder is read for it then, and the page's answer is written straight to the link's file.
- **An address from the clipboard waits for Save** before its page is asked, as one from a browser does. It was copied for some reason of its own, and a shortcut is not a paste.
- **What was typed in the panel** and not saved comes back the next time, for as long as the app runs, unless another address has been copied since.
- **Link in the menu bar box** takes the first address in what is typed, and the other words are the link's note. A title is the link's. An address that is saved already is refused with a reason. The box is 520 wide, to hold four places.
- **The Dock menu** has Save a Link…, and the palette has Save from Your Browser….

**17e as built.**

- **The palette** lists up to five links, after the notes and the commands, once something is typed. A tag's row says how many notes and links have it.
- **`⇧⌘F`** gives links for a search with a tag in it, after the notes, each marked with the Links icon. Going past one with the arrows opens nothing; `↩` or a click opens its page.
- **Assistants.** `search_notes` gives links after notes, each with a `link`, its address, and `saved`, the date a range of dates is held against. `read_note` gives the `link` too. `list_notes` gives them for the links folder or one in it, `list_tags` counts them, and `list_folders` lists the links folder and its collections, with how many links are in each: without that an assistant could not know what to ask for, which this section had left out. The words every assistant is given say what the folder is, and that what a page says of itself is not the user's. A link in a private collection is in none of these, which a test holds.
- **The guide** has a page, Saving links, and a screenshot in both themes. The sites in it are made up.

**Milestone 16 as built: the command and the terminal.** Asked for by the user on 24 December 2026 and built that day. What is built is in section 3.30.

- `crates/cli` is new and `core` is unchanged: every read and write the command makes was there already for the app or the MCP server.
- Notes are drawn by one module, `render`, for `russmd show` and for the terminal version. It keeps, for each line, where in the note it was written, which is how a search opens a note at its match.
- The terminal version's state takes keys and gives back what is to be done, and touches neither the disk nor the terminal, so its tests press keys and read a screen in memory. A thread of its own does the reading and writing, one thing after another, and finishes what it was asked before the program ends.
- The app says in Settings → AI access that its limits are not for a command an assistant runs.
- Settings → Terminal followed the same day (decision 53): `core::command` finds, makes and removes the link, `crates/app/src/terminal_command.rs` keeps what was found, and the terminal version has its own theme. Tried with the driver on stand-in folders, in Paper Light and Paper Dark: installing, removing, Homebrew's link, a name already taken, a folder that cannot be written to, and a theme chosen while the terminal version was open. The administrator's scripts are tested on a temporary folder without the password. The password box itself has to be tried by a person, with the installed app.

Checked on this Mac: the 39 tests of the crate, 29 of them on its parts and ten running the built program on temporary folders; and the terminal version in a real terminal on the sample folder, in Paper Light and Paper Dark, with an entry and a todo added, a todo ticked, a search, the help, a note changed in a stand-in for `$EDITOR`, a change made by a second copy arriving in the first, and a terminal of 256 colours. `scripts/bundle.sh` put the command and its completions in the bundle and `scripts/verify.sh` passed it on all 40 checks, signed ad hoc. The note in Settings was looked at in both themes.

Not checked, and left to a person or to the next release: the cask's link, which has since been seen to work, and its completions; what macOS asks when a terminal opens notes in Documents or iCloud Drive; and `russmd open` with the installed app.


```mermaid
flowchart LR
    subgraph daily["Usable for daily notes"]
        direction TB
        m0["0 · Foundations and spikes (done)"] --> m1["1 · Folder and shell (done)"]
        m1 --> m2["2 · Writing (built; LanguageTool works in the source style, section 5.8)"]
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
    m11["11 · Todos (built, at the user's asking; a real ⌃⌥A still to try)"]
    m4 --> m11
    m13["13 · Tables in the text (built, at the user's asking)"]
    m2 --> m13
    m14["14 · A grid in the inline style (built, at the user's asking; a real input method still to try)"]
    m13 --> m14
    m9 --> m14
    m16["16 · The command and the terminal (built, at the user's asking)"]
    m11 --> m16
    m18["18 · Due dates, templates and small gaps (built, at the user's asking)"]
    m11 --> m18
    daily --> full
    full --> later
```

The app is usable for daily notes at the end of milestone 4, usable by AI clients at the end of milestone 7, and complete against the agreed scope at the end of milestone 8.

## 7. Risks

| Risk | Why it matters | What we do about it |
|------|----------------|---------------------|
| Editor quality | A notes app lives or dies on how typing feels. GPUI's text editing comes from a third-party library, not the system text view, and input method support in it is barely documented. | Spiked in milestone 0: `Editor` wraps prose, undoes correctly, passes a composition test and stays under half a millisecond a frame at 10,000 lines. What is left is what only use can show: how it feels, and a real input method with its candidate window. Milestone 2 made the editor writable and measured what a key press costs with the styles and the spelling on (0.5 ms in an ordinary note, 7.5 ms at 10,000 lines, optimised build); the two hand checks are still to be made by a person, and are listed in the milestone 2 notes. |
| Spell checking | macOS spell checking comes with the system text view, which GPUI does not use, so nothing is underlined until we connect it. GPUI Kit has the hook but no checker, asks for the whole text on the main thread on every change, and does not draw the underlines in `Editor`. Autocorrect and text replacements have no hook at all. | In scope for milestone 2 (decision 22, sections 3.11 and 5.1): `NSSpellChecker` behind GPUI Kit's trait, answering from a cache and checking changed paragraphs off the main thread, with the underlines drawn as our own decoration. Built that way in milestone 2. What is left is the checker's own behaviour: with automatic language identification on, some misspellings pass as words of another language. Autocorrect and text replacements are left out of the first version and said to be. |
| Writing-tool compatibility | LanguageTool, Grammarly and similar tools work through the Accessibility API. Whether they work here depends on two things outside our control: what GPUI Kit exposes for multi-line text (section 5.8: no positions for words in a multi-line editor, and corrections only by replacing the whole text), and whether the tool attaches to an app it does not know. | A goal, verified by test, not a promise (decision 23). The user made the test on 19 December 2026 with the bare program from `cargo run --release` and it did not work; which way it failed was not said. That run had no app bundle and no signature, so it cannot tell a tool that will not attach from one that could not recognise the program, and it is not taken as a failure of the Accessibility route. The test is repeated with the signed app in milestone 8, and nothing below is acted on before then. If it fails there, in order: first, fix what we expose, in our code or upstream in GPUI Kit. Second, if the tool will not attach at all, offer LanguageTool through its HTTP API as an optional built-in checker, off by default. That sends note text to a LanguageTool server, so it needs the user's decision first (section 9, question 3). Repeated with the signed 0.0.2 on 20 December 2026, it failed, and the first step applies: LanguageTool does attach to Russ.MD, and what stops it is what the editor exposes (section 5.8: the window answers for the focused element, and a multi-line editor gives no positions and accepts no replacement of a range). A prototype closed those gaps for the source editor and LanguageTool's underlines appeared, and the fix was brought in the same day as patched copies of `gpui-base` and `accesskit_macos` in `vendor/` and a change in our code. The patches add a risk of their own: a GPUI Kit update can ask for versions the patches do not apply to, which `scripts/vendor.sh` stops on, and Cargo would quietly build crates.io's copies if the vendored versions fell behind, which a test and `scripts/verify.sh` turn into a failure (section 5.1). The inline style and the capture panel need more. The HTTP fallback is not needed. |
| A save cut short | An atomic write puts a hidden temporary file beside the note and renames it over the original. If the app is killed or the power goes between the two, the note is whole and the temporary file is left in the notes folder, which is meant to hold nothing but notes. Quitting is the common case and is covered: the app waits for the last save. | Seen once in milestone 2, before quitting waited. Built in milestone 8 (`core::stray`): when the app starts it looks through the notes folder, off the main thread, and moves to the Trash the temporary files of ours that no running process owns. A file is taken only if its name is exactly one our atomic writes give (`.<file>.<process id>.tmp` or `.new`, where the file is a note, an image or an exported page or PDF), it is an ordinary file outside any hidden folder, it has not been touched for ten minutes, and the process named in it is known not to be running. It goes to the Trash and is not deleted, because it can hold the last words of the save that was cut short. Nothing in the window says that this happened; it is said on standard error. |
| Inline styling | The hardest feature, and the one most likely to overrun. | Available from the note switch. Sized in milestone 0 at 6,000 to 10,000 lines on GPUI Kit's `editor_host`, which is new and has no known users, so the milestone begins by proving one paragraph. Built on 20 December 2026 in about 5,500 lines, on the source editor's own state. What is left: in a very long note it takes about 125 ms a key, against section 4's no dropped frames at 10,000 lines, because the whole note is parsed again on every key; it stays experimental, with Source the default, until that is done or found not to matter. |
| One font in the source editor | The design first asked for monospaced fenced code in the source view. `Editor` draws one font at one size. | Accepted for the first version: body font on the code background (decision 21). Fixed by the inline editor in milestone 9. |
| Glass legibility | The window's glass is the panel colour, and since decision 55 a lighter mix of it outside the sidebar, at a set opacity over the system blur, and GPUI's blurred window is blur only, without the tint macOS adds to its own sidebars. So the rest of whatever is behind the window comes through. Measured on screen in milestone 1 at the design's first value of 64%: Paper Dark over a white window turns the glass mid-grey, and muted text on it (dates, counts, the search field, the Folders label) drops to 1.15:1; Paper Light over a near-black window gives 1.04:1. Over a backdrop of its own brightness each theme looks like the mockup. | Answered on 19 December 2026 (decision 25): the default is 70% and the value is a setting from 50% to 100%, so anyone whose desktop makes the sidebar hard to read can raise it, up to a solid window. Measured in the same two cases: 80% gives 2.1:1 and 1.5:1, 90% gives 2.9:1 and 1.9:1, and a solid panel 3.8:1 and 2.3:1. At 70% the same mix works out at about 1.4:1 and 1.2:1 (calculated, not measured), so the default still loses muted text over a backdrop of the opposite brightness; that was accepted for the look. `--glass <percent>` still tries a value for one run without saving it. |
| Xcode | This Mac has only the Command Line Tools and no `metal` compiler. By default GPUI compiles its Metal shaders at build time, which needs full Xcode. | GPUI Kit turns on GPUI's `runtime_shaders` feature, which compiles them at start-up instead, and its install guide asks only for the Command Line Tools. So development can start without Xcode. Milestone 8 measured what runtime compilation costs at launch, on 20 December 2026 on this Mac (an M5 Pro): the call GPUI makes when it opens a window, `newLibraryWithSource` on its 71 KB of shader source, takes 114 to 122 ms the first time (five runs) and half a millisecond after that, in the same process or a new one, because macOS keeps the compiled library in the app's Metal cache. So the cost is about 115 ms once, at the first launch after the app is installed or updated or the system has cleared its caches, and nothing that can be noticed on any other launch or for any later window. Launch to a window took 150 to 210 ms and to a typed character 167 to 209 ms (five launches of an optimised build with the cache warm), so a cold launch is still well inside the half-second target and precompiled shaders are not needed for it. The compile was timed by itself from a Swift script, not inside the app, and only on this Mac; an Intel Mac or an older one will be slower by an amount that has not been measured. Milestone 8b assembled the bundle, signed it ad hoc and checked it with the Command Line Tools alone. The signed build runs on GitHub's runner, which has Xcode, and uses nothing that the Command Line Tools lack, apart from one line that prints which Xcode it was ([`release.md`](release.md), section 5). |
| GPUI is pre-1.0, GPUI Kit is days old | GPUI's APIs change between minor releases, and GPUI Kit 1.0 was published five days before this plan. | Pin exact versions; upgrade deliberately, one milestone boundary at a time, using GPUI's migration guide. |
| Cloud folders | Files that are not downloaded yet, sync conflicts, and macOS permission prompts for iCloud Drive and Documents. | Background file access, the conflict rule in section 3.6, clear usage descriptions in the app bundle, and testing against a real iCloud Drive folder. Milestone 1 tested the detection against temporary folders only, because a development build is never pointed at real notes; a sample folder in a real iCloud Drive is still to be tried, when asked for. Milestone 8 built the showing and fetching of a file that is not downloaded from Apple's documentation, and checked it with stand-in files only, for the same reason: what a real sync client does when the app reads such a file is the first thing to try in that folder. |
| Hotkeys and the floating panel | GPUI has no global hotkey support, and the `global-hotkey` crate has to be created on the main thread and fed into GPUI's event loop; nobody has published an example with GPUI 0.3. Showing a panel over a full-screen app and taking keyboard focus without pulling the main window forward depends on window-level details GPUI may not expose. | Spiked in milestone 0. The shortcuts register, and GPUI's pop-up window kind is already a non-activating panel that joins all Spaces; opening it left the main window where it was. Not yet seen by a person: a physical key press, typing into the panel from another app, and the panel over a full-screen app. Milestone 4 built both on the same two pieces, and could go no further than the spike on these three: macOS accepts the registrations and refuses them to a second copy, the panel is at pop-up level on the main display, and no person has yet pressed a key (the steps are in the milestone 4 note in section 6). The menu bar icon is in the same position: it is made and drawn, and a real click on it has not been tried. Fallback, if one of them fails: a small native shim through `objc2`. |
| Diagram rendering | `merman` is pre-1.0 and its 0.13.0 release is dated the day this plan was written. It is a reimplementation, so some diagrams will differ from what `mermaid.js` draws, and its theming may not stretch to nine arbitrary colours. | Spiked in milestone 0. The six common types draw in colours taken from the nine theme colours. Its default output is a subset of Mermaid; the `parity-svg` feature covers the rest and is on (section 5.6, decision 20). Pin the version. `mermaid.js` in a hidden web view remains the fallback. Built in milestone 3, with a test in `core` that draws every sample diagram in both Paper themes and fails on any colour that is not the theme's. |
| An assistant changing notes | An assistant with write access can be steered by text it reads, including text in a note that was pasted from elsewhere. A notes folder used as a memory is exactly where such text collects. | Off by default. The default level can only add. Nothing can be deleted. Private folders. Every change listed. The Settings pane recommends keeping the folder in a sync service with version history, or in git. Built that way in milestone 7, with two things added: the instructions note, which every assistant is handed as the user's own words, cannot be changed by any tool, and a private folder is never read, so text in it cannot steer anything. What is left is the risk itself: at Full editing an assistant that has read a planted instruction can still replace text in any note it may reach. The list shows that it did; nothing stops it. Since 22 December 2026 a version of the note is kept before each such change, so that it can be put back (section 3.25), and the pane says that in place of the recommendation. |
| Notes leaving the Mac | Whatever an assistant reads is sent to its provider. People will turn this on without thinking about what is in the folder. | Say so plainly at the point of turning it on, and make private folders part of that same step. Built in milestone 7: the statement is under the switch, and the private folders are two groups below it in the same pane. Turning the switch on does not make the user choose private folders first; it could, if that turns out to be wanted. |
| MCP is still moving | The specification was revised in July 2026, changing how a connection starts and deprecating several features, and `rmcp` is on its third major version. Clients are at different points in adopting it, and their configuration formats differ and change. | Pin `rmcp`. Keep to tools and instructions, the oldest and most widely supported parts of the protocol. Re-check client setup when the milestone starts. Done in milestone 7: the server uses tools, instructions and the notice that the tool list has changed, and nothing else, and is tested against three versions of the protocol. Still open: it has not met a real client, and where Claude Code keeps a user-scope server was not confirmed (section 6, milestone 7's note). |
| PDF export | Relies on bridging to WebKit from Rust. | Built in milestone 6 through `objc2-web-kit` (section 5.1), and it worked: no fallback was needed. What is left is what WebKit decides: where it breaks pages, and that it paints nothing in the margins, which the app makes up for afterwards. Exporting HTML and printing it from a browser still works as a second way. |
| Fetching an image over plain `http` | macOS App Transport Security refuses plain `http` to a named host unless the app's `Info.plist` allows it. Milestone 6 fetched over plain `http` only from a server on this Mac, which that rule exempts, with an unbundled program. | To settle in milestone 8, when there is a bundle and an `Info.plist`: try an `http://` and an `https://` image from a real site with the bundled app, and decide whether plain `http` is allowed or refused with a callout that says why. Since milestone 8b there is a bundle, and its `Info.plist` has no exception, so plain `http` to a named host should be refused; the try needs the signed app and is step 8 of that milestone's note. |
| The release is untried | The release workflow, the GitHub Release and the cask were written from the user's Token Use workflows and have not run: they start only on a version tag. The signed build they call has run and works (20 December 2026). | The tag is checked before anything is built. The signed build is the one that has run. The cask is not written while the repository is private or the tap's token is missing, and says why ([`release.md`](release.md), section 8). |
| Building on GitHub costs money while the repository is private | A minute on a macOS runner costs about ten times a minute on a Linux one, and a plan's included use comes to roughly 190 to 290 macOS minutes a month ([`release.md`](release.md), section 9). On 20 December 2026 a checks workflow started a macOS run on every push that touched code, thirteen in a day. | The checks workflow was removed that day at the user's request, and the checks run on this Mac. No workflow starts on a push to a branch: the signed build is started by hand and the release by a tag, and neither is run without being asked. The signed build tries the secrets for a minute before building and caches its dependencies from `main`. Runs on a public repository's standard runners are free. |
| Accessibility | This row first said GPUI's VoiceOver support was limited, before the code was read. GPUI 0.3.0 builds an AccessKit tree with a macOS adapter, and GPUI Kit's inputs expose their text, caret and selection (section 5.8). What is not known is how the app reads in VoiceOver: nobody has tried it. Since milestone 8 every control of the app's own carries a role, a label and its state, read back from the tree GPUI builds (the note on milestone 8d). One thing has no place in that tree: a task's checkbox in the read view, which is GPUI Kit's. | Give every control a role and a label as it is built. Try the app with VoiceOver and record what does not work: it needs a person listening, and the steps are in the note on milestone 8d. A `driver` build can wake the tree and write it out without VoiceOver, which is how a new control's name is checked. |
| A link that arrives from a web page | Any page can open a `russmd://` address, so a page could fill the Add box with an address of its choosing, or open the box again and again. | Nothing is saved and nothing is fetched until the user presses Save (section 3.31), so opening one tells no server anything. The box shows the whole server name. One that arrives while the box is open takes the place of what the last one brought, but never of what the user has typed. |
| The bookmark and the clipboard | Neither is in our control. A browser asks before opening another app, and a site's content security policy may stop a `javascript:` bookmark. Recent versions of macOS may ask the user before an app reads the clipboard without a paste. macOS 27.3 says that it does not ask a new app; the bookmark has not been tried in a browser. | Looked at in part 17d, whose notes say what is left for the user to try. If the clipboard is refused, the box opens empty and `⌘V` fills it. If the bookmark is stopped on some sites, the guide says so, and copying the address and `⌃⌥L` does the same work. |
| Reading files in the background | Reading a thousand pictures is minutes of work, on a laptop's battery, in an app that is open all day. One picture in the first try took 12.4 seconds, and the program used 475 MB. | One file at a time, at a low priority, never in Low Power Mode, and kept so that it is done once (section 3.34). Part 22a explained both: the wait is once for each build of the app, and memory stands at about 200 MB while reading, whatever the number of pages. |
| Words in files reaching an assistant | `assets/` is shared, so a private note's PDF could be searched through a note an assistant writes. A picture can also hold words meant to steer an assistant. | A file that any private note names is left out, and all of them are if a private note cannot be read (section 3.34). It is the last part built, 22d, and has a test that tries it. |

## 8. Before work starts

Written before the build began and kept as a record. Milestones 0 to 4 have been built since.

- Nothing needs installing. GPUI Kit asks for macOS 15 or later, the Command Line Tools and Rust 1.100 or later; this Mac has macOS 27.3, the Command Line Tools and Rust 1.100. Milestone 0 built and ran the workspace this way.
- Full Xcode is optional for now (see the Xcode row in section 7).
- Suggested before the build began, and still worth doing: install Quiet.md and use it for a day (section 5.5). It will sharpen what Russ.MD should do differently. The decisions in section 2 are locked now, so anything it prompts is a change for the user to ask for.

## 9. Open questions

1. **Apple Developer Program.** Signing and notarising need a paid membership. Is there one already? It is not needed until milestone 8. (20 December 2026: the user's Token Use app is released signed with a Developer ID certificate, so there appears to be one. That is read from its workflow and is still the user's to confirm. The certificate and the notarising key would be added to this repository's secrets by the user.) Milestone 8b built the workflow that reads them, and it names the six secrets ([`release.md`](release.md), section 6). The user added them on 20 December 2026 and the signed build worked, so the membership is there: question answered.
2. **Intel Macs.** Apple silicon only, or a universal build? The first bundle, in milestone 8b, is Apple silicon only, as that part was asked to be; the question stood for the release. On 22 December 2026 the user dropped the universal build (decision 44): Apple silicon only, question answered.

3. **LanguageTool through its HTTP API, if the Accessibility route fails.** Only needed if the check shows that LanguageTool for Desktop cannot work with the editor and that it cannot be fixed from our side. The first try, on 19 December 2026 with an unbundled, unsigned program, did not work, and does not show that: the question stays open until the check is repeated with the signed app in milestone 8. The fallback is an optional built-in checker, off by default, that sends the text of the note being edited to a LanguageTool server: the public one, a Premium account's, or one the user runs themselves. Is that acceptable, and with which servers? On 20 December 2026 the check was repeated with the signed app, and the Accessibility route works once what the editor exposes is fixed. The fix was brought in that day (section 5.8), so this is not needed.

4. **How an earlier version looks.** Drawn in [`mockups/note-history.html`](mockups/note-history.html), where three things are the user's to choose, with the one recommended first: changes drawn in colour (a callout's green and red), in ink with no colour, or as a line in the margin; the History tab as a list, or as a strip of dots over a diff; and the comparison as one text, or side by side. On 22 December 2026 the user took the recommended one of each, "Your recommendations": colour, the list, and one text. Question answered.

The first two are not needed before milestone 8. The third is not needed: the fix in section 5.8 is in.

The three questions milestone 0 raised (MPL-2.0 dependencies, `merman`'s `parity-svg` feature, and monospaced code in the source view) were answered on 19 December 2026 and are decisions 19 to 21 in section 2.

The question milestone 1 raised, how opaque the window's glass should be, was answered the same day after the app was run on screen at 80%: 70% by default, and a setting in Settings → Appearance so that it can be changed, with more appearance settings to follow in the same place. It is decision 25.

The question milestone 3 raised, what adding an image by URL should do, was answered on 19 December 2026: download it once into `assets/`, and not keep the web address and load the image on every read. It is decision 26.

## 10. Sharing it

The app will be given to other people, so milestone 8 includes:

- Developer ID signing and notarisation, so the app opens on other Macs without warnings. This needs an Apple Developer Program membership. Built in milestone 8b as a workflow started by hand ([`release.md`](release.md)), and run with the certificate on 20 December 2026. A release from a version tag, with the Homebrew cask, was written the same day and has not run.
- A disk image attached to a GitHub Release, built by a workflow in this repository when a version tag is pushed, and a Homebrew cask in the user's tap that installs it (decision 29, 20 December 2026). This line said before that the download could be hosted at `russ.md`; a page there can still point to the release. The cask downloads from the release, so nobody else can install the app while the repository is private. None of this is built: milestone 8b's workflow is started by hand and attaches the image to its run, not to a release.
- An update check. This said at first a simple "new version available" notice, with Sparkle as a later step, and that whether it was needed beside `brew upgrade` was the user's to say. They answered on 20 December 2026 (decision 34): a copy installed by hand downloads the release and replaces itself, and a copy Homebrew installed is told and given the command. It is built (section 3.15, milestone 12), without Sparkle.
- A public repository under the MIT licence, with a README and the third-party licence notices the dependencies require, including those of the MPL-2.0 crates (decision 19). The notices were built with 8e on 20 December 2026: `scripts/notices.py` writes them from `Cargo.lock` into the bundle, and the README says where they are. Making the repository public is the user's.
- Apple silicon only. This line said a universal build if Intel Macs need supporting; the user dropped it on 22 December 2026 (decision 44).

Sharing also raises the bar on three risks in section 7: the absence of autocorrect, compatibility with writing tools, and how the app reads in VoiceOver all matter more for other people than for a personal tool.

## 11. Sources

Checked on 19 December 2026.

- GPUI: <https://gpui.rs/>, [installation](https://gpui.rs/docs/installation/), [macOS notes](https://gpui.rs/docs/platforms/macos/), [versioning](https://gpui.rs/docs/reference/versioning/), [crate](https://crates.io/crates/gpui), [repository](https://github.com/zed-industries/gpui)
- GPUI Kit: [repository](https://github.com/longbridge/gpui-kit), [crate](https://crates.io/crates/gpui-kit), [installation](https://gpui-kit.com/docs/installation), [components](https://gpui-kit.com/component), [editor](https://gpui-kit.com/component/editor), [textarea](https://gpui-kit.com/component/textarea), [text view](https://gpui-kit.com/component/text-view), [command](https://gpui-kit.com/component/command), [theme](https://gpui-kit.com/component/theme), [packaging](https://gpui-kit.com/docs/packaging)
- Zed crate licences: [`markdown`](https://github.com/zed-industries/zed/blob/main/crates/markdown/Cargo.toml), [`editor`](https://github.com/zed-industries/zed/blob/main/crates/editor/Cargo.toml)
- Supporting crates: [`global-hotkey`](https://crates.io/crates/global-hotkey), [`notify`](https://crates.io/crates/notify), [`tantivy`](https://crates.io/crates/tantivy)
- Diagrams: [`merman` crate](https://crates.io/crates/merman), [repository and README](https://github.com/Latias94/merman), [Zed's move to `merman`](https://github.com/zed-industries/zed/pull/57644), [`mermaid-rs-renderer`](https://crates.io/crates/mermaid-rs-renderer) (the alternative considered, 0.3.1, MIT, no release since July 2026), [GPUI's dependencies](https://crates.io/crates/gpui/0.3.0/dependencies), [mermaid.js](https://www.npmjs.com/package/mermaid)
- MCP: [`rmcp` crate](https://crates.io/crates/rmcp), [Rust SDK repository and README](https://github.com/modelcontextprotocol/rust-sdk), [specification 2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28) and its [changelog](https://modelcontextprotocol.io/specification/2026-07-28/changelog.md), [connecting local servers to Claude Desktop](https://modelcontextprotocol.io/docs/develop/connect-local-servers), [MCP in Claude Code](https://code.claude.com/docs/en/mcp), [`.mcpb` bundles](https://github.com/modelcontextprotocol/mcpb)
- Earlier versions of a note, checked on 22 December 2026: [`gix`](https://crates.io/crates/gix) and [what gitoxide has built](https://github.com/GitoxideLabs/gitoxide/blob/main/crate-status.md), [`git2`](https://crates.io/crates/git2) and [libgit2's licence](https://github.com/libgit2/libgit2/blob/main/COPYING), [`rusqlite`](https://crates.io/crates/rusqlite), Obsidian's [File recovery](https://obsidian.md/help/plugins/file-recovery), and a report of [iCloud Drive renaming a `.git` folder](https://developer.apple.com/forums/thread/123145)
- MCP prior art: [Bear 2.8](https://blog.bear.app/2026/04/bear-2-8-bearcli-claude-connector-and-mcp-server/), [`mcp-obsidian`](https://github.com/MarkusPfundstein/mcp-obsidian), [reference filesystem server](https://github.com/modelcontextprotocol/servers/tree/main/src/filesystem), [`basic-memory`](https://github.com/basicmachines-co/basic-memory), [CVE-2025-53109](https://nvd.nist.gov/vuln/detail/CVE-2025-53109)
- Reference apps (source read at Quiet.md commit `89ef3b8` and Velotype commit `07a24a9` for milestone 0): [Quiet.md](https://github.com/s1dashu/quiet-md), [Velotype](https://github.com/manyougz/velotype) and its [announcement thread](https://users.rust-lang.org/t/velotype-a-native-rust-markdown-editor-built-for-wysiwyg-writing/140046), [MarkForge](https://github.com/rescenedev/markforge)
- Building and signing, checked on 20 December 2026 for milestone 8b: GitHub's [Actions runner pricing](https://docs.github.com/en/billing/reference/actions-runner-pricing), [billing for Actions](https://docs.github.com/en/billing/concepts/product-billing/github-actions), [hosted runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners), [dependency caching](https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching) and [limits](https://docs.github.com/en/actions/reference/limits), and the [runner images](https://github.com/actions/runner-images) repository for what each image holds; Apple's [Notarizing macOS software before distribution](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution), [Customizing the notarization workflow](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow), [Resolving common notarization issues](https://developer.apple.com/documentation/security/resolving-common-notarization-issues), [Hardened Runtime](https://developer.apple.com/documentation/security/hardened-runtime), [`SMAppService`](https://developer.apple.com/documentation/servicemanagement/smappservice), the [Information Property List](https://developer.apple.com/documentation/bundleresources/information-property-list) reference and [Icon Composer](https://developer.apple.com/icon-composer/); GPUI Kit's [packaging guide](https://gpui-kit.com/docs/packaging). The versions of the three GitHub actions and the commits they are pinned to were read from each action's repository with `gh`.

Versions and licences for `gpui`, `gpui_platform`, `gpui-kit`, `gpui-component`, `global-hotkey`, `merman` and `rmcp` were confirmed directly against crates.io, as was GPUI Kit's `runtime_shaders` setting. What `merman` covers comes from its own README, and that Zed uses it from Zed's pull request. The MCP specification revision and `rmcp`'s use of Tokio come from the SDK's README. The remaining facts about diagrams, MCP clients and prior art were gathered by a research pass on the same day and have not each been re-read; the ones the build depends on are re-checked when their milestone starts. The component capabilities came from the GPUI Kit documentation; the ones this plan leans on were tried in code in milestone 0, and [`spikes.md`](spikes.md) says which were and which were not.
