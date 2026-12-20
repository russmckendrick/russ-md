# The website

russ.md is the app's website. It is one short page: the notebook, the name, one line, the install command, the version of the latest release, and links to the guide, the releases and the repository on GitHub.

The page is `site/static/index.html` with `site/static/style.css`, in the Paper Light and Paper Dark colours, as the system is set. The notebook is the ink blue one, the app's default accent, drawn as an SVG at 200 points tall: `scripts/site.sh` takes it from the icons in `assets/brand/icon/accents/`, leaves out the paper tile and its edge, and crops the drawing to the notebook, its ribbon and its shadow. The dark version is shown in dark mode. The page has no script.

The version is read from GitHub's latest published release each time the site is put together, so the page is right after the next deploy without being edited.

`/guide` and `/releases`, which were pages for a few minutes on 20 December 2026, send the reader to the same things on GitHub (`site/static/_redirects`).

## Publishing

```bash
scripts/site.sh
```

puts the site together in `target/site`.

```bash
scripts/site.sh deploy
```

does the same and publishes it with Wrangler, pinned in `site/package.json` and installed under `target/site-build`, to the Worker `russ-md`, which serves russ.md as a custom domain. It uses the Wrangler login on this Mac. Nothing on GitHub publishes the site.

Publish again after each release, so the page shows the new version.

## History

On 20 December 2026 the user asked for a website for the app, in place of the markdown tools russ.md had served from the same Worker: the app's theme, variations of its icon, no numbered sections, no marketing language, kept simple. The first version made the whole user guide and the release notes into pages, with large screenshots. The user rejected it: "I asked for simple you gave me a wall of text with massive screen shots". It was replaced the same day by a single page, which first showed the seven notebooks as app icons in a row; at the user's asking that became one large notebook without the icon's tile.
