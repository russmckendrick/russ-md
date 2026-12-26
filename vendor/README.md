# Patched crates

Two of GPUI Kit's dependencies are built from the copies in this folder, not from crates.io:

| Crate | Version | Licence | Used by | Patches |
|-------|---------|---------|---------|---------|
| `gpui-base` | 1.0.0 | Apache-2.0 | `gpui-kit` 1.0.0, for every input and text view | `patches/gpui-base/` |
| `accesskit_macos` | 0.26.3 | MIT or Apache-2.0 | `gpui_platform_macos` 0.3.0, to present the accessibility tree to macOS | `patches/accesskit_macos/` |

They are patched so that writing tools such as LanguageTool for Desktop can read and correct the note editor's text: a multi-line input gives the positions of its words, and a tool can select a range and replace it. The plan, section 5.8, has what was missing and how it was found. The fourth piece, letting a tool reach the focused field at all, is in our own code (`forward_window_focus` in `crates/app/src/system.rs`).

The inline editor also uses `patches/gpui-base/0004-inline-text-positions.patch`. It exposes the parser’s existing source ranges through `InlineNode::markdown_segments` and lets the reader’s heading plugin report its laid-out text through `editor_host::report_custom_leaf`. Check both uses before retiring the patch, even if the writing tool fixes have shipped upstream.

Patch 0011 allows the host to move the reader scrollbar to the page edge and keeps fold chevrons visible in editors with folding enabled.

Patch 0012 keeps styles on the right words below a fold. Fold a heading in Source and look at the lines under it when updating GPUI Kit.

Patch 0005 exposes the reader’s footnote destinations to Inline. Patch 0006 adds the opt-in `preserve_line_breaks` parser setting shared by Inline, Read and the read scroll index. Patch 0007 marks the first blank row after a block as a separator and draws it at the height given to `TextViewStyle::with_separator_line`, so that one blank line is a gap and not an empty line. Patch 0008 gives an image, or a link round one image, that has a line of a paragraph to itself a block of its own, under the same setting as 0006. Patch 0009 adds the opt-in `highlight_marks` setting, which reads `==words==` as highlighted by the rules of `core::marker`, and keeps the colour of the text over a highlight that can be seen through. Patch 0010 places a picture by the `align` of the HTML blocks round it, which `text_align` alone does not do, and gives that `align` to the reader's own picture block through the text style. Check soft breaks, empty rows, footnotes, highlights and pictures in a centred `<div>` in both views when updating GPUI Kit.

Each copy is the crate as published on crates.io, with the patches in `patches/<crate>/` applied in the order of their names. Each file a patch changes has a first line saying so, as the Apache licence asks of a changed file. `gpui-base`'s `tests/` and `benches/` folders and its own `Cargo.lock` are left out: Cargo does not need them to build it as a dependency.

## Rules

- **Never edit anything here by hand.** A change goes in a patch file, and `scripts/vendor.sh` makes the copy again.
- `scripts/vendor.sh <crate> <version>` takes the published crate from Cargo's download cache, or from crates.io, checked against the index's checksum. It applies the patches, and stops with the patch's name if one does not apply. It writes only here, in `vendor/<crate>/`, and leaves the copy as it was when it stops.
- Running it again for the same version changes nothing that `git status` would show. That is how to tell that the copy is still the published crate plus the patches.
- Each patch file starts with a few lines saying what it fixes. Below them is an ordinary unified diff, with paths from the crate's own folder (`a/src/...`). These are the changes that would be offered upstream; opening a pull request to GPUI Kit or AccessKit waits until the user asks.

## Nothing is lost without a failure

Cargo uses a copy under `[patch.crates-io]` only while its version is the one the lock file asks for. After an update that asks for another version, Cargo builds the crate from crates.io instead and only warns ("patch ... was not used in the crate graph"). Two checks turn that into a failure:

- `cargo test` runs `crates/app/tests/vendored_crates.rs`, which fails if `Cargo.lock` takes `gpui-base`, or the `accesskit_macos` that `gpui_platform_macos` uses, from a registry. Its message names the version to vendor.
- `scripts/verify.sh` makes the same check on the lock file, and also checks that each copy still holds its patches, by undoing them on a temporary copy.

The lock file also holds `accesskit_macos` 0.27.3, for `gpui-fast-macos`. Neither of those is in the app's build, so that copy is left alone.

## Moving to a new GPUI Kit

1. Change `gpui-kit` in the workspace's `Cargo.toml` to the new version and run `cargo update -p gpui-kit`.
2. Run `cargo test -p russmd-app --test vendored_crates`. If it passes, the two crates have not changed version, and nothing more is needed here. If it fails, its message names the new version of each crate.
3. Run `scripts/vendor.sh gpui-base <version>` and `scripts/vendor.sh accesskit_macos <version>` with those versions, then `cargo build`, which brings `Cargo.lock` up to date.
4. If a patch does not apply, bring that patch file up to date and change nothing else. In a temporary folder outside the repository, unpack the new crate from `~/.cargo/registry/cache/`, make it a git repository with one commit, and apply the patches before the one that failed. Make that patch's change by hand, write `git diff` below the patch's header, and run the script again.
5. If the new version already has one of the fixes, delete that patch file. Read the release notes of GPUI Kit and AccessKit for it. A patch that is no longer needed may still apply, or may fail to.
6. Run the checks in `AGENTS.md`, build a bundle, run `scripts/verify.sh`, and try LanguageTool in the source editor (the plan, section 5.8).

## When upstream has the fixes

When releases of both crates have the fixes and GPUI Kit uses them:

1. Delete `vendor/`, `patches/` and `scripts/vendor.sh`.
2. Remove the `[patch.crates-io]` section and the `"vendor"` entry in `exclude` from the workspace's `Cargo.toml`, then run `cargo build`, which gives the two crates their crates.io source again in `Cargo.lock`.
3. Remove `crates/app/tests/vendored_crates.rs`, `check_vendored` in `scripts/verify.sh`, and the line for `vendor/` in `source_of` in `scripts/notices.py`.
4. Change the plan (decision 23, sections 5.1 and 5.8), `AGENTS.md` and `docs/development/release.md` to match.

If only one crate's fixes are released, remove that crate alone: its folder here, its patches, its line under `[patch.crates-io]` and its test and check. `forward_window_focus` stays until GPUI's own window answers for the focused element.
