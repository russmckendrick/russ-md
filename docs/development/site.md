# The website

russ.md is the app's website. It is made from what is already in this repository, so it says what the guide and the release notes say and does not need keeping up by hand.

| Page | Made from |
|------|-----------|
| `/` | `site/pages/index.md` |
| `/guide/` and a page for each part of the guide | `docs/guide/`, in the order of the table in its README |
| `/releases/` | `docs/releases/<version>.md`, for each version that has a tag, newest first |

## How it looks

The pages use the Paper themes of the [design](design.md): Paper Light or Paper Dark as the system is set, the type of the read view, and the accent only on links and ticked task boxes. The page is the glass and the content sits on one sheet, as a note does in the window.

The home page shows the seven notebooks from `assets/brand/icon/accents/`. Choosing one sets the page's accent, and the choice is kept in the browser. The header has the mark from `assets/brand/mark.svg` in the text colour, beside the name set in the title serif, as section 14.2 of the design has it.

Mermaid diagrams in the guide are drawn when the site is built, with Mermaid 13 in Node, and take their colours from the page, so they follow the light or dark theme with no script. The only script on the site sets the accent and adds Copy to code blocks; the pages read the same without it.

## Building and publishing

```bash
scripts/site.sh
```

builds the site into `target/site`. The tools are pinned in `site/package.json` and installed with pnpm under `target/site-build`, so the script writes nothing outside `target/`. To look at the result:

```bash
python3 -m http.server 4175 --directory target/site
```

```bash
scripts/site.sh deploy
```

builds the site and publishes it with Wrangler to the Worker `russ-md`, which serves russ.md as a custom domain. It is static files only, with the headers in `site/static/_headers`. It uses the Wrangler login on this Mac. Nothing on GitHub builds or publishes the site.

Publish again after a release, so the new version and its notes appear, and after a change to the guide.

## History

On 20 December 2026 the user asked for a website for the app, to replace the one at russ.md, using the app's theme and its icons, with no numbered sections, no marketing language, and kept simple. Until then russ.md served a set of markdown tools from another project, from the same Worker.
