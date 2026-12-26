# The website

russ.md is a home page with a Mac download, a Homebrew command and links to the guide, releases and repository, a short page about the app at `/about` and tools for working with markdown at `/tools`. The download points to the Apple silicon disk image for the release shown on the page.

Astro builds the pages in `site/src/pages/` with the assets in `site/public/`. The page and the notes follow the system appearance by default. The appearance button cycles through System, Light and Dark. The choice follows the reader across pages in the same tab. The home page shows seven views of the Mac app using the guide screenshots, with Writing first. The preview and its full-size link follow the chosen appearance. The coastal drawing in `site/public/coast.svg` sits over a sky drawn in `home.css`, so the sun and moon stay round at any width.

The home page preview uses the same captures as the guide. Writing shows the Source gutter with Todo folded. Today shows the same note in Read. Todo uses Week and Explore shows the link inspector. The appearance switch changes both the preview and the full-size image. The window buttons are drawn in CSS over the preview only.

The sample notebook at `/#notebook` lives in `site/src/Notebook.astro`. The notebook starts in Graphite. The animated flowchart, waving robot, note map and two links of a chain beside the cover open the Mermaid example, AI instructions, Explore and Links directly. The notebook is drawn in CSS with a grain texture and SVG details. Each sheet has a note and navigation on its front and ruled paper on the back. The whole sheet turns at the spine.

[The website artwork](../../assets/brand/website/) is also available as standalone SVGs. The two Graphite notebooks are static drawings of the closed cover. The wordmarks and the handwritten “Open me” are outlines, so they need no installed fonts. The illustrations use ink blue. `banner.svg` and `banner-dark.svg`, the README's title, are the tilted notebook and the wordmark side by side, copied from those two files into one drawing; if either changes, the banner is made again from them. The home page keeps its interactive drawings inline so that the parts can move independently.

`site/src/Social.astro` writes the description and the Open Graph tags of every page, which a search engine, a chat or a card in Russ.MD shows a link with. A guide page is described by its opening paragraph. The picture is the same for all of them: `site/public/social-card.png`, 1200 by 630, made from `social-card.html` beside the artwork. After changing that file or the drawings in it, make the picture again with Chrome, look at it, and commit both:

```sh
"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --headless=new --user-data-dir="$PWD/target/chrome" --hide-scrollbars --force-device-scale-factor=1 --window-size=1200,630 --screenshot="$PWD/site/public/social-card.png" "file://$PWD/assets/brand/website/social-card.html"
```

The top of the home page has seven backgrounds, drawn in `site/src/Scenes.astro` and moved in `home.css`: the coast, drifting pages, northern lights, Markdown marks, ink, linked notes and ruled paper. `site/public/scenes.js` chooses one at random each time the page loads, not the same one twice running in a tab, before the page is first drawn. Without JavaScript it is the coast. The background starts at the very top of the page, behind the menu, and `--ground` in `home.css` says where the picture of the app begins, which the horizon follows. The home page asks for the whole screen (`viewport-fit=cover`), so on a phone held sideways the background goes to the edges, and the safe area keeps the words out of them. The front screen of an iPhone Duo is another matter. Safari has its buttons in a strip at the right, 84 points wide, which the page is not given and which has no safe area. Safari fills it with the colour of the page's body, unless the page is wider than the space it has: then the strip shows what is there. `scenes.js` finds the strip, as the screen being wider than the page on an iPhone, and `home.css` makes the page that much wider with nothing but background in it. Safari 27.1 to 27.3 have no documented way to do this, so look at it again when WebKit has one. The words have to stay readable on each, in light and dark. They stop moving out of sight, and with Reduce Motion on.

Saved links have a section of their own at `/#saved-links`, a band of evening sky with four made-up pages dealt out over its edge. The pages are in `site/src/LinksDemo.astro` and `site/public/links.js` runs them: a collection comes to the front, a card opens as a page with a highlight, and the cards tilt with the pointer. They are dealt as the section scrolls into view, where the browser has scroll-driven animations. `site/src/Sky.astro` is the sky behind them, with clouds, stars, a glow and two waves that move while the section is in sight. It has four versions: evening, ember, night and morning. Each collection has its own, and All goes round them every nine seconds. White text has to stay readable on each. With Reduce Motion on everything stays still and the sky changes only when a collection is chosen.

Shortcuts on the home page are written as `<kbd>` keys inside a `press` span. On the large ⌃⌥A tile the keys go down in turn and a task appears.

The app icon is reserved for browser and device metadata. The About page fans out the seven standalone notebook covers. It shows the same note as Markdown and in Read, then answers questions about importing, conflicts, history and access. The home page’s chat at `/#access` simulates requests about a walk and a packing list. `site/public/walk.mjs` handles a small set of questions and task changes under the selected access level. The demo keeps its state in memory and never contacts an assistant or changes app settings. About, the guide and the tools tell the header which link to highlight, so the menu looks the same in the development server and the static build. The shared header uses the original two-colour wordmark and draws its underline unless Reduce Motion is on.

`site.js` lets the reader change the cover colour, open the notebook, turn pages with the arrows or keyboard and copy the install command. The notebook has a checklist, a small Explore map whose notes can be clicked to see their links, three saved pages that open at a highlight, two changes to a note with their lines and words marked, a Mermaid flowchart with its Markdown source, the starter text from `crates/core/src/assistant.rs`, a daily note and a page of general Markdown, with a callout, and its source. The flowchart is a fixed illustration of the example. Nothing is saved. The page respects reduced motion. With scripting off, the download, command and links remain available.

On a visit to the home page, `site/worker.mjs` checks GitHub’s latest release and uses the same version for the label, release notes and both downloads. It checks that the matching Apple silicon disk image has finished uploading. The result is cached for five minutes at each Cloudflare location. If GitHub is unavailable or the release is incomplete, the Worker keeps the previous version while cached, with the version from the site build as a fallback. No browser script or GitHub credentials are needed for this.

## Guide and releases

The guide overview, chapters and release notes use the same template. Search, chapters and releases sit to the left of the article and section links to the right. The overview opens with a link to Getting started and three notebook covers. On narrow screens a Contents button reveals both lists. The header, footer and large headings use the same SVG wordmark.

The [guide](https://russ.md/guide) uses the chapters in the order listed in `docs/guide/README.md`. The Releases link opens the latest published notes in the guide. Earlier versions are listed below the chapters. The build checks the latest 100 GitHub releases for published versions with a complete Apple silicon disk image, takes dates and sizes from GitHub and renders the corresponding files in `docs/releases/`. It skips drafts and prereleases.

`site/export.mjs` prepares links and screenshots and runs the Rust example in `crates/app/examples/guide.rs` to export the notes in Pro Light and Pro Dark. This uses the app’s Markdown, code highlighting, diagram renderer and export style sheet. `site/render.mjs` assembles the shared styles, illustrations and search index. Astro makes one static page per note. Search uses a local index of sections. With scripting off, links, chapters, downloads and full-size illustrations still work.

## Tools

[russ.md/tools](https://russ.md/tools) lists six Markdown tools. Paste on the landing page to open Copy to other apps. Each tool groups its controls above the document. The directory and all six tools share the left navigation in `site/src/tools/ToolLayout.astro`. It highlights the current page and stays in view while scrolling. Select the sidebar icon to give the tool the full width. The tab remembers this choice across tools. On narrow screens, Switch tools opens the same links above the document. They run in the browser and nothing is uploaded. What is pasted is kept in the tab's session storage, so that it survives a reload and can go from one tool to the next, and closing the tab forgets it.

| Tool | Address | What it does |
|---|---|---|
| Copy to other apps | `/tools/copy-markdown` | Copies markdown ready for Word, Google Docs, email, Slack or plain text |
| Read and export | `/tools/preview` | Shows a file as it reads, with its contents, and saves it as a web page |
| Tables | `/tools/tables` | Edits a table as a grid. Reads markdown, CSV, tabs, JSON and `.xlsx`, and writes markdown, CSV, tabs, JSON, HTML and LaTeX |
| Check links | `/tools/links` | Finds links to headings that are not there, repeated headings, images without a description and empty links. It does not visit addresses on the web |
| Diagrams | `/tools/diagrams` | Draws Mermaid and saves it as PNG or SVG. Flowcharts, sequence, state, class and entity diagrams and mind maps can be edited in the drawing, as in the app. Offers to quote flowchart labels that stop it drawing |
| Front matter | `/tools/front-matter` | Writes, checks and converts YAML, TOML and JSON |

The last five were first made for [russ.tools](https://russ.tools/), which still has its own versions. These were written again here to share one look and one set of rules.

### How they are put together

`site/src/tools/Tool.astro` is the shared page and `site/public/tools.css` its style. `window.js` has what the tools share: pasting, opening and dropping files, the Source and Read switch, copying, saving and the coloured source. Each tool has a page script beside it, `page-*.js`. The rest has no page in it and is tested by `site/tools.test.mjs`:

| File | What it does |
|---|---|
| `convert.js` | Markdown to HTML, Slack and plain text |
| `inspect.js` | Links, headings and their lines |
| `table.js` | Reads and writes tables |
| `matter.js` | Reads and writes front matter |
| `mend.js` | Quotes flowchart labels, and takes the fence off a diagram |
| `engine.js` | Asks the diagram editor's module and reads its answers |

To add a tool, add it to `tools.js`, which the directory, tool links and the build test read, then add its page.

[marked](https://github.com/markedjs/marked), [pele](https://www.npmjs.com/package/pele), [js-yaml](https://github.com/nodeca/js-yaml) and [read-excel-file](https://www.npmjs.com/package/read-excel-file) are MIT, and [smol-toml](https://www.npmjs.com/package/smol-toml) is BSD-3-Clause. `scripts/site.sh` puts their licences and those of what they bring in `/tools-licences.txt`. A new package has to be added to its list. `scripts/notices.py --website` adds the notices of the Rust crates in the diagram editor.

### The diagram editor

The Diagrams tool edits with the app's own code. `crates/web` builds `core`'s reading, drawing and editing of Mermaid as a WebAssembly module, `editor.wasm`, and `board.js` puts the selection, the bar, the field and the keys over the drawing.

- `scripts/site-inputs.sh` builds the module with the `web` profile and `scripts/site.sh` stages it beside the scripts. It needs the `wasm32-unknown-unknown` target, which the script adds with `rustup` if it is missing.
- The module is about 12 MB, and 4 MB as russ.md sends it, compressed. Only this page asks for it, after the first drawing. Most of it is `merman`. It has the six kinds that can be edited and no others, which halves it.
- `pele` draws until the module has loaded, and draws every other kind. If the module does not load, the page draws and edits source as it did before.
- The page and the module exchange JSON through the module's memory. The questions are listed at the top of `crates/web/src/lib.rs`. A fault stops the module, and `engine.js` starts another.
- The security policy lets WebAssembly run on `/tools/diagrams` and on no other page. A test holds the two policies in `_headers` to that one difference. `astro dev` sends neither, so check changes with `wrangler dev`.
- The module's drawing is shown as an image, which the policy on styles does not reach. What is selected is drawn over it.

### What to know before changing them

- `convert.js` writes every tag itself. HTML in the source is never passed through, and the tests hold it to a list of allowed tags and addresses.
- The security policy refuses styles in markup. A drawing's styles are set one by one after it is parsed, and a saved PNG is drawn from a `data:` address.
- The source is a clear text field over a coloured copy. The two must wrap alike, so the copy changes colour only: bold is drawn with a stroke, as bold letters are wider.
- For Slack and plain text, a table wider than 72 characters becomes a short list for each row. An answer wrapped whole in a `markdown` code block is unwrapped, and front matter is left out. A link that only works beside the original, such as `/page` or `#section`, keeps its words and loses its address.
- Copying uses the browser's copy command, and the newer clipboard only if that is refused. Chrome checks HTML given to the newer clipboard against the security policy, which objects to the table borders. Safari runs the command only while something is selected, so the title is selected for a moment.

## Refreshing the screenshots before pushing

Run `node scripts/screenshots.mjs` on this Mac after visible app changes and before preparing a release. The local site build runs the same command. The tag workflow uses the reviewed images committed to `docs/images/`. It needs a logged-in Mac with Metal. A capture failure stops the build.

The debug driver opens the current app in Pro Light and Pro Dark against a fresh sample folder under `target/`. It uses isolated settings and client configuration, disables global hotkeys and captures only the app window. The glass is opaque because the driver cannot capture the desktop blur.

There are 27 screens in each appearance. Open the [Pro reference](mockups/pro.html) to compare them. The reference and home page add the three window buttons in the space reserved by the app. The PNGs themselves contain only the driver output.

| Files | What to look for |
|---|---|
| `today`, `inline` | Same date, heading, checkboxes and code in Read and Inline |
| `source`, `source-folded` | Gutter arrows visible at rest. Line 2 folds lines 3–5, with the next section still visible. Check the bottom-right cursor position. |
| `sidebar`, `list`, `focus` | Independent column controls, empty space for native traffic lights, no outer paper border |
| `appearance` | Pro Light and Pro Dark selected under Follow the system |
| `week`, `calendar` | Seven daily rows in Week and a grid with the scheduled agenda below it in Month |
| `diagram` | The whole flowchart |
| `editing` | A box selected in a diagram, with the bar above it |
| `explore` | The map, with titles and the folders' colours |
| `links` | Project kickoff selected in place with direct paths and the inspector at the right |
| `info` | The note info panel on Contents, with its map |
| `history` | A change made by Claude opened as a comparison, with red and green lines and the changed words darker |
| `folder` | The icons, colours and description of Projects |
| `callouts` | A tip, a warning and the first page of a PDF |
| `saved` | The Links page, with its collections along the top and pictures on the cards |
| `reading` | A saved page in the reader, with a highlight and the details beside it |
| `todo` | Overdue, Due today and Upcoming above the rest, with a date in the warning colour only when it has passed, a time on one and the repeat icon on another |
| `maths` | Formulas in the text and by themselves, drawn on the line, and the two prices as text |
| `embed` | A note that shows another and one section of a third, each in a card, one with a list and one with a table |
| `folding` | Spring, Autumn and Winter folded with an arrow, and Summer open |
| `search` | Three kept searches in the sidebar, the second open, with its notes in the list |
| `todos` | Settings → Todos: the reminders and what can be written |
| `templates` | Settings → Templates: three templates drawn as small pages, the first marked For daily notes |

The daily note, window and diagram examples use `scripts/sample-notes.sh`. The other runs use `scripts/screenshot-notes.mjs`. Up to four isolated driver windows run at once. Use the same daily note at the default width for both gutter captures. The click on the Todo arrow depends on that geometry.

Check all of them in `target/screenshots/`. After checking, refresh the copies used on GitHub before committing and pushing the change.

```sh
cp target/screenshots/*.png docs/images/
git add docs/images/
```

`terminal-light.png` and `terminal-dark.png`, the terminal version, are not made by the script. They were made on 25 December 2026 with [terminal-svg](https://github.com/russmckendrick/terminal-svg): `russmd` recorded at 130 by 36 on the notes of `writePlans`, with `terminal_theme` set to each paper theme, and a still of the first screen written with a theme file of the same paper and ink, `--margin 0 --no-shadow --scale 1.4`. Make them again when that version looks different.

## Publishing

```bash
scripts/site.sh
```

builds the site in `target/site` and runs the link, rendering, Worker and tool tests. It needs the app’s Rust toolchain, Node and pnpm. For a local preview after building, run `cd target/site-build && ./node_modules/.bin/astro dev --host 127.0.0.1`. The preview reads the staged files. Rebuild after editing the originals. The preview does not send the security policy in `site/public/_headers`, which blocks inline scripts and styles on russ.md. Keep styles in the stylesheets; a test fails on a `style` attribute.

```bash
scripts/site.sh deploy
```

does the same and publishes it with Wrangler, pinned in `site/package.json` and installed under `target/site-build`, to the Worker `russ-md`, which serves russ.md as a custom domain. It uses the Wrangler login on this Mac.

### Deploying the website on its own

Open [Actions → Deploy website](https://github.com/russmckendrick/russ-md/actions/workflows/website.yml), choose **Run workflow**, select `main` and choose **Run workflow** again. This publishes to **russ.md**. It creates no tag or GitHub Release and leaves the app and Homebrew tap alone.

The run checks the deployment settings first. A macOS runner renders the selected commit’s documents and prepares the touch icon. The Linux job uses the committed screenshots, looks up the latest published release and runs the same Astro build and Cloudflare deployment as a tagged release. Both use the same production concurrency group. Only published versions appear in the guide.

### Rust caches for manual deployments

The first deployment from `main` builds the guide renderer and saves the executable and Cargo dependencies separately. When the runner platform, Rust version and renderer inputs match, the workflow restores just the executable and skips Cargo. The guide, release notes, illustrations and Astro pages are generated afresh on every run.

If the renderer changes, Cargo rebuilds it using the website dependency cache, falling back to the signed build’s cache for the same platform and compiler. Only runs on `main` save caches. If both caches are missing, the build can take about twelve minutes. If the renderer starts using files outside the paths in `website.yml`, add them to its cache key.

### Publishing with an app release

A version tag runs [the release workflow](release.md#8-releasing). Before signing, the existing macOS job runs `scripts/site-inputs.sh release`. It reuses the compiled Rust dependencies and uploads the rendered guide, numbered release notes, touch icon and diagram editor as a separate artefact. No window opens on the runner.

After GitHub publishes the Release, it calls `website.yml` with that version. The workflow skips its own Mac job. A Linux job downloads that artefact and waits for the disk image and checksum to appear in the release list. It runs `scripts/site.sh release "$VERSION"` with the tagged source and screenshots. This mode only builds the site. It refuses an older tag if a newer release is already available. The final step deploys the Worker and assets with Wrangler.

The repository owner sets `CLOUDFLARE_API_TOKEN` in GitHub Actions secrets. Use [Cloudflare’s Workers deployment instructions](https://developers.cloudflare.com/workers/ci-cd/external-cicd/github-actions/) and restrict the token to the account and zone for russ.md. The account ID is already in `site/wrangler.jsonc`. Only the Wrangler step receives the token in its environment.

If the website job fails, the app release stands. Correct the problem and rerun just the website job while its artefact is available (14 days). After that, run Deploy website from the current main branch to render fresh inputs. The home page download continues to follow GitHub independently.

## History

On 20 December 2026 the user asked for a website for the app, in place of the markdown tools russ.md had served from the same Worker: the app's theme, variations of its icon, no numbered sections, no marketing language, kept simple. The first version made the whole user guide and the release notes into pages, with large screenshots. The user rejected it: "I asked for simple you gave me a wall of text with massive screen shots". It was replaced the same day by a single page, which first showed the seven notebooks as app icons in a row; at the user's asking that became one large notebook without the icon's tile.
