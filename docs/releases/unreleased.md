# Unreleased

What has changed on `main` since the last release. A change that a user of the app would notice is added here in the commit that makes it. When a release is cut, this becomes `docs/releases/<version>.md`, the text of the GitHub Release, and this file goes back to the empty headings below.

## New

- The daily notes have a calendar, by month or by week. Each day shows what you wrote and its todos. Click a day to open its note, or an entry to go to it. Open it with the calendar button above the list of daily notes, from the calendar under **Today**, or with **Go → Daily Calendar**.
- Write in a note in the terminal version. Press `e`: the note is saved as you go, and `esc` goes back to reading. `E` opens it in your own editor, as `e` did before.
- Web pages and videos are cards in the terminal version, with their picture in Ghostty and kitty. Paste an address on a line of its own while you write, or add one with `a` or `n`, and its card is fetched as in the app. An address written in a note can be followed too.

## Changed

- **All notes** leaves out the daily notes, which are under **Today**. To list them there too, click the name at the top of the list and choose **Show Daily Notes**. Search and tags still cover every note. The terminal version does the same.
- Russ.MD no longer makes a file for a note you have not written in. Today's note, and a new one from `⌘N`, are saved when you first type something. A note that has nothing in it says "Nothing written yet" in the list, and its day has no dot in the calendar.
- When the app opens on today's note, the list beside it is the daily notes.
- The terminal version has the look of the Pro window: the sidebar, list and note each on their own background, coloured marks in the sidebar with your folder colours, and the chosen note in your accent colour.
- In the terminal version, the list groups notes by date and daily notes by month, shows when each was changed, and has a search field you can click. Todo lists what is overdue, due today and coming up first.
- Notes in the terminal version sit in the middle of the pane, with more space between sections, callouts on cards and the language named over code. The list of keys fits a wide window without scrolling.
- In the terminal version, going back to a list returns to the note you were on.

## Fixed

- The list no longer shows "Todo" as the text of a daily note with nothing in it, and an entry that is only a picture says "Picture" beside its time.
- In the terminal version, words found by a search are marked on the chosen row too, long lines in the list end in “…”, and the keys at the foot are no longer cut off in a narrow window.
