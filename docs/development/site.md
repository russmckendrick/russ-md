# The website

russ.md is a home page with a Mac download, a Homebrew command and links to the guide, releases and repository, a short page about the app at `/about` and tools for working with markdown at `/tools`. The download points to the Apple silicon disk image for the release shown on the page.

Astro builds the pages in `site/src/pages/` with the assets in `site/public/`. The page and the notes follow the system appearance by default. The appearance button cycles through System, Light and Dark. The choice follows the reader across pages in the same tab. The home page shows seven views of the Mac app using the guide screenshots, with Writing first. The preview and its full-size link follow the chosen appearance. The Contour drawing extends behind the navigation.

The home page preview opens on the [tour of the app](#the-tour-of-the-app), and the rest of it uses the same captures as the guide. Writing shows the Source gutter with Todo folded. Today shows the same note in Read. Calendar shows the daily notes by month. Todo uses Week and Explore shows the whole map. The appearance switch changes both the preview and the full-size image. The window buttons are drawn in CSS over the preview only.

The [notebook](../../site/src/Notebook.astro) opens from the cover, the Open me button or one of eight [shortcuts](../../site/src/Examples.astro). Markdown comes first. MCP opens the app’s default instructions. Wide screens show two leaves. On small screens the shortcuts sit above the note. During a turn the printed face stops edge-on and a plain lining completes the movement. Reduce Motion opens the page immediately.

The [artwork guide](../../assets/brand/README.md) covers the wordmark, README banners and Graphite notebook. The download section and footer share a second contour drawing that fades into the page.

`site/src/Contours.astro` draws two families of curves. CSS moves each drawing as one layer. `scenes.js` pauses each layer out of view. Reduce Motion leaves both still. Each load randomly chooses Contour, Tide or Prism for the header and footer before the drawing appears. When session storage is available the same design never appears twice running in a tab. Without scripts the page uses Contour. The home page asks for the whole screen (`viewport-fit=cover`), so on a phone held sideways the background goes to the edges, and the safe area keeps the words out of them. The front screen of an iPhone Duo is another matter. Safari has its buttons in a strip at the right, 84 points wide, which the page is not given and which has no safe area. Safari fills it with the colour of the page's body, unless the page is wider than the space it has: then the strip shows what is there. `scenes.js` finds the strip, as the screen being wider than the page on an iPhone, and `home.css` makes the page that much wider with nothing but background in it. Safari 27.1 to 27.3 have no documented way to do this, so look at it again when WebKit has one.

The saved links at `/#saved-links` use four technical excerpts in `site/src/links.js`. The controls in `site/public/links.js` filter the list by collection and show the selected article, code and highlight beside it.

Shortcuts on the home page are written as `<kbd>` keys inside a `press` span. On the large ⌃⌥A tile the keys go down in turn and a task appears.

The app icon is reserved for browser and device metadata. The About page fans out the seven standalone notebook covers. It shows the same note as Markdown and in Read, then answers questions about importing, conflicts, history and access. The home page’s chat at `/#access` simulates requests about an API release and its checklist. `site/public/release-demo.mjs` handles a small set of questions and task changes under the selected access level. The demo keeps its state in memory and never contacts an assistant or changes app settings. About, the guide and the tools tell the header which link to highlight, so the menu looks the same in the development server and the static build. The shared header settles the small notebook into the wordmark once unless Reduce Motion is on.

`site.js` lets the reader change the cover colour, open the notebook, turn pages with the arrows or keyboard and copy the install command. The notebook has a checklist, a small Explore map whose notes can be clicked to look closer at them and their links, three saved pages that open at a highlight, two changes to a note with their lines and words marked, a Mermaid flowchart with its Markdown source, the default Instructions.md text from `crates/core/src/assistant.rs`, a daily note and a page of general Markdown, with a callout, and its source. The flowchart is a fixed illustration of the example. The ground of the map is worked out when the site is built, in `site/src/atlas.mjs`, as the app does it in `core::terrain`, and the stylesheet moves its lines. The places of its notes are there and in `style.css`, and a test compares the two. Nothing is saved. The page respects reduced motion. With scripting off, the download, command and links remain available.

On a visit to the home page, `site/worker.mjs` checks GitHub’s latest release and uses the same version for the label, release notes and both downloads. It checks that the matching Apple silicon disk image has finished uploading. The result is cached for five minutes at each Cloudflare location. If GitHub is unavailable or the release is incomplete, the Worker keeps the previous version while cached, with the version from the site build as a fallback. No browser script or GitHub credentials are needed for this.

## Social artwork

`site/src/Social.astro` gives every page its description and the same 1200 × 630 picture for Open Graph and Twitter cards. The description of a guide page comes from its opening paragraph. The [card](../../assets/brand/website/social-card.html) shows the Search API release note. Keep the image description in `Social.astro` in step with the note.

The light and dark profile banners use the notes, links and contours from `site/src/atlas.mjs`. They are 1500 × 500 PNGs, separate from the README wordmarks.

Run `node scripts/social-artwork.mjs` on a Mac with Chrome. Review the three PNGs in `target/social-artwork/`, then copy the approved pictures and commit them with their sources.

```sh
cp target/social-artwork/social-card.png site/public/
cp target/social-artwork/social-banner-*.png assets/brand/website/
```

## Guide and releases

The guide overview, chapters and release notes use the same template. Search, chapters and releases sit to the left of the article and section links to the right. The overview opens with a link to Getting started and three notebook covers. On narrow screens a Contents button reveals both lists. The header, footer and large headings use the same SVG wordmark.

The [guide](https://russ.md/guide) uses the chapters in the order listed in `docs/guide/README.md`. The Releases link opens the latest published notes in the guide. Earlier versions are listed below the chapters. The build checks the latest 100 GitHub releases for published versions with a complete Apple silicon disk image, takes dates and sizes from GitHub and renders the corresponding files in `docs/releases/`. It skips drafts and prereleases.

`site/export.mjs` prepares links and screenshots and runs the Rust example in `crates/app/examples/guide.rs` to export the notes in Pro Light and Pro Dark. This uses the app’s Markdown, code highlighting, diagram renderer and export style sheet. `site/render.mjs` assembles the shared styles, illustrations and search index. Astro makes one static page per note. Search uses a local index of sections. With scripting off, links, chapters, downloads and full-size illustrations still work.

## Tools

[russ.md/tools](https://russ.md/tools) lists six Markdown tools. Paste on the landing page to open Copy to other apps. Each tool groups its controls above the document. The directory shows one example per tool under the same animated header as the home page. The six editors share the left navigation in `site/src/tools/ToolLayout.astro`. It highlights the current page and stays in view while scrolling. Select the sidebar icon to give the tool the full width. The tab remembers this choice across tools. On narrow screens, Switch tools opens the same links above the document. They run in the browser and nothing is uploaded. What is pasted is kept in the tab's session storage, so that it survives a reload and can go from one tool to the next, and closing the tab forgets it.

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

There are 29 screens in each appearance. Open the [Pro reference](mockups/pro.html) to compare them. The reference and home page add the three window buttons in the space reserved by the app. The PNGs themselves contain only the driver output.

| Files | What to look for |
|---|---|
| `today`, `inline` | Same date, heading, checkboxes and code in Read and Inline |
| `source`, `source-folded` | Gutter arrows visible at rest. The colours below the fold on the right words. Line 2 folds lines 3–5, with the next section still visible. Check the bottom-right cursor position. |
| `sidebar`, `list`, `focus` | Independent column controls, empty space for native traffic lights, no outer paper border |
| `appearance` | Pro Light and Pro Dark selected under Follow the system |
| `week`, `calendar` | Seven daily rows in Week and a grid with the scheduled agenda below it in Month |
| `days`, `days-week` | The daily notes as a month with entries on the days before today, and a week with their times |
| `diagram` | The whole flowchart |
| `editing` | A box selected in a diagram, with the bar above it |
| `explore` | The map, with titles and the folders' colours |
| `links` | Project kickoff chosen, with the map brought to it and the notes it is linked to, and the inspector at the right |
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
| `templates` | The panel of `⌥⌘N`: the user's templates and the ready-made ones as small pages |
| `formatting` | A word selected in Inline, with the bar above it |
| `slash` | The list that a slash brings up, under the line it was typed on |

The daily note, window and diagram examples use `scripts/sample-notes.sh`. The other runs use `scripts/screenshot-notes.mjs`. Up to four isolated driver windows run at once. Use the same daily note at the default width for both gutter captures. The click on the Todo arrow depends on that geometry.

With names, as in `node scripts/screenshots.mjs slash`, it makes only the runs that have those pictures. Check all of them in `target/screenshots/`. After checking, refresh the copies used on GitHub before committing and pushing the change.

```sh
cp target/screenshots/*.png docs/images/
git add docs/images/
```

### The tour of the app

The home page opens on a film of the app: a todo ticked, a sentence highlighted, a table put in, the map, a todo moved to another day of the week and a new note from a template. It needs ffmpeg (`brew install ffmpeg`).

```sh
scripts/app-tour.py --sheet
```

It builds an optimised copy of the app with its test driver in `target/tour-build/`, then does the same things at the same pace in Pro Light and in Pro Dark, on the notes of `writePlans` under `target/`. It takes about a minute after the build. The driver films its own window, so nothing else on the screen is in the film, and the Mac can be used meanwhile. It does not film the pointer, so the script draws one where the driver's was. What is done, and for how long each thing stays, is `tour()` at the top of the script. The places are points of the window, so a change to the layout can move something from under a click: the script looks in the notes at the end, and stops if they do not hold what was done. `--sheet` puts a frame of every second on one picture for each appearance. Look at those and at the films in `target/app-tour/`, then copy them:

```sh
cp target/app-tour/app-tour-*.mp4 target/app-tour/app-tour-light.png target/app-tour/app-tour-dark.png docs/images/
```

| Files | What they are for |
|---|---|
| `app-tour-light.mp4`, `app-tour-dark.mp4` | The film, 40 seconds and about 1.1 MB each. Its last half second fades into its first frame, because it goes round |
| `app-tour-light.png`, `app-tour-dark.png` | Its first frame, which the page shows until the film plays |

Make them again when what they show looks different, and before a release. `site.js` fetches a film when the preview is on screen in a tab that is in front, plays it while it is there and pauses it when it is not. The button under it stops it. With Reduce Motion there is only the still until the button is pressed, and with scripting off there is only the still. Apple asks that a film for an iPhone or an iPad comes from a server that can send it in parts, which Cloudflare's asset store does not do, so `worker.mjs` does it for `/images/app-tour-*`. Safari on macOS 27 plays the film either way. In a local preview through the Worker Safari does not play it, because the site's policy has it ask for https, which the preview does not have.

### The tour of the terminal version

The home page has a recording of the terminal version under **From the terminal**: a todo added from the command line, then `russmd` itself, with the todo ticked, a table put in, the map, the month and a search. It is made with [terminal-svg](https://github.com/russmckendrick/terminal-svg), which has to be installed (`brew install --cask russmckendrick/tap/terminal-svg`).

```sh
scripts/terminal-tour.py
```

It builds `russmd-cli`, types the same keys at the same pace in Pro Light and in Pro Dark, on the notes of `writePlans` under `target/`, and takes about a minute. It stops if today's note does not end up with what was typed. What is pressed, and for how long each screen stays, is the list `TOUR` at the top of the script. Look at what it writes to `target/terminal-tour/`, then copy it:

```sh
cp target/terminal-tour/terminal-*.svg target/terminal-tour/terminal-*.png docs/images/
```

| Files | What they are for |
|---|---|
| `terminal-tour-light.svg`, `terminal-tour-dark.svg` | The recording on the home page. About 2.8 MB each, and 260 KB as russ.md sends them. Most of that is the moving ground of the map, so keep its part short |
| `terminal-light.png`, `terminal-dark.png` | Its last frame, which the guide and the README show, and the home page until the tour plays |

Make them again when the terminal version looks different, and before a release. `site.js` starts the tour when its window is on screen, so that it is seen from the beginning, and the button under it stops it. With Reduce Motion or scripting off there is only the still, and no button. A recording has its style and its letters in the file, which the policy for the rest of the site refuses when one is opened by itself, so `_headers` gives those two files a policy of their own.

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
