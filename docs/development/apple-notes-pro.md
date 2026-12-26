# Russ.MD interface refresh

Agreed direction, 26 December 2026. Apple Notes Pro is the working name for the design. The product stays Russ.MD. This plan covers the native Mac app. The website, command, terminal, MCP protocol, Markdown format and published export styles keep their existing contracts.

## What to build

Keep navigation, note list and document side by side. Give navigation a subtle material, the list a quieter surface and the document an uninterrupted background. Use the Mac system face for the interface, a user-chosen reading face and a proper monospaced Source editor. The selected note should be obvious even when the caret is in the document. Preserve the user's themes and accent.

Keep the sliders button at the top of the sidebar by the traffic lights. Keep the three-way Source, Inline and Read control. Omit document tabs, the decorative illustration, journal label, permanent formatting strip and redundant title or path. Inline and Read should be recognisably the same page. Only Source gets a gutter and editor status.

Two live app surfaces take precedence over the proposed mockup. Settings stays a separate window with the current navigation and groups. Explore stays the existing moving map on glass, including its focused view. The mockup's appearance switch and page picker were for comparing designs. Do not ship them as controls above the window. Keep native menus, shortcuts and existing features even when the mockup used a placeholder.

## Delivery

Milestone 23 is split into independently runnable parts. Work through them in order. Each part includes its own design updates, tests, release note for visible changes and reviewed screenshots. Keep the work separate from outstanding earlier features. Prefer one small change to the existing components over parallel implementations of the app.

### 23a. Note list hierarchy

- [x] Built on 26 December 2026. Checked the guide images in Paper Light and Paper Dark, plus rename, joined selection and Trash in Paper Dark. Unit tests cover the accent choices and increased contrast. Cloud placeholders and VoiceOver still need a manual pass.

Start with the full three-column daily note. Set titles in the system semibold face across the note list, rename field, drag preview, Trash and search results. Give the selected note an accent tint derived from its theme. Preserve the distinction between selection, hover, drag target, inactive window and keyboard focus. Keep the row height, text truncation, joined selection shape and existing sort order for this first comparison.

Check the title against a long daily date, emoji, a cloud placeholder and multi-selection. Check both appearances, custom accents and Increase Contrast. Compare with the existing guide images before changing the surrounding surfaces. Start in `workspace.rs`, `workspace/search.rs`, `workspace/trashed.rs`, `theme.rs` and the derived colours in core.

### 23b. Window, sidebar and navigation

- [x] Pro Light and Pro Dark are the new defaults. Existing theme choices stay in force. The window keeps day and folder navigation, with the last note restored on returning to All notes from Todo, Links or Explore.

Align the sidebar controls, list title, compose and search controls, day navigation, mode switch and note menu along one toolbar baseline. Reduce the inset and shadow around the document. Preserve native traffic-light clearance and draggable space in every column configuration. Keep Settings at the top and Trash at the foot. Use existing theme-derived colours to distinguish destinations, preserve custom folder icons and colours, and separate counts from names. Keep folders and tags independently collapsible.

Use `main_window.rs`, `workspace/columns.rs`, `header.rs`, `list_header.rs` and the shared navigation row. Verify narrow split windows, full screen, focus mode, resizes, saved column widths, external files, standalone notes, inactive windows and restored sessions. Clicking a destination must preserve its useful selection when returning. A folder and its namesake destination must remain distinguishable.

### 23c. Browsing and search

- [x] Added a search control, shorter snippets and folder context. Date groups follow the sort key, preserving pinned notes and the existing daily month groups.

Put the search affordance in the note list and keep the existing command palette and full-text search routes. Show a short snippet and useful location and date metadata. Group by date when sorting by date, with appropriate headings for pinned notes. Preserve name sorting, manual order, folder descriptions, saved searches, snippets from attachments and the distinction between a missing file and a cloud download. Avoid per-frame filesystem access.

Test keyboard and pointer navigation across group boundaries, rename, multi-select, drag to folders and Finder, restore from Trash, and ⌘K followed by Escape. Opening a search match must still reveal the right line, file, PDF or image. Check empty, loading, no results, unavailable and error states. Measure list scrolling with 5,000 notes.

### 23d. Settings and typography preferences

- [x] Added Source controls to Editor and compatibility tests for existing settings.

Use the current `settings_window.rs` and its eleven pages in order. Keep General, Appearance, Editor, Shortcuts, Quick add, Todos, Links, Templates, Notes folder, Terminal and AI access. Preserve the existing theme previews, custom themes, accent picker, grouped forms, explanations and system appearance following. Keep the app menu, ⌘, and sidebar button on the same action.

Add a Source group to Editor. Offer a monospaced face and size, line numbers, status visibility and a theme that initially follows the window. Keep reading width and font independent. Add each preference with its working feature in 23e. Test old settings files and round trips before exposing new controls. A Source theme change must leave the sidebar, rendered document, terminal and exports alone. Check every pane at the current window size and larger text, including keyboard traversal and disabled controls. Leave AI permissions unchanged.

### 23e. Source

- [x] Added a full-width Source editor with logical line numbers, fold candidates and cursor position.

First prove that the editor can supply visible line positions and folds without duplicating its buffer. Use the existing syntax scan, code tokens, folding actions and editor selection. Resolve the Source font, width and palette independently of the reader. Align line numbers with logical lines, leaving soft-wrap continuations unnumbered. Add a quiet current-line wash, fold controls and optional line and column status. Distinguish heading marks, links, front matter and fenced languages. Keep file tabs out.

Test Unicode, composed characters, tabs, CRLF, wrapped lines, hidden ranges, very long lines, scrolling, find, spelling, writing tools, input methods and undo. Verify line and column values against the caret. Opening a note and switching views must not edit it. Profile a large file with the gutter enabled and disabled. Resolve any editor limitation explicitly before changing a vendored dependency.

### 23f. Read and Inline layout

- [x] Unified screen headings and removed rules in Inline and Read.

Give `reader.rs`, `workspace/reading.rs` and `workspace/inline.rs` one scale for headings, paragraphs, blank lines, lists, task rows and code. Use the same column from `NoteType::column()` for the content and scrollbar. Replace repetitive heading rules with spacing. Show one document title. Retain daily navigation and calendar access. Keep tags and links legible, checkboxes consistent and controls available to the keyboard. Keep formatting contextual.

Compare the daily note and Kitchen sink at the same width in both views. Check tables, callouts, maths, diagrams, quotes, media, attachments, footnotes, embeds, folded sections and full width. Compare print, PDF and HTML output separately so a shared renderer cannot silently change an export.

### 23g. Editing and view transitions

- [x] Mapped simple Inline spans to source and reused the file viewport anchor between modes.

Start with the two reproduced failures. Clicking bold text in Kitchen sink should reveal only the relevant formatting. A heading marker must not displace the title. Scrolling to a Rust sample in Read then choosing Source should keep that section visible even when the last edit was at the top. Track a source range and its viewport offset independently of the saved selection. Define behaviour when the old caret is off screen and test the first keystroke explicitly.

Use parser ranges for source-to-display mappings. Preserve one editor buffer, undo stack, save path and selection. Check link destinations, repeated words, emoji, accents, task clicks, multi-block selections, drag, double click, tables and IME composition. Preserve the large-note work in [the Inline review](inline-review.md). Measure open, near-end typing, scrolling and a distant task click separately with the 10,012-line sample, spelling on, in the same optimised profile before and after.

### 23h. Today, Todo and calendars

- [x] Refined Today and Todo typography, quick entry and the calendar’s unscheduled list.

Retain Today, its popover calendar and day navigation. Improve quick entry and group headings. Share the tick animation with both document views. Keep completion independent of saving and hide finished rows only in Todo. Preserve due dates, repeats, snooze, reminders, filters and existing shortcuts. Give unscheduled tasks a readable, expandable list beside or below the calendar according to available width.

Test an entirely unscheduled set, busy weeks, empty months, overdue and repeated items, drag onto a date, reversal during animation, Reduce Motion and opening the originating note. Compare month and week views with the same selected day.

### 23i. Saved links, note tools and Explore

- [x] Updated Links cards and rows, search, note details, version headings, tags and Trash. Retained Explore’s map and focused layout.

Carry spacing, selection and controls through Links grid, list, collections, saved reader, link details, note info, backlinks, earlier versions, diagram editing and media overlays. Preserve the visible distinction between a saved page and a link between notes. Verify offline, missing picture, failed fetch and empty states, and version comparison and restore using disposable data.

Use [the map](../images/explore-light.png) and [the focused view](../images/links-dark.png) as Explore references. Keep the open glass surface, small folder-coloured dots, restrained labels and links, footer legend, counts and zoom. Preserve existing positions and motion into the focused note, incoming links on the left, outgoing on the right, context excerpts and paging. Limit styling to proven legibility issues and shared controls. Omit the dotted panel and boxed labels from the prototype.

Compare both modes at identical zoom and data before and after. Test pan, pinch, pointer-centred zoom, folder fading, keyboard traversal, Escape, a changed note and Reduce Motion. Repeat the existing 71-note and 5,001-note scenarios. Keep graph layout off the UI thread and retain drawing limits.

### 23j. Secondary windows and system surfaces

- [x] Updated capture and quick entry, first run, customisation, shared buttons and Settings previews.

Check capture, menu bar quick entry, standalone note windows, first run, folder chooser, import, templates, customisation, About, notices, updates, confirmations and errors. Reuse the typography, controls, focus treatment and disabled states. Keep native panels, menu actions, sharing and shortcut behaviour. Check dismiss and return focus, small displays, multi-display capture, unsent text, missing permissions and external file ownership. Use isolated data and simulated failures.

### 23k. Whole-app review

- [x] Reviewed the running app and refreshed the 38 Mac guide images. See the verification record below for remaining manual checks.

Compare all six combinations of view and appearance on the same daily note and a complex note. Review Settings and Explore against their original windows. Check all bundled themes, custom theme fallback, accent choices, VoiceOver, keyboard-only operation, Increase Contrast, Reduce Transparency and Reduce Motion. Confirm no clipping, stale focus, unintended text changes or scroll jumps. Record measurements, screenshots, known gaps and manual checks still outstanding.

Run the local build, tests, Clippy and formatting checks. Refresh and inspect the guide images with the isolated driver, update user guidance and check release notes. A release remains a separate decision.

## Verification on 26 December 2026

The checkboxes record implementation. The test lists above describe the intended coverage. Only the checks below are claimed for this pass.

- Ran the local debug build, tests (1,266 passed, seven ignored), Clippy for all targets and rustfmt. The debug linker warned about compact unwind information. No dependency or vendor changes.
- Used isolated driver folders. Compared the same daily note and Kitchen sink in Source, Inline and Read in both Pro appearances. Checked Paper Light and Dark and sampled Source in the other thirteen bundled themes. Checked Increase Contrast with the gutter and cursor status turned off and dark Source in a light window.
- Checked that the Source shortcut folded and reopened a section. The editor keeps the boundary rows visible, so headings end one row beyond the last line they hide. The first heading that names the note is exempt. Source folds are temporary. Checked the cursor display after a click and movement.
- Clicked bold text and the title in Inline. With the Rust block on screen in Read, Source still showed the sample. The exact top row varies with block layout and wrapping. Typing goes to the existing selection and scrolls back to it. Undo restored the original Kitchen sink bytes in both appearances. Some markup, including unresolved footnotes, can still show while editing.
- Compared Month and Week and expanded 30 unscheduled tasks. Checked Links with and without saved pages, both layouts, the saved reader, note info, history and the folder chooser. Reviewed all eleven Settings panes at 720 × 620 in Pro Light and Dark, first launch and quick capture. Checked Explore with 71 and 5,001 notes and the focused view in the guide. The graph layout and the Settings navigation were retained.
- Regenerated and reviewed 19 pairs of guide images with the driver. The untracked local review gallery is in `target/refresh-check/index.html`. The guide images in `docs/images` are the durable record.

### Long note

Used the [10,012-line sample](inline-review.md) with spelling on in the unoptimised driver at 1280 × 820. Times are milliseconds to a driver reply. Enter measures dispatch from the palette, excluding background completion. Typing and scrolling are medians of eight commands each.

| View | Enter | Type near end | Scroll |
| --- | ---: | ---: | ---: |
| Inline | 16.8 | 50.5 | 44.3 |
| Source with line numbers | 16.6 | 74.7 | 20.1 |
| Source without line numbers | 16.9 | 70.8 | 18.4 |

The separate Inline task click on line 9,984 took 1,769 ms with the caret on line 10,011. All three files matched the original after accounting for eight inserted characters and that single tick. This slow case needs an optimised before and after comparison. The debug timings do not establish a release performance change.

### Still to check

A signed Mac session is still needed for writing tools and cross-application behaviour. VoiceOver, input methods, keyboard traversal of every control, system Reduce Transparency, multi-display capture, menu bar entry, external ownership, Finder drag and drop, reminders and real trackpad gestures have not been verified here. The driver ran with reduced motion. Live print, PDF, HTML, restore, failure paths and the full custom-theme and accent matrix have not had a separate manual pass. There was no release or installation.
