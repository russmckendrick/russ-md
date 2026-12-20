# Unreleased

What has changed on `main` since the last release. A change that a user of the app would notice is added here in the commit that makes it. When a release is cut, this becomes `docs/releases/<version>.md`, the text of the GitHub Release, and this file goes back to the empty headings below.

## New

Nothing yet.

## Changed

Nothing yet.

## Fixed

- A wiki link to a note whose title ends in ".md", such as `[[Russ.MD]]`, now finds its note. The ending was taken for the file's extension, so the link found nothing, the note showed no backlinks from it, and following it made a new note called "Russ". Renaming such a note now rewrites the links to it as titles too.
