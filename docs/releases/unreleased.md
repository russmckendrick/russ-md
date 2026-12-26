# Unreleased

What has changed on `main` since the last release. A change that a user of the app would notice is added here in the commit that makes it. When a release is cut, this becomes `docs/releases/<version>.md`, the text of the GitHub Release, and this file goes back to the empty headings below.

## New

- Write in a note in the terminal version. Press `e`: the note is saved as you go, and `esc` goes back to reading. `E` opens it in your own editor, as `e` did before.
- Web pages and videos are cards in the terminal version, with their picture in Ghostty and kitty. Paste an address on a line of its own while you write, or add one with `a` or `n`, and its card is fetched as in the app. An address written in a note can be followed too.

## Changed

- The terminal version has the look of the Pro window: the sidebar, list and note each on their own background, coloured marks in the sidebar with your folder colours, and the chosen note in your accent colour.
- In the terminal version, the list groups notes by date and daily notes by month, shows when each was changed, and has a search field you can click. Todo lists what is overdue, due today and coming up first.
- Notes in the terminal version sit in the middle of the pane, with more space between sections, callouts on cards and the language named over code. The list of keys fits a wide window without scrolling.
- In the terminal version, going back to a list returns to the note you were on.

## Fixed

- In the terminal version, words found by a search are marked on the chosen row too, long lines in the list end in “…”, and the keys at the foot are no longer cut off in a narrow window.
