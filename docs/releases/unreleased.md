# Unreleased

What has changed on `main` since the last release. A change that a user of the app would notice is added here in the commit that makes it. When a release is cut, this becomes `docs/releases/<version>.md`, the text of the GitHub Release, and this file goes back to the empty headings below.

## New

- An eye at the top of the list of daily notes shows the empty ones, and hides them again. It is there while there are any. The list's menu and the command palette have it too, as **Show Empty Daily Notes**, and in the terminal version it is `c`.
- The same eye at the top of All notes shows the daily notes there, or leaves them out. It is `c` in the terminal version too, where **Show Daily Notes in All Notes** is now also behind `:`.
- The three dots beside a template in **Settings → Templates** have what can be done to it: start a note from it, use it for daily notes or a folder, rename it, duplicate it, show it in the Finder and move it to the Trash. In the terminal version it is `.` on the template's row.
- **Manage Templates…** in the panel of `⌥⌘N`, in **File → New from Template** and in the palette opens **Settings → Templates**.

## Changed

- The four ready-made templates, Meeting, Project, Weekly review and Book notes, are listed with your own from the start, and one can be used for daily notes or a folder as it is. The first change you make to one saves it as a file of yours. If you delete or remove one it does not come back, unless you click **Put Back** in **Settings → Templates**. Templates you already have are left as they are.
- The templates' folder is no longer in the sidebar or in **Move To**, and your templates are no longer in **All notes**, in search or among the notes in `⌘K`. They are managed in **Settings → Templates**. They are still files in your notes folder.
- Daily notes with nothing written in them are left out of the list of daily notes. Today is always there, and so is one that is open or pinned. Nothing is deleted.

## Fixed

- A copy of a template is named for the template, such as "Trip copy". It was named for the words in its heading.
- A todo with nothing written after its box, as a template has, is drawn as a box you can tick. Inline and Read showed `[ ]`. An empty bullet or number is drawn too.
- A link to a heading with an apostrophe in it, written as GitHub writes one, works in a note saved as a web page.
