# Inline editor and window review

For the current window, see the [Pro scope](apple-notes-pro.md) and compare [Source](mockups/pro.html#source), [Inline](mockups/pro.html#inline) and [Read](mockups/pro.html#today). Source now has a monospaced gutter with visible fold arrows. The three views share the position of the visible section. Inline and Read use a centred column inside a pane-wide scroll area. The following review records the earlier implementation and its regression cases.

21 December 2026. The review covered the note switch, both editors, the reader, the sidebar and the week strip. The aim was to keep the note in place, make typing and selection predictable and leave the sidebar easier to scan.

## What changed

| Finding | Change |
| --- | --- |
| Choosing Inline meant leaving the note for Settings. The old switch assumed the other segment was always the starting point. | Source, Inline and Read share the switch, the View menu and the command palette. The raised segment moves from the previous choice. Source is the default and the existing preference still works. Read is temporary and ⌘E returns to the last editor. |
| Switching editors could leave a selection highlighted while typing had no effect. | An explicit editor choice focuses the shared editor. Both editors keep the same text, selection, undo history and save path. |
| A click after a link could place the caret in its hidden address. This was especially easy to miss when the same word occurred in both places. | Paragraphs and cells use the parser’s source ranges, mapped back through the reader’s changes for tags, wiki links and tasks. The regression test includes front matter, a repeated word, an entity and accented text. |
| A second-level heading was a custom block. Inline knew its bounds but had no character positions. | The reader passes the heading’s laid-out text to the editor. Both views use the same heading measurements, body type, margins, code insets and task box geometry. |
| Revealing markdown moved text between the first and second clicks. On the test heading, double-clicking “heading” selected “a”. | The first press records the character under the pointer. Double and triple clicks select from there and a drag extends by whole words or lines. Escape dismisses the formatting bar without clearing the selection. |
| A click well to the left of a task could tick it. A task in the active list lost its clickable box. | Inline uses the box the reader draws. The bracketed task marker also works while the list shows its markdown. |
| Looking up a cell parsed the whole note repeatedly. | Inline builds one table index per text revision and reuses it to draw cells, move the caret and check cell boundaries. |
| Two long trees competed for space and the wider switch squeezed out the note path. | Folders and Tags fold independently. Tags starts closed and opens on a tag selection. The app remembers both disclosures and builds only nearby tree rows. Ordinary notes show their path and daily notes show the date with day arrows. The sidebar reveal, formatting bar and switch respect Reduce Motion. |

Inline and Read use the Todo tick stroke and a shared clock that starts on the first frame. Both keep completed items visible. Unticking retraces the stroke in all three views. Reduce Motion fades it out. Reopening a Todo skips the hold and collapse, leaving the task in place. Inline can reparse a simple task list independently, retaining its leaf keys. Lists with references or nested content still use a full parse when ticked.

## Long notes

The driver opened a synthetic 10,012-line note under `target/`, went to the end, moved up twice and typed four characters. With `RUSSMD_DRIVER_PROFILE=1` the driver build reports the time from the start of Inline render to prepaint. This includes updating positions, building elements and requesting layout. It excludes the rest of the editor, painting, background work and saving.

| Note and build | Foreground work per edited frame |
| --- | --- |
| 165,408 bytes, debug before this pass | 1.19–1.21 s |
| Same text, debug with blank rows enabled | 9.1–9.6 ms |
| Same text, optimised driver | 1.1–1.6 ms |
| 694,118 bytes, optimised driver, longer wrapped paragraphs | 3.2–5.8 ms |

The wider sample also took two Returns, three more characters and five Backspaces. Both files matched their inputs byte for byte after removing the four intended characters. A large scroll after jumping to the top showed the expected intervening sections.

When opening a note of at least 32 KiB in Inline, the loader prepares the reader’s blocks off the main thread. Typing shows the active source immediately, shifts following offsets and updates the affected table. One background task checks the full Markdown and discards obsolete results. Non-local formatting may settle after a pause. Measured heights stand in for distant blocks, with the caret destination always laid out.

A follow-up test timed eight individual typing commands near the end of the 165,408-byte note with spelling enabled. The median debug driver round trip fell from 60 ms to 35 ms. The optimised driver took 31 ms for typing and 25 ms for scrolling. These include command and frame scheduling overhead. The debug scrolling measurements showed no improvement.

Ordinary single-line edits reuse the rest of the Markdown scan and spelling results. The hidden Source editor no longer builds its own styles or checks spelling again in large Inline notes. Source gets both back when selected. Title lookup stops at the first level-one heading. Indexing advances through the lines once for tasks and once for headings.

The first layout still measures the whole note. Switching from Source without a prepared parse, changes spanning many blocks, edits to front matter and some structural table changes can still require a full foreground parse. A single very large block is still laid out as a unit. The timings cannot establish the no-dropped-frames target on a live display.

### Repeating the long-note check

Create a fresh sample under `target/` from the repository root. This produces the 165,408-byte fixture with 910 open and 910 completed tasks.

```python
from pathlib import Path
from tempfile import mkdtemp

root = Path(mkdtemp(dir="target", prefix="inline-check-"))
for folder in ("notes", "data", "clients"):
    (root / folder).mkdir()
section = (
    "## Section {i}\n\n"
    "A paragraph with **strong** and *emphasis* in the middle.\n\n"
    "- [ ] Task {i}\n- [x] Done\n\n"
    "More text to edit near the end of the section.\n\n"
    "Another line of ordinary text.\n\n"
)
text = "# Long\n\n" + "".join(section.format(i=i) for i in range(910))
assert len(text.encode()) == 165408 and text.count("\n") == 10012
(root / "notes/Long.md").write_text(text, encoding="utf-8")
(root / "data/settings.json").write_text(
    '{"editor_style":"inline","spell_check":true}', encoding="utf-8"
)
print(root)
```

Build with `cargo build --features driver`. Point `--notes`, `--data-dir` and `--clients-home` at the notes, data and clients folders under the printed path and pass `--no-hotkeys`. Set `GPUI_KIT_DRIVER=stdin`, `GPUI_KIT_DRIVER_SIZE=1280x820` and `RUSSMD_DRIVER_PROFILE=1`. Open Long from All notes, allow the initial layout to settle, click in the note and send `key cmd-down up up`. Time each of eight `type a` commands through its reply. Repeat with `key left`, `scroll 740 520 0 110` and `key right`. Compare medians on the same build profile. Check the saved file for just the intended edits. Use a fresh sample for each run.

For a separate visual check, toggle a box away from the caret, switch between Source, Inline and Read, then change the width. Check line wrapping and task positions after each change. The full-width option keeps the saved line width for switching back.

## Positions and line breaks

Inline, Read and the index used to switch views opt into the same parser setting. It keeps single line breaks in prose and adds a row for each blank line between top-level blocks. Parsing the gaps leaves fenced code and the internals of lists and tables alone. A blank row has a caret stop even when it has no text. The end marker only adds the newline it needs. The first blank row after a block is drawn short (`SEPARATOR` in `reader.rs`), in both views and while the caret is on it; `inline::separates` must agree with the parser on which rows those are, and a test compares the two. These transformations affect the display only.

Tests cover leading and trailing rows, LF and CRLF, blank rows after lists and tables, nested marks, escaped pipes, an image beside text, combining accents and repeated footnotes. Inline follows numbered references and returns using the reader’s targets. Definitions stay where they were written in Inline and are gathered at the end in Read. Custom content without source spans still uses alignment.

An image or a file with a line to itself never shows its markdown because the caret is in it, and nor does a diagram that draws (`workspace/inline/pictures.rs`). It has no text geometry, so moves, hits and scrolling use the bounds of its block. Selecting anything must not move what is not selected: compare a screenshot before and after Select All.

A diagram is selected as an image is, and then by its parts (`workspace/inline/diagrams.rs`). What is known of the selected one, its `Board`, is made again whenever its source or the theme changes. In a long note the block is redrawn only when the background parse returns, so until then the board keeps the old drawing and the old selection, and refuses a second edit. Turn a place on the screen into a place in the drawing with `fitted`: for one frame after an edit the box can have the old height. Do not write to a diagram whose text in the note is not the source it was read from, which is so for one indented in a list.

## Remaining manual checks

The driver exercised AppKit composition through marked text, Chinese characters and accents. It returned the same character index at the reported caret position. Live input methods, LanguageTool and VoiceOver still need testing on the installed app. Accessibility focus belongs to the underlying editor, whose layout differs from the visible text. Check window blur on different desktops and motion at normal speed with the system setting.

## Verification

The GPUI driver used isolated notes and settings under `target/`. Paper Light and Paper Dark were compared with the Paper Glass reference. The same note was viewed in Inline and Read with a table, heading, repeated link text and tasks. At 860 × 650 the date, arrows and all three choices fit. At 1280 × 820 the weekday was visible too. The previous day opened without creating a file and the date revealed the calendar. The driver scrolled a sample tree of 550 folders, followed a repeated footnote reference, clicked an empty line and typed across new rows in Paper Dark. Inline and Read showed the same line spacing. The driver also exercised the Reduce Motion override, sidebar disclosure, selection, Escape, switching, typing, Tab between cells, task toggles and undo. After undo the sample file matched its original bytes. The driver sent the replacement one character at a time and undo took two steps.

Unit tests cover source offsets and cell mapping through the actual parser, word and line selection in both directions, cached grid lookups and View menu labels. The driver does not display native menus or the live window blur.
