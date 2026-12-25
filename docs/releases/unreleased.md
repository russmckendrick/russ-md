# Unreleased

What has changed on `main` since the last release. A change that a user of the app would notice is added here in the commit that makes it. When a release is cut, this becomes `docs/releases/<version>.md`, the text of the GitHub Release, and this file goes back to the empty headings below.

## New

- **Due dates.** Give a todo a day by ending it with `due:tomorrow`, `due:friday` or a date. The Todo page puts what is overdue, due today and coming up above the rest, and a click on a day changes it. The day is written in the note as `due:2026-12-28`. A time, `at:15:30`, can go beside it.
- **Reminders.** Russ.MD says what is due in a macOS notification: once a morning for the day's todos and what is overdue, and at its time for a todo that has one, with **Mark as Done** on it and a choice of being reminded again in 10 minutes or an hour. **Settings → Todos** has the switch, the time of the morning's, and how long before its time a todo is said. Reminders come while the app is running, which it is with its window closed.
- **A calendar of todos.** The Todo page can be a month or a week instead of a list. Drag a todo to another day to move it, and click a day to add one there. Todos with no day are under it, to be dragged to one.
- **Repeating todos.** End a todo with `every:week`, or a day, a weekday, `friday`, `2-months` or a year. When you tick it, the next one is written above it with its new day. The menu on a todo's day has **Repeat** too.
- **Maths.** Write a formula between dollar signs, `$x^2$`, or by itself between lines of `$$`, in LaTeX's notation. It is drawn in Inline and Read, in web pages and in PDFs. Prices such as $5 and $10 stay as they are.
- **Templates.** A note in the `Templates` folder is the start of others: **File → New from Template**. **Settings → Templates** shows yours, has four to begin with, and lets a template of your own be the layout of each new daily note. A folder can have one too, in **Customise Folder…**, that every new note in it starts from.
- **Find and replace** in a note, with `⌥⌘F`. Replace one match or all of them, and `⌘Z` takes it back.
- **Bring your links with you.** **File → Import Links…** reads the bookmarks a browser or Raindrop exports. Folders become collections, and tags, notes and dates come too.
- **Show a note inside another.** Put `![[Project kickoff]]` on a line of its own and the note is drawn there, or one section of it with `![[Project kickoff#Agenda]]`. It keeps up with the note it shows.
- **Fold headings** in Inline and Read. Rest the pointer on a heading and click the arrow beside it, or press `⌥⌘[`. **View → Headings** folds or opens them all.
- **Keep a search.** The bookmark in the search field keeps it in the sidebar under a name of its own. They are in the terminal version too.
- **Search by when a note was changed**, with `changed:today`, `changed:week`, a month or a date.
- **Tag notes from a menu.** Right-click a note, or several, and choose **Tags**. **Add Tag…** makes a new one.
- **Tags are suggested** as you type `#`, with how many notes have each.
- The search on the Links page looks in the text of saved pages too, and shows the line it found. `⌘F` finds words in the page you are reading.
- A **Help** menu, with the guide, the keyboard shortcuts, troubleshooting and the release notes.
- AI assistants can add a todo, with a day, and save a web page to Links. Both need **Read and add**. The tasks they list have their days.
- `russmd todos` shows when each is due and how often it repeats, and `russmd todo` takes a day.

## Changed

- **The terminal version has three columns**, as the app has: a sidebar with your folders, tags, kept searches and links, the list, and the note. `←` and `→` go between them, so the daily notes before and after are now `[` and `]`. `b`, `v` and `z` hide the sidebar, the list or both, and **Settings → Terminal** sets what it opens with.
- Quick capture opens on the screen your pointer is on, and not always on the main one.
- **Search is more forgiving.** `invoices` finds "invoice", and a word with a slip in it, `budgte`, finds the nearest word in your notes and says so. Put a word in double quotes to look for exactly that. The same goes for `russmd search` and AI assistants.

## Fixed

- Highlight (`⇧⌘H`) on an empty line under a paragraph no longer turns that paragraph into a heading, and Strikethrough on an empty line no longer turns what follows into code. There the marks are written with a space between them, already selected, so what you type takes its place.
- A footnote with text after it is no longer drawn twice in Inline.
- Highlights in a saved page change colour with the theme while the page is open. They kept the old theme's colour until the page was opened again.
