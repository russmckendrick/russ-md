# Finding and linking

There are three ways to find things: jump to a note by its title, search the text of every note, and find a word in the note you have open. Tags gather notes by subject, wiki links connect notes to one another, and [Explore](#explore) shows how they are connected.

## Jump to a note or run a command

Press `⌘K`, or choose **Go → Go to Note or Command…**. A panel opens over the window with a field that says **Jump to a note or run a command**.

With nothing typed, it lists the six notes you edited most recently, then the commands. Type to narrow both. The letters you type must appear in the name in order, but not together, so `prki` finds **Project kickoff**. A match counts for more at the start of a name, at the start of a word and in an unbroken run.

| Press | What happens |
|-------|--------------|
| `↑` `↓` | Move through what is listed |
| `↩` | Open the note, or run the command |
| `esc` | Clear what you typed, and then close the panel |

Clicking outside the panel also closes it. Up to eight notes are shown.

A command is the same command its menu item and its key run. Its key is shown beside it. The palette has a command for most things in the menus, such as **New Note**, **Go to Today**, **Search All Notes…**, **Export as PDF…** and **Quick Capture**.

The search button at the top of the note list opens the palette too.

Once you have typed something, the palette also has a **Tags** group of up to eight tags that match, each with the number of notes that have it. If what you typed starts with `#`, the tags come first. Choose one to list its notes in the note list. See [Tags](#tags).

## Search every note

Press `⇧⌘F`, or choose **Edit → Search All Notes…**. A search field that says **Search all notes** takes the place of the name at the top of the note list, and the list below it shows the results.

- A note matches when it holds every word you typed, in its text or its title, in any order and in any case. Put words in double quotes to keep them together.
- Other forms of an English word count too: `invoices` finds a note that says "invoice". Notes with the word as you typed it come first.
- If a word is in none of your notes, Russ.MD looks for the nearest one that is, and says so: "Nothing for “budgte”. Showing “budget”". Put a word in double quotes to look for exactly that.
- A word that starts with `#`, such as `#work`, is read as a tag. It matches only the notes that have that tag, or a tag nested under it, in their text or their front matter, and not a note that only has the word. Use it with other words to narrow the search. See [Tags](#tags).
- Notes whose title matches come first. After that, the most recently edited.
- Each result shows the note's title, its folder and up to three matching lines, with the match in heavier type. It says how many more lines there are. The list stops at 200 notes.
- `↓` and `↑` move through the lines, and each one is shown in the note, with the keyboard still in the search field.
- `↩`, or a click, opens the note at that line and puts the keyboard in the note.
- `esc`, or the cross in the field, ends the search and brings the note list back.

If you search the moment the app opens, it may say **Reading the notes…** while it reads them. The search works from the text of every note, held in memory only. Nothing is written to your notes folder or to a cache for it. The text of [PDFs and pictures](#in-pdfs-and-pictures) is kept, but not in your notes folder.

A note that a sync service has not downloaded yet is found by its name only, until you have opened it.

### In PDFs and pictures

A note is also found by the words in the PDFs and pictures it shows: a lease, a scan, a screenshot, a photo of a whiteboard. There is nothing to turn on. macOS reads them on your Mac, a file at a time in the background, and nothing is sent anywhere.

- In the results a file is named once under its note, with its matching lines under it. A line from a PDF has its page number.
- `↩`, or a click on one of those lines, opens the note at the file and puts a ring round it. The PDF itself opens at its first page, so the number is there for you to go to.
- The words can be some in the note and some in its files. Words in double quotes must be together in the note or on one page.
- Notes with the words in their own title or text come before those that needed a file.
- While files are still being read, the foot of the results says how far it has got: "Reading files… 12 of 340". Reading waits while your Mac is in Low Power Mode or hot. The first picture after you install or update Russ.MD can take half a minute.
- PNG, JPEG, HEIC, AVIF, TIFF, WebP, GIF and BMP pictures are read, and PDFs that do not ask for a password. SVG images, videos, other kinds of file and the pictures on the cards of web pages are not.
- Print is read well. Handwriting and a photo taken at an angle are hit and miss.
- `⌘F` in a note looks in the note only.

To turn it off, see [Search](themes-and-settings.md#search). `russmd search` and the [terminal version](from-a-terminal.md#reading-and-searching) find what the app has read too. AI assistants search your notes only, and not what your files say.

### By when a note was changed

`changed:week` keeps to the notes changed in the last seven days. It can stand alone or go with other words and tags: `#work changed:week`.

| Type | For notes last changed |
|------|------------------------|
| `changed:today`, `changed:yesterday` | On that day |
| `changed:week`, `changed:month`, `changed:year` | In the last 7, 30 or 365 days |
| `changed:2026-12-19` | On that date |
| `changed:2026-12` | In that month |

### In a folder

`in:Work` keeps to the notes in a folder called Work and in the folders inside it, wherever that folder is. `in:Work/Clients` is the Clients folder inside Work. Put a name with a space in it in quotes: `in:"Big Project"`. If no note is in a folder of that name, the results say so.

### Notes with todos

`todo:open` keeps to the notes with something still to do, and `todo:done` to those with something done. With no other words, the todos themselves are listed under each note. An empty box, as a new daily note has, does not count.

### Leaving notes out

Put a `-` before anything in a search to leave out the notes it would find.

| Type | To leave out |
|------|--------------|
| `budget -draft` | Notes with the word "draft" |
| `budget -"first draft"` | Notes with those words together |
| `budget -#work` | Notes with the tag, or one nested under it |
| `budget -in:Archive` | Notes in that folder |
| `#work -todo:open` | Notes with something still to do |

A search can have several of these, and nothing else if you like: `-#work` finds every note without the tag. A `-` leaves out what comes straight after it when that is a letter, a number, a tag or in quotes. Something with two dashes, such as `--json`, is looked for as it is. To look for a word that has one dash before it, put it all in quotes: `"-5"`.

### Keeping a search

Click the bookmark in the search field to keep what you typed, and give it a name. It goes in the sidebar under **Searches**, and in the palette as **Search:** and its name. Choosing it searches again, so it always shows what matches now.

Right-click a search in the sidebar to rename or remove it. Clicking the bookmark again removes it too. Searches are kept in the app's settings, not in your notes folder.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/search-dark.png">
    <img src="../images/search-light.png" alt="Three kept searches in the sidebar, with one of them open and the notes it finds in the list">
  </picture>
</p>

## Find in the open note

Press `⌘F`, or choose **Edit → Find in Note…**. A small bar opens at the top right of the note, with a field that says **Find in note**.

Every match in the note is marked as you type, in any case, in the edit view and in the read view. The bar says which one you are on, such as `2 of 5`, or **No matches**.

| Press | What happens |
|-------|--------------|
| `↩` or `⌘G` | Go to the next match |
| `⇧↩` or `⇧⌘G` | Go to the one before |
| `esc` | Close the bar |

**Edit → Find Next** and **Find Previous** do the same. The bar has buttons for **Previous match**, **Next match** and **Close** too. The search goes round at the ends.

### Replacing

Press `⌥⌘F`, or choose **Edit → Find and Replace…**, for a second field, **Replace with**. `↩` in it, or **Replace**, replaces the match you are on and goes to the next. **All** replaces every one, and the bar says how many. `⌘Z` in the note takes back one step, and **All** is one step. Leave the field empty to delete what is found.

What you type goes in exactly as it is, while the search takes no notice of case. In the read view, Russ.MD goes back to the editor to replace.

## Note info

Press `⇧⌘I`, or click the button with three dots above the note and choose **Show Note Info**, to open a panel in the bottom right corner of the window. The same key hides it, and so does **Hide Note Info** in the menu. It has four tabs:

- **Contents** lists the headings. Click one to go to it. Beside them is a map of the note, with a frame round the part you can see. Click the map to go to a place, or drag to move through the note.
- **Stats** has the number of words, characters, sections and links, how long the note takes to read, and how many of its todos are done.
- **Links** shows this note as a dot, with the notes that link to it on the left and the notes it links to on the right. Click one to open it. If there are more than fit, the last row says how many, and opens them in [Explore](#explore). **Explore** at the bottom does the same. If other notes name this one without a link, the bottom says how many times, such as **3 mentions**. Click that to [make links of them](#linking-what-names-a-note).
- **History** lists the changes made to the note, by you, by AI assistants and by other apps, and when it was made. See [Earlier versions of a note](#earlier-versions-of-a-note).

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/info-dark.png">
    <img src="../images/info-light.png" alt="The note info panel in the corner of the window, listing the note's headings beside a small map of it">
  </picture>
</p>

When you point somewhere else the panel shrinks to the map. Point at the map to bring it back. After a click in the panel, `←` and `→` change the tab, `↑` and `↓` go between sections, and `esc` hides it.

## Earlier versions of a note

Russ.MD keeps what a note said before each change, on this Mac only. To see it, choose **View → Show Earlier Versions**, or open note info and click **History**. Each row is a change, with who made it, when, and how many lines it added and took away.

Click a change to see it. Lines that were added have a **+** and a green background, and lines that were taken away have a **−** and a red one. The words that changed are darker.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/history-dark.png">
    <img src="../images/history-light.png" alt="A note opened as a comparison, with the lines a change took away in red and the lines it added in green">
  </picture>
</p>

- **This change** shows what that one change did. **Since then** shows everything from before it to the note as it is now.
- **Restore** puts the note back to what it said before that change. If there were later changes, they are undone too, and the comparison says how many. `⌘Z` takes the restore back, and what the note said is kept as a version as well.
- **Copy** copies the text from before that change, so you can take only a part of it.
- **Open Comparison** shows the whole note with the changes marked. **This change**, **Since then**, **Copy** and **Restore** are then at the top right of the note. Press `esc`, or click the cross beside them, to go back to your note.

`↑` and `↓` go to the change after and the change before, `←` and `→` switch between **This change** and **Since then**, and `↩` opens the comparison.

While you are typing, a version is kept about every five minutes, and another when you leave the note. After a week only the last version of each day is kept, and after a year none. You can change how long in [Settings](themes-and-settings.md#history).

If something should not have been in a note, such as a password, taking it out of the note leaves it in the earlier versions. Choose **Clear This Note’s History…** at the end of the list, or in the jump-to palette, to delete them all.

Images and other attached files are not kept in earlier versions.

## Explore

Explore shows the wiki links between your notes. Click **Explore** in the sidebar to start with the open note. **Go → Explore** resumes the previous view. The map fits the connected notes to the window. Expand **notes without links** in the inspector to find the others.

Each dot is a note, and its size reflects both incoming and outgoing links. The notes of a folder stand together on ground of that folder's colour, and the lines round them close in where a folder ends. The names of the folders are along the bottom. Point at a dot to see its title and what it is linked to. Daily notes are not on the map. Their links are listed at the right with the others.

The lines move slowly while the window is in front. Turn on Reduce Motion in macOS to keep them still.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/explore-dark.png">
    <img src="../images/explore-light.png" alt="Explore showing the notes as a map, each folder an area of its own colour with contour lines round its notes">
  </picture>
</p>

Click a dot to look closer at it. The map moves in until the note and those it is linked to fill the page, with a line to each, and the other notes fade. Click an empty part of the map, or press `esc`, to go back to how it was. **Links here** lists notes that mention the selection and **Links to** lists notes it mentions. Each row shows the words around the link. Click a row to follow it, or a name at the top to go back. Double-click a dot or choose **Open Note** to read the note. **Clear Selection** does the same as `esc`.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/links-dark.png">
    <img src="../images/links-light.png" alt="A note chosen on the map with the notes it is linked to, the others faded, and its links listed on the right">
  </picture>
</p>

To start from a particular note, right-click it in the note list and choose **Explore Links**, or use **Explore** in the Links tab of [note info](#note-info).

To look closer at the map:

| To do this | Use |
|---|---|
| Zoom in or out | The wheel of a mouse, a pinch on a trackpad, `⌘` with two fingers, `=` and `-`, or the buttons at the top right |
| Move the map, once zoomed in | Drag with either mouse button, or two fingers on a trackpad |
| See the whole map | `0`, or click the percentage |
| See one folder's notes | Click the folder at the bottom left. Other folders fade. Click again to restore them |

More titles appear as you zoom in. Right-click a dot for the note's menu. The keys are in [Keyboard shortcuts](keyboard-shortcuts.md#in-explore).

Explore remembers positions in the app’s cache. On the first visit a large map can settle briefly as you look at it. Nothing is saved in your notes folder. Only links to existing, downloaded notes appear.

## Tags

A tag is another way to gather notes, beside folders. You write it in the note, and the app collects them. Nothing about tags is stored anywhere but in your notes.

### Writing a tag

Type `#` and a name in the text of a note, such as `#reading`. A `/` nests one tag inside another: `#work/clients` is the tag `clients` under `work`.

```markdown
Sketched the chips today. #design

A nested tag, #work/clients, and one in **bold**: **#design**.

- [ ] Write the release notes #writing
```

Once you have typed `#` and a letter, the tags you already have are suggested, the most used first. `↩` takes the one selected, and `esc` puts the list away. You take one away by deleting it. To change a tag in every note at once, see [Renaming or removing a tag](#renaming-or-removing-a-tag).

You can also tag notes from a menu:

- Right-click a note, or several you have selected, and open **Tags**. Choose a tag to add it. A tick means all of them have it, and choosing it again takes it off.
- **Add Tag…**, there and in the **File** menu, is for a new tag, or one that is not in the menu.

Russ.MD writes the tag at the end of the note, or beside the others if the note has a line of tags. `⌘Z` in the sidebar or the note list takes it back.

What makes a tag:

- The `#` is at the start of a line, after a space, after `(`, or straight after an emphasis mark, as in `**#design**`.
- The name is letters and digits in any script, `_`, `-` and `/`. It ends at the first other character. A `/` at its end, or a second `/` in a row, is not part of it.
- The name has at least one letter. So `#123`, which is usually an issue or a number, is not a tag.
- `#fff` is a tag. If you mean a colour, write it in code, `` `#fff` ``.
- `#Heading` with no space after the `#` is not a heading, and is a tag.
- Two tags that differ only in case are one tag. The sidebar shows it as you first wrote it.

What is not a tag:

- A heading's own `#` marks, since a space follows them.
- Anything in a code block, in inline code, in a formula or in raw HTML.
- The text or the address of a link, a wiki link such as `[[Project kickoff#Workstreams]]`, or an image.
- A `#` inside a word or a web address, such as `C#` or `page#section`.
- A `#` after a backslash. `\#tag` is the plain text `#tag`.
- A name with spaces in it, written `#two words#` in some other apps. Russ.MD does not read it.

A tag is not checked for spelling.

### Tags in front matter

Tags in a note's front matter count too. The key is `tags`, or `tag`, and the names can be written in any of these ways:

```markdown
---
tags: [work, reading]
---
```

```markdown
---
tags:
  - work
  - reading
---
```

```markdown
---
tags: work, reading
---
```

Quotes and a leading `#` are taken off each name. A name that could not be written as a tag, such as one with no letter in it, is left out.

A tag you add from a menu goes in the text of the note. Russ.MD changes front matter only when you ask it to: when you rename, remove or take off a tag, and when you restore an earlier version of a note.

A tag in front matter is listed in the sidebar's **TAGS** section like any other, and is found by the palette and by search.

In the read view and the inline style, a note's front matter is drawn as one row of its tags, as chips, above the title, with [its other fields](#other-fields-in-front-matter) under them. In the inline style the YAML appears for editing while the caret is in it, and `↑` from the first line of the note moves into it. The source style shows the front matter as it is written.

### Other fields in front matter

Whatever else is in a note's front matter is listed under its tags, a field to a line, in the read view, the inline style and the terminal version:

```yaml
---
tags: [garden]
author: Sam Okafor
due: 2027-01-15
people:
  - Sam
  - Priya
---
```

This note shows `#garden` as a chip, and under it "author", "due" and "people" with what each one says. Names and values are shown as you wrote them, without quotes, and a list has commas between its items. Something more involved, such as a field with other fields inside it, is shown as it is written.

A note's `status` is also its column when its folder is shown [as a board](writing-notes.md#notes-as-a-board).

The fields are there to read. To change one, click it in the inline style, which shows the front matter as text, or use the source style. Exports leave the front matter out.

### Where tags appear

- In the sidebar. Under the folders there is a **TAGS** section, which is there only when at least one note has a tag. Each row has a tag icon, the tag's name and how many notes have it, counting the notes that have a tag nested under it. A tag with tags nested under it has an arrow that opens it, as a folder has. A note tagged `#work/clients` is listed under `work` too.
- In the note list. Click a tag and the note list shows the notes that have it, or a tag nested under it, as a click on a folder shows its notes. If no note has the tag any longer, it leaves the sidebar, and the list goes back to **All notes**. A note you make while a tag is showing goes to `Inbox`, and the list shows `Inbox`, since a new note has no tags.
- In the read view. A tag is a small rounded label, a chip, in the colours of the theme. Click a chip to list the notes that have the tag. The chip does not use the accent colour.
- In the inline style. The same chips, in every block except the one you are typing in. That block shows the tag as you wrote it.
- Above the title. In the read view and the inline style, the tags in a note's front matter are a row of chips at the top of the note. A click on one lists its notes.
- In the source style. A tag is written as it is, in the muted text colour. It is not a link. Use the sidebar, the palette or search to list its notes.
- In exports. A web page or a PDF shows the same chips. They lead nowhere, since the other notes are not in the file.

Tags are read from your notes whenever they are indexed, and held in memory with the search index. They are written nowhere.

### Renaming or removing a tag

Right-click a tag in the sidebar and choose **Rename Tag…** or **Remove Tag…**. Both are also in the palette (`⌘K`) while the tag's notes are listed.

A sheet shows what would change before anything does: how many notes, and each line that has the tag, before and after. Type the new name and press `↩`, or `esc` to leave everything as it is.

- Tags nested under it go with it. Renaming `work` to `job` turns `#work/clients` into `#job/clients`. Removing `work` removes `#work/clients` too.
- If there is already a tag with the new name, the two become one.
- Tags in front matter are changed as well. Nothing else in the front matter is touched.
- A `#work` in code or in a link is not a tag, and stays.
- A note is left alone if taking the tag out would make something else of the line, such as a list. The sheet names it, and you can change it by hand.
- Notes that are not downloaded are not looked at. The sheet says how many there are.

The sidebar has the keyboard afterwards, so `⌘Z` takes the whole change back. A note you have edited since is left as it is. What each note said before is also in its [history](how-notes-are-kept.md).

### Finding notes by tag

- Click the tag in the sidebar, or a chip in a note.
- Press `⌘K`, type `#` and part of the name, and choose the tag.
- Press `⇧⌘F` and type `#work`. Only the notes with that tag are listed, and with only a tag typed, the lines shown are the ones where the tag is written. Add words to narrow it further: a note then needs the tag and the words. A plain word such as `work` still finds the letters, whether or not they are a tag.

## Other ways to find a note

- **All notes**, **Inbox** and each folder in the sidebar list their notes, most recently edited first. The daily notes are under **Today** and not in **All notes**, and templates are in **Settings → Templates**.
- Each tag under **TAGS** in the sidebar lists the notes that have it.
- **Today** and the [daily calendar](daily-notes-and-capture.md#the-daily-calendar) find daily notes by their date, and the calendar shows what is in them. See [Daily notes and capture](daily-notes-and-capture.md).
- Pinned notes stay at the top of the list. See [Writing notes](writing-notes.md#pinning).

## Wiki links

A wiki link points from one note to another. Write the note's name in double square brackets:

```markdown
See [[Project kickoff]] for the plan.
The same note with other words: [[Project kickoff|the kickoff]].
A heading in it: [[Project kickoff#Scope]].
A heading in this note: [[#Next steps]].
```

Type `[[` and the app offers up to twelve notes, with the most recently edited first until you type something. Accepting one writes the shortest name that finds it, and the closing brackets. Nothing is offered inside fenced code or inline code, where the brackets are just code.

Type `#` after the name and the headings of that note are offered. You do not have to finish the name first: `[[kick#` offers the headings of Project kickoff, and accepting one writes the whole link. `[[#` offers the headings of the note you are in.

### Which note a link finds

A link names a note's file name, without `.md`. Case does not matter, and neither does how the spaces are written. A link can search anywhere in your notes folder.

- Put folders before the name to narrow it: `[[Projects/Kickoff]]` is a note called Kickoff in a folder called Projects, at any depth.
- If more than one note has the name, the link finds the note at exactly the path you wrote, if you wrote folders. Otherwise it finds one in the same folder as the note you are linking from, then the one nearest the top of your notes folder, then the first by path.
- A name with characters a file name cannot hold, such as `[[Budget: 2027]]`, finds the note whose file name was made from that title.
- A title that ends like a file name, such as `[[Russ.MD]]`, finds the note with that title, `Russ.MD.md`. If you also have a file called `Russ.md`, the link finds that file instead; write `[[Russ.MD.md]]` to reach the note.
- Daily notes are named by date. `[[2026-12-19]]` is `Daily/2026-12-19.md`. A daily note's heading, such as "Saturday 19 December 2026", is not its name.
- A title with `#`, `|`, `[` or `]` in it cannot be written in a link, because those are the link's own marks. Link to the note by its file name, which leaves them out: the note titled `Q# Plan` is `[[Q Plan]]`.

### Other names for a note

A note can go by more than one name. List them in its front matter, as you would in Obsidian:

```yaml
---
aliases: [Kick, The big start]
---
```

`[[Kick]]` now leads to that note, and so does typing "kick" after `[[`, in `⌘K` or in a search. When you accept another name from the list, the link names the file and shows the name, as in `[[Project kickoff|Kick]]`, so that it works in other apps too.

If a note's file has the name, a link finds that note first. Russ.MD reads these names and never writes them.

### What is not a link

Something in double brackets inside a code block, inline code, an HTML block or the front matter is not a link. And `[[Title|shown text]]` inside a table cell is not a link, because the bar ends the cell first: write the bar as `\|` there.

### Following a link

| Do this | When |
|---------|------|
| Press `⌥↩`, or choose **Go → Follow Link** | In the edit view, with the caret in a link |
| `⌘`-click the link | In the edit view |
| Click the link | In the read view, and in a block of the inline style that is drawn |

The note opens in the view you were using, at the heading if the link names one.

Following a link to a note that is not there makes it. It is made beside the note the link is in. From a daily note it is made in `Inbox`, because the daily folder holds only the days. A name with folders is made in those folders, from the top of your notes folder. The new note holds its title as a heading, opens in the edit view, and is ready to type in. Following a date that has no note makes that day's daily note. A link that cannot name a file makes nothing, and a message says **This link cannot name a note**.

### Linking what names a note

Notes often name another note without a link to it. To make links of those places, right-click the note in the list and choose **Link Mentions…**, or click the number of mentions at the bottom of the **Links** tab in [note info](#note-info). It is also in the **File** menu and the palette (`⌘K`).

A sheet lists each place, under the note it is in, with a tick by it. Take the tick off the ones that mean something else, then press `↩`. `↑` and `↓` go from line to line, `space` ticks a line or clears it, `⌘A` clears them all or ticks them again, and `esc` leaves everything as it is.

- The note is looked for by its title, its file's name and its [other names](#other-names-for-a-note), as whole words.
- A name of one word counts only with the same capitals: "Plan" and not "plan". A name of several words counts in any case.
- Your sentences read as they did. If one of its other names is "The launch", then "the launch" becomes `[[Project kickoff|the launch]]`.
- Headings, code, links, tags and front matter are left out, and so are notes that already have a link to this one.
- The sheet shows up to 300 places at once. If there are more, it says how many, and leaves them as they are. Open it again for the rest.

To take it all back, press `⌘Z` while the sidebar or the note list has the keyboard. If a note has changed since the sheet was opened, it is left as it is and Russ.MD says which one.

### Merging two notes

To add one note to the end of another, right-click it in the list and choose **Merge Into…**. It is also in the **File** menu and the palette (`⌘K`). Type a few letters of the note to add it to, choose it with `↑` and `↓`, and press `↩`.

The text goes at the end of that note, under a heading that is the title of the note you merged. That note then goes to the [Trash](writing-notes.md#the-trash), with its earlier versions.

- Links still work. `[[Project kickoff]]` becomes `[[Launch plan#Project kickoff]]`, and a link to one of its headings goes to the same heading in the other note.
- Its headings go down a level or two, so that they stay under its title.
- Its front matter is not added, since Russ.MD does not write in the front matter of your notes. The sheet lists what stays behind in the Trash, such as tags. Add the ones you want to keep to the other note yourself.
- Templates cannot be merged.

### Moving text to a new note

Select some text in Source or Inline, then right-click it and choose **Move to New Note…**. It is also in the **Edit** menu and the palette. Type a title and press `↩`. The text goes to a new note with that title, and a link to it takes its place.

- If the text begins with a heading, that is offered as the title.
- If you select more than one line, whole lines go. A table, a block of code or a link is never cut in two.
- The new note is made in the same folder. From a daily note it goes to `Inbox`.
- Links to a heading that was moved go to the new note.
- The note keeps its title and its front matter.

Press `⌘Z` after either one, while the sidebar or the note list has the keyboard, to take it all back, with the links in your other notes.

### Showing a note inside another

Put `!` before a link and give it a line of its own, and the note is shown there:

```markdown
![[Project kickoff]]
```

In Inline and Read it is a card with the note's title and its text, pictures and all. Click the title to open the note, which is also where you change it or tick a todo in it. The card changes when the note does. In Inline, click anywhere else in the card to change the link.

`![[Project kickoff#Agenda]]` shows only what is under that heading, and `![[Project kickoff|What was agreed]]` puts your own words in place of the title. Leave an empty line above and below.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/embed-dark.png">
    <img src="../images/embed-light.png" alt="A note that shows another note and one section of a third, each in a card under its title">
  </picture>
</p>

A long note is cut short, with a link to the rest. If the note it shows has notes shown in it, those are links. Exported pages and PDFs have the text written out, so look at what a note shows before you share it.

### When something is renamed or moved

When you rename or move a note, or a folder, in the app, every wiki link that pointed at it is rewritten in the same step, in every note, so it still works. Only the name is replaced. A heading and shown text stay as you wrote them, and a link written with folders keeps them.

Ordinary markdown links and images are fixed in the same way: a link such as `[text](Other.md)` or an image `![](../assets/chart.png)` is rewritten when the note or the thing it points at moves, so it still points the right way.

A few limits:

- Nothing is rewritten for a rename or move made outside the app, in the Finder or by a sync service.
- A link that pointed at nothing is left alone.
- A link inside a note that has not yet been downloaded from a sync service is not rewritten until you have opened that note.
- A note that cannot be written is named in a message above the note and left as it was. The rest are still done.
- `⌘Z` inside a note does not undo the rewrites in other notes. With the sidebar or the note list in use, `⌘Z` takes back the rename or move and rewrites the links back. See [Undoing a change to notes](writing-notes.md#undoing-a-change-to-notes).
