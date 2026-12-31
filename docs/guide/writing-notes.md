# Writing notes

A note is a markdown file. You type, and it is saved. This page covers making notes, how they get their names, formatting, todos, tags, images, folders and the Trash.

## Making a note

Press `⌘N`, choose **File → New Note**, or click the button with a pen at the top of the note list.

The new note goes in the folder you are looking at. If you are looking at **Today**, **All notes** or **Inbox**, it goes in `Inbox`. It starts with a heading mark, `# `, ready for a title. The file is made when you first type something, so a note you change your mind about leaves nothing behind.

## Templates

A template is a note that others start as a copy of. Four are ready-made, Meeting, Project, Weekly review and Book notes, and you can change them and make your own.

To start a note from one, press `⌥⌘N`. Each template is shown as a small page. Click one, or type part of its name and press `↩`. The top of the panel says which folder the note will go in. A new note with nothing in it also offers a few: click one, or start typing and they go.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/templates-dark.png">
    <img src="../images/templates-light.png" alt="The panel for choosing a template, with each one drawn as a small page">
  </picture>
</p>

You can also right-click the **New note** button, right-click a folder and choose **New Note from Template…**, or use **File → New from Template**.

### Making your own

- **From a note you have.** Right-click it and choose **Save as Template**. You get a copy, ready to change, with the title left out and the todos unticked and without their dates. Your note stays as it is.
- **From nothing.** Choose **New Template** at the foot of the panel, or in **Settings → Templates**.
- **From another.** In **Settings → Templates**, click a template to open it and change it. To keep the one you started from, choose **Duplicate** first.

A bar at the top of a template has what you need while you write it:

- **Insert** adds something that is filled in when a note is made, such as today's date.
- **Use For** makes new daily notes, or every new note in a folder, start from this template. Folders inside that folder are not affected.
- **New Note** starts one, so you can see how it comes out.

### Managing your templates

**Settings → Templates** has all of them, as small pages. **Manage Templates…** in the panel, and in **File → New from Template**, opens it. Click a template to change it, or click the three dots beside its name to:

- start a note from it
- choose what it is used for, with **Use For**
- rename or duplicate it
- show its file in the Finder
- move it to the Trash

A ready-made template is part of the app until you first change or rename it. It then becomes a file of yours, and the app never writes over it. **Remove** takes a ready-made one off the list. One that you remove or delete does not come back by itself. Click **Put Back** under the templates to list the missing ones again.

Your own templates are files in the `Templates` folder in your notes folder. That folder is not in the sidebar or in **Move To**, and your templates are not in **All notes**. Search and `⌘K` still find them. You can change which folder it is under **Where templates are kept**.

### Words that are filled in

**Insert** writes these for you, and you can type them yourself:

| Word | What it becomes |
|------|-----------------|
| `{{title}}` | Nothing. It is where the caret starts |
| `{{day}}` | The date in words, such as Friday 25 December 2026 |
| `{{date}}` | The date, such as 2026-12-25 |
| `{{time}}` | The time, such as 14:32 |
| `{{yesterday}}` and `{{tomorrow}}` | Those dates. `[[{{yesterday}}]]` links to the daily note before |

Todos in a template are left out of **Todo**. Renaming a template changes its file and not its heading.

### A layout for daily notes

Choose **Daily Notes** under **Use For** in a template's bar, or in **Settings → Templates** pick one beside **New daily notes start as**. Each new daily note is then made from it. **New Template from Russ.MD’s own** in that menu makes one that starts as the layout you have now. Notes you already have are not changed. In a daily note the days are those of the note, so `{{date}}` in tomorrow's note is tomorrow.

## Titles and file names

A note's title is its first `# ` heading. If it has no heading, the title is its first line of text, passing over lines that are only HTML tags or comments. The title is what the note list shows, and it is also the file's name.

When you change the heading, the file is renamed to match. This happens about two seconds after you stop typing, not on every key. Some rules about the name:

- These are left out of the name: `/`, `:`, `\`, and a full stop at the start. So are `#`, `|`, `[` and `]`, because a wiki link treats them as its own marks. A note titled `Q# Plan` is the file `Q Plan.md`.
- A note with no title yet is `Untitled.md`.
- If the name is taken, ` 2`, ` 3` and so on are added.
- Daily notes keep their date as their name whatever their heading says.
- A file you rename yourself, in the Finder or another program, keeps the name you gave it. The app only renames a file after you change its heading in the app.

Every wiki link to a renamed note is rewritten to match, in every note. See [Finding and linking](finding-and-linking.md#wiki-links).

## Saving

There is no Save command. A note is saved less than a second after you stop typing, and whenever you leave it, open another note or quit. Every save writes a whole new file and then swaps it in, so a crash cannot leave half a note. See [How your notes are kept](how-notes-are-kept.md).

## The two editor styles

By default the editor shows your markdown as written, with the marks kept in view: headings and bold in bold, and headings, link text, addresses, inline code, HTML and the code in fenced blocks in your theme's colours. A code block inside a quotation is not coloured there.

Source uses the full pane. Fold arrows beside headings let you hide and reveal sections. The line numbers and the line and column indicator can be turned off separately in [Settings → Editor](themes-and-settings.md#editor).

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/source-dark.png">
    <img src="../images/source-light.png" alt="Source with numbered Markdown lines, fold arrows and the cursor position">
  </picture>
</p>

Choose **Source** or **Inline** at the top of the note, in the View menu or through `⌘K`. Inline shows the formatting marks around the words you are editing. Complex blocks and long paragraphs can show the whole block’s Markdown while the caret is in them. What you select stays formatted. The app remembers your choice. **Read** shows the rendered note and `⌘E` switches between Read and your last editor.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/inline-dark.png">
    <img src="../images/inline-light.png" alt="The same daily note in Inline with formatted headings, checkboxes and code">
  </picture>
</p>

Switching views keeps the same section in sight. The insertion point stays where you left it. If you scroll away and start typing, the editor returns to it.

Choose **View → Use Full Width** to use the space between the page margins in Inline and Read. Source always uses the available width. **Use Saved Line Width** restores your previous width. You can also change this in **Settings → Editor**.

Two more things in **View** can make a long note easier to write, in Source and Inline. Both are off to begin with, and are in **Settings → Editor** too.

- **Use Typewriter Scrolling** keeps the line you are writing at the middle of the page. Clicking or scrolling leaves the page where it is, and the line comes back to the middle when you type.
- **Dim Other Paragraphs** fades everything but the paragraph you are writing. A list counts as one paragraph. Click anywhere to bring another one forward.

Inline and Read keep single line breaks in prose. One blank line between blocks shows as a small gap, and any more show as empty lines. Click a blank line in Inline to type there. Footnote numbers take you to the definition and the return arrows take you back.

Select some text in Source or Inline and a bar comes up beside it. The first part is for words: bold, italic, strikethrough, highlight, code and link. The second is for whole lines: headings 1 to 3, a bulleted or numbered list, a todo and a quotation. What the text already has is tinted. Press it again to take it off. `esc` hides the bar and keeps the text selected.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/formatting-dark.png">
    <img src="../images/formatting-light.png" alt="A word selected in Inline, with the formatting bar above it">
  </picture>
</p>

In the inline style:

- A link is a link. Click it to follow it, and rest the pointer on it for a moment to see where it goes, with an **Edit** button to change that.
- Selected text stays as it is drawn, so you can see each format as you apply it. What you copy is markdown.
- Double-click and drag to select whole words, or triple-click and drag to select lines.
- An image or a file on a line of its own stays drawn when you click it. [Changing an image or a file](#changing-an-image-or-a-file) says what you can do with it.

The keys for writing work the same in both styles.

### Folding headings

In **Source**, look beside the line numbers. A down arrow is visible even before you move the pointer over a section. Click it to hide the section. The arrow now points right. Click again to reopen it. You can also fold fenced code and front matter.

In this example the Todo heading stays on line 2. The next visible line is 6 because the three todos are folded. The file is unchanged.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/source-folded-dark.png">
    <img src="../images/source-folded-light.png" alt="Source with a right-facing arrow at line 2 and the three Todo lines hidden">
  </picture>
</p>

In **Inline** and **Read**, move the pointer over an open heading to reveal its arrow. A folded heading keeps its arrow visible.

`⌥⌘[` folds the heading you are writing under. Press it again to fold the one above that. `⌥⌘]` opens the heading the caret is on. **View → Headings** has both, with **Fold All** and **Unfold All**.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/folding-dark.png">
    <img src="../images/folding-light.png" alt="A note with three headings folded, each with an arrow beside it, and one open">
  </picture>
</p>

Folding changes nothing in the note. Finding a word, following a link to a heading or moving the caret into the text opens the heading again. What you fold is remembered on this Mac. Source has its own temporary folds in the gutter, including code blocks. Exported pages and PDFs always show the whole note.

## Formatting

You format by typing markdown, or with keys.

| Press | What it does |
|-------|--------------|
| `⌘B` | Bold: puts `**` round the selection, or takes it off |
| `⌘I` | Italic: puts `*` round the selection, or takes it off |
| `⇧⌘H` | Highlight: puts `==` round the selection, or takes it off |
| `⌘L` | Makes the line a todo, ticks it, or opens it again |

**Format** also has **Strikethrough**, **Code**, **Link**, **Heading 1** to **Heading 3**, **Bulleted List**, **Numbered List** and **Quotation**, with no key. **Strikethrough** puts `~~` round the selection and **Code** puts backticks round it. The lines you select become headings, lists or a quotation, and choosing the same again makes them plain.

**To make a link,** select the words and choose **Link**. Type or paste the address where the bar was, and press `↩`. `example.com` is enough for a site. For a link to a note, type its title in double square brackets, such as `[[Budget 2027]]`. On words that are a link already, **Link** has the address there to change, with **Remove** beside it, and **Remove Link** is in **Format** too. `esc` leaves the link as it was. If you select a web address by itself, it becomes the address, with the caret where the words go. With nothing selected, **Link** writes `[]()` for you to fill in.

With nothing selected, `⌘B`, `⌘I` and `⇧⌘H` write an empty pair with the caret in the middle. Press the key again there and the pair goes. On an empty line right under a paragraph, the highlight has a selected space in the middle, because `====` there would make the paragraph a heading. What you type takes the place of the space. Press the key at the end of emphasised words and the caret steps over the closing mark. Each press is one step for undo. None of them does anything in the read view, in a fenced code block or in the front matter.

### Adding things with a slash

On an empty line in Source or Inline, type `/`. A list comes up with headings, lists, a todo, a table, an image or a file, a link to a note, a callout, a diagram, a code block, a formula, a divider, and today's date and the time. Type a few letters to narrow it: `/tab` finds the table and `/warn` the warning callout. Press `↩` or click to put it in. Beside each is how it is written in markdown.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/slash-dark.png">
    <img src="../images/slash-light.png" alt="The list that a slash brings up, under the line it was typed on">
  </picture>
</p>

**Table…** then asks how big it is to be. Move over the grid and click, or use the arrow keys and press `↩`. The first row is the header.

Press `esc` if you wanted the slash. A line such as `/usr/bin` is left alone.

### Todos

A todo is a line that begins `- [ ]`, or `- [x]` when it is done. `⌘L` on a line that is not a todo makes it an open one. On an open todo it ticks it, and on a ticked one it opens it again. With several lines selected, lines that are not todos are made todos first. When all are todos they are all ticked, and when all are ticked they are all opened. A todo can have [a day it is due](daily-notes-and-capture.md#due-dates), and can [repeat](daily-notes-and-capture.md#repeating-todos).

Press `↩` at the end of a todo to start another under it. Press `↩` again without typing anything to stop. Bulleted and numbered lists do the same, and `⇧↩` starts a new line without a mark.

In Inline and Read, click a todo’s box to complete it. The todo stays in the note with its text struck through. Click again to reopen it and the tick draws backwards.

### Tables

A table is written as GitHub writes one: a header row, a row of dashes, then the rows, with `|` between the cells.

```markdown
| Name | Age |
| --- | --- |
| Ann | 30 |
```

You don't have to type all of that yourself.

- **Format → Insert Table…**, or `/table` on an empty line, asks how many columns and rows you want and puts an empty table on lines of its own after the caret's line, with the caret in the first cell.
- While the caret is in a table, `⇥` goes to the next cell and selects what is in it, and `⇧⇥` goes back a cell. `⇥` in the last cell adds a row. `↩` starts a new row below the caret's. `↩` on an empty last row takes that row away and leaves the table, with the caret on a line of its own below it. `⇧↩` still breaks the line.
- **Format → Table**, also on a right click in a table and in the palette, adds a row above or below, adds a column to the left or right, deletes the row or the column, moves the row up or down or the column left or right, and aligns the column left, centre or right, which writes the `:` marks in the row of dashes.
- Cells copied from Numbers, Excel or Google Sheets become a table when you paste them with `⌘V`, the first row the header. Pasted into a table, they fill its cells from the caret's, and rows and columns are added as needed. A `|` in a cell is written `\|` so that it stays in its cell.
- **Format → Convert to Table** turns the selected lines of comma or tab separated text into a table, the first line the header. A value in quotes may hold a comma.

A row these write has one space either side of each cell's text, and every other row keeps its spacing. **Format → Table → Tidy Table** pads each column to its widest cell, so the columns line up in a monospaced font, as in another editor or on GitHub. They don't line up in the source style, which uses the note's font. The read view draws the table as a grid either way.

In the inline style the table stays a grid while you edit it. Click a cell and type: the bars and the row of dashes are hidden, and each cell shows its own markdown, so `**bold**` shows its stars. The arrow keys move within a cell and on to the next, and `↑` and `↓` move to the cell above or below. `⌫` at the start of a cell and `⌦` at its end do nothing, so cells are not joined by mistake, and a `|` you type is written `\|` so that it stays in its cell.

The table keys and commands work in a table at the left edge or in a list. A table in a block quote is left alone, and so is anything that looks like a table in a fenced code block.

### What markdown works

Russ.MD reads CommonMark with the GitHub extensions: headings, lists, block quotes, links, images, tables, task lists, strikethrough, footnotes and fenced code. A fenced block marked `mermaid` is drawn as a diagram. See [Diagrams](#diagrams).

It also reads highlights, which are written `==like this==`. Obsidian, Bear, Typora and iA Writer use the same marks. An app that does not know them shows the equals signs. Put them right against the words, as with `**`. Text such as `x==1 and y==2` is left as it is. Choose the colour they are marked with from **Format → Highlight Colour**, or in [Settings](themes-and-settings.md#highlight).

### Callouts

A callout is a quotation that begins with one of five markers on a line of its own, as on GitHub:

```markdown
> [!TIP]
> Press `⌘K` for any command.
```

The markers are `[!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]` and `[!CAUTION]`. The read view and the inline style draw each as a card with its own colour and icon. In another app that does not know them, a callout is an ordinary quotation.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/callouts-dark.png">
    <img src="../images/callouts-light.png" alt="A note with a green tip, an orange warning and a card showing the first page of a PDF">
  </picture>
</p>

- Type `> [!` and choose from the list.
- Or choose **Format → Insert Callout**. It makes the selected lines a callout, or starts an empty one. The palette has the five as commands too.

A callout inside a list or another quotation, or with words after its marker, is shown as a quotation.

### Copying and pasting with formatting

To keep the formatting of something you copied from a web page, an email or a word processor, choose **Edit → Paste with Formatting** or press `⌥⇧⌘V`. Its headings, lists, todos, tables, quotations, code, links, bold and italic become markdown. Fonts, sizes and colours are left behind. `⌘V` pastes the words alone.

- `⌘Z` takes the whole paste back.
- Pictures from the web arrive a moment after the text. Each is fetched once and saved in `assets/`, like [an image you add by its address](#images). If one cannot be fetched, the note keeps its web address and the app tells you.
- In a table, in code and in front matter, only the words are pasted.
- A character that markdown would act on, such as a `*`, or the `#` of a word that would become a tag, gets a `\` before it where it needs one, so that the text reads as it did on the page.
- It works in the capture panel and the menu bar's quick entry box too.

Text you copy from a note takes its formatting with it. Select it in the inline style, the read view or a saved page, press `⌘C`, and paste it into Mail, Pages or Word. An app that takes only plain text gets plain text. In the source style you copy the markdown itself.

A link to another note is copied as its words, and an image from your notes folder as its description, because neither can be opened from another document.

### Emoji

Write an emoji by its GitHub name between colons, such as `:tada:` or `:rocket:`. The read view, the inline style and the note list show the emoji; the note keeps the name. After `:` and two letters, the names that fit are offered. `↩` writes the one chosen.

A name in code, or one that GitHub does not have, is left as it is written.

### Tags

Type `#` and a name anywhere in a note's text to tag it: `#reading`, or `#work/clients` to nest one tag in another. The tags you have are suggested as you type. The note is then listed under that tag in the sidebar, and a search for `#reading` finds it. The app never adds or changes a tag for you, and it never changes a note's front matter. [Finding and linking](finding-and-linking.md#tags) has the rules for what counts as a tag, including tags in front matter.

A `#` followed by a number is not a tag, but a colour such as `#fff` is. Put a colour in code, `` `#fff` ``, to keep it as text.

## Maths

Write a formula between dollar signs, in the notation of LaTeX: `$A = \pi r^2$`. For one that stands by itself, put `$$` on the lines before and after it:

```markdown
$$
x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}
$$
```

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/maths-dark.png">
    <img src="../images/maths-light.png" alt="A note about tides in the Read view, with formulas in the text, in a table and by themselves">
  </picture>
</p>

The Inline and Read views draw it, and so do web pages and PDFs. In Inline, click it to change it. A formula by itself is drawn under its text as you type. A fenced block marked `math` works too.

Dollar signs in ordinary text are left alone, so "it costs $5 and $10" needs nothing special. If a price comes before a formula in the same paragraph, write it as `\$5`. A formula with a mistake in it is shown as you wrote it. One by itself has the reason under it.

Most of what KaTeX supports works: fractions, roots, sums, integrals, matrices, aligned equations, Greek letters and chemistry with `\ce{H2O}`.

## Diagrams

A diagram is [Mermaid](https://mermaid.js.org/) text in a fenced block marked `mermaid`. **Format → Insert Diagram** puts a small one in the note to start from: a flowchart, a sequence, state, class or entity relationship diagram, or a mind map.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/editing-dark.png">
    <img src="../images/editing-light.png" alt="A flowchart in the inline style with one shape selected, and a bar over it to add, change and remove">
  </picture>
</p>

In the inline style you can edit those six kinds in the drawing. What you do changes the Mermaid text in the note, and `⌘Z` takes it back.

- Click a shape, a line or a note in the diagram to select it. Click an empty part of the diagram to select the whole of it.
- Double-click a part to write on it, or select it and type. `↩` keeps what you wrote, `⇧↩` starts another line and `esc` leaves it as it was.
- Drag from one box to another to join them. In a mind map this moves the idea, with everything under it, to the other one.
- The bar over the diagram has the rest: **Add**, the shape or the kind of line, **Members** of a class or **Attributes** of an entity, **Reverse** for a line, the direction of the whole diagram, and a bin. A right click has the same.

Mermaid decides where each box goes, so a box cannot be dragged to a place. A change that Mermaid could not draw is not made, and the bar says so.

**Source** in the bar shows the Mermaid text, with the drawing under it as you type. This works for every kind of diagram, such as a Gantt chart or a pie chart. When the text has a mistake in it, the reason is shown above the last drawing that worked. Press `esc` to go back to the drawing.

If clicking a flowchart or one of the other five kinds only selects the whole diagram, there is something in its text the app does not know how to edit. Use **Source** for that one.

## Images

Three ways add an image to a note, all in the edit view:

- Copy an image and press `⌘V`. Image files copied in the Finder work too.
- Drag image files from the Finder onto the note. They go where you drop them.
- Choose **Edit → Add Image or File…**, or type `/image` on an empty line, and pick one.
- Choose **Edit → Add Image from Address…**, type the address of an image in the bar that opens, and press `↩`. Press `esc` to close the bar.

The image is saved in the `assets/` folder at the top of your notes folder, in a folder for the year and month, and the note links to it with an ordinary markdown image, such as `![](../assets/2026/12/2026-12-19-143212.png)`. So the note still shows the image in other markdown programs, and works offline.

- A pasted image has no name, so it is named for the moment you pasted it. A dropped or fetched one keeps its own name. A name that is already taken that month gets a number, and a file in `assets/` is never replaced. The `assets` folder is not shown in the sidebar.
- PNG, JPEG, GIF, WebP, SVG, BMP, TIFF and ICO are accepted from the clipboard, the Finder or an address. HEIC and AVIF photos can be added from the Finder.
- An animated GIF, WebP or PNG on a line of its own plays, and so does an SVG that goes from frame to frame, such as a terminal recording. It pauses while you use another window. With **Reduce Motion** on in System Settings you see a still picture. Other kinds of animated SVG, and very long recordings, stay still.
- An address is fetched once, when you add it, and never again. Nothing over 25 MB is taken. Use an address that begins `https://`. The app accepts `http://` too, but macOS may refuse to fetch it.
- In the read view, an image you added shows, and one whose address is on the web does not: it shows its description instead. Nothing is fetched when you read a note.

If you try to add an image in the read view, the app says **Images are added in the edit view**. Press `⌘E` and try again.

### Other files

Any file can go in a note, not only an image. Drag it from the Finder onto the note, or copy it in the Finder and press `⌘V`. The app copies it to `assets/`, where images go, and leaves the original where it was. A folder is refused, and so is a file over 500 MB.

On a line of its own, a file is shown as a card in the inline style and the read view:

- A PDF shows its first page. **Open** opens it in Preview, or in the app you have chosen for PDFs.
- A video shows a still, with its length beside its size. **Open** plays it in QuickTime Player, or in the app you have chosen for videos. MP4, MOV, M4V and 3GP files have a still. MKV, WebM and other kinds that macOS does not read have **Open** without one.
- Anything else shows its name, kind and size. **Show in Finder** takes you to it.

In the middle of a sentence it is a small chip with its name. In the note it is written as an image is: `![Lease.pdf](../assets/2026/12/Lease.pdf)`. Take away the `!` to have an ordinary link.

### Links as cards

Copy the address of a web page and paste it on an empty line. A moment later it becomes a card, with the page's picture on the left and its title, what it is about and the site on the right. A page with no picture has a card with the words alone. A YouTube or Vimeo video has a larger card, with its picture, its title and who made it.

**Open** opens the page, or plays the video, in your browser. In the read view a click anywhere on the card does the same.

- To keep the plain address, press `⌘Z` when the card appears. An address pasted in a sentence, a list or a quotation stays as it is.
- An address on a line of its own in the capture panel or the quick entry box, typed or pasted, becomes a card too, a moment after you save the entry.
- The app asks the site once, when you paste or when you save the entry, as your browser would if you opened the page. YouTube and Vimeo are told only which video. The picture is saved in `assets/` with your images. Reading the note fetches nothing, so the card works offline, and stays as it was if the page changes later.
- Some addresses stay plain links, and the app does not ask for them: one on your own Mac or network, and one that seems to hold a key, such as a link to reset a password. So does one that leads to a sign-in page or a file, and any you paste while you are offline.
- In the note a card is a picture with a link round it, or just a link, which other markdown programs show as they show any other.

### Changing an image or a file

In the inline style, click an image or a file's card to select it. It gets a ring and keeps its place, with a bar above it:

- **Description** is the text shown when the image cannot be, and the name on a file's card. Type it and press `↩`. `⇥` goes to it from the keyboard, and `esc` leaves it as it was.
- **Show in Finder** takes you to an image. A file's card has its own button.
- **Markdown** shows the line as it is written, in the space the image had. `↩`, `esc` or a click somewhere else brings the image back.
- The bin removes it from the note. The file stays in `assets/`.

| Press | With an image or a file selected |
|-------|----------------------------------|
| An arrow key | Goes to what is before or after it. The arrow keys also select it on the way past |
| `⌫` | Removes it from the note |
| `↩` | Starts a line below it, and `⇧↩` one above. Anything you type or paste goes on a line below too |
| `⌘C`, `⌘X` | Copies or cuts its markdown |

An image or a file in the middle of a sentence or in a list is part of that text, and shows its markdown with it.

## Folders

Folders are real folders. Make one with `⇧⌘N`, **File → New Folder**, or by right-clicking the sidebar. It is made at the top of your notes folder, called **New Folder**, with its name ready to type over.

Right-click a folder for **New Note**, **New Folder** (inside it), **Rename**, **Customise Folder…**, **Move To**, **Show in Finder** and **Move to Trash**.

A folder's name cannot be empty or start with a full stop, and cannot hold `/`, `:`, `#`, `|`, `[` or `]`.

### A folder's icon, colour and description

Right-click a folder and choose **Customise Folder…**. You can also run it from the palette (`⌘K`) while the folder is on show.

- **Search icons** finds an icon by its name or by what it is about, such as `travel` or `money`. Click one, or press `⇥` and use the arrow keys. The first is the plain folder, for going back.
- The row of colours beside the folder's name colours its icon. The first is no colour. The rest are the accents in **Settings → Appearance**, and a folder keeps its own whichever accent you use there.
- **Description** says what the folder is for, in up to 300 characters. It is shown above the folder's notes, and when the pointer rests on the folder in the sidebar.

Press `↩` or **Save** to keep them, or `esc` to leave the folder as it was.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/folder-dark.png">
    <img src="../images/folder-light.png" alt="The panel for a folder, with its colours, a grid of icons and a description">
  </picture>
</p>

They are kept in the app's own folder on this Mac, not with your notes, so they do not sync. They stay with a folder that you move, rename, delete or put back in the app. A folder that is renamed or moved in the Finder goes back to the plain icon with no colour or description.

An assistant that lists your folders is given their descriptions, but not those of [private folders](ai-assistants.md#private-folders).

## Moving notes and folders

Drag a note onto a folder in the sidebar. Or right-click it in the note list and choose **Move To**, then the folder. **Notes Folder** puts it back at the top. The button with three dots above the open note has the same menu, with note info, earlier versions, printing and the two exports added.

Drag a folder onto another folder to put it inside. Drop it on the **FOLDERS** label to put it at the top. **Move To** on a folder's menu does the same. Everything in the folder goes with it. A folder cannot go into itself or a folder inside it.

Links are kept working when you move things in the app: wiki links, ordinary markdown links and images are all rewritten. Moving a note in the Finder or another program cannot be followed, so links to it are left as they were.

## Renaming and duplicating

Right-click a note in the list and choose **Rename** to type a new title in its row. Press `↩` to keep it or `esc` to leave the old one. This changes the title line in the note and the name of its file, and links to the note follow. A daily note cannot be renamed, because its name is its date.

**Duplicate** makes a copy beside the note, called **Title copy**. Both are also in the **File** menu, for the open note.

## Several notes at once

In the note list, `⌘`-click notes to add them to the selection or take them out. `⇧`-click selects everything from where you began. From the keyboard, `⇧↓` and `⇧↑` add the next note, and `⌘A` selects every note in the list.

The sheet then says how many are selected. Dragging any of them, right-clicking any of them, `⌘⌫` and **File → Pin Note** act on all of them. `esc` goes back to one note. Search results and the Trash are gone through one at a time.

## Selecting no note

To put a note away, press `esc` in the note list or `⇧⌘A` from anywhere. You can also click the space below the last note, or right-click the note and choose **Deselect**. What you have typed is saved first.

You are then back at the place you were in: the calendar under **Today**, the page under **Todo**, **Links** and **Explore**, and an empty sheet everywhere else.

## Undoing a change to notes

`⌘Z` takes back the last move, rename, duplicate or move to the Trash, of a note, several notes or a folder, and a move to another column of a [board](#notes-as-a-board). It also takes back what you did last on the **Todo** page: a tick, another day, a repeat or another column. `⇧⌘Z` does it again. The **Edit** menu says what it would take back, such as **Undo Move**.

- The sidebar, the note list or the Todo page must have the keyboard. Click in one of them first if you have been typing. Inside a note, `⌘Z` undoes your typing.
- A todo goes back even if you have written elsewhere in its note since. If its own line has changed, it is left as it is and Russ.MD says so.
- Links that were rewritten are rewritten back. Now and then one comes back written another way, such as `../Reading/Plan.md` for `Plan.md`. It still goes to the same note.
- What you typed in a note after moving it is kept.
- **Delete Now…**, **Empty Trash…**, and changes to pins, to the columns of a board and to a folder's icon, colour or description, cannot be undone this way. Nor can a deletion from a notes folder on another disk, which goes to the Finder's Trash.
- The app keeps the last 50 changes and forgets them when it quits.

## The order of the list

Click the name at the top of the note list, or choose **View → Sort Notes By**. The list can go by **Date Edited**, **Date Created** or **Name**, either way round. Each folder remembers its own order, and so do **All notes** and each tag. A folder you have not sorted goes by the last edit, newest first. A folder you rename or move keeps its order. The date in each row is the date created when that is the order, and otherwise the date of the last edit.

- **Daily notes** go by their own dates, newest first, however recently each was edited, with a divider for each month. This is the list under **Today** and under the daily folder. The same button offers only **Newest First** and **Oldest First** here, and **Show Empty Daily Notes** while there are [any that are hidden](daily-notes-and-capture.md#moving-between-days). **All notes** leaves the daily notes out unless you click the eye at the top of its list, or choose **Show Daily Notes** from its button. Anything in that folder that is not a daily note comes at the end.
- The list beside the **Todo** page and the **Trash** keep orders of their own.
- Pinned notes come first in every order.

A note saved by version 0.0.5 or earlier may show the date it was last saved then as its date created, because those versions did not keep the original.

## Notes as a board

A folder can be shown as a board, with a column for each status its notes have. So can a tag. Use it for articles on their way to being published, applications you are waiting to hear about, or anything else that goes through stages.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/statuses-dark.png">
    <img src="../images/statuses-light.png" alt="A folder called Writing as a board, with the columns No status, idea, draft and published">
  </picture>
</p>

Choose a folder or a tag, then click the board button beside **New note**, or choose **View → Show Notes as a Board**. Do the same again to go back to the list. Each folder and tag remembers which you chose.

- Drag a note to another column, or right-click it and choose from **Status**. You can drag it from the list too.
- To move several, `⌘`-click them on the board or in the list, and drag any of them. `⌘Z` takes back the whole move.
- Click a note to open it. `esc` goes back to the board.
- **New Column** adds a column. Drag a column by its name to put it somewhere else, or right-click the name. A column with nothing in it can be removed.

The columns are whatever your notes say. A note's status is in its front matter, so it stays with the note and any app can read it:

```yaml
---
status: draft
---
```

Moving a note changes that line and nothing else in the note. A note with no front matter is given some. If the status is written in a way Russ.MD cannot change safely, such as a list, the note is left as it is and a message says so.

The order of the columns, and any that are empty, are kept in the app's own folder on this Mac, not in the notes.

## Pinning

Right-click a note in the note list and choose **Pin Note**. For the open note you can use **File → Pin Note**. Pinned notes sit at the top of the list under **PINNED**. The menu item then reads **Unpin Note**.

Which notes are pinned is kept in the app's own folder on this Mac, not in the notes. So a pin does not sync with them.

## The Trash

Russ.MD has a Trash of its own. What you delete goes there, not to the macOS Trash, and stays there until you delete it yourself.

**File → Move to Trash** moves the open note to the Trash. So does `⌘⌫`, but only when the caret is not in the text of the note. Inside the text, `⌘⌫` deletes to the start of the line. A note's right-click menu has **Move to Trash** too, and so does a folder's, which takes everything in it. You can also drag a note from the note list, or a folder from the sidebar, on to **Trash** at the foot of the sidebar.

Images and other files go with the note. One in `assets/` that the note shows goes to the Trash with it, unless another note mentions it, in which case it stays. If some note has not been downloaded yet, every one stays, because the app cannot tell whether that note shows it.

Click **Trash** at the foot of the sidebar, to see what is in it, the latest first. Its count is beside it. Click an item to read it, with its images. It cannot be changed while it is in the Trash. At the top right are two buttons:

- **Put Back** moves it back to the folder it came from, with its images. If a note of that name is there now, it comes back with a number after its name, and the app tells you.
- **Delete Now…** deletes it. The app asks first, because this cannot be undone.

Right-click an item in the list for the same two. **Empty…** at the top of the list deletes everything in the Trash, after asking. So do **File → Empty Trash…** and the right-click menu of the **Trash** row.

Nothing is deleted from the Trash unless you do it. Each notes folder has its own Trash: choose another notes folder and the list shows what was deleted from that one.

If your notes folder is on a different disk from your Mac's own, the app cannot keep what you delete, and it goes to the macOS Trash instead, as it did before. The app tells you when that happens. Notes deleted before this version are in the macOS Trash too.

## Spelling

Misspelt words are underlined by the macOS spelling checker, as you type. It uses the languages and learned words you already have on your Mac. Right-click an underlined word for the checker's guesses, **Learn Spelling** and **Ignore Spelling**. Ignoring lasts for that note until you quit the app.

Code, links, web addresses, wiki link targets, tags, front matter and the markdown marks themselves are not checked.

To turn it off, use **Settings → Editor → Check spelling while typing**.

## Text replacements

The replacements you have set in **System Settings → Keyboard → Text Replacements** work in a note, in quick capture and in the menu bar's box. Type the shortcut and then a space, `↩` or a punctuation mark, and it is replaced: `omw` becomes "On my way!". In a table, `⇥` does it too.

`⌘Z` straight after gives you back what you typed. Code, links, web addresses, tags and front matter are left alone.

Russ.MD does not correct words as you type, and does not change your quotes or dashes. To turn replacements off, use **Settings → Editor → Use your text replacements**.
