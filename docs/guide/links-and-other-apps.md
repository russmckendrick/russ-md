# Links and other apps

Russ.MD can be reached from Finder, the Dock, Spotlight, the Share menu, the Services menu, Shortcuts and any app that opens links.

## Opening a markdown file

Press `⌘O` (**File → Open…**), or in Finder right-click a markdown file and choose **Open With → Russ.MD**. A file whose name ends in `.md` or `.markdown` can also be dropped on the note in the window, or on the Russ.MD icon in the Dock.

- A file in your notes folder is shown.
- A file anywhere else opens in a window of its own and is saved where it is.

## Files outside your notes folder

A file such as a project's `README.md` can be read and edited without bringing it into your notes. The window has Source, Inline and Read, and the strip above it shows where the file is; click that to see it in Finder.

- Nothing is written until you type. The file keeps its name, whatever its heading says, and its line endings.
- Images and links written relative to the file work. A link to another markdown file opens it too.
- If another program changes the file while you have unsaved text, choose **Keep Mine** or **Use the File’s**. If you close the window without choosing, Russ.MD keeps your text and offers it the next time you open the file.
- Images cannot be pasted or dropped into it.
- It is not a note: it has no wiki links, backlinks, tags, todos or earlier versions, search does not find it, and AI assistants cannot reach it.
- **Add to Inbox** copies it into your notes, with the pictures it shows and the documents it links to, which go in `assets/`. Only files in the same folder or repository are taken, and hidden files are left. Links to other markdown files are not copied, so they lead nowhere from the copy.
- **File → Open Recent** lists the last ten files you opened, and **Clear Menu** empties the list.
- A window that is open when you quit comes back when you next start Russ.MD: where it was, in Source, Inline or Read as you left it, and as far down the file. Close it with `⌘W` and it stays closed.
- A file on a drive that is not connected waits: its window comes back at a launch with the drive there, and it stays in Open Recent.

Russ.MD does not make itself the app that opens markdown files. To choose that, select a markdown file in Finder, press `⌘I`, pick Russ.MD under **Open with** and click **Change All…**.

## Spotlight

Your notes are ordinary files, so Spotlight finds them by what is in them, if it indexes the place they are kept.

## The Share menu

Share a web page or some text with Russ.MD from any app that has a Share menu, such as Safari.

macOS leaves this off until you turn it on, once:

1. Open Russ.MD at least once after installing it.
2. In the other app's Share menu choose **Edit Extensions…**, or open System Settings → **General → Login Items & Extensions** and look for sharing.
3. Turn on **Russ.MD**.

Then choose **Share → Russ.MD**. A small box opens. It shows a web page as a card, with room for a note of your own about it. Text is in the box for you to change. Then choose:

- **Add to Today’s Note**, or `⌘↩`. It goes into today's note under the time. You stay in the app you are in, and a notification says it was added. Click that to see the note. A web page becomes a card there, with your note above it.
- **Add a Link…**, for a web page. Russ.MD comes to the front with the page in the box that [saves a link](saving-links.md). What you typed is the link's note.
- **Cancel**, or `esc`. Nothing is added.

Russ.MD starts if it is not running. If the text cannot be saved, the capture panel opens with it and says why. Files and pictures cannot be shared with Russ.MD.

In Safari, which Share you use decides what is sent:

- **The Share button in the toolbar** sends the page. The card has its title, and any words you had selected in the page are in the note.
- **Share on a right-click of selected words** sends the words alone. Safari does not say which page they are from, so there is no card and no address.

To learn the title and the selected words, Safari reads them from the page when you choose Russ.MD there, and not before. Nothing in the page is changed. Other apps may share only the address, and the card then has the name of the site.

Some apps, such as Instapaper, share a page as text with its address in it. If there is one web address on a line of its own, the box shows that page as a card, with the line above it as the title, and the rest of the text is your note. If you add it to today's note, the title goes above the page's card there. An address inside a sentence stays in the text, and so do two or more.

If the card has only the name of the site in Safari too, quit Safari and open it again. Safari does this when Russ.MD was updated while it was open.

## The Services menu

Select some text in any app, right-click it and choose **Services → Add to Today’s Note in Russ.MD**. The text is added to today's note under the time, as it is from the [capture panel](daily-notes-and-capture.md#the-capture-panel). You stay in the app you are in, and a notification says it was added. Click that to see the note.

- The same menu is in the menu bar, under the name of the app you are in. Some apps have it only there.
- The words are added without their formatting.
- If the text cannot be saved, the capture panel opens with it and says why.
- Russ.MD starts if it is not running.
- To give it a shortcut or take it out of the menu, open System Settings → **Keyboard → Keyboard Shortcuts… → Services** and look under **Text**.

## The Dock

Right-click the icon in the Dock for **New Note**, **Today’s Note**, **Quick Capture**, **Add a Todo…** and **Add a Link…**. They work with the window closed.

## Links to the app

An address that starts with `russmd://` opens something in the app. Right-click a note and choose **Copy Link** to get the one for that note. Paste it into a calendar entry, a task or another note.

| Address | What it does |
|---------|--------------|
| `russmd://today` | Shows today's note |
| `russmd://todo` | Shows the Todo page |
| `russmd://open?note=Work/Project%20kickoff` | Shows a note, by its path or its name |
| `russmd://search?text=budget` | Searches all notes |
| `russmd://capture?text=Call%20Sam` | Opens the capture panel with the text in it |
| `russmd://add-todo?text=Call%20Sam` | Opens the box that adds a todo, with the text in it |
| `russmd://save-link?url=https%3A%2F%2Fexample.com&title=Example&note=Read%20this` | Opens the box that [saves a link](saving-links.md). `title` and `note` can be left out |

Spaces and other marks in the text are written as in a web address: a space is `%20` and a new line is `%0A`.

A web page can hold one of these links too, so none of them saves or changes anything by itself. What `capture`, `add-todo` and `save-link` bring waits in the box until you press the key that saves it. Text you had already typed there is kept, with the new text after it.

A link to a note stops working if the note is renamed or moved.

## Shortcuts

In the Shortcuts app, add the **Open URLs** action with one of the addresses above. For text that comes from earlier in the shortcut, put it through **URL Encode** first. Russ.MD has no actions of its own in Shortcuts.
