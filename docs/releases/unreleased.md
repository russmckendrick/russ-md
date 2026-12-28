# Unreleased

What has changed on `main` since the last release. A change that a user of the app would notice is added here in the commit that makes it. When a release is cut, this becomes `docs/releases/<version>.md`, the text of the GitHub Release, and this file goes back to the empty headings below.

## New

- An eye at the top of the list of daily notes shows the empty ones, and hides them again. It is there while there are any. The list's menu and the command palette have it too, as **Show Empty Daily Notes**, and in the terminal version it is `c`.
- The same eye at the top of All notes shows the daily notes there, or leaves them out. It is `c` in the terminal version too, where **Show Daily Notes in All Notes** is now also behind `:`.

## Changed

- Daily notes with nothing written in them are left out of the list of daily notes. Today is always there, and so is one that is open or pinned. Nothing is deleted.

## Fixed

- A todo with nothing written after its box, as a template has, is drawn as a box you can tick. Inline and Read showed `[ ]`. An empty bullet or number is drawn too.
- A link to a heading with an apostrophe in it, written as GitHub writes one, works in a note saved as a web page.
