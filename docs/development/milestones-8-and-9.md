# Milestones 8 to 10: what is left

Written on 19 December 2026, after milestone 7 was built and checked, so that the next piece of work could start from one page, and brought up to date on 20 December 2026 as each part of milestones 8 and 9 was built, then tags as milestone 10, then the release prepared up to its tag. It lists only what is left. It gathers what [plan.md](plan.md), [design.md](design.md) and [release.md](release.md) already say; it decides nothing. The plan remains the authority: if the two disagree, the plan is right and this page is out of date.

## Where things stand

Every milestone is built. The app opens a notes folder, edits and reads notes, keeps a daily note, captures from anywhere, searches, follows and rewrites links, takes images, exports web pages and PDFs, has tags, and gives AI assistants the folder through `russmd-mcp` within limits the user sets. `Russ.MD.app` is assembled by the scripts in `scripts/`, and a workflow on GitHub has built, signed and notarised it with the user's Developer ID. `cargo test` passes with 504 tests in `core`, 51 in the app and 59 in `crates/mcp`; clippy and the format check are clean.

Milestone 8 was built in five parts, which the plan's notes on it name: 8a, the window features; 8b, the first bundle and the signed build; 8c, the settings and themes; 8d, the polish; and 8e, the release. The release, 8e, is prepared up to its tag. The version is 0.0.1, the user's choice, its notes are in `docs/releases/0.0.1.md`, the licence notices of every crate the app is built from go into the bundle, and the README says how to install with Homebrew. An unsigned bundle of 0.0.1 was made and checked on this Mac. Nothing has been tagged or released yet; the user asked on 20 December 2026 for 0.0.1 to be released once the other sessions had reported.

## Releasing 0.0.1

[release.md](release.md), section 8, has these in full, with what each step costs and what to do when one stops. The first two are the user's alone, a secret and the repository's visibility. The tag can be pushed before either: the Release is then made, and the cask waits for both.

1. **Add `HOMEBREW_TAP_TOKEN`** to this repository's secrets: a fine-grained token that can read and write the contents of `homebrew-tap` and nothing else. Without it the Release is still made and the cask is not updated.
2. **Decide how the cask's download is reached while the repository is private.** Homebrew downloads the disk image from the GitHub Release, which nobody else can reach while the repository is private. Make the repository public before the tag, and the whole release runs through; or push the tag while it is private, and the Release is made, the cask job stops and says why, and it can be run again once the repository is public. Hosting the image somewhere public while the repository stays private is not built.
3. **Push the tag** `v0.0.1` on the commit of `main` that has the version and the notes. That is the release: it starts the signed build on GitHub's macOS runner, publishes the Release and updates the cask.

## Decisions that are the user's

| Question | Why it matters | Where it is in the plan |
|----------|----------------|-------------------------|
| Is the pinned group right as drawn? | It was drawn in the mockup and built by the same session, as the plan asked, and the user has not seen it: two quiet labels, "Pinned" and "Notes", and no mark on a pinned row | Section 3.1; the design document, section 7.2; step 3 of the note on milestone 8a |
| May a sample folder be tried in a real iCloud Drive? | Showing and fetching a note that is not downloaded was built from Apple's documentation and checked with stand-in files only. No session may point a build at a sync client's folder unasked | Section 3.6; section 7, "Cloud folders"; step 8 of the note on milestone 8a |
| Apple silicon only, or a universal build for Intel Macs too? | It changes the build and the size of the download | Section 9, question 2. Answered on 22 December 2026: Apple silicon only (decision 44) |
| Does the app still need its own notice of a new version? | With Homebrew installing it, `brew upgrade` is the update | Section 10 |
| Should the app be allowed to fetch an image over plain `http`? | macOS refuses it for a bundled app unless its `Info.plist` allows it. `https` is unaffected. The bundle 8b built allows no exception, so plain `http` is refused until this is answered | Section 7, "Fetching an image over plain `http`" |
| Should the programs be stripped? | `russmd` is 98 MB and stripping takes about 15% off it, at the cost of the symbols a crash report is read with | [release.md](release.md), section 11 |
| Are the bundled themes checked before the first release? | Section 5.6 of the design document asks for each theme's values to be checked against its upstream definition, and its licence recorded, before release. Neither has been done | The design document, section 5.6 |

One more only arises if the LanguageTool check fails with the signed app: whether an optional built-in checker that sends the note's text to a LanguageTool server is acceptable, and with which servers (section 9, question 3).

## Still to make

- **The Icon Composer file.** The layered icon macOS 26 and later can show, with its dark, clear and tinted appearances (design section 14.4). It is drawn by hand in the Icon Composer app, which is not on this Mac, and compiled by Xcode's `actool`, which the runner has and this Mac does not. `packaging/AppIcon.icns` is what every version shows. Dropped on 22 December 2026 (decision 44). [release.md](release.md), section 2.
- **The update check,** if one is still wanted beside `brew upgrade` (the plan, section 10).
- **A universal build,** if Intel Macs are wanted. Dropped on 22 December 2026 (decision 44).

## Checks that wait for a person

### The themes

Whether their values and licences are checked before the release is in the table above.

- The themes seen over a real desktop. A test screenshot does not show the window's blur, and Solarized Dark and One Dark, whose text is a mid grey, looked faint in the sidebar with the glass at its default. Step 4 of the plan's note on milestone 8c.

### The polish

- The menus, as macOS draws them. No session has ever opened one: the test driver cannot. 8d read every item, key and dimmed state back from AppKit and corrected them, and added About, Services, Hide, Minimise, Zoom and full screen. Step 2 of the plan's note on milestone 8d.
- VoiceOver throughout. Every control now has a name, a role and its state in the tree macOS reads, and nothing has been listened to. Step 6 of that note. One thing is known not to be reached: a task's checkbox in the read view, which is GPUI Kit's.
- The traffic lights as macOS draws them. Their place was read from the window and is clear of the search field with the sidebar hidden and of the week strip in focus mode; they have not been looked at. Step 3 of that note.
- Motion at its real speed, and Increase Contrast and Reduce Motion with the real system settings. Steps 4 and 5 of that note.

### Checks that wait for the signed app

- **LanguageTool for Desktop**, in the editor and the capture panel. The first try, with the bare program, did not work; the user's view was that it needs a signed app. The steps are in the plan's note on milestone 2. The result decides whether question 3 of section 9 is needed. It is now to be tried in both editor styles: how the inline style behaves with LanguageTool, or with the Writing Tools macOS offers, is not known (step 8 of the plan's note on milestone 9).
- **AI access from a real Claude Desktop and a real Claude Code.** Nine steps at the end of the plan's note on milestone 7. Steps 3 and 6 add one entry called `russmd` to the user's own configuration and steps 5 and 8 take it out. Two things in particular are unconfirmed: where Claude Code keeps a server added at user scope, and whether entries are signed "Claude" and "Claude Code" by the real clients.
- **Launch at login**, and the app finding its own `russmd-mcp` after being moved. Opening at login is built and has been seen only with a stand-in for what macOS says; step 5 of the plan's note on milestone 8c has the steps. Since 20 December 2026 the switch is unavailable in a copy macOS runs from its disk image or from Downloads, and asks for the app to be moved to Applications; step 5 now starts by opening the signed app from its disk image to see that. That the app finds its own `russmd-mcp` after being moved was seen in 8b, with a bundle signed for this Mac only.
- **An image fetched from a real site.**

The steps for getting the signed app, and then for each of these, are at the end of the plan's note on milestone 8b. That note also asks for the wording of macOS's permission prompts to be read, which nobody has seen.

### A check that waits for a real sync service

- **A note that is not downloaded.** Whether macOS marks it as Apple's documentation says, whether listing the folder leaves it in the cloud, and what a read does with and without a connection. It needs a sample folder in iCloud Drive or another sync client, which is the user's to make or to ask for. Step 8 of the plan's note on milestone 8a has the steps.

### Checks that need hands on the Mac

These need hands on the keyboard and mouse, the real clipboard or the real desktop. None needs the signed app, so they can be made at any time; each has steps in the plan's note for its milestone. They are listed so that milestone 8 does not close with them forgotten.

| From | Still to try |
|------|--------------|
| Milestone 2 | Context menus and the File, Edit and View menus on screen; how typing feels, and an input method; putting a note back from the Trash |
| Milestone 3 | A click on a web or mail link; selecting and copying in the read view; scrolling under a trackpad |
| Milestone 4 | A physical press of `⌃⌥Space` and `⌃⌥T` from another app; the panel over a full-screen app; whether the panel closes by itself (seen three times, cause not found); a second display; a keyboard layout other than US |
| Menu bar icon | A real left and right click on the icon; the menu on screen; a second click closing the box; the icon on a display with a notch |
| Milestone 5 | A `⌘` click on a link in the editor; `⌘Z` after a rename has rewritten a link in the open note; a folder renamed while the open note is inside it |
| Milestone 6 | A paste from the real clipboard; a drag from Finder; the save panel; Show in Finder on the callout; a PDF on US Letter; a very long note as a PDF; a link clicked in the PDF |
| Milestone 7 | Copy to the real clipboard; two assistants at once; an assistant and the app changing the same open note; a very large folder |
| Milestone 8c | The themes over a real desktop, Solarized Dark and One Dark most of all; a theme file added through the Finder; the three text size items in the View menu on screen; opening at login, which also needs the signed app |
| Milestone 8d | Every menu on screen, with About, Services filling, Minimise, Zoom and full screen; VoiceOver in every window; the traffic lights with the sidebar hidden and in focus mode; the switch, the cross-fade and the tick at their real speed; Increase Contrast and Reduce Motion from System Settings |
| Milestone 9 | A real input method in the inline style; a real paste and a drag from Finder there; the context menu on screen; Copy reaching the clipboard and Save answering the save panel, from both views; a web link followed from its popover; VoiceOver in the inline style; typing in a very long note, to say whether its lag matters |
| Milestone 10 | Tags in a real notes folder with many notes, for the time the index takes; a chip under VoiceOver; whether the chip and the Tags list look right to the user, who has not seen them |
| Milestone 8a | Whether the pinned group is right as drawn; the View, Format and File menus and a folder's Move To on screen; moving and resizing the window by hand and finding it there at the next launch; dragging a divider and a folder with a real pointer; a pinned note sent to the Trash |

## Milestone 9: what is left of the inline style

- **The checks for a person** in the table above, and the writing tools with the signed app (above).
- **Typing in a very long note is slow.** The inline style parses the whole note again on every key, on the main thread: about 125 ms a key at 8,777 lines, against section 4's target of no dropped frames at 10,000. An ordinary note is far inside a frame. Meeting the target would need the note parsed again only around the change, which GPUI Kit's parser does not offer. Whether that is worth doing, or the style stays experimental with this limit, is the user's to say once they have tried it (step 9 of the note).
- Its smaller limits, for whoever takes it further: the caret does not blink, the popover and the formatting bar are in the inline style only, up and down step over blank lines between blocks, a code block showing its markdown has no title bar, and a click on a footnote's mark goes nowhere.
