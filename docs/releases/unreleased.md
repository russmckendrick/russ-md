# Unreleased

What has changed on `main` since the last release. A change that a user of the app would notice is added here in the commit that makes it. When a release is cut, this becomes `docs/releases/<version>.md`, the text of the GitHub Release, and this file goes back to the empty headings below.

## New

- **Animated images play in a note.** A GIF, an animated WebP or PNG, or an SVG that goes from frame to frame, such as a terminal recording made with `terminal-svg`, plays when it is on a line of its own. It pauses while another window is in use, and is a still picture with Reduce Motion on. An SVG that moves or fades smoothly stays still, as does a recording that is very long.

## Changed

Nothing yet.

## Fixed

- An SVG terminal recording showed as an empty window in a note, in a PDF and on paper. It now shows its last frame where it does not play.
