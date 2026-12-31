# From a terminal

Russ.MD comes with a command, `russmd`, that adds to your notes and reads them. On its own it opens a version of the app that runs in the terminal. It works on your notes folder directly, so it works whether or not the app is open, and when the app is open what it writes appears there.

## Getting the command

If you installed Russ.MD with Homebrew, it is there already, with completions for zsh, bash and fish. Open a new terminal window and try:

```bash
russmd todos
```

If you installed the disk image yourself, open **Settings → Terminal** and click **Install…**. It puts a link to the command in `/usr/local/bin`, where every terminal looks, and macOS asks for your password. The link leads into the app, so the command is updated with it. **Remove…** takes the link away again. If something else there is already called `russmd`, it is left alone and Settings says where it is.

The command uses the notes folder you chose in the app, so open the app once first. If your notes are in Documents, on the Desktop or in iCloud Drive, macOS may ask whether your terminal can open them.

## Adding

| Command | What it does |
|---------|--------------|
| `russmd add Spoke to Dana` | Adds an entry to today's note, under the time |
| `russmd todo Call the plumber` | Puts a todo at the top of today's Todo section. End it with `due:friday` or another [day](daily-notes-and-capture.md#due-dates) to say when it is due |
| `russmd new "Budget 2027"` | Makes a note in your Inbox. Text after the title goes under it |
| `russmd save https://example.com` | Saves a web page in [Links](saving-links.md), with its title, picture and text. Words after the address are your note about it. A page you have saved before is not saved twice |

Put quotes round text with marks the shell uses, such as `#`, `*`, `?`, `'` or `(`.

`add` and `todo` also take what another command prints. Each line given to `todo` is a todo of its own:

```bash
git log --oneline -5 | russmd add
```

```bash
pbpaste | russmd todo
```

For `new`, a `-` after the title reads the text the same way: `pbpaste | russmd new "From the clipboard" -`.

## Todos

`russmd todos` lists what is still to do, by note, with today's first. `--today` keeps to today's note and `--all` lists the completed ones too. The day a todo is due comes after it, with its time and how often it repeats, and then its column on [the board](daily-notes-and-capture.md#the-board) if it has a status. Completing a [repeating todo](daily-notes-and-capture.md#repeating-todos) writes the next one, as it does in the app.

`russmd done plumber` ticks the todo with that word in it. Give more words if several have it. If more than one todo matches, it shows them and asks which. In a script, where there is nobody to ask, it changes nothing. `russmd done --undo plumber` clears it again.

## Reading and searching

| Command | What it does |
|---------|--------------|
| `russmd today` | Shows today's note |
| `russmd show Project kickoff` | Shows a note, by its name, [another name](finding-and-linking.md#other-names-for-a-note) it has, or its path in the notes folder |
| `russmd search budget` | Searches every note, as the app does. `russmd search '#work budget'` keeps to a tag, and `russmd search changed:week` to [notes changed lately](finding-and-linking.md#by-when-a-note-was-changed). `in:Work`, `todo:open` and `-draft` [do as they do in the app](finding-and-linking.md#in-a-folder) |
| `russmd open Project kickoff` | Shows the note in the app. With no name, shows today's |

A search also looks in the [PDFs and pictures](finding-and-linking.md#in-pdfs-and-pictures) your notes show, as far as the app has read them. The command does not read them itself, so words in a new file are found once Russ.MD has been open for a while. The file is named under its note, with the page before a line from a PDF:

```
Flat 4, Quarry Road  Home/Flat 4, Quarry Road.md
   37  Ask who pays for the boiler before winter.
       assets/lease.pdf
         page 3  …have the boiler serviced once a
```

In a terminal a note is drawn, with its headings, boxes, tables and links, and its code coloured by the language of each block. In Ghostty and kitty the terminal version draws its images and Mermaid diagrams too, and `p` changes them for their names and back. In other terminals, inside `tmux`, and in what `russmd show` prints, they are named. An image on the web is always named, because nothing is fetched to show a note. Sent to a file or another command, a note is exactly the text in its file.

## In scripts

`russmd todos --json` and `russmd search --json` write JSON. A command ends with 0 when it did what you asked, 1 when it could not or found nothing, and 2 when it did not understand the command line. `russmd --help` lists everything, and `russmd todos --help` has the options of one command.

## The terminal version

Type `russmd` with nothing after it. It has the app's three columns:

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/terminal-dark.png">
    <img src="../images/terminal-light.png" alt="The terminal version, with the sidebar, the daily notes and today's note side by side">
  </picture>
</p>

- **The sidebar** has Today, All notes, Inbox, Todo and Links, which opens to show your [collections](saving-links.md#collections), and [Explore](#explore), then your folders in the colours they have in the app, the [searches you have kept](finding-and-linking.md#keeping-a-search) and your tags. Moving to one lists what is in it. All notes leaves out the daily notes, unless you press `c` in its list or choose **Show Daily Notes** in its [order menu](#the-order-of-a-list).
- **The list** has the notes, the days, the links or the todos, in [the order you choose](#the-order-of-a-list). Click **Search** at the top, or press `/`, to search. On Todo, what is overdue, due today and coming up is listed first, and then the rest by note. `space` ticks a todo, and `d` changes the day it is due. A todo you have ticked stays on the page until you leave, so you can clear it again.
- **The note** beside it is the one chosen in the list. When you go to another place and come back, the note you were on is still chosen. Today always opens today's note, and with no day chosen it has [the calendar](#the-calendars).

**Trash** is at the foot of the sidebar. See [the Trash](#the-trash).

Notes you have pinned come first in the list, under **Pinned**, here and in the app.

In a narrower window the list and the note take turns, and in a very narrow one so does the sidebar. `←` and `→` go from one column to the next.

| Keys | What it does |
|------|--------------|
| `←` and `→`, or `h` and `l` | Go to another column. In the sidebar, `→` opens a folder or tag that has others in it and `←` closes it |
| `↑` and `↓`, or `j` and `k` | Move, or scroll the note |
| `1`, `2`, `3`, `4`, `5` | Go to Today, Todo, All notes, Links or [Explore](#explore) |
| `tab` and `⇧tab` | In a note, go to the next link, box, heading, block of code, diagram or image, or the one before. After the last, and in the other columns, go to the next column, or into note info if it is open |
| `/` | Search every note as you type, with the PDFs and pictures in them, or on Links, every link |
| `⌃F` | [Find in the note](#finding-in-a-note) you are reading or writing in, and replace what you find |
| `a`, `t`, `n` | Add an entry, a todo or a note. The note goes in the folder you are in, or the Inbox. `tab` changes which while you type. An entry or a note that is the address of a web page or a video becomes a card |
| `N` | Make a note [from a template](writing-notes.md#templates), in the folder you are in or the Inbox. **New Template**, **Save as Template**, for the note you are on, and **Manage Templates…** are at the foot of the box |
| `u` | Save a web page in Links. Type or paste its address, and after it a note of your own if you like. On a link or a card in a note, its address is there already |
| `↩` | Go to the note. In the note, follow the link you have gone to, copy the code, open the [diagram](#diagrams), or [save the image](#exporting) |
| `esc` | Go back: to the note you followed a link from, then to the list. From a daily note, go to the [calendar](#the-calendars) first. In the list, choose nothing: the note goes, and any key that moves brings it back |
| `space` | Tick a todo, in the list or in a note, or [fold the heading](#folding-headings) you have gone to. Otherwise read on in the note, or open a folder in the sidebar |
| `d` | Change the day the todo is due. Choose one, or type `friday` or a date |
| `L` | List the notes that link to this one. `esc` goes back |
| `i` | Show or hide [note info](#note-info): the headings, the note's figures, its links and its earlier versions |
| `[` and `]` | The day before and after, whether or not it has a note. On a [calendar](#the-calendars), the week or month before and after |
| `D` | Show the [calendar of the daily notes](#the-calendars). On Todo, change from the list to the calendar, then to [the board](#the-board), then back |
| `f` | On Todo, show only the todos in [a folder or with a tag](daily-notes-and-capture.md#showing-some-of-your-todos) |
| `.` | Open the menu of what you are on: a note, a todo, a saved link, or a folder, tag or other row of the sidebar. A right click opens the menu of what is under the pointer |
| `:` | List every command. Type a few letters of its name and press `↩` |
| `r` | [Rename the note](#renaming-moving-and-deleting). On a folder, collection, tag or search in the sidebar, rename that |
| `#` | [Add or take off tags](#tags) |
| `⌫` | In the list, move the note to the Trash. In a note, go back |
| `⌃Z`, `⌃Y` | Undo or redo the last move, rename, copy or deletion, or the last change to a tag or a todo |
| `e` | [Write in the note](#writing-in-a-note) |
| `E` | Open the note in your own editor |
| `o` | Open the note in the app, or a link in your browser |
| `c` | On Todo, show the completed ones. In the list of daily notes, show the empty ones, and in All notes the daily notes |
| `S` | Choose [the order of the list](#the-order-of-a-list) |
| `B` | Show the notes of a folder or a tag as [a board](#notes-as-a-board), or as a list |
| `x` | [Select the note](#several-notes-at-once) as well as others. `⇧↑` and `⇧↓`, or `K` and `J`, select more or fewer, and `⌃A` all of them |
| `⌃S` | While you search, [keep the search](#keeping-a-search) |
| `s` | Go to the next search you have kept, and after the last to every note |
| `b`, `v` | Hide the sidebar or the list, or bring it back. A hidden one is still there while you are in it |
| `z` | Leave only the note, or bring both back |
| `p` | Show the names of pictures and not the pictures. `p` again brings them back |
| `m` | Leave the mouse to the terminal, so that you can select text with it. `m` again takes it back |
| `?` | Show every key |
| `q` | Quit |

### Following links

Press `tab` in a note to go to its first link or box in view, and `↩` to follow it. A link to a note opens it in place, at the heading if the link names one, and `esc` goes back. A link to a web page opens in your browser. A link to a note that is not there yet says so, and `↩` again makes the note. Todos in a [note shown inside another](finding-and-linking.md#showing-a-note-inside-another) are ticked in their own note: follow its title to get there.

### The calendars

The [daily calendar](daily-notes-and-capture.md#the-daily-calendar) and the [calendar of your todos](daily-notes-and-capture.md#the-calendar) are here too. Each opens as you left it, here or in the app: a week, with everything on each day, or a month, with as much as there is room for.

Press `D` for the daily calendar, or `esc` in a daily note. `↩` on a day shows its note, and `↩` on something written that day goes to it in the note. `esc` comes back to the calendar. If the day has no note yet, `↩` starts one.

Press `D` on Todo to see your todos as a calendar, `D` again for [the board](#the-board), and once more for the list.

| Keys | What it does |
|------|--------------|
| `←` `→` `↑` `↓` | Go from day to day, or in a week through everything on the days |
| `tab` and `⇧tab` | Go to the next thing on a day, or the one before |
| `w` | Change between a week and a month |
| `[` and `]` | The week or month before and after |
| `g` | Go back to today |
| `↩` | Go to what you are on. On a day of the Todo calendar, add a todo due then |
| `space`, `d`, `c` | On the Todo calendar, tick the todo, change its day, or show the completed ones |

The todo you add goes in today's note. A day of a month that has more than fits says how many more there are: go to that line and press `↩` for all of them. Todos with no day are under **Unscheduled**, below the days.

With the mouse, drag a todo to another day to change when it is due, or onto **Unscheduled** to take its day off. **Month**, **Week**, the arrows and **Today** at the top can be clicked.

### The board

The [board of your todos](daily-notes-and-capture.md#the-board) has as many columns as fit your window. `‹` and `›` beside their names mean there are more, and the arrows bring them into view.

| Keys | What it does |
|------|--------------|
| `←` `→` `↑` `↓` | Go from column to column and from todo to todo |
| `<` and `>` | Put the todo in the column before or after. `⇧←` and `⇧→` do the same in terminals that pass them on |
| `↩` | Go to the todo in its note. `esc` comes back |
| `space`, `d`, `c` | Tick the todo, change its day, or show the completed ones |
| `f` | Show only the todos in a folder or with a tag |
| `t` | Add a todo to today's note |

**Status** in a todo's menu, `.`, has every column. With the mouse, drag a todo to another column, or click its box to tick it.

### Notes as a board

Press `B` in a folder or a tag to see its notes [as a board](writing-notes.md#notes-as-a-board), with a column for each status. `B` again goes back to the list. Each folder and tag opens as you left it, here or in the app.

| Keys | What it does |
|------|--------------|
| `←` `→` `↑` `↓` | Go from column to column and from note to note |
| `<` and `>` | Put the note in the column before or after. `⇧←` and `⇧→` do the same in terminals that pass them on |
| `x` or `space` | Select the note as well as others. `⌃A` selects them all and `esc` lets go of them. `<` and `>` move all that are selected |
| `↩` | Read the note. `esc` comes back |
| `n` | Make a note in the folder |
| `+` | Add a column |
| `⌫` | Move the note to the Trash |
| `⌃Z` | Take back the last move |

Press `↑` from the first note of a column to go to the column's name. There `<` and `>` move the column, `⌫` removes it if it is empty, and `.` opens its menu.

**Status** in a note's menu, `.`, has every column. With the mouse, drag a note to another column, or a column by its name.

### Explore

Press `5`, or choose **Explore** in the sidebar, for [the map of your notes](finding-and-linking.md#explore) and the links between them. The note you were on is picked out. To make the map about one note, choose **Explore Links** in its menu, or click **Explore** in the Links tab of [note info](#note-info).

The notes stand where they do in the app, each folder in its own colour. **Connections**, at the right, has the notes that are linked the most, or what the note you have chosen links to and is linked from, with the line each link is in. In a narrower window it takes turns with the map.

| Keys | What it does |
|------|--------------|
| `←` `→` `↑` `↓` | Go to the next note that way |
| `↩` | Choose that note, which brings it and those it is linked to nearer. `↩` again opens it, and `esc` comes back to the map |
| `tab` | Go to **Connections**. There, `↑` and `↓` move and `↩` follows a link |
| `=`, `-`, `0` | Zoom in, zoom out, or show the whole map |
| `f` | Pick out the notes of one folder |
| `⌫` | Go back to the note before |
| `esc` | Go from a note to every note, and then to the whole map |
| `.` | Open the menu of the note |

With the mouse, click a note to choose it and click it again to open it. The wheel zooms, a drag moves the map, and the folders under it can be clicked.

### Finding in a note

Press `⌃F` and type. Every match is tinted, the one you are on more strongly, and the bar at the top right says which it is and how many there are. `↩` or `↓` goes to the next and `↑` to the one before.

Press `tab` to replace. Type what should go in its place, and `↩` replaces the match and goes on to the next. `⌃R` replaces every one at once, and `⌃Z` takes that back in one go. If you were reading the note, this opens it to write in. `esc` closes the bar.

### Folding headings

Press `tab` until you are on a heading, and `space` to fold away what is under it. A folded heading has `▸` before it, and `space` opens it again. With the mouse, click the heading twice to fold it and once to open it. **Fold All Headings** and **Unfold All Headings** are under `:`. The app and the terminal version fold the same headings, and the note itself is not changed.

If you go to something under a folded heading, by a search or a link, the heading opens while you are there. While you write in a note all of it is shown.

### Diagrams

Press `tab` to go to a diagram, and `↩` to open it. It has the whole page, with its parts in a list. In Ghostty and kitty the drawing is beside them, larger than in the note and with the part you are on outlined. In other terminals its text is there instead.

You can change the same six kinds as [in the app](writing-notes.md#diagrams): flowcharts, sequence, state, class and entity relationship diagrams, and mind maps. What you do changes the text in the note.

| Key | What it does |
|-----|--------------|
| `↑` `↓`, `tab` | Go through the parts. The diagram itself is first |
| `←` `→` | Go to the nearest part that way in the drawing |
| `↩` | Write on the part. Type over the words, `⌃J` starts another line and `↩` keeps them |
| `a` | Add a part, joined to the one you are on where that makes sense |
| `.` | Everything else: the shape or the kind of line, **Join To**, **Members** or **Attributes**, **Reverse**, **Move Up**, and the direction of the whole diagram |
| `⌫` | Remove the part. On the diagram itself, remove it from the note |
| `⌃Z`, `⌃Y` | Undo and redo |
| `e` | Write its Mermaid text, with the drawing beside it. If there is a mistake in it, the reason is there too |
| `z` | Show the drawing alone, larger |
| `s` | Save it as an SVG file |
| `esc` | Go from the part to the whole diagram, and then back to the note |

With the mouse, click a part to choose it and click it again to write on it. Drag from one box to another in the drawing to join them.

A diagram of another kind, such as a pie chart, has no parts to choose. Press `e` to change its text. While you are writing in a note, **Edit Diagram**, under `⌃O`, opens the one you are in.

A diagram in a saved page, in the Trash, or inside a list or a quotation can be looked at and saved here, but not changed.

### Note info

Press `i` to open [note info](finding-and-linking.md#note-info) in the bottom right corner of the note. It has the same four tabs as in the app, and `←` and `→` go from one to the next.

- **Contents** lists the headings beside a small map of the note. `↑` and `↓` go to the section before or after, and the note moves with them. With the mouse, click a heading, or drag on the map.
- **Stats** counts the words, sections, links and todos.
- **Links** has the notes that link here on the left and those this one links to on the right. Choose one with `↑` and `↓`, and press `↩` to go to it. If other notes name this one without a link, it says how many times, such as **5 mentions**. Click that, or press `.` on the note and choose **Link Mentions…**, to [make links of them](finding-and-linking.md#linking-what-names-a-note). In the box, `space` ticks a line or clears it, `a` does so for them all, and `↩` makes the links. `⌃Z` takes it back.
- **History** lists the changes made to the note.

`esc` or `i` puts the panel away. `tab` goes back to the note and leaves the map in the corner, and `→` or `i` brings the rest back.

### Earlier versions

In the **History** tab, press `↩` on a change to see the lines it added and took away. `←` and `→` switch between **This change** and **Since then**, and `↑` and `↓` go to another change. `↩` again shows the whole note with the changes marked, and `esc` goes back.

`r` restores the note to what it said before that change, and `⌃Z` takes that back. `c` copies the older text. **Clear This Note’s History…** is the last line of the list. [Earlier versions of a note](finding-and-linking.md#earlier-versions-of-a-note) says how long they are kept.

If a note has a [conflict copy](how-notes-are-kept.md#when-something-else-changes-a-note), press `.` on the copy and choose **Compare with Original**. `n` keeps the note as it is and `m` puts your version in it. The copy goes to the Trash either way.

### Exporting

Press `.` on a note and choose **Export as Web Page…**, **Export as PDF…** or **Export as Word Document…**. The foot shows where the file will go, in Downloads to begin with. Change the folder or the name if you like, and press `↩`. If a file of that name is there already, you are asked before it is replaced.

The file is the same as one [exported from the app](reading-and-exporting.md#exporting), which makes it for you in the background. The foot says where it is and what could not be included, and **Show Last Export in Finder**, under `:`, finds it. With **Export in the current theme** on, a web page or a PDF is in the theme of the terminal version.

Press `tab` in a note to go to a block of code or an image. `↩` copies the code, or saves the image as a file. A [diagram](#diagrams) is saved from its own page, with `s`.

### Importing

**Import from Bear…** and **Import Links…** are behind `:`, and the second is in **Settings → Links** too. Type the path of the file, or drop it on the terminal, and press `↩`. The box says what is in it and what will be left out. `space` changes what you can choose, `↩` imports and `esc` leaves everything as it was. [Importing from Bear](importing-from-bear.md) and [saving links](saving-links.md) say what is brought.

### Files outside your notes

**Open Markdown File…** behind `:` opens a markdown file from anywhere else on your Mac, such as a README. Type its path, or drop it on the terminal, and press `↩`. Dropped while you are not typing, it opens at once. A file that is in your notes folder opens as the note it is.

It has the whole page, and stays where it is. You can read it, write in it with `e`, tick its todos, find, export and follow its links: one to another markdown file opens that, and `[[Note]]` or a tag goes back to your notes. `esc` goes back too. **Open Recent** lists the files that you have opened, here or in the app.

**Add to Inbox**, at the top right or behind `.`, copies the file into your notes with the pictures it shows. Tags, pins, note info and the Trash are for notes, so a file has none, and images cannot be added to it.

If something else changes the file while you have typing that is not saved, you are asked: **Keep Mine**, or **Use the File’s**. If the file is moved or deleted, you can save it again. Nothing is written until you answer, and if you leave without answering, what you typed is kept and offered the next time you open the file.

### Renaming, moving and deleting

Press `.` on a note for its menu, which has what the app's has: **Pin Note**, **Rename**, **Duplicate**, **Save as Template**, **Move To**, **Merge Into…**, **Tags**, **Link Mentions…**, **Copy Link**, **Show in Finder**, **Show Note Info**, **Show Earlier Versions**, **Export as Web Page…**, **Export as PDF…**, **Export as Word Document…** and **Move to Trash**. Choose with the arrows, or press the first letter of what you want, and then `↩`.

- **Rename** puts the note's name at the foot for you to change. Links to the note in your other notes are changed too. A daily note is called by its date and keeps its name.
- **Move To** lists your folders. Type a few letters to find one.
- **Merge Into…** [adds the note to the end of another](finding-and-linking.md#merging-two-notes) and puts it in the Trash. The box says what goes with it. Type a few letters of the other note, and press `↩`.
- **Move to Trash** does not ask, because `⌃Z` puts the note back. So does `⌃Z` after a move, a rename, a copy or a merge, and `⌃Y` does it again. It goes back through what you have done since you opened the terminal version.

### The order of a list

Press `S`, or click the list's name, to choose what it is in order of: the date the notes were edited, the date they were made or their name, and which way round. Each folder and tag keeps its own order, as in the app, and it is the same order in both. The daily notes are always by day, and only their direction can be chosen. Those with nothing written in them are left out, as in the app, until you press `c` or choose **Show Empty Daily Notes**. Links can be by the date they were saved, their title or their site.

### Several notes at once

Press `x` on a note to select it, move to another and press `x` again. `⇧↓` and `⇧↑` select the notes you go over. Then press `.` to pin, duplicate, move, tag or delete them together, or use the same keys as for one note. `esc` goes back to one note.

### Keeping a search

Press `⌃S` while you search, or with what it found in front of you, and give the search a name. It is then in the sidebar under **Searches**, here and in the app. Press `.` on it there to rename or remove it.

### Folders and collections

Go to a folder in the sidebar and press `.` for its menu. **New Folder** makes one inside it, and **New Folder** under `:` makes one at the top. **Rename**, **Move To** and **Move to Trash** do what they do for a note, to the folder and everything in it. Links to the notes in it follow, and `⌃Z` takes it back.

**Customise Folder…** opens a box with the folder's icon, its colour, a description and the [template](writing-notes.md#templates) that its new notes begin from. Go from one to the next with `↑` and `↓`. `←` and `→` change the icon, the colour or the template, or type the start of a name to find it. `↩` saves the box. The icon shows in the app, since a terminal has no room to draw it. The description is over the folder's notes, here and in the app.

Your collections are under **Links**. Press `→` on Links to see them, with **Unsorted** for the links that are in none. A collection has the same menu, and `u` saves a page in the one you are in. To put a saved link in a collection, press `.` on the link and choose **Move To**.

### Saved links

`4` lists your [saved links](saving-links.md), and `↩` shows the one you are on: its card, your note and the text of its page. Press `.` for its menu.

| Keys | What it does |
|------|--------------|
| `e` | Go to the page's text. If it is not saved yet, it is fetched first |
| `i` | Open its details: the title, your note, its collection, its tags and the description. `↩` saves them and `esc` does not. `⌃J` starts a new line in your note |
| `r`, `#` | Open the details at the title, or at the tags |
| `o` | Open the page in your browser |
| `=` | Highlight words in the page's text |

To highlight, press `=` and move to the first word with the arrows. Press `space`, move to the last one and press `↩`. Press `↩` inside a highlight to remove it, and `esc` when you have finished. You can also drag over the words with the mouse and press `↩`. The highlights are the same ones the app shows. They are listed above the page's text, where `tab` and `↩` go from one to its place in the page.

**Check for Dead Links** is in the menu under the list's name, which `S` opens, and behind `:`. The list says how far it is and then what it found, and those that have gone are under **Dead links**, below your collections in the sidebar. The details of one say why. What is found here shows in the app too. [Finding dead links](saving-links.md#finding-dead-links) says what counts as dead.

### Settings

Press `,` for Settings. The panes are the same as in the app, in the same order. Move to one with the arrows and press `↩` to go into it.

| Key | What it does |
|-----|--------------|
| `↑` `↓` | Go from one setting to the next |
| `space` or `↩` | Turn one on or off, or press its button |
| `←` `→` | Go through what one can be, such as the themes |
| `↩` | List everything it can be, or type a new name |
| `esc` | Go back to the panes, and then to your notes |

A change applies at once and is kept, in the app as well. A new shortcut is typed, such as `ctrl+alt+space`, instead of pressed. To keep your notes in another folder, choose **Change…** under **Notes folder**, then **Choose…**, and type its path or drop the folder on the terminal.

Under **Templates** each [template](writing-notes.md#managing-your-templates) has a row. Press `↩` to open it, or `.` for its menu: **New Note**, **Edit Template**, **Use For**, **Rename**, **Duplicate**, **Show in Finder** and **Move to Trash**. A ready-made one has **Remove** in place of the last two.

Opening the app at login, looking for updates and installing the `russmd` command stay in the app.

### Icon colours

**Icon Colour**, in the menu of Today, All notes, Inbox, Todo or Links, changes the colour of that row's icon here and in the app.

### Tags

Press `#` on a note for your tags, with a tick by those it has. Choose one to add it, or to take it off if it is ticked. Type a few letters to find a tag, or a new name to make one. The tag goes at the end of the note, as it does in the app.

To [rename or remove a tag](finding-and-linking.md#renaming-or-removing-a-tag) in every note at once, go to it in the sidebar and press `.` for **Rename Tag…** and **Remove Tag…**, or `r` to rename it. A box shows each line that will change, before and after. The arrows scroll it, `↩` makes the change and `esc` leaves everything as it was. `⌃Z` takes it back.

### The Trash

Go to **Trash**, at the foot of the sidebar, to see what has been deleted here or in the app, with the last first. A note there can be read. Press `.` for **Put Back**, which puts it where it was, or **Delete Now…**, which deletes it for good. **Empty Trash…** is in the menu of the Trash's own row, and under `:`. These two ask first, because nothing brings a note back after them.

### Writing in a note

Press `e` to write in the note you are reading. Its markdown is shown as it is typed. What you write is saved a moment after you stop, and `esc` saves it and goes back to reading. If you changed the note's title, its file is then renamed to match, as in the app.

| Keys | What it does |
|------|--------------|
| `esc` | Save, and go back to reading |
| `⌃S` | Save now |
| `⌃Z`, `⌃Y` | Undo, redo |
| `⇧` with the arrow keys | Select. You can also drag with the mouse |
| `⌃C`, `⌃X`, `⌃V` | Copy, cut and paste. What you copy is on the clipboard too, if your terminal allows it, and `⌘V` pastes from it |
| `⌃F` | [Find, and replace](#finding-in-a-note) |
| `⌃O` | Open the [menu of the text](#the-menu-of-the-text). A right click does too |
| `tab`, `⇧tab` | Move an item of a list in or out. In a table, go to the next cell or the one before |
| `↩` | In a table, make a new row |
| `⌥←`, `⌥→` | Go back or on by a word, if your terminal sends `⌥` |

**To format some text,** select it. A bar comes up over it, and the key for each format is the mark it writes. What the text already has is tinted. Press its key again to take it off. A click on the bar does the same, and `esc` puts the bar away.

| Keys | What it does |
|------|--------------|
| `*`, `_`, `~` | Bold, italic, strikethrough |
| `=`, `` ` `` | Highlight, code |
| `[` | Make it a link, or change where one goes |
| `#` | Make its lines a heading. Again for the second level and the third, and once more for none |
| `+`, `.` | Make its lines a bulleted or a numbered list |
| `-`, `>` | Make its lines todos, or a quotation |

`[` asks for the address where the bar was. Type or paste it, or a note's title in double square brackets, and press `↩`. If the words are a link already, its address is there to change, and with nothing left there (`⌃U` clears it) `↩` takes the link off. `esc` leaves it as it was.

`↩` in a list or on a todo starts the next one, and on an empty one it ends the list.

To choose the colour of [highlighted words](themes-and-settings.md#highlight), press `:` and choose **Highlight Colour**. The app uses it too.

**To put something in the note,** type `/` on an empty line. A list comes up with headings, lists, a table, callouts, diagrams, today's date and more. Type a few letters to narrow it, and press `↩`. **Table…** shows a grid: the arrow keys choose how many columns and rows, and `↩` adds the table. **Link to Note…** lets you find the note. `esc` puts the list away and leaves the slash.

**To add an image or a file,** type `/image`. **Image or File…** asks for its path: type it, or drop the file on the terminal. **Image from Address…** fetches an image from the web. Both are copied into your notes folder, as they are in the app.

**A list also comes up as you type** some things that Russ.MD can finish. `↩` or `tab` takes what is chosen, and `esc` leaves what you typed.

| Type | What is offered |
|------|-----------------|
| `[[` | Your notes, to link to |
| `#` after a name in `[[` | The headings of that note. `[[#` has those of the note you are in |
| `#` and a letter | Your tags |
| `due:`, `every:` and `status:` in a todo | Days, how often it repeats, and the columns of the board |
| `> [!` | Callouts |
| `:` and two letters | Emoji |

Cells copied from a spreadsheet are pasted as a table, or into the table you are in.

#### The menu of the text

Press `⌃O`, or right-click, while you write. On a misspelt word, which is underlined in red, it begins with what the word may have been meant to be, and with **Learn Spelling** and **Ignore Spelling**. In a table it has **Table**, to add, move, delete and align rows and columns. **Copy with Formatting** copies what you selected so that it goes into Mail or Word formatted, and **Paste with Formatting** [turns what you copied from a web page or a document into markdown](writing-notes.md#copying-and-pasting-with-formatting), which `⌘V` in a terminal cannot do. Both need the clipboard of the Mac that `russmd` runs on, so they cannot be used over SSH. With something selected, **Move to New Note…** [puts it in a note of its own](finding-and-linking.md#moving-text-to-a-new-note) and leaves a link. The note is closed first, so `⌃Z` takes the whole change back. **Commands…**, or `:`, lists every command for the text by its name. Spelling is checked if it is in the app, in **Settings → Editor**.

Paste the address of a web page or a video on a line of its own and it becomes a [card](writing-notes.md#links-as-cards) a moment later, as it does in the app. `⌃Z` brings the address back. Move onto a card to see and change its markdown. An address that is already in a note stays as it is: cut it and paste it again to make it a card.

**Toggle Typewriter Scrolling** keeps the line you are writing at the middle of the page, and **Toggle Dimming of Other Paragraphs** fades all but the paragraph you are in. Both are under **Commands…** in the menu of the text, in `:` and in **Settings → Editor**, and are [the same settings as the app's](writing-notes.md#the-two-editor-styles).

The text replacements you have set in macOS [work here too](writing-notes.md#text-replacements). `⌃Z` straight after one gives you back what you typed.

If the note is changed somewhere else while you have unsaved words in it, both are kept: the note as it was changed, and yours in a copy beside it, which you go on writing in. A very long note, of about a megabyte, is not opened here.

`E` opens the note in the editor named in `$VISUAL` or `$EDITOR`, or `vi` if there is none. For Visual Studio Code, use `code --wait`, so that Russ.MD knows when you have finished.

### Using the mouse

Click a place, a note or a todo to choose it, and click it again to go to it. Click a box to tick it, a link to follow it, the arrow beside a folder to open it, and **Search** to search. Click the list's name to change its order. Right-click a note, a todo or a row of the sidebar for its menu. Drag over a saved page to choose words to highlight, drag a todo on the calendar to another day, or drag the map in [Explore](#explore). `⌥`-click notes to select several, if your terminal passes that on. The wheel scrolls the column it is over.

While the terminal version has the mouse, the terminal does not select text with it. Press `m` first, or hold the key your terminal has for this: `fn` in Terminal and `⌥` in iTerm2.

### How it looks

To have it open without the sidebar or the list, turn them off in **Settings → Terminal**.

It is in Pro Dark until you choose another theme in **Settings → Terminal**, here or in the app. Every theme the app has is there, your own included, and **Use the app’s theme** keeps the two the same. A change shows at once in a terminal that is open. If the app follows macOS between light and dark, the terminal takes that up when it is next opened.

## What to know

- What a note said before a change is kept, as it is for a change in the app. See [Earlier versions of a note](finding-and-linking.md#earlier-versions-of-a-note).
- If you are typing in today's note in the app at the very moment a command adds to it, both are kept: the command's in the note, and yours in a copy beside it. See [How your notes are kept](how-notes-are-kept.md).
- The command does what you could do yourself. The limits in **Settings → AI access** are not for it. See [AI assistants](ai-assistants.md#what-keeps-this-safe).
- Set `NO_COLOR=1` for no colours.
