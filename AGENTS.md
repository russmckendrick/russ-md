# Russ.MD — notes for agents

Russ.MD is a native macOS markdown notes app written in Rust on [GPUI](https://gpui.rs/) with the [GPUI Kit](https://gpui-kit.com) component library. Notes are plain `.md` files in a folder the user chooses. It has a daily note, a global-hotkey capture panel, a menu bar icon with a quick entry box and a rendered read view. A second program, `russmd-mcp` in `crates/mcp`, is an MCP server that lets AI clients use the notes folder, within the limits the user sets in Settings → AI access; it was built in milestone 7. A third, `russmd-cli` in `crates/cli`, is the `russmd` command and the version of the app that runs in a terminal. A fourth, `russmd-share` in `crates/share`, is Russ.MD in the Share menu of other apps.

> **Important: read [docs/development/ux.md](docs/development/ux.md) before you add or change anything a user sees or presses.** It says where a control goes, which icon and words it has, what `esc` and the other keys do, and how the terminal version does the same. The user asked for it on 27 December 2026, so that the app does not drift apart again.
>
> - Run its checklist (section 1) before you call an interface change done.
> - If no rule covers what you are adding, do what the nearest thing in the app does, and add the rule to the guide in the same commit.
> - Do not give an icon a second meaning, or a command a second name.
>
> **Important: the terminal version must have the same features as the desktop app.** The user asked for this on 27 December 2026. A feature that is added to or changed in `crates/app` is added or changed in `crates/cli` in the same piece of work, and the other way round. Put what both need in `crates/core`. It is not done while only one of them has it. Not everything is possible in a terminal: leave something out only when a terminal cannot do it, and list it with the reason in [section 11 of the guide](docs/development/ux.md#11-in-a-terminal), which also has the gaps that are still to be closed.

## Read these first

| Document | What it settles |
|----------|-----------------|
| [docs/development/plan.md](docs/development/plan.md) | What the app does, the decisions already made (section 2), the stack and versions (5.1), the milestones (6) and the risks (7) |
| [docs/development/design.md](docs/development/design.md) | How it looks: surfaces, colour tokens, themes, type scale, components, states, motion |
| [docs/development/ux.md](docs/development/ux.md) | **How it behaves, and the one to read before any change to the interface:** where things go, icons, keys, panels, words, and the terminal version |
| [docs/development/mockups/paper-glass.html](docs/development/mockups/paper-glass.html) | The clickable visual reference. Where it and the design document disagree, the mockup wins |
| [docs/development/language.md](docs/development/language.md) | Where the app's text is, how the code says it, how to add or change it |
| [docs/development/release.md](docs/development/release.md) | How the app is bundled, checked and signed: the scripts, the workflows on GitHub, the secrets by name, and what a run costs |

The decisions in section 2 of the plan and the design are locked. Do not reopen them. If the code shows that one cannot be met, stop and say so; do not quietly substitute something else.

## How work is organised

- Work proceeds one milestone at a time, in the order in section 6 of the plan. Each milestone ends with something that builds and runs.
- Milestone 0 is spikes. Spike code lives in `spikes/` and is throwaway. Its findings are written to `docs/development/spikes.md`, and the plan is updated where a finding changes it.
- When a milestone is finished, update the plan's status line and tick the milestone off. Keep the plan true: if the build departs from it, change the plan in the same commit and say why.
- Do not start the next milestone without being asked.

## Rules that are easy to break

- **`crates/core` never depends on GPUI.** Everything that is not UI lives there so it can be tested without a window, and so the MCP server can be built from it.
- **Text that a person reads goes in `crates/core/lang/en-GB.toml`,** for the app and the terminal version both, and never in the Rust code. The user asked for this on 27 December 2026: "all text should be in the TOML language file". Look there for the words first. [language.md](docs/development/language.md) says how to add one and what stays out of it, and a test (`crates/core/tests/language.rs`) fails on text in the code.
- **`crates/mcp` is the only crate that uses Tokio,** and it never depends on GPUI. It writes nothing but protocol messages to standard output; diagnostics go to standard error.
- **`crates/cli` never depends on GPUI or Tokio,** and acts as the user: the limits of AI access are not for it. It writes to the notes only through its `notes` module, and what it sends to a terminal goes through `notes::clean` or `render`, which take out what a terminal would act on. See section 3.30 of the plan.
- **`crates/share` never depends on GPUI or Tokio,** and is sandboxed, because macOS runs no extension that is not. It has that one entitlement and is to have no other. It cannot reach the notes: it leaves what was shared for the app and opens an address to say where (section 3.17 of the plan). Never try it with the real bundle, which would write to the user's notes: put it in the test app of `spikes/shortcuts`, with `TrialScheme` in its `Info.plist` (`trial` in `crates/share/src/main.rs`).
- **`crates/web` is `core`'s diagram editor for russ.md, as WebAssembly.** It never depends on GPUI or Tokio, and `core` must go on building for `wasm32-unknown-unknown` without its default features. Everyone who opens the Diagrams tool downloads it, so do not add to it lightly.
- **The MCP server enforces its own limits.** The access level, the private folders and the notes-folder boundary are checked on every call, by resolving the path and comparing components. See section 3.10 of the plan before touching it.
- **The notes folder holds only the user's notes.** App state goes in `~/Library/Application Support/Russ.MD/` and `~/Library/Caches/Russ.MD/`. Never write a hidden file, index or cache into the notes folder.
- **Writes are atomic.** Write a temporary file, then rename it over the original. The app never modifies YAML front matter by itself. There are three exceptions, all asked for by the user: renaming or removing a tag changes the tag there and no other byte (`core::retag`, section 3.13 of the plan), putting back an earlier version of a note restores that version's front matter, because the user asked for that text (section 3.25 of the plan), and putting a note in another column of a board changes its `status` there and no other byte (`core::front_matter::with_status`, section 3.42 of the plan). Preserve line endings.
- **Never develop against real notes.** Use a sample folder under `target/` or a temporary directory. Do not point a debug build at iCloud Drive or `~/Documents`.
- **Views take colours from the theme only.** No colour literals in view code. The nine theme tokens and the derived set are in section 5 of the design document.
- **The accent appears only in the places listed in section 5.5 of the design document.**
- **Disk access and indexing run off the main thread.**
- **Every user action is a named GPUI action,** so menus, key bindings and the palette share one code path.
- **Permissive licences only.** The project is MIT. Do not add GPL, AGPL or EPL dependencies. Zed's own `editor` and `markdown` crates are GPL and must not be used or copied from. `merman` is used with its default features and `parity-svg` (decision 20 in the plan), which `core` turns on through `all-diagrams`; `crates/web` has fewer. Its ELK layout features are EPL and stay off. `basic-memory` is AGPL: read it for ideas, copy nothing.

## Working with GPUI and GPUI Kit

- Both are new: `gpui` 0.3.0 is pre-1.0 and `gpui-kit` reached 1.0 on 14 December 2026. Do not write their APIs from memory. Read the docs, the crate source in `~/.cargo/registry`, or the examples in the repositories before using a component.
- Versions are pinned exactly. Do not upgrade a dependency as a side effect of other work.
- **`gpui-base` and `accesskit_macos` are patched copies in `vendor/`,** so that writing tools such as LanguageTool work in the editor. Never edit them by hand: changes go in `patches/<crate>/`, and `scripts/vendor.sh <crate> <version>` makes the copies again. `vendor/README.md` has the steps for updating GPUI Kit and for taking it all out once the fixes are released upstream. A test (`crates/app/tests/vendored_crates.rs`) and `scripts/verify.sh` fail if Cargo builds either crate from crates.io. Offering the patches upstream waits until the user asks.
- This Mac builds with the Command Line Tools. Xcode is installed too and is not the one selected. GPUI Kit enables `runtime_shaders`, so the build does not need the `metal` compiler. Do not add a step that needs Xcode without saying so.
- Reference apps to read for how a problem was solved: Quiet.md (MIT), Velotype (Apache-2.0), MarkForge (MIT according to its README; the repository has no licence file). Attribute anything borrowed.

## Inline, Read and long notes

- Read [the Inline review](docs/development/inline-review.md) before changing the note views. Source and Inline share the editor buffer, selection, undo and save path. Inline and Read share the reader’s typography, Markdown handling, blank lines and task geometry. Use `NoteType::column()` for note width, including the Inline scrollbar. Full width keeps the saved line width.
- At 32 KiB and above (`inline::LARGE_NOTE`), prepare Inline blocks off the main thread on open. Stage ordinary typing in the active block, shift following offsets and let one background parse check the full revision. Discard stale results. Reuse distant block heights only while width and typography match. Keep the caret destination laid out.
- In `workspace/editing.rs`, large Inline notes skip duplicate decorations and spelling in the hidden Source editor. Keep the shared scan and spell marks current. Restore Source styling on a mode switch. Compare `Scan::rescan_line` with a full scan in tests and fall back for structural edits. Simple task lists can be reparsed locally if their keys and ranges still match.
- Keep heading and task indexing linear in the note length. Count newlines between successive offsets in `core::passage`. Avoid counting from byte zero for every item. Title lookup can stop at the first level-one heading.
- Measure opening, typing near the end, scrolling and a task click far from the caret separately. Use an isolated 10,012-line sample with spelling on. Record the build profile. `RUSSMD_DRIVER_PROFILE=1` in a driver build measures only Inline render through prepaint. Compare command timings separately and try an optimised preview before judging lag. The review gives the sample and remaining slow cases.
- Todo, Inline and Read share the tick stroke. Start on a drawn frame and reverse on untick. Only Todo hides completed rows, after the animation. Keep saving independent of animation and check Reduce Motion.

## Checking work

- `cargo build`, `cargo test` and `cargo clippy --all-targets` must pass before a commit. `cargo fmt` before every commit. Run them on this Mac, and push only after they pass.
- `core` changes come with unit tests against temporary folders.
- UI changes are checked by launching the app and looking at it, in Paper Light and Paper Dark, against the mockup. A change that only compiles is not checked.
- Before pushing visible app changes or preparing a release, [refresh the guide screenshots](docs/development/site.md#refreshing-the-screenshots-before-pushing). Run `node scripts/screenshots.mjs` or the full site build, check every image in `target/screenshots/` and include the reviewed copies in `docs/images/` in the commit.
- Say plainly what was and was not verified.
- **The checks are not run on GitHub.** The user asked for that on 20 December 2026, because every run on a macOS runner uses up the account's Actions allowance. A workflow that ran them on every push was removed that day. Do not add a workflow, a job or a step that runs the tests, clippy or the format check on GitHub, and do not add a workflow that starts on a push to a branch or on a pull request. What is pushed has already been checked here.

## The bundle, GitHub and secrets

- **Never handle a secret's value.** The signing workflow reads six repository secrets by name, and the release workflow also uses `HOMEBREW_TAP_TOKEN` and `CLOUDFLARE_API_TOKEN`. Do not ask for, read, print, create or set a certificate, key, password or token; do not run `gh secret set`; do not look in the user's keychain. Adding them is the user's to do.
- **A run on GitHub costs money while the repository is private,** a macOS runner about ten times a Linux one. No push to a branch starts a run. The signed build and the website deployment can be started by hand. A version tag starts the release, which calls both. Do not start or rerun any workflow without being asked.
- Workflows get `contents: read` and nothing more, and every action is pinned to a commit with its version in a comment. So far only GitHub's own actions are used. Before adding one, check that the version exists and that its licence is permissive.
- The scripts in `scripts/` write only under `target/`, except `scripts/vendor.sh`, which writes only under `vendor/`, as the user asked on 20 December 2026. Do not install the bundle into `/Applications`, and do not register the app to open at login on this Mac.
- A release build is the installed app, with the real settings. Run one only from a terminal, with `--notes`, `--data-dir`, `--clients-home` and `--no-hotkeys` pointing under `target/`, and never by opening the bundle from the Finder.
- Pushing a tag such as `v0.1.0` is a release: `.github/workflows/release.yml` builds, signs and notarises, publishes the GitHub Release, updates the cask in the user's Homebrew tap and deploys russ.md. Do not create or push a tag, create a GitHub Release, or touch the tap, without being asked.
- Workflow, job and step names start with an emoji, at the user's request, as in their Token Use repository. Documentation and interface text stay without.

## Commits

- Commit as you go, at each coherent step, with a message that says what changed and why.
- **Track changes in `docs/releases/unreleased.md`.** The user asked for this on 20 December 2026: "Moving forward we should track the changes in an unreleased.md file in the releases folder". A commit that changes something a user of the app would notice adds it there, under New, Changed or Fixed, in the plain style of the release notes. When a release is cut, what it holds becomes `docs/releases/<version>.md`, and it goes back to its empty headings ([docs/development/release.md](docs/development/release.md), section 8).
- Push to `origin` after committing. The user set up a private GitHub repository on 19 December 2026 and asked for work to be pushed from then on. Push `main` as it is: never force-push, and if a push is refused, say so; do not rewrite history to get it through.
- Do not add or change a remote, change the repository's visibility or publish anything anywhere else without being asked.
- Nothing in `.claude/` is committed.

## Style

- British spelling in documentation and interface text (colour, organise, licence as a noun).
- Documentation is plain prose: no marketing language, no emoji.
- Diagrams in documentation are GitHub-compatible Mermaid in fenced `mermaid` blocks: core diagram types, quoted labels, no theme overrides, no click handlers, no HTML beyond `<br/>`. File trees stay as plain code blocks.
- Rust: default `rustfmt`, no `unwrap()` or `expect()` on anything that touches the disk or user input, errors carry enough context to act on.
- Interface text follows macOS conventions: capitals for commands and buttons, sentence case for everything else ([the guide](docs/development/ux.md), section 8), no trailing full stops on labels, real key glyphs (`⌘`, `⌥`, `⌃`, `⇧`, `↩`).
