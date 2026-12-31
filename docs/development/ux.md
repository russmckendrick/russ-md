# How Russ.MD behaves

This guide says where things go in Russ.MD, which icon and words they have, and how they react, in the app and in the version that runs in a terminal. Read it before you add or move a button, menu, panel, page or key, so that you get the answer the last person got.

[design.md](design.md) owns how things look: colours, sizes, type and components. This guide names its sections and does not repeat them. The decisions in section 2 of [plan.md](plan.md) are recorded here and not reopened. Most of these rules are what most of the app does already. One marked **(proposed)** has not been agreed by the user. The app was made to follow each of them on 27 December 2026, so that it does things one way: follow it in new work, and ask before making it a rule or undoing it to fit it.

Find what you are adding in section 2, its icon in 3, its reactions in 4 to 7 and its words in 8. If no rule covers it, do what the nearest thing in the app does, and add the rule here in the same commit.

## 1. Before a change is done

- [ ] **It is in the app and in the terminal version.** The two have the same features (section 11). A change to one is not done until the other has it, in the same piece of work, or section 11 lists it as something a terminal cannot do.
- [ ] It is a named action, and the palette, the menus, the button and the key all send that one action.
- [ ] It is where section 2 says, in the order section 2 gives.
- [ ] Its icon has that meaning in section 3, and no other icon in the app has it.
- [ ] It comes from the shared helpers in section 4, so it has a hover, a pressed and, where they apply, a selected and an unavailable state.
- [ ] It works from the keyboard. `esc` steps back out of it, and the keyboard goes back to where it was.
- [ ] A button that acts on selected text keeps the selection. A page or a list says something when it is empty, is loading or has failed.
- [ ] It has the same name in the menu, the palette, the tooltip, the terminal version and the user's guide.
- [ ] Its words are in the language file and not in the code (section 8).
- [ ] It has a role and a spoken label. It has been looked at in a light and a dark theme, and with Reduce Motion on.
- [ ] A new key is in [keyboard-shortcuts.md](../guide/keyboard-shortcuts.md), and one of the terminal version in [from-a-terminal.md](../guide/from-a-terminal.md) and behind its `?`.

## 2. Where things go

### A command

Add it to each of these that applies, from the top.

1. **The command palette** (`⌘K`) has every command that can be used without pointing at something. The name is complete, because no menu title is above it: "Keep This Search…". A command that cannot be used now is left out, not greyed.
2. **The menu bar** has every command about the window, a note or the text. One that cannot be used now is greyed. One that shows or hides something is named for what it would do next: Hide Sidebar, then Show Sidebar. The Go menu has every place in the sidebar, in the sidebar's order (proposed).
3. **The context menu** of a thing has what can be done to it. Nothing is only there, because not everyone right-clicks.
4. **A button** is for what is used often, or what nobody would think to look for.
5. **Settings** has choices that stay chosen, and never the only way to do something once. A choice that is on a page as well, such as cards or a list, is the same setting in both.

### The window

| Place | What it has, in order |
|-------|------------------------|
| Top of the sidebar | The Settings button at the right, and nothing else |
| Sidebar | Today, All notes, Inbox, Todo, Links, Explore. Then Folders (or Collections), and Searches and Tags once there are any. At the foot, the update row when there is one, then Trash. Folders leaves out `assets` and the templates' folder |
| Top of the note list | The name of the place, which opens the order menu, and New note at the right. The search box is under them. Before New note there is an eye where the list leaves something out: the empty ones in the daily notes, and the daily notes in All notes. In a folder, the Inbox and a tag, whose notes can be a board, the Board button is there. Todo and the Trash have a name without a menu, and the Trash has Empty in place of New note |
| Page header | See below |
| Above a note | Callouts, which are about that note only. What is about the app is a notification or an alert (design [7.15](design.md#715-notifications-alerts-and-the-update-row)) |
| Page | The content. What can be pressed for the whole page is in the header, not in a second bar |
| Foot of a note | Facts, such as where the caret is. Nothing there can be pressed |

### The page header

`Workspace::top_bar` and `Workspace::column_controls` draw it on every page. The order is fixed (design [7.3](design.md#73-note-header), decision 80). The first three groups are at the left and the rest at the right.

| | Columns | What moves about | Words | What it leaves out | How it is shown | Its own |
|---|---|---|---|---|---|---|
| Note | Sidebar, list | | Its path | | Source, Inline, Read | ⋯ |
| Daily note | Sidebar, list | `‹` calendar `›` | | | Source, Inline, Read | ⋯ |
| Daily calendar | Sidebar, list | `‹` Today `›`, Month or Week | Days written in | | | |
| Todo | Sidebar, list | On its calendar, as above | Which ones and their menu, how many | Show completed | List, calendar, board | |
| A board of notes | Sidebar, list | | How many, or how many are selected | | | |
| Links | Sidebar | | Name and order menu, how many | Search | Size, then cards, list | `+` |
| Saved page | Sidebar | `‹` | Site, minutes | | Details | Open in Browser |
| Explore | Sidebar | The trail | How many | Clear the selection | `−` 100% `+` | |
| Trash | Sidebar, list | | When it was deleted | | | Put Back, Delete Now |
| Earlier version | Sidebar, list | | Which | | This change, Since then | Copy, Restore, close |

- A choice between views is one switch and not two buttons, with the view the app starts with first.
- A button for selected text goes at the left of the right-hand group, so that nothing else moves when it appears.
- Below 620 points (`compact`) words go before controls do. A control that still has no room goes on the page, between its title and what is under it, as the choice of todos does on a narrow calendar, and is never left out.
- **What a page is kept to** is always in sight, by its name: a folder, a tag, what is searched for. What is added while it would be left out is added all the same, and the app says where it went.

### The menu of a thing

In this order, with a line between the groups and without what does not apply. `⋯` in the header is the same menu with group 4 added.

1. Open it, or begin something in it: Open in New Window, New Note, New Folder, Add a Link…
2. Its name and its place: Pin Note, Rename, Duplicate, Customise…, Move To ▸, Merge Into…, Tags ▸, and Status ▸ where the notes are a board
3. Take it elsewhere: Share…, Explore Links, Link Mentions…, Copy Link, the Finder
4. Show Note Info, Show Earlier Versions, then the exports and Print…, in the File menu's order
5. Deselect
6. Move to Trash, always last and always alone

The menu of the text has what can be done to the word first, then Table, then Cut to Paste with Formatting, Select All, and last what takes the selected text elsewhere: Move to New Note…, which is not there while nothing is selected.

A todo's menu is its own: Mark as Done and Open Note, then Status ▸, then its day and Repeat ▸. It is the same in the list, on the calendar and on the board.

A column of the board of notes has Move Left, Move Right and Remove Column. Remove is there only for one with no notes in it, so that nothing in a note changes by it.

What can be dragged into something has Move To in its menu, and a todo has Status, as a note on a board has. The empty space below a set of rows has the menu for making a new one.

### Settings

- A pane is for one part of the app, and has its icon and its name. The panes and their order are in design [7.10](design.md#710-settings-window).
- A new setting goes with what it is about. General is for the app as a whole.
- A row is a name, a line that says what it does, and one control at the right.
- Everything applies at once, and there is no Save button. A name that is typed applies with `↩` or on leaving the field.
- **Templates are managed in Settings and nowhere else** (decision 94): made, renamed, copied, deleted, and given a use. Their folder is not in the sidebar or in Move To, and they are not in All notes. Search and the palette find them. Where a template is chosen there is Manage Templates…, which opens the pane, and so does the path over an open one. Making one from there, Save as Template and the bar over an open template stay, because they are about the note in hand.
- **What the app brings with it is listed with the user's own** and says that it is ready-made. It is a file only once it is changed. Nothing of the user's is written over, and what was removed does not come back until Put Back is pressed.

## 3. One icon, one meaning

The icons are the `Icon` enum in `crates/app/src/assets.rs`. If the meaning is here, use that icon. If it is not, add the icon and a row. An icon with a second meaning is a mistake even when it looks right.

| Icon | Means | Used |
|------|-------|------|
| `Calendar` | A day, or a view of days | Today, the way to the daily calendar, Todo as a calendar, giving a due day |
| `Notes` | A note | All notes, a note in the palette, the sheet about what names a note |
| `Inbox` | Not filed yet | Inbox, Unsorted links |
| `Folder`, `Tag` | A folder, a tag | The sidebar, where a note is, the sheets about them |
| `Todo`, `Links`, `Explore` | Todos, saved web pages, the map | Their rows and Settings panes, a saved page in results |
| `Trash` | Throwing away | The Trash row, and the buttons that throw something away |
| `Search` | Finding | Every search field, a kept search |
| `Keep`, `Kept` | Keep this search, it is kept | The search field |
| `Compose` | A new note | The top of the note list only |
| `Plus` | Add one of what it is beside | A link, a collection, a template, a todo on a day |
| `Template` | A template | Its Settings pane, and wherever templates are offered |
| `Settings`, `Keyboard` | Settings, keys | The Settings button and two panes |
| `More` | The menu of what it is on | The end of the note header, a template in Settings |
| `ChevronDown` | Opens a menu, or a part that is open | Pop-up buttons, headings that close |
| `ChevronRight` | A part that is closed, the next one, or a command | Headings, arrows, the palette |
| `ChevronLeft` | The one before, or the way back | Arrows, a saved page, a version |
| `Close` | Puts away what it is on, and loses nothing | Panels, bars, callouts, a tag on a link |
| `Sidebar`, `NoteList` | Shows or hides that column | The page header only |
| `Grid`, `Rows` | As cards, as a list | Links, Todo |
| `Board` | As a board, with a column for each status | Todo, and the top of the note list, where it has the selection tint while it is on |
| `Info` | More about this | A link's details, a callout |
| `Success`, `Warning`, `Error` | How something went | Callouts, a failed update, dead links |
| `History`, `Compare`, `Spark` | An earlier version, two side by side, done by an AI assistant | Note info, a comparison |
| `Update`, `Cloud`, `Repeat` | A new version of the app, a note not on this Mac yet, a todo that comes round again | Its row |
| `Read`, `Copy` | Read it here, copy its address | A saved link |
| `Eye` | Shows what a list leaves out, and leaves it out again. It has the selection tint while it is on | The top of the note list: the empty daily notes in theirs, the daily notes in All notes |
| `Highlight`, `Image`, `Play` | Mark text, a picture, a film | Formatting bars, the image bar, a film in a note |
| `Bulleted`, `Numbered`, `Quote` | A list, a numbered list, a quotation | The formatting bar |

- Callouts written in notes, kinds of files and the icons a user gives a folder are sets of their own (design [7.17](design.md#717-callouts-in-a-note), [7.19](design.md#719-files-in-a-note), [7.20](design.md#720-a-folders-icon-and-description)) and are never used for controls.
- Do not write a glyph such as `›`, `⌄` or `×` where an icon exists.
- Colour says what an icon belongs to, never what it does. Only the rows at the top of the sidebar, folders and collections have a colour, and the user can change it. Design [5.5](design.md#55-where-the-accent-may-appear) lists where the accent may be.

## 4. How things react

Use the helper, which has the states of design [8](design.md#8-states), and do not build the element again.

| For | Use |
|-----|-----|
| An icon button | `list_header::button` |
| A button with words | `info::past::button` in a header, `settings_window::button` or `button_labelled` in Settings and sheets |
| A switch | `view_choice` for two icons, `segment_label` or `segment_shape` for words |
| Arrows of a calendar, Month and Week | `month::span_steps`, `month::span_choice` |
| A menu, a tooltip | `menus::show` with `Entry`, and `tip::keyed`, `keyed_in`, `plain` or `words`. `tip::with_key` where the key is a field's own, such as `esc`: a key is never typed into the words |

- **Hover** is on everything that can be clicked, and on nothing that cannot. **Pressed** is on every button and segment, and is not the same tint as hover.
- **Selected** is neutral in the sidebar and has the accent's tint for a note. **The ring** is only for the keyboard, once it is used. A click never draws one.
- **What is only there to be read,** such as the fields of a note's front matter, has no hover, no hand and no control. In Inline a click on it shows the text it is made from, as a click on any block does.
- **Unavailable** things stay where they were, so that nothing moves, and have no hover.
- **The page never moves under the pointer.** What brings a line to a place, such as Typewriter Scrolling, does so for a key or a command and not for a click, a drag or the wheel.
- **What changes by itself is one step to undo.** A text replacement, a list that goes on and a card made of an address are each taken back by one `⌘Z`, to what was typed, and are not made again by it. Nothing but what the user has set, or asked for, changes a word.
- **What steps back is still there.** A paragraph that is dimmed while another is written can be read, clicked and selected as before, and is at full strength once the note does not have the keyboard.
- **What shows only under the pointer** keeps its room while it is hidden, and can be done some other way too.
- **The pointer** is a hand over what goes somewhere: a link, a card, a day, a todo's words, a file. It is an arrow over buttons, switches, rows and pop-ups, as in macOS (proposed).
- **A tooltip** is on every button without words. It repeats the spoken label, in sentence case, and never has something that is nowhere else (design [7.16](design.md#716-tooltips)). The key follows by itself from the binding: never write it in the words. If the key is bound in a context other than `Workspace`, use `tip::keyed_in` with that context, or no key is shown. A row has one only when its words are cut off or it has a description.

| | Does |
|---|------|
| Click | Opens a row or a card. In the note list it also selects it. A note opened from its board has the page, and `esc` goes back to the board |
| Click on what is open or chosen | Nothing, except that a filter is let go, such as a folder on the map |
| Click below the last row or on empty ground | Selects nothing |
| Double click on a note | Opens it in its own window |
| `⌘` click, `⇧` click | Adds one to the selection, extends it. On a board of notes one can be selected that way without being opened |
| Right click | The menu of what is under the pointer, or of the whole selection if it is in that. It opens and selects nothing |
| A click on a todo's words | Goes to its line in its note, from the Todo page, its calendar, its board and the daily calendar. Its box ticks it, its day opens the days, and its menu is the same everywhere on that page |
| Drag | Carries the thing, or the whole selection. A todo of the board or the calendar and a note of a board go as their card, and its old place is dimmed; several go as a card with how many they are; a row of a list goes as its name. What could take it is tinted and ringed, and what is carried does not hide which one that is. On Trash, it is deleted |

A key or a button that shows something hides it when it is used again: `⌘K`, `⌘\`, `⇧⌘\`, `⇧⌘I`, `⌘E` and the system-wide shortcuts. One that goes to a place does nothing more when you are there.

## 5. Keys

One column has the keyboard: the sidebar, the note list or the page. A click gives it to that column, `⌥⌘1`, `⌥⌘2` and `⌥⌘3` do, and so do `tab` and `⇧tab` while nothing is being typed.

**`esc` steps back, once each time, from the innermost thing outwards.** It never goes forward, never loses what was written in a note, and never deletes. The first of these that applies is what it does:

1. A menu, or a list that is offered while typing, closes. The text stays.
2. A sheet, the palette or a diagram at full size closes. Nothing in it is saved.
3. A name being typed goes back to what it was. A search field is cleared and closes, and the list is of the place it was begun from.
4. The find bar or the image bar closes.
5. A side panel goes back one step and then closes: a version, the list of versions, no panel.
6. A selection gets smaller: several notes, one, none; a note on the map, then the whole map.
7. The page goes back to where it came from: a comparison to its note, a saved page to Links, a day to the daily calendar.

After that it does nothing. The windows for one task (the capture panel, About, Import) close with it. The main window, Settings and a note's own window close with `⌘W`.

| Key | Does |
|-----|------|
| `↩` | Opens the chosen row, starts a day that has no note, presses the last button of a sheet. Where a field takes several lines, that is `⌘↩` |
| `space` | Shows or reads on without leaving: a link's details, the next screen of a page |
| `tab`, `⇧tab` | The next column and the one before. In a sheet the next field, never out of the sheet. In text, indents |
| `↑` `↓` | The next row. With `⌥`, or `home` and `end`, the first and the last |
| `←` `→` | Closes and opens a folder or a tag, then changes column. In a panel with tabs, the next tab |
| Letters | In the note list, go to the first title that begins with them |
| `⌘⌫` | Move to Trash, but not while typing |
| `⌘Z`, `⇧⌘Z` | The typing where the caret is. In a column and on the Todo page, the last thing done to a note, a folder or a todo |
| `⌘F`, `⌘N` | Find in, and add one to, what the page has: a note, or on Links the links |

A new key also has a menu item or a palette command, which shows it. Do not use a letter alone, except on a page with nothing to type in (Explore, Links), and do not take a key that macOS has a meaning for.

**`⌘V` pastes the words and `⌥⇧⌘V` pastes them with their formatting.** The user chose this on 31 December 2026. In Apple's own apps that key does the opposite, so wherever the guide names it, it says what it does here. It is the one exception to the rule above.

## 6. Panels, sheets and menus

| Kind | For | Closes with | Changes apply |
|------|-----|-------------|---------------|
| Menu, at the pointer | A choice from a few | A choice, `esc`, a click elsewhere | At once |
| Bar, over the page beside what it is about | Finding, a picture, selected text | `esc`, its cross, or when what it is about goes | At once |
| Side panel, at the right | Looking beside the page: note info, a link's details | `esc`, its cross, the key that opened it | At once |
| Sheet, over a dimmed window | Something with more than one part to fill in | Cancel, `esc`, its button | With its button |
| Palette | Going somewhere, running a command | A choice, `esc`, a click outside | At once |
| Alert, macOS's own | The answer to something just asked for, and what cannot be undone | Its buttons | With its button |
| Callout, above the note | What happened to this note, and what can be done | Its cross, its button | |

- **A name alone is changed in place,** in its row. `↩` or a click elsewhere keeps it, `esc` does not.
- **A click outside a sheet** closes it while nothing in it has been changed. When something has, the sheet stays, so that a slip loses nothing.
- **The keyboard** goes to the first field when a sheet or a bar opens, and back to what had it when it closes (`back_to`). A change that `⌘Z` takes back puts it in the sidebar, where that key does so.
- **The buttons of a sheet** are at the right: Cancel, then a verb that says what will happen. Never OK, and no key written on a button (proposed).
- **What can be undone does not ask.** Moving, renaming and Move to Trash happen at once. What cannot be undone asks first and says what will go: Empty Trash, Delete Now, Clear History.
- **What is changed in many places at once is shown first,** each place on its own line under the note it is in, as when a tag is renamed. Where a place may be something else, each line has a tick, all of them ticked to begin with: `↑` `↓` choose a line, `space` ticks it or clears it, and `⌘A` (`a` in a terminal) does so for them all. The verb on the button says how many are ticked: Link 4 Mentions. Nothing is changed that was not shown.
- **Choosing from many** is a sheet with a search field at the top and the choices under it, where the arrows move and `↩` chooses, as in the palette, the folder panel and the templates (`⌥⌘N`). What is done to one of the choices is in its own menu there. Templates have that in Settings (section 2), and Manage Templates… at the foot goes there.
- **Where choosing one changes notes at once,** as when a note is merged into another, the sheet says what will happen under the choices, and what will be left behind. Nothing is chosen until something is typed or an arrow is pressed, so that `↩` alone does nothing.
- **What a kind of note needs while it is written** is in a bar over the note for as long as it is open, as on a template: what it is, at the left, and what can be done, at the right. It is not a callout, which is about something that happened.

**The box that another app's Share menu opens** (`crates/share`) is a sheet of that app's, not of ours, so it is made of macOS's own controls and colours, laid out as the app's own box for a link. The rules above hold in it: Cancel, then the verbs, at the right; `⌘↩` for the last, because the field takes several lines; `esc` closes it with nothing done; and what was shared is shown before anything is added. Words can be changed there. A web page is a card, and the field is for a note about it. One whose address is on a line of its own in shared words is a card too, as it is in a capture.

## 7. Selected text

- A press anywhere clears selected text before the click is heard. A button that acts on it must be marked with GPUI Kit's `.keep_text_selection("…")`, or do its work on the press, as Inline's bar does. Without that, Highlight in a saved page did nothing until 27 December 2026.
- The same text is still selected afterwards, so that a second format can follow.
- An action has one name, key and icon in the Format menu, the bar and the palette. A bar has them in this order: Bold, Italic, Strikethrough, Highlight, Code and Link, which are for words, then Heading 1 to 3, Bulleted List, Numbered List, Todo and Quotation, which are for lines. What cannot be done where the selection is, as with lines in a table, is not on the bar.
- **What the selection already has is tinted,** and pressing it takes it off. A button that is on has the selection tint, as a chosen row has, and never the accent.
- **A format never changes how the text is shown.** What is selected in Inline stays formatted, so that what the button did can be seen. Markdown is shown for the caret, not for a selection.
- What applies only to selected text appears with the selection and goes with it. It never takes the keyboard, with one exception: the field for where a link goes, which is in the bar's place because the user asked to type there. `↩` or going elsewhere keeps it, `esc` leaves the link as it was, and the words stay selected. A picture's description is typed on its bar in the same way.
- **The formatting bar** is one bar, `workspace/format_bar`, in Source and in Inline. It comes when the selection is finished and not during the drag, sits above it, or under it at the top of a note so that it never covers what is selected, and goes on typing or with `esc`, which leaves the text selected. It is not there when nothing in the selection can be formatted.
- In a saved page the one thing to do is Highlight, and its button is in the header.

**Lists that are offered while typing** come after `/`, `[[`, `[[Note#`, `#`, `:`, `> [!`, `due:` and `status:`. They are all under the caret, or over it when there is no room. `↑` `↓` choose, `↩` or `⇥` takes one, a click does, and `esc` puts the list away and leaves what was typed. A list never takes the keyboard. **The grid for the size of a table** takes the place of the list after `/`, and is the same but for `←` and `→`, which it needs too: what is chosen from a list and needs one more answer is asked for there, and not in a sheet. What is new to put in a note goes in the list after `/` (`core::slash`) as well as in its menu, with the menu's name without "Insert".

**`↩` goes on with what is being written.** In a list it starts the next item, and in an empty one it ends the list. In a table it starts the next row, and in an empty last one it leaves the table. `⇧↩` is always a plain new line. A new kind of block that repeats itself does the same.

**Copying and pasting** (section 3.39 of the plan). What is copied where formatting is shown, in Inline, Read and a saved page, has its formatting for the apps that can take it. What is copied where markdown is shown is the markdown. Paste with Formatting is under Paste wherever Paste is, and does what Paste does where there is no formatting to be had or the text can only take words. A paste is one step for undo, and never waits for the web: what has to be fetched comes after the words.

**A space is a space.** A letter or a space that is typed goes where the caret is, and the caret stays after it. Only `⇥`, `↩` and the arrows move it on.

## 8. Words

- **The words are in one file,** `crates/core/lang/en-GB.toml`, for the app and the terminal version both. Use the words that are there before you write new ones: `[common]` has what is said in more than one place ([language.md](language.md)).
- **Commands and buttons have capitals,** as macOS's menus do: New Note, Move to Trash, Open in Browser. **Everything else is in sentence case:** places, headings, settings, tooltips, placeholders, messages (proposed, as the reading of "sentence case" in [AGENTS.md](../../AGENTS.md)).
- No full stop at the end of a label, a tooltip, a title or the line under a setting. An alert's text and a paragraph that stands by itself are sentences and have them.
- An ellipsis (`…`) means that something is still to be typed, chosen or confirmed: Rename Tag…, Export as PDF…, Clear History…. What is made and then named in place has none: New Folder, Rename.
- Keys are glyphs: `⌘ ⌥ ⌃ ⇧ ↩ ⌫`. Where we write them, `esc`, `space` and `tab` are words. In a tooltip GPUI Kit draws them.
- Counts are said in full, with the two forms of a counted text: "1 note", "12 notes". A failure says what did not happen and what can be done, not what the code was doing.

| Say | For | Not |
|-----|-----|-----|
| Todo | A line with a box in a note, and the page of them: Toggle Todo, Todos done | Task, To-do. The assistants' tools `list_tasks` and `set_task` keep their names, because connections that are set up use them |
| Completed, Mark as Done | A todo that is ticked, and ticking it | |
| Link, saved page | A web page kept in Links; the text of one, read here | Bookmark, which is the browser's |
| Move to Trash, Delete Now… | Deleting what can come back, deleting for good | Delete |
| Add a Link… | Saving a web page to Links, from anywhere | Save a Link, Add Link |
| Customise Folder…, Customise Collection… | The icon, colour and description of one | Icon and Description |
| Remove | Taking one thing off another, or a ready-made template off the list. It has no file to put in the Trash | Delete |
| Put Back | Bringing back what was deleted or removed: from the Trash, or the ready-made templates | Restore, which is for an earlier version |
| Ready-made | A template that comes with the app and has not been changed | Default, example |
| Manage Templates… | Settings → Templates, from wherever a template is chosen | Edit Templates |
| Open in Browser | Opening a web address | Open |
| Show in Finder | Showing a file in the Finder (proposed) | Reveal in Finder |
| Quick Capture | The capture panel | New Capture |
| Earlier version | A note as it was | Revision, backup |

## 9. Empty, loading and failed

- **A new note with nothing in it** offers templates in the middle of its sheet, and they go with the first letter typed. Nothing else is offered on a note.
- **Empty** is one line in `muted` in the middle that says what is not there, with the key that would begin something: "No note for Sunday 20 December 2026" and "↩ Start it". No picture. The one exception is the faint lines behind an empty sheet (design [7.9](design.md#79-other-surfaces)), which are for that sheet and nowhere else.
- **Empty daily notes** are left out of their list, and the eye that shows them is there only while there are any. One that is open, selected or pinned stays in the list, and so does today.
- **Nothing found** says so, and not in the words for an empty place. **No note selected** is not an error: the sheet has what its place has without a note: the calendar under Today, the page of Todo, Links or Explore, and otherwise the empty sheet.
- **Loading** is said where the thing will be, only when it lasts long enough to notice. What is shown already stays until the new thing is ready.
- **A failure** keeps what was typed. It is said where it happened, or in a callout above the note, or in an alert when it is the answer to something just asked for.
- What worked is not announced unless it cannot be seen. A file saved elsewhere gives a notification, and so does what another app's Share or Services menu added to today's note.

## 10. Motion and accessibility

- Motion says what has changed, and design [9](design.md#9-motion) has each one. Use `motion::moving`, `lasting` and `still`, which know about Reduce Motion. What opens fades in over 140 ms and closes at once, unless that section says otherwise. Only Explore and the empty sheet move by themselves.
- Everything that can be clicked has a role and a label (design [10](design.md#10-accessibility-and-system-settings)). The label says what others learn from the icon and its place: "Open the template Meeting", not "Meeting". A state is said with `aria_selected` or `aria_expanded`, not in the label.
- Nothing is told by colour alone. Nothing is only under the pointer, only a drag or only in a right click.

## 11. In a terminal

**The terminal version has the same features as the app.** The user asked for this to be a rule on 27 December 2026. What a user can do in one they can do in the other, with the same names, in the same order.

**Not everything is possible in a terminal.** What is not is in the first list at the end of this section, with the reason. Everything else is expected in both.

- Build both halves together. What a feature decides or writes goes in `core`, so that both use it, and each has only its own drawing and keys.
- "It is a terminal" is a reason only when a terminal cannot do the thing: no pointer to hover with, no system panel to choose a file in, no window to put a second one beside. That it is more work, or looks plainer there, is not one.
- Something left out is in one of the two lists at the end of this section, in the same commit, with the reason. Nothing is left out without being said.

Design [7.24](design.md#724-in-a-terminal) says how it looks, and the code is in `crates/cli/src/tui`. The settings are the app's, and either can change them.

| In the app | In a terminal |
|------------|---------------|
| Sidebar, note list, page | The same three. `b` and `v` show and hide the first two, `z` leaves the page alone |
| Icons | `●` Today, `≡` All notes, `↓` Inbox, `✓` Todo, `↗` Links, `⌫` Trash, `■` folder, `/` kept search, `▸` `▾` closed and open, `↻` repeats |
| Selected, and the ring | The same tint, and `▌` at the edge while the keyboard is there |
| Menu bar, palette | `:` lists every command by its name, with its key, and `?` lists every key |
| Context menu | `.` or a right click. The same words in the same order, beside what it is about, with the page not dimmed. What cannot be used now is there and `muted` |
| Button | A key, which the foot shows while it does something |
| Sheet, chooser (`⌘K`, `⌥⌘N`) | A box in the middle over a dimmed page: a line to type in, and the choices under it. What can be done besides choosing is at its foot |
| Bar over a selection, list at a `/` | The same two, by the text, with the page not dimmed |
| What finishes a link, a tag, a day, a status, a callout or an emoji while it is typed | The same list as at a `/`, by what is typed |
| Context menu of the text | `⌃O` or a right click while writing, in the app's order. The Format and Edit commands for the text, which have no menu bar to be in, are under Commands… there, or `:` |
| Find bar | At the top right of the note, from `⌃F`, with Replace with under it from `tab` |
| View menu's Use Typewriter Scrolling and Dim Other Paragraphs | Toggle Typewriter Scrolling and Toggle Dimming of Other Paragraphs, as in the palette, from `:` or the text's Commands…, and both are in Settings |
| Arrow beside a heading | `tab` goes to a heading as it does to a link, and `space`, `↩` or a second click folds it. `▸` is before one that is folded |
| Open panel for an image or a file | A line in the bar's place for its path. A file dropped on the terminal types its path there |
| Quick add, New Note | A line at the foot, where `tab` changes what it makes |
| Sheet with fields (Customise Folder…) | A box with a field to a line, its name at the left. `↑` and `↓` go from one to the next, `←` and `→` change one that is one of a few, `space` or its first letter lists what it can be, and `↩` saves the box |
| Collections, along the top of Links or in the place of Folders | Under Links in the sidebar, which `→` opens, with Unsorted after them and then Dead links while there are any. The list is too narrow for a row of them, and Folders stays where the arrows can reach it |
| The details beside a link, saved as they are typed | A box of fields from `i`, saved with `↩`. Its address, the day it was saved and why it is dead are over the fields |
| The reader, in the place of the cards | The saved page's text, under the link's card and note in the third column. `e` goes to it, as `⌘E` does, and asks for it if it is not saved |
| Selecting words with the pointer, and `⇧⌘H` | `=` puts a caret on a word of the saved page, `space` begins what is selected and `↩` highlights it. A drag selects too |
| Sort menu under the list's name | The same, from `S` or a click on the name, which has `▾` after it while there is an order to choose |
| The eye at the top of the note list | `c` in the list, which the foot shows while there is something for it to show. It is the key that shows the completed todos on Todo |
| `⌘` click, `⇧` click, `⌘A` in the note list | `x` selects the note that is chosen as well as the others, `⇧↑` and `⇧↓` or `K` and `J` extend, `⌃A` selects them all. Also `⌥` click, and `⇧` click where the terminal passes it on |
| Bookmark in the search field, and the sheet that names a search | `⌃S` while searching, and a line at the foot |
| Note info, at the bottom right of the sheet (`⇧⌘I`) | The same four tabs in the same place, from `i`. It is whole while the keyboard is in it and is its map alone when that is somewhere else, as the app's is with the pointer. `→` or `tab` from the note goes in, `tab` goes back to the note |
| The map beside the headings, and the picture of the links | Braille dots, four rows of the map to a cell, and lines joined as a table's are |
| A comparison on the sheet | In the place of the note, with note info out of the way of it until it is closed |
| Callout, an alert that only tells, a notification | At the foot for four seconds, or longer when it takes longer to read, in as many lines as it needs |
| Copy on a block of code, Save on an image | Copy at the right of the bar over the code. `tab` goes to it as it does to a link, and to a drawn image itself. The foot says which it is and `↩` does it |
| A diagram shown larger with a click, its Save, and the diagram that is selected in Inline with the bar over it | One page of its own over everything, from `↩` on the diagram or Edit Diagram: its parts in a list and the drawing beside them, with the chosen one outlined. In a terminal that draws no pictures its text is beside them. What the bar has is in the menu, `.`, in the same order |
| A field over a part of a diagram | A box with the words, all of them selected, so that typing replaces them. `↩` keeps them and `⌃J` breaks a line. So are Members and Attributes |
| A drag from one box of a diagram to another | The same in the drawing, and Join To in the menu, which lists the boxes. In a mind map it is Move Under |
| Source in the bar over a diagram, with the drawing under the text | Edit Source, or `e`: the note's text at the source with the drawing beside it, and over that why it cannot be drawn. It ends when the caret leaves the source, as in the app |
| Save to Links on the card of a page | `u` on a link or a card, which begins the line for a page to save with its address |
| The save panel | A line at the foot with the place and the name it begins with, which can be changed. A box asks before a file is replaced |
| An alert that asks | A box over a dimmed page that says what will go. Cancel is chosen first, so that `↩` alone deletes nothing |
| The calendar of the daily notes, on the sheet with no day chosen | The same place, the third column, with the list of the days beside it. `D` opens it from anywhere, and `esc` from a day's note goes to it |
| Todo as a calendar or a board, and the three buttons for it | The page, in the place of the list and the note, and `D` on Todo for the next of the three. The same words are over both, for the mouse. The todo that is gone to has the page until `esc` |
| The columns of the board, side by side and scrolled sideways | As many as fit, one if need be, and the arrows bring the others into view |
| A folder or a tag as a board, beside its list, and the button for it | The page to itself, and `B` for it or for the list and the note. List and Board are over it, for the mouse, and Show Notes as a Board is in the menu under the list's name. A note opened from it has the list beside it, and `esc` goes back |
| A column of notes dragged by its name | The same, or `↑` from the first card to the name and then `<` and `>`. `⌫` there removes an empty one, and `.` has its menu |
| New Column at the end of the board | `+`, or the same words at the top right. Its name is typed at the foot |
| Dragging a card to another column | `<` and `>`, or `⇧←` and `⇧→`, a drag, and Status in its menu |
| The menu of which todos are shown | `f` on Todo, the same key that keeps the map to a folder, and a click on its name |
| Month and Week, the arrows and Today over a calendar | The same words over it, for the mouse, and `w`, `[` and `]`, and `g` |
| "2 more" on a day, which goes to the week | The menu of everything on that day |
| `+` on a day | `↩` on the day. A line at the foot, with the day after what is typed |
| The todos with no day, in rows of what fits | One to a line, with their notes |
| A markdown file from outside the notes, in a window of its own | A page of its own over the notes, with the sheet alone and Add to Inbox at the right of the line with its name. `esc` goes back, and `q` quits. **Open Markdown File…** behind `:` asks for the path in a line at the foot, and one that is dropped on the terminal while nothing is typed is opened. What is for the notes says so and does nothing |
| The callout when something else has changed such a file | A box with the same two answers. `esc` puts it off: nothing is written until it is answered, and it is asked again at the next save |
| The window that imports, and the open panel before it | One box, over Settings too. It begins with a line for the path of the file, which one that is dropped on the terminal types. After that it has what the window has, with `space` for a switch and `↩` for the button. `esc` puts it away, and an import that is being written goes on and is told of at the foot |
| The map on the Explore page | The page, in the place of the list and the note, with Connections at its right. In a window too narrow for both, `tab` goes from one to the other. The ground is a colour behind the cells with its contour lines in braille dots, and a note is `●`, `•`, or `◉` when it is chosen |
| A pinch, `⌘` with two fingers, and a drag, on the map | `=`, `-` and `0`, the same three buttons over the map, the wheel, which zooms about the pointer, and a drag |
| The folders at the foot of the map | The same, for the mouse, and `f`, which lists them |
| Explore in the Links tab of note info | The same word, at the foot of the tab. The menu of a note has Explore Links |
| The Settings window, its panes at the left | `,`, in the place of the three columns. The same panes in the same order, and what is in the one that is chosen at the right. `→` or `↩` goes in, `esc` comes back and then closes it |
| A switch, a slider, swatches, a menu | The word and `━●`, or what is chosen between `‹` and `›`. `←` and `→` go through what it can be, `↩` lists it, and one that is the app's own says so: "70%, the default" |
| A field in Settings | Typed where it is. `↩` keeps it, and one that is refused stays there with the reason under its name |
| The templates in Settings as small pages, each with its `⋯` | A row for each, with what the app has under the name. `↩` opens it and `.` has the same menu |
| The calendar of what assistants changed | One day of it at a time, with the changes under it. `←` and `→` go to the day before and the one after that have any |
| Double click | Nothing. A second click on the chosen row goes to the note |
| Drag | A todo to another day of the calendar, to those with no day, or to another column of the board, and a note or a column of a board of notes. Words, while they are written or highlighted, the map of note info, and the map of Explore. Nothing else |

- Letters are commands wherever nothing is being typed. A capital is the same idea done another way: `n` a note and `N` one from a template, `e` write here and `E` in your own editor. `s` goes through the kept searches and `S` sorts: it is the one pair that is not alike.
- `esc` is as in section 5: a box or a line, then the search, then from the note to the list, and from a day's note to the calendar first. It never quits. `q` does, and so does `⌃C`, which first puts away what is being typed.
- `↩` opens or follows, `space` ticks or reads on, `tab` goes to the next link or box and then the next column, and the arrows or `h j k l` move.
- **What is done to a note** has the app's keys as near as a terminal has them: `r` Rename, `⌫` Move to Trash, `⌃Z` and `⌃Y` undo and redo. `⌫` deletes only from the list. In a note it goes back, as it did before, and there the menu deletes.
- **`#` is the tags of a note,** in a box that ticks those it has. Choosing one puts it on or takes it off and closes the box, as a menu does.
- **A name is changed at the foot,** with the old one there to be changed. `↩` keeps it and `esc` does not. A template's is changed in its row in Settings, as the other fields there are.
- **What is saved outside the notes begins in Downloads,** and after that in the folder of the last one in the same run, as in the app. A folder is as good as a name in it. Show Last Export in Finder, behind `:`, is the button of the app's notification.
- **A folder is named before it is made,** at the foot, as a note is. It is then the one that is chosen, with those it is in open.
- **A menu of a folder is about that folder,** wherever the page is: New Note there makes one in it.
- **Selected notes stay selected while the arrows move,** which they do not in the app, because `x` has no pointer to choose the next one with. The tint is on each that is selected and `▌` is on the one the keys are at. `esc` goes back to one. A command for one note says that it is.
- **On a saved link `e`, `i`, `r` and `#` are what they are for a note,** as near as a link has it: `e` reads its text, `i` opens its details, and `r` and `#` open them at the title and at the tags. A link is not written in as a note is.
- **A field of several lines breaks a line with `⌃J`,** since `↩` saves the box, or with `⌥↩` where the terminal tells the two apart. The foot says so while the field has the keyboard.
- **Highlighting goes on until `esc`,** so that one passage can follow another. What `↩` will do is at the foot: "highlight", or "remove the highlight" when the words are in one. The menu's first item is the same command.
- **How far a check of the links is stands in the place of the count,** as in the app, and so does what it found until another list is shown. Stop Checking Links is in the menu under the list's name and behind `:`.
- **What changes in many notes at once is seen first,** in a box with the lines before and after, as the app's sheet has them. The arrows scroll the lines and `↩` does it, with its words at the foot of the box: "Rename in 4 Notes". `r` on a tag in the sidebar opens it, because what the sidebar has chosen is what `r` is about there.
- **A note that leaves the list says where it went,** at the foot: "“Plan” is in the Trash. ⌃Z puts it back". Nothing else that worked is announced, but undo and redo say what they undid, since it may be out of sight, and what is saved outside the notes says where it is. The next note in the list is chosen.
- **In a menu,** the arrows pass over the lines and what cannot be used, `home` and `end` go to the first and the last, and a letter goes to the next thing that begins with it. `.` closes it again.
- A new command goes in `Command` (`tui/app/commands.rs`), so that its key, the menu and the list behind `:` have the same one.
- A click outside a box closes it, unless a new name has been typed in it, which would be lost. A click while a line is being typed does nothing, so that the line is not lost. Everything the mouse does has a key.
- `esc` in the list chooses nothing, as in the app, and in the sidebar it does nothing.
- A key that is a mark formats what is selected with that mark, since `⌃` has no letters to spare: `*` bold, `_` italic, `~` struck through, `=` highlighted, `` ` `` code, `[` a link, `#` the next level of heading and after the third none, `+` a bulleted list, `.` a numbered one, `-` a todo, `>` a quotation. The bar over the selection has them, and so does the foot. A digit is not a key there, because one is often typed over a selection.
- **The address of a link is typed in the bar's place,** as in the app, and not at the foot. With none typed the foot says "remove the link". So is the address of an image and the path of a file. One that cannot be had stays there to be put right, and the foot says why.
- **A list by the text opens while something is typed,** and not when the caret goes past it or something is deleted. `esc` leaves what was typed, and typing more of it does not bring the list back.
- **In a table `tab`, `⇧tab` and `↩` are the table's,** as in the app: the next cell, the one before and a new row. Anywhere else `tab` moves an item of a list in.
- **In the find bar `↩` and `↓` go on and `↑` goes back.** `tab` goes to Replace with, where `↩` replaces one and `⌃R` replaces all, as one thing to undo. A note that is read is opened to be written in for that. `esc` closes the bar and leaves what it was on selected. `⌃Z`, `⌃Y` and `⌃S` work from the bar, and a click in the text puts it away.
- **On a calendar** the arrows go by the day in a month, and `↓` under the last week goes on to what is under the days. In a week they go through everything there is. `tab` goes to the next thing on a day in both, and after the last to the next column. `↩` goes to what it is on, `esc` from something on a day goes to the day, and a todo has the keys it has in the list. What is cut short on a day is whole in the line over the days while the keys are on it.
- **On the board of todos** the arrows go from card to card and from column to column, and `tab` to the next card there is. `↩` goes to its line in its note, and `esc` from there back to the board. `<` and `>` put the todo in the column before or after, `⇧←` and `⇧→` do the same where the terminal passes them on, and the keys go with it. The rest are the keys that a todo has in the list.
- **On a board of notes** they are the same, and move every note that is selected. `x` or `space` selects, `⌃A` selects them all, `esc` lets go of them, `↩` opens the note and `⌫` puts it in the Trash. What a note has in the list it has there: `r`, `#`, `n` and its menu. What is done in a note, such as `e`, `i` or finding, opens it first.
- **On the page of a diagram** `↑`, `↓` and `tab` go through its parts, with the diagram itself first, and `←` and `→` to the nearest that way in the drawing. `↩` writes on a part, `a` adds one, `⌫` removes it, `e` is its source, `z` the drawing alone and `s` saves it. `esc` goes from a part to the whole and then back. Letters are commands there, where in the app they begin to write on the part. A part that Mermaid could not draw is refused with the app's words, and its box stays to be put right. Removing the whole diagram leaves the note open to be written in, where `⌃Z` puts it back.
- **On the map** the keys are the app's: the arrows go to the next note that way, `↩` chooses it and then opens it, `⌫` goes to the note before and `esc` steps out, from a note to every note and then to the whole map. `←` past the first note goes to the sidebar, and `→` past the last to what is beside the map, where `↑`, `↓` and `↩` follow a link. A note that is opened is over the map, and `esc` goes back to that.
- **`[` and `]` are the one before and the one after** of what is on the page: a day while a day's note is there, whether or not it has one, and a week or a month on a calendar. A day with no note says so, and `↩` starts it. Looking at one makes nothing.
- **In note info** the arrows are the app's: `←` and `→` another tab, `↑` and `↓` another section, link or change, `↩` opens it. `esc` puts the panel away and the keyboard goes back to where it was. A version has `r` Restore and `c` Copy, here and in the comparison, and the two sides of a conflict have `n` Keep This Note and `m` Use My Version. What can be pressed is written as a button too, for the mouse.
- **A version that was put back is undone with `⌃Z`,** for as long as the note says just what it did then. In a note that is written in it is one of the editor's own steps.
- **A setting applies at once,** as in the app, and is kept in the same file. What each changes only takes hold of itself, so that two changes made in the two programs at once are both kept. Choosing how much an assistant may do is a list with a mark before the one in force, and not something the arrows go through: a slip should not give access.
- **What an assistant's app has in its configuration is changed only after it was shown,** here as there. The keyboard goes to "Make this change", with "Leave it as it is" under it.
- **A file follows its title,** as in the app, once the note is closed. A daily note, a template and a conflict copy keep their names.
- **What is gone to is never hidden.** A heading folded over it is open for as long as the note is shown, and is still folded the next time.
- A new note goes where the app would put it: in the folder on show, from that folder's template, or in the Inbox. The note that was made is shown.
- When something cannot be done there, the foot says so and where it can be: "That is a file. Press o to open this note in Russ.MD, and open it there".

### What a terminal cannot do

| In the app | Why, and what there is instead |
|------------|--------------------------------|
| The menu bar icon, the capture panel, the entry in the Services menu, Russ.MD in the Share menu of other apps and shortcuts that work from them | They belong to macOS. `russmd add` does it from any shell |
| Opening the app at login, sending a reminder to see how it looks, looking for a new release and installing it | They are the app's own doing. Settings has each in its place, and says "In the app" where its switch or button would be |
| Putting the `russmd` command in place and taking it away | macOS asks for a password in a panel of its own, for the app. Settings → Terminal says so |
| Recording a shortcut by pressing it | A terminal passes on few keys with `⌃`, `⌥` or `⌘`, and not which they were. It is typed: ctrl+alt+space |
| Printing, sharing and dragging | They belong to macOS. `o` opens the note in the app |
| Opening a note in a window of its own | There is one page. The menu has Open in Russ.MD in its place |
| Dragging a row of the note list on to a board, or a card on to a folder of the sidebar | The board has no list beside it, for want of room, and the notes in the list are the ones on it. Move To is in the menu |
| Copying from a note with its formatting by selecting in it | The note that is read has no selection there, and a selection made by the terminal is only its words. Copy with Formatting, in the menu of a note and in that of the text, does it |
| Pasting and copying with formatting over SSH | The clipboard is another computer's, so neither command can be used |
| Opening again, at the next launch, the files from outside the notes that were open | A program in a terminal begins where it is told to. Open Recent lists them |
| The icons of folders | A row has one cell for one. It has `■` in the folder's colour, and Customise Folder… has the icons by name, for the app to show |
| Pictures and drawn diagrams, outside Ghostty and kitty | The terminal does not draw them. They are named |

### What it does not have yet

This is a gap and not a decision. Take a line out when it is built, and do not add one to put off half of a new feature.

- Folding a heading while a note is written in. The editor there draws every line of the text. Headings are folded in the note as it is read.

## 12. Not settled yet

Whether the terminal's keys `1` to `5` should follow the order of the sidebar. Whether Folders should have the Inbox, which has a row of its own: in the app it does, and in the terminal version it does not, so its row there has what a folder's menu has but for renaming, moving and deleting it.
