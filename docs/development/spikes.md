# Russ.MD — milestone 0 spike findings

Written 19 December 2026, at the end of milestone 0 of the [development plan](plan.md).

Each section gives the question, what was tried, the answer, the evidence (what was run and what was seen), and what it changes in the plan. The spike code is in [`spikes/`](../../spikes/) and is throwaway.

Everything here was run on the development Mac: Apple silicon, macOS 27.3, the Command Line Tools without Xcode, Rust 1.100, `gpui` 0.3.0 and `gpui-kit` 1.0.0. Spikes 6 to 8 came later. Spike 6 needs Xcode, and spike 7 needs one tool of it.

## Summary

| # | Question | Answer |
|---|----------|--------|
| - | Does a blank GPUI Kit window build and run with only the Command Line Tools? | Yes. |
| 1 | Is `Editor` good enough for prose? | Yes. `Textarea` is not needed as a fallback. One design rule cannot be met with it: monospaced fenced code in the source view. |
| 2 | Does `global-hotkey` work with GPUI, and can a panel float and take focus without the main window coming forward? | Registration and the panel work, measured from inside the process. A real key press, real typing and a full-screen app still need a person to check. |
| 3 | Does `TextView` render strikethrough, footnotes and local images, and can a plugin replace a code block? | Yes to all four. |
| 4 | Can `merman` draw the six diagram types in theme colours, and how should they be painted? | Yes, from the nine tokens. Paint the SVG through GPUI's `resvg`. With default features only, some common Mermaid syntax is refused; one optional feature that adds no new crates fixes that and needs a decision. |
| 5 | What would the inline editor take? | About 6,000 to 10,000 lines plus tests if built on a GPUI Kit API the plan did not know about; 25,000 to 35,000 if built from GPUI's text layout as the reference apps did. |
| 6 | Can a GPUI Kit app on iOS open, edit and save a note, and keep hold of a folder outside the app? (Added 26 December 2026.) | Yes to the first, in the simulator, with `core` unchanged. Yes to the second, on an iPhone, with a folder in iCloud Drive. The iOS backend is not ready to release on: the up arrow onto a blank line ends the app, and VoiceOver has nothing to read. |
| 7 | Can Shortcuts actions and a Share extension be built by a script and signed inside the app? | Yes, both, with no Xcode project. The actions are Swift and need one tool of Xcode's; the extension is Rust. It must be sandboxed, so it hands over through an address of the app's, and it works from Safari. An action needs an app signed with a team, and running one is not yet seen. Nor is notarising. |
| 8 | Can the app have widgets, built by a script? (Added 31 December 2026.) | Yes, in Swift, with the Command Line Tools alone, and macOS takes them. One that is placed by hand has not been seen yet. |
| - | Which bundled themes does GPUI Kit already ship? | None of the named ones. Its theme format can carry the nine tokens. |

What a person still needs to check, and the decisions that are now needed, are listed at the [end](#not-verified).

## The workspace and the blank window

**Question.** Does a GPUI Kit window build and run from `crates/app` with only the Command Line Tools?

**What was tried.** The workspace in section 5.3 of the plan was scaffolded with `crates/core`, `crates/app` and `crates/mcp`, with `gpui-kit` pinned to `=1.0.0`. The app opens one 1200 × 760 window titled Russ.MD.

**Answer.** Yes. No part of the build asked for Xcode or the `metal` compiler.

**Evidence.**

- `cargo build` finished in 41 seconds from a cold cache. `cargo test` and `cargo clippy --all-targets` pass.
- `target/debug/russmd` was launched. The system window list showed a window owned by `russmd`, on screen, titled Russ.MD, 1200 × 793 including the title bar. A screenshot of that window showed the title bar with the traffic lights and the centred placeholder text.
- `russmd-mcp` prints a one-line notice to standard error and exits with status 1. It writes nothing to standard output.

**What it changes.** Nothing. The Xcode risk stays as written: runtime shader compilation works, and its launch cost is measured in milestone 8. It was, on 20 December 2026: about 115 ms the first time the app runs, and half a millisecond after that, because macOS keeps the compiled shaders (the plan, section 7).

**A tool worth knowing about.** GPUI Kit has a `driver` feature for debug builds. With `GPUI_KIT_DRIVER=stdin` the running app reads commands (`click`, `type`, `key`, `scroll`, `screenshot`, `quit`) and acts on its own windows without coming to the foreground. Most of the evidence below was gathered this way. Its screenshots are rendered off screen, so they do not show the system blur behind a window. `crates/app` has an optional `driver` cargo feature for the same purpose; it is off by default.

## Spike 1: `Editor` for prose

**Question.** Is GPUI Kit's `Editor` good enough for writing prose: soft wrap, typing feel, input methods, undo and a 10,000-line note? If not, how does `Textarea` compare?

**What was tried.** [`spikes/editor`](../../spikes/editor/) opens either component on a generated note of 10,003 lines (710,725 bytes) of prose with headings, tasks, wiki links and fenced code, in a 640-point column in the system font at 15.5 / 1.75. It styles the note as section 6.3 of the design asks, using `Editor`'s text decorations, and has a benchmark mode that times edits, frames and scrolling.

**Answer.** Yes. `Editor` wraps prose, takes styled ranges, undoes correctly and stays far inside a frame on a note ten times the target length. `Textarea` is a little faster and has no styling; there is no reason to fall back to it.

**Evidence.**

- Soft wrap is on by default for both components. Screenshots show the note wrapped in the column in a proportional font.
- Styled ranges work without Tree-sitter: marks in `muted`, heading lines at weight 700, done tasks struck through, wiki links in the accent.
- Text typed through the driver was inserted at the clicked position and the paragraph re-wrapped. `⌘Z` returned a frame with no pixel different from the frame before typing. `⌘↓` moved to the end of the note and typing continued there.
- Timings from a release build, 10,003 lines, median of repeated runs. These are the time to lay out and paint a frame on the CPU; they do not include the GPU presenting it.

| Measure | `Editor` | `Textarea` |
|---------|----------|------------|
| Create the editor with the note loaded | 0.44 ms | - |
| Scan the note and apply all styled ranges | 0.87 ms | - |
| One insert | 0.13 to 0.16 ms | - |
| Frame after an insert | 0.29 to 0.39 ms (worst 0.75 ms) | 0.19 to 0.29 ms |
| Re-style the whole note after an edit | 0.83 ms | - |
| One scroll step | 0.34 ms (worst 0.63 ms) | - |

- At 50,000 lines `Editor` took 0.45 to 0.52 ms a frame and 4.7 ms to re-style the whole note.
- Input methods: a test in the spike drives `EditorState` through GPUI's input handler the way macOS does: set marked text, replace it while composing, then commit. It passes. GPUI Kit has its own composition tests too.

**Limits found.**

- **One font per editor.** A decoration can set colour, weight, italics, background, underline and strikethrough, but not a font family or a size. So the source view cannot show fenced code in a monospaced font at 13.5 as section 6.3 of the design asks. A background on the code lines is possible. This is a design rule the stock component cannot meet, and it needs a decision.
- **Tree-sitter markdown highlighting fights the design.** With the `markdown` language on, heading text takes the theme's syntax colour and backticks are not muted where a syntax colour wins. Our own decorations with no language set give the design's look and are cheap (under 1 ms for the whole note).
- Fenced code shows an indent guide by default.

**Also found.** GPUI Kit has a `SpellChecker` trait that the editor calls for misspelled ranges and suggestions. Nothing implements it for macOS, but it is the hook a bridge to `NSSpellChecker` would plug into.

**Not checked.** A real input method with its candidate window, and how typing feels under the fingers. Both need a person at the keyboard.

**What it changes.** Stage 1 of section 5.2 stands, with our own decorations in place of Tree-sitter highlighting and without the `Textarea` fallback. The editor risk drops. The spell-check risk changes from "possible" to "there is a hook".

## Spike 2: global hotkeys and the floating panel

**Question.** Does `global-hotkey` 0.11.0 work alongside GPUI's event loop? Can a floating panel appear over other apps, including a full-screen one, and take keyboard focus without bringing the main window forward?

**What was tried.** [`spikes/hotkey`](../../spikes/hotkey/) registers `⌃⌥Space` and `⌃⌥T` from inside GPUI's `run` callback, which is on the main thread. The crate's event handler forwards each event into a channel, and a GPUI foreground task awaits the channel and updates the app.

```mermaid
flowchart LR
    key["Key press"] --> carbon["Carbon hot key handler<br/>(global-hotkey)"]
    carbon --> channel["Channel"]
    channel --> task["GPUI foreground task"]
    task --> panel["Open or close the panel"]
```

The panel is a GPUI window of kind `WindowKind::PopUp`, 580 × 170, with a blurred background and a focused `Textarea`. `Esc` closes it and keeps the draft. The spike asks AppKit directly what the resulting windows are, and has a self-test mode that opens the panel on a timer in place of a key press.

**Answer.** Registration works and the panel is the right kind of window, with no native shim. What could not be done without a person is listed below.

**Evidence.**

- Both hot keys registered without error while GPUI's event loop was running.
- GPUI's `WindowKind::PopUp` on macOS creates an `NSPanel` with the non-activating style, at pop-up window level, set to join all Spaces and to sit alongside full-screen windows. Read in GPUI's source and then confirmed on the live window:

| Property asked of AppKit | Panel | Main window |
|--------------------------|-------|-------------|
| Is an `NSPanel` | yes | no |
| Window level | 101 (pop-up) | 0 |
| Key window | yes | no |
| Non-activating style | yes | - |
| Joins all Spaces, full-screen auxiliary | yes, yes | - |

- With the main window sent behind other apps' windows and the panel then opened, the main window stayed where it was in the window order (third of four ordinary windows) and did not become key. The frontmost app, as the system reports it, remained the other app.
- The panel's first frame was presented 37 to 49 ms after the request, in a debug build. The target is 100 ms.
- Text typed through the driver appeared in the panel. `Esc` closed it and the draft was kept.

**Limits found.**

- GPUI has no call to hide a window and show it again. The panel is closed and re-created each time; at 37 to 49 ms that is acceptable, and the draft lives outside the window.
- An app with no windows stays alive on macOS by default in GPUI, which is what the capture panel needs.

**Not checked.**

- **A real key press.** macOS would not let this session post synthetic key events (it is not trusted for Accessibility), so the path from a physical `⌃⌥Space` to the handler was not exercised. Registration succeeding is strong evidence, not proof.
- **Typing into the panel from the keyboard** while another app is frontmost. The panel reports itself key, which is what decides where keys go, but nobody typed.
- **Over a full-screen app.** The window has the collection behaviour that allows it. It was not seen there.
- **How the blur looks.** Driver screenshots do not show it.

To check all four: `cd spikes && cargo run -p spike-hotkey`, put another app in full screen, press `⌃⌥Space`, type, press `Esc`.

**How Quiet.md does it.** It does not use `global-hotkey`. It calls Carbon's `RegisterEventHotKey` itself, in about 55 lines, and hands the event to GPUI with a foreground spawn: the same delivery shape as the spike. Its quick-note window is an ordinary window that activates the whole app, so it is not a model for the panel.

**What it changes.** The `objc2` shim in the risk table is no longer expected to be needed. The risk narrows to the four checks above.

## Spike 3: `TextView` and block plugins

**Question.** Does `TextView` render strikethrough, footnotes and local images? Can a `MarkdownPlugin` block plugin replace a fenced code block with our own element?

**What was tried.** [`spikes/textview`](../../spikes/textview/) renders a sample note (in `spikes/textview/sample/`) with front matter, strikethrough, a footnote, a relative image link, a table, tasks, a Rust code block and a `mermaid` block. A block plugin claims code blocks whose language is `mermaid`.

**Answer.** Yes to all four.

**Evidence.** From screenshots of the running spike:

- Strikethrough is drawn struck through.
- The footnote reference is a superscript link, and the definition is listed at the end with a link back.
- The image at `../assets/2026-12-19-143212.png` is drawn. `TextView` takes an `image_source` function, and the spike resolves relative paths against the note's folder there. No image cache wrapper was needed.
- The `mermaid` block was replaced by the plugin's element; the plugin logged the 105 bytes of source it was given. A block plugin is offered every block node before the default rendering, fenced code included.
- Clicking a task checkbox called the toggle callback with the byte range of the marker (`259..262`), and the re-rendered view showed it ticked.
- Front matter is shown as a code block when the front-matter extension is on.

**Details that matter later.**

- There are two `TextView`s. The one at `gpui_kit::base::text` takes a full style per heading level, including a font family; the one at `gpui_kit::component::text` only takes a heading size. The app needs the first.
- **The system serif is not called "New York" to GPUI.** That name falls back to a sans-serif. The family name `.AppleSystemUIFontSerif` gives New York, and `.SystemUIFont` gives the system sans-serif. Headings in the spike are set that way at 32 and 19 points.
- `[[wiki links]]` are shown as literal text. They need turning into links before rendering, or an inline plugin (milestone 5).
- Done tasks are dimmed but not struck through by default.
- Code blocks are uncoloured until a Tree-sitter language feature is enabled for them.

**What it changes.** The read view row of the stack table loses its open questions. Section 5.6's first route for getting a diagram into the read view is confirmed.

## Spike 4: Mermaid diagrams with `merman`

**Question.** Can `merman` 0.13.0, with default features and no ELK, draw flowchart, sequence, class, state, entity-relationship and Gantt diagrams in colours from the nine theme tokens? Which way of painting works in GPUI: the SVG through GPUI's `resvg`, a rasterised image, or `merman`'s draw list on a canvas?

**What was tried.** [`spikes/diagrams`](../../spikes/diagrams/) has two programs. `render` turns Mermaid source into SVG with no window, and reports what rendered, how long it took and which colours came out. `spike-diagrams` paints the results in a GPUI window by each of the three routes. Both build a `merman` theme from nothing but the nine tokens, for Paper Light, Paper Dark and Dracula.

### Theme colours

**Answer.** Yes. `merman` has a theme format of its own (a "seed" of a few colours, named roles that override what the seed derives, typography and shape settings). A theme document generated from the nine tokens compiles in about 0.1 ms and controls every colour in the output.

The mapping used, following section 7.7 of the design:

| `merman` theme entry | From |
|----------------------|------|
| Canvas | transparent, so the diagram sits on the sheet |
| Ink, primary and title text | `fg` |
| Node and surface fill | the code-block background (`panel` at 50% over `bg`) |
| Node border | `fg` at 30% over `bg` |
| Connectors | `fg` at 64% over `bg` |
| Muted text | `muted` |
| Emphasis fill (decision nodes, class and table headers) | `accent` at 18% over `bg` |
| Data series | `accent`, `keyword`, `string`, `type`, `function` |
| Fonts | the body font for labels, the code font for class members and column types |

**Evidence.** Screenshots of all six diagram types in Paper Light, Paper Dark and Dracula. Text fits its boxes in each. The colours listed in the SVG are all derived from the tokens, with one exception: an amber (`#b45309` in light, `#fbbf24` in dark) in the Gantt chart that comes from the preset the theme extends and has no role override yet. It needs mapping in milestone 3.

`merman`'s own idea of emphasis is the full accent as a fill, which makes decision nodes and class headers solid blue. That is heavier than the design's sparing use of the accent, so the spike uses a wash. This is tuning for milestone 3, not a limit.

### Coverage with default features

**Answer.** All six types render. But `merman`'s default output, which it calls the compact profile, is a subset of Mermaid: it refuses some ordinary syntax and returns an error instead of a drawing.

`merman` has two SVG emitters. The compact one writes plain shapes and `<text>`. The other, "parity", imitates the output of `mermaid.js` and is behind the cargo feature `parity-svg`, which is not a default feature. With the profile left on automatic, `merman` tries compact and falls back to parity if it is built in.

Two settings are needed before the compact profile accepts flowcharts and class diagrams at all: the classic look, and SVG text labels in place of HTML ones. They are host configuration, set once.

**Evidence.** Twenty-two snippets, one common construct each, in Paper Light:

| Construct | Default features | With `parity-svg` |
|-----------|------------------|-------------------|
| Flowchart: subgraph, node shapes, `classDef` and `style` | drawn | drawn |
| Flowchart: dotted, thick, circle-ended and cross-ended edges | refused | drawn |
| Flowchart: markdown in a label (bold, italic) | refused | drawn |
| Flowchart: a title in front matter | refused | drawn |
| Flowchart: `click` | refused | drawn |
| Sequence: notes, activation, `autonumber` | drawn | drawn |
| Sequence: `actor` (the stick figure) | refused | drawn |
| Sequence: `loop` and `alt` | refused | drawn |
| Sequence: `box` | refused | drawn |
| Class: relations, notes, namespaces | drawn | drawn |
| State: composite states, choice, notes | drawn | drawn |
| Entity-relationship: attributes with keys | drawn | drawn |
| Gantt: done, active, critical, milestones | drawn | drawn |
| Pie, mindmap, timeline | drawn | drawn |
| **Total** | **15 of 22** | **22 of 22** |

The project's own documents are a second test. Of the twelve Mermaid blocks in `plan.md`, `design.md` and the spike 5 research notes, default features draw eleven. The one refused is the sequence diagram in section 3.10 of the plan, because it uses `actor`. With `parity-svg` all twelve draw.

What `parity-svg` costs: it adds no crates to the dependency tree (the same 592 with and without it) and nothing ELK. All `merman` crates are MIT or Apache-2.0. Its output uses a `<style>` block and CSS classes; with SVG labels set it contains no embedded HTML, and GPUI's `resvg` drew every fallback diagram correctly in the screenshots, in theme colours, with no clean-up step.

A diagram that does not parse returns a clear error, for example `Diagram parse error (flowchart-v2): Unterminated node label (missing ])`, which is what the design's error state shows beneath the source.

### Painting

**Answer.** Paint the SVG through GPUI's `resvg`. It is the least code, it works for both emitters, and it is fast.

| Route | Result | Notes |
|-------|--------|-------|
| SVG through GPUI's `resvg` (`img()` with SVG bytes) | Works for all 22 | GPUI rasterises at twice the logical size and caches the result. Fonts are the system fonts by family name. About five lines of code. |
| Rasterise first, paint pixels | Works for all 22 | The same renderer, called by us (`cx.svg_renderer().render_single_frame`), so the scale is ours to choose. This is what the enlarged overlay needs. |
| `merman`'s draw list on a GPUI canvas | Works in part | A 250-line painter drew flowchart, sequence, class, entity-relationship and Gantt with sharp paths and GPUI's own text. Not handled: the cut-outs that keep an edge clear of its label (labels are struck through by their edges) and group transforms (the state diagram collapsed). The draw list exists only for the compact profile, so anything that falls back to parity cannot be painted this way. |

**Evidence.** Screenshots of each route. Timings from a release build:

| Step | Time |
|------|------|
| Compile the theme | 0.05 to 0.1 ms (0.7 ms the first time) |
| Mermaid source to SVG, per diagram | 0.2 to 1.2 ms (the first in a process took 5 to 9 ms) |
| SVG to pixels at twice size, per diagram | 2.1 to 3.6 ms (the first took 14 ms, which includes loading the system font list) |
| Draw list, per diagram (debug build) | 1.0 to 2.4 ms |

The six SVGs are 7 to 9 KB each.

**Not done.** The spike's diagram was not wired into the spike 3 plugin; the two halves were shown separately (a plugin can return any element; an SVG paints as an `img()` element). Which thread GPUI decodes an `img()` SVG on was not established; rasterising on a background task ourselves (the second route) removes the question.

### What it changes

- Section 5.6: the route is SVG through `resvg`, placed by a block plugin, with the rasterise-first variant for the enlarged view. The draw list is not used. The `mermaid.js` fallback is no longer expected to be needed.
- The plan said the parity output should be avoided because `resvg` cannot draw embedded HTML. With SVG labels configured, parity output has none and draws correctly.
- **Decision needed.** The plan and `AGENTS.md` say `merman` is used with its default features. The reason given is ELK's licence, and `parity-svg` has nothing to do with ELK. Without it, a note with a dotted arrow or an `actor` shows the error state. The recommendation is to enable `parity-svg` and keep ELK off.
- **Worth knowing.** `merman` brings in `cssparser`, `cssparser-macros` and `dtoa-short`, which are MPL-2.0. GPUI Kit's own tree already has one MPL-2.0 crate (`option-ext`). MPL-2.0 is not on the project's list of excluded licences and places no condition on the app's own source when the crates are used unmodified, but it is not a permissive licence in the strict sense, so it is recorded here and needs a yes.

## Spike 5: sizing the inline editor

**Question.** What would the Bear-style inline editor take? This was a reading exercise: nothing was built.

**What was tried.** The source of Quiet.md (MIT, commit `89ef3b8`), Velotype (Apache-2.0, commit `07a24a9`) and MarkForge was read, along with the relevant parts of GPUI Kit 1.0.0. Line counts were measured; the estimate is a judgement built on them. The research was done by a sub-agent and its main claims were then checked against the sources: the dependency lines of both apps, the existence and public surface of the GPUI Kit module below, the size of Velotype's projection code and MarkForge's missing licence file. The full notes are kept outside the repository with the session's hand-over notes.

**What the reference apps did.**

| App | GPUI | Editor size, excluding tests | Model |
|-----|------|------------------------------|-------|
| Quiet.md | `gpui` 0.3.0 with a vendored copy carrying about 96 patches; no GPUI Kit | about 41,900 lines | A tree of blocks holding text and mark runs, parsed from markdown on open and serialised on save. WYSIWYG: marks are never shown. |
| Velotype | `gpui-pre` 0.3.9 | about 35,100 lines | A tree of block entities, each a custom element that shapes its own text and implements the input handler. Inline marks are hidden and revealed around the caret through a projection with offset tables (about 1,100 lines for that alone). Undo is whole-document snapshots. Its README lists input methods as unfinished. |
| MarkForge | `gpui` 0.2.2 with `gpui-component` 0.5.2, vendored | none of its own | The stock code editor beside the stock `TextView`, with a 120 ms debounce. Its README says MIT but the repository has no licence file. |

Neither Quiet.md nor Velotype keeps the markdown source as the thing being edited. Both serialise, which is why neither can promise to leave front matter and the author's formatting untouched, as Russ.MD's rules require.

**The finding that changes the estimate.** GPUI Kit 1.0.0 has a public module, `gpui_kit::base::text::editor_host`, written for editors that live outside the library. The host supplies the same block tree `TextView` renders, with a key on each text leaf, and gets back the geometry of every leaf laid out in the frame: bounds, position for a byte index, index for a point, caret positions at soft wraps. Layout and painting are the library's; caret, selection, input method, undo and editing are the host's. The plan assumed all of it would be ours.

The stock `Editor` cannot do the inline style: its display map hides whole rows only, rows are one height, and nothing replaces a range with a widget.

**Answer.**

| Route | What it is | Production lines | Test lines |
|-------|------------|------------------|------------|
| A. Block toggle | Every block rendered through `editor_host`; the block being edited is swapped for a stock `Textarea` holding its source. | 2,000 to 3,500 | 800 to 1,200 |
| B. Host editor on `editor_host` | Every block rendered through `editor_host`; the active block rendered the same way from its raw source with marks dimmed. Russ.MD owns caret, selection, input method and undo. | 6,000 to 10,000 | 2,500 to 4,000 |
| C. Own block editor on GPUI's text layout | What Quiet.md and Velotype did, and what the plan assumed. | 25,000 to 35,000 | 8,000 to 15,000 |

Route B is the one that matches the plan's description at a size that fits one milestone. Two choices keep it small: the markdown source stays the document (so there is no serialiser and nothing to preserve), and syntax is revealed for the whole block the caret is in, not for a span, so the active block needs no offset mapping at all.

**Risks, in order.**

1. `editor_host` is new and deliberately narrow. No application was found that uses it. It returns geometry only for leaves on screen, so moving the caret into an off-screen block, select-all and scroll-to-caret need care. One paragraph should be proved end to end (type, caret, selection, input method) before the milestone is committed.
2. Text moves when a block becomes active, because its marks appear. Making that feel right is design work that a line count does not size.
3. Input methods: small in lines, large in defects in both reference projects.
4. Block boundaries move under edits (an opening code fence swallows what follows). Keeping the source as the document makes the worst case a wrong rendering, not a wrong file.
5. Selection across rendered and revealed blocks needs a source-to-rendered mapping for inactive blocks. Whether every inline mark carries a source span was not checked.

**What it changes.** Stage 3 of section 5.2 names `editor_host` as the route and keeps the milestone at size L, with a one-paragraph proof as its first step. The Velotype figure in the plan (37,000 lines, from its announcement) is replaced by the measured one.

## Spike 6: a note on iOS

Added on 26 December 2026, at the user's request, long after milestone 0. iOS is not in the plan's scope (section 1), and this spike does not change that.

**Question.** Can a GPUI Kit app on iOS open one of our notes, take typing and save it, with `core` as it is?

**What was tried.** [`spikes/ios`](../../spikes/ios/) is a small app on the versions the Mac app is pinned to: `gpui-kit` 1.0.0, `gpui` 0.3.0 and its iOS backend, `gpui_platform_ios` 0.3.0. It lists the notes in its own Documents folder, opens one in the stock `Editor`, saves 800 ms after the last keystroke and on leaving the app, and can show the note in `TextView`. Titles, reading and saving are `russmd-core`'s. It writes two sample notes the first time it runs. It was run as a debug build on Xcode 27.3, in the iOS 27.3 simulator as an iPhone 18 Pro, and driven with taps and key presses.

**Answer.** Yes, and `core` needed no change. The backend is not ready to release on: pressing the up arrow on a hardware keyboard to reach a blank line ends the app, and VoiceOver has nothing to read.

**What worked.**

- `core` built for `aarch64-apple-ios-sim` with its default features and no edits. So did all of GPUI Kit.
- A tapped note opened, a tap placed the caret, the on-screen keyboard came up, and what was typed was in the file on the simulator's disk.
- Text typed just before going to the Home Screen was saved, and was still there after the app was killed. The save starts when the app becomes inactive, and it was seen on disk within a second.
- Tapping `t`, `e`, `h` and space gave "The": iOS's autocorrection and capitals work once `EditorState` is told to allow them. They are off by default.
- A long press selected a word, with handles and a menu of Cut, Copy, Paste and Select All.
- In a note of 6,002 lines a flick scrolled with momentum, and a tap low on the screen moved the caret's line above the keyboard. The spike pads its view by `window.insets()`.
- `TextView` drew headings, tasks, emphasis, code and a quote. Japanese, accents and emoji were drawn in both views.

**What did not.**

- **The up arrow onto a blank line aborts the app.** It happened three times out of three, in the short note and the long one. In the two runs whose output was kept it panicked with `messsaging isKindOfClass: to nil`. The editor's `character_index_for_point` finds no character on a blank line and returns nothing; the backend passes that on as `nil`; UIKit hands the `nil` to `comparePosition:toPosition:`, which `gpui_platform_ios` declares as never `nil` (`src/ios/text_input.rs`, line 358). The panic cannot cross into UIKit, so the process ends. `gpui-pre-ios` 0.3.12 and `gpui-fast-ios` 0.1.24 have the same lines. Moving between two lines with text at that point worked. From the code, a move to a line shorter than the caret's column should fail in the same way; that was not tried. The fix looks small, and was not tried either.
- **There is nothing for VoiceOver.** The accessibility tree held the application's name and nothing else.
- Holding the space bar and dragging did not move the caret. The gesture was a scripted one, so this may be the test and not the app.

### A folder outside the app

**Question.** Can the app be given a notes folder of the user's, and get back into it after a relaunch?

**What was tried.** The backend's file picker returns "not yet implemented", so the spike shows UIKit's own (`src/folder.rs`, about 200 lines). It keeps a bookmark made from the URL the picker gives, and on launch resolves it and asks for access before reading anything. The folder was made for the test in the simulator's On My iPhone storage, with 602 notes in it. Before it uses the bookmark the spike tries the folder by its plain path, as a control: iOS should refuse that.

**Answer.** Yes. The simulator could not show it, because there **the control was not refused**: it let the app read the folder with no access at all. On an iPhone the control was refused and the bookmark let the app in, to a folder in iCloud Drive.

**On an iPhone.** The user signed the spike and ran it on an iPhone Duo with iOS 27.3 on 26 December 2026, as a release build, and chose a folder of three sample notes in iCloud Drive. The app was then ended and started again from the Mac with `devicectl`.

- The new process was refused the folder by its path alone, with "Operation not permitted". The bookmark, of 1,768 bytes, resolved in 4 ms and was not stale, access was granted, and `core` scanned the notes.
- A note added to the folder on the Mac was noticed by `core`'s watcher on the phone about four seconds later.
- That note was counted as not downloaded, from the same `SF_DATALESS` flag as on macOS, and the scan left it unread.
- The phone allows an app 2,560 open files, as the simulator does. The spike could not count its own there, so its "0 files open" means nothing.
- The user typed a word into a note on the phone. It was saved, and was in the file on the Mac within a minute, with no conflict copy and no temporary file beside it.

**What worked in the simulator.**

- The picker opened over the GPUI window, and the chosen folder came back from it.
- `core` scanned the 602 notes in 23 ms, and an edit was saved with its atomic write and left no temporary file behind. An edit after a restart was saved too.
- The bookmark, of 1,228 bytes, resolved and access was granted after a relaunch, after installing the app again over itself, after a restart of the simulator, and after the folder was renamed while the app was closed. In the last case it gave the new name, where the old path no longer led anywhere.
- `core`'s watcher noticed a new note in a subfolder and a change to an existing one, both made from outside the app.

**What did not.** The watcher does not fit a large folder. On the Mac `notify` uses FSEvents; on iOS it uses `kqueue`, which opens every file it watches. With 603 notes the app had 622 files open. With 3,003 it reached the simulator's limit of 2,560 and `core::watch` returned an error. The app went on reading and saving, and the files were let go, but it no longer heard of changes. An iPhone has the same limit. An iOS app would need another way, such as `NSFilePresenter`, or a scan each time it comes to the front.

**What it changes.** Nothing in the plan's scope. Of the two things that decide whether an iOS app is worth a milestone, the first is answered: the editor and `core` run there. The second, a folder of the user's in iCloud Drive, is answered too: the app can be given one, get back into it, and save a note there that reaches the Mac. That does not make the backend ready: the crash and the want of anything for VoiceOver stand. `core::cloud` would need to ask its question on iOS as it does on macOS, which the spike does for it through `library::scan_with`, and `core` may need `NSFileCoordinator` around its reads and writes.

**How it is put on an iPhone.** `ios/device.sh` opens a small Xcode project whose one step builds the spike with Cargo; Xcode then signs it with the team chosen there. The spike shows what it finds on a Report screen, with a button to copy it, since an app opened from the Home Screen has no Xcode to write to. It scans and opens notes off the main thread, and it passes `library::scan_with` a check for files that have not been downloaded, which `core::cloud` makes only on macOS, so that listing a folder in iCloud Drive should not download it.

**Not verified in either part.** Opening a note that has not been downloaded; an iPad; a folder of another provider's; the bookmark after a restart of the phone or an update of the app; how typing and scrolling feel to a person; frame rates; the app's own inline editor and read view, which are in `crates/app` and were not built for iOS; `⌘` shortcuts; input methods for other languages; and dark mode, which the spike does not follow.

## Spike 7: Shortcuts and the Share menu

Added on 31 December 2026, as milestone 33b.

**Question.** Can actions for Shortcuts and a Share extension be built by a script with no Xcode project, signed inside an app like ours, and pass notarisation?

**What was tried.** [`spikes/shortcuts`](../../spikes/shortcuts/) is a test app with an identifier, an address and a folder of sample notes of its own. It is a GPUI window in Rust with three actions in Swift linked into it: Add to Today's Note, Get the Text of a Note, and Open Note. What they do is done by `russmd-core`, through five C functions. Beside it in the bundle is a Share extension written in Rust. `build.sh` makes and signs the whole of it, ad hoc and with the hardened runtime, in the order `scripts/bundle.sh` uses.

**Answer.** Both can be built and signed that way. A build without Xcode can have both too, if one small folder is committed. The extension works from Safari's Share menu. Spotlight offers the action, and running it needs an app signed with a team, which the test app was not. Notarising was not tried.

```mermaid
flowchart LR
    S["Shortcuts, Spotlight, Siri"] --> A["Action, in Swift"]
    A --> R["The app, in Rust"]
    M["Share menu"] --> E["Extension, in Rust, sandboxed"]
    E -->|"Services entry: saves, if the app is open"| R
    E -->|"russmd:// address: waits for the user"| R
    E -.->|"refused by the sandbox"| N["Notes folder"]
    R --> N
```

**The actions: what worked.**

- The Command Line Tools compile the Swift. `build.rs` runs `swiftc` and links the result, about 130 KB, into the Rust program. No Swift library has to be put in the bundle, as long as the build is for macOS 15, as ours is. Built for an older system, the program asks for `libswift_Concurrency.dylib` beside itself, and `scripts/verify.sh` would refuse it.
- macOS reads what an app's actions are from `Metadata.appintents`, two files of 12 KB, without starting the app. Only the tool that writes them, `appintentsmetadataprocessor`, is Xcode's. The files are the same byte for byte whether Xcode's compiler or the Command Line Tools' made its input, and hold no path of this Mac's. So they can be committed and copied into the bundle, and a build without Xcode has the actions. They name the version of Xcode that made them, which a check for a stale copy has to leave out.
- macOS took the actions from the test app when it was opened, although it was only signed ad hoc: its log has the metadata being added to the index for the app.
- Run inside the app, the actions called Rust and got their answers. One added an entry to the daily note, one listed the notes to choose from, and one read a note. They run off the main thread. An action is part of the app itself, so it is not sandboxed and saves as the app does.

**The actions: what did not.**

- **An action does not run in an app that is signed ad hoc.** On the same day the user opened Spotlight, which offered Add to Today's Note from the test app and took a word for it. Nothing came of it: the app was never asked. When an app starts it registers with `linkd`, which carries actions to it, and AppKit does that without being told to. `linkd` turned this one away, with "Unable to get teamId" and "Rejecting invalid client due to requiresValidatedBundle" in the log. A bundle signed with a certificate has a team. So an action can be tried only in a signed app, which a build with the Command Line Tools and no certificate is not.
- Xcode 27 has a framework for running an installed app's actions from a test, `AppIntentsTesting`. macOS refused it: "The device needs to be running in Automation Mode for running this action." That is a security setting of the Mac's, and it was left alone. The test is in `harness/`.

**The Share extension: what worked.**

- It needs no Swift. It is a Rust program that defines a view controller with `objc2` and calls `NSExtensionMain`. macOS found it as soon as the app was opened.
- It has to be sandboxed. The same extension signed without the sandbox was refused, with "plug-ins must be sandboxed" in the log, and was accepted when it was signed again with it.
- Run directly, and so in its sandbox, it was refused a note written straight into the folder. It could open the app's address, which waits for the user to save. It could also use the app's own entry in the Services menu, through `NSPerformService` and a pasteboard of its own. The app got the words and nothing waited. With the app closed macOS started it, and it did not come to the front. This is the entry Russ.MD has had since 33a. **Corrected the same day, when 33d was built:** started by macOS as an extension, and not run directly, it cannot do this while the app is closed. macOS ends an app's extensions as it starts the app, and the words went with it, four times out of four. An address is delivered all the same, so Russ.MD's extension leaves the words on a pasteboard and opens an address that says where they are (the plan, section 3.17).

- The user turned it on and shared a page from Safari with it. Its box came up over the page, Add closed it, and the app came to the front with an entry in today's sample note. An ad hoc signature is enough for this. It stayed on when the test app was built again.
- Text and an address shared from a test program were added to the note whole.

**The Share extension: what did not.**

- macOS knew of the extension but did not offer it for sharing until the user turned it on. The app would have to say where that is done.
- The first page from Safari was added as `{length = 212, bytes = …}`. `loadItemForTypeIdentifier` gives an address as bytes, not as an `NSURL`, and the spike wrote down their description. Words on their own come another way again, as the item's `attributedContentText` with no attachment. Both are put right in the spike.

**Signing and notarising.** `codesign --verify --deep --strict` passes. `syspolicy_check notary-submission`, which is macOS's own check before an app is sent to Apple, had one complaint: the app is signed ad hoc. It cannot say what it would find with a Developer ID, or what Apple's service would.

**What it changes.** For milestone 33c, the actions, and 33d, the extension:

- 33d needs no Swift and no Xcode, so the question about Swift is only about 33c. 33c is about 100 lines of Swift, and the README's "Full Xcode is not needed" can stay true.
- Whoever changes an action needs Xcode to write the metadata again.
- The names of the actions are read from the Swift when it is compiled, so they cannot come from `core::lang` at run time as our text does. The Swift would have to be made from `en-GB.toml` by a script. The extension can use `core::lang`.
- The extension is the first thing in the bundle with an entitlement. `scripts/verify.sh` fails a bundle that has one, and would have to allow the sandbox for the extension and nothing else.
- macOS starts the app for an action or a service. The spike opened its window then. `NSApplicationLaunchIsDefaultLaunchKey` told a start by the user from one by the service or the address, before any window was made.

**Not verified.**

- An action run by Shortcuts, Spotlight or Siri, which needs the test app signed with a certificate: `shortcuts/build.sh --identity <name>`.
- The extension from an app other than Safari, and whether Safari passes a page's title with its address.
- Notarising, which needs the signing certificate and so a run on GitHub.
- Whether macOS remembers that an extension was turned on after an update of the app.

**What was left on this Mac.** The test app and its extension were unregistered. macOS keeps two folders in `~/Library/Containers`, `md.russ.spike.Shortcuts.Share` and `md.russ.spike.Unsandboxed.Share`, and did not let a script remove them. They hold no notes and can be put in the Trash in the Finder.

## Spike 8: Widgets

Added on 31 December 2026. The user asked "macOS Widgets?" and, of three ways to go on, chose "Try a test widget".

**Question.** Can Russ.MD have widgets on the desktop and in Notification Centre, built by a script with no Xcode project, and how do they get what they show?

**What was tried.** [`spikes/widget`](../../spikes/widget/) is a test app with an identifier, an address and sample notes of its own. It is a GPUI window in Rust. In its bundle is an extension in Swift with two widgets: Today's Todos, in three sizes, and Quick Add, with three buttons that open the app. `build.sh` makes and signs all of it, ad hoc and with the hardened runtime. `draw.sh` draws the widgets to files and tries their sandbox.

**Answer.** They can be built that way, and macOS takes them. Nothing of Xcode's is needed. A widget placed by hand has not been seen yet.

```mermaid
flowchart LR
    N["Notes folder"] --> R["The app, in Rust"]
    R -->|"writes the todos that are due"| L["A small file in the app's own folder"]
    R -->|"asks for a refresh, by five lines of Swift"| M["macOS"]
    M -->|"starts, when it needs drawing"| W["Widgets, in Swift, sandboxed"]
    L -->|"read only"| W
    W -->|"a click opens an address"| R
    W -.->|"refused by the sandbox"| N
```

**What worked.**

- The Command Line Tools have WidgetKit and SwiftUI and compile the widgets. The program is 217 KB and needs no library that is not part of macOS. As with every app extension it has to begin at `NSExtensionMain`, which is one option to the linker. macOS finds the widgets by a section that the compiler writes for `@main`. Apple's Reminders widget is made the same way.
- macOS listed the extension as soon as the app was opened from `target/`, with an ad hoc signature. Its widget service, `chronod`, then logs an error, "purging instead because we shouldn't cache it". It logged the same for another company's widget on the day that was installed. It asks for the description of a widget that is not Apple's when the gallery is opened.
- The app can ask for a refresh. `WidgetCenter` is only for Swift, so two functions of a few lines are compiled by `build.rs` and linked into the Rust program. They were answered in an app with no team, where the Shortcuts actions of spike 7 were not.
- The app leaves the widgets a file with the todos that have a date, and nothing else of the notes. Gathering and writing it took 1 to 3 ms for the three sample todos. The extension has the sandbox and one more entitlement, to read that folder. A program signed with the same two could read the file. It was refused a note, the log beside it and any writing.
- What is late is worked out as a widget is drawn. The widget gives macOS one entry for now and one for each of the next seven midnights, so the list should turn over with the app closed. Drawn for tomorrow, it did.
- `syspolicy_check notary-submission` had one complaint: the app is signed ad hoc.

**What it changes,** if widgets are to be built:

- Swift comes into the app, as it would for the actions of milestone 33c: about 200 lines for the widgets, and a few that are linked into the app itself. The README's "Full Xcode is not needed" can stay true.
- The usual way for an app and its widget to share a file is an app group, which needs a team or a provisioning profile. The entitlement used here is one that Apple calls a temporary exception. It needs neither, and is not for the App Store, where Russ.MD is not.
- `scripts/bundle.sh` and `scripts/verify.sh` know of one extension, the Share menu's. They would have to make and check this one, with its two entitlements and no others.
- The names in the gallery and the words in a widget would be made from `en-GB.toml` by a script, or left in the file with the todos, since the Swift cannot call `core::lang`.
- Todos on a desktop can be read by anyone who can see the screen. The todos of private folders should be left out of the file.
- A terminal has no widgets, so section 11 of the interface guide would list them.

**Not verified.**

- A widget in the gallery, on the desktop and in Notification Centre: that it is drawn, how it looks when macOS takes its colours away, how soon it follows a change, and that a click opens the app at the right place.
- The three buttons of Quick Add at the small size, where macOS may allow only one place to click.
- Ticking a todo in the widget. It needs an action, as in spike 7, and so may need an app signed with a team.
- Notarising, and whether a widget stays in its place through an update.

## Themes check

**Question.** Which of the bundled themes in section 4.1 does GPUI Kit already ship, and can its theme format carry the nine design tokens?

**What was tried.** The theme module of `gpui-component` 1.0.0 and the published crates were read and searched.

**Answer.** None of them. The published crates contain two themes, Default Light and Default Dark, and no file mentions Dracula, Nord, Tokyo Night, One Dark, Catppuccin, Gruvbox, Solarized, Monokai or GitHub. The plan's statement that GPUI Kit "bundles more than twenty themes" does not hold for what Cargo downloads. The upstream repository was not checked for theme files kept outside the crates.

The format can carry the nine tokens. A theme file is JSON with a `colors` map (about a hundred optional keys such as `background`, `foreground`, `muted.foreground`, `sidebar.background`, `caret`, `link`) and a `highlight.syntax` map with `keyword`, `function`, `type` and `string` among its entries. The registry loads themes from a string or from a watched folder.

**What it changes.** All twelve bundled themes are ours to write, from the values already in section 5.6 of the design. Because every other colour is derived from the nine tokens, the simplest arrangement is for the app to own a nine-token file format, derive the rest in code, and fill in GPUI Kit's theme from that, using GPUI Kit's registry only if its folder watching is wanted. That is a milestone 1 choice.

## Not verified

These need a person, or were out of reach:

- A physical press of `⌃⌥Space` and `⌃⌥T` reaching the app.
- Typing into the capture panel from the keyboard while another app is frontmost.
- The capture panel over a full-screen app.
- The look of the blurred window background.
- A real input method (for example Japanese or Pinyin) in `Editor`, with its candidate window.
- How typing feels. The timings say it should be fine; only use will say.
- Frame pacing on the GPU. The timings are CPU time to build a frame.
- The app in Paper Dark. Milestone 0 has no theming; the blank window was seen in GPUI Kit's default light theme only.
- Whether GPUI Kit's upstream repository holds more themes than its crates.

## Decisions needed

These were put to the user as questions 3 to 5 in section 9 of the plan, and answered on 19 December 2026. The answers are decisions 19 to 21 in section 2 of the plan: MPL-2.0 dependencies are accepted unmodified, `parity-svg` is on with ELK off, and the first version shows fenced code in the body font on the code background. The questions as they were asked:

- **MPL-2.0 crates in the tree** (question 3). Four, all pulled in by dependencies already chosen. See spike 4. Needed before milestone 3.
- **`merman`'s `parity-svg` feature** (question 4). Recommended: on, with ELK still off. See spike 4. Needed before milestone 3. If the answer is yes, the line about default features in `AGENTS.md` changes with it.
- **Monospaced code in the source view** (question 5). Section 6.3 of the design asks for fenced code in the monospaced font at 13.5 in the edit view. The stock `Editor` draws one font at one size. The choices are to accept code in the body font on the code background for the first version, or to make the source view our own editor sooner. The design is locked, so this is not the builder's to settle. Needed before milestone 2.

## Running the spikes

The spikes are their own Cargo workspace and build into the repository's `target/` directory.

| Spike | Command, from `spikes/` |
|-------|-------------------------|
| Editor | `cargo run -p spike-editor -- editor --lines 10000` |
| Editor timings | `cargo run --release -p spike-editor -- editor --lines 10000 --bench` |
| Hotkeys and panel | `cargo run -p spike-hotkey` |
| Read view | `cargo run -p spike-textview -- textview/sample/Daily/2026-12-19.md` |
| Diagrams, no window | `cargo run -p spike-diagrams --bin render -- probe` |
| Diagrams, painted | `cargo run -p spike-diagrams --features parity -- --theme paper-dark --route svg` |
| iOS, in the simulator | `ios/build.sh`, then `xcrun simctl install booted ../target/spike-ios/SpikeIos.app` and `xcrun simctl launch booted md.russ.spike.ios` |
| Widgets | `widget/build.sh`, then `open "../target/spike-widget/Russ.MD Widget Spike.app"`; `widget/draw.sh` after it draws them to `target/spike-widget/drawn/` |
| Shortcuts and Share | `shortcuts/build.sh`, then `open "../target/spike-shortcuts/Russ.MD Spike.app"`; what the actions do, without macOS, is the program inside it with `--try-actions` |

The Shortcuts spike needs Xcode for the actions' metadata and for the tests in `shortcuts/harness`; `XCODE` names its developer directory if it is not in `/Applications`. Opening the test app registers it with macOS. To take it out again, run `pluginkit -r` on the extension in its `Contents/PlugIns` and `lsregister -u` on the app. The same goes for the widgets' test app.

The iOS spike needs Xcode with an iOS simulator, and `rustup target add aarch64-apple-ios-sim`. If Xcode is not the selected developer directory, put `DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer` before the `xcrun` commands; the script sets it for itself.

To run it on an iPhone, add the target with `rustup target add aarch64-apple-ios`, turn on Developer Mode on the phone, and make a folder of sample notes in iCloud Drive; do not use real notes. Then:

1. Run `ios/device.sh`. It copies the project to `target/spike-ios-device`, so that the team chosen next is not written into the repository, and opens it.
2. In Xcode choose the Spike target, then a team under Signing & Capabilities, then the phone at the top of the window, and press Run. It is a release build.
3. In the app tap Choose a folder, open the sample folder, and edit a note until it says Saved.
4. Close the app from the app switcher, open it from the Home Screen, and tap Report. `CONTROL refused` followed by `access granted: true` is the result that was wanted: iOS keeps the app out of the folder until the bookmark lets it in.
