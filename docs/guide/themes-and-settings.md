# Themes and settings

Settings is a window of its own with eleven panes. Every change applies at once, in every window, and is saved at once. There is no Apply button and nothing needs a restart.

## Opening Settings

Press `⌘,`, choose **Russ.MD → Settings…**, or click the button with two sliders at the top of the sidebar. Pressing `⌘,` again brings the open window forward. Close it with `⌘W`.

The panes are **General**, **Appearance**, **Editor**, **Shortcuts**, **Quick add**, **Todos**, **Links**, **Templates**, **Notes folder**, **Terminal** and **AI access**. [AI assistants](ai-assistants.md) covers the last, and [Daily notes and capture](daily-notes-and-capture.md#times-and-reminders) covers **Todos**, [Saving links](saving-links.md) covers **Links**. [Writing notes](writing-notes.md#templates) covers **Templates**. [Daily notes and capture](daily-notes-and-capture.md) covers **Shortcuts**, **Quick add** and most of **General**.

## General

**When Russ.MD opens** has two switches:

- **Open at login** starts the app when you log in, so capture is ready from the start. macOS keeps the list of what opens at login, so the switch shows what macOS says. It is unavailable unless this is the installed app.
- **Reopen the last note** is off to begin with. Off, the app opens on today's note, making it if there is none yet. On, it opens on the note you were last using.

**Daily notes** has **Folder name**, the folder the daily notes live in. See [Daily notes and capture](daily-notes-and-capture.md#settings-for-daily-notes).

**Updates** has **Check for updates automatically**, on to begin with: the app looks for a new release when it opens and once a day. Under it are the version you have, where an update stands, and buttons for what can be done: **Install Update** or **Copy Command**, **Restart**, **Release Notes** and **Check Now**. See [Getting started](getting-started.md#updating).

### Search

**Search the text in PDFs and images** lets a search look in the files your notes show ([more about that](finding-and-linking.md#in-pdfs-and-pictures)). It is on to begin with. The files are read on your Mac and nothing is sent anywhere.

What they say is kept on your Mac so that each file is read once. **Files read** shows how many have been read and how much space their text takes. Turning the setting off deletes it, and your files stay as they are.

### History

- **Keep earlier versions of notes** is on to begin with. Turned off, no more are kept, and the ones there stay until they are old enough to go or you clear them.
- **Keep them for** one month, six months, one year or forever. A shorter time takes effect within a day.
- **Clear History…** deletes every earlier version of every note in this notes folder. Your notes stay as they are. It cannot be undone.

[Earlier versions of a note](finding-and-linking.md#earlier-versions-of-a-note) says how to see and restore them.

## Appearance

### Theme

The theme picker shows each theme as a small preview in its own colours. Click one and the open windows change at once.

**Follow the system** is on to begin with. It uses one theme while macOS is light and another while it is dark. With it on there are two rows, **When macOS is light** and **When macOS is dark**, each offering the themes of that kind. With it off there is one choice from every theme.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/appearance-dark.png">
    <img src="../images/appearance-light.png" alt="Appearance settings with Pro Light and Pro Dark selected for the two system appearances">
  </picture>
</p>

New installations follow your Mac with Pro Light and Pro Dark. If you used Paper Light or Paper Dark, you now get the matching Pro theme. Your accent choice stays the same. You can also choose from these thirteen themes.

| Light | Dark |
|-------|------|
| Catppuccin Latte | Catppuccin Mocha |
| GitHub Light | Dracula |
| Gruvbox Light | GitHub Dark |
| Solarized Light | Gruvbox Dark |
| | Monokai |
| | Nord |
| | One Dark |
| | Solarized Dark |
| | Tokyo Night |

A theme applies to the whole window, the capture panel and the quick entry box.

These thirteen are other people's work, used under the MIT and Apache licences. `Russ.MD.app/Contents/Resources/THIRD-PARTY-NOTICES.txt` says whose each one is.

### Your own themes

A theme is a small file of nine colours. Under **Your own themes**, **Themes folder** has an **Open Folder** button. It opens the folder in the Finder, making it first if it is not there. The folder is `themes` inside `~/Library/Application Support/Russ.MD/`, and never your notes folder. A short file called `How to add a theme.txt` is put in it to explain the format.

To add a theme, save a file ending in `.json` in that folder, and go back to Settings. It is listed with the others when the window next comes forward. This is a complete theme:

```json
{
  "name": "Harbour",
  "appearance": "dark",
  "colours": {
    "bg": "#101820",
    "panel": "#0b1118",
    "fg": "#e8eef2",
    "muted": "#6b7a86",
    "accent": "#5fb3c8",
    "keyword": "#c594c5",
    "function": "#6699cc",
    "type": "#fac863",
    "string": "#99c794"
  }
}
```

| Colour | Used for |
|--------|----------|
| `bg` | The page a note is written on |
| `panel` | The glass behind it: the sidebar, and mixed with `bg` the note list |
| `fg` | Text |
| `muted` | Dates, counts, markdown marks and placeholders |
| `accent` | The caret, links, ticked boxes and today |
| `keyword`, `function`, `type`, `string` | Code |

- All nine are needed, each written as `#rrggbb`. Every other colour in the window is worked out from them.
- `name` is what Settings shows. Without it, the file's name is shown.
- `appearance` is `light` or `dark`. Without it, a theme whose `bg` is dark counts as dark.
- `colors` is read as well as `colours`, and anything else in the file is ignored.
- The file's name without `.json` is how Settings remembers the theme, so renaming the file makes it a different theme. A file with the name of a theme the app already has is not used.
- A file that cannot be used is named under **Your own themes**, with the reason.
- If you take away the file of the theme in use, a Pro theme is used in its place. The setting is left as it is, so the theme comes back with its file.

### Accent

The first swatch in the accent row is **Theme default**, the accent the theme in use brings. After it are seven more: **Ink blue**, **Petrol**, **Forest**, **Ochre**, **Plum**, **Graphite** and **Red**. **Graphite** is a neutral close to the text colour, so it adds no colour of its own. The swatches are drawn as the theme in use would show them.

Choose one of the seven and it is used in every theme, in a lighter or darker shade to suit. Choose **Theme default** to go back to each theme's own.

The accent is used sparingly: for the caret, links, ticked boxes, today in the calendar, the selected sidebar icon, and as a wash behind selected text and matches when you find in a note.

### Highlight

The colour behind words marked with **Highlight**: **Yellow**, **Orange**, **Pink**, **Purple**, **Blue** or **Green**. It is used in every theme, a little brighter or darker to suit, in your notes, in saved pages and in what you export. You can also choose it from **Format → Highlight Colour**. The terminal version uses the same colour.

### Sidebar icons

Each icon at the top of the sidebar can have a colour of its own: **Today**, **All notes**, **Inbox**, **Todo**, **Links** and **Explore**. Choose it in this group, or right-click the row and pick from **Icon Colour**. The first swatch, **Default** in the menu, is the usual colour, which for **All notes** and **Inbox** is the accent. The terminal version uses the same colours.

A folder's icon has its colour in [Customise Folder…](writing-notes.md#a-folders-icon-colour-and-description).

### The app's icon

The app's icon follows the accent. While Russ.MD is running, the notebook in the Dock is the colour chosen here, or ink blue under **Theme default**, light or dark as macOS is set, whichever theme is in use. When the app is not running, the Dock, the Finder and Launchpad show the graphite notebook, because macOS reads that icon from the app itself.

### Window

**Glass** sets how see-through the window is. It runs from 50% to 100% in steps of 5, and starts at 70%. 100% is a solid window. **Reset** puts it back to 70%. The main window changes as you drag the slider.

With macOS **Reduce Transparency** on, the window is solid whatever the slider says, and the line under the slider says **Reduce Transparency is on**.

### Exports

**Export in the current theme** is off to begin with. Off, a web page or PDF is exported in Pro Light whatever theme the app is in. On, it uses the theme in use, with its accent. See [Reading and exporting](reading-and-exporting.md#which-theme).

## Editor

Choose [Source or Inline](writing-notes.md#the-two-editor-styles) at the top of a note. The Editor pane has separate text controls for Source. Writing, and spelling and replacements, apply to both editors.

Under **Source**, choose SF Mono or Menlo and 12, 14, 16 or 18 points. The default is SF Mono at 14 points. **Window** follows your theme. **Light** and **Dark** use the corresponding Pro theme in Source alone. You can hide line numbers or the cursor position. A wrapped line counts once. The [folding arrows](writing-notes.md#folding-headings) mark sections you can collapse.

The **Text** group controls Inline and Read.

**Text** sets how a note's text looks. Each of the sliders has a **Reset** button.

| Setting | What it does | Range |
|---------|--------------|-------|
| **Font** | The body of a note. Headings use the system font and code uses monospace | **System**, **Serif** or **Monospaced** |
| **Size** | The body of the read view. Everything else in a note keeps its proportion to it | 13 to 22 points, 16 to begin with |
| **Line width** | The widest the note's column grows in a wide window | 480 to 960 points, 640 to begin with |

**View → Make Text Bigger**, **Make Text Smaller** and **Actual Size** (`⌘+`, `⌘−` and `⌘0`) change the same size setting. `⌘=` works as `⌘+`. The capture panel, the quick entry box and exports are not affected.

**Writing** has **Typewriter scrolling**, which keeps the line you are writing at the middle of the page, and **Dim other paragraphs**, which fades all but the one you are writing. Both work in Source and Inline, are off to begin with, and are also in the **View** menu.

**Spelling and replacements** has two switches, both on to begin with. **Check spelling while typing** uses the macOS spelling checker and its languages. **Use your text replacements** makes the ones you have set in **System Settings → Keyboard** [as you write](writing-notes.md#text-replacements). Neither touches code, links, tags or front matter.

## Shortcuts

**Anywhere on this Mac** holds **Quick capture** and **Show today’s note**, the two shortcuts that work from any app. **Menu bar** holds **Show Russ.MD in the menu bar**. Both are explained in [Daily notes and capture](daily-notes-and-capture.md#changing-the-shortcuts).

## Quick add

**When the quick entry box opens** sets how the menu bar's quick entry box starts. **Save to** is where it saves: **Today’s note**, **Todo** or **Inbox**, **Today’s note** by default. **Open in Russ.MD after saving** is whether its checkbox starts ticked, off by default. Changing either in the box applies to that entry only. See [The menu bar icon](daily-notes-and-capture.md#the-menu-bar-icon).

## Notes folder

**Current folder** shows the full path of your notes folder, which you can select and copy, and how many notes and folders are in it, such as `12 notes in 4 folders`.

- **Show in Finder** shows it in the Finder.
- **Change…** shows the same choice as the first time you opened the app: the places found on your Mac, then **Choose…**. The main window switches to the new folder at once. The button reads **Cancel** while the choice is open.

Changing the folder never moves or copies notes. The notes in the old folder stay where they are.

**Russ.MD’s own files** lists where the app keeps what is its own, **Settings** and **Cache**, each with its path and a **Show in Finder** button. A folder that has not been made yet says **Not created yet**. Nothing of the app's is stored in your notes folder. See [How your notes are kept](how-notes-are-kept.md#what-the-app-keeps-elsewhere).

## Terminal

**The russmd command** says whether a terminal can find the command, and installs or removes it. Homebrew installs it for you.

**Columns** says whether the version of the app that runs in a terminal opens with its sidebar and its list on show.

**Theme** is for that version too. It starts in Pro Dark. Choose any theme, or turn on **Use the app’s theme**. See [From a terminal](from-a-terminal.md).

## Accessibility

The app follows three macOS settings. **Reduce Transparency** makes the window solid. **Increase Contrast** draws stronger lines. **Reduce Motion** replaces the app's small movements with plain fades.

The day arrows, date and note switch have labels for assistive software. VoiceOver still needs testing in the app.
