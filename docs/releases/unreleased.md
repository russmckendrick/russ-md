# Unreleased

What has changed on `main` since the last release. A change that a user of the app would notice is added here in the commit that makes it. When a release is cut, this becomes `docs/releases/<version>.md`, the text of the GitHub Release, and this file goes back to the empty headings below.

## New

- **Animated images play in a note.** A GIF, an animated WebP or PNG, or an SVG that goes from frame to frame, such as a terminal recording made with `terminal-svg`, plays when it is on a line of its own. It pauses while another window is in use, and is a still picture with Reduce Motion on. An SVG that moves or fades smoothly stays still, as does a recording that is very long.
- **A video has a card with a still.** An MP4, MOV, M4V or 3GP file in a note shows a picture from the video and how long it lasts, as a PDF shows its first page. A web page or PDF you export has the still too.
- **A link to a YouTube or Vimeo video becomes a card.** Paste one on an empty line, and the video's picture, title and maker take its place. **Open** plays it in your browser, and `⌘Z` brings the address back. The app asks the site for these once, when you paste, and saves the picture with your images. Reading a note still fetches nothing.

## Changed

- The button on a video's card, of any kind, is now **Open** and plays it in the app you use for videos. It was **Show in Finder**.

## Fixed

- An SVG terminal recording showed as an empty window in a note, in a PDF and on paper. It now shows its last frame where it does not play.
