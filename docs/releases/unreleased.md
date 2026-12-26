# Unreleased

What has changed on `main` since the last release. A change that a user of the app would notice is added here in the commit that makes it. When a release is cut, this becomes `docs/releases/<version>.md`, the text of the GitHub Release, and this file goes back to the empty headings below.

## New

- **Edit markdown files that are not in your notes folder.** `⌘O`, Open With in Finder or a drop on the window or the Dock icon opens one in a window of its own, with Source, Inline and Read, and saves it where it is. The file keeps its name, line endings and permissions, and if something else changes it while you are typing you are asked which to keep. Images cannot be added to it yet, and it is not searched, indexed or open to AI assistants. **Add to Inbox** copies it into your notes, with the pictures and documents it names. **File → Open Recent** lists the last ten, and the windows open when you quit come back at the next launch, in the same view and as far down the file.
- **Search finds the words in PDFs and pictures.** `⇧⌘F` finds a note by what the PDFs, scans, screenshots and photos in it say, and shows the lines with the file's name and page. They are read on your Mac in the background, and nothing is sent anywhere. Settings → General → Search turns it off and deletes what was read. `russmd search` and the terminal version find what the app has read too.
- **Pictures in the terminal version.** In Ghostty and kitty a note is drawn with its images and Mermaid diagrams in it. `p` shows their names instead. Other terminals name them, as before.
- **More in the terminal version.** `tab` goes through the links and boxes in a note. `↩` follows a link and `esc` goes back, `space` ticks a box, and `L` lists the notes that link to this one.
- In the terminal, `d` changes the day a todo is due, `N` starts a note from a template and `u` saves a web page in Links.
- The terminal version works with the mouse: click to choose, tick, follow and open, and scroll with the wheel. `m` gives the mouse back to the terminal so you can select text.
- `russmd save` followed by an address saves a web page in Links.

## Changed

- The terminal version and `russmd show` colour code blocks by their language, HTML included.
- Source colours your markdown and HTML: headings, link text, addresses, inline code, HTML tags and attributes, and the code in fenced blocks by its language.
- In a dark theme, a `<picture>` that has a dark version of an image shows it, in Inline and Read.
- A markdown file from elsewhere that you open or drop on the window now opens to be edited, where before the app offered to copy it to your Inbox.
- In the terminal version, `tab` in a note goes to its next link or box before it goes to the next column. `←` and `→` go from column to column as before.

## Fixed

- In Source, a search result in a note that was not open yet now scrolls to its line.
- HTML that only wraps, such as `<div align="center">`, is no longer shown as text in Inline, and a note that opens with HTML starts with the caret below it.
- A picture inside centred HTML is now centred, as it is on GitHub.
- Exported web pages and PDFs lay out a note’s HTML, such as a centred heading with a logo, where they showed the tags as text.
- A note that begins with HTML is titled by its first words and not by its first tag.
- What `russmd todos` and `russmd search` say at the foot, such as "5 notes", is in the quieter colour it was meant to have.
