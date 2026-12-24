# Unreleased

What has changed on `main` since the last release. A change that a user of the app would notice is added here in the commit that makes it. When a release is cut, this becomes `docs/releases/<version>.md`, the text of the GitHub Release, and this file goes back to the empty headings below.

## New

- **Russ.MD in a terminal.** The app now comes with a command, `russmd`. `russmd add` puts an entry in today's note and `russmd todo` a todo, from what you type or from what another command prints. `russmd todos` lists what is still to do, `russmd done` ticks one by a word in it, and `russmd search`, `today`, `show`, `new` and `open` do what they say. `russmd` on its own opens a version of the app that runs in the terminal, with Today, Todo and Notes. It is dark to begin with. Homebrew installs the command with the app. If you use the disk image, **Settings → Terminal** installs it. [The guide](https://russ.md/guide/from-a-terminal) has the rest.
- **Settings → Terminal** is a new pane. It installs and removes the `russmd` command, and has the theme of the terminal version: any theme the app has, or the one the app is in.
- **Animated images play in a note.** A GIF, an animated WebP or PNG, or an SVG that goes from frame to frame, such as a terminal recording made with `terminal-svg`, plays when it is on a line of its own. It pauses while another window is in use, and is a still picture with Reduce Motion on. An SVG that moves or fades smoothly stays still, as does a recording that is very long.
- **A video has a card with a still.** An MP4, MOV, M4V or 3GP file in a note shows a picture from the video and how long it lasts, as a PDF shows its first page. A web page or PDF you export has the still too.
- **A link you paste becomes a card.** Paste the address of a web page on an empty line, and a card takes its place, with the page's picture on the left and its title, description and site on the right. A YouTube or Vimeo video has a larger one, with its picture, title and maker. **Open** opens it in your browser, and `⌘Z` brings the address back. The app asks the site once, when you paste, and saves the picture with your images. Reading a note still fetches nothing. Addresses on your own network, and ones that seem to hold a key, stay plain links and are not asked for.

## Changed

- **Settings → AI access** says what its limits do not cover: an assistant that can run commands on your Mac could read the files itself, or use `russmd`.
- The button on a video's card, of any kind, is now **Open** and plays it in the app you use for videos. It was **Show in Finder**.

## Fixed

- An SVG terminal recording showed as an empty window in a note, in a PDF and on paper. It now shows its last frame where it does not play.
- The list of notes showed the marks round an image that is a link, and a backslash written before a mark.
