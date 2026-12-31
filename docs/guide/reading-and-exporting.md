# Reading and exporting

Every note can be shown as markdown you edit, or rendered as it reads. You can also print a note, share it, or export it as a web page or a PDF.

## Switching views

Choose **Source**, **Inline** or **Read** at the top of the note. Press `⌘E` or choose **View → Switch Between Edit and Read** to switch between Read and your last editor. Inline and Read keep your place when you switch.

## What the read view shows

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/diagram-dark.png">
    <img src="../images/diagram-light.png" alt="The read view drawing a Mermaid flowchart in the theme's colours">
  </picture>
</p>

- Headings, lists, block quotes, tables, links, footnotes and images.
- Code in fenced blocks, with syntax highlighting. Each block has a title bar with the name of its language, **Copy** and **Edit**. **Copy** puts the code on the clipboard, and then reads **Copied**. **Edit** goes to the block in the edit view, with the caret at the start of its code.
- Todos, with boxes you can click to tick or clear. The click rewrites `[ ]` to `[x]` in the note.
- Formulas between dollar signs. See [Maths](writing-notes.md#maths).
- Diagrams, drawn from Mermaid code. See below.
- Tags, each drawn as a small rounded label, a chip. A click on a chip lists the notes that have that tag.
- Front matter, if the note has any, above the title: its tags as one row of chips, and [its other fields](finding-and-linking.md#other-fields-in-front-matter) under them.

Links work as you would expect. A link to a web page opens it in your browser. A link to another note, including a wiki link, opens that note. A wiki link is drawn with its shown text, or its target, and with `›` before a heading.

Images show when they are files in your notes folder. A PDF is a card with its first page, and any other file is a card with its name, kind and size ([Writing notes](writing-notes.md#other-files)). A link you pasted on a line of its own is [a card too](writing-notes.md#links-as-cards). An image whose address is on the web is not fetched, and shows its description instead.

An image written as HTML, `<img>`, shows too. Where a `<picture>` has another image for a dark theme, as many project READMEs do, a dark theme shows that one.

The size of the text is the setting in **Settings → Editor**. See [Themes and settings](themes-and-settings.md#editor).

## Diagrams

A fenced block whose language is `mermaid` is drawn as a diagram in the read view, in the colours of your theme. In the edit view with the default Source style it stays as text. In the inline style it is drawn, and you can [edit it there](writing-notes.md#diagrams).

````markdown
```mermaid
flowchart LR
    write["Write a note"] --> read["Read it"]
    read --> export["Export it"]
```
````

The diagrams are drawn on your Mac, with no browser and no network.

- Click a diagram in the read view to see it larger. Press `esc` to put it away.
- Rest the pointer on a diagram and **Save** appears. It writes the diagram as an SVG file, wherever the save panel says, in the colours of the theme in use.
- A diagram that cannot be drawn shows its text, with the reason beneath it.

An image that sits alone in its paragraph, and is a file in your notes folder, shows **Save** in the same way. It saves a copy of the image file.

## Sharing

Click the button with three dots above the note and choose **Share…**, or choose **File → Share…**, to open the macOS Share menu for the note's file. What it offers, such as AirDrop, Mail and Messages, is set in System Settings. Right-click a note in the list and choose **Share…** to share that note, or every selected one.

You can also drag a note, several selected notes or a folder out of the window. Drop them in Finder, a mail message or anything else that takes files. They get a copy, and your notes stay where they are.

## Printing

Press `⌘P`, or choose **File → Print…**. The macOS print panel shows the pages. A printed note looks as an exported one does, in Pro Light on white paper, whatever theme you use.

## Exporting

Choose **File → Export as Web Page…**, **File → Export as PDF…** or **File → Export as Word Document…**. None has a key. They are also in the note's menu, in the command palette, which `⌘K` opens, and in [the terminal version](from-a-terminal.md#exporting).

The open note is exported as it stands in the editor, saved or not. The macOS save panel asks where to put it. The first time it starts in Downloads, and after that in the folder you last exported to while the app stays open. The file is named after the note's file.

When it is done, a macOS notification says where the file is, with a **Show in Finder** button. If anything was left out, it also says what, such as an image that could not be read, or a diagram or a formula that could not be drawn. An export that fails is explained in an alert.

### A web page

The web page is one file that needs nothing else. Its styling is inside it, images from your notes folder are inside it, diagrams are drawings, and there is no script in it. It opens in any browser, and you can send it to someone as it is.

Above the title is the day the note was last changed and, for a longer note, how many minutes it takes to read. In a wide window the note is a sheet on a coloured ground, and a note with three or more second-level headings has a list of them at the side.

Because the page stands alone:

- Front matter is not shown, neither its tags nor its other fields.
- A link to another note, and a wiki link, become plain text. The note they pointed at is not in the file.
- Links to the web, and links to a heading of the same note, still work.
- A PDF or another file in the note is a card, as in the read view. The file itself is not in the page.
- An image on the web is not fetched. It becomes a link showing its description.
- HTML that lays out or marks text, such as a centred `<div>`, a `<picture>`, a table or `<kbd>`, is laid out in the page. Scripts, frames and other HTML are shown as text.

A tag is shown as a chip, and leads nowhere. An image with a title, on a line of its own, has the title under it.

### A PDF

The PDF is the same page, printed to a file on the paper size macOS has as its default, with margins round it. When there is more than one page, the title and the page number are at the foot of each. Text can be selected, links to the web work, and a heading is kept with the code, table, diagram or image that follows it. A code block, table, image, diagram, quote or list item is not split across pages unless it is taller than a page.

Only one PDF is made at a time. If you ask for a second, the app says **A PDF is already being made**. Export again when it is finished.

### A Word document

The Word document is for going on with the note in Word, or in another app that opens `.docx` files. What is in it is Word's own:

- Headings, lists, quotations and code have styles. Change a style in Word and all of them change.
- Tables, links and footnotes are real ones. The headings are in Word's navigation pane, and a table that goes over a page repeats its first row.
- A todo has a box you can tick by clicking it. That does not change the note.
- Diagrams and formulas are pictures. A formula has what you typed as its description.
- Callouts, the cards of files and notes shown in this one are in boxes.

What is left out is the same as in a web page. The text is in Arial and the headings in Georgia, which most computers have, and the paper is the size macOS has as its default.

### Which theme

A Word document is always in Pro Light on white, with your accent.

A web page or a PDF is in Pro Light too, whatever theme the app is in. To export one in the theme you are using, with its accent, turn on **Settings → Appearance → Exports → Export in the current theme**. The size of the text and the width of the page keep the design's own values, and are not affected by your text settings.

### Where it goes

An export is never written into your notes folder. A PDF is made in the app's cache and moved to where you asked for it when it is finished.
