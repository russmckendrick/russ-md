# The website

russ.md is a single page with a Mac download, a Homebrew command and links to the guide, releases and repository. The download points to the Apple silicon disk image for the release shown on the page.

The page lives in `site/static/`. It follows the system appearance until the reader switches between Paper Light and Paper Dark. The notebook is drawn in CSS with a grain texture and SVG details.

`site.js` lets the reader change the cover colour, open the notebook, tick tasks in a sample note and copy the install command. Nothing is saved. The page respects reduced motion. With scripting off, the download, command and links remain available.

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
