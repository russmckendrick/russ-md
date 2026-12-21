# Inline editor and window review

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
| Two long trees competed for space and the wider switch squeezed out the note path. | Folders and Tags fold independently. Tags starts closed and opens on a tag selection. The week strip compacts and hides the path when space is tight. The sidebar reveal, formatting bar and switch respect Reduce Motion. |

## What to check again

1. **Long notes.** Inline still prepares the reader’s text and parses the whole note on the main thread after edits. The table change removes repeated work but does not establish the 10,000-line typing target. Measure parsing and layout separately before changing either. Source remains available immediately.
2. **Position mapping.** Custom content without exact spans still uses alignment. Test nested marks, escaped pipes, images beside text and composed characters in wrapped lines. A footnote definition still appears where it is written in Inline and at the end in Read. Following a footnote mark in Inline remains open.
3. **Writing tools and accessibility.** The underlying editor still owns accessibility focus. Its offscreen layout differs from the visible text. Test VoiceOver, LanguageTool and a real input method on the installed app. The driver cannot establish compatibility.
4. **Window behaviour.** The sidebar sections keep their state for the window’s lifetime. A long tree still builds all its open rows. Check large libraries, glass contrast on different desktops and movement at normal speed with the system setting.

## Verification

The GPUI driver used isolated notes and settings under `target/`. Paper Light and Paper Dark were compared with the Paper Glass reference. The same note was viewed in Inline and Read with a table, heading, repeated link text and tasks. At 860 × 650 the seven days and all three choices fit. At 1280 × 820 the path was visible. The driver also exercised the Reduce Motion override, sidebar disclosure, selection, Escape, switching, typing, Tab between cells, task toggles and undo. After undo the sample file matched its original bytes. The driver sent the replacement one character at a time and undo took two steps.

Unit tests cover source offsets and cell mapping through the actual parser, word and line selection in both directions, cached grid lookups and View menu labels. The driver does not display native menus or the live window blur.
