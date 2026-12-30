# Russ.MD Pro artwork

[Open the brand sheet](../../docs/development/mockups/brand.html) to compare the light and dark artwork at several sizes.

## Wordmark 03A

Use [wordmark.svg](website/wordmark.svg) on light surfaces and [wordmark-dark.svg](website/wordmark-dark.svg) on dark ones. The outlined slab serif and the seven-degree tilt are part of the drawing. Keep the 396 × 154 proportions and leave at least the width of the ribbon clear on each side. The blue notebook completes the name. Give the whole image the accessible name “Russ.MD”.

The README uses [banner.svg](website/banner.svg) and [banner-dark.svg](website/banner-dark.svg). Keep them identical to the matching wordmarks. The header uses the light SVG inline, replaces the ink with the text colour and animates the book and ribbon once. Keep the two class names when editing the paths. In the Mac About window the small cover takes the selected accent.

## Notebook and icon B

Use [the Graphite notebook](website/notebook-tilted.svg) above the download and in About. [The upright version](website/notebook.svg) is available for layouts that supply their own tilt. The [app icon](icon/README.md) includes the system tile. Graphite is the default. The menu bar uses the separate 18-point [template](mark.svg).

The interactive examples use the drawings in [Examples.astro](../../site/src/Examples.astro). The earlier loose illustrations and underline in the website folder are retained for older material.

## Link previews and social profiles

The [link preview](../../site/public/social-card.png) pairs the wordmark with a sample note, `Release.md`. The 1500 × 500 profile banners show how the Search API notes connect in Explore. Use the [light banner](website/social-banner-light.png) or the [dark banner](website/social-banner-dark.png). Keep the app icon off all three.

The [site build notes](../../docs/development/site.md#social-artwork) explain how to refresh the images.
