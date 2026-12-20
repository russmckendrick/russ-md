# Unreleased

What has changed on `main` since the last release. A change that a user of the app would notice is added here in the commit that makes it. When a release is cut, this becomes `docs/releases/<version>.md`, the text of the GitHub Release, and this file goes back to the empty headings below.

## New

- A Todo page. Todo, under Inbox in the sidebar or in the Go menu, lists every task written as `- [ ]` in every note, grouped by note, today's note first. Tick one there and it is ticked in its note. Show completed shows or hides the ones that are done, and a click on a note's name opens it.
- Adding a todo. A field at the top of the Todo page, a new system-wide shortcut, `⌃⌥A`, and a third choice, Todo, in the menu bar's quick entry box each add a todo to the top of the Todo section of today's note, so the newest is first. The shortcut can be changed or turned off in Settings → Shortcuts.
- A new daily note has a Todo section under its date. An older daily note gets one when a todo is first added to it.
- Images can be pasted into the capture panel, the menu bar's quick entry box and the box that adds a todo. As in a note, the image is saved into `assets/` and linked where the caret is, and the link is made right for the note the text is saved to. Image files copied in Finder can be pasted the same way.
- Updates. Russ.MD looks for a new release when it opens and once a day, and you can ask it to with Russ.MD → Check for Updates. If you downloaded the app yourself, Install Update downloads the new version, checks it and puts it in place, and Restart starts it. If you installed it with Homebrew, it tells you a new version is out and gives you `brew upgrade --cask russ-md` to copy. Settings → General has an Updates section, where looking by itself can be turned off.

## Changed

- The menu bar's quick entry box is a little wider, to fit its three choices.
- About Russ.MD opens a window of the app's own, with the notebook and the word mark from the website, the version and a link to russ.md, in the theme you use. `⌘W` or `Esc` closes it.

## Fixed

- Clicking the Dock icon while the main window is closed opens it again straight away. Before, the click did nothing until something else happened in the app, such as choosing Show All Windows from the Dock.
