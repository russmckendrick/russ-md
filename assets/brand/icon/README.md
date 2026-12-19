# Russ.MD app icon

The design is described in section 14 of [the design document](../../../docs/development/design.md) and shown in [the brand sheet](../../../docs/development/mockups/brand.html). This file says what each SVG here is for and how the icon is put together.

## What is here

| File | What it is |
|------|------------|
| `icon-default.svg`, `icon-dark.svg` | The icon in its default and dark appearances, with the rounded shape cut, for documentation and for looking at. They carry a stand-in for the shadow macOS draws under the sheet. |
| `icon-mono.svg` | The mono values: the sheet white and everything else a tone of grey. macOS makes the clear and tinted appearances from these. |
| `preview-clear-light.svg`, `preview-clear-dark.svg`, `preview-tinted-light.svg`, `preview-tinted-dark.svg` | Hand-drawn approximations of what macOS makes from the mono values, with ink blue as the example tint. They show the intent and are not shipped. |
| `layers/` | The artwork for Icon Composer: nine layers in four groups, each a square 1024 by 1024 SVG with no mask, no background, no shadow and one flat colour. |

## Layers

The folders are the four groups, in stacking order from the back. Opacity is set in Icon Composer, not in the files, so each layer is a single solid colour. The colours in the files are the default appearance.

| Group | Layer | Default | Dark | Mono |
|-------|-------|---------|------|------|
| Background | set in Icon Composer as a gradient, top to bottom | `#486db2` to `#2f5aa8` | `#294882` to `#253e6c` | left to the system |
| `1-sidebar` | `selection` | `#fcfbf8` at 20% | `#ebe5dd` at 20% | white at 20% |
| `1-sidebar` | `rows` | `#fcfbf8` at 34% | `#ebe5dd` at 34% | white at 34% |
| `1-sidebar` | `current` | `#fcfbf8` at 80% | `#ebe5dd` at 80% | white at 80% |
| `2-sheet` | `sheet` | `#fcfbf8` | `#211f1d` | white |
| `3-week` | `rule` | `#26221e` at 10% | `#ebe5dd` at 10% | `#1c1c1e` at 10% |
| `3-week` | `days` | `#a0968a` | `#7a7168` | `#9a9a9a` |
| `3-week` | `today` | `#2f5aa8` | `#8fb0f0` | `#3a3a3c` |
| `4-extension` | `letters` | `#26221e` | `#ebe5dd` | `#1c1c1e` |
| `4-extension` | `stop` | `#2f5aa8` | `#8fb0f0` | `#1c1c1e` |

## What is not done

- The Icon Composer file has not been made. Icon Composer is not installed on the Mac this was drawn on, so the layers have not been imported, the glass has not been tuned and the clear and tinted appearances have not been seen as macOS renders them. That is part of packaging, in milestone 8 of the plan.
- Apple does not publish the corner radius or the margin of the icon shape. The shape cut into the files here was traced from the system icons on macOS 27.3: 824 points square inside the 1024 canvas. The layers do not depend on it, because macOS applies the mask.
- Whether Icon Composer accepts every feature these SVGs use is not stated in Apple's documentation. They use only filled rectangles, circles and paths, with no strokes, transforms, gradients, masks or text, to keep that risk small.

## Licence

The letters `m` and `d` were drawn for this icon as plain shapes. No font was outlined, and nothing here depends on a font or on artwork from elsewhere.
