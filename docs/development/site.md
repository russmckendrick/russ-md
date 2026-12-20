# The website

russ.md is a home page with a Mac download, a Homebrew command and links to the guide, releases and repository, and a short page about the app at `/about`. The download points to the Apple silicon disk image for the release shown on the page.

The page lives in `site/static/`. The page and the notes follow the system appearance by default. The appearance menu offers System, Light and Dark. Reloading restores System. The notebook starts in Graphite. The animated flowchart and waving robot beside the cover open the Mermaid example and AI instructions directly. The notebook is drawn in CSS with a grain texture and SVG details. Each sheet has a note and navigation on its front and ruled paper on the back. The whole sheet turns at the spine.

[The website artwork](../../assets/brand/website/) is also available as standalone SVGs. The two Graphite notebooks are static drawings of the closed cover. The wordmarks and the handwritten “Open me” are outlines, so they need no installed fonts. The illustrations use ink blue. Four of them, the flowchart, the paper plane with its trail, the sparkles and the robot, also have a `-dark` version in the lighter blue the site uses in dark mode, for the README in GitHub's dark appearance. `banner.svg` and `banner-dark.svg`, the README's title, are the tilted notebook and the wordmark side by side, copied from those two files into one drawing; if either changes, the banner is made again from them. The home page keeps its interactive drawings inline so that the parts can move independently.

The about page, `site/static/about.html`, is drawn with these files as they are: `scripts/site.sh` copies them to `/images`. The notebook is an image. The rest are CSS masks filled with the theme's blue, or its ink for the wordmark, so they follow the appearance without a dark copy. The page has no script; the appearance menu works in CSS alone.

`site.js` lets the reader change the cover colour, open the notebook, turn pages with the arrows or keyboard and copy the install command. The notebook has a checklist, a Mermaid flowchart with its Markdown source, the starter text from `crates/core/src/assistant.rs` and a daily note. The flowchart is a fixed illustration of the example. Nothing is saved. The page respects reduced motion. With scripting off, the download, command and links remain available.

On a visit to the home page, `site/worker.mjs` checks GitHub’s latest release and uses the same version for the label, release notes and download. It checks that the matching Apple silicon disk image has finished uploading. The result is cached for five minutes at each Cloudflare location. If GitHub is unavailable or the release is incomplete, the Worker keeps the previous version while cached, with the version from the site build as a fallback. No browser script or GitHub credentials are needed for this.

Run `node --test site/worker.test.mjs` to check the release lookup locally.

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

Deploy when the site changes. App releases need no site deployment.

## History

On 20 December 2026 the user asked for a website for the app, in place of the markdown tools russ.md had served from the same Worker: the app's theme, variations of its icon, no numbered sections, no marketing language, kept simple. The first version made the whole user guide and the release notes into pages, with large screenshots. The user rejected it: "I asked for simple you gave me a wall of text with massive screen shots". It was replaced the same day by a single page, which first showed the seven notebooks as app icons in a row; at the user's asking that became one large notebook without the icon's tile.
