// Builds the website at russ.md into target/site.
//
// The pages come from the repository: the user guide in docs/guide, the release notes in
// docs/releases (each version that has a tag), and the home page in site/pages. Mermaid
// diagrams are drawn here, at build time, so the pages need no script to show them.
//
// Run it with scripts/site.sh, which installs the tools under target/site-build first.
// It writes nothing outside target/site.

import { execFileSync } from "node:child_process";
import { cp, mkdir, readFile, readdir, rm, writeFile } from "node:fs/promises";
import path from "node:path";
import { Marked } from "marked";
import mermaid from "mermaid";

const root = path.resolve(process.argv[2] ?? "");
if (!process.argv[2]) {
  console.error("usage: node build.mjs <repository root>");
  process.exit(1);
}
const out = path.join(root, "target", "site");
const site = "https://russ.md";
const repo = "https://github.com/russmckendrick/russ-md";

// The seven accents of the Paper themes, in the order Settings shows them
// (design.md, section 5.4), with the file names of their notebooks.
const accents = [
  { id: "ink-blue", name: "Ink blue", light: "#2f5aa8", dark: "#8fb0f0" },
  { id: "petrol", name: "Petrol", light: "#1c6e78", dark: "#6fc7cf" },
  { id: "forest", name: "Forest", light: "#2f6f4f", dark: "#86c9a3" },
  { id: "ochre", name: "Ochre", light: "#a8690f", dark: "#e3b262" },
  { id: "plum", name: "Plum", light: "#7b4a94", dark: "#c9a2e0" },
  { id: "graphite", name: "Graphite", light: "#3d3833", dark: "#d9d2c8" },
  { id: "red", name: "Red", light: "#c4432e", dark: "#f0705a" },
];

// ---------------------------------------------------------------------------
// Reading the repository

const read = (p) => readFile(path.join(root, p), "utf8");

function git(...args) {
  return execFileSync("git", ["-C", root, ...args], { encoding: "utf8" }).trim();
}

/** Versions that have both release notes and a tag, newest first. */
async function releases() {
  const tags = new Set(git("tag", "--list", "v*").split("\n").filter(Boolean));
  const files = await readdir(path.join(root, "docs", "releases"));
  const versions = files
    .map((f) => f.match(/^(\d+\.\d+\.\d+)\.md$/)?.[1])
    .filter((v) => v && tags.has(`v${v}`));
  const key = (v) => v.split(".").map(Number);
  versions.sort((a, b) => {
    const [x, y] = [key(a), key(b)];
    return y[0] - x[0] || y[1] - x[1] || y[2] - x[2];
  });
  return Promise.all(
    versions.map(async (version) => ({
      version,
      date: git("log", "-1", "--format=%cs", `v${version}`),
      text: await read(`docs/releases/${version}.md`),
    })),
  );
}

/** The guide's pages, in the order of the table in its README. */
async function guidePages() {
  const index = await read("docs/guide/README.md");
  const order = [...index.matchAll(/^\| \[[^\]]+\]\(([a-z-]+)\.md\) \|/gm)].map((m) => m[1]);
  const pages = [{ slug: "", file: "README.md" }, ...order.map((slug) => ({ slug, file: `${slug}.md` }))];
  for (const page of pages) {
    page.text = await read(`docs/guide/${page.file}`);
    page.title = page.text.match(/^# (.+)$/m)[1];
    page.url = page.slug ? `/guide/${page.slug}/` : "/guide/";
  }
  pages[0].title = "The guide";
  return pages;
}

// ---------------------------------------------------------------------------
// Markdown

function escape(s) {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
}

function slugify(html) {
  return html
    .replace(/<[^>]+>/g, "")
    .replace(/&[a-z]+;|&#\d+;/g, "")
    .toLowerCase()
    .trim()
    .replace(/[^\p{L}\p{N}\s-]/gu, "")
    .replace(/\s/g, "-");
}

/** Where a link in docs/<dir>/ points once the page is on the site. */
function rewrite(href, dir) {
  if (/^[a-z]+:|^#|^\//i.test(href)) return href;
  const [file, hash] = href.split("#");
  const anchor = hash ? `#${hash}` : "";
  const target = path.posix.normalize(path.posix.join("docs", dir, file));
  if (target === "README.md") return `${repo}${anchor}`;
  if (target === "docs/guide/README.md") return `/guide/${anchor}`;
  let m = target.match(/^docs\/guide\/([a-z-]+)\.md$/);
  if (m) return `/guide/${m[1]}/${anchor}`;
  m = target.match(/^docs\/releases\/(\d+\.\d+\.\d+)\.md$/);
  if (m) return `/releases/#v${m[1]}`;
  if (target.startsWith("docs/images/")) return `/images/${target.slice(12)}`;
  return `${repo}/blob/main/${target}${anchor}`;
}

// Mermaid draws with CSS variables, which style.css sets for Paper Light and Paper Dark.
let diagrams = 0;
async function diagram(text) {
  const { svg } = await mermaid.render(`diagram-${++diagrams}`, text, {
    config: {
      theme: "base",
      fontFamily: "-apple-system, BlinkMacSystemFont, 'Helvetica Neue', sans-serif",
      flowchart: { wrappingWidth: 320 },
    },
  });
  return svg;
}

const callouts = { NOTE: "Note", TIP: "Tip", IMPORTANT: "Important", WARNING: "Warning", CAUTION: "Caution" };

/**
 * Renders a page of markdown. `dir` is the folder under docs/ it came from, for its links;
 * `demote` moves every heading down that many levels.
 */
async function render(text, { dir = "guide", demote = 0 } = {}) {
  const ids = new Map();
  const marked = new Marked({
    gfm: true,
    async: true,
    async walkTokens(token) {
      if (token.type === "link" || token.type === "image") token.href = rewrite(token.href, dir);
      if (token.type === "code" && token.lang === "mermaid") token.svg = await diagram(token.text);
    },
    renderer: {
      heading(token) {
        const inner = this.parser.parseInline(token.tokens);
        let id = slugify(inner);
        const seen = ids.get(id) ?? 0;
        ids.set(id, seen + 1);
        if (seen) id = `${id}-${seen}`;
        const level = Math.min(token.depth + demote, 6);
        return `<h${level} id="${id}">${inner}</h${level}>\n`;
      },
      code(token) {
        if (token.svg) return `<figure class="diagram">${token.svg}</figure>\n`;
        const lang = (token.lang ?? "").split(/\s/)[0];
        const bar = lang ? `<div class="bar"><span>${escape(lang)}</span></div>` : "";
        return `<div class="code">${bar}<pre><code>${escape(token.text)}</code></pre></div>\n`;
      },
    },
  });
  let html = await marked.parse(text);
  // Raw HTML in the docs, such as the <picture> of a screenshot.
  html = html.replace(/(src|srcset)="\.\.\/images\//g, '$1="/images/');
  // GitHub's callouts: > [!NOTE]
  html = html.replace(
    /<blockquote>\s*<p>\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\]\s*/g,
    (_, kind) => `<blockquote class="callout ${kind.toLowerCase()}"><p class="callout-title">${callouts[kind]}</p><p>`,
  );
  return html;
}

// ---------------------------------------------------------------------------
// The page around the content

const mark = `<svg class="mark" viewBox="0 0 512 512" aria-hidden="true"><path fill-rule="evenodd" d="M170.7 28.4L341.3 28.4C380.6 28.4 412.4 60.3 412.4 99.6L412.4 327.1C412.4 366.4 380.6 398.2 341.3 398.2L170.7 398.2C131.4 398.2 99.6 366.4 99.6 327.1L99.6 99.6C99.6 60.3 131.4 28.4 170.7 28.4ZM170.7 71.1L341.3 71.1C357 71.1 369.8 83.8 369.8 99.6L369.8 327.1C369.8 342.8 357 355.6 341.3 355.6L170.7 355.6C155 355.6 142.2 342.8 142.2 327.1L142.2 99.6C142.2 83.8 155 71.1 170.7 71.1Z"/><path d="M284.4 28.4L327.1 28.4L327.1 398.2L284.4 398.2Z"/><path d="M170.7 369.8L241.8 369.8L241.8 497.8L206.2 462.2L170.7 497.8Z"/></svg>`;

function page({ url, title, description, body, section, wide = false }) {
  const nav = [
    ["/guide/", "Guide", "guide"],
    ["/releases/", "Releases", "releases"],
    [repo, "GitHub", ""],
  ]
    .map(([href, label, key]) => `<a href="${href}"${key && key === section ? ' aria-current="page"' : ""}>${label}</a>`)
    .join("");
  const full = title === "Russ.MD" ? title : `${title} · Russ.MD`;
  return `<!DOCTYPE html>
<html lang="en-GB">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${escape(full)}</title>
<meta name="description" content="${escape(description)}">
<link rel="canonical" href="${site}${url}">
<link rel="icon" href="/icons/icon-default.svg" type="image/svg+xml">
<link rel="icon" href="/icons/icon-dark.svg" type="image/svg+xml" media="(prefers-color-scheme: dark)">
<link rel="apple-touch-icon" href="/apple-touch-icon.png">
<meta name="theme-color" content="#ece4d8" media="(prefers-color-scheme: light)">
<meta name="theme-color" content="#161412" media="(prefers-color-scheme: dark)">
<meta name="color-scheme" content="light dark">
<meta property="og:type" content="website">
<meta property="og:site_name" content="Russ.MD">
<meta property="og:title" content="${escape(full)}">
<meta property="og:description" content="${escape(description)}">
<meta property="og:url" content="${site}${url}">
<meta property="og:image" content="${site}/images/today-light.png">
<link rel="stylesheet" href="/style.css">
<script src="/site.js" defer></script>
</head>
<body>
<a class="skip" href="#content">Skip to the content</a>
<header class="top">
<a class="brand" href="/">${mark}<span>Russ.MD</span></a>
<nav aria-label="Site">${nav}</nav>
</header>
${wide ? body : `<main id="content" class="sheet"><article class="note">${body}</article></main>`}
<footer class="foot">
<p>Russ.MD is open source, under the <a href="${repo}/blob/main/LICENSE">MIT licence</a>. Made by Russ McKendrick.</p>
</footer>
</body>
</html>
`;
}

function notebooks() {
  const buttons = accents
    .map(
      (a, i) =>
        `<button type="button" data-accent="${a.id}" aria-pressed="${i === 0}" title="${a.name}">` +
        `<picture><source media="(prefers-color-scheme: dark)" srcset="/icons/${a.id}-dark.svg">` +
        `<img src="/icons/${a.id}-default.svg" width="64" height="64" alt="${a.name}"></picture></button>`,
    )
    .join("");
  return `<div class="notebooks" role="group" aria-label="Accent">${buttons}</div>`;
}

// ---------------------------------------------------------------------------
// The pages

async function build() {
  await rm(out, { recursive: true, force: true });
  await mkdir(out, { recursive: true });

  const sitemap = [];
  const write = async (url, html) => {
    const file = url.endsWith("/") ? path.join(out, url, "index.html") : path.join(out, url);
    await mkdir(path.dirname(file), { recursive: true });
    await writeFile(file, html);
    if (url.endsWith("/")) sitemap.push(url);
  };

  const all = await releases();
  const latest = all[0];

  // Home
  let home = await read("site/pages/index.md");
  const [hero, rest] = home.split("<!-- sheet -->");
  const fill = (s) =>
    s
      .replaceAll("{{version}}", latest.version)
      .replaceAll("{{date}}", latest.date)
      .replace(/<p>\{\{notebooks\}\}<\/p>/, notebooks());
  home = `<main id="content">
<section class="hero">${fill(await render(hero, { dir: "guide" }))}</section>
<div class="sheet"><article class="note">${fill(await render(rest, { dir: "guide" }))}</article></div>
</main>`;
  await write(
    "/",
    page({
      url: "/",
      title: "Russ.MD",
      description: "Markdown notes for the Mac, kept as plain files in a folder you choose.",
      body: home,
      wide: true,
    }),
  );

  // Guide
  const guide = await guidePages();
  const side = (current) =>
    `<nav class="side" aria-label="Guide">${guide
      .map((p) => `<a href="${p.url}"${p === current ? ' aria-current="page"' : ""}>${escape(p.title)}</a>`)
      .join("")}</nav>`;
  for (const [i, p] of guide.entries()) {
    const next = guide[i + 1];
    const body =
      (await render(p.text, { dir: "guide" })) +
      (next ? `<p class="next">Next: <a href="${next.url}">${escape(next.title)}</a></p>` : "");
    const html = page({
      url: p.url,
      title: p.slug ? p.title : "User guide",
      description: p.text.split("\n\n")[1].replace(/\s+/g, " ").replace(/[*`[\]]/g, "").slice(0, 200),
      section: "guide",
      wide: true,
      body: `<div class="with-side">${side(p)}<main id="content" class="sheet"><article class="note">${body}</article></main></div>`,
    });
    await write(p.url, html);
  }

  // Releases
  let notes = `<h1 id="releases">Releases</h1>\n<p>What changed in each version of Russ.MD, newest first. The disk images are on <a href="${repo}/releases">GitHub</a>.</p>\n`;
  for (const r of all) {
    const text = r.text.replace(/^# .+\n/, "");
    notes += `<section class="release" id="v${r.version}"><h2>Russ.MD ${r.version}</h2><p class="date"><time datetime="${r.date}">${longDate(r.date)}</time> · <a href="${repo}/releases/tag/v${r.version}">On GitHub</a></p>${await render(text, { dir: "releases", demote: 1 })}</section>\n`;
  }
  await write(
    "/releases/",
    page({ url: "/releases/", title: "Releases", description: "What changed in each version of Russ.MD.", body: notes, section: "releases" }),
  );

  // Not found
  await write(
    "/404.html",
    page({
      url: "/404.html",
      title: "Not found",
      description: "There is no page at this address.",
      body: `<h1>Not found</h1><p>There is no page at this address. The <a href="/">home page</a> and the <a href="/guide/">guide</a> are good places to start.</p>`,
    }),
  );

  // Files
  await cp(path.join(root, "site", "static"), out, { recursive: true });
  await cp(path.join(root, "docs", "images"), path.join(out, "images"), { recursive: true });
  await mkdir(path.join(out, "icons"), { recursive: true });
  for (const a of accents) {
    for (const look of ["default", "dark"]) {
      await cp(path.join(root, "assets/brand/icon/accents", `${a.id}-${look}.svg`), path.join(out, "icons", `${a.id}-${look}.svg`));
    }
  }
  for (const f of ["icon-default.svg", "icon-dark.svg"]) {
    await cp(path.join(root, "assets/brand/icon", f), path.join(out, "icons", f));
  }
  execFileSync("sips", ["-s", "format", "png", "-z", "180", "180", path.join(root, "packaging/AppIcon.icns"), "--out", path.join(out, "apple-touch-icon.png")], { stdio: "ignore" });

  await writeFile(
    path.join(out, "sitemap.xml"),
    `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${sitemap.map((u) => `<url><loc>${site}${u}</loc></url>`).join("\n")}\n</urlset>\n`,
  );
  console.log(`Built ${sitemap.length} pages into ${path.relative(root, out)}`);
}

function longDate(iso) {
  return new Date(`${iso}T12:00:00Z`).toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" });
}

await build();
