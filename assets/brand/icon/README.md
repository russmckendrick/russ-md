# Pro app icon B

The bound notebook tilts seven degrees to the left on an 824-unit tile centred in a 1024-unit square. A page edge separates the front and back covers. Keep the white .MD lettering, elastic and red ribbon across all seven colours.

| Artwork | Use |
| --- | --- |
| [Default](icon-default.svg) and [dark](icon-dark.svg) | Graphite masters, identical to the corresponding Graphite files in accents |
| [Accent pairs](accents/) | Ink blue, forest, petrol, ochre, red, plum and graphite for the running app |
| [Menu bar](../mark.svg) | Single-colour template at 18 points |

The light tile runs from white to #e0e9f6 and the dark tile from #434e60 to #171d27. Graphite runs from #534d47 to #312d29 in light appearance and #736f6b to #494540 in dark appearance. Each SVG defines its own cover gradient. The ribbon runs from #c12121 to #ff5343.

Run `scripts/make-icon.sh` from the repository root to rebuild `packaging/AppIcon.icns`. Finder uses that Graphite icon. The running app uses Graphite for the theme default and follows an explicit accent selection and the Mac appearance. Check all fourteen files on the [brand sheet](../../../docs/development/mockups/brand.html).

The site build removes the tile, background and edge and crops to the book for standalone illustrations. Keep those SVG identifiers in sync with `scripts/site.sh`. The older mono, preview and Icon Composer layer files document the previous design. The build uses the colour SVGs above.
