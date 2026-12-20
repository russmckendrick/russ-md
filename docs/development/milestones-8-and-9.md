# Milestones 8 and 9: what is left

Written on 19 December 2026, after milestone 7 was built and checked, so that the next piece of work can start from one page. The release route was added on 20 December 2026, when the user settled it. It gathers what [plan.md](plan.md) and [design.md](design.md) already give to milestones 8 and 9; it decides nothing. Where it suggests an order or a split, that is the coordinating session's suggestion and is marked as one. The plan remains the authority: if the two disagree, the plan is right and this page is out of date.

## Where things stand

Milestones 0 to 7 are built and pushed. The app opens a notes folder, edits and reads notes, keeps a daily note, captures from anywhere, searches, follows and rewrites links, takes images, exports web pages and PDFs, and gives AI assistants the folder through `russmd-mcp` within limits the user sets. `cargo test` passes with 375 tests in `core`, 43 in the app and 57 in `crates/mcp`; clippy and the format check are clean.

Everything so far has been run as a bare program from `cargo`, driven by GPUI Kit's test driver against sample folders. It has never been a bundled, signed app, and several things can only be settled once it is. That is the main reason milestone 8 is large.

## Decisions that are the user's, before milestone 8 starts

| Question | Why it matters | Where it is in the plan |
|----------|----------------|-------------------------|
| Is there an Apple Developer Program membership? | Signing and notarising need one. Without it there is no signed app, and the LanguageTool check, launch at login and the real check of AI access all wait. Token Use is released signed, so there appears to be one; to confirm | Section 9, question 1 |
| Will the signing certificate and the notarising key be added to this repository's secrets? | The release workflow reads them. Only the user can add them; no session should handle them | Decision 29; the section on the release route below |
| Apple silicon only, or a universal build for Intel Macs too? | It changes the build and the size of the download | Section 9, question 2 |
| Should milestone 8 be split, and in what order? | It now holds new features, settings, thirteen themes, polish and the release. A suggestion is below | Not in the plan |
| When does the repository become public? | The Homebrew cask downloads the disk image from a GitHub Release, which nobody else can reach while the repository is private | Section 10; decision 29 |
| Does the app still need its own notice of a new version? | With Homebrew installing it, `brew upgrade` is the update | Section 10 |
| May a step need full Xcode? | Largely answered by decision 29: the release is built on GitHub's macOS runners, which have Xcode, so signing, notarising and the icon's compiling happen there and this Mac still needs only the Command Line Tools. Whether the runner's Xcode can compile an Icon Composer file has not been checked | `AGENTS.md`; the design document, section 14.4, on the icon |
| Should the app be allowed to fetch an image over plain `http`? | macOS refuses it for a bundled app unless its `Info.plist` allows it. `https` is unaffected | Section 7, "Fetching an image over plain `http`" |

One more only arises if the LanguageTool check fails with the signed app: whether an optional built-in checker that sends the note's text to a LanguageTool server is acceptable, and with which servers (section 9, question 3).

## Milestone 8: Polish and release

The row in section 6 of the plan is the full list. It is grouped here by kind of work.

### New things in the window

These were described in the plan or asked for by the user, and given to this milestone by the user on 19 December 2026.

| Item | What it is | Specified in |
|------|------------|--------------|
| Sidebar calendar | A Calendar row at the foot of the sidebar; a click opens a month calendar beneath it and another closes it. A dot under days with a daily note, today in the accent, a click on a day opens that day's note | Decision 28; plan 3.2; design 7.12; the mockup |
| Settings row | The last row of the sidebar, under the calendar, opening Settings | Decision 30; design 7.1; the mockup |
| Moving a folder | Dragging a folder into another, with links fixed as for a renamed folder | Plan 3.1 |
| Pinned notes | A pinned group at the top of the note list. To be drawn in the mockup before it is built | Plan 3.1 |
| Resizing and collapsing | The sidebar and the note list resize and collapse; with both hidden the window is the sheet alone (focus mode). `⌘\` and `⌘⇧\` | Plan 3.1 and 3.9; design 3 and 9 |
| Editor keys | `⌘L` toggles the task on the current line; `⌘B` and `⌘I` for bold and italic | Plan 3.7 and 3.9 |
| Notes still in the cloud | A note a sync client has not downloaded yet is shown as such, and opening it fetches it | Plan 3.6; design 8 |
| Increase Contrast | Stronger hairlines and tints and darker secondary text when macOS asks for it | Design 10 |
| Window layout | The window's size, place and column widths are remembered | Plan 3.4 |

### Settings still to come

- Editor: font, size and line width (plan 3.12 and 4.1; design 6.1).
- The daily folder's name, and reopening the last note at launch in place of today's (plan 3.2).
- Launch at login, which needs the bundled app (plan 3.3).
- The update check (plan section 10).

### Themes

- The bundled set beside Paper Light and Paper Dark: Dracula, Nord, Tokyo Night, One Dark, Catppuccin Mocha and Latte, Gruvbox dark and light, Solarized dark and light, Monokai, and GitHub dark and light. Thirteen in all, each written from the values in section 5.6 of the design document. The theme picker lists a theme as soon as it is added.
- Themes as JSON files in the app's themes folder, so that one that is not bundled can be added (plan 4.1).
- Each needs looking at in the window, the capture panel, the quick entry box, the read view's code and diagrams, and Settings.

### Polish

- A typography pass against section 4 of the plan and the design document.
- The menus, as macOS draws them. No session has ever opened one: the test driver cannot. Every menu item added since milestone 2 is untried on screen.
- Motion: the slide of the edit and read switch and the drawn tick of a checkbox (design 9). Other motion is built and has been seen only as its first and last frame.
- Removing the app's own stray temporary files from the notes folder at start-up, which a save cut short can leave (plan section 7).
- Measuring what compiling shaders at launch costs (plan section 7).
- The "Duplicate a11y node id" stop. A debug build has stopped on it twice, once in milestone 4 and once in milestone 7, and it has not been reproduced on demand. It is a debug check and is not in a release build, but it points at something. To be looked for with VoiceOver running.
- VoiceOver throughout. It has not been tried anywhere, and section 10 says it matters more once the app is shared.

### The release

- The app icon as an Icon Composer file, its clear and tinted appearances seen as macOS renders them, and an icon for versions of macOS before 26 (design section 14.4). The artwork is in `assets/brand/`.
- `Russ.MD.app` with its `Info.plist`, signed with a Developer ID and notarised, with `russmd-mcp` signed inside it, in a disk image. It is built by a GitHub Actions workflow and installed through a Homebrew cask (decision 29); the section on the release route below has the detail.
- The third-party licence notices the dependencies require, including those of the MPL-2.0 crates (decision 19).
- The update check, if one is still wanted beside `brew upgrade`.
- A universal build, if Intel Macs are wanted.

### Checks that wait for the signed app

- **LanguageTool for Desktop**, in the editor and the capture panel. The first try, with the bare program, did not work; the user's view was that it needs a signed app. The steps are in the plan's note on milestone 2. The result decides whether question 3 of section 9 is needed.
- **AI access from a real Claude Desktop and a real Claude Code.** Nine steps at the end of the plan's note on milestone 7. Steps 3 and 6 add one entry called `russmd` to the user's own configuration and steps 5 and 8 take it out. Two things in particular are unconfirmed: where Claude Code keeps a server added at user scope, and whether entries are signed "Claude" and "Claude Code" by the real clients.
- **Launch at login**, and the app finding its own `russmd-mcp` after being moved.
- **An image fetched from a real site.**

## The release route: built in GitHub, installed through Homebrew

Settled by the user on 20 December 2026 (decision 29 of the plan): "we will be deploying through Homebrew and building in github". They named Token Use, another of their apps, as the pattern. Its workflow was read that day from a local checkout: `.github/workflows/ci.yml`, `.github/workflows/update-tap.yml`, `.github/workflows/signing-check.yml` and `docs/development/deployments.md`. Nothing was copied from it into this repository; this is what it does and what follows for Russ.MD.

**What Token Use does**

- On every push and pull request: the format check, `cargo check`, clippy with warnings as errors, the tests, and an audit of the locked dependencies.
- A release is a tag such as `v1.2.3`. A job refuses the release unless the tag matches the version in every manifest and a non-empty `docs/releases/<version>.md` exists; that file becomes the release's title and notes.
- The macOS app is built on a GitHub macOS runner, for Apple silicon only. A Developer ID Application certificate is taken from the repository's secrets into a temporary keychain, and the app is notarised with an App Store Connect key, also from secrets.
- The result is checked before it is published: the signature of the disk image, then, with it mounted, the app's signature, its notarisation ticket and Gatekeeper's verdict.
- The disk image and a checksum file are attached to a GitHub Release.
- A second workflow then writes a cask, with the version and the checksum, into the user's public tap, `homebrew-tap`, and pushes it with a token held as a secret.
- A separate workflow, run by hand, proves that signing works without cutting a release.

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
- GitHub counts macOS runner time on a private repository at a higher rate than Linux. A full build of this workspace on every push is worth a thought while the repository is private. This is from memory and should be checked against GitHub's current pricing.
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

## A suggested order for milestone 8

This is a suggestion, not the plan. Milestone 8 is several sessions' work, and its parts depend on each other in one way that matters: the signed app unblocks checks whose results could change other work, the LanguageTool check most of all. So a first bundle is worth making early, before the polish, not at the end.

```mermaid
flowchart TD
    q["The user's answers:<br/>Developer Program, Intel, Xcode"] --> b
    a["8a · The window<br/>calendar, pinned notes, moving a folder,<br/>resize and collapse, editor keys,<br/>cloud state, window layout"] --> c
    b["8b · A first signed bundle, built in GitHub<br/>checks on every push, Info.plist, icon,<br/>signing, notarising, russmd-mcp inside,<br/>launch at login"] --> k["Checks with the signed app<br/>LanguageTool, Claude Desktop,<br/>Claude Code, a real image fetch"]
    k --> c["8c · Settings and themes<br/>editor font and width, daily folder name,<br/>thirteen themes, themes as files"]
    c --> d["8d · Polish<br/>typography, menus, motion, Increase Contrast,<br/>VoiceOver, stray files, shader cost"]
    d --> e["8e · Release<br/>version tag, GitHub Release, Homebrew cask,<br/>licence notices, release notes"]
```

- **8a needs nothing from the user** and can start at once. The pinned group is drawn in the mockup first, as the plan asks.
- **8b waits for the answers** in the table at the top, and for the secrets. It can follow 8a or go first if they are ready. Its first aim is a workflow that can be run by hand and hands back a signed, notarised app without cutting a release, so that the checks that wait for a signed app can be made early.
- The sessions share one checkout, so they run one after another, not side by side.

## Milestone 9: Inline editor option

An experimental second editing style, chosen in Settings as "Editor style: Source / Inline (experimental)". It is scheduled last so that it cannot hold up a usable app, and the app is complete against the agreed scope without it.

**What it is.** Bear-style editing: headings at their real size, markdown marks hidden except in the block being edited, images and checkboxes drawn in place. It is also where fenced code becomes monospaced while editing, which the stock editor cannot do (decision 21).

**Why it is its own milestone.** GPUI Kit's `Editor` cannot do it: it draws one font at one size and hides whole rows only. The two open-source GPUI apps that format markdown as you type each wrote their own editor, of about 42,000 and 35,000 lines.

**The route milestone 0 found.** GPUI Kit has a public module, `gpui_kit::base::text::editor_host`, which lays out and paints the same blocks as the read view for an editor that lives outside the library, and returns the geometry of each piece of text. Caret, selection, input method and undo would be ours; layout and painting would not. The estimate on that route is 6,000 to 10,000 lines plus 2,500 to 4,000 of tests. Two choices keep it small: the markdown source stays the document, so nothing is converted and the author's formatting cannot be lost; and marks are revealed for the whole block the caret is in. [spikes.md](spikes.md) has the breakdown.

**The first step is a proof, and it can stop there.** The module is new and no application was found that uses it. The milestone starts by proving one paragraph end to end: typing, the caret, selection, and an input method. If that fails, the milestone stops and says so; the source editor stays the only style.

**What carries over from the source editor and must not regress:** spell checking, find in the note, what is offered after `[[`, following links, image paste and drop, autosave, and whatever the LanguageTool check in milestone 8 establishes about writing tools.

**Suggested shape, again a suggestion:** the proof as one short session with a plain answer, then the rest only on the user's go-ahead.

## What is not in either milestone

Nothing is known to be unowned. Every "not built" marker in the plan and the design document names milestone 8 or 9. If the build turns up something that belongs to neither, the plan is changed in the same commit and says why, as `AGENTS.md` asks.
