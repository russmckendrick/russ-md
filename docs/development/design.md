# Russ.MD — design

Status as of 26 December 2026. The [Pro scope](pro.md) records the decisions behind this revision. See the [development plan](plan.md) for behaviour and delivery.

Open the [Pro preview](mockups/pro.html) to compare the same note across appearances, editors and column layouts. The captures show app content. The preview supplies the window buttons because macOS draws them outside the capture.

Use [window chrome](mockups/pro.html#focus) to check the space around controls. Use the [native app](site.md#refreshing-the-screenshots-before-pushing) for focus, motion, blur and pointer behaviour.

The original Paper Glass and window studies are historical. The Pro reference supersedes them for the current interface.

## 1. The Pro window

The sidebar identifies the destination, the note list helps you choose a note and the document fills the remaining space. Each column owns its header. A single row of controls above the document changes the visible columns and the way you read or edit. In Links and Explore, the content takes the space of both the list and the document.

## 2. Principles

1. **Keep the content still.** Use two tones of glass for navigation. Give the note, calendar, saved pages and map a solid background that reaches the window edges.
2. **Distinguish the two selections.** A neutral tint marks the sidebar destination. The active note keeps its accent tint when the editor takes focus.
3. **Let spacing separate sections.** Use system headings on screen and the chosen reading font for prose. Keep Markdown syntax in a dedicated monospaced editor.
4. **Keep controls by their content.** The list owns sorting, search and composition. The note owns column visibility, navigation, editing mode and its menu. Formatting stays contextual.
5. **A theme is nine colours.** Everything else is derived from them, so any theme styles the whole app and no surface can be left behind.

## 3. Window anatomy

Reference size 1200 × 760 points. These are the defaults. The sidebar and the note list are each resized by dragging their right-hand edge, and the sheet takes what is left: the sidebar from 180 to 340 points, the note list from 220 to 460, and the sheet never less than 440. Nothing is drawn for a divider. The pointer becomes the column-resize pointer within 4 points of an edge, as in Finder and Notes, and the change of tone between the sidebar and the note list is all that marks that edge (a hairline until 25 December 2026). A double click on an edge puts the column back to its default width.

```mermaid
flowchart LR
    subgraph window["Window: glass, 1200 × 760 at reference size"]
        direction LR
        sidebar["Sidebar<br/>198 wide<br/><br/>Traffic lights and Settings<br/>Today, All notes, Inbox<br/>Todo, Links, Explore<br/>Folders, searches and tags<br/><br/>Trash"]
        list["Note list<br/>280 wide<br/><br/>Name, search and new note<br/>Notes, with hairlines between"]
        subgraph sheet["Content pane, flush with window"]
            direction TB
            strip["Note header<br/>50 high"]
            column["Note column<br/>640 wide by default, centred"]
            strip --- column
        end
        sidebar ~~~ list ~~~ sheet
    end
```

| Part | Size | Notes |
|------|------|-------|
| Sidebar | 198 wide; padding 16 top, 8 right, 12 bottom, 12 left | Traffic lights sit at the top, inset 4 from the padding, with the Settings button at the right, level with them. No title bar. |
| Note list | 280 wide | The lighter glass tone. Increase Contrast adds a hairline between navigation columns. |
| Content pane | Fills the remaining width and height | Opaque background. A one-point hairline marks the join to navigation. No outer gap, inset corners or shadow. |
| Note header | 50 high, across the top of the sheet | Hairline below it. |
| Note column | Maximum 640 wide by default, centred; padding 30 top, 48 sides, 60 bottom | Use full width removes the maximum while retaining the page padding (section 6.1). |
| Window corners | System supplied | Only the window clips the outside corners. |

**Window controls.** macOS owns the traffic lights at (16, 18) in the main window. With the sidebar visible, Settings sits at its trailing edge on the same line. Hiding the sidebar reserves 28 points above the list. Hiding both columns reserves a further 56 points before the header controls. Keep room to drag the window. The 180 ms slide keeps each column at its laid-out width. Respect Reduce Motion.

| Layout | What stays available |
|---|---|
| [Three columns](mockups/pro.html#today) | Sidebar, list, note and both column buttons |
| [Sidebar and note](mockups/pro.html#sidebar) | Destinations and folders beside the note |
| [List and note](mockups/pro.html#list) | Search and compose below the window buttons |
| [Focus mode](mockups/pro.html#focus) | The note and its controls. Leaving focus mode restores the previous columns. |

Links and Explore have one sidebar control. The note list returns with the note. A separate note window has no navigation columns.

**A note's own window.** The initial size is 720 × 720, with a minimum of 420 × 320. Leave the native controls clear at the left of the header. The main window keeps the place of a note being edited separately.

## 4. Surfaces

There are three, and only three.

| Surface | What it is | Used for |
|---------|------------|----------|
| **Glass** | The window background, in two tones: the theme's panel colour under the sidebar, and 40% of it mixed with 60% of the background colour under everything else. Both are at 70% opacity by default, a value the user can change in Settings (sections 5.2 and 7.10), over a blurred, saturated view of whatever is behind the window (blur radius 44, saturation 1.7 in the mockup; the macOS blurred window material in the app) | Sidebar and note list |
| **Sheet** | Opaque theme background with a hairline at the navigation edge | Notes, Todo, Links and Explore |
| **Tint** | A translucent wash over glass | Selected and hovered rows, input fields, the capture panel |

Tints in use:

| Tint | Value | Where |
|------|-------|-------|
| Selection | Text colour at 8% | Selected sidebar row |
| Selected note | Accent at 12% in light themes with an inset hairline, 16% in dark themes without an edge | Active selection in the note list and Trash |
| Field | Text colour at 7% | The search field while a search is on, buttons, the edit/read switch track |
| Hairline | Text colour at 10% | Pane boundaries, header edges and list dividers |
| Capture panel | Background colour at 82% over blur | The floating capture panel |

## 5. Colour

### 5.1 Theme colours

A theme supplies these nine colours.

| Token | Role |
|-------|------|
| `bg` | The sheet. Also the text colour on accent-filled marks. |
| `panel` | The sidebar's glass and, mixed with `bg`, the rest of the glass and code blocks. |
| `fg` | Text. |
| `muted` | Tertiary text: dates, counts, markdown marks, placeholders. |
| `accent` | The single accent. |
| `keyword`, `function`, `type`, `string` | Syntax colours for code. |

### 5.2 Derived colours

The app computes the rest. A theme cannot override them.

| Derived | Formula |
|---------|---------|
| Sidebar glass | `panel` at 70% opacity by default |
| Glass | 40% `panel` mixed with 60% `bg`, at the same opacity. The note list, the gaps round the sheet and a note's own window. It lies between two colours the theme's text is already read on |
| Secondary text | 76% `fg` mixed with 24% `bg`. It was 64% until 22 December 2026 (section 13) |
| Hairline | `fg` at 10% |
| Selection | `fg` at 8% |
| Field | `fg` at 7% |
| Code block background | 50% `panel` mixed with 50% `bg` |
| Accent wash | `accent` at 12% |
| Link underline | `accent` at 35%. As built in the read view it is 40%, one point thick: GPUI Kit's text view draws a link's underline at that strength and gives no way to change it (section 6.2) |
| Capture panel | `bg` at 82% |
| Misspelling mark | The red accent's value for the theme's appearance (section 5.4: `#c4432e` light, `#f0705a` dark), whatever accent is chosen |
| Status mark | One fixed accent value for each of the four statuses a callout can have (section 7.11), for the theme's appearance and whatever accent is chosen: info is ink blue, success is forest, warning is ochre, error is red |
| Status wash | The status mark at 9% |
| Status edge | The status mark at 28% |
| Added, taken away | For what differs between two versions of a note (section 7.21): the success and the error status. The mark is the colour of the + or − and of the figures, the wash is behind a changed line and the edge behind the words in it that changed |
| Scrim | Black at 16%, over the window behind an enlarged diagram (section 7.7). Added in milestone 3. The jump-to palette has the same one behind it (section 7.9) |
| Panel shadow | Black at 34%, the colour of the capture panel's `0 26 76` shadow (section 7.8). Added in milestone 5 for the jump-to palette, which is drawn inside the window and so can have it |
| Current match | `accent` at 35%, the link underline's value. The find-in-note match the caret is on (section 8). Added in milestone 5 |

The glass opacity is the one derived value a user can change: Settings → Appearance → Window → Glass, from 50% to 100% in steps of 5, where 100% is a solid window (section 7.10). A theme still cannot change it, and nothing else in this table is a setting. The default was 64% until 19 December 2026 (section 13).

```mermaid
flowchart LR
    subgraph theme["A theme supplies"]
        bg["bg"]
        panel["panel"]
        fg["fg"]
        accent["accent"]
    end
    subgraph derived["The app derives"]
        side["Sidebar glass"]
        glass["Glass"]
        code["Code block background"]
        cap["Capture panel"]
        ink2["Secondary text"]
        line["Hairline"]
        sel["Selection"]
        field["Field"]
        wash["Accent wash"]
        under["Link underline"]
    end
    panel --> side
    panel --> glass
    bg --> glass
    panel --> code
    bg --> code
    bg --> cap
    bg --> ink2
    fg --> ink2
    fg --> line
    fg --> sel
    fg --> field
    accent --> wash
    accent --> under
```

`muted` and the four syntax colours are used as given.

### 5.3 The Pro themes

Pro Light and Pro Dark are the default pair. Section 5.6 lists their nine colours alongside the other bundled themes.

### 5.4 Accents

The accent is a setting. All seven ship. Each has a light and a dark value so it keeps its contrast against both sheets.

| Accent | Light | Dark |
|--------|-------|------|
| Ink blue (default) | `#2f5aa8` | `#8fb0f0` |
| Petrol | `#1c6e78` | `#6fc7cf` |
| Forest | `#2f6f4f` | `#86c9a3` |
| Ochre | `#a8690f` | `#e3b262` |
| Plum | `#7b4a94` | `#c9a2e0` |
| Graphite (no colour) | `#3d3833` | `#d9d2c8` |
| Red | `#c4432e` | `#f0705a` |

The accent setting starts at "Theme default", which uses each theme's own accent. Any of the seven can be chosen in its place and is then used in every theme, in its light or its dark value to suit. Until 22 December 2026 the setting applied to the Paper themes alone; the user asked for it "for all themes", with the theme's default shown first and then our selection.

#### 5.4.1 The pens for highlighted words

Until 27 December 2026 highlighted words were on ochre at 30%, which on white is the colour of parchment. The user called it terrible and asked for a choice (decision 92 of the plan). There are six pens, and the one that is chosen is used in every theme. They are brighter than the accents, because they are only ever behind text, and each has a value for light sheets and one for dark.

| Pen | Light | Dark |
|-----|-------|------|
| Yellow (default) | `#ffd60a` at 50% | `#ffbe0b` at 50% |
| Orange | `#ff9f0a` at 40% | `#ff8a1f` at 42% |
| Pink | `#ff4f8b` at 28% | `#ff5c93` at 42% |
| Purple | `#a259ff` at 24% | `#b07cff` at 42% |
| Blue | `#2f9bff` at 28% | `#3ba0ff` at 40% |
| Green | `#30c558` at 34% | `#34d167` at 36% |

The words on it have a contrast of at least 4.5 to 1. In a theme whose text is faint the ink is thinned until they do, to 17% at the least. Solarized stays under it, at 3 to 1 or better, because its text is close to that with nothing behind it. Settings shows the pens as the accents are shown, as swatches in their solid colour, with the name of the one in use written on its ink.

### 5.5 Where the accent may appear

This list is complete. Adding to it is a design change, not a detail.

- The text caret.
- Links and wiki links, with an underline at 35% of the accent in the read view (40% as built; section 5.2).
- Ticked checkboxes.
- Today in the daily calendar (section 7.12.1) and in the Todo page's calendar (section 7.15.1).
- All notes, Inbox, folders and selected neutral navigation icons. A row whose icon has been given a colour has that instead, which like a folder's is the user's choice and not a use of the accent.
- The selected note in the list and Trash (sections 4 and 8).
- Selected text in the note, as a wash of the accent at 22% (section 8).
- Find-in-note matches, as a wash of the accent, with the current match at 35% (section 8). Built in milestone 5 with the accent wash of section 5.2, 12%, in the edit view and the read view; the line a search result points at is marked the same way, at 35%. A PDF or a picture that a search result points at has a ring in the accent (section 7.9), added on 25 December 2026.
- The small notebook cover in the About wordmark takes the accent. Its lettering stays white (section 14.2).
- In the note info overlay (section 7.21): the mark beside the section in view, the frame round what is on the sheet and the heading of that section in the map, the bar for tasks done, and the ticked boxes and links the map draws, which are the note's own. Added on 22 December 2026 with the overlay, which the user asked to be shown pictures of and saw with the accent in these places.
- On the Explore page and in the Links tab of note info (sections 7.21 and 7.22): the selection ring, its halo, the lines between linked notes, and in the tab the dot that is the note itself. Added on 22 December 2026 with the page, whose mockup the user chose with the lines in the accent. The rest of the map has colours of its own (section 5.7).

Selected text and find matches were in the states table of section 8 from the start and were missing from this list, which made the two sections disagree. Asked on 19 December 2026 which held, the user said: "keep them in the accent". Selected text was already built that way in milestone 2.

Everything else is neutral: the selected row in the sidebar and Settings, hover, focus rings on rows, dates, counts, headings, the new-note button, and tags (section 7.13). A selected tag's row in the sidebar has its icon in the accent, as every selected sidebar row does; that is the entry for the selected sidebar row above, not a new place.

In a diagram, emphasis is a wash of the accent (section 7.7). That is the diagram's own content, drawn as a picture, and is not an addition to this list.

A folder's icon can be given a colour of its own from the accent table (section 7.20). Asked for by the user on 22 December 2026: "Lets have custom colors from the accents to them too". Until then every folder icon was neutral, and since milestone 23b one without a colour of its own has the accent. It is the user's choice for that folder and does not follow the accent chosen for the app, so it is not a use of the accent.

The status colours of a callout (sections 5.2 and 7.11) are not the accent, in the same way as the misspelling mark: they are fixed values borrowed from the accent table, they do not follow the accent the user chose, and they appear only on a callout.

The list is about the window. The app icon is outside it: while the app runs, the notebook in the Dock is covered in the accent chosen, as cloth, which is the one place the accent is a fill (section 14.3).

### 5.6 Bundled themes

Pro Light and Pro Dark are the defaults for new settings. Saved Paper choices move to the matching Pro appearance.

| Theme | `bg` | `panel` | `fg` | `muted` | `accent` | `keyword` | `function` | `type` | `string` |
|-------|------|---------|------|---------|----------|-----------|------------|--------|----------|
| Pro Light | `#ffffff` | `#e3ecf8` | `#1c2026` | `#5d6777` | `#0068d4` | `#a32881` | `#175db4` | `#814f17` | `#117252` |
| Pro Dark | `#202124` | `#1a2231` | `#f1f2f5` | `#aab4c5` | `#65b3ff` | `#ff8bd7` | `#70bdff` | `#ffc483` | `#85dab7` |
| Dracula | `#282a36` | `#21222c` | `#f8f8f2` | `#6272a4` | `#bd93f9` | `#ff79c6` | `#50fa7b` | `#8be9fd` | `#f1fa8c` |
| Nord | `#2e3440` | `#272c36` | `#d8dee9` | `#616e88` | `#88c0d0` | `#81a1c1` | `#88c0d0` | `#8fbcbb` | `#a3be8c` |
| Tokyo Night | `#1a1b26` | `#16161e` | `#c0caf5` | `#565f89` | `#7aa2f7` | `#bb9af7` | `#7aa2f7` | `#2ac3de` | `#9ece6a` |
| One Dark | `#282c34` | `#21252b` | `#abb2bf` | `#5c6370` | `#61afef` | `#c678dd` | `#61afef` | `#e5c07b` | `#98c379` |
| Catppuccin Mocha | `#1e1e2e` | `#181825` | `#cdd6f4` | `#6c7086` | `#cba6f7` | `#cba6f7` | `#89b4fa` | `#f9e2af` | `#a6e3a1` |
| Gruvbox Dark | `#282828` | `#1d2021` | `#ebdbb2` | `#928374` | `#fe8019` | `#fb4934` | `#8ec07c` | `#fabd2f` | `#b8bb26` |
| Solarized Dark | `#002b36` | `#073642` | `#93a1a1` | `#586e75` | `#268bd2` | `#859900` | `#268bd2` | `#b58900` | `#2aa198` |
| Monokai | `#272822` | `#1e1f1c` | `#f8f8f2` | `#75715e` | `#a6e22e` | `#f92672` | `#a6e22e` | `#66d9ef` | `#e6db74` |
| GitHub Dark | `#0d1117` | `#161b22` | `#e6edf3` | `#7d8590` | `#2f81f7` | `#ff7b72` | `#d2a8ff` | `#ffa657` | `#a5d6ff` |
| GitHub Light | `#ffffff` | `#f6f8fa` | `#1f2328` | `#656d76` | `#0969da` | `#cf222e` | `#8250df` | `#953800` | `#0a3069` |
| Solarized Light | `#fdf6e3` | `#eee8d5` | `#586e75` | `#93a1a1` | `#268bd2` | `#859900` | `#268bd2` | `#b58900` | `#2aa198` |
| Catppuccin Latte | `#eff1f5` | `#e6e9ef` | `#4c4f69` | `#9ca0b0` | `#8839ef` | `#8839ef` | `#1e66f5` | `#df8e1d` | `#40a02b` |
| Gruvbox Light | `#fbf1c7` | `#f2e5bc` | `#3c3836` | `#928374` | `#af3a03` | `#9d0006` | `#427b58` | `#b57614` | `#79740e` |

These values were chosen from each theme's published palette for the mockup. Pro Light and Pro Dark were made for the app. The others were checked against what each project publishes, value for value, on 31 December 2026, and every value is one that a project publishes. Where each is from:

| Theme | Its values are from | Licence |
|-------|---------------------|---------|
| Dracula | [dracula-theme](https://github.com/dracula/dracula-theme). `panel` is its Visual Studio Code theme's | MIT |
| Nord | [nord](https://github.com/nordtheme/nord). `muted` is its Visual Studio Code theme's comment, and `panel` is from the Nord in [Doom Emacs's themes](https://github.com/doomemacs/themes), because Nord has no colour darker than its background | MIT |
| Tokyo Night | [tokyo-night-vscode-theme](https://github.com/tokyo-night/tokyo-night-vscode-theme). `muted` is from [tokyonight.nvim](https://github.com/folke/tokyonight.nvim), whose choice of `fg` it has as well | MIT, and Apache-2.0 for the second |
| One Dark | [one-dark-syntax](https://github.com/atom/one-dark-syntax), worked out from the formulas it is written in. `panel` is from [one-dark-ui](https://github.com/atom/one-dark-ui) | MIT |
| Catppuccin | [palette](https://github.com/catppuccin/palette) | MIT |
| Gruvbox | [gruvbox](https://github.com/morhetz/gruvbox) | MIT, as its README says. It publishes no licence file |
| Solarized | [solarized](https://github.com/altercation/solarized) | MIT |
| Monokai | [Colorsublime-Themes](https://github.com/Colorsublime/Colorsublime-Themes), which [Visual Studio Code](https://github.com/microsoft/vscode) names as the source of its own. `panel` is that program's. No licence was found for the first Monokai, of 2006 | MIT |
| GitHub | [primer/primitives](https://github.com/primer/primitives), as it was in version 7.15 | MIT |

Which colour does which job is the app's choice in a few places:

- Solarized has its text in the stronger of its two text colours, because the usual one is faint.
- The functions of Gruvbox are aqua, so that they are not the green of its strings.
- The accent of One Dark is its blue for functions, not the brighter one it has for the cursor.

One value was corrected. `muted` in GitHub Light was a lighter grey of GitHub's, 3.0 to 1 on the background. When the check found it the user said to make the change, and it is now the one GitHub has for muted text, as in GitHub Dark, at 5.3 to 1.

`packaging/licences/themes.json` has each source with its licence and copyright line. `scripts/notices.py` puts them in the notices inside the app, and a test in `core` fails if a theme is added that the list does not have.

As built in milestone 8: each row is a file of the app's theme format in `crates/core/themes/`, compiled into the app, and a test reads this table and compares it with the files value for value, so the table stays the one place the values are decided. The picker lists them in this order. A theme from a file brings its own accent, which is the first swatch of section 7.10 while that theme is in use.

### 5.7 The colours of the map

The Explore page has a palette of its own, taken on 26 December 2026 from the headers of russ.md: "Look at the colors in the headers we are using for the website and use those?" (the plan, decision 81). A folder keeps its colour as notes come and go. The largest folder takes the first, and the seventh is for the Inbox and for any folder after the sixth. Every theme uses these, the light ones the light values and the dark ones the dark.

| | 1 | 2 | 3 | 4 | 5 | 6 | The rest |
|---|---|---|---|---|---|---|---|
| Dots, light | `#338eff` | `#ee526f` | `#7834ea` | `#006558` | `#283782` | `#009581` | `muted` |
| Dots, dark | `#338eff` | `#ee526f` | `#beabff` | `#67e4ce` | `#5462f3` | `#009581` | `muted` |
| Lines | `#0079e7` | `#ee526f` | `#7834ea` | `#009581` | `#5462f3` | `#36c5d4` | `#8d99ad` |
| Wash, light | `#9ce0ff` | `#ffd4cc` | `#d5b9ff` | `#86ecd6` | `#b9bdff` | `#a4e5ec` | `#d9dee6` |
| Wash, dark | `#0d4773` | `#763553` | `#4c318f` | `#006558` | `#283782` | `#15535c` | `#4a5160` |

The wash is at 72% in a light theme and 80% in a dark one, and the lines at 95% and 80%. Increase Contrast makes the lines half as strong again. The first four dots can be told apart with every common kind of colour blindness. The fifth and the sixth come closer to the others, so a folder is never known by its colour alone: its notes stand together, and its name is in the foot.

## 6. Typography

### 6.1 Families

| Use | Family | Fallbacks |
|-----|--------|-----------|
| Optional serif body | New York | Iowan Old Style, Georgia |
| Body and interface | SF Pro Text (the system sans-serif) | Helvetica Neue |
| Code | SF Mono (the system monospace) | Menlo |

All three ship with macOS, so the app bundles no fonts.

The font, the size and the line width of a note are settings (Settings → Editor, section 7.10), built in milestone 8 of the plan. The values in the tables below are the defaults. What the settings change, and what they leave alone:

- **Font** sets the body for Inline and Read. Choose System, Serif or Monospaced. Titles and the first three levels of heading use the system sans-serif. Code stays monospaced.
- **Size** sets the reading body from 13 to 22 points, 16 by default. Headings and code scale with it. Source has independent settings.
- **Use full width** expands Inline and Read within the page margins. Turning it off restores the saved measure. Source always takes the available width.
- **Line width** is the widest the note's column grows, from 480 to 960 points in steps of 40, 640 by default.
- The settings are for the note in the window. The capture panel, the quick entry box and the interface keep their own type (sections 6.4 and 7.6), and a web page or PDF made from a note keeps the design's 16 points and 640 measure (section 11), so what is sent to someone else does not depend on how its writer likes to read.

### 6.2 Read view

[Inline](mockups/pro.html#inline), [Read](mockups/pro.html#today) and the [saved article](mockups/pro.html#reading) use the same content measure. Centre the column inside the pane. Put the scrollbar against the pane edge, clear of text, code and callouts. Opening Details moves that edge to the divider. The article keeps its own navigation, highlights and browser action.

| Element | Family | Size / line height | Weight | Notes |
|---------|--------|--------------------|--------|-------|
| Heading 1 | System | 30 / 1.18 | 700 | Use the note title once |
| Heading 2 | System | 20 / 1.3 | 600 | 26 above, no rule |
| Heading 3 | System | 17 / 1.35 | 600 | Space above |
| Headings 4 to 6 | Sans | 16, 14 and 13 | 600 | Added in milestone 3. The sixth is in `muted` |
| Body | Sans | 16 / 1.72 | 400 | 6 above and below each paragraph |
| Strong | Sans | 16 | 700 | |
| Task item | Sans | 16 | 400 | Done items struck through in `muted` |
| Link | Sans | 16 | 400 | Accent, underlined at 35% accent, underline offset 3 |
| Code block | Mono | 13.5 / 1.65 | 400 | Code background, radius 10, padding 14 × 16, 16 above |
| Tag | Sans | 14 (0.875 of the text around it) / 1.6 | 400 | A chip, section 7.13. Added with tags on 20 December 2026 |

Headings are in the text colour, never the accent.

As built in milestone 3, the read view is GPUI Kit's text view with these values given to it, and a few things come out differently because of what it and GPUI allow:

- The first-level heading has no letter spacing: GPUI 0.3.0 does not have it. The space below it is the 6 that separates any two blocks, not 4.
- The one blank line that Markdown needs between two blocks is drawn 4 high, not as a line of text, so that with the 6 above and below it two blocks are 16 apart. Each further blank line is a full line, so extra space someone has typed is kept. The inline style does the same, and the short row still takes the caret.
- A link's underline is 40% of the accent and sits where GPUI puts an underline; the offset of 3 cannot be set.
- Lists, block quotes, tables and rules are drawn as the Kit draws them, in the theme's colours: a quotation is in `muted` with a bar in the hairline colour at its left, and a table has hairline borders and a header row on a light tint.
- A code block has a title bar: the name of its language, where its fence gives one, on the left, and Copy and Edit on the right (section 7.6).
- Front matter is not shown as it is written. In its place, above the title, are the tags it gives, as one row of chips (section 7.13), and its other fields under them (section 7.29). A note whose front matter has neither shows nothing there. An exported page leaves all of it out.
- A footnote's text is gathered at the end of the note, after the space that ends it.
- An image is shown at its own size and never wider than the column. One that cannot be shown (the file is missing, or the address is not a file in the notes folder) shows a broken-image mark and its alternative text.
- The note ends with 54 of space, as the mockup's sheet does.

### 6.3 Edit view

[Source](mockups/pro.html#source) shows Markdown across the pane. Its optional gutter numbers logical lines and exposes fold arrows for collapsible sections. The status area reports line and column. Settings → Editor controls the numbers and status separately. The Source appearance can follow the window or use Pro Light or Pro Dark independently.

| Element | Treatment |
|---------|-----------|
| All text | SF Mono by default or Menlo. Use 12, 14 (default), 16 or 18 points with 1.6 line spacing. |
| [Gutter](mockups/pro.html#source/light/detail) | Numbers are two points smaller, muted except on the active line. A wrapped line has one number. Keep a 10-point gap to the text. |
| [Folding](mockups/pro.html#source-folded/light/detail) | Down arrow for an open section, right arrow for a folded one. Keep the control visible at rest beside foldable headings, code fences and front matter. Inline and Read reveal open arrows on hover and keep folded arrows visible. |
| Cursor position | Bottom right, 11-point monospace, one-based line and column. An independent setting hides this row. |
| Markdown marks (`#`, `**`, `- [ ]`, `[[`, backticks) | `muted` |
| Heading lines | Weight 700 |
| Done tasks | `muted`, struck through |
| Wiki links | Accent |
| Tags (`#tag`) | `secondary`. Added with tags on 20 December 2026 (section 7.13) |
| Heading lines, HTML tag names | The theme's `keyword` colour. This row and the four under it were added on 26 December 2026, when the user asked for HTML and markdown to be highlighted in the source view. Where an element above has a colour of its own, that one is drawn |
| Link text | The theme's `function` colour |
| HTML attribute names | The theme's `type` colour |
| Attribute values, addresses written out, inline code | The theme's `string` colour |
| HTML brackets and comments | `muted` |
| Fenced code | Syntax colours from the theme over the code background. A fold keeps the closing fence. |
| Caret | Accent, 1.5 wide |
| Front matter | As written, with no styling |
| A paragraph that is not being written, with Dim Other Paragraphs on | Its text, its marks, its wavy lines and the ink of a highlight at 38%. The ground of code, the numbers and the arrows stay as they are |
| The line being written, with Typewriter Scrolling on | At the middle of the page. There is half a page of space after the last line |

**Inline style.** Milestone 9 of the plan added, on 20 December 2026, a second way to draw the edit view, now chosen on the sheet (section 7.4). Source remains the default. In it the note is drawn as the read view draws it (section 6.2), block by block, with one difference: the block the caret is in shows its markdown. What is selected stays as it is drawn (decision 91 of the plan). The mockup's Inline button shows it.

| Element | Treatment |
|---------|-----------|
| A block the caret is not in | As the read view draws it: the same type, images, diagrams, checkboxes and code |
| The block the caret is in | Its markdown as written, in the body type of the read view, with the marks in `muted` |
| An image or a file with a line to itself (section 7.19) | Always drawn, at the same size. The caret never goes into it: it is selected whole, with a ring 2 thick in `secondary`, 3 outside it, radius 8. The same ring is on each one in a longer selection, and on one whose description holds the match Find is on. Its markdown shows only while it is typed, or after **Markdown** in its bar, until the caret leaves. After **Markdown** it is in a box of the picture's own size, on the code background with a radius of 10 and 14 inside its edge, so nothing below moves, not even while what is typed is no longer an image. In a picture whose top is out of sight the markdown is put lower down, where it can be seen. `↩` and `esc` bring the picture back, selected |
| The bar over a selected image or file | Made as the formatting bar is, 8 above it at its left edge, in the formatting bar's place: a field for the description, 190 wide, then **Show in Finder** for an image, **Markdown**, and a bin. It stays inside the view when the top of the image is out of sight. `esc` hides it and keeps the ring |
| A heading being edited | Its markdown at the size, family and weight the read view gives that level, so the line does not change height when the caret enters it. A second-level heading loses its rule and its time badge while it is edited |
| Fenced code being edited | Its markdown, fences included, in the monospace on the code background, as section 7.6 draws code. This is the monospaced code in the edit view that the table above could not have |
| Front matter | As the read view draws it: the row of its tags as chips and its other fields under them, or nothing when it has neither. A click on the fields puts the caret in it. While the caret is in it, as written, fences included, in the monospace on the code background, in `secondary`. A note opens with the caret at the start of its body, below the front matter, and `↑` from the first line of the body goes into it |
| A footnote's definition | Where it is written, drawn as the read view draws the footnote at the end of the note: its number, its text and the `↩` back to where it is cited. While the caret is in it, as written |
| Text no drawn block covers: a link reference definition, an HTML comment, a footnote that nothing cites | Always as written, as the block being edited is drawn, because the read view draws nothing for it and it could not otherwise be seen or reached |
| The end of the note | The read view's space below the last block, 54 after the gap of 6 |
| Scroll bar | The read view's, over the same column, shown while the note scrolls |
| `⌘E` to the read view and back | The block at the top of the view, and how far it has scrolled past the top, are kept, so the same text stays under the eye. The caret stays where it was and the view is not scrolled to it |
| Blank lines between blocks | Not drawn, as in the read view, until the caret is on one: then the lines up to the caret are. `↑` and `↓` step over them; `←` and `→` reach them. A selection over several blocks does not change the gaps between them |
| Caret | Accent, 1.5 wide, as tall as the type, in the gap between two blocks too. It blinks every 500 ms for five seconds after a move or edit, then stays visible. It stays still with Reduce Motion or during composition |
| The caret, or the moving end of a selection, going out of sight | The view scrolls to bring it back, keeping 28 points clear of the edge, and 48 above a selection so that the formatting bar does not cover its row. A selection made all at once, by a double click or Select All, leaves the view where it is |
| Selection | The text selection tint behind the text, which stays drawn as the read view draws it. A block with no text of its own, such as a formula, has the tint behind all of it with a radius of 4. A selection of the markdown itself, such as a link's address, leaves the block showing it |
| A selection, once the mouse button is up | A formatting bar above its first row: **B**, *I*, ~~S~~, a marker pen and `<>` for bold, italic, strikethrough, highlight and code, then Link; then, after a hairline 16 high, **H1**, **H2** and **H3** at 11.5 semibold, icons for a bulleted and a numbered list, Todo, and quotation marks for a quotation. Each is the action of the same name in the Format menu, and a second press takes the format away again. What all of the selection has already is on the selection tint. In a table there is nothing after Link. With no room above the first row, as at the top of a note, the bar is under the last one. The bar is the sheet colour with the find bar's edge and shadow, its buttons 26 high with the `hover` and `pressed` tints, 12.5 type, no accent. It goes when the selection does, and stays inside the note's view when the selection's first row has scrolled out of it. Since 27 December 2026 Source has the same bar in the same place, and neither has it over a space, or over nothing but code or front matter |
| A `/` at the start of an empty line | A list under the caret, or over it when there is no room below: a name at the left and what it is written with at the right, in the code font at 11 points in `muted`. Rows 26 high, ten at most before it scrolls, at least 260 wide, with the edge and the shadow of the formatting bar. The chosen row has the selection tint, the one under the pointer the `hover` tint. No icons and no accent. Source and Inline have the same one |
| The size of a new table being chosen | A grid in the place of that list, or at the caret for Insert Table…: eight squares by eight, 20 across with a radius of 3, 3 apart and 10 from the edge, each with a hairline round it. Those of the table are on the `pressed` tint, and the first row, which is the header, on `muted` at 50%. Under them is the size, "3 columns, 3 rows", and in `muted` at 11 points what the keys do. The edge and the shadow are those of the list. No accent |
| Text being composed by an input method | Underlined in the text colour |
| A misspelt word | The same wavy line as the source view, in every block |
| A block that is not being written, with Dim Other Paragraphs on | All of it at 38%, with its pictures, its boxes and the bar of its code. A list steps back as one. It changes at once, with no fade, so that nothing moves at the edge of the eye while typing |
| The line being written, with Typewriter Scrolling on | As in the source view |
| What Find has found | The same tints as the read view (section 7.9), in every block |
| A link in a block the caret is not in, external or wiki | A link, as in the read view: the pointer is a hand over it and a click follows it. The click does not put the caret in the block |
| The pointer resting on such a link for half a second | A small popover under the link: where the link goes in `secondary`, a wiki link by its note and heading and any other by its address, shortened in the middle if long, and an Edit button. It is the sheet colour with the find bar's edge and shadow, 12.5 type, and goes 280 ms after the pointer leaves both it and the link. Another link the pointer crosses on the way to it does not replace it; that link's popover comes once this one has gone |
| Edit in that popover | Selects the link's words and opens the field for its address, as Link on the bar does. For an address written by itself it puts the caret in it |
| Link on the bar | A field for the address takes the bar's place, 260 wide at 12.5, with "Web address or [[Note]]" in `muted` while it is empty. On a link it has the address, and Remove after a hairline. The words stay selected behind it |
| A link in the block the caret is in | Markdown like the rest of the block. `⌘` and a click follows a wiki link there, as in the source view |
| Drawn code | The title bar of the read view (section 7.6). Edit puts the caret at the start of the block's code, so the block shows its markdown; a block that shows its markdown has no bar |
| A diagram that can be drawn (section 7.7) | Always drawn, and selected as an image is, with the same ring and a bar in the same place. Its source shows only after **Source** in the bar, until the caret leaves or `esc` |
| A part of a selected diagram | Outlined 2 thick in `fg`, 3 outside it, radius 6; a line is drawn over in `fg`, 2.5 thick, and its words outlined. The ring round the whole goes to `hairline` while a part is selected. The part under the pointer is outlined 1.5 thick in `muted`. A box that can be joined has a dot 7 across at the middle of each side, `bg` with an edge in `fg`; a line being drawn is 1.5 thick in `fg`. None of it is in the accent |
| Writing on a part | A field over the part, its middle on the part's, made as the bar is: 13 type, at least 150 wide. Members and attributes are in the monospace, at least 260 wide |
| The bar over a selected diagram | For the whole: **Add**, the direction where the kind has one, **Larger**, **Source**, **Save** and a bin. For a part: **Add**, what can be chosen for it with the choice now made, such as "Shape: Box", **Words**, **Members** or **Attributes**, **Reverse**, up and down, and a bin. A chevron marks what opens a menu. A refused edit says "Mermaid cannot draw that" at its end, in `secondary` |
| A diagram's source being edited | As fenced code being edited, with the drawing 12 under it, centred. While it cannot be drawn, what the parser says in `muted`, over the last drawing at 40% |
| The pointer over an image that is alone in its paragraph | Save in the image's top right corner, as in the read view (section 7.7) |
| Notes offered after `[[` | The same list as the source view's (section 7.2), drawn by the app under the caret here: the sheet colour, a hairline edge, the selected row in the selection tint, the folder or title at the right in italic `muted`. `↑` and `↓` choose, `↩` writes the link, `esc` closes it. What does not fit in 460 is cut short with three dots, before what is at the right. The headings after `[[Note#` are in the same list, with "Heading 2" at the right, or the note's name where only some of it was typed. A note found by another name it has is a row with that name, and its own at the right, there and in the palette. It is offered for what is typed, not when a click or a tick changes the text near a `[[` |

The two views were made to match on 20 December 2026, at the user's asking: they share one style, one set of plugins and one title bar from `reader.rs`, and a note switched with `⌘E` keeps its place and its look. Three differences are left, each because of what GPUI Kit allows. The read view gathers footnotes into a list after the space that ends the note, and the inline view draws each where it is written, which for footnotes written at the end is the same place less that space. A link reference definition and an HTML comment show their markdown in the inline view and nothing in the read view. The block the caret is in shows its markdown.

A click uses the rendered geometry and the parser’s source ranges. Blocks without ranges use text alignment. Double and triple clicks keep the original target when showing the markdown moves the text. Dragging extends the selection by word or line. The formatting bar fades in over 100 ms (80 with Reduce Motion). Escape dismisses it without changing the selection.

Read mode shows the rendered note (section 6.2), from milestone 3. For the moment that takes to make, which is too short to see in an ordinary note, the sheet still shows this view; it does not take the keyboard or the pointer then.

### 6.4 Interface

| Element | Family | Size | Weight | Colour |
|---------|--------|------|--------|--------|
| Sidebar row | Sans | 13 | 400; 600 when selected | `fg` |
| Sidebar section label ("Folders") | Sans | 12, sentence case | 600 | `secondary` |
| Sidebar count | Sans | 11 | 400 | `muted` |
| Note title in list | Sans | 14.5 / 1.3 | 600 | `fg`, one line, truncated |
| Note snippet | Sans | 12.5 / 1.45 | 400 | Secondary, one line, truncated |
| Note date | Sans | 11 | 400 | `muted` |
| Daily date | Sans | 13 | 600 | `fg` |
| Path ("Daily / 2026-12-19") | Sans | 12 | 400 | `muted` |
| Controls and search | Sans | 12 to 12.5 | 400 | secondary |
| Capture panel text | System | 19 / 1.5 | 400 | `fg` |

The screen values above describe the Pro window. Printed pages and exported files use the separate document rules in section 11.

## 7. Components

### 7.1 Sidebar

- Rows are 13-point text with a 16-point icon, 8 apart, padded 6 × 8, radius 7, 2 between rows.
- Fixed rows in order are Today, All notes, Inbox, Todo, Links and Explore. Counts use `muted` at the trailing edge. Explore has no count.
- Folders and Tags are disclosure buttons with a 10-point chevron, 12 above and 4 vertical padding. Tags starts closed. Opening a section fades the rows in over 140 ms with 4 points of downward movement, or an 80 ms fade with Reduce Motion.
- Folder rows carry a 10-point chevron, rotated 90° when open. Child folders are indented to 30. The templates' folder has no row (decision 94 of the plan).
- A neutral tint and semibold label mark selection. Today uses red, Todo forest, Links petrol and Explore plum. All notes and Inbox take the accent. Any of the six can be given another of the seven accents (decision 83 of the plan), from Icon Colour on its menu or in Settings (section 7.10). Keep user-chosen folder colours.
- Icons are 16-point line icons, 1.4 stroke, round caps and joins, no fills.
- Settings (decision 55 of the plan) is a 28-square button at the top right of the sidebar, level with the traffic lights and 8 from the edge: an icon of two sliders in the secondary colour, radius 7, with the hover tint and nothing behind it at rest. A click opens the Settings window, the same action as `⌘,`. With the sidebar hidden it goes too, and `⌘,` and the menu remain. From 20 to 25 December 2026 it was the last row of the foot (decision 30).
- The foot (decision 32 of the plan). Trash is fixed at the bottom of the sidebar, below the folder tree and at least 8 points clear of it, with the update row above it when there is an update. The folder tree scrolls in the space above the foot, and the foot does not scroll with it. A Calendar row there went on 22 December 2026, when the calendar moved under Today, which it has since left (section 7.12).
- The Trash row (decision 32 of the plan) and the Trash it opens. Asked for by the user on 20 December 2026: "Let the user manually delete the trash and have a trash section (with icon) between the calendar and settings on the side bar".
  - The row is built as the others are: a bin icon (a lid with a handle over a body that narrows to its foot, with two upright strokes inside, the same line icon), the word "Trash" and, at the right, how many items it holds, in `muted` 11-point type as a folder's count, with nothing when it is empty. It is drawn selected while its list is shown, as Inbox is, icon in the accent. A note or a folder dragged over it takes a folder row's drop look, the selection tint with the drop ring. Its right-click menu holds Empty Trash.
  - Its list takes the note list's column. The header reads "Trash", with an Empty button at the right while it holds anything. The rows are built as note rows are, latest first, with the meta line "Today, 14:32 · Work": when it was deleted and the folder it was in. A folder's row has the folder icon before its name and "3 notes" where a snippet would be. With nothing in it the column says "The Trash is empty" in `muted`, where the list's other empty states sit.
  - An item on the sheet has "In the Trash, deleted today, 14:32 from Work" in the header, where a note's path is, and Put Back and Delete Now at the right. Until 26 December 2026 these were in a bar of their own under the header. A note is drawn as the read view draws it, images and diagrams included, and cannot be changed, so the edit/read switch is not drawn. A folder is drawn as its icon, its name and how many notes it holds, centred on the sheet.
- "Searches" label (25 December 2026), between Folders and Tags and built as they are. It is there only when a search is kept, and starts open. Its rows are tag rows with the magnifying glass, the search's name and no count, and a tooltip with its words where the name is not the same. The selected one follows the rule above.
- "Tags" label, under the folder tree, as the "Folders" label is: 20 above, 6 below. It is there only when some note has a tag. Tag rows are built as folder rows are, with a `#` icon (two upright strokes leaning right and two across, the same line icon) in place of the folder, the tag's name and, at the right, how many notes have it, in `muted` 11-point type. A nested tag is a row under its parent, indented as a child folder is, and the parent has the chevron (section 7.13).
- A folder being named, when it is new or on Rename, keeps its row: the name becomes a field in the row's own 13-point text with the name selected, on the field tint, radius 5, reaching 5 beyond the text on each side. Return or a click elsewhere takes the name; Escape leaves the folder with the name it had, which for a new folder is "New Folder".

### 7.2 Note list

- The 14-point semibold list title opens the sort menu. Compose is at its right. All notes has Show Daily Notes in its menu, after the orders. Search sits below with the ⌘K hint. Date groups follow the sort field. Pinned notes stay first. Daily lists use month dividers. Trash has Empty in place of Compose.
- An eye before Compose, the same 28-point button, shows what the list leaves out (decision 93 of the plan). In a daily list that is every day but today with nothing written in its note, and in All notes it is the daily notes. It is there only while there are any. While they are shown it has the selection tint, and pressing it again hides them. The menu of a daily list has Show Empty Daily Notes after the directions.
- A row has a one-line title, a short excerpt when available and a metadata row with folder and date. Keep the folder visible when titles match.
- A note with nothing written in it has "Nothing written yet" in `muted` where the excerpt goes. Today has a row like this, without the folder, before it has a file.
- Rows are separated by a straight hairline inset 12 from each side. The hairline is dropped directly above and below the selected row.
- Selected row: the accent tint from section 4, with no drop shadow.

**The order.** Date edited, date created or name, each either way round, kept for each folder, each tag and All notes. The date in a row is the date created when that is the order. The daily notes, under Today or their own folder, are always in order of the day each is for, newest first unless turned round, and their rows show that day ("Today", "Yesterday", "Sunday", "30 November").

**Month dividers.** Asked for by the user on 22 December 2026. The list of daily notes has a label wherever the month changes, "December 2026", drawn as the pinned group's labels are, with 14 above every one but the first. Notes in the folder that are for no day come last under "Other notes". Pinned notes stay above the months. No other list has dividers.

**Several notes selected.** Each has the selected-note tint. Rows that touch are one shape: the corners between them are square and the hairline stays. The keyboard's ring is on one row only, the last the selection was taken to. The sheet says "3 notes selected" at 20 points in the serif, in the secondary colour, over a line in `muted`, and the header above it is empty. The chip under a drag says "3 notes".

**No note selected.** `esc` in the list, `⇧⌘A`, **Deselect** in the note's menu and a click below the last row. No row is tinted, and the sheet has what its place has without a note (section 7.9).

**Renaming.** A field takes the place of the title in the row: the title's own type, the sheet colour behind it, radius 5, the ring of section 8, drawn 5 past the text on each side so that the text does not move.

**The pinned group.** Drawn for milestone 8 of the plan, which asked for it to be drawn before it was built. The drawing was made by the session that built it and had not been shown to the user when it was built; it is a proposal until they have seen it.

- When any of the notes the list is showing are pinned, they come first, under a label, "Pinned", and the rest follow under a second label, "Notes". When none is pinned there are no labels and the list is as it was. When every note shown is pinned there is no "Notes" label.
- A label is the sidebar's section label (section 7.1): 11 points, weight 600, upper case, tracked 0.05 em, in `muted`. It is inset 12 from each side, in line with the titles, with 4 above and 2 below; the second label has 14 above it, and the row before it has no hairline, since the label does the separating.
- A pinned row is an ordinary row: the same title, snippet, date, selection tint and hairlines. Nothing on the row itself marks it; its place under the label does. Within each group the order is the list's own.
- A pin belongs to the note, not to the folder it was pinned in: the note is in the pinned group of every list that shows it (All notes, its folder and the folders above it, and the daily notes if it is one).
- A note is pinned and unpinned from its menu ("Pin Note", "Unpin Note"), and the open note from File → Pin Note and the palette.
- Search results (section 7.9) have no pinned group.
- No accent, and no colour that is not already in the list.

The header has two states.

- At rest it is as above. The search button opens the jump-to palette, and its tooltip shows `⌘K`.
- While a search is on (`⌘⇧F`) a field takes the place of the name and the search button: 28 high, radius 8, on the field tint, with the text being typed at 12.5 points in `fg`, the focus ring of section 8, and at its right a close button 18 square with radius 5 and a cross in `muted`. Before that, once something is typed, is a button of the same size with a 12-point bookmark (25 December 2026): an outline in `muted`, filled in `fg` for a search that is kept.
- The results take the list's place (section 7.9). The new-note button stays where it is.

#### 7.2.1 The board of notes

Added on 31 December 2026 (decision 100 of the plan). It is not in the mockup. It is the Todo page's board (section 7.15.2) with notes on it, and what is not said here is as it is there.

- The button is before New note at the top of the list, 28 square as that is, with the board's icon, on the neutral selection tint while the board is shown. It is there for a folder, the Inbox and a tag.
- The title is the folder's or the tag's name, at the size and place that "Todo" has. The header has "9 notes", or "2 notes selected".
- A card has the note's title in 13.5-point semibold, two lines at most, then two lines of how it begins at 12 points in the secondary colour, cut short with "…". Under them, at 11 points in `muted`, are the folder with its 12-point icon where the note is in another than the board's, and the list's date at the right. A note that is selected has the selected-note tint.
- After the last column is "+ New Column", 13 points in the secondary colour. A field takes its place while a name is typed, on `bg` with the drop ring and in the type of a column's name. A column's name has its menu under the right button, and an empty column a cross at its right, 20 square, under the pointer. An empty column says "No notes".
- Of several notes that are dragged, what follows the pointer is a card with "2 notes" on it, and each has left its place at 40%. A column that is dragged by its name goes as its name, on `bg` with the shadow of an overlay, and the column it would take the place of has the drop ring.

### 7.3 Note header

The 50-point header has a hairline below. Every page has the same one: a note, the two calendars, Todo, Links and a saved page, Explore, the Trash and a comparison. The user asked on 26 December 2026 for the pages to be gone through and made consistent, and this is the order of what is in it:

1. At the left, the buttons that show and hide the columns.
2. What moves about: the arrows of a day, a week or a month, with Month and Week after them, or the way back from a saved page.
3. Words, in the secondary colour: where the page is, or how much is on it.
4. At the right, what the page can be told to do: what it leaves out, then how it is shown, then the button that is the page's own, which is the note's menu or Add a link.

What can be pressed for the page as a whole is in the header and not in a second bar under it. A button with a name is 26 high on the field tint, radius 6, 12.5-point medium, wherever it is in the header.

The first two buttons toggle the sidebar and note list. Links and Explore have no list, and have the first alone. Below 620 points of available space the side padding shrinks to 6. On an open daily note the previous and next arrows flank a calendar button, which opens the daily calendar at that day (section 7.12.1). Its accessible name includes the full date, and its tooltip has `⎋`, which does the same. A day without a note shows the date there instead and drops the weekday in compact mode.

Other notes show their path in the secondary colour, truncated as needed. Each folder in it is a button that shows the folder, with radius 5 and the hover tint, and the slashes are in `muted`. At the far right, after the switch, is a 28-point button with three dots in a ring, which opens the note's menu with the exports added. Both were added on 22 December 2026. Share and Show Note Info are in that menu, and have been since 25 December 2026, when their own buttons beside it went (decision 55 of the plan). The switch stays on the right. This replaces the week at the user’s request on 21 December 2026.

On the Todo page the header holds the summary at the left, where a note's path would be, and Show completed at the right in place of the switch. With no note selected there is no switch, since there is nothing to switch. With something in the Trash on the sheet it has what section 7.1 says.

In a note's own window the strip starts past the traffic lights, which are level with it. A daily note's date has no chevrons there. In the main window, the sheet of a note that is open in its own window has the path and no buttons.

The window of a markdown file from outside the notes folder (26 December 2026, plan section 3.35) has the same strip. It shows the folder, from `~` when it is under home, in the secondary colour and truncated first, then the file's name with its extension in the primary colour, never truncated away. A click on them shows the file in Finder. After them is a small button, Add to Inbox, or To Inbox when the window is narrow. The switch and the three dots follow; the menu has Show in Finder, Add a Copy to Inbox, Print and the two exports. The rest of the sheet is a note's. Its callouts (section 7.11) are warnings with two buttons, Keep Mine and Use the File’s, or Save It Again and Close Window.

### 7.4 Note switch

Source, Inline and Read share a track in the field tint, radius 8, 2 padding. Segments are padded 3 × 13, radius 6, 12-point text in secondary colour. The active segment is the sheet colour with a `0 1 2` shadow at 16% black and text in `fg`. `⌘E` toggles Read and the last editor. In a narrow sheet the segment padding falls to 7 on each side.

### 7.5 Checkboxes

17 square, radius 5, 1.5 border in `muted`, 10 to the right before the label. Ticked: filled with the accent, tick drawn in `bg`. Clicking toggles the item in the read view.

As built in milestone 3 the box is GPUI Kit's, which fixes some of this: 15 square, radius 4, 8 before the label, and a tick that is white in a light theme and black in a dark one, not `bg`. The border and the accent fill are from the theme. Clicking changes one character of the note and saves it. The text of a done item is in `muted` and struck through.

### 7.6 Code blocks

Code background, radius 10, padding 14 × 16, no border. Syntax colours come from the theme's four syntax tokens; everything else is `fg`. No line numbers.

As built in milestone 3: keywords take `keyword`, function and constructor names `function`, types and enums `type`, and strings `string`. Comments, numbers, punctuation and operators are `fg`, because the theme has no token for them. The languages highlighted are Bash, CSS, Go, HTML, JavaScript, JSON, Python, Rust, SQL, Swift, TOML, TypeScript and YAML; a block in another language, or in none, is all `fg`.

**The title bar.** A drawn code block has a bar across its top, 30 high, on the block's own colour with a `hairline` under it. On the left, in line with the code, is the name of its language in `muted`, where its fence gives one. On the right are Copy and Edit: 12.5 type in `secondary`, the `hover` tint and `fg` under the pointer, 8 from the edge. Copy puts the block's code on the clipboard and reads Copied for a moment. Edit goes to the block's markdown: from the read view it turns to the edit view with the caret at the start of the code, and in the inline style it puts the caret there. The code begins 12 below the bar. The bar is always there, in the read view and in the inline style alike, and is made by one piece of code for both.

### 7.7 Diagrams

Mermaid diagrams render in the read view in place of their code block.

A diagram under the pointer has Save in its top right corner in the read view. In the inline style Save is in the bar over a selected diagram (section 6.3), since 22 December 2026, so that it does not cover a part of the diagram. The corner button is the sheet colour with the find bar's edge and shadow, 12.5 type in `secondary`. It asks where to save and writes the diagram as an SVG file, in the colours of the theme it is drawn in. An image that is alone in its paragraph and is a file in the notes folder has the same button, which writes a copy of the image. An image in a line of text has none: GPUI Kit draws those and does not say where.

- Centred in the note column, never wider than it, with 16 above and below. No box or background: the diagram sits on the sheet.
- Themed from the same tokens so a diagram never looks pasted in from another app: lines and text in `fg`, node fills in the code-block background, node borders as hairlines at higher strength, emphasis in the accent, and labels in the sans-serif body font. As built, the labels are in Helvetica Neue, the body font's fallback (section 6.1): the diagram is drawn as a picture by a renderer that cannot find the system font under its private name. Where a diagram needs more than one fill, as a pie chart and a Gantt chart do, the others are the syntax colours, washed over `bg`.
- The diagram re-renders when the theme or accent changes.
- A diagram that fails to parse shows its source as a normal code block with the error message beneath in `muted`. It never shows a blank space. As built: the message is the parser's own, at 13 points, 6 below the block.
- In the source style the diagram stays as its source, styled like any other fenced code. In the inline style it is edited where it is drawn (section 6.3).
- Clicking a diagram in the read view, or **Larger** in its bar in the inline style, opens it larger in an overlay; `Esc` closes it. As built in milestone 3: the pointer is a hand over a diagram. The overlay covers the whole window with the scrim (section 5.2). The diagram is on a panel in `bg` with the sheet's shadow, radius 12 and 24 of padding, centred, at the largest size that leaves 40 around the panel, and never more than three times the size it has in the note. A click anywhere closes it as well as `Esc`. Nothing behind it can be clicked while it is open.

**Formulas** (decision 62 of the plan, 25 December 2026) are drawn in `fg`, or in the colour of the text round them, at 1.1 times its size, with KaTeX's letters. One in a line of text sits on its baseline. One by itself is centred in the note column, never wider than it, with 6 above and below besides the gap every block has. One that cannot be read is shown as a diagram that cannot is. In the inline style, one by itself that is being edited is as fenced code, with the drawing 12 under it.

### 7.8 Capture panel

- 580 wide, placed in the upper third of the screen, radius 18.
- Capture-panel tint over blur, hairline edge, shadow `0 26 76` at 34% black.
- Text area padded 22 × 26, at least 104 high, system 19 / 1.5, accent caret.
- Footer, above a hairline, 11.5-point text in secondary colour: `⌘↩ Add to today`, `⌥⌘↩ New note in Inbox`, and `esc Close` at the right. Key glyphs are in `muted`.
- It appears over whatever app is in front and does not bring the main window forward.

As built in milestone 4:

- The corner radius, the edge and the shadow are the ones macOS gives a panel with no title bar, not the radius of 18 and the `0 26 76` shadow above. GPUI offers a window neither. On macOS 27 the corners are a little tighter than 18 and the shadow is the system's own for a floating panel.
- It is placed on the display the pointer is on, centred, with its top edge a fifth of the way down the visible area. It is 141 high when empty: the 104 of the text area and a 37-point footer.
- The text area grows with its text from two lines to twelve, the panel growing downwards with it, and scrolls after that.
- GPUI Kit's text area keeps 10 × 8 of padding of its own, so the padding around it is 16 × 14 to make the 26 × 22 above.
- When a capture cannot be saved, the footer's two hints at the left give way to the reason in 11.5-point text in the error mark colour (section 5.2); a reason longer than the line wraps and the panel grows to hold it, as built with the menu bar's quick entry box (it was first cut short with an ellipsis); `esc Close` stays at the right. The text stays in the panel.
- A misspelt word has the wavy underline of section 8, drawn by GPUI Kit's text area in the same colour.
- A click outside the panel closes it and keeps the text.

**Menu bar icon and quick entry box.** Added on 19 December 2026 (the plan, decision 27). Neither is in the mockup; this is their specification.

- The icon is the mark of section 14.2, the drawing in `assets/brand/mark.svg`: the notebook as an outline, with its band and its ribbon, drawn for this size. It is drawn in an 18-point square as a template image. Until 20 December 2026 the mark was the outlined pane with the solid sheet on its right, drawn 16 points across (section 13). A template image has no colour of its own: macOS draws it in the menu bar's own text colour, light or dark, and reverses it while the icon is pressed. So the mark stays one colour, is never the accent, and is not redrawn for the menu bar.
- A click opens the quick entry box under the icon: its top edge 6 below the menu bar, centred on the icon, and moved left or right as far as it must be to stay 8 inside the edge of that display.
- The box is the capture panel's surface in a smaller form: 420 wide (460 since 20 December 2026, for a third choice), the capture-panel tint over blur, and the same window, so the same system corners and shadow.
- Top to bottom: the title, a hairline, the text, a hairline, the options, a hairline, the footer.
- Title: one line, system 17, weight 600, `fg`, padded 14 × 20, with the placeholder "Title" in `muted`. With Today's note chosen it is drawn at 40% and cannot be typed in.
- Text: system 17 / 1.5, `fg`, padded 14 × 20, at least three lines high and growing to ten before it scrolls. The caret is the accent. It has the keyboard when the box opens.
- Options, one row padded 10 × 20: at the left the destination, a two-segment switch built as the edit/read switch is (section 7.4), reading "Inbox" and "Today’s note"; at the right a checkbox as in section 7.5 with the label "Open in Russ.MD after saving" in 12-point secondary text.
- Footer: as the capture panel's. At the left `⌘↩ Save to Inbox`, or `⌘↩ Add to today` when that is chosen; at the right `esc Close`. A capture that cannot be saved puts the reason there in the error mark colour, as in the panel.
- A right click or a control-click on the icon shows a native menu: Open Russ.MD, Today's Note, Quick Capture, a separator, Settings…, a separator, Quit Russ.MD.
- The box closes on a click outside it, like the panel, and keeps what was typed.

As built in milestone 4, the same day. Seen in Paper Light and Paper Dark; what could not be seen is in the plan's notes on milestone 4.

- The icon is drawn from `assets/brand/mark.svg` itself, its 512-unit square scaled to the 18-point one. The mark has its own margin in that file, so the notebook comes out 11 points across and 13 tall, 16.5 with the ribbon, centred across the square. Its three paths, the outline, the band and the ribbon, are filled in a template image with the even-odd rule the file gives, by which the outline's inner edge cuts its outer one out. When the mark was the pane and the sheet it came out 15.6 points across, and the pane's inner edge cut its outer one out.
- The box opens 420 wide and 244 high: the title 54, the text 105, the options 47 and the footer 37, with their hairlines. It grows with the text to ten lines.
- The title and the text start on the same line down the box, 20 from its edge. GPUI Kit's fields keep 10 of that themselves.
- The checkbox is GPUI Kit's, as in section 7.5 as built: 16 square at this size, the accent fill and the border from the theme. Its label is drawn by the app, so that it can be 12-point secondary text.
- With Today's note chosen the title and the hairline under it are drawn at 40%.
- The failure reason in the footer wraps when it is longer than the line, and the box grows to hold it. The capture panel does the same.
- The box has no title bar, so its corners, edge and shadow are the system's, as the panel's are.
- The menu is AppKit's own and takes the system's look.
- Since 20 December 2026 the destination has three segments, "Inbox", "Today’s note" and "Todo", and the box is 460 wide to hold them. With Todo chosen the title is drawn at 40%, as with Today's note, and the footer reads `⌘↩ Add to today’s todos`.
- Since 25 December 2026 there is a fourth, "Link", and the box is 520 wide. With Link chosen the title is in use, and the footer reads `⌘↩ Save to Links`.
- Since 21 December 2026 the segments read "Today’s note", "Todo" and "Inbox", in that order, and the box opens on the one chosen in Settings → Quick add, Today's note by default, with the title at 40% when that is not Inbox. The checkbox opens ticked or not as that pane says, off by default; ticking it in the box changes this entry only.
- **The todo box** (decision 33 of the plan). `⌃⌥A` opens a third form of the same window, placed as the capture panel is: 520 wide, one line of system 19 padded 26 × 18 with the placeholder "Add a todo for today" in `muted`; its window is titled "Add a todo" for assistive software, and the footer, `↩ Add to today’s todos` at the left and `esc Close` at the right. It is 103 high. A todo that cannot be added puts the reason in the footer, as the panel does.
- In Settings the Shortcuts pane has a second group, "Menu bar", with one row built as the others are (section 7.10): "Show Russ.MD in the menu bar", the line "A click opens a quick entry box. A right click shows a menu" under it, and a switch.
- Settings has a Quick add pane, after Shortcuts, with the plus icon, added on 21 December 2026. Its group "When the quick entry box opens" has two rows built as the others are: "Save to", with "Where the box saves to when it opens" under it and a three-segment switch built as the note font's is, reading "Today’s note", "Todo" and "Inbox"; and "Open in Russ.MD after saving", with "Whether the box starts with this ticked" under it and a switch.

### 7.9 Other surfaces

These are not in the mockup. They follow the same rules and are drawn when their milestone starts; each row says whether it is built.

| Surface | Direction |
|---------|-----------|
| Jump-to palette (`⌘K`) | The capture panel's shape and tint; a search field above a list of rows styled like sidebar rows, with shortcut hints in `muted`. Built in milestone 5; see below |
| Full-text search results | In the note list column: rows show the note title and the matching line, with the match in weight 600. Built in milestone 5; see below |
| Find in note (`⌘F`) | Not in the first list. Built in milestone 5 as a small bar over the top right of the sheet; see below |
| Notes offered after `[[` | Not in the first list. Built in milestone 5 with the editor's own list; see below |
| Image address bar | Not in the first list. Built in milestone 6 as the find bar's twin; see below |
| Settings | Built in milestone 1 and specified in section 7.10 |
| Conflicts and failures | Callouts, specified in section 7.11. Until 19 December 2026 this was a strip across the sheet in the accent wash with plain text and text buttons |
| Empty states | One line of `muted` text centred in the sheet, with the relevant shortcut, over the contour lines of russ.md (see below). No other illustrations. The first was built in milestone 4, for a day with no note: "No note for Sunday 20 December 2026" and, 14 to its right, "↩ Start it", all in 13-point `muted`. "↩ Start it" is a button as well as a key, and turns to the secondary text colour under the pointer |
| Context menus and menus | Native macOS menus |

**The lines behind an empty sheet.** Asked for by the user on 27 December 2026: "the banners from the website with subtle movement etc etc keep it faint too". They are behind "No note selected" and its like, a day with no note, and "3 notes selected". A message that something went wrong has none.

- Forty lines a point wide, from the website's two curves, over the whole sheet with the header on top. The ink is 26% on a light sheet and 30% on a dark one at the edges and 42% of that in the middle, where the words are. The website's two glows come in from the left and the right at 17% and 22%.
- The colours are the website's three sets, and a place always has the same one: Inbox has the green, the Trash the violet, All notes the blue, and a folder or a tag one that goes by its name. They are fixed, as the map's are (section 5.7), and do not follow the accent. `Palette::backdrop` gives them.
- They sway as the website's do (section 9). With Increase Contrast on they are left out, because words are all that should be on the sheet then.

As built in milestone 5:

- **Jump-to palette.** 580 wide, 96 below the top of the window and centred in it, radius 18, with the hairline edge and the `0 26 76` shadow of the capture panel, over the scrim of section 5.2. Its fill is the sheet colour, solid, and not the capture panel's tint over blur: GPUI blurs what is behind a window, not what is behind an element in one. A search icon and a field at the top, a hairline, then the rows, scrolling past 336 points. Group labels ("Recent", "Notes", "Commands") are the Kit's own small labels, in `muted`. A row is 13-point text in `fg` with a note or command icon in the secondary colour before it; at its right, in 11-point `muted`, a note has its folder (`Work / Projects`) and a command its key (`⇧⌘N`). The selected row has the selection tint and its text in weight 600; no accent. "No notes or commands match" is one line of 13-point `muted`, centred.
- **Search results.** Each note is a block separated by the list's inset hairline: its title in the system sans at 14.5 points, weight 600, with its folder at the right in 11-point `muted`, cut short past 96 points; under it up to three matching lines at 12.5 points in the secondary colour, each on one line with the match in weight 600 and `fg`, and "2 more lines" in 11-point `muted` when there are more. The line the keyboard is on, or the pointer, has the selection tint with radius 7. "Type to search every note", "Reading the notes…" and "No notes match “x”" are one line of 12.5-point `muted` at the top of the column.
- **Lines from files.** Added on 25 December 2026 (the plan, section 3.34), from [a drawing](mockups/file-search.html) that the user agreed. Under a note's own lines, each PDF or picture that matched is named once: a 12-point document or picture icon and the file's name, 11-point and `muted`. Its lines are under the name, set in 17 points more than the note's own so that they start where the name does, and are otherwise the same, with "page 3" at the right of a PDF's in 11-point `muted`. They count towards the three lines, after the note's own. A long line starts nearer to the match than a note's does, since it has less room.
- **While files are being read,** and a search is on show, there is a line at the foot of the column over a hairline: "Reading files… 12 of 340", 11.5-point `muted`. If nothing has been found yet, the line at the top says "No notes match “x” so far".
- **A note opened at a file** has a ring round the file, 2 points of the accent at 55%, 4 points clear of it. In the read view it is on the file's own edge, at 80%, because GPUI Kit draws nothing outside the column. A file that is selected in the inline style has the outline of that instead. In the source style the file's markdown is marked as any search result is. It goes when the note is changed, another place is gone to or the search ends.
- **Find in note.** A bar 36 high, 10 below the top of the sheet and 16 from its right edge, radius 10, in the sheet colour with the sheet's shadow so that it reads as lying on the page: a search icon, a field 190 wide with 13-point text, the count ("2 of 5", or "No matches") in 11.5-point `muted`, then three buttons 24 square with radius 6, previous, next and close, which take the field tint under the pointer. It covers the top right corner of the note while it is open. For replacing it has a second line, 28 more, with a field under the first and the buttons Replace and All (decision 60).
- **Notes offered after `[[`.** GPUI Kit's own completion list, under the caret, in the theme's colours: the sheet colour, a hairline edge, the selected row in the selection tint. Each row is what would be written, with the note's folder, or its title where that differs from its file name, at the right in italic `muted`. After `[[Note#` each row is a heading, with its level at the right. Its sizes and its italic are the Kit's and were not restyled.
- GPUI Kit draws the selected row of its `Command` list and its completion list in its own "accent" colours. The theme gives it the selection tint and `fg` for those, so that neither shows the accent (section 5.5).
- In the read view a wiki link is a link like any other (section 6.2). One that names a heading shows as "Note › Heading" unless it has shown text.

As built in milestone 6:

- **Image address bar.** Opened by Add Image from Address…. It is the find bar again, in the same place and with the same height, radius, fill and shadow, so the two never show together: opening one puts the other away. From the left: an image icon, 14 points, in `muted`; a field 300 wide with 13-point text and the placeholder "Address of an image"; a hint in 11.5-point `muted`, "↩ to add", which reads "Fetching…" while the image is on its way; and the find bar's close button. It has no accent and no button to press: `↩` adds and `esc` closes.

### 7.10 Settings window

A window of its own, on the sheet colour throughout. It is solid, not glass: it is a place to read paths and compare themes, and nothing shows through it. It is not in the mockup; this section is its specification.

**Window.** 720 by 620 points, not resizable and not minimisable, centred on the screen when it opens. The native title bar is transparent, as in the main window. In its place is a strip 38 points tall with the traffic lights at the left, 13 points in, and the title "Settings" centred in 13-point weight 600 in the secondary text colour. A hairline closes the strip.

**Layout.** Below the strip, two columns divided by a hairline.

| Part | Specification |
|------|---------------|
| Pane list | 190 points wide, fixed. One row per pane: an icon and the pane's name. The selected row has the neutral selection tint and a 6-point radius, as in the sidebar. The icons stay neutral, selected or not: the accent on a selected row's icon belongs to the main window's sidebar (section 5.5) |
| Pane | The pane's name at the top with a hairline under it, then its groups, scrolling if they do not fit |
| Group | A heading in 12-point weight 600 secondary text, 7 points above a box. The box is the field tint on the sheet, 8-point radius, 14-point padding. Groups are 24 points apart |
| Caption | 12 points, line height 1.45, secondary text. Used for explanations and counts |
| Button | 26 points tall, 11 points of padding either side, 6-point radius, the field tint, 12.5-point weight 500 text. Hover is the selection tint and pressed the pressed tint. A button with nothing to do keeps its place and is drawn in `muted` |

Only panes that have something in them are listed. In milestone 1 those are Appearance and Notes folder. Milestone 7 added AI access, last, specified at the end of this section. Milestone 2 added Editor between them, with a document icon and one group, "Spelling", holding one setting row: "Check spelling while typing", captioned "Uses the macOS spelling checker and its languages. Code, links and front matter are not checked", with a switch. Milestone 8 added General, first in the list, and the Editor pane's "Text" group; both are specified below. The list is now General, Appearance, Editor, Shortcuts, Quick add, Links, Notes folder, Terminal, AI access. Links has two groups: "On the Links page", with segmented controls for where collections go and for cards or a list, and "Where links are kept", with the folder's name in the field the daily folder has.

**General pane.** Added in milestone 8, first in the list, with an icon of two sliders. It is not in the mockup. It holds what the app does when it starts and where the daily notes are. Like the rest of the window it is neutral.

- "When Russ.MD opens". Two setting rows.
  - "Open at login", captioned "Starts Russ.MD when you log in, so capture is ready from the start", with the neutral switch. The switch shows what macOS says, not a setting of the app's: it is read when the window opens and each time it comes forward. When macOS has the app registered but is waiting for the user to allow it, the switch is on, the caption reads "macOS is waiting for you to allow this in System Settings → General → Login Items" in the warning mark colour, and a button, Login Items…, stands 8 points before the switch and opens that page. When macOS refuses a change the switch stays as macOS has it and the caption reads "macOS did not make the change:" followed by its reason, in the same colour. In a copy that is not the installed app, a development build or a program run from a build folder, the switch is off and unavailable and the caption reads "Only the installed app can be opened at login". In a copy that macOS is running from a temporary place, as it does for an app opened from its disk image or from Downloads before it has been moved, the switch is off and unavailable and the caption reads "macOS is running this copy from a temporary place. Move Russ.MD to your Applications folder and open it from there to use this", in the warning mark colour, since it asks something of the user.
  - "Reopen the last note", captioned "When this is off, Russ.MD opens on today’s note, making it if there is none yet", with the neutral switch. It is off by default.
- "Daily notes". One setting row, "Folder name", with a text field 150 points wide on the field tint, as the assistant's folder has in the AI access pane. Its caption names today's note as the setting has it: "Daily notes are read from this folder and made in it: today’s is Daily/2026-12-19.md. A new name does not rename or move the notes that are already there". The name is taken when ↩ is pressed or the field is left. A name that cannot be used replaces the caption with the reason in the warning mark colour, and the setting does not change: a name with a path separator in it, an empty one, and the names of the Inbox, the `assets` folder and the assistant's folder.

- "Search", between Daily notes and History. Added on 25 December 2026. Two rows.
  - "Search the text in PDFs and images", captioned "Read on this Mac. Nothing is sent anywhere", with the neutral switch. It is on by default.
  - "Files read", with nothing at its right. Its caption is "340 of 340. Their text takes 1.4 MB on this Mac", "There are none in your notes", or with the switch off "None. The text that was kept has been deleted".

Source and Inline moved to the note switch on 21 December 2026. The Editor pane starts with Text.

**Text group.** These settings control Inline and Read (section 6.1).

- Font: captioned "The body of a note. Headings use the system font and code uses monospace". At the right, three segments, System, Serif and Monospaced, drawn as the Edit and Read switch of the note header is (section 7.3): the field tint behind, the chosen segment raised on `bg`. The chosen segment is not in the accent.
- Size: captioned "Of the body in the read view. Everything else in a note keeps its proportion". At the right, the slider of the Window group, 150 wide, from 13 to 22 in steps of 1, then the value as "16 pt" in 12.5-point secondary text, right-aligned in a 44-point space, then Reset, which is unavailable at 16.
- Use full width switches between the available space and a saved width. The Line width slider is visible when the switch is off.
- Line width: captioned "The widest the note’s column grows in a wide window". The same slider, from 480 to 960 in steps of 40, its value as "640 pt", and Reset, unavailable at 640.
- Each applies as it is changed, to every open note window, so the note is the preview. The size also has three items in the View menu, Make Text Bigger (⌘+), Make Text Smaller (⌘−) and Actual Size (⌘0), which change the same setting.

**Source group.** Below Text, offer SF Mono or Menlo, size, Window / Light / Dark, Line numbers and Cursor position. Window follows the app. Light and Dark use Pro for the editor alone. Changing Source leaves the reading column and surrounding chrome unchanged. See [the gutter](mockups/pro.html#source/light/detail).

**Writing group.** Below Source, for both editors. Added on 31 December 2026. Two rows with the neutral switch, both off to begin with.

- "Typewriter scrolling", captioned "Keep the line you are writing at the middle of the page".
- "Dim other paragraphs", captioned "Fade all but the paragraph you are writing".

**Spelling and replacements group.** Last in the pane, and named "Spelling" until 31 December 2026. Two rows with the neutral switch, both on to begin with: "Check spelling while typing", and "Use your text replacements", captioned "The ones in System Settings → Keyboard. Code, links and front matter are left alone".

**Shortcuts pane.** Added in milestone 4, fourth in the list, with a cog icon and a group, "Anywhere on this Mac". A second group, "Menu bar", came with the menu bar icon (section 7.8). It is not in the mockup.

- One setting row for each system-wide shortcut: "Quick capture", captioned "Opens the capture panel over any app", and "Show today's note", captioned "Brings up today's note, ready to type".
- At the right of each row, a recorder and a Reset button, 8 apart. The recorder is the button of the table above at a fixed width of 104, so the row does not shift as its contents change, showing the shortcut in key glyphs in 12.5-point weight 500 `fg`, or "Off" in `muted` when the shortcut is turned off.
- A click on the recorder starts recording. It then reads "Press keys…" in secondary text inside a 1-point ring in the focus ring's colour, `fg` at 30% (section 8), and the caption reads "Press the new shortcut. ⌫ turns it off, esc cancels".
- A key press that cannot be used leaves the recorder recording and replaces the caption, in the warning mark colour (section 5.2): "A shortcut needs ⌃ or ⌥, or a function key", or "⌃⌥J is the shortcut for “Quick capture”" when the other row has it.
- A shortcut macOS has refused has the caption "In use by another app, or by another copy of Russ.MD", in the same colour, until it is changed.
- Reset is unavailable, drawn in `muted`, when the shortcut is already its default.
- The warning colour is the only colour in the pane. The recorder does not use the accent.

**Setting row.** A setting with one control is a row: its name in 13-point text with a one-line caption under it at the left, and its control at the right, centred on the row. Rows in a group are 14 points apart. "Follow the system" and Glass are both rows, and a new setting in a group is another row.

**Theme picker.** The first group of Appearance.

- At the top, "Follow the system" with a one-line caption under it and a switch at the right. The switch is neutral: its on state is the secondary text colour, not the accent.
- Each theme is a preview with its name under it. The preview is 132 by 84 points with a 7-point radius and a hairline edge, and is drawn in the colours of the theme it stands for, not the theme in use: the theme's `panel` as the background, three short bars at the left for the sidebar, and at the right its sheet in `bg`, inset 9 points from the top, with one bar in `fg` for a title and three in the secondary text colour for lines of text. The previews do not show the accent.
- The chosen theme has a 2-point ring in `fg`, 2 points clear of the preview, and its name in weight 600. The others have no ring and their names in the secondary text colour. Names are 12 points.
- With the switch off there is one set of previews holding every theme, 10 points apart, wrapping to as many lines as it needs: three to a line in this window. With it on there are two sets, one above the other and 14 apart, captioned "When macOS is light" and "When macOS is dark", each holding the themes of that kind with its own chosen one and wrapping in the same way. Until milestone 8 the two were side by side, which suited one theme of each kind and does not suit fifteen: a column half the pane wide holds one preview to a line, and the dark column would be ten lines tall. The group is now taller than the window, so the pane scrolls to reach the groups under it.
- The themes are in the order the app has them: the bundled themes in the order of section 5.6, then any the user has added, by file name.
- There is no separate preview area. Choosing a theme repaints every open window at once, the Settings window included, and that is the preview.

**Your own themes.** Added in milestone 8, the second group of Appearance, headed "Your own themes". A theme that is not bundled is a JSON file of the nine colours of section 5.1 in the app's themes folder (the plan, section 4.1).

- One row: "Themes folder", captioned "A theme is a small file of nine colours. One put in this folder is listed above when this window next comes forward", with a button, Open Folder, at the right. The button makes the folder if it is not there, with a short text file in it that sets out the format, and opens it in the Finder.
- Under the row, 10 points down and 6 apart, one line for each file in the folder that could not be used: the file's name in weight 600 and then the reason, in 12-point text in the warning mark colour, as "night.json: “accent” is not a colour written like #1a2b3c". With no such file there is nothing under the row.
- A theme from the folder is drawn in the picker exactly as a bundled one is. Nothing marks it as the user's.

**Swatch row.** The third group of Appearance.

- First the theme's own accent, then a hairline 18 points tall with 10 clear on each side, then the seven accents in the order of section 5.4, each in the value that accent has under the theme in use (its light value on a light theme, its dark value on a dark one). Each is a circle 20 points across, 6 points apart, with its name as a tooltip.
- The chosen swatch has the same 2-point ring in `fg`. The chosen accent's name follows the row in 12-point secondary text; the first is named "Theme default".
- A caption under the row: "The first is the theme’s own. Any other is used in every theme". Until 22 December 2026 the row was dimmed under a theme that brought its own accent.
- In the list at the left of the window, General has the sidebar's two sliders and Shortcuts a keyboard, both our own drawings. Shortcuts had the Kit's gear.
- The swatches show the accents as samples of the setting. That is not a use of the accent, and the list in section 5.5 is unchanged: the rings, the switch, the selected pane and the buttons are all neutral.
- Sidebar icons, the group after Accent. A row for each of the six at the top of the sidebar, 8 points apart: its icon as the sidebar draws it, its name, and at the right the accent row's swatches. The first is the row's usual colour, apart from the rest by the same hairline.

**Window group.** The fourth group of Appearance, headed "Window". It holds the settings for what the window is made of, one row each. It has one row today and is where the next ones go.

- Glass: a slider 150 points wide, then its value as a percentage in 12.5-point secondary text, right-aligned in a 36-point space so the row does not shift as the number changes, then a Reset button. The caption reads "100% is a solid window".
- The slider runs from 50% to 100% in steps of 5. Its filled part is the secondary text colour and its thumb is `bg` with a hairline edge; like the switch, it does not use the accent.
- Dragging the thumb changes the main window's glass as it moves, so the window is the preview. The value is saved as it changes.
- Reset puts the glass back to 70%. At 70% it has nothing to do, and is drawn as unavailable.
- With Reduce Transparency on (section 10) the window is solid, the slider, its value and Reset are drawn at half strength and do nothing, and the caption reads "Reduce Transparency is on". The saved value is kept, still shown, and comes back into use when Reduce Transparency is turned off.

**Exports group.** The fifth group of Appearance, headed "Exports", added in milestone 6. One setting row: "Export in the current theme", captioned "When this is off, a web page or a PDF is exported in Pro Light, whatever theme the app is in", with the neutral switch at the right. With it the pane is taller than the window and scrolls.

**Paths and their actions.**

- A path is shown whole, from the root, in 12.5-point text at line height 1.45, and wraps where it has to. It is never shortened with an ellipsis or a tilde, because it is there to be read and copied. It can be selected with the pointer; the selection uses the text selection colour.
- The notes folder is the main thing in its pane, so it is laid out top to bottom: the path, a caption with the counts ("15 notes in 8 folders"), then a row of buttons, Show in Finder and Change…, then a caption saying that changing the folder never moves or copies notes.
- Change… opens the choice of folder in place, under that caption: the same rows as first run, a name in 13-point weight 600 over the path in 11.5-point `muted`, ending with "Choose…". While it is open the button reads Cancel. Choosing a row closes it.
- The app's own folders are secondary, so each is one row: a label 56 points wide in secondary text ("Settings", "Cache"), the path filling the middle and wrapping, and Show in Finder at the right, aligned to the top of the row. A folder that does not exist yet has "Not created yet" as a caption under its path and its button drawn as unavailable.
- The group ends with a caption: nothing of the app's is stored in the notes folder.
- If a folder cannot be used or the settings cannot be saved, the reason is shown as plain 12-point text at the foot of the notes folder group. There is no alert.

**Terminal pane.** Added on 24 December 2026, between Notes folder and AI access, with the square terminal icon. It is not in the mockup. Three groups, the second since 25 December 2026.

- "The russmd command". One setting row, "Use your notes from a terminal". Its caption says where things stand, and the button at the right does what can be done: Install… when there is no command, captioned "Puts the command in /usr/local/bin, where every terminal looks. macOS asks for your password"; Remove… when the app installed it; and no button when Homebrew did. In a copy that cannot install it the button is unavailable and the caption says why, as for Open at login. A name already taken, and the reason a change was not made, are in the warning mark colour. Under the row, four examples in a code box.
- "Columns". Two setting rows with the neutral switch, both on by default: "Show the sidebar", captioned "Press b in the terminal to show or hide it for now", and "Show the list", captioned "Press v to show or hide it for now, and z for the note alone".
- "Theme". A setting row, "Use the app’s theme", with the neutral switch, off by default. While it is off, the previews of the theme picker follow, every theme in one set. A caption says that the commands print in the terminal's own colours.

**AI access pane.** Added in milestone 7, last in the list, with a robot icon. It is not in the mockup. It has six groups and is taller than the window, so it scrolls. Like the rest of the window it is neutral: there is no accent in it, and its only colour is the warning mark colour, on what needs attention.

- Assistants. One setting row, "Let AI assistants use your notes", captioned "Off until you turn it on. While it is off an assistant is offered nothing", with the neutral switch. 12 points below it, a caption: "Anything an assistant reads from your notes is sent to that assistant's provider. Russ.MD itself sends it nowhere else."
- What an assistant can do. Three rows 12 points apart, one for each level: "Read only", "Read and add" and "Full editing", each with a caption under it saying what the level adds. At the left of each row, 10 points from the text and level with its first line, is a ring 14 points across with a 1-point edge in `muted`. The chosen level's ring is in the secondary text colour with a 6-point dot of the same colour in it, and its name is in weight 600, as a chosen theme's is. The whole row is the click target. The group ends with a caption: "No level lets an assistant delete a note. Whatever the level, a notes folder kept in a sync service with version history, or in git, lets a change be undone."
- Private folders. A caption first: "An assistant never lists, searches or reads a private folder, whatever it is allowed to do elsewhere." Then a row for every folder, 10 points apart: its name in 13-point text at the left, indented 16 points for each level it is inside another, and the neutral switch at the right. A folder inside a private one has "Inside a private folder" after its name as a caption, and its switch is on and unavailable. A private folder that is no longer in the notes folder is shown by its whole path with "Not in the notes folder now". With no notes folder, or no folders, a caption says so in place of the rows.
- The assistant's folder. Two setting rows. "Folder name", captioned "Where an assistant puts a note when it is not told where. A new name does not rename a folder that is already there", with a text field 150 points wide at the right, on the field tint. A name that cannot be used replaces the caption with the reason in the warning mark colour, as the Shortcuts pane does, and the setting does not change. "Instructions", captioned with the note's path and that it is handed to every assistant when it connects, with an Open button; when the note is not there the caption says so and the button reads Create.
- Connect. A row each for Claude Desktop and Claude Code: the name in 13-point text over a caption with its state, and its buttons at the right, 8 apart. Rows are 14 points apart. The states are "Not connected", with Connect; "Connected", with Disconnect; "Set up to start another copy of the server:" followed by that path, in the warning mark colour, with Repair and Disconnect; "Not found on this Mac", with Connect drawn as unavailable; and, for a configuration file that cannot be read, the reason in the warning mark colour and no button. "Looking…" stands in until the first reading is back. When the `claude` command is not on this Mac but Claude Code's configuration is, the row says so and shows the command to run by hand in a code box. When the server program is not beside the app the group holds one caption saying so and nothing else. A hairline, then "Another assistant", captioned "Cursor, VS Code and most others take this in their own configuration", with a Copy button, and under it the snippet in a code box. After a press of Copy the caption reads "Copied".
- A change waiting to be made is shown under its client's row, 8 points between its parts: a caption saying what will happen and to which file, a code box holding the entry or the command (none for an entry being taken out of a file), and two buttons 8 apart, one that repeats the verb, Connect or Disconnect, and Cancel. Nothing has been written while it is shown. Only one change waits at a time, and while it waits the buttons of both rows are drawn as unavailable.
- After a change a caption under the row gives the result, in the secondary text colour: what was done, what the user must do for it to take effect, and for Claude Desktop where the copy of the file is. A change that failed says why in the warning mark colour. The caption goes when that client's configuration is next seen to change.
- Code box. New with this pane: monospaced text at 11.5 points, line height 1.5, on the code background of the read view (section 7.6), 10 points of padding and a 6-point radius. It shows the whole of what it holds, wrapping long paths, and has no scrolling of its own; the pane scrolls.
- Changes made by assistants, the second group. The month's name at 15 points semibold with how many changes it had under it, and the calendars' arrows and Today at the right. The month is a grid on `bg` with a hairline edge at radius 8, its days 46 high, with the weekday names and the day numbers of section 7.12.1. A day with changes has their number at its bottom right, 11 points semibold on a field tint at radius 5, and is a button with the hover tint; the day that is chosen has the selection tint. Under the month are the long date and the day's changes, 8 points apart, in 12.5-point text at line height 1.45: the time in a column 44 points wide in the secondary text colour, then the assistant's name, a middle dot and what it did, in the secondary text colour, then the note by its path without `.md` in `fg` at weight 500. A moved note is followed by "from" and where it was. The note's name takes the selection tint under the pointer and the pressed tint when pressed, at a 4-point radius, and opens the note in the main window. It is not drawn in the accent: a link in the accent belongs to the note itself (section 5.5). The first 12 are listed, and a button shows the rest. With nothing to show the group holds the caption "No assistant has changed anything yet".

**The Todos pane** (decision 61, 25 December 2026) is after Quick add, with the checklist icon.

- **Reminders** has the switch; under it, while it is on, a pop-up button with the time of the day's reminder, whose native menu has each half hour from 06:00 to 12:30 and three in the evening; and Try It, which gives a reminder at once.
- **What to write** has four examples, in the form of the Templates pane's words. A click copies one.

**The Templates pane** (decision 59, 25 December 2026) is after Links. The words left it on 27 December 2026 for the bar in section 7.28. Since 28 December 2026 it has the ready-made templates among the user's own and is where all of them are managed (decision 94).

- **A template** is a page 146 by 118, radius 7, in the sheet colour with the soft shadow of a card, and its name under it in 12.5-point weight 500. Three make a row. The page has the start of the template as text too small to read closely: the title in the system font at 11 points, headings at 7.5 in weight 600, text at 7 in the secondary colour, boxes and bullets, and a short bar in the hairline colour where something is to be written. Pointing at one puts the hover tint behind it.
- **Beside the name** is a button 20 square, radius 5, with the `More` icon at 14 in the secondary colour and the hover tint, for the template's menu. It is always there, so that the menu is not only behind a right click.
- **Under the name,** in the size and colour of the line under a setting, is "Ready-made", or what the template is used for, as in section 7.28. A use says more, so it is the one shown when both are so.
- **Renaming** puts a text field, as wide as the page, in the place of the name and the button.
- **New Template** is the last, a dashed outline of the same size with a plus.
- **Ready-made templates** is a row under the pages, with "Not listed: Meeting and Project" and a Put Back button. It is there only while one of the app's own is missing.
- **Daily notes** is one row with a pop-up button that opens a native menu.

### 7.11 Callouts

A callout is how the app tells the user something about the note in front of them: that a save failed, or that the note changed underneath them. It is not in the mockup; this section is its specification. It is for the note and nothing else: what is about the app, an update or an export, is said in a notification or the system's alert (section 7.15). Until 20 December 2026 callouts said those too; the user asked for them to go, since a callout is "pinned in the editor window which is not really the place for them".

**Where.** At the top of the sheet, below the header and above the note, 12 below the header's hairline and 16 in from each side of the sheet. The note moves down to make room. More than one stack with 8 between them, newest last, and never more than three: a fourth takes the place of the oldest. Saying the same thing again replaces the first telling, so a save that keeps failing shows once.

**The card.** Radius 10, a 1-point edge in the status edge and a fill in the status wash, padded 10 top and bottom, 12 at the left and 8 at the right, with 10 between its three parts.

| Part | Specification |
|------|---------------|
| Icon | 16 points, in the status mark, level with the title |
| Title | 13 points, weight 600, `fg`, line height 18. Says what happened in a few words, and can be read alone |
| Text | Optional. 12.5 points, line height 1.45, secondary text, 2 below the title |
| Button | Optional, and at most one. It opens a note. 9 below the text. The Settings window's button: 26 tall, 11 either side, radius 6, the field tint, 12.5-point weight 500 text in `fg`; hover is the selection tint and pressed the pressed tint |
| Close | A 22-point square at the top right with a 12-point cross in secondary text, radius 6. Hover is the field tint. Every callout has one |

**Statuses.** The status chooses the icon and the three colours (section 5.2) and nothing else.

| Status | Icon | For |
|--------|------|-----|
| Info | An "i" in a circle | Something worth knowing, with nothing to do about it |
| Success | A tick in a circle | Something asked for was done, where it would not otherwise be seen |
| Warning | A triangle | Something happened that the user may want to act on. A conflict is one |
| Error | A cross in a circle | Something asked for could not be done. A failed save is one |

The icons are drawn like the rest (section 7.1): line icons, 1.4 stroke, round caps and joins, no fills.

**Going away.** The close button puts a callout away. A callout whose button opens a note goes when that note is opened, by the button or otherwise. A callout that says a save failed goes when a later save of the note works. Nothing fades out on a timer.

**What is said today.** Three warnings, one error and two pieces of information. The titles are sentences without a full stop; the text is ordinary sentences.

- A conflict in the open note: "This note was changed outside Russ.MD while you were editing it", then that the note now shows that version and the name of the copy that holds the user's, with two buttons, "Compare" and "Show My Version". It is the one callout with two (decision 46 of the plan). They are 8 apart.
- A conflict found as a note was being left: the same, naming the note in the title.
- A failure: "Could not save" (or rename, move, create) and the file's name in quotes, then the system's reason and the full path.

Milestone 4 added a third warning, for a system-wide shortcut macOS would not give the app: "The shortcut ⌃⌥Space is in use by another app" (or "could not be set" when macOS gives another reason), with the text "Choose another in Settings, under Shortcuts." It has no button. It is shown once for each shortcut, and again only if the trouble changes.

Information has been used since milestone 3, in the read view: a link to a note that is not there says that the note is not in the notes folder, and a link that is neither a web address nor a note says so. Neither has a button. Success had no occasion until milestone 6.

Milestone 6 added what is said about images. What it said about exports moved to section 7.15 on 20 December 2026, and Success has no use in a callout now.

- An image that could not be fetched is an error: "Could not fetch the image", then the reason, that nothing was added to the note, and the address. It goes when a later fetch works.
- A file that is not an image is information: "“notes.txt” is not an image", "Only images can be added to a note this way." So is an image offered in the read view: "Images are added in the edit view", "Press ⌘E to edit the note, then add the image where the caret is."

**For assistive tools.** A callout has the alert role and a label made of its status as a word and its title, so that the status is not carried by colour alone. Its buttons are buttons with their own labels.

### 7.12 Calendar

The daily notes have one calendar, a page on the sheet (section 7.12.1). Until 26 December 2026 there was a small one too, a month in a popover under the Today row, and before that at the foot of the sidebar. That day the user asked: "Remove the small calendar in the side bar all together and swap the down arrow for a > which opens the main calendar".

- **The chevron** is at the end of the Today row, where a count would be: the folder chevron at 10 points in `muted`, pointing right, in a 20-point square of radius 5 with the usual hover. It is a button of its own, "Show daily calendar"; the rest of the row goes to today.
- **The calendar icon** is a button in one place, between the arrows over an open day, and opens the same page. There was another over the list of the days. The user asked why one icon did two things, and then for the one over the list to go.

#### 7.12.1 The daily calendar

Added on 26 December 2026 (decision 78 of the plan). It is not in the mockup, and follows the Todo page's calendar (section 7.15.1): the same title, the same controls in the header, the same weekday names, box, hairlines, weekend tint and day numbers.

- The header has the arrows with Today between them, then "Written in on 19 days", for the month or week on show, with Month and Week between the two, and nothing at the right. The title has nothing beside it. The arrows are where those of an open day are, so the way back and forward stays in one place between a day and the calendar. The user asked for that on 26 December 2026: "we have navigation moving all over the place". Today is 13 points, medium, in `fg`, on the usual hover, 28 high.
- The weeks of a month share the height of the sheet, 76 to 190 points each. There is no list under them, as the note list is beside them.
- An entry is 12-point text on `field` with 5-point corners, in up to three lines when the day has room. Its time is before it in 11-point `muted` when the page is 1,000 points wide or more, and in the tooltip always. A todo has the Todo mark before it, and a done one is `muted` and struck through. Entries of days outside the month are in `secondary`.
- "4 more" is 11-point `muted` and opens a menu of all that the day has.
- It opens on Week, as the Todo page's calendar does, until Month is chosen. The user asked for that on 26 December 2026.
- `esc` on a day goes back to it, after closing the find bar or note info if either is open. From a day that was opened on the page, it is as it was left, at the same place in the page.
- In Week each day is a row with its number and name at the left, and its entries at the right in full, with their times in a column. Today has the accent wash, as in Month.

### 7.13 Tags

Added on 20 December 2026 (decision 31 of the plan, section 3.13). The mockup shows a chip in each view, the Tags list in the sidebar, and, with "Tag #design" in its bar, the note list for a selected tag.

- **The chip.** In the read view and the inline style a tag is drawn as a chip: its name in `secondary` on the field tint (`fg` at 7%), its `#` in `muted`, radius 6, 6 either side of the text. The text is 0.875 of the text around it, 14 in 16, and sits on the line's baseline; the chip is 1.6 times its text high. It takes the weight and strike of the text around it, so a tag in bold is bold and a tag in a done task is struck through. Under the pointer the tint goes to the pressed tint (`fg` at 14%) and the pointer is a hand. A click lists the tag's notes, in both views. In the inline style the pointer resting on a chip brings up the link popover (section 6.3), with the tag where an address would be; its Edit shows the tag's markdown. The chip has no accent: a tag is not a link to another place in the notes, and section 5.5 is not added to.
- **The source view** draws a tag as it is written, in `secondary`, as section 6.3 says. It is not underlined for spelling.
- **The sidebar** lists the tags under the folders (section 7.1). A click on a row selects it as a folder row is selected and lists the notes with the tag or one nested under it. A click on a chip selects the same row, opening the tags above it.
- **The note list** for a tag is drawn as it is for a folder: the same rows, newest edit first, with the pinned notes first. With none, the sheet says "No notes have this tag".
- **The palette** has a Tags group, each row the `#` icon, the tag and how many notes have it on the right in `muted`.
- **Tags in front matter.** In the read view and the inline style a note's front matter is drawn as one row of its tags, above the title, in place of the front matter: the same chips, each tag once, in the order written, separated by a space as tags in a line of text are. The row is a paragraph, so the space below it is that of any block. Its other fields are under the row (section 7.29). In the inline style the front matter shows its markdown while the caret is in it (section 6.3). The source view shows it as written. Added on 20 December 2026, before the first release, at the user's asking: when tags were chosen, the option was "#tags and front matter tags drawn as chips".

### 7.14 Todos

Added on 20 December 2026 (decision 33 of the plan, section 3.14). Neither the row nor the page is in the mockup; this is their specification.

- **The row.** In the sidebar under Inbox, built as the fixed rows are: a checklist icon (two small boxes, the upper one ticked, each with a line beside it, the same line icon), "Todo", and the count of open todos at the right in `muted`. Selected while its page is shown, with the icon in the accent as for any selected row.
- **The page** is on the sheet, under the header, padded 30 above and 48 either side, in the note's column width.
  - The title "Todo" in the system font, 32, bold, `fg`. Show completed was at the right of its line until 22 December 2026; it is a GPUI Kit checkbox with 12-point `secondary` text, in the header (section 7.3).
  - The summary is in the header, as a note's path is: "33 to do, in 7 notes", "1 to do" or "Nothing to do".
  - 18 below the title, the field: 34 high, radius 8, on the field tint, 14-point `fg` text, the placeholder "Add a todo for today".
  - The title and entry field stay fixed, as the header does. The task groups scroll in the space below, with 12 points clear beneath the field.
  - Each note is a group, 26 above it. Its head: the note's title in the system font, 17, semibold, `fg`, underlined on hover, and beside it, 8 away, "Today" or the folder's path in 12-point `muted`; a hairline 6 under it and 6 above the first item.
  - Each item: a GPUI Kit checkbox, as in section 7.5, then the text 10 away in 15-point `fg`, 3 above and below. A done item's text is `muted` and struck through; its checkbox is ticked in the accent, which section 5.5 already allows for a ticked checkbox.
  - With nothing to list, 40 below the field, 13-point `muted`, centred: "No todos yet. Add one above, or write - [ ] in any note", or "Everything is done".
- **Due dates** (decision 58, 25 December 2026). Overdue, Due today and Upcoming are groups above the notes, with the head of a note's group but no link. Each row has the note's title under the text in `muted`, and the day at the right in 12 points: "Yesterday", "Today", "Monday" or "15 January". It is in the warning colour when it has passed and `muted` otherwise, and is a button that opens the menu of days. A row with no day has a calendar icon there while it is pointed at.
- **Times and repeats** (decision 61). The time follows the day: "Today 15:30". One that comes round has the repeat icon, two arrows going round, at 11 points in `secondary` before its day, with "Every 2 weeks" as its tooltip. The menu of days has Repeat, a submenu with Never, Every Day, Every Weekday, Every Week, Every Month and Every Year; one written as anything else is added to it, ticked.
- The accent is used nowhere that section 5.5 does not already list.

### 7.14.1 The box in another app's Share menu

Built on 31 December 2026 (milestone 33d), and drawn again the same day when the user had seen it in Safari and asked: "Can we better style the extension?" With the question came a picture of the app's own Add box (section 7.25), and this is now laid out as that is. It is 460 by 298 points whatever was shared, so that nothing moves as the parts of it arrive.

It opens as a sheet of the app that shares, so its colours are AppKit's own and none of our themes. They follow that app's light or dark. A sandboxed program cannot read which theme Russ.MD is in.

- **At the top** the app's icon and "Add to Russ.MD", at 13 points semibold, so that it is plain whose box it is.
- **A web page is a card,** 76 high with the 12-point radius of the Add box, on `textBackgroundColor` with an edge in `separatorColor`. It has a tile of 56 with the letter that a link without a picture has, the page's title at 15 points semibold, which Safari gives (section 3.17 of the plan), or the name of its server when the app gave none, and its address in two lines at 12.
- **Under it is Your note,** with the label, the hint "Why you kept it" and the soft fill of a field in the app, in `tertiarySystemFillColor` with an 8-point radius. Its scroll bar is over the words and only there while it is used.
- **Words that were shared** are in the field, which then has the place of the card as well. There is no card and no label, unless a page's address is in the words on a line of its own (section 3.17 of the plan). That page is a card like any other, and the field has the rest.
- **What went wrong** is one line at 11 points in the system's red, under the field. It is empty unless there is nothing to add or no app to give it to.
- **The buttons** are under a hairline, at the right, 8 points apart: Cancel, Add a Link… when there is a web page, and Add to Today’s Note, which has the system's accent while the sheet has the keyboard, as the main button of a macOS sheet does.

### 7.15 Notifications, alerts and the update row

Asked for by the user on 20 December 2026 (decision 34 of the plan): what is not about the open note is said where macOS says such things, and not above the note. None of it is in the mockup; this is its specification. The plan's section 3.15 says when each is used for an update.

- **A notification** is macOS's own, in Notification Centre, for what happened while the user was doing something else: a release the app found by itself, an update that is installed, an export that is written, words that the Share or the Services menu of another app added to today's note. Its title is a sentence without a full stop, as a callout's is; its text is ordinary sentences; it has at most one button, except a reminder. A click on the notification itself brings the main window forward. The buttons are Install Update, Copy Command, Restart, Show in Finder, Mark as Done, Remind Me in 10 Minutes and Remind Me in an Hour. A click on a reminder shows the Todo page, and one on what was added shows today's note. A newer notification about an update takes the place of the one before. macOS draws it, so nothing here is themed.
- **An alert** is the system's sheet on the window in front, or on the main window when none of the app's is, for the answer to something the user has just asked for: Check for Updates, an export that could not be made, a note put back under a new name. Its first button is the default; a button named Later or Cancel is pressed by `⎋`. With no window open it is said in a notification instead, without its buttons. Where a notification cannot be shown, in a development build, what it would say is said in an alert.
- **What is said.**
  - A release: "Russ.MD 0.0.5 is available". As a notification, "You have 0.0.4." with Install Update, or "You have 0.0.4. Update it with Homebrew." with Copy Command. As an alert, the same with what Install Update does, or the command for Homebrew, and the buttons Install Update or Copy Command, Release Notes and Later.
  - Installed: "Russ.MD 0.0.5 is installed", "Restart to start using it. What you have open is saved first.", with Restart.
  - Up to date: "Russ.MD is up to date", "0.0.4 is the latest version."
  - A failed install: "Russ.MD 0.0.5 could not be installed", the reason, and OK, Try Again and Open Release Page. A failed look: "Russ.MD could not look for updates" and the reason.
  - An export: "Exported “Kitchen sink” as a PDF" (or "as a web page"), "It is at ~/Downloads/Kitchen sink.pdf.", with Show in Finder. When the export could not carry everything, the text goes on to say what was left out, each kind once with its count. One that could not be made is an alert: "Could not export “Kitchen sink” as a PDF", the reason and "Nothing was saved." Saving an image or a diagram is said the same way, "Saved the image".
  - A reminder (decision 61). The day's: "2 todos due today, 1 overdue", with the text of up to three, each on a line, and Remind Me in an Hour. It takes the place of the day before's. One todo's, at its time: its text, "Due at 15:30 · Office move", with Mark as Done and the two that put it off. Ahead of its time it says how long is left: "Due at 15:30, in 10 minutes · Office move". It goes from Notification Centre once the todo is ticked.
  - The Trash: something sent to the Finder's Trash because the notes folder is on another disk is said in an alert. A note put back under another name because its own was taken is an alert, "“Ideas” was put back as “Ideas 2”", with OK and Open. Put back under its own name, nothing is said, as in the Finder.
- **The update row** is the first row of the sidebar's foot (section 7.1), above Trash, from the moment a release is found until the update is done. It is built as the other rows are: the icon, the words, and at the right, where a count would be, the version or the progress in 11-point `muted`. The words give way, ending in an ellipsis, before what is at the right does. It is never drawn selected and its icon stays neutral; it uses no accent and no status colour.

| Step | Icon | Words | At the right | A click |
|------|------|-------|--------------|---------|
| Found | An arrow down into a circle | Update available | The version | The alert about the release |
| Downloading | The same | Downloading | The percentage, or megabytes when the size is not known | Nothing, and no hover |
| Installing | The same | Installing | Nothing | Nothing, and no hover |
| Installed | The same | Restart to update | Nothing | Restarts into it |
| Failed | The warning triangle | Update failed | Nothing | The alert saying why |

For assistive tools the row is a button labelled with its words and what is at the right, "Update available, 0.0.5", and while nothing can be done it has the status role instead.

#### 7.15.1 The Todo page's calendar

Added on 25 December 2026 (decision 64 of the plan). It is not in the mockup.

- The switch in the header is the one the Links page has for cards and a list: three 30 by 24 icons in a `field` well, three lines, a calendar and a board (section 7.15.2), the chosen one raised.
- The month's name takes the place of the page's title, in the system font at 28 points bold. Today and the two arrows, and Month and Week, are in the header, as in section 7.12.1, and only while the page is a calendar. The field is under it, and the days fill the sheet's width and what is left of its height, in a hairline box with 8-point corners and hairlines between days. Each week in Month is 76 to 108 points high. Weekends and days outside the month have a slight tint. Scheduled days repeat below the grid in date order.
- A day has its number at the top left in 13-point `secondary`, and `muted` outside the month. Today's is on a round of the accent.
- A todo is one line of 12-point text on `field`, cut short with an ellipsis, with its time before it in `muted`; the time is left out when the sheet is too narrow for both, and is in the tooltip. Overdue is in the warning colour, a done one `muted` and struck through, and a day a todo will come round on is `muted` with the repeat mark and no ground.
- A day under the pointer has the hover tint. While a todo is dragged over one it has the selection tint and the drop ring (section 8).
- A todo that is dragged is the board's card (section 7.15.2), 240 wide, with all of its words, its note and its day, since a day of a month has only the beginning of it. The user asked for this on 31 December 2026. In Week it is held where it was picked up. In Month it hangs 8 under the pointer, so that the day it is over keeps its number. Where it was is at 40%.
- Month and Week are a switch in the header, of the size and look of the note switch. They are after the arrows, in the same place as over the daily calendar, so "Show completed" and the choice of list or calendar stay where they are as the page goes from one to the other. Where the sheet is narrower than 620, "Show completed" is "Completed", and under 500 it is the tick box alone. Its tooltip has the words in both. The calendar leaves out the number of todos under 860, which the sidebar has. It opens on Week until Month is chosen. Week has a row for each day, showing the time and source note, and grows to fit the tasks. Today has the same tint as in Month. Its title has the week's ends, "21 to 27 December 2026".
- **Unscheduled** sits below the agenda in both views. Expand a long list to see every task and source note. Drag a task onto a date to schedule it, or back to Unscheduled to remove its day.

#### 7.15.2 The Todo page's board

Added on 31 December 2026 (decisions 96 and 99 of the plan). It is not in the mockup.

- It is the third in the header's switch, with an icon of three columns of different heights. Its title is "Todo", as the list's is, at the size and place the calendar's has, with the field 12 under it and the columns 16 under that, down to 20 from the foot of the sheet.
- A column is 208 to 420 wide, as many as there are share the sheet's width, 12 apart. Where they do not fit they scroll sideways out to the sheet's edges. It is on `field` with 10-point corners. Its name is 14-point semibold `fg`, with the count beside it in 12-point `muted`, and stays at the top while its cards scroll.
- A card is on `bg` with 8-point corners and a hairline edge, 8 from the next. It has its box and its words, 13.5 points and as many lines as they take, then its note's name in 12-point `muted` with the day at the right as the list has it. The calendar icon for a day comes up under the pointer where there is none.
- A column that a card is dragged over has the selection tint and the drop ring, as a day has. What follows the pointer is the card itself, whole and as wide as it was, held where it was pressed on, with the shadow of an overlay and never past the side of the window. The place that it left is at 40% until it is let go. The user asked for this on 31 December 2026, in place of the chip that a note has.
- An empty column says "No todos" in 12-point `muted`, and Done says "Completed todos are not shown" while there are some. After a hundred cards is "Show 700 more".
- A card that is ticked goes as a row of the list does (section 8).
- **Which todos are shown** is the first of the header's words on all three views: "All todos", the folder or the tag, in 13-point medium `fg` with the small chevron, built as the name over the note list is. Where the sheet is narrower than 620 the count beside it goes, and on the calendar where it is narrower than 860. The calendar's header has no room for it under 720, and it is a line of the page there, between the title and the field.
- In the list, the name of a todo's column is before its day, in 12-point `muted`. To do and Done say nothing, since the box does.

### 7.16 Tooltips

Added on 22 December 2026. A control that shows no words, and the note switch, says what it does in a tooltip when the pointer rests on it: the Settings, search and new-note buttons, the name of the list, the arrows and the date in the header, the calendars' arrows, the buttons of the find and image bars, the close button of search and the formatting bar. Where a key does the same, the key follows in `muted`. The tooltip is GPUI Kit's own, in the theme's colours: the sheet colour with a hairline edge and a small shadow. It repeats the control's accessible name and never holds something that is nowhere else.

### 7.17 Callouts in a note

Added on 22 December 2026. A quotation that starts with one of GitHub's five markers is a card in the form of the app's own callouts (section 7.11): radius 10, a 1-point edge, a wash behind it, and a 16-point line icon and the kind's name in 13-point semibold above the text. The text is the note's own, in its usual colours.

| Marker | Accent | Icon |
|--------|--------|------|
| `[!NOTE]` | Ink blue | An i in a circle |
| `[!TIP]` | Forest | A light bulb |
| `[!IMPORTANT]` | Plum | A speech bubble with an exclamation mark |
| `[!WARNING]` | Ochre | A triangle |
| `[!CAUTION]` | Red | An octagon |

The colours are fixed, like those of section 7.11, and do not follow the accent chosen. The wash is the colour at 9% and the edge at 28%, and both double with Increase Contrast. In the source style the marker is `muted`.

### 7.18 Import from Bear

Added on 22 December 2026. A window of 480 by 460 that cannot be resized, on the sheet colour, with the title bar of the Settings window. The page has a 17-point semibold heading, which is the count of notes, and a 12-point line under it in the secondary colour. The two switches are Settings rows in a field-tint box. What will be left out is a plain list under a small semibold heading. The buttons are at the bottom right, the one that goes on last. While the import runs there is a neutral bar, 6 high, and no button. The accent is not used.

**Import Links** is the same window (added on 25 December 2026): the count of links, the collections and tags they come with, one switch, and what is left out.

### 7.19 Files in a note

Added on 22 December 2026. A file that is not an image is a card 440 wide, or the width of the text when that is less, with a 1-point hairline edge and a radius of 10. It has one row, 62 high: an icon for the kind of file, 26 points, in the secondary colour; the name in 14-point semibold, cut short if it is too long for the row; the kind and size under it in 12.5-point muted text; and a neutral button, **Open** for a PDF or a video and **Show in Finder** for anything else. A PDF has its first page above the row, whole, in an area 300 high on the code tint, with a soft shadow round the paper. The card is as high before the file has been read as after, so nothing under it moves.

A video has a still above the row, whole, in an area 247 high on the code tint, which one 16 wide to 9 high fills. Over its middle is a disc 48 across in `bg` with the control shadow, and on it a solid triangle in `fg`. The disc is there with no still too. The length comes between the kind and the size. An exported page has the still without the disc, because nothing there plays. Added on 23 December 2026.

A video on YouTube or Vimeo has the same card (the plan, section 3.28). Its picture fills the area above the row, cut to 16 by 9, with the title in the row and the site and the maker's name under it, and the button is **Open**. With no picture to show there is only the row. An exported page keeps the disc, because the card there is a link. Added on 23 December 2026.

Any other web page has a wide card (the plan, section 3.29): 560 across, or the width of the text when that is less, and 128 high, with the same edge and radius. The page's picture is on the left, in 43 per cent of the width, on the code tint, with a hairline to its right. One between 1.4 and 2.6 times as wide as it is high fills the space, and any other is shown whole. On the right, 14 in from the sides and 10 from the top and bottom, are the title in 14-point semibold, two lines at most; what the page says it is about, in 12.5-point secondary text, two lines at most; and along the bottom the server's name in muted text, with **Open** at the end. With no picture the words have the whole width and the card is only as high as they are. An exported card is the same without the button, and shows every picture whole. The accent is not used. Added on 23 December 2026.

A file in the middle of a sentence is a chip like a tag's, with a small icon and the name. A file that is not there is drawn as a missing image is. The accent is not used.

An image that plays (the plan, section 3.27) has nothing on it to say so and no controls. It is the size of its still picture, which it takes the place of, so nothing moves when it starts.

### 7.20 A folder's icon and description

Added on 22 December 2026. The panel is a sheet 424 wide, padded 16, radius 18, 96 from the top of the window over the scrim, on the sheet colour with the capture panel's shadow. It fades in over 140 ms. From the top:

- The folder's icon as chosen so far, 20 points in its colour, and its name in 17-point semibold system font. At the right, eight 14-point discs for the colour: the secondary colour, which is none, then the seven accents. The one chosen has a ring in `fg`, as in Settings, and the row has a ring in `fg` at 30% while the keyboard is choosing.
- A search field, 28 high, radius 8, on the field tint.
- The icons, ten across and six rows in sight, each 18 points in a 36-point square with a radius of 8. They are in the secondary colour. The one chosen has the selection tint and the folder's colour, or the text colour without one, and a ring in `fg` at 30% while the keyboard is choosing. The plain folder is first, then forty that suit folders, then the rest by name. Hovering gives the hover tint and the name. When nothing fits, "No icons match" is in `muted`.
- "Description", 12-point semibold in the secondary colour, over a field 30 high.
- "New notes begin from", in the same type as "Description", with a pop-up button at the right that has the template's name or "An empty note" (added on 25 December 2026). The row is not there when there are no templates.
- Cancel and Save, at the right, as the Settings window's buttons are.

`⇥` goes round the colours, the search, the icons and the description, and stays in the panel. The arrow keys choose a colour or an icon, `↩` saves and `esc` closes. A click outside closes it only if nothing has been changed.

In the sidebar the icon stands where the plain folder did, at the same size. In a colour of its own it keeps that colour, selected or not; without one it takes the accent on the selected row (section 5.5). While another window is in front it steps back to the secondary colour, as the selected icon does. The description is over the note list, under the header, in 12.5-point text in the secondary colour, at most three lines, 12 in from each side and 10 above the first note. It is not there while the list is a search. The mockup has the panel and the icons but not the description over the list. The app's accent is not used in the panel.

### 7.21 Note info

Added on 22 December 2026. A panel in the bottom right corner of the window, over everything else in it, 20 in from the right and the bottom. It is on the sheet colour, which in a dark theme is mixed with 5% of the text colour so that it stands off the note, with a radius of 14, a hairline and a soft shadow. It has two sizes.

- **Whole,** 304 by 316, less in a low window. The top row has four tabs in the segmented control of the note's header, Contents, Stats, Links and History, and a close button at the right.
- **Resting,** the map alone, 60 wide and as tall as the note needs, up to 188. It goes to this 450 ms after the pointer leaves it, or 3.5 seconds after it is opened if the pointer never comes. Pointing at it for 110 ms brings it back whole. The user found the first version, which was larger and always whole, "a little big and in the way".

The tabs:

- **Contents.** The headings, each in a 23-point row and indented by its level, beside the map. A rail runs down the left with a mark in the accent at the section in view. A click goes to the heading.
- **The map** draws each line of the note as a row of small bars, one for each word: headings in the text colour, prose in a fainter one, code in the theme's code colours, links and ticked boxes in the accent. The frame round the part on the sheet is a wash of the accent. A press goes to that place and a drag follows the pointer. A long note's map slides as the note scrolls.
- **Stats.** The words in large system figures, then minutes to read, characters, sections and links in four boxes on the field tint, and a bar for the tasks done when there are any.
- **Links.** The note is a dot of radius 8 in the accent, with the notes that link to it on the left and those it links to on the right, each a dot of radius 4 in the colour its folder has on the map (section 5.7) with its title at 11.5 points. Lines in the accent join them, as on the Explore page. With notes on one side only, the note moves to the other edge to give the titles the room. A side has up to seven rows, and the last says how many more there are and opens the Explore page. A day is written as the note list writes it. A title that is cut short has a tooltip. A click opens the note. **Explore**, at the bottom right, opens the page with this note selected. At the bottom left, when notes name this one and have no link to it, is how many places do, "3 mentions", in the text colour. It opens the sheet of section 7.23.1, and is there under "No links to or from this note" too.
- **History.** When the note was made and last changed, and what AI assistants did to it, newest first, on a rail. An assistant's entry has a spark in a disc and its name. Since later the same day (decision 45) each change that has a version from before it can be clicked, and has at its right how many lines it added and took away, + and −, in the colours of section 5.2. The rows are under the names of their days, with the note as it is now at the top. The mockup is [`mockups/note-history.html`](mockups/note-history.html).
- **A version,** in the panel, in the place of the tabs: a back button, whose change it was and when, then a segmented control, This change and Since then, with the figures at its right. Under a hairline are the lines that differ at 11.5 points, each with a + or − in the margin and a wash behind it, one unchanged line either side in the secondary colour, and "6 unchanged lines" for what is left out. Restore, Copy and Open Comparison are at the foot. The panel does not shrink while a version is open in it.
- **The two sides of a conflict** are shown as the comparison below is, without the segmented control. The bar has two halves of a box for its icon, "Two versions of this note", "− Only in this note" and "+ Only in your version", and Keep This Note and Use My Version are in the header.
- **The comparison** has the sheet, read-only, in the note's own type and width. The segmented control, Copy, Restore and a close button take the place of the mode switch in the header. Under it, a bar with nothing to press has a clock, "Before Claude's change, today at 00:01", what was added and taken away and how many later changes a restore undoes. A changed line's wash is 32 wider than the text on each side, with a radius of 6.

Hidden, it leaves nothing behind. The button in the header, left of Share, has the field tint while the overlay is there.

### 7.22 Explore

Explore uses an opaque theme background. A hairline separates the inspector from the map.

- **The map.** Fit the connected notes to the available space, the notes of a folder together. Scale the markers by incoming and outgoing links and available room. When at least 256 notes need placing, show the first layout after six passes and refine it in the background. Ease between layouts over 180 ms, or apply them immediately with Reduce Motion.
- **The ground.** Each note stands on a wash of its folder's colour (section 5.7), deepest at the note and gone into the page between folders. Contour lines 0.95 of a point across go round the notes and close up towards the edge of a folder, where they fade. There are no edges and no shores: it is a surface and not a picture of land. Behind a title the lines are left out, with soft edges, so that they never run through words.
- **Titles.** The most linked note's is at 17 points and those of the note that leads each folder at 15, both semibold. The others are at 12. A dot that would be under another note's title is left out.
- **Movement.** The lines sway from side to side and up and down over the whole page, once in 16 seconds and again in 11, as far and as fast as the ones on russ.md. A ripple a third of a page long runs through them in about six seconds and bends each one. A line goes 5 to 12 points in a second and never more than 32 from its place, and least round the top of a hill. They start from rest over two seconds. Notes and titles do not move. The first ones went two or three points in a second, all together, and the user asked: "Are the lines swaying - it doesn't look like it to me". A test in `core::terrain` holds them to a speed that can be seen.
- **A note chosen** has the ring and its halo, and lines in the accent to the notes it is linked to, one for each. The map comes nearer until they fill the page. They keep their colours. Other notes go to 30% and the ground round them to 16%. `esc` or a click on empty ground puts it all back.
- **Under the pointer** enlarge the marker, and bring it to full colour if it is faded. Keep the selection visible when the pointer leaves.
- **The inspector** shows the most connected notes or the selection with its incoming and outgoing links. Expand the unlinked list to see notes without connections.
- **Zoomed in,** the dots grow more slowly than the map does and more titles appear. The lines are drawn again for how near it is, so they stay as fine. The map stops short of the strip and the foot, which are for words.
- **The header** has "Explore" or the way to the note chosen, then the number of notes and links, and at the right Clear selection while there is one, and the zoom: −, the percentage, which shows the whole map, and +. Until 26 December 2026 the number and the zoom were in the foot. In a narrow page the number gives way to the note chosen.
- **The foot of the map** has the folders with their colours. The folder on show is on the pressed tint and the others are at 60%. The notes in other folders are at 10%.

### 7.23 Renaming and removing a tag

Added on 22 December 2026. One sheet for both, shown as the Customise Folder panel is (section 7.20): over a dimmed window, 96 from the top, 480 wide.

- **The heading** is the tag icon in the secondary colour, then "Rename “work”" or "Remove “work”" in the system font at 17.
- **The new name** is a field with a muted `#` before it, with the old name in it and selected. Removing has no field.
- **What will happen** is in ordinary sentences at 12.5 in the secondary colour, with the tags and the number of notes in the text colour and semibold: how many notes change and how many of them in their front matter, what becomes of the tags under it, whether two tags become one, which notes stay as they are and why, and how many were not looked at. When the name cannot be used it says why instead.
- **The lines** are under that between two hairlines, 264 high, and scroll. Each note has its title in the system font at 13 and its folder in the muted colour, then the lines that change, drawn as in the History panel (section 7.21). Until there is a new name they are shown as they are, without marks. After about 300 lines the other notes are counted: "And 12 more notes".
- **The buttons** are Cancel and one that says what it does, "Rename in 5 Notes" or "Remove from 1 Note". It is unavailable until there is something to do. `↩` presses it and `esc` cancels. A click outside closes the sheet if no other name has been typed.
- **Afterwards** the sidebar has the keyboard, so `⌘Z` takes the whole change back. If a note was left as it was, a warning callout names it: "1 file was left as it was".

**Adding a tag** (added on 25 December 2026) has a sheet of the same kind, 380 wide. Its heading is "Add a tag", or "Add a tag to 3 notes". Under the field are up to seven tags that match, each a row 28 high with how many notes have it in `muted`, the one chosen with the arrow keys on the selection tint. When what is typed is no tag yet the sheet says "#name is a new tag", and when it cannot be one, why. The buttons are Cancel and Add.

#### 7.23.1 Linking mentions

Added on 31 December 2026 (the plan, section 3.7). The same sheet as for a tag, 96 from the top and 480 wide, with the note icon in the secondary colour and "Link Mentions of “Project kickoff”".

- **What was found** is in a sentence at 12.5 in the secondary colour, with the number of places and notes in the text colour and semibold.
- **The lines** are between two hairlines, up to 300 high, and scroll. Each note has its title and its folder as when a tag is renamed. Under it each place is a row with a checkbox and its line at 12.5 in the secondary colour, on two rows at the most. The name in it is in medium weight: as a link in the accent with its underline while the row is ticked, and in the text colour while it is not. The row that the arrows are on has the selection tint.
- **The buttons** are Untick All at the left, or Tick All when nothing is ticked, then Cancel and "Link 4 Mentions" at the right. The last is "Link" and unavailable when nothing is ticked. A click outside closes the sheet while every row still has its tick.
- **With nothing found** the sheet says "No note names it without a link to it." and has no lines.
- **Afterwards** the sidebar has the keyboard, as for a tag, and a note that was left as it was is named in the same callout.

#### 7.23.2 Merging a note and moving text

Added on 31 December 2026 (the plan, section 3.7). Two sheets like the one above, 96 from the top and 480 wide, with the note icon in the secondary colour.

- **Merge “Project kickoff”** has a field with "Note to add it to" in it, and under that up to seven notes, each a row 28 high as when a tag is added, with its folder at the right in `muted`, or its title where it was found by another name. With nothing typed they are the notes changed last and none is chosen. Once something is typed the best match has the selection tint.
- **What will happen** is a sentence at 12.5 in the secondary colour, which names the note that is chosen. Under a hairline is what is in the front matter of the note that goes: "Its front matter is not added. It goes to the Trash with the note:", then up to five fields, their names in `muted` in a column 72 wide and what they hold in the text colour, and "and 3 more". Without front matter that part is not there.
- **Move to New Note** has a field for the title, with the heading the text begins with in it and selected. Under it is where the note goes and that a link takes the text's place, and when there is a note called that, what the file is called. The room for two lines is kept, so that the sheet does not move while a title is typed.
- **The buttons** are Cancel and Merge, or Cancel and Move, unavailable until a note is chosen or there is a title. A click outside closes the sheet if nothing has been typed.
- **Afterwards** the sidebar has the keyboard. The note that was added to is shown at the heading of what was added. The note that text was moved out of stays where it was.

### 7.24 In a terminal

The command and the terminal version (the plan, section 3.30) follow the principles of section 2 with what a terminal has: one size of one typeface, and cells.

Brought up to the Pro window on 26 December 2026, at the user's request: "apply the same love to the TUI".

- **The surfaces** are those of section 4, without what is behind the window: the sidebar and the foot on `panel`, the list on its mix with `bg`, and the note on `bg`, in the theme chosen in Settings → Terminal, Pro Dark to begin with. The change of tone parts the sidebar from the list, and a hairline is at the edge of the sheet and under its top line. A terminal without 24-bit colour gets the nearest of its 256. Where the three tones come out the same, as in Pro Dark with 256 colours, and with `NO_COLOR`, which has no colour at all, hairlines part the columns and are over the foot. With no colour, bold, underline and reverse carry the meaning.
- **Three columns** (decision 68 of the plan): the sidebar, 26 cells wide, then the list and the note.
- **The sidebar** has a mark of one cell before each row, in the colours of section 7.1: `●` in red for Today, `≡` and `↓` in the accent for All notes and Inbox, `✓` in forest for Todo and `↗` in petrol for Links. A folder has `■` in the accent, or in the colour the user gave it in the app. A folder or a tag that holds others has `▸` or `▾` in its place. Links keeps its mark and has the arrow after its name, in `muted`, when there are collections. They are under it, set in by two cells, with a folder's marks, and Unsorted is last with `■` in `muted`. A kept search has `/` in `muted`. Section labels are in `muted`, bold. The user's own icons for folders cannot be drawn in one cell and are not.
- **The Trash** has the last row of the sidebar's column to itself, however far the rest is scrolled, with `⌫` in `muted` and how much is in it. A folder in its list has `■` in `muted` before its name.
- **The list** has its name in bold with a count in `muted`, over a search field on the field tint, which says Search and its key, `/`, until something is typed in it. Notes are under the date groups of section 7.2, and the daily notes under their months, with a blank line before each label. A row is two lines: the title in bold with when it was changed at the right, in as few words as say it ("14:32", "Tue", "12 Dec"), then its folder and the start of its text. Pinned notes are first, under Pinned. What does not fit ends in `…`, and the time goes before a title is cut much.
- **The list's name** has `▾` in `muted` after it while there is an order to choose, and the Sort menu opens under it, with `✓` before what it is in.
- **Several notes selected** each have the selected note's tint, and `▌` is on the one the keys are at. The count beside the list's name says "3 notes selected", and so does the middle of the third column, in bold, over what can be done with them in `muted`.
- **The Todo list** has the groups of section 7.14: Overdue, Due today and Upcoming, then the rest under their notes. An item with a day has its note's title under it, with the day at the right, in ochre once it has passed, and `↻` before one that comes round. The column it is in on the board is before the day, in `muted`.
- **The accent** is where section 5.5 has it: links, ticked boxes, the caret of the line being typed, what a search found, All notes, Inbox and folders, and the chosen row of the list, which has the selected note's tint. The chosen row of the sidebar, and a link or a box chosen in a note, have the neutral selection tint. The one with the keyboard has a bar, `▌`, at its left.
- **A note** is set in a column no wider than 88 cells, in the middle of its pane. Over it is the folder it is in and when it was changed. Its name is there too while the page does not begin with it, as when it is scrolled, or a day has nothing written. A half-width mark at the edge of each column says how much of a long one is in view.
- **Headings** are all one size, so the first three levels are bold `fg`, the next two bold in the secondary colour and the sixth bold `muted`. There are two blank lines before a second-level heading, and one before any other.
- **In a note** a task has `☐` or `☑`, and a done one is struck through and `muted`. Code is on the code background, in the theme's four syntax colours by the language its fence names, which is in `muted` on a line of its own at the top, with Copy at its right in the secondary colour, or Open over the source of a diagram (an `html` block is coloured as the source view colours HTML). A callout is a card: a bar and its name in its status colour, on that colour at 9%, to the edge of the column. In Ghostty and kitty an image or a diagram is drawn at the left of the column, as large as it is or as fits in the column and 24 lines, with a diagram in the theme’s colours and its words about as large as the text. In any other terminal, and in a table, an image is named and a diagram is its source.
- **The card of a web page or a video** (decision 77) is on the code background, to the edge of the column: the title in bold, up to three lines of what the page says it is about in the secondary colour, and the site or "YouTube" and the maker in the link colour. In Ghostty and kitty its picture is at the left, no more than 28 cells by 8 lines, or 44 by 13 for a video, and never more than two fifths of the card. A card narrower than 44 cells has only words. With `NO_COLOR` a bar at its left takes the place of the background. The whole card is the link. In the editor it is as tall as its markdown, with less of the text and a smaller picture where that is short, and it is markdown while the caret is on it.
- **The foot** has the keys that do something where the keyboard is, as many as fit whole, and at the right `:`, `?` and `q`, without the first in a window narrower than 72. It is also where a line is typed, and where something is said: whole, in up to four lines over the end of the page, on the foot's own tone.
- **A note found by a file** (the plan, section 3.34) has a row more in the list: the file's name in `muted` with "page 3" at its right, and its line under it, set in two cells. In the note the file's name is marked as what a search found is. `russmd search` has the file's path in `muted` under the note's lines and its own lines set in under that.
- **A link or a box** that is chosen in a note is on the selection tint, a box together with its words, with the same `▌` at the column's edge. So is Copy or Open on a block. A picture that is chosen keeps its own colours, with the tint behind it.
- **Writing in a note** (decision 76) is in the same column, at the same width, on the sheet. The markdown is as it is typed: marks and front matter in `muted`, headings bold, and links, tags, code and highlights as in a note that is read. The caret is the accent block of a line being typed, and a selection has the neutral tint. Over it the name of the note stays, with "Saved", "Edited" or "Not saved" at the right, or "Asking the page…" while a card is on its way.
- **The size of a new table** is chosen in a box of 24 cells where the list after a slash was: `■` for a square of the table and `□` for one that is not, with the header's row in the text's own colour and the others in the secondary one. Under them is the size in words.
- **A box over the page**, which is the list of keys and the box that offers days or templates, has a rounded hairline border and a shadow one cell to the right and below. The page behind it is dimmed by the scrim of section 5.2. The list of keys is in two columns where there is room.
- **The box** that offers days, templates or notes is 46 cells wide, in the middle of the page, with its name in bold on its border. What is typed is its first line, and the row that is chosen is as in a list.
- **A menu** (`.` or a right click) is a box like that, as wide as its longest name with its key, from 20 cells to 46. It is under the row or the pointer it is about, or over it where there is no room, and the page is not dimmed. A hairline parts its groups, and what cannot be used is in `muted`. One that is on has `✓` before it, and a colour has `■` in that colour.
- **A box of fields** (Customise Folder…) is 66 cells wide over the dimmed page, with a line to a field: its name in the secondary colour in the first 24 cells, then what it is, with `■` before a colour and `▸` in `muted` at the right where there is a list to choose from. The field with the keyboard has the selection tint and the bar. Under a hairline is `↩ Save` at the right. The details of a link are in the same box. Over the fields are its address and the day it was saved, in `muted`, and why it is dead in the warning colour, with a blank line under them. Your note has four lines and the description three, which go on past that as they are typed in.
- **What a folder is for** is over its notes in the secondary colour, three lines at most, with a blank line under it.
- **A question** is a box 46 cells wide over the dimmed page: what will be done in bold, what that means in the secondary colour, then Cancel and the verb, one to a row, with Cancel chosen.
- **The tags of a note** are in the box that offers days, with `✓` before those it has and how many notes have each in `muted` at the right. A name that is not a tag yet is last, with "new tag" there.
- **The sheet that renames or removes a tag** (section 7.23) is a box 76 cells wide in the middle of the dimmed page, as tall as its words and 14 lines more. It has the new name with its `#` in `muted`, two lines for what will happen, with what matters in bold, and between two hairlines the lines that change. A line taken away has `−` before it in red and one that is put in `+` in green, and the words that differ are bold and underlined in the same colour. What `↩` does is at the bottom right, in bold when it can be done and in `muted` when it cannot.
- **The sheet that links mentions** (section 7.23.1) is a box like that. Each place has `☑` in the accent or `☐` in `muted` before it, and the name in it is drawn as a link while it is ticked and bold while it is not. The place the arrows are on has the selection tint. `a Untick All` is at the bottom left, where there is room.
- **The boxes that merge a note and move text** (section 7.23.2) are the chooser with its name in bold and what will happen above the line to type in, on the box's tone and not on its border. The front matter that is left behind is a line to a field, four at the most. In a small window the words are cut and the line to type in stays. The title of a new note is typed there too, and the row under it is the note as it will be made, with the name of its file at the right where that is not the title.
- **With nothing chosen** (decision 84 of the plan) the third column has nine of the lines from russ.md in braille dots, from edge to edge under the hairline, in the set of colours its place has in the app. They are at 42% of their colour at the edges and 20% in the middle, and at 52% and 30% on a dark theme.
- **The bar over what is selected** is one line on the sidebar's tone, over the selection's first line, or under its last at the top of the page. It has the app's faces, each after its key in `muted`: `* B  _ I  ~ S  = H  ` <>  [ Link  # H1  + •  . 1.  - Todo  > “”`. Where the page is too narrow for that, those of words are on one line and those of lines on the next. What the selection has already is on the selection tint, and the heading says its level. The address of a link is typed on a line 44 cells wide in the bar's place. Bold, italic, struck through and underlined are set so.
- **The list at a slash** is a box 42 cells wide and eight rows at most, under the slash, or over it where there is more room. It has a box's border and shadow, and the page behind it is not dimmed, since the writing goes on. What each thing is written with is at the right in `muted`.
- **The list by what is typed** is the same box, with the folder of a note, or how many notes have a tag, at the right.
- **The menu of the text** is a menu under the caret or the pointer, with the guesses for a misspelt word first. A misspelt word is red and underlined, but for the one that is being typed.
- **The find bar** is 48 cells wide on the sidebar's tone, at the top right of the note's column: what is typed, and the count at the right in `muted`. Replace with is a second line under it. The match it is on has the tint of what a search found, and the others have the accent wash, both when the note is read and when it is written in.
- **A dead link** says "Dead link" in the warning colour in the place of its date, in the list and over the page, and Dead links has `■` in that colour in the sidebar.
- **Highlighting in a saved page.** A passage that is marked is on the highlighter's ink. While words are being chosen the caret is the accent block, over the whole word it is on, and what is selected has the neutral selection tint over the ink.
- **A calendar** has the month or the week in bold where a note has its folder, and at the right of that line `‹ Today ›`, then Month and Week, with the one it is in on the neutral selection tint, and on Todo then List, Calendar and Board if there is room. Under the hairline is what the app has beside its buttons ("Written in on 6 days"), or the whole of what the keys are on when a day of a month has cut it short.
  - **A week** is a row to a day with a hairline under it: the number and the name in bold in the first 14 cells, then everything on the day, whole. A time is in `muted`, a todo has its box, one that comes round has `↻` and is `muted`, one that is late is in ochre, and one that is done is struck out. On Todo the title of its note is at the right in `muted`.
  - **A month** is seven cells across with hairlines between them, and as many rows to a week as fill the page, from three to twelve, or six on Todo, which has the month's todos again under it. A day has its number in bold, then what fits: a line each, or more where there are few. "3 more" is its last line. The days of another month are in `muted`, and they and the weekends are on the list's tone. A box is there from 12 cells and a time from 18.
  - **Today** has the accent wash, its number in the accent, and the word Today where there is room.
  - Where the keys are has the neutral selection tint and the bar, and so has the day that a todo is held over, without the bar.
- **The board of todos** has the page to itself, as the calendar has. Over it are "Todo" in bold and, at the right, List, Calendar and Board with the one it is in on the neutral selection tint. Under the hairline are how much there is to do and, at the right, which todos are shown with `▾` after it, as over the calendar. In the list that is beside the name of the place.
  - A column is 24 to 48 cells wide, two from the next, and as many are drawn as fit. Its name is in bold with the count in `muted`, over a hairline. `‹` and `›` beside the names say that there are columns out of sight, and `↑` and `↓` on the hairline that there are cards.
  - A card is its box and its words, then its note in `muted` with the day at the right, and a blank line after it. The one the keys are at has the neutral selection tint and the bar, and so has a column that a card is held over, without the bar.
  - A card that is dragged goes with the pointer, held where it was picked up, on the tone of a bar over the text and with a cell to spare at its right. The place that it left is all in `muted`. So is a todo that is dragged on the calendar, on a card 32 cells wide that hangs a row under the pointer, so that the day it is over has its number and its name.
- **The board of notes** is drawn as that is. Over it are the name of the folder or the tag in bold and, at the right, List and Board. Under the hairline are how many notes there are, or how many are selected, with the folder's description after it, and `+ New Column` at the right. A card is the title, two lines of how the note begins in the secondary colour, and its folder and date in `muted`. Each that is selected has the tint, and the bar is on the one the keys are at. A column whose name the keys are on has the same two on its name.
- **A file from outside the notes** has the whole page and no sidebar or list. The line over it has its folder in `muted`, cut at its beginning if it is long, its name in bold, and Add to Inbox at the right in the secondary colour, as Copy is over code. It has Saved or Edited in that place while it is written in.
- **The box that imports** is 72 cells wide with the window's page in it: the count in bold, a line in `muted` under it, each switch as Settings has it, and what is left out. How far it is is a line of `━`, in the secondary colour as far as it has come and in the hairline's after that. Its button is at the right of its last line, after a hairline, as in every box.
- **The page of a diagram** has no sidebar or list. The line over it has the note's name in `muted`, the kind of diagram in bold, and Saved or Edited at the right.
  - The parts are at the left, in two fifths of the page and from 36 to 54 cells, with a hairline after them. The diagram is first, in bold, and its parts are set in from it by two cells. A line has its words and then the boxes that it is between, "User → Assistant", in `muted`, or those alone when it has no words. Both names stay in view however little room there is.
  - The drawing is in the middle of the rest, up to one and three quarter times the size it has in a note. The part that is chosen has an outline in the accent 4 points from it, and a line has a wash of the accent along it: what is selected in the app (section 5.5). The drawing there was stays until the next has been painted.
  - Why it cannot be drawn is over the drawing in the warning colour. Below 84 cells the parts, the source and the drawing each have the page to themselves.
- **The Explore page** has the parts of section 7.22 and its palette. A cell is 8 by 16 points of the app's page, so a dot of braille is 4 by 4.
  - The wash is the colour behind each cell. The contour lines are braille dots in their own colour over it, and they sway as the app's do, 2.5 times a second, since every step of them is sent to the terminal.
  - A note is `●` in its folder's colour, or `•` if it has one link and stands for no folder. On a crowded map, with fewer than 20 cells to a note, only those with a title are `●`. The chosen one is `◉`, and the one that the keys are on is `◎` with its title underlined.
  - A title is under its dot, or over it or beside it if there is something there, and is left out if there is no room. Those that stand for a folder are in bold. What is faded in the app is mixed into the ground by as much.
  - The lines from the chosen note are braille dots in the accent, bowed as the app's are.
  - The names of the folders under the map go on to another line when one is too short for them, up to a quarter of the page, and the map has that much less.
  - The inspector is the last 34 cells, from 84 across. Each link is a line for the title and one in `muted` for what it is in.
  - Without colours of its own (`NO_COLOR`, or the terminal's sixteen) the ground is left out, and what is faded is dim.
- **A day with no note** says so in `muted`, over "Start this day's note" with its key.
- **A folded heading** has `▸` before it in the secondary colour, and nothing under it but the room before the next heading. A heading that is gone to is on the selection tint with the bar at the column's edge, as a link is.
- **Note info** is a box 48 cells wide and 20 tall at most, at the bottom right of the note's column and clear of its edge, with a rounded hairline border and no shadow, since the note beside it is read. The tab that is on is bold on the selection tint, with `✕` in `muted` at the right and a hairline under them.
  - The headings are set in by two cells to a level under a line in the hairline colour, which is `▌` in the accent at the section on show. The map is 12 cells wide at the right, in braille dots: headings in `fg`, text in the secondary colour, links and ticked boxes in the accent, and code in its own colours. What is on show in the note has the accent wash. With the keyboard somewhere else the panel is the map alone, at most 12 cells tall.
  - In Links the note is `●` and the others `•` in the colour of their folder, with their titles outside them and lines in the accent between. The title of the chosen one is whole in `muted` at the foot.
  - In History a change is one line: `○`, or `✦` for an assistant's, what was done, the time in `muted`, and at the right what was added in green and taken away in red.
- **An earlier version** in the panel has `‹` and whose change it was over This change and Since then, then the lines between two hairlines, and Restore, Copy and Open Comparison at the foot. A line that was taken away or added has `−` or `+` and the wash of section 7.21, with the words that differ bold and underlined.
- **A comparison** is in the place of the note, at the same width. Its title is where the note's folder is, with the switch at the right, and under the hairline is what it says of itself, with Copy and Restore beside it. It opens three lines above the first that differs.
- **The commands** print on whatever background the terminal has, so they use the terminal's own named colours and not the theme's.
- Nothing moves but the lines where nothing is chosen, slowly, and not with Reduce Motion on.
- **A paragraph that is not being written,** with Dim Other Paragraphs on, has its colours mixed with the page's at 38%. With 256 colours it is `muted`, and with the terminal's own colours it has the dim attribute.
- **Settings** has the panes in the sidebar's tone at the left, 26 cells wide, and the rows of the open one on the sheet, no wider than 90. A group's name is in the `label` style, a row's name in `fg` with what it has at the right edge, and what it does under it in `muted`, or in the overdue colour when something is wrong. The chosen row is tinted as in a list, with everything that is said under it. A switch is `━●` and `●━` beside its word. A button and a field have the ground of inline code, and that of the sheet on the tinted row. A colour is `■` before its name. In a window under 72 cells the panes and the rows take turns.

### 7.25 Links

Added on 25 December 2026 (decision 56 of the plan, section 3.31). The page, its details, the Add box, the Settings pane and the buttons on cards in notes are built. The mockup is [`mockups/links.html`](mockups/links.html), and wins over this section as section 1's does over the rest.

- **The row** is under Todo: two links of a chain, "Links", and how many there are in `muted`.
- **The page** uses one opaque sheet for the grid, list and article. The article and note reader share the text layout, margins and page-edge scrollbar. The sheet reaches the edges of the window, as a note's does; until 26 December 2026 it was inset by 10 with corners of its own. The header is that of every page (section 7.3), and the first things in it are the note list's: the name of what is shown, which opens the order menu, and the count in 12-point `muted`; then search, a slider 96 wide for the size of the cards while they are shown and there are 440 points for the header, a segmented control for cards or a list, and a `+`, each as the header's other buttons are. A collection's description is under it in 12.5-point secondary text.
- **A card** is 222 high and at least 196 wide unless the slider says otherwise, as many to a row as fit, 16 apart, radius 12, on the sheet colour with a soft shadow. Every card is the same size, so a long page is cheap to draw. The picture is the top 118, cut to fill it, on the code tint with a hairline under it. Below, padded 9, 12 and 10: the title in the note title's type, two lines at most; what the page says it is about in 12.5-point secondary text, in the lines that are left; and along the bottom in 11-point `muted` a 7-point dot in the collection's colour, the server's name and the date. The dot is left out while that collection is shown.
- **With no picture** the words have the whole card, with the title at 17 points. No picture is made up.
- **Pointing at a card** deepens its shadow and brings up Read, Copy Address and Details at its top right, on a small bar of the sheet colour. A card with no picture has the bar at the right above its last line, clear of the title. A click anywhere else opens the page. The card whose details are shown, and the one the keyboard is on, have a ring of 2 in `fg` at 45%.
- **The list** has rows 60 high with a hairline between them: the picture at 66 by 42, or the title's first letter in the system font; the title; the server and description on one line; up to two tags; and the date.
- **The details** are a sheet 320 wide at the right, 10 in from the window's edges, that slides in over 180 ms while the cards make room. In order: the picture, the title at 18 points in the system font, the address as a link, Your note, Highlights if there are any, Collection, Tags, Description and the day it was saved. Fields are on the field tint, and the title is plain until it is pointed at. At the foot are Move to Trash, Fetch Again, Read and Open.
- **Collections along the top,** the default, are a row of buttons 26 high under the header, radius 7, each with an 8-point dot in the collection's colour and its name at 12.5 points. The one shown has the selection tint and the weight 600. A `+` ends the row. A card dragged over one gives it the ring of section 8, and each has a folder's right-click menu and is named in its place. The sidebar keeps Folders.
- **Collections in the sidebar,** if Settings → Links says so, take the place of Folders. They are a folder's rows (sections 7.1 and 7.20) under the label Collections, whose `+` appears when it is pointed at, with Unsorted last. A card dragged over one gives it the drop look of section 8. Each has a folder's right-click menu and is named in its row as a folder is.
- **The reader** replaces the grid or list in the same pane, with the details beside it if they are open. Its header is that of every page: a chevron back to the links, the site and the minutes the page takes to read in 12.5-point secondary text, Details, and Open in Browser. The text is the read view's, at the note's width. With nothing to read there is a line in the system font at 20 points, why under it, and two or three buttons.
- **A highlight** has the chosen pen (section 5.4.1) behind the words, as it has in a note. While words are selected, Highlight is in the header, or Remove Highlight inside one. The details list each passage under Highlights, with a rule of 2 in the solid colour of the pen at its left; a click goes to it, and a cross at its right appears when it is pointed at.
- **The Add box** is 540 wide, 104 from the top of the window over the scrim, with the capture panel's radius and shadow. The address is at the top in the capture panel's type. Under it is what is known of the page, 108 high whether or not it has answered, so that nothing moves; then Collection and Tags side by side, and Your note. One that a browser sent says "From your browser" above the address. Opened by its shortcut it is a panel, placed as the capture panel is and on its tint. "Save from Your Browser…" at its foot, in `muted`, puts how to do that in the place of the fields: three steps, the bookmark on the code tint, and Copy the Bookmark.
- **A dead link** says "Dead link" in the place of its date, in the warning colour. **Dead links** is a place after Unsorted while there are any: a button with a warning-coloured dot and the count along the top, or a row with a warning triangle in the sidebar. In the details a box under the address, on the warning wash, says why the link is dead and when that was found, with Check Again. While links are checked the header has "Checking 12 of 80…" and Stop where the count is, and then what was found until another place is shown.
- **On a card in a note** Save to Links stands before Open, as another neutral button. Once saved it is In Links, in `muted` with nothing behind it.
- **A tag's page** has its links under the label "Links" and then its notes under "Notes", in the pinned group's label type. In the note list it is the other way round.
- **With nothing saved** the page says "Nothing saved yet" at 20 points in the system font, with how to add a link under it, and two buttons.
- The accent is only where section 5.5 has it: the caret, the address in the details, and the icon of the selected row when it has no colour of its own.

### 7.26 A note inside a note

Added on 25 December 2026 (the plan, decision 67 and section 3.7). It is a card with a hairline border, radius 10 and no wash of its own, 16 to each side, 12 above and 14 below, with the space around it that a callout has. The first line is the note's title as a link, in the link colour. Under it the text is set as the note's own is, second-level headings with their rule included. In an exported page the title is weight 600 and is not a link.

### 7.27 The arrow before a heading

Added on 25 December 2026 (the plan, decision 67 and section 3.7). A heading that can be folded has a 12-point chevron in the secondary colour in a square of 20, radius 5, that begins 26 left of the text, in the page's margin, and is centred on the heading's first line. It points down while the heading is open and is seen only with the pointer on that line; it points right when the heading is folded, and is always seen. The square has the hover tint under the pointer. Nothing moves to make room for it.

### 7.28 Templates in the window

Decision 85, 27 December 2026. The small page is the one in the Settings pane (section 7.10): 146 by 118 with its name under it, drawn by `template_card`.

- **The panel** is the folder panel's twin (section 7.20): over the scrim, 96 from the top, radius 18, the sheet colour and the panel shadow, 688 wide. Its first line is the template icon and "New note in Projects" at 17 points, weight 600. Under it are the search field and the cards, four to a row and 20 apart, with the ready-made ones among the others. The cards scroll past 430 points. Under a hairline at its foot are New Template and Manage Templates… at the left and Cancel at the right.
- **The chosen card** has the selection tint behind the page and the name. What a template is used for is under its name at 11.5 points in the secondary colour: "For daily notes", "For Projects", "For 3 folders", "For daily notes and Projects".
- **On an empty note** three cards stand across the middle of the sheet, 64 above its foot, under "Or begin from a template" and over "All templates…", both 12.5-point `muted`. They cover nothing: a click between them is the editor's.
- **The bar** is 42 high under the header, with a hairline below. The icon, "Template" in weight 600 and what it is used for are at the left, or "Ready-made. Your first change to it makes it yours"; Insert, Use For and New Note are neutral buttons at the right. Insert is not there in the read view.
- None of it has the accent.

### 7.29 The fields of front matter

Added on 31 December 2026 (the plan, decision 95 and section 3.13). They are under the row of tags in the read view and the inline style, or in its place when there are no tags, and are always open.

- **A field** is a row: its name in `muted` and its value in `secondary`, both at the size of a tag's text, 14, on lines of 1.6. The names take the width of the widest, up to 160, and the values begin 16 after them, so that they line up. A longer name or value goes on to the line below within its own column.
- **What is shown** is what is written, without the quotes round it. A list has commas between its items, and a field with nothing in it shows its name alone.
- **Anything more** than a word, a number, a date or a list is its source, in the monospace at 13.5, with its line breaks.
- There is no box or rule around them, no control and no accent. An address there is text and not a link.

## 8. States

| State | Treatment |
|-------|-----------|
| Hover on a row | Selection tint at half strength |
| Selected row | Selection tint (sidebar) or selected-note tint (list) |
| Keyboard focus on a row | The selected treatment plus a 1.5 ring in `fg` at 30%. The sidebar and the note list each take the keyboard as a whole and the ring is on the selected row. It is there only while the keyboard is being used, and goes when the mouse is |
| Another window in front | The sidebar and the note list step back: text and the selected icon go to the secondary colour, the sidebar's selected row to the hover tint and the selected note to the same neutral hover tint. The sheet does not change |
| Focus in the search field | A 1.5 ring in `fg` at 30%; the caret is the accent. Built in milestone 5 |
| Pressed control | Field tint at double strength |
| Disabled | The words in `muted`, and no hover |
| Text selection in the note | Accent at 22% |
| Find-in-note matches | Accent wash; the current match at accent 35%. Built in milestone 5, in both views. In the read view a match inside a link marks the whole link |
| Misspelled word | A wavy underline, 1 point, in the misspelling mark colour (section 5.2). The word keeps its own colour and weight. Not shown under the word still being typed, in code, in link targets or in the read view |
| Dragging a note over a folder | The folder row takes the selection tint and a 1.5 ring in `fg` at 30% |
| Dragging a folder over a folder | The same tint and ring, on a folder row that could take it and on the "Folders" label, which stands for the top of the notes folder. A row that could not take it (the folder itself, a folder inside it, the folder it is in already) does not change |
| Dragging image files over the note | The sheet takes a 1.5 ring in `fg` at 30%, inside its edge, with its own shadow kept. Built in milestone 6; in the edit view only |
| A todo being dragged on the board or the calendar, or a note on the board of notes | Its card follows the pointer, and the place it left is at 40% (sections 7.2.1, 7.15.1 and 7.15.2) |
| A note or a folder being dragged | Its title, or the folder's name, follows the pointer as a chip, 10 right of it and 6 below: the sheet colour with the sheet's shadow, radius 8, padded 5 × 10, the title in the system sans at 13 points, weight 600 |
| Note not yet downloaded from the cloud | A small cloud icon beside the date in `muted`, 12 points with 5 between the two; the title in secondary colour. The row has no snippet, since the note has not been read, and its title is the file's name. Built in milestone 8. Search results do not mark such a note |
| A note being downloaded | The sheet is empty but for one line at its centre, "Downloading this note from the cloud…", at 13 points in `muted`: the place and style of the sheet's other messages. If the download fails the line says so and gives the system's reason; choosing the note again tries again |

## 9. Motion

Movement indicates what changed. There are two exceptions, both asked for by the user: the ground of the Explore page (section 7.22) and the lines behind an empty sheet (section 7.9) sway slowly while the window is in front. Reduce Motion keeps both still.

| Change | Motion |
|--------|--------|
| Sidebar or note list collapsing | 180 ms ease-out slide; the sheet resizes with it. With Reduce Motion the change is immediate |
| Capture panel appearing | 120 ms fade with a 6-point rise; disappears in 80 ms |
| Edit/read switch | The active segment slides, 120 ms; the note cross-fades, 100 ms |
| Checkbox | The tick draws in 80 ms in Inline, Read and Todo. Completed items stay in the note. |
| Todo completion | The same tick draws, then the struck-through row stays visible until 180 ms. With completed items hidden, the row fades and closes up over the next 180 ms. The last row takes its heading with it. Reduce Motion uses a short fade without movement. |
| Diagram overlay | 140 ms fade and scale from 96% |
| Note info overlay | Rises and fades in over 260 ms, its rows arriving one after another and the map writing itself in; goes in 160 ms. Between its two sizes, 240 ms |
| Note info tabs | The active segment slides as the edit/read switch does, the contents cross-fade and the figures count up over 620 ms |
| Links in the overlay | The lines draw themselves out from the note, one after another, over 620 ms, and the titles arrive as the other rows do |
| Explore, choosing a note | The map eases in over about half a second as the other notes fade. The lines are traced in the direction of the links for 540 ms, and the halo swells once in 580 ms. With Reduce Motion it is all in place at once |
| Explore, zooming | Eases to where it is going. A pinch or a drag moves the map with the hand. With Reduce Motion both, and the notes, are in place at once |
| Explore, the ground | A new ground fades in over 220 ms. Its lines sway (section 7.22) |
| An empty sheet | The lines fade in over 600 ms and begin to sway from rest over three seconds: a tilt and a lift over 16 seconds, and a wave along them over 13. No line goes more than 12 points in a second |
| Going to a place from the overlay | The note glides there in 340 ms |
| An image that plays | As the file has it, while its window is in use. With Reduce Motion it is a still picture |

With Reduce Motion turned on in macOS, slides and scales become plain fades of 80 ms or less.

As built in milestone 5: the jump-to palette, which the table does not list, fades in over 140 ms, or 80 ms under Reduce Motion, and closes at once. It was not watched in motion, for the reason given under milestone 4 below.

As built in milestone 3: the diagram overlay opens as the table says, with the 80 ms fade under Reduce Motion, and closes at once. The edit and read switch and the checkbox changed at once until milestone 8, which built those two rows; see below.

As built in milestone 4: the capture panel appears and disappears as the table says, and under Reduce Motion fades in 80 ms without the rise. The week strip slides 28 points in the direction of travel over 160 ms, fading in as it goes, and under Reduce Motion fades in 80 ms without the slide. Neither was watched in motion: the test driver draws a frame only when asked, so the frames at each end were seen and nothing between.

As built in milestone 8:

- **The edit/read switch.** The raised segment slides from the previous label to the chosen one in 120 ms, changing width as it goes. The labels change colour at once. With Reduce Motion it is where it ends up from the start and fades in over 80 ms. The other switches built from the same segment, the quick entry box's destination and the font in Settings, change at once: the table gives motion to this one only.
- **The note cross-fading.** For 100 ms both views of the note are on the sheet, the one that is going fading out under the one that is coming, which fades in. Going to the read view, it starts when the rendered note is ready and not when the switch is thrown, so the two can start a few milliseconds apart. With Reduce Motion it is the same fade over 80 ms.
- **The tick.** GPUI Kit's text view draws a ticked box whole and gives no say in how. So for 80 ms the app paints over that box: the same box filled with the accent, and the same tick drawn only so far, in the `bg` colour, down its short stroke and then up its long one at an even pace. When the tick is whole the app stops painting and the view's own is what is left. The view's tick is white in a light theme and black in a dark one, not `bg`; in the Paper themes the difference cannot be seen. Clearing a box retraces the stroke over 80 ms. The row stays in place. With Reduce Motion the whole tick fades in or out over 80 ms. A task with no text after its box is ticked at once, because the view cannot say where it is.
- **Seen between the two ends.** A development build takes `RUSSMD_DRIVER_SLOW_MOTION`, a number every duration is multiplied by, and `RUSSMD_DRIVER_REDUCE_MOTION`, which stands in for the system setting. With them the frames in between were looked at for the first time: these three, and the week strip, the jump-to palette and a column sliding from earlier milestones, each with and without Reduce Motion where it differs. None was seen at its real speed by a person.

## 10. Accessibility and system settings

- **Contrast.** Body text against the sheet meets WCAG AA (4.5:1) in both Pro themes, and every accent value in section 5.4 was chosen to meet it for link text against its sheet. `muted` is for supporting information only and is never the only carrier of meaning. Bundled IDE themes keep their authors' colours, some of which are lower contrast by design (Solarized is the clearest case).
- **Reduce Transparency.** The glass becomes the solid `panel` colour and the capture panel becomes solid `bg`. The layout does not change. This wins over the glass setting: the window is solid whatever the slider says, and the slider is shown as unavailable (section 7.10). macOS does not tell the app when the setting changes, so the app asks each time one of its windows comes to the front.
- **Increase Contrast.** Hairlines rise from 10% to 30%, tints double, and secondary text moves to `fg`. As built in milestone 8: the tints that double are the selection, hover, field and pressed tints, the selected note's, the accent wash and a callout's fill. A callout's edge doubles with its fill, and the selected note's edge is a hairline and rises with the others. `muted`, the wash behind selected text, the link underline, the focus ring, the glass and the shadows are as they were, and so are the previews in the theme picker, which show a theme and not the window. As with Reduce Transparency, macOS does not tell the app when the setting changes, so the app asks each time one of its windows comes to the front. Starting the app with `--increase-contrast` draws that run this way whatever macOS says, which is how it was looked at; the system setting was not turned on to try it.
- **Reduce Motion.** See section 9.
- **Colour is never the only signal.** Done tasks are struck through as well as ticked. Today in the calendar is filled as well as coloured. Links are underlined in the read view.
- **Keyboard.** Every action has a shortcut or is reachable from the palette. Focus is always visible.
- **VoiceOver and writing tools.** GPUI builds an accessibility tree and GPUI Kit's inputs expose their text, caret and selection; the plan's section 5.8 has the details and the gaps. Every control carries a role, a label and its state, as built in milestone 8: a row of the sidebar or the note list is a button that says whether it is selected, a folder's chevron says whether it is open, the halves of a switch, a theme, an accent and an access level are radio buttons, a diagram is a button, a text field is named for what is typed in it, and the capture panel and the quick entry box are named as groups. Two things are not reached: a task's checkbox in the read view, which is GPUI Kit's and has no place in the tree, and the window buttons, which are macOS's own. How the app reads in VoiceOver, and whether tools such as LanguageTool can work with the editor, are tested, not assumed.

## 11. Exported documents

An export is a finished document and not a picture of the app. It uses the theme's colours, its own serif headings and sans-serif body (section 6) and the 640-point measure, with a larger scale for headings. The default export theme is Pro Light regardless of the theme in use, with a setting to export in the current theme.

Built in milestone 6 with the read view's own look, and redesigned on 22 December 2026, when the user said of the first version "they are functional but don't wow me":

- **The setting** is "Export in the current theme" in Settings → Appearance → Exports (section 7.10). On, an export takes the theme in use and its accent.
- **The ground.** In a window wider than 860 the note is a sheet, 784 wide with 64 above, 72 at each side and 72 below, a radius of 14 and the sheet's hairline and shadow (section 4), on the theme's `panel`. Narrower, the page is `bg` from edge to edge with 32 at each side, and 20 below 720.
- **Above the title** is one line in 12.5-point `muted`: the day the note was changed, and the minutes it takes to read when that is more than one. A daily note, whose title is its date, does not repeat it.
- **Contents.** From 1240 wide, a note with three or more second-level headings has them listed at the left of the sheet, fixed, in 13-point secondary text. They are links; the page has no script, so none is marked as current.
- **Type.** Title 38, second-level heading 23 with its hairline, third-level 18, all in the serif. Text is 16 on 1.72. A quotation is 17 in the serif, in `secondary`, beside a 3-point rule. A rule across the page is three centred dots.
- **Blocks.** Code has a hairline, a radius of 10 and, where its language is given, a bar above it with the language's name. A table fills the column inside a rounded hairline, with a tinted header and lines between its rows only. Callouts are those of section 7.17, tags are chips, `<kbd>` is a key. A picture on a line of its own is centred, with its title under it in 13-point `muted`.
- **What differs from the read view.** Code or a table wider than the column scrolls sideways on screen, and code wraps in print. An image that is not in the page shows its description in `muted` inside a dashed hairline. Footnotes are gathered at the end under a hairline. A link to another note is plain text.
- **The fonts** are asked for by their public names (`ui-serif`, `-apple-system`, `ui-monospace`), so the page is in New York and San Francisco on a Mac and in the nearest equivalents elsewhere.
- **The PDF** is the same page on paper: the default paper size, 48-point margins, the page at 78% so that the 640-point measure fills A4 between the margins, and `bg` to the edges. A PDF of more than one page has a foot, in 8.5-point `muted`: the title at the left and "2 of 7" at the right. A heading stays with what it introduces, and a code block, table, image, diagram, callout, quote or list item is not cut by a page end unless it is taller than a page.
- **Printing** uses the same page on white, without the foot.
- **Diagrams** are the read view's drawings (section 7.7), in the export theme's colours, as vectors in both files.

**A Word document** (milestone 29) is not a page of the app's own but one that somebody will change, so it is plainer and its look is in Word's styles.

- **Colours.** Pro Light's with the user's accent, on white, whatever theme the exports are in. The setting is not for it, since a page in Word is white.
- **Type.** Georgia for headings and quotations, Arial for text and Menlo for code, with Consolas in its place where there is no Menlo. The system's own fonts are only on a Mac. The title is 24 points, the levels under it 16, 13, 11, 10 and 10, text 11 and code 9. Margins are an inch.
- **Boxes.** A callout has its wash and its edge, with its name in its own colour and no icon. A card is as wide as in the page, 440, with its picture no higher than 268. A quotation has a line at its left, and code the tint and the hairline that it has in a page, without the language's name.
- **Left out** of the page's look: the line above the title, the contents and the foot. Word makes a list of contents and page numbers itself when they are wanted.

## 12. Notes for building it in GPUI

- The window uses the macOS blurred background with a transparent title bar, and the traffic lights are repositioned over the sidebar. The sheet is an ordinary opaque element with rounded corners drawn over it.
- The derived colours in section 5.2 are computed once when the theme or accent changes and stored alongside the nine tokens. Views read only from that set and never hold colour values of their own.
- The mockup's blur and saturation are CSS approximations of the system material. The app takes whatever the system material gives; the panel tint over it is the part we control. Milestone 1 found that GPUI's blurred window is blur only, with no tint or saturation of its own, so at the original 64% the glass took a third of its brightness from whatever is behind it, and muted text was lost over a backdrop of the opposite brightness. After trying it on screen the default became 70% and the value became a setting (section 5.2). The measurements are in the plan (section 7, "Glass legibility").
- Shadows, hairlines and tints are specified as black or text colour at a percentage so that they hold up across themes.
- GPUI Kit components are restyled to these values, not used with their default look.

## 13. History

- Three directions were mocked up first. Paper was warm, with three columns and serif titles. Graphite was a dark, keyboard-first tool with a file tree and monospaced source. Daylight was built around the daily note, with a frosted window, a floating sheet and a week strip. Their mockups were removed once the design was locked; they are in the repository history at commit `023f4d4`.
- The chosen design, Paper Glass, takes Paper's three columns and serif titles, Daylight's week strip, and Daylight's idea of a frosted window with the content on a solid sheet.
- The original Paper accent was red and was used for selection, dates, icons and headings. It was the loudest thing in the window. Paper Glass makes selection neutral, restricts the accent to the list in section 5.5, changes the default to ink blue, and turns the accent into a setting.
- The selected note in the list was first drawn as a solid white card with a shadow. It competed with the sheet, so it became a translucent tint.
- Fenced code in the edit view was first specified as monospaced at 13.5. Milestone 0 found that GPUI Kit's editor draws one font at one size, so on 19 December 2026 section 6.3 was changed to say what the first version does: the body font on the code background.
- Spell checking was added on 19 December 2026 (the plan, decision 22). The misspelling mark is the one red in the window that is not the accent: it is the red accent's value, fixed in the derived set so that it reads as a spelling mark whatever accent is chosen, and so that no view holds a colour of its own. macOS draws a dotted line under a misspelled word; GPUI draws solid or wavy lines only, so the mark is wavy.
- Milestone 2 built the edit view on 19 December 2026 and added what the mockup does not show: the field that names a folder (section 7.1), the chip that follows a dragged note (section 8) and the Editor pane in Settings (section 7.10). One thing was taken away: the rounded corners of fenced code in the edit view (section 6.3). The misspelling underline was built as specified.
- The first thing built for conflicts and failures, on 19 December 2026, was the strip section 7.9 described: plain text and text buttons on the accent wash. It read as a stripe of the accent, did not say how serious it was, and made every message one sentence. It was replaced the same day by callouts (section 7.11), with the four usual statuses and colours fixed from the accent table.
- Milestone 3 built the read view on 19 December 2026 on GPUI Kit's text view. It added what the mockup does not show: headings below the second level (section 6.2), the enlarged diagram and its scrim (sections 5.2 and 7.7), and what a missing image and a broken diagram look like. It gave up, to what the Kit and GPUI allow: the size and tick colour of the checkbox (section 7.5), the strength and offset of the link underline, the title's letter spacing (section 6.2) and the system font in diagram labels (section 7.7).
- Milestone 5 built the palette, search and find on 19 December 2026 (sections 7.2 and 7.9). It added what the mockup and this document did not show: the search field's second state, the find bar, the list of notes after `[[`, and two derived colours, the panel shadow and the current match (section 5.2). It gave up the capture panel's tint over blur for the palette, which is solid, because GPUI cannot blur behind an element.
- Milestone 6 built images and export on 19 December 2026. It added what the mockup and this document did not show: the image address bar (section 7.9), the ring on the sheet while image files are dragged over it (section 8), the Exports group in Settings (section 7.10), a callout button that shows a file in Finder and the first uses of the success status (section 7.11), and the detail of an exported page (section 11). A PDF's paper colour reaches the edges of the page only because the app paints it there after WebKit has printed the page; WebKit leaves the margins white.
- Milestone 7 built AI access on 19 December 2026 and specified its pane in Settings as built (section 7.10). It added three things the Settings window did not have: the ring and dot that mark one choice of several, a box of monospaced text for a snippet or a command, and a change that is shown under its row and waits for a second press. The first build showed the whole of an assistant's configuration file as it would be after the change, in a box that scrolled inside the scrolling pane; it was cut down to the one entry being added. The names of notes in the list of changes were kept neutral, where a link elsewhere is in the accent, because Settings has no accent in it.
- The Settings window was specified on 19 December 2026 (section 7.10), when its first two panes were built in milestone 1. Until then it was one row in section 7.9. The light and dark choices under "Follow the system" were first stacked, which pushed the swatch row below the fold of a 520-point window, so they were put side by side.
- The glass was 64% of the panel colour until 19 December 2026. Tried on screen at 80%, the choice was 70% as the default, with the value made a setting from 50% to 100% (the plan, decision 25). The mockup was changed to 70% to match. The Settings window grew from 520 to 620 points tall to hold the Window group without scrolling.
- The sidebar calendar was first drawn on 19 December 2026 at the top of the sidebar with a chevron beside the month, then as a Calendar row under Today. On 20 December the user moved it to the foot of the sidebar and asked for a Settings row under it (sections 7.1 and 7.12), which gave the sidebar a fixed foot it did not have.
- Milestone 8 built the window features on 20 December 2026: the foot of the sidebar with its calendar (sections 7.1 and 7.12), resizing and collapsing (section 3), the pinned group (section 7.2), a folder being dragged and a note still in the cloud (section 8). It added what the mockup and this document did not show: the two labels of the pinned group, which were drawn in the mockup by the session that built them and have still to be seen by the user; what a folder row and the "Folders" label do under a dragged folder; the size of the cloud and the line on the sheet while a note downloads; and where the note list and the week strip start when the sidebar is hidden, so that neither is under the traffic lights. It gave up the letter spacing of the calendar's weekday letters, which GPUI 0.3.0 does not have.
- On 22 December 2026 the calendar left the foot of the sidebar for a popover under the Today row (section 7.12), with slightly larger days, and the mockup was changed to match. On 26 December it was removed, and the chevron opens the daily calendar.
- Milestone 8 built the settings and themes on 20 December 2026. It added what this document did not have: three settings for a note's text (section 6.1), a General pane and a "Your own themes" group in Settings (section 7.10), and the thirteen bundled themes as files held to the table in section 5.6. With fifteen themes the picker's light and dark choices went back to being one above the other, as they first were, and the pane scrolls. All fifteen were looked at in every window; how each reads over a real desktop through the glass has not been seen, and Solarized Dark and One Dark are the two to look at first.
- Milestone 8 built the polish on 20 December 2026: Increase Contrast (section 10), the slide of the switch, the cross-fade and the drawn tick (section 9), and a role, a label and a state for every control (section 10). The type was compared with section 6 and agrees, but for letter spacing, which GPUI cannot draw. Nothing new was drawn that the mockup does not show. The menus are macOS's own and are specified by the plan's section 3.9, not here.
- Milestone 9 built the inline style on 20 December 2026 (section 6.3) and its row in Settings (section 7.10), and, at the user's asking while it was built, the link popover and the formatting bar, the code title bar in both views (section 7.6) and Save on a diagram and on an image (section 7.7). Checking it added what this document had not said: text that no drawn block covers is always shown as written, the view keeps room above a selection for the bar, the popover is not replaced by another link on the way to it, the list after `[[` is offered only for what is typed, and the caret does not blink. Opening at login gained a caption for a copy that macOS runs from a temporary place (section 7.10).
- The inline style and the read view were made to match on 20 December 2026, at the user's asking (section 6.3): front matter is drawn as the read view's code block in both, a footnote is drawn as the read view's footnote where it is written, the note ends with the same space, the inline view has the read view's scroll bar, and `⌘E` keeps the text at the top of the view.
- Tags were added on 20 December 2026, at the user's asking (the plan, decision 31; section 7.13). They were drawn in the mockup first: a chip in each view, a Tags list under the folders, and the note list for a tag. The chip was kept to neutral colours so that the accent's list in section 5.5 did not grow.
- Before the first release, the same day, the user asked for tags in front matter to be drawn as chips, as they had first chosen ("Fix it first"). Front matter stopped being drawn as a code block in the read view and the inline style (sections 6.2, 6.3 and 7.13); a row of its tags stands in its place. A click on a chip in the inline style, which had put the caret in it, was made to list the tag's notes as section 7.13 says.
- The mark and the app icon were chosen on 19 December 2026 (section 14). Four directions were drawn first: Sheet, the window as a pane of glass with the sheet on it; Full stop, a serif R and the stop from the name; Today, the week strip; and Extension, `.md` on an ink blue tile. The choice was Sheet, and a second round brought two things across from Extension: its blue tile and its letters. The drafts were deleted from `assets/brand/concepts/` on 26 December 2026, at the user's request, and are in the git history. What was said of each is in `mockups/logo-concepts.html` and `mockups/logo-concepts-round-2.html`.
- On 20 December 2026, with 0.0.1 installed, the user saw the icon in the Dock and found that it did not work: it was too busy at small sizes, its ink blue tile disappeared into a blue desktop and Dock, and it was a picture of the window rather than an idea. They asked for a rethink rather than a revisit of the first round: its choice, in their words, had been "the best of a bad bunch". Four new directions were drawn from scratch and are kept in `mockups/icon-rethink.html`: a red pilcrow on paper, a white hash on ochre, a cloth notebook with a ribbon on paper, and a brass pen nib on black. The choice was the notebook (section 14). The user then asked for it in each of the seven accents and for the icon to follow the accent setting; the running app's Dock icon does. The bundle's icon was first forest; asked whether it should be ink blue, the default accent, the user chose graphite (section 14.3). The window, the sheet, the week strip and the `.md` letters left the mark and the icon. The mark was first the notebook solid, scaled down to the menu bar, where it was a narrow slab with a hairline for the band; seen there, the user said it needed "ALOT of work". Four versions drawn for 18 points were put to them, in `mockups/menu-bar-mark.html`, and the choice was the outline with the band and the ribbon (section 14.2).
- On 22 December 2026 the user asked for the app to feel like a finished native macOS app, and agreed to a first pass that changed this document. `muted` in the Paper themes went from `#a0968a` to `#6d655a` and from `#7a7168` to `#978e83`, so that dates and counts reach 4.5:1 on the sheet and on the solid panel colour, and secondary text went from 64% to 76% of `fg` in every theme so that the two stay apart. A single blank line between blocks closed up (section 6.2). The Todo page's summary and Show completed moved into the header (sections 7.3 and 7.14). Tooltips (section 7.16), keyboard focus in the columns and the look of a window that is not in front (section 8) were added. The mockup's colours were changed to match.
- The second pass, the same day, added the sort button and the orders, several notes selected at once, the title typed in the row, the path whose folders can be clicked and the button for the note's menu (sections 7.2 and 7.3). While it was being built the user asked for the daily notes to be kept in date order and then for month dividers in that list. The mockup shows none of these.
- The third pass, the same day, added the Share button (section 7.3) and notes in windows of their own (section 3), which changed the fourth principle from "One window" to one main window. The user had agreed to separate windows as part of that pass.
- The Explore page (section 7.22), the same day. The user was shown three mockups of ways to see the links between notes and chose the constellation. The zoom, the folders that filter and the small version in note info came from their using it as it was built. The mockup in this folder shows the small version and not the page. On 26 December 2026 the user asked for something more graphical. Three were drawn and they chose the atlas, first as islands, which they found too literal, then as a ground of colour and contour lines in the colours of russ.md's headers, with its movement (sections 5.7 and 7.22).
- On 25 December 2026 the user showed Bear's window and asked for "two glass for the side bars" and its less cluttered layout, was shown [a drawing](mockups/window-chrome.html), and answered: "Build all of it", with "Two glass tones, new list header, Settings at the top, one sheet menu" (the plan, decision 55; sections 3, 4, 5.2, 7.1, 7.2 and 7.3). The drawing first had the sidebar darker than `panel`. That took Paper Light's `muted` text to 4.0:1 on it, under the 4.5:1 it is held to, so the sidebar kept `panel` and the rest of the glass was made lighter instead.
- On 25 December 2026 the user asked for a section for saved web links, was shown [a drawing](mockups/links.html) and chose collections in the sidebar and a click that opens the page (the plan, decision 56; section 7.25). While it was being written down they asked for collections that can be made, for a setting for where they go, and for that to begin with the top of the page.
- On 25 December 2026 the user asked for part 22b to be drawn, was shown [a drawing](mockups/file-search.html) of search in PDFs and pictures, and chose each file named once with its lines under it, over the icon, the words and the file's name on one line. They agreed the two things the drawing added: "so far" while files are being read, and "Files read" in Settings (sections 5.5, 7.9 and 7.10).

## 14. Mark and app icon

Added on 19 December 2026, after the sections above were numbered, which is why it follows the history. The first mark and icon, the window and its sheet on an ink blue tile, were replaced on 20 December 2026 by the notebook described here (section 13). The artwork is in `assets/brand/` and is shown in [`mockups/brand.html`](mockups/brand.html); the directions it was chosen from are in [`mockups/icon-rethink.html`](mockups/icon-rethink.html), and the menu bar versions of the mark in [`mockups/menu-bar-mark.html`](mockups/menu-bar-mark.html).

### 14.1 The idea

The icon is a cloth-bound notebook, closed, with an elastic band down its fore-edge and a ribbon marking today's page, on a tile of paper. The daily note is the centre of the app, and the ribbon is the day it opens on. It is an object rather than a picture of the window. At 16 points it is still a coloured book on a light tile, and the paper tile stands out on a blue desktop and Dock, where the first icon disappeared.

The mark is the same notebook as an outline, in one colour, drawn for the menu bar.

### 14.2 The mark

- One colour, always `fg`: `#26221e` on a light ground and `#ebe5dd` on a dark one. It is never drawn in the accent, in a tint or with an effect.
- The notebook is an outline with rounded corners, the band a solid line down its right side and the ribbon hanging from its foot with a notch cut in the end. It is not redrawn, stretched, rotated or mirrored.
- It was drawn for the menu bar, at 18 points on a half-point grid, so that every edge falls on a pixel of a Retina display: the outline 1.5 points thick, the band 1.5 points wide. That is also its smallest size. Larger, it is the same drawing scaled.
- In its file it fills the height of its square, as a menu bar icon does. Set anywhere else, keep clear space of one eighth of its height on every side.
- The menu bar icon is the mark at 18 points, drawn by the app from `assets/brand/mark.svg` as a template image, so that macOS colours it for the menu bar.
- The Pro wordmark (03A) pairs the outlined name Russ with a blue notebook carrying .MD in white. The web header and footer follow the page foreground. The About window uses the theme foreground and accent under a separate Graphite notebook.

### 14.3 The app icon

The Pro icon (B) tilts the closed book seven degrees left. A light page edge, an elastic band and a red ribbon remain visible across all seven accents. The white lettering matches the small book in the wordmark. The Graphite cover is lighter on a dark tile to preserve its outline.

The bundle and the running app use Graphite by default. An explicit accent in Settings changes the running Dock icon. AppKit draws the corresponding SVG in the Mac’s appearance. Finder continues to show Graphite.

### 14.4 Artwork

See the [artwork guide](../../assets/brand/README.md) for wordmarks, banners and standalone notebooks, the [icon sources](../../assets/brand/icon/README.md) for tile sizes, colours and build instructions and the [brand sheet](mockups/brand.html) for both appearances. The bundle uses `packaging/AppIcon.icns` as recorded in decision 44.

## Interface refresh

These entries supersede the earlier measurements and treatments where they differ.

- 23b. The document fills its column with a hairline at the leading edge. Day arrows flank the calendar button on an open note. Keep its full date for empty days. Show the filename when the list is hidden. Use the chosen accent for ordinary folders, All notes and Inbox, and the theme’s red, forest, petrol and plum for Today, Todo, Links and Explore respectively. Preserve custom folder colours and neutral inactive windows.

- 23c. Search sits below the title and compose button. A single-line snippet leaves space for the parent folder and date. Date order groups unpinned notes by Today, Yesterday, the rest of the previous seven days and earlier months. Name order has no date groups.

- 23d. Keep the eleven Settings panes. Source follows the window by default with optional Pro Light or Dark.

- 23e. Source uses 14 pt system monospace by default, 1.6 line height and a narrow gutter. Columns count Unicode scalar values from one.

- 23f. Use 30, 20 and 17 point headings scaled with note size. Leave 26 points above second-level headings.

- 23g. Retain the original selection even when off screen. Typing edits there. Active plain paragraphs up to 8 KiB use parser offsets. Composition and complex blocks retain full source. Selections did until decision 91.

- 23h. Use the system font for Todo groups and both calendars. The compact list shows seven unscheduled items before expansion.

- 23i. Use a 64 point saved link row, with the system title measured in the same font as it is drawn. Retain the Explore typography and layout.

- 23j. Shared labelled buttons have a fine outline, 13 point labels and 7 point corners. Keep disabled actions muted.

- 23k. In a note that begins with a level-one heading, start the caret after its marker in both editors. Keep the selection across view switches.
