# Unreleased

What has changed on `main` since the last release. A change that a user of the app would notice is added here in the commit that makes it. When a release is cut, this becomes `docs/releases/<version>.md`, the text of the GitHub Release, and this file goes back to the empty headings below.

## New

- **Leave notes out of a search** with a `-`: `budget -draft` finds the notes about the budget that do not mention a draft. It works before a phrase in quotes, a tag and everything below.
- **Search in one folder** with `in:Work`, or `in:"Big Project"` for a name with a space in it.
- **Find the notes with something left to do** with `todo:open`, or something done with `todo:done`. The todos are listed under each note.
- These filters work in the app, in searches you keep, in `russmd search`, in the terminal version and for AI assistants.
- **See a note's other front matter fields** under its tags, in Read, Inline and the terminal version. An author, a date or a list of people is shown as you wrote it. To change one, click it in Inline.
- **Paste with formatting.** `⌥⇧⌘V`, or **Edit → Paste with Formatting**, turns what you copied from a web page, an email or a document into markdown, with its headings, lists, tables, links and code. Pictures from the web are saved with your notes. `⌘V` still pastes the words alone. In the terminal version it is in the menu of the text, `⌃O`.
- **Copy with formatting.** Text you copy from Inline, Read or a saved page goes into Mail, Pages or Word with its formatting, and is plain text everywhere else. The terminal version has **Copy with Formatting** in the menu of a note and of the text.
- **Export as Word Document…** saves a note as a `.docx` that you can go on working on in Word. Headings, lists, tables, footnotes and quotations are Word's own, todos have boxes you can tick, and diagrams and formulas are pictures. It is beside the other exports in the **File** menu, the note's menu, the command palette and the terminal version.
- **Typewriter scrolling** keeps the line you are writing at the middle of the page. Turn it on with **View → Use Typewriter Scrolling** or in Settings → Editor. It works in Source, Inline and the terminal version.
- **Dim other paragraphs** fades all but the paragraph you are writing, in the same three places. It is in the **View** menu and in Settings → Editor.
- **Your macOS text replacements work in notes.** Type a shortcut you have set in System Settings → Keyboard, such as `omw`, and a space or a full stop, and it is replaced. `⌘Z` gives you back what you typed. Code and links are left alone. They work in quick capture and the terminal version too, and can be turned off in Settings → Editor.
- **Link to a heading without typing it out.** Type `#` after a note's name in `[[` and its headings are offered. Part of the name is enough: `[[kick#` finds the headings of Project kickoff. `[[#` has those of the note you are in. It works in Source, Inline and the terminal version.
- **A note can go by other names.** List them under `aliases:` in its front matter, as in Obsidian, and links, `⌘K`, search and what is offered after `[[` all find the note by them. It works in the terminal version and for `russmd show` too.
- **Make links of the places that name a note.** The Links tab of note info says how many times other notes name this one without a link, such as "3 mentions". Click it, or choose **Link Mentions…** in the note's menu, and tick the places to link. Your sentences read the same, and one `⌘Z` takes it all back. It works in the terminal version too.
- **Merge two notes.** **Merge Into…** in a note's menu adds it to the end of another note, under its title, and puts it in the Trash. Links to it, and to its headings, still work. Its tags and other front matter are not added, and the sheet shows you what is left behind.
- **Your todos as a board.** The third button at the top right of Todo shows them in columns: To do, Doing and Done. Drag a card to another column, or choose from **Status** in its menu. The column is written in the todo as `status:doing`, so it stays in your note. Name your own columns in **Settings → Todos**. The terminal version has the board too, on `D`.
- **Notes as a board.** The new button at the top of the note list shows a folder or a tag as a board, with a column for each `status` its notes have in their front matter. Drag a note to another column, or choose from **Status** in its menu, and that line of the note changes. Add columns, and drag them into the order you want. The terminal version has it too, on `B`.
- **See the todos of one folder or tag.** The menu at the top left of Todo chooses which are shown, in the list, the calendar and the board alike. In the terminal version it is `f`.
- **AI assistants can see a todo's column,** and with **Full editing** they can move it to another. Each move is listed under Changes made by assistants.
- **Add selected text from any app.** Right-click it and choose **Services → Add to Today’s Note in Russ.MD**. It goes into today's note under the time, and a notification says so.
- **Undo on the Todo page.** `⌘Z` takes back a tick, a move to another column, another day or a repeat, and `⇧⌘Z` does it again. In the terminal version it is `⌃Z` and `⌃Y`.
- **Move text to a new note.** Select some text and choose **Move to New Note…** from its menu or the **Edit** menu. The text goes to a note of its own and a link takes its place. If it begins with a heading, that is offered as the title. One `⌘Z` in the sidebar takes back either of these, and both work in the terminal version too.

## Changed

- Drag a todo on the calendar and all of it goes with the pointer, with its note and its day. Before, it was a label with its name. The terminal version shows it too.
- In a todo, `status:` and a word after it now say its column on the board, and are not shown among its words on the Todo page.
- In the terminal version, `D` on Todo goes from the calendar to the board, and then to the list.
- A search that has a `-` before a word now leaves that word out. Put it in quotes, as in `"-5"`, to look for it as it is. This applies to searches you have kept too.
- When you search for a misspelt word in part of your notes, it is only put right if the word is in none of them. Before, `budget changed:today` could offer a different word when "budget" was only in older notes.
- Link previews for russ.md now show a sample Markdown note with a Search API release checklist.

## Fixed

- In the terminal version, a todo you had already clicked on the calendar can be dragged to another day. Before, pressing on it opened its note.
- A printed note has the highlight colour you chose in Settings. Before, it always had the yellow one.
- A link to a heading in the note you are in, `[[#Agenda]]`, is shown as "Agenda" in the note list and the terminal version. Before, it had a `#` in front.
- In the terminal version, a note's history says "You changed a tag" when you did. Before, it said "You edited".
