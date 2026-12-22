# Russ.MD app icon

The design is described in section 14 of [the design document](../../../docs/development/design.md) and shown in [the brand sheet](../../../docs/development/mockups/brand.html). This file says what each SVG here is for and how the icon is put together.

The icon is a cloth notebook with an elastic band and a ribbon, on a paper tile. It was chosen on 20 December 2026 and replaced the first icon, the window and its sheet on an ink blue tile.

The mark, `../mark.svg` and `../mark-reversed.svg`, is the same notebook as an outline, drawn for the menu bar at 18 points. It is not made from these files.

## What is here

| File | What it is |
|------|------------|
| `icon-default.svg`, `icon-dark.svg` | The icon in its default and dark appearances, in graphite, with the rounded shape cut. This is the bundle's icon: `scripts/make-icon.sh` makes `packaging/AppIcon.icns` from `icon-default.svg`. They carry a stand-in for the shadow macOS draws under the notebook. |
| `accents/` | The same icon in each of the seven accents, default and dark: fourteen files, named for the accent as the setting writes it (`ink-blue-default.svg`, `ink-blue-dark.svg` and so on). The app shows one of them in the Dock while it runs (below). The forest pair is the same as `icon-default.svg` and `icon-dark.svg`. |
| `icon-mono.svg` | The mono values: the cover white and everything else a tone of grey. macOS makes the clear and tinted appearances from these. |
| `preview-clear-light.svg`, `preview-clear-dark.svg`, `preview-tinted-light.svg`, `preview-tinted-dark.svg` | Hand-drawn approximations of what macOS makes from the mono values, with ink blue as the example tint. They show the intent and are not shipped. |
| `layers/` | The artwork for Icon Composer: four layers in three groups, each a square 1024 by 1024 SVG with no mask, no background, no shadow and one flat colour. |

## The icon in the Dock

The bundle's icon is the graphite notebook, and it is what Finder, Launchpad and the Dock show while the app is not running. While it runs, the app puts the notebook in the accent chosen in Settings in the Dock, in the light or the dark appearance as macOS is set, and changes it when either changes (`crates/app/src/dock_icon.rs`). It reads the files in `accents/` as they are: AppKit draws SVG itself. When the app quits, the Dock shows the bundle's icon again.

## Colours

The cover is the accent's light value (design.md, section 5.4), made into cloth: a gradient a little lighter at the top and a little darker at the bottom, a groove by the spine and the band, each a shade darker. The shades are the accent's own hue and saturation with the lightness moved, by these amounts:

| Part | Default | Dark |
|------|---------|------|
| Tile | `#fdfbf6` at the top to `#ece3d3` | `#262320` at the top to `#141210` |
| Cover, top | accent, lightness +7% | accent, lightness +5% |
| Cover, bottom | accent, lightness −4% | accent, lightness −6% |
| Groove | accent, lightness −7% | accent, lightness −9% |
| Band | accent, lightness −15% | accent, lightness −18% |
| Ribbon | red, `#c4432e` | red, `#f0705a` |

- The ribbon is ochre (`#a8690f`, dark `#e3b262`) on the red cover, where red would be lost.
- Graphite is nearly the colour of the dark tile, so in the dark appearance its cover is lifted: lightness +13% at the top and +5% at the bottom, the groove +2% and the band −10%.
- The stand-in shadow is three rounded rectangles of black under the cover, at 7%, 5% and 3% in the default appearance and 24%, 14% and 8% in dark.

In graphite, the bundle's accent, that gives:

| Part | Default | Dark |
|------|---------|------|
| Cover | `#504a43` to `#322e2a` | `#615951` to `#4b453f` |
| Groove | `#2a2623` | `#433d38` |
| Band | `#131210` | `#211e1c` |

## Layers

The folders are the three groups, in stacking order from the back. Each layer is one solid colour, the default appearance's; opacity and the cover's gradient are set in Icon Composer, not in the files.

| Group | Layer | Default | Dark | Mono |
|-------|-------|---------|------|------|
| Background | set in Icon Composer as a gradient, top to bottom | `#fdfbf6` to `#ece3d3` | `#262320` to `#141210` | left to the system |
| `1-ribbon` | `ribbon` | `#c4432e` | `#f0705a` | `#8e8e93` |
| `2-cover` | `cover` | `#3a8861` to `#296145` | `#37815c` to `#265a40` | white |
| `3-binding` | `groove` | `#24563d` | `#214f38` | `#d1d1d6` |
| `3-binding` | `band` | `#183929` | `#142f21` | `#48484a` |

## What is not done

- The Icon Composer file has not been made, and was dropped on 22 December 2026 (decision 44 in the plan). Icon Composer is not installed on the Mac this was drawn on, so the layers have not been imported, the glass has not been tuned and the clear and tinted appearances have not been seen as macOS renders them.
- An Icon Composer icon has one set of colours, so it would be the graphite notebook, as the `.icns` is. The accent reaches only the Dock icon of the running app.
- Apple does not publish the corner radius or the margin of the icon shape. The shape cut into the files here was traced from the system icons on macOS 27.3: 824 points square inside the 1024 canvas. The layers do not depend on it, because macOS applies the mask.
- The SVGs use only filled paths, two linear gradients and a clip, with no strokes inside the tile, transforms, masks or text, to keep the risk small that Icon Composer or AppKit draws them differently.

## Licence

Every shape was drawn for this icon as plain paths. Nothing here depends on a font or on artwork from elsewhere.
