# Spikes

Throwaway code, from milestone 0 except where the table says otherwise. Each crate answers one question from the plan; the answers, with the evidence, are in [`docs/development/spikes.md`](../docs/development/spikes.md). Nothing here is used by the app.

This folder is its own Cargo workspace with its own lock file, so the spikes' extra dependencies stay out of the app's. It builds into the main `target/` directory so that GPUI is compiled once.

| Crate | Question |
|-------|----------|
| `editor` | Is GPUI Kit's `Editor` good enough for prose, and how does `Textarea` compare? |
| `hotkey` | Does `global-hotkey` work beside GPUI's event loop, and does a floating panel behave? |
| `textview` | What does `TextView` render, and can a plugin replace a code block? |
| `diagrams` | Can `merman` draw themed diagrams, and how are they painted in GPUI? |
| `ios` | Can a GPUI Kit app on iOS open, edit and save a note, and keep hold of a chosen folder? Added on 26 December 2026. It needs Xcode: build it with `ios/build.sh`, or open it for an iPhone with `ios/device.sh`. |
| `shortcuts` | Can actions for Shortcuts and a Share extension be built by a script and signed inside the app? Added on 31 December 2026, for milestone 33b. Build it with `shortcuts/build.sh`, which needs one tool of Xcode's. |

Run one from this folder, for example:

```bash
cargo run -p spike-editor -- editor --lines 10000
```

The spikes enable GPUI Kit's `driver` feature, so a debug build can be driven and screenshotted without taking over the screen:

```bash
printf 'wait 1500\nscreenshot /tmp/editor.png\nquit\n' | GPUI_KIT_DRIVER=stdin cargo run -p spike-editor
```
