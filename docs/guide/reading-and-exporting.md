# Reading and exporting

Every note can be shown as markdown you edit, or rendered as it reads. You can also export a note as a web page or a PDF.

## Switching views

Press `⌘E`, choose **View → Switch Between Edit and Read**, or click **Edit** or **Read** in the switch at the top of the note. The note stays open and the view changes. If you use the experimental inline editor style, switching keeps the place you were reading and leaves the caret where it was.

## What the read view shows

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/diagram-dark.png">
    <img src="../images/diagram-light.png" alt="The read view drawing a Mermaid flowchart in the theme's colours">
  </picture>
</p>

- Headings, lists, block quotes, tables, links, footnotes and images.
- Code in fenced blocks, with syntax highlighting. Each block has a title bar with the name of its language, **Copy** and **Edit**. **Copy** puts the code on the clipboard, and then reads **Copied**. **Edit** goes to the block in the edit view, with the caret at the start of its code.
- Tasks, with boxes you can click to tick or clear. The click rewrites `[ ]` to `[x]` in the note.
- Diagrams, drawn from Mermaid code. See below.
- Tags, each drawn as a small rounded label, a chip. A click on a chip lists the notes that have that tag.
- Front matter, if the note has any, as one row of its tags as chips above the title. Nothing else in the front matter is shown.

Links work as you would expect. A link to a web page opens it in your browser. A link to another note, including a wiki link, opens that note. A wiki link is drawn with its shown text, or its target, and with `›` before a heading.

Images show when they are files in your notes folder. An image whose address is on the web is not fetched, and shows its description instead.

The size of the text is the setting in **Settings → Editor**. See [Themes and settings](themes-and-settings.md#editor).

## Diagrams

A fenced block whose language is `mermaid` is drawn as a diagram in the read view, in the colours of your theme. In the edit view with the default Source style it stays as text. In the inline style it is drawn unless the caret is in it.

````markdown
```mermaid
flowchart LR
    write["Write a note"] --> read["Read it"]
    read --> export["Export it"]
```
````

The diagrams are drawn on your Mac, with no browser and no network.

- Click a diagram to see it larger. Press `esc` to put it away.
- Rest the pointer on a diagram and **Save** appears. It writes the diagram as an SVG file, wherever the save panel says, in the colours of the theme in use.
- A diagram that cannot be drawn shows its text, with the reason beneath it.

An image that sits alone in its paragraph, and is a file in your notes folder, shows **Save** in the same way. It saves a copy of the image file.

## Exporting

Choose **File → Export as Web Page…** or **File → Export as PDF…**. Neither has a key. Both are also in the command palette, which `⌘K` opens.

The open note is exported as it stands in the editor, saved or not. The macOS save panel asks where to put it. The first time it starts in Downloads, and after that in the folder you last exported to while the app stays open. The file is named after the note's file.

When it is done, a macOS notification says where the file is, with a **Show in Finder** button. If anything was left out, it also says what, such as an image that could not be read or a diagram that could not be drawn. An export that fails is explained in an alert.

### A web page

The web page is one file that needs nothing else. Its styling is inside it, images from your notes folder are inside it, diagrams are drawings, and there is no script in it. It opens in any browser, and you can send it to someone as it is.

Because the page stands alone:

- Front matter is not shown.
- A link to another note, and a wiki link, become plain text. The note they pointed at is not in the file.
- Links to the web, and links to a heading of the same note, still work.
- An image on the web is not fetched. It becomes a link showing its description.
- Raw HTML in a note is shown as text, apart from simple marking tags such as `<kbd>` and `<sub>`.

A tag is shown as it is written, not as a chip.

### A PDF

The PDF is the same page, printed to a file on the paper size macOS has as its default, with margins round it. Text can be selected, links to the web work, and a heading is kept with the code, table, diagram or image that follows it. A code block, table, image, diagram, quote or list item is not split across pages unless it is taller than a page.

Only one PDF is made at a time. If you ask for a second, the app says **A PDF is already being made**. Export again when it is finished.

### Which theme

An export is in Paper Light, whatever theme the app is in. To export in the theme you are using, with its accent, turn on **Settings → Appearance → Exports → Export in the current theme**. The size of the text and the width of the page keep the design's own values, and are not affected by your text settings.

### Where it goes

An export is never written into your notes folder. A PDF is made in the app's cache and moved to where you asked for it when it is finished.
