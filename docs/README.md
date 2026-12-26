# Russ.MD documentation

Russ.MD is a native macOS app for keeping markdown notes. This folder holds its documentation. Start with the part that matches what you want to do.

## Using the app

The [user guide](guide/README.md) is for anyone who has the app, or is about to install it. It uses the words you see on screen.

| If you want to | Read |
|----------------|------|
| Install the app and find your way around the window | [Getting started](guide/getting-started.md) |
| Write, format, file, pin and delete notes | [Writing notes](guide/writing-notes.md) |
| Read a note rendered, or export it as a web page or a PDF | [Reading and exporting](guide/reading-and-exporting.md) |
| Keep a daily note and add to it from any app | [Daily notes and capture](guide/daily-notes-and-capture.md) |
| Find a note, search them all, use tags and wiki links | [Finding and linking](guide/finding-and-linking.md) |
| Save web pages and sort them into collections | [Saving links](guide/saving-links.md) |
| Change the theme, the editor and the other settings | [Themes and settings](guide/themes-and-settings.md) |
| Let Claude Desktop or Claude Code use your notes | [AI assistants](guide/ai-assistants.md) |
| Know where your notes and the app's own files are kept | [How your notes are kept](guide/how-notes-are-kept.md) |
| Look up a key | [Keyboard shortcuts](guide/keyboard-shortcuts.md) |
| Fix something that does not work | [Troubleshooting](guide/troubleshooting.md) |

## What changed in each release

[`releases/`](releases/) has a note for each release: what is new, what was fixed and how to install it. [`unreleased.md`](releases/unreleased.md) has what has changed on `main` since the last one.

## Working on the app

These documents are for anyone changing the code. Read [AGENTS.md](../AGENTS.md) at the top of the repository first: it has the working rules, and the order to read the rest in.

| Document | What it settles |
|----------|-----------------|
| [Development plan](development/plan.md) | What the app does, the decisions already made, the stack and its versions, the milestones and the risks |
| [Design](development/design.md) | How the app looks: surfaces, colours, themes, type, components, states and motion |
| [Pro design scope](development/apple-notes-pro.md) | Completed work, regression checks, scale measurements and manual checks still open |
| [Pro window preview](development/mockups/pro.html) | Compare layouts, editors, calendars, Links, Explore and Settings in both appearances. [Inspect Source folding](development/mockups/pro.html#source/light/detail). |
| [Building, signing and releasing](development/release.md) | How the app is bundled, checked and signed, the workflows on GitHub, and what a run costs |
| [Search by meaning](development/search-by-meaning.md) | A feature that is not built: the models, their sizes and licences, privacy, and what to try first |
| [Milestones 8 to 10](development/milestones-8-and-9.md) | What was left after milestone 7, as it was planned and then built |
| [The website](development/site.md) | The home page, the about page and the tools at russ.md, and how they are published |
| [Spike findings](development/spikes.md) | What the experiments of milestone 0 found, and what they changed in the plan |

[`development/mockups/`](development/mockups/) also holds the pages the logo, the app icon and the menu bar icon were chosen from.

## Other folders

[`images/`](images/) holds the screenshots the README and the user guide show, one for each of Pro Light and Pro Dark.
