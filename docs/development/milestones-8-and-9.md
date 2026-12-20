# Milestones 8 and 9: what is left

Written on 19 December 2026, after milestone 7 was built and checked, so that the next piece of work can start from one page. The release route was added on 20 December 2026, when the user settled it, and the page was brought up to date later that day, when the window features of milestone 8 had been built; it now lists only what is left. It was brought up to date once more that day, when the first bundle, 8b, had been built, again when the polish, 8d, had been, and again when milestone 9 had been. It gathers what [plan.md](plan.md) and [design.md](design.md) already give to milestones 8 and 9; it decides nothing. Where it suggests an order or a split, that is the coordinating session's suggestion and is marked as one. The plan remains the authority: if the two disagree, the plan is right and this page is out of date.

## Where things stand

Milestones 0 to 7 are built and pushed, and so is the first part of milestone 8, the window features, called 8a below. The app opens a notes folder, edits and reads notes, keeps a daily note, captures from anywhere, searches, follows and rewrites links, takes images, exports web pages and PDFs, and gives AI assistants the folder through `russmd-mcp` within limits the user sets. With 8a it also has a month calendar and a Settings row at the foot of the sidebar, folders that move, pinned notes, columns that resize and hide, the editor's `⌘L`, `⌘B` and `⌘I`, a mark on notes a sync client has not downloaded, and a window that reopens as it was left. The settings and themes, called 8c below, were built the same day: a General pane with opening at login, reopening the last note and the daily folder's name; the font, size and line width of a note; the thirteen bundled themes; and themes as files in a themes folder. The polish, called 8d below, was built the same day too: Increase Contrast, the last of the motion, a menu bar with what macOS expects, a name for every control, and the app's stray temporary files cleared at start-up. Milestone 9, the inline editor option, was built the same day as well: Settings → Editor offers an experimental inline style beside the source style, and drawn code has a title bar with Copy and Edit, and diagrams and images Save, in both views. Tags, milestone 10, were added the same day at the user's asking: a `#tag` or a tag in front matter lists the note under the tag in the sidebar, a tag is a chip in the read view and the inline style, and the search, the palette and the MCP server's `list_tags` find notes by tag. `cargo test` passes with 504 tests in `core`, 51 in the app and 59 in `crates/mcp`; clippy and the format check are clean.

Until 8b everything was run as a bare program from `cargo`, driven by GPUI Kit's test driver against sample folders. 8b, built on 20 December 2026, made it a bundled app: `Russ.MD.app` is assembled by scripts and has been run on this Mac from inside the bundle, the checks ran on GitHub for every push that touches code until the user had that workflow removed the same day, so they now run on this Mac before each push, and a workflow started by hand builds, signs and notarises it there ([release.md](release.md)). The user added the six secrets it reads later that day, and its signed run worked: the app is signed with the Developer ID certificate, notarised and stapled, in a disk image that is too. So the things that could only be settled with a signed app can now be. Those checks are the user's; the steps are at the end of the plan's note on milestone 8b. A release workflow started by a version tag, with the Homebrew cask, was also written that day at the user's request, and has not run.

## Decisions that are the user's, before the rest of milestone 8

| Question | Why it matters | Where it is in the plan |
|----------|----------------|-------------------------|
| Is the pinned group right as drawn? | It was drawn in the mockup and built by the same session, as the plan asked, and the user has not seen it: two quiet labels, "Pinned" and "Notes", and no mark on a pinned row | Section 3.1; the design document, section 7.2; step 3 of the note on milestone 8a |
| May a sample folder be tried in a real iCloud Drive? | Showing and fetching a note that is not downloaded was built from Apple's documentation and checked with stand-in files only. No session may point a build at a sync client's folder unasked | Section 3.6; section 7, "Cloud folders"; step 8 of the note on milestone 8a |
| Is there an Apple Developer Program membership? | Answered on 20 December 2026: yes. The signed build worked with the user's Developer ID certificate and App Store Connect key | Section 9, question 1 |
| Will the signing certificate and the notarising key be added to this repository's secrets? | Answered on 20 December 2026: the user added all six, and the signed build worked. A seventh, `HOMEBREW_TAP_TOKEN`, is needed for the release to update the cask, and is not yet added. Only the user can add them; no session should handle them | Decision 29; [release.md](release.md), sections 6 and 8 |
| Apple silicon only, or a universal build for Intel Macs too? | It changes the build and the size of the download | Section 9, question 2 |
| Should the rest of milestone 8 be split, and in what order? | It still holds the release. The window features were built first, as 8a, then the settings and themes as 8c and the polish as 8d. A suggestion for the rest is below | Not in the plan |
| When does the repository become public? | The Homebrew cask downloads the disk image from a GitHub Release, which nobody else can reach while the repository is private | Section 10; decision 29 |
| Does the app still need its own notice of a new version? | With Homebrew installing it, `brew upgrade` is the update | Section 10 |
| May a step need full Xcode? | Largely answered by decision 29: the release is built on GitHub's macOS runners, which have Xcode, so signing, notarising and the icon's compiling happen there and this Mac still needs only the Command Line Tools. The runner's Xcode can compile an Icon Composer file: 8b tried it in a run ([release.md](release.md), section 2). The file itself is still to be made, by hand | `AGENTS.md`; the design document, section 14.4, on the icon |
| Should the app be allowed to fetch an image over plain `http`? | macOS refuses it for a bundled app unless its `Info.plist` allows it. `https` is unaffected. The bundle 8b built allows no exception, so plain `http` is refused until this is answered | Section 7, "Fetching an image over plain `http`" |

One more only arises if the LanguageTool check fails with the signed app: whether an optional built-in checker that sends the note's text to a LanguageTool server is acceptable, and with which servers (section 9, question 3).

## Milestone 8: Polish and release

The row in section 6 of the plan is the full list. It is grouped here by kind of work.

### New things in the window

Built on 20 December 2026 as 8a: the sidebar calendar and the Settings row, moving a folder, pinned notes, resizing and collapsing with focus mode, the editor's three keys, notes still in the cloud, and the window's layout. The plan's note on milestone 8a says what was checked and what was not. Increase Contrast, the one item of this kind that 8a left, was built with the polish, 8d.

### Settings still to come

Built on 20 December 2026 as 8c: the editor's font, size and line width, the daily folder's name, reopening the last note, and opening at login, in a new General pane. The plan's note on milestone 8c says what was checked and what was not. One item is left, and it waits for a decision:

- The update check (plan section 10). Not built: whether the app needs one beside `brew upgrade` is the user's to say.

### Themes

Built on 20 December 2026 as 8c: the thirteen bundled themes, each a file written from section 5.6 of the design document and checked against it by a test, and themes as JSON files in the app's themes folder. All fifteen were looked at in the window, the capture panel, the quick entry box, the read view's code and diagrams, and Settings. Two things are left:

- The bundled themes' values checked against their upstream definitions, and each theme's licence recorded, which section 5.6 of the design document asks for before release.
- The themes seen over a real desktop. A test screenshot does not show the window's blur, and Solarized Dark and One Dark, whose text is a mid grey, looked faint in the sidebar with the glass at its default. Step 4 of the plan's note on milestone 8c.

### Polish

Built on 20 December 2026 as 8d: Increase Contrast, the typography pass, the slide of the edit and read switch with the cross-fade and the drawn tick, moving the app's own stray temporary files to the Trash at start-up, the measure of what compiling shaders at launch costs, the menu bar, and a name and a role for every control. The "Duplicate a11y node id" stop was found, without VoiceOver, and fixed: the read view gave every second-level heading in a note the same element id. The plan's note on milestone 8d says what was checked and what was not. What is left is for a person:

- The menus, as macOS draws them. No session has ever opened one: the test driver cannot. 8d read every item, key and dimmed state back from AppKit and corrected them, and added About, Services, Hide, Minimise, Zoom and full screen. Step 2 of the plan's note on milestone 8d.
- VoiceOver throughout. Every control now has a name, a role and its state in the tree macOS reads, and nothing has been listened to. Step 6 of that note. One thing is known not to be reached: a task's checkbox in the read view, which is GPUI Kit's.
- The traffic lights as macOS draws them. Their place was read from the window and is clear of the search field with the sidebar hidden and of the week strip in focus mode; they have not been looked at. Step 3 of that note.
- Motion at its real speed, and Increase Contrast and Reduce Motion with the real system settings. Steps 4 and 5 of that note.

### The release

- The app icon as an Icon Composer file, its clear and tinted appearances seen as macOS renders them, and an icon for versions of macOS before 26 (design section 14.4). The artwork is in `assets/brand/`. 8b made the icon for versions before 26, `packaging/AppIcon.icns`, which is also what newer versions show until there is an Icon Composer file. That file is still to be made, by hand, in Icon Composer.
- `Russ.MD.app` with its `Info.plist`, signed with a Developer ID and notarised, with `russmd-mcp` signed inside it, in a disk image. It is built by a GitHub Actions workflow and installed through a Homebrew cask (decision 29); the section on the release route below has the detail. 8b built the bundle, the disk image and a workflow that signs and notarises them when it is started by hand, and it has run with the certificate and worked. The release from a tag, the GitHub Release and the cask were written on 20 December 2026 in `release.yml` and have not run; the cask waits for the repository to be public.
- The third-party licence notices the dependencies require, including those of the MPL-2.0 crates (decision 19).
- The update check, if one is still wanted beside `brew upgrade`.
- A universal build, if Intel Macs are wanted.

### Checks that wait for the signed app

- **LanguageTool for Desktop**, in the editor and the capture panel. The first try, with the bare program, did not work; the user's view was that it needs a signed app. The steps are in the plan's note on milestone 2. The result decides whether question 3 of section 9 is needed. It is now to be tried in both editor styles: how the inline style behaves with LanguageTool, or with the Writing Tools macOS offers, is not known (step 8 of the plan's note on milestone 9).
- **AI access from a real Claude Desktop and a real Claude Code.** Nine steps at the end of the plan's note on milestone 7. Steps 3 and 6 add one entry called `russmd` to the user's own configuration and steps 5 and 8 take it out. Two things in particular are unconfirmed: where Claude Code keeps a server added at user scope, and whether entries are signed "Claude" and "Claude Code" by the real clients.
- **Launch at login**, and the app finding its own `russmd-mcp` after being moved. Opening at login is built and has been seen only with a stand-in for what macOS says; step 5 of the plan's note on milestone 8c has the steps. Since 20 December 2026 the switch is unavailable in a copy macOS runs from its disk image or from Downloads, and asks for the app to be moved to Applications; step 5 now starts by opening the signed app from its disk image to see that. That the app finds its own `russmd-mcp` after being moved was seen in 8b, with a bundle signed for this Mac only.
- **An image fetched from a real site.**

The steps for getting the signed app, and then for each of these, are at the end of the plan's note on milestone 8b. That note also asks for the wording of macOS's permission prompts to be read, which nobody has seen.

### A check that waits for a real sync service

- **A note that is not downloaded.** Whether macOS marks it as Apple's documentation says, whether listing the folder leaves it in the cloud, and what a read does with and without a connection. It needs a sample folder in iCloud Drive or another sync client, which is the user's to make or to ask for. Step 8 of the plan's note on milestone 8a has the steps.

## The release route: built in GitHub, installed through Homebrew

Settled by the user on 20 December 2026 (decision 29 of the plan): "we will be deploying through Homebrew and building in github". They named Token Use, another of their apps, as the pattern. Its workflow was read that day from a local checkout: `.github/workflows/ci.yml`, `.github/workflows/update-tap.yml`, `.github/workflows/signing-check.yml` and `docs/development/deployments.md`. Nothing was copied from it into this repository; this is what it does and what follows for Russ.MD.

**What Token Use does**

- On every push and pull request: the format check, `cargo check`, clippy with warnings as errors, the tests, and an audit of the locked dependencies.
- A release is a tag such as `v1.2.3`. A job refuses the release unless the tag matches the version in every manifest and a non-empty `docs/releases/<version>.md` exists; that file becomes the release's title and notes.
- The macOS app is built on a GitHub macOS runner, for Apple silicon only. A Developer ID Application certificate is taken from the repository's secrets into a temporary keychain, and the app is notarised with an App Store Connect key, also from secrets.
- The result is checked before it is published: the signature of the disk image, then, with it mounted, the app's signature, its notarisation ticket and Gatekeeper's verdict.
- The disk image and a checksum file are attached to a GitHub Release.
- A second workflow then writes a cask, with the version and the checksum, into the user's public tap, `homebrew-tap`, and pushes it with a token held as a secret.
- A separate workflow, run by hand, proves that signing works without cutting a release. Here the release workflow calls that same workflow, so the two cannot drift apart.

**What carries over, and what does not**

| | Token Use | Russ.MD |
|---|---|---|
| The trigger | A version tag | The same |
| Version and release notes | Tag checked against the manifests; notes in `docs/releases/` | The same shape. The workspace version is `0.0.0` today |
| Signing and notarising | Certificate and key from secrets | The same secrets, added to this repository by the user |
| Making the bundle | Tauri does all of it: the bundle, signing, notarising and the disk image | **GPUI has no bundler.** The workflow has to assemble `Russ.MD.app` itself (the `Info.plist`, the icon, `russmd` and `russmd-mcp`), sign each program with the hardened runtime and then the app, submit it for notarising, staple the ticket and make the disk image. Whether that is a script or a packaging tool is for the session that builds it; permissive licences only |
| Checking the result | Signature, ticket and Gatekeeper | The same, and `russmd-mcp` inside the bundle checked too |
| Platforms | macOS, Windows and Linux, a terminal program and a desktop app | macOS only, one app |
| The cask | In the user's tap, Apple silicon only | The same tap. A cask installs to `/Applications`, so the path Connect writes for `russmd-mcp` stays the same across upgrades |
| Updates | Tauri's updater | None of its own; `brew upgrade` |

**What it changes above**

- The membership question is probably answered, the Xcode question largely is, and the download is a GitHub Release, not a file at `russ.md`.
- The repository has to be public, or the releases have to live somewhere public, before anyone else can install through the cask.
- Token Use ships its desktop app for Apple silicon only. Unless the user says otherwise, the same is assumed here, which would answer the Intel question.
- GitHub charges for macOS runner time on a private repository at about ten times the rate of Linux: $0.062 a minute against $0.006, read from its pricing page on 20 December 2026, with a plan's included use worth roughly 190 to 290 macOS minutes a month. 8b's checks therefore run the format check on Linux first, keep the built dependencies between runs, cancel a run a newer push replaces and skip pushes that touch only documents, packaging or scripts ([release.md](release.md), section 8). Runs on a public repository's standard runners are free.
- Still to name: the cask (`russ-md` is the obvious one).

## Checks only a person can make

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

## A suggested order for milestone 8

This is a suggestion, not the plan. 8a is built; what follows is the order suggested for the rest. Milestone 8 is several sessions' work, and its parts depend on each other in one way that matters: the signed app unblocks checks whose results could change other work, the LanguageTool check most of all. So a first bundle is worth making early, before the polish, not at the end.

```mermaid
flowchart TD
    q["The user's answers:<br/>Developer Program, Intel, Xcode"] --> b
    a["8a · The window (built)<br/>calendar, pinned notes, moving a folder,<br/>resize and collapse, editor keys,<br/>cloud state, window layout"] --> c
    b["8b · A first bundle, built in GitHub (built,<br/>and signed and notarised for real)<br/>Info.plist, icon,<br/>signing, notarising, russmd-mcp inside"] --> k["Checks with the signed app<br/>LanguageTool, Claude Desktop,<br/>Claude Code, a real image fetch"]
    k --> c["8c · Settings and themes (built)<br/>editor font and width, daily folder name,<br/>thirteen themes, themes as files"]
    c --> d["8d · Polish (built; the menus on screen<br/>and VoiceOver are the user's to try)<br/>typography, menus, motion, Increase Contrast,<br/>accessibility names, stray files, shader cost"]
    d --> e["8e · Release (its workflow written, not run)<br/>version tag, GitHub Release, Homebrew cask,<br/>licence notices, release notes"]
```

- **8a is built**, on 20 December 2026. It leaves the user two things to look at, both in the table at the top: the pinned group as drawn, and a note that is not downloaded in a real sync folder.
- **8c is built**, on 20 December 2026, before the signed bundle and not after it as drawn: the user asked for the rest of the plan to be built while the signing secrets were still to come. It leaves the checks in the table above, and the update check undecided.
- **8d is built**, on 20 December 2026, also before the signed bundle. It leaves the checks in the table above: the menus on screen and VoiceOver most of all.
- **8b is built**, on 20 December 2026, as far as it can be without the secrets: the bundle, the checks, and the workflow that is run by hand and hands back a signed, notarised app without cutting a release. It leaves the user one thing to do before anything can follow from it: add the six secrets and run the workflow. Opening at login was listed under 8b and was built with the settings of 8c.
- The sessions share one checkout, so they run one after another, not side by side. 8b and 8c were run side by side all the same, on 20 December 2026. It worked because 8b kept to files of its own and did its building in a copy of the repository under `target/`, and it cost one thing: both built opening at login, and one of the two was thrown away.

## Milestone 9: Inline editor option

Built on 20 December 2026, after its proof of one paragraph on GPUI Kit's `editor_host` held. Settings → Editor has "Editor style: Source / Inline (experimental)", with Source the default. In the inline style the note is drawn block by block as the read view draws it, and the block the caret is in shows its markdown; the view is a second front end on the source editor's own state, so typing, undo, autosave and spelling are shared. Links are links, with a popover; a selection has a formatting bar; drawn code has a title bar with Copy and Edit, and diagrams and images have Save, in both views. It was checked in Paper Light and Paper Dark with the test driver, with a regression pass of the source style and the read view, and what was found wrong was put right. The plan's note on milestone 9 says what was built, seen, settled and left, with nine steps for a person. What is left:

- **The checks for a person** in the table above, and the writing tools with the signed app (above).
- **Typing in a very long note is slow.** The inline style parses the whole note again on every key, on the main thread: about 125 ms a key at 8,777 lines, against section 4's target of no dropped frames at 10,000. An ordinary note is far inside a frame. Meeting the target would need the note parsed again only around the change, which GPUI Kit's parser does not offer. Whether that is worth doing, or the style stays experimental with this limit, is the user's to say once they have tried it (step 9 of the note).
- Its smaller limits, for whoever takes it further: the caret does not blink, the popover and the formatting bar are in the inline style only, up and down step over blank lines between blocks, a code block showing its markdown has no title bar, and a click on a footnote's mark goes nowhere.

## What is not in either milestone

Every "not built" marker in the plan and the design document names milestone 8 or 9. One defect turned up while milestone 9 was checked that belongs to neither: it is in the renames of milestones 2 and 5, and is in the plan's note on milestone 9. A title with `#` in it, such as one typed by mistake before a heading's mark, became a file name that a wiki link cannot express, because `#` starts a heading in a link. The rename after the title changed rewrote the links to `[[Q# Project kickoff]]`, which then pointed at a note "Q", and when the title was put back the links were not rewritten again, so they stayed broken. `|`, `[` and `]` in a title did the same. It was fixed on 20 December 2026: those four characters are left out of the file name a title gives, as `:` already was (the plan, section 3.5), so the link a rename writes always finds the note. A folder name given in the app refuses the same four characters, for the same reason. If the build turns up anything else that belongs to neither milestone, the plan is changed in the same commit and says why, as `AGENTS.md` asks.
