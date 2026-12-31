//! Exporting a note as a web page (the plan, section 3.7, and the design document,
//! section 11). The PDF export prints this same page.
//!
//! The page is one file that stands alone and reaches for nothing:
//!
//! - The style sheet is in the page. It is the sheet and nothing else: the theme's `bg`,
//!   `fg`, accent and syntax colours, the read view's type scale, and the 640-point
//!   measure. There is no glass in an export.
//! - An image that is a file in the notes folder is carried inside the page. An image at
//!   a web address is not fetched (decision 26); its alternative text is shown as a link
//!   to the address.
//! - A Mermaid diagram is drawn here, by the same code that draws it in the read view,
//!   and written into the page as SVG. No script is needed to see it.
//! - The page forbids itself everything else: a content security policy allows the
//!   style sheet and the embedded images and nothing more, so no script runs and nothing
//!   is loaded when the page is opened, in a browser or in the view that prints the PDF.
//!
//! What is written is this module's own walk over the parsed note. HTML written in a
//! note is not passed through. The tags that lay out or mark text, links and images
//! (listed in `KEPT`) are written out again with only the attributes named here; a comment is
//! dropped, and anything else is shown as it was typed.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::ops::Range;
use std::path::Path;

use jiff::civil::Date;
use pulldown_cmark::{
    Alignment, BlockQuoteKind, CodeBlockKind, Event, HeadingLevel, LinkType, Parser, Tag, TagEnd,
};

use crate::attachment::{self, Extent, Shown};
use crate::callout::Callout;
use crate::clip;
use crate::diagram::{self, DiagramTheme};
use crate::embed::{self, Embeds};
use crate::flipbook;
use crate::html::{self, Piece};
use crate::images::Kind;
use crate::links;
use crate::reading::{self, ImageTarget, LinkTarget, MERMAID};
use crate::theme::{Appearance, Contrast, ThemeTokens};
use crate::vault;
use crate::{emoji, lang, marker, maths, tags};

/// The width of the text, as in the app.
pub const MEASURE: u32 = 640;

/// How much smaller the page is on paper than on screen. At this scale the measure fits
/// A4 paper between the 48-point margins the PDF export gives it: (595 - 2 × 48) / 640.
/// On wider paper the lines are a little longer.
pub const PRINT_SCALE: f32 = 0.78;

/// The size a formula is drawn at before it is given one against the text round it.
#[cfg(feature = "maths")]
const MATHS_SIZE: f32 = 32.;
/// The font diagrams are labelled in: the one the read view uses, so that a diagram is
/// laid out the same in both.
pub const DIAGRAM_FONT: &str = "Helvetica Neue";

/// The largest image carried inside a page. A bigger one is left out, with its
/// alternative text in its place, so that one photograph cannot make a page of 100 MB.
const IMAGE_LIMIT: u64 = 20 * 1024 * 1024;

/// What a piece of code is, for the four colours a theme gives code (the design
/// document, section 7.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token {
    Keyword,
    Function,
    Type,
    String,
}

impl Token {
    fn class(self) -> &'static str {
        match self {
            Token::Keyword => "k",
            Token::Function => "f",
            Token::Type => "t",
            Token::String => "s",
        }
    }
}

/// Something that knows which pieces of a code block are which. The grammars live in the
/// app, with GPUI Kit, so the app supplies this; the crate has none of its own.
pub trait Highlighter {
    /// The pieces of `code`, written in `language`, that take a syntax colour: ranges in
    /// bytes of `code`, in order, none overlapping. Everything else is in the text
    /// colour. An unknown language gives nothing.
    fn highlight(&self, language: &str, code: &str) -> Vec<(Range<usize>, Token)>;
}

/// No highlighting: every code block is in the text colour.
pub struct Plain;

impl Highlighter for Plain {
    fn highlight(&self, _: &str, _: &str) -> Vec<(Range<usize>, Token)> {
        Vec::new()
    }
}

/// What a page is made from, besides the note's text.
pub struct Options<'a> {
    /// The theme the page is in.
    pub tokens: &'a ThemeTokens,
    /// The notes folder, which the note's images are read from.
    pub root: &'a Path,
    /// The note's path inside the notes folder, which its addresses are relative to.
    pub rel: &'a Path,
    /// The note's title, for the page's own.
    pub title: &'a str,
    /// The day the note was last changed, which is shown above it.
    pub changed: Option<Date>,
    pub highlighter: &'a dyn Highlighter,
    /// The notes that can be shown in this one. Each is written out in the page.
    pub embeds: Embeds,
    /// Draws a file macOS has to read: a PDF, or a photo the app cannot show itself.
    pub previews: &'a dyn Previews,
    /// Whether it is for a PDF or a printer. An animated drawing is then carried as its
    /// still picture, because what paper would catch is its first moment.
    pub on_paper: bool,
}

/// A file drawn as a picture, by whoever can read it.
pub struct Preview {
    pub png: Vec<u8>,
    /// How many pages it has, or how long it lasts.
    pub extent: Option<Extent>,
}

pub trait Previews {
    fn preview(&self, path: &Path) -> Option<Preview>;
}

/// No previews: a PDF is a card with no page above it.
impl Previews for Plain {
    fn preview(&self, _: &Path) -> Option<Preview> {
        None
    }
}

/// An exported page, and what could not go into it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Page {
    pub html: String,
    /// How many diagrams were drawn into the page.
    pub diagrams: usize,
    /// How many could not be drawn. Each shows its source and the reason, as in the app.
    pub failed_diagrams: usize,
    /// How many formulas could not be read. They are in the page as they are written.
    pub failed_maths: usize,
    /// How many images are carried in the page.
    pub images: usize,
    /// The images that are not: the address of each as the note wrote it. A file that is
    /// missing, too large or not an image, or an address outside the notes folder.
    pub missing_images: Vec<String>,
    /// The images at web addresses, which are never fetched.
    pub remote_images: Vec<String>,
}

/// Writes the note as a web page. Reads the note's images from the disk, so it is called
/// off the main thread.
pub fn html(note: &str, options: &Options) -> Page {
    let note = note.strip_prefix('\u{feff}').unwrap_or(note);
    let note = embed::expand(note, &options.embeds);
    let mut writer = Writer::new(options);
    if options.tokens.appearance == Appearance::Dark {
        writer.dark = reading::dark_pictures(&note.text);
    }
    writer.shown = note.quotes.iter().map(|(quote, _)| quote.start).collect();
    writer.write(&note.text);
    let body = writer.finish();
    let mut html = String::with_capacity(body.len() + 8192);
    let scheme = match options.tokens.appearance {
        Appearance::Light => "light",
        Appearance::Dark => "dark",
    };
    let _ = write!(
        html,
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta http-equiv=\"Content-Security-Policy\" content=\"{CONTENT_POLICY}\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <meta name=\"color-scheme\" content=\"{scheme}\">\n\
         <meta name=\"generator\" content=\"{}\">\n\
         <title>{}</title>\n<style>\n{}</style>\n</head>\n<body>\n{}<div class=\"sheet\">\n{}\
         <main>\n{body}</main>\n</div>\n</body>\n</html>\n",
        crate::APP_NAME,
        escape(&emoji::shown(options.title)),
        style_sheet(options.tokens),
        contents(&writer.sections),
        about(&note.text, options),
    );
    Page {
        html,
        diagrams: writer.diagrams,
        failed_diagrams: writer.failed_diagrams,
        failed_maths: writer.failed_maths,
        images: writer.images,
        missing_images: writer.missing_images,
        remote_images: writer.remote_images,
    }
}

/// How many second-level headings a note has before its page has a list of them.
const SECTIONS: usize = 3;

/// The list of the note's sections, which a wide window shows beside the sheet. It is
/// links and nothing else, since the page has no script.
fn contents(sections: &[(String, String)]) -> String {
    if sections.len() < SECTIONS {
        return String::new();
    }
    let mut out = format!(
        "<nav class=\"contents\">\n<p>{}</p>\n",
        lang::notes::contents()
    );
    for (id, said) in sections {
        let _ = writeln!(out, "<a href=\"#{id}\">{}</a>", escape(said));
    }
    out.push_str("</nav>\n");
    out
}

/// The line above the note: the day it was last changed, and how long it takes to read
/// if that is more than a minute. A daily note's title is its date, which is not said
/// twice.
fn about(note: &str, options: &Options) -> String {
    let mut parts = Vec::new();
    if let Some(changed) = options.changed {
        let day = changed.strftime("%-d %B %Y").to_string();
        if !options.title.contains(&day) {
            parts.push(day);
        }
    }
    let minutes = note
        .split_whitespace()
        .count()
        .div_ceil(crate::overview::READING_SPEED);
    if minutes > 1 {
        parts.push(lang::exporting::minute_read(minutes));
    }
    if parts.is_empty() {
        return String::new();
    }
    format!("<p class=\"meta\">{}</p>\n", parts.join(" \u{b7} "))
}

/// What the page allows itself: its own style sheet, and images it carries. No script,
/// no frame, no form, and nothing from anywhere else.
const CONTENT_POLICY: &str = "default-src 'none'; img-src data:; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'";

/// The page's style sheet: the read view's type scale (the design document, section 6.2)
/// in the theme's colours.
fn style_sheet(tokens: &ThemeTokens) -> String {
    let derived = tokens.derived();
    let translucent = |colour: crate::colour::Rgba| {
        format!(
            "rgba({}, {}, {}, {:.2})",
            colour.rgb.r, colour.rgb.g, colour.rgb.b, colour.alpha
        )
    };
    // Among the variables, so that the website can give its dark pages the dark ones.
    let callouts: String = Callout::ALL
        .into_iter()
        .map(|callout| {
            let name = callout.name();
            let tint = callout
                .accent()
                .tint_at(tokens.appearance, Contrast::Standard);
            format!(
                "  --{name}: {};\n  --{name}-wash: {};\n  --{name}-edge: {};\n",
                tint.mark,
                translucent(tint.wash),
                translucent(tint.edge)
            )
        })
        .collect();
    let variables = format!(
        ":root {{\n  --bg: {bg};\n  --panel: {panel};\n  --near: {near};\n  --far: {far};\n  --highlight: {highlight};\n  --fg: {fg};\n  --secondary: {secondary};\n  --muted: {muted};\n  \
         --accent: {accent};\n  --underline: {underline};\n  --line: {line};\n  --tint: {tint};\n  \
         --code: {code};\n  --keyword: {keyword};\n  --function: {function};\n  --type: {type_};\n  \
         --string: {string};\n  --measure: {MEASURE}px;\n{callouts}}}\n",
        bg = tokens.bg,
        panel = tokens.panel,
        near = translucent(derived.sheet_shadow_near),
        far = translucent(derived.sheet_shadow_far),
        highlight = translucent(tokens.highlight_ink()),
        fg = tokens.fg,
        secondary = derived.secondary,
        muted = tokens.muted,
        accent = tokens.accent,
        underline = translucent(derived.link_underline),
        line = translucent(derived.hairline),
        tint = translucent(derived.hover),
        code = derived.code_background,
        keyword = tokens.keyword,
        function = tokens.function,
        type_ = tokens.type_,
        string = tokens.string,
    );
    format!("{variables}{STYLE}@media print {{ html {{ zoom: {PRINT_SCALE}; }} }}\n")
}

/// The page's rules. In print a heading claims the 84 points below it as its own, and
/// gives them back with a margin, because WebKit takes no notice of `break-after: avoid`:
/// a heading with no room for a line or two under it goes to the next page.
const STYLE: &str = r#"html { background: var(--panel); }
body {
  margin: 0;
  color: var(--fg);
  font: 400 16px/1.72 -apple-system, BlinkMacSystemFont, "SF Pro Text", "Helvetica Neue", Helvetica, Arial, sans-serif;
  -webkit-font-smoothing: antialiased;
  -webkit-text-size-adjust: 100%;
  overflow-wrap: break-word;
}
.sheet { box-sizing: border-box; max-width: calc(var(--measure) + 144px); margin: 40px auto 64px; padding: 64px 72px 72px; background: var(--bg); border-radius: 14px; box-shadow: 0 0 0 0.5px var(--line), 0 2px 4px var(--near), 0 8px 26px var(--far); }
.meta { margin: 0 0 10px; font-size: 12.5px; line-height: 1.4; font-weight: 500; letter-spacing: 0.01em; color: var(--muted); }
main > :first-child, main > .keep:first-child > :first-child { margin-top: 0; }
h1, h2, h3 { font-family: ui-serif, "New York", "Iowan Old Style", Georgia, serif; text-wrap: balance; }
h1 { font-size: 38px; line-height: 1.12; font-weight: 700; letter-spacing: -0.018em; margin: 32px 0 14px; }
h2 { font-size: 23px; line-height: 1.25; font-weight: 600; letter-spacing: -0.008em; margin: 42px 0 10px; display: flex; align-items: center; gap: 14px; }
h2::after { content: ""; flex: 1; min-width: 24px; height: 1px; background: var(--line); }
h3 { font-size: 18px; line-height: 1.3; font-weight: 600; margin: 28px 0 6px; }
h4, h5, h6 { font-weight: 600; line-height: 1.4; margin: 22px 0 6px; }
h4 { font-size: 16px; }
h5 { font-size: 14px; }
h6 { font-size: 13px; color: var(--muted); }
p { margin: 10px 0; }
strong { font-weight: 700; }
a { color: var(--accent); text-decoration: underline; text-decoration-color: var(--underline); text-underline-offset: 3px; text-decoration-thickness: 1px; }
a:hover { text-decoration-color: currentColor; }
ul, ol { margin: 10px 0; padding-left: 26px; }
li { margin: 4px 0; }
li > ul, li > ol { margin: 4px 0; }
li::marker { color: var(--muted); }
li.task { list-style: none; position: relative; margin-left: -26px; padding-left: 27px; }
li.task > .box { position: absolute; left: 0; top: 0.34em; box-sizing: border-box; width: 17px; height: 17px; border: 1.5px solid var(--muted); border-radius: 5px; }
li.task.done > .box { background: var(--accent); border-color: var(--accent); }
li.task.done > .box::after { content: ""; position: absolute; left: 4.5px; top: 1px; width: 4px; height: 8.5px; border: solid var(--bg); border-width: 0 1.8px 1.8px 0; transform: rotate(45deg); }
li.task.done .label { color: var(--muted); text-decoration: line-through; }
blockquote { margin: 20px 0; padding: 2px 0 2px 20px; border-left: 3px solid var(--line); color: var(--secondary); font-family: ui-serif, "New York", "Iowan Old Style", Georgia, serif; font-size: 17px; line-height: 1.62; }
blockquote > :first-child, .callout > .title + * { margin-top: 0; }
blockquote > :last-child, .callout > :last-child { margin-bottom: 0; }
.embed { margin: 18px 0; padding: 14px 20px 16px; border: 1px solid var(--line); border-radius: 10px; }
.embed > :first-child { margin-top: 0; font-weight: 600; }
.embed > :last-child { margin-bottom: 0; }
.callout { margin: 18px 0; padding: 13px 18px 15px; border: 1px solid var(--edge); border-radius: 10px; background: var(--wash); }
.callout.note { --mark: var(--note); --wash: var(--note-wash); --edge: var(--note-edge); }
.callout.tip { --mark: var(--tip); --wash: var(--tip-wash); --edge: var(--tip-edge); }
.callout.important { --mark: var(--important); --wash: var(--important-wash); --edge: var(--important-edge); }
.callout.warning { --mark: var(--warning); --wash: var(--warning-wash); --edge: var(--warning-edge); }
.callout.caution { --mark: var(--caution); --wash: var(--caution-wash); --edge: var(--caution-edge); }
.callout > .title { display: flex; align-items: center; gap: 8px; margin: 0 0 4px; font-size: 13.5px; line-height: 1.4; font-weight: 600; color: var(--mark); }
.callout > .title svg { flex: none; width: 17px; height: 17px; }
hr { border: 0; margin: 34px 0; text-align: center; line-height: 1; color: var(--muted); }
hr::before { content: "\00b7\00a0\00a0\00b7\00a0\00a0\00b7"; font-size: 20px; }
code, pre { font-family: ui-monospace, "SF Mono", SFMono-Regular, Menlo, monospace; }
code { font-size: 0.86em; background: var(--code); border-radius: 5px; padding: 1.5px 5px; }
pre { font-size: 13px; line-height: 1.65; background: var(--code); border: 1px solid var(--line); border-radius: 10px; padding: 14px 18px; margin: 18px 0; overflow-x: auto; tab-size: 4; }
pre code { font-size: inherit; background: none; border-radius: 0; padding: 0; }
figure.code { margin: 18px 0; background: var(--code); border: 1px solid var(--line); border-radius: 10px; }
figure.code figcaption { padding: 7px 18px; border-bottom: 1px solid var(--line); font-size: 11.5px; line-height: 1.4; font-weight: 500; color: var(--muted); }
figure.code pre { margin: 0; border: 0; background: none; }
kbd { display: inline-block; box-sizing: border-box; min-width: 1.75em; margin: 0 2px; padding: 0 6px; border: 1px solid var(--line); border-bottom-width: 2px; border-radius: 5px; background: var(--tint); font: 500 0.8em/1.6 -apple-system, BlinkMacSystemFont, "Helvetica Neue", sans-serif; text-align: center; }
mark { padding: 1px 3px; border-radius: 3px; background: var(--highlight); color: inherit; }
.tag { padding: 1px 7px 2px; border-radius: 9px; background: var(--tint); font-size: 0.86em; color: var(--secondary); white-space: nowrap; }
.k { color: var(--keyword); }
.f { color: var(--function); }
.t { color: var(--type); }
.s { color: var(--string); }
.table { overflow-x: auto; margin: 18px 0; border: 1px solid var(--line); border-radius: 10px; }
table { width: 100%; border-collapse: collapse; font-size: 14.5px; line-height: 1.5; font-variant-numeric: tabular-nums; }
th, td { padding: 9px 16px; text-align: left; vertical-align: top; }
th { padding: 8px 16px; font-size: 12.5px; font-weight: 600; color: var(--secondary); background: var(--tint); }
th:first-child { border-top-left-radius: 9px; }
th:last-child { border-top-right-radius: 9px; }
td { border-top: 1px solid var(--line); }
img { max-width: 100%; height: auto; border-radius: 8px; }
p.picture { margin: 20px 0; text-align: center; line-height: 0; }
p.caption { margin: -10px 0 20px; text-align: center; font-size: 13px; line-height: 1.5; color: var(--muted); }
figure.diagram { margin: 22px 0; text-align: center; }
figure.diagram svg { max-width: 100%; height: auto; }
.math svg { margin: 0 -0.06em; overflow: visible; }
.math.display { display: block; margin: 6px 0; text-align: center; }
.math.display svg { max-width: 100%; }
.diagram-error { color: var(--muted); font-size: 13px; margin: 6px 0; }
.file { padding: 2px 8px 3px 6px; border-radius: 6px; background: var(--tint); font-size: 0.9em; color: var(--secondary); overflow-wrap: anywhere; }
.file .page, .file small, .file .shot, .file .says { display: none; }
.file svg { width: 1.1em; height: 1.1em; margin-right: 5px; vertical-align: -0.18em; }
.file b { font-weight: inherit; }
a.file { text-decoration: none; }
p.files .file { display: block; width: 440px; max-width: 100%; box-sizing: border-box; margin: 0 0 16px; padding: 0; background: none; border: 1px solid var(--line); border-radius: 10px; overflow: hidden; break-inside: avoid; line-height: 1.4; }
p.files .page { display: flex; align-items: center; justify-content: center; height: 300px; padding: 16px; background: var(--code); border-bottom: 1px solid var(--line); box-sizing: border-box; }
p.files .page img { max-width: 100%; max-height: 100%; margin: 0; border-radius: 1px; }
p.files .still { height: 247px; padding: 0; }
p.files .clip { position: relative; }
p.files .clip img { width: 100%; height: 100%; object-fit: cover; }
p.files .play { position: absolute; inset: 0; margin: auto; width: 48px; height: 48px; display: flex; align-items: center; justify-content: center; border-radius: 50%; background: var(--bg); color: var(--fg); }
p.files .play svg { width: 24px; height: 24px; margin: 0; }
p.files .about { display: flex; align-items: center; gap: 12px; padding: 11px 14px; }
p.files .about svg { flex: none; width: 26px; height: 26px; margin: 0; }
p.files .about > span { min-width: 0; }
p.files b, p.files small { display: block; overflow-wrap: anywhere; }
p.files b { font-size: 14px; font-weight: 600; color: var(--fg); }
p.files small { font-size: 12.5px; color: var(--muted); }
p.files .web { display: flex; width: 560px; }
p.files .shot { display: block; position: relative; flex: 0 0 43%; min-height: 126px; background: var(--code); border-right: 1px solid var(--line); }
p.files .shot img { position: absolute; inset: 0; width: 100%; height: 100%; margin: 0; border-radius: 0; object-fit: contain; }
p.files .web .about { flex: 1; min-width: 0; flex-direction: column; align-items: stretch; gap: 0; padding: 10px 14px; box-sizing: border-box; }
p.files .web b, p.files .says { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; overflow: hidden; }
p.files .says { font-size: 12.5px; color: var(--secondary); }
p.files .web small { margin-top: auto; padding-top: 6px; }
.missing { color: var(--muted); border: 1px dashed var(--line); border-radius: 6px; padding: 1px 8px; }
.footnotes { margin-top: 48px; border-top: 1px solid var(--line); padding-top: 14px; font-size: 13.5px; line-height: 1.6; color: var(--secondary); }
.footnotes .note { display: flex; gap: 8px; }
.footnotes .note > .n { color: var(--muted); min-width: 1.4em; font-variant-numeric: tabular-nums; }
.footnotes .note > div > :first-child { margin-top: 0; }
sup { line-height: 0; }
sup.fn a { padding: 0 1px; text-decoration: none; }
.contents { display: none; }
@media (min-width: 1240px) {
  .contents { display: block; position: fixed; top: 104px; left: calc(50% - var(--measure) / 2 - 72px - 226px); width: 196px; max-height: calc(100vh - 168px); overflow-y: auto; font-size: 13px; line-height: 1.4; }
  .contents p { margin: 0 0 8px; font-size: 12px; font-weight: 600; color: var(--muted); }
  .contents a { display: block; padding: 4px 0; color: var(--secondary); text-decoration: none; }
  .contents a:hover { color: var(--fg); }
}
@media (max-width: 860px) {
  html { background: var(--bg); }
  .sheet { max-width: calc(var(--measure) + 64px); margin: 0 auto; padding: 56px 32px 60px; border-radius: 0; box-shadow: none; }
}
@media (max-width: 720px) {
  .sheet { padding: 32px 20px 40px; }
  h1 { font-size: 31px; }
  h2 { font-size: 21px; }
}
@media print {
  * { -webkit-print-color-adjust: exact; print-color-adjust: exact; }
  html { background: var(--bg); }
  .contents { display: none; }
  .sheet { max-width: none; margin: 0; padding: 0; border-radius: 0; box-shadow: none; }
  li, .footnotes, .keep { break-inside: avoid; }
  pre { white-space: pre-wrap; overflow: visible; }
  .table { overflow: visible; }
  pre, table, img, figure, blockquote, .callout, .table { break-inside: avoid; }
  h1, h2, h3, h4, h5, h6 { break-after: avoid; }
  h1, h2, h3, h4, h5, h6 { break-inside: avoid; padding-bottom: 84px; margin-bottom: -84px; }
}
"#;

// ----- The walk over the note ----------------------------------------------------------------

/// A heading, a short paragraph such as "The plan:", or both, written and waiting to see
/// whether a block that is not split across pages follows.
struct Lead {
    at: usize,
    has_paragraph: bool,
}

/// The longest paragraph, as written, that is kept on a page with the block after it.
/// Longer ones are ordinary text, and holding them to a block would leave gaps in pages.
const LEAD_PARAGRAPH: usize = 240;

struct Writer<'a> {
    options: &'a Options<'a>,
    out: String,
    /// The last link that is a card if it has a paragraph to itself, and where it is.
    page_link: Option<(Range<usize>, clip::Card)>,
    /// A heading being written: where it starts in `out`, and what it says so far.
    heading: Option<(usize, String)>,
    /// How many times each heading id has been given, so that each is given once.
    ids: HashMap<String, usize>,
    /// The second-level headings: the id of each and what it says.
    sections: Vec<(String, String)>,
    /// Where in the text each note that this one shows begins.
    shown: Vec<usize>,
    /// The quotations being written: whether each is a callout.
    quotes: Vec<bool>,
    /// What leads in to the block that comes next, to be kept on one printed page with
    /// it: where in `out` the headings and the short paragraph begin.
    lead: Option<Lead>,
    /// Where the paragraph being written starts in `out`.
    paragraph: Option<usize>,
    /// Where each open list item starts in `out`, so that a task can be marked as one.
    items: Vec<usize>,
    /// Whether the text of a task is being written: the part that is struck when done.
    label_open: bool,
    /// A code block being read: its language, and its text so far.
    code: Option<(String, String)>,
    /// Images and wiki links being read: where each starts in `out`.
    held: Vec<Held>,
    /// Inside the front matter, which an exported page does not show.
    in_metadata: bool,
    in_table_head: bool,
    alignments: Vec<Alignment>,
    cell: usize,
    /// The number each footnote is shown with, by its name.
    footnote_numbers: HashMap<String, usize>,
    /// Footnotes being written or written: their name and their text. The body of the
    /// one being written is `out`, and `out` as it was waits in `parked`.
    footnotes: Vec<(String, String)>,
    parked: Option<String>,
    diagram_theme: Option<DiagramTheme>,
    diagrams: usize,
    failed_diagrams: usize,
    failed_maths: usize,
    images: usize,
    missing_images: Vec<String>,
    remote_images: Vec<String>,
    /// A block of HTML being read, which the parser gives a line at a time.
    html: Option<String>,
    /// The elements opened by the note's own HTML: each one's name, and the element it
    /// was written as, if anything was.
    elements: Vec<(String, Option<&'static str>)>,
    /// How many of them there were as each markdown block that holds text began.
    floors: Vec<usize>,
    /// The pictures that have another image for a dark page.
    dark: HashMap<String, String>,
}

enum Held {
    Image {
        at: usize,
        address: String,
        title: String,
    },
    /// A wiki link written without shown text: what it shows is worked out from its
    /// target, in place of the text the parser gives.
    WikiLink { at: usize, shown: String },
    /// A link that is written as a link, to be closed with `</a>`.
    Anchor,
    /// The same, to a video or a page that may be a card, and where it starts in `out`.
    Clip { at: usize, card: clip::Card },
    /// The same, for an address that is shown as itself.
    Address,
    /// A link that leads nowhere from an exported page: its text is written plainly.
    Plain,
}

impl<'a> Writer<'a> {
    fn new(options: &'a Options<'a>) -> Self {
        Writer {
            options,
            out: String::new(),
            page_link: None,
            heading: None,
            ids: HashMap::new(),
            sections: Vec::new(),
            quotes: Vec::new(),
            items: Vec::new(),
            lead: None,
            paragraph: None,
            label_open: false,
            code: None,
            held: Vec::new(),
            in_metadata: false,
            in_table_head: false,
            alignments: Vec::new(),
            cell: 0,
            footnote_numbers: HashMap::new(),
            shown: Vec::new(),
            footnotes: Vec::new(),
            parked: None,
            diagram_theme: None,
            diagrams: 0,
            failed_diagrams: 0,
            failed_maths: 0,
            images: 0,
            missing_images: Vec::new(),
            remote_images: Vec::new(),
            html: None,
            elements: Vec::new(),
            floors: Vec::new(),
            dark: HashMap::new(),
        }
    }

    fn write(&mut self, note: &str) {
        let note = note.strip_prefix('\u{feff}').unwrap_or(note);
        // The parser knows GitHub's five callouts when it is asked to look for them.
        let options = links::options() | pulldown_cmark::Options::ENABLE_GFM;
        // Text that waits for the rest of it: the parser gives a shortcode with a `_` in it
        // in several pieces. One that follows a backslash is kept apart from what is
        // before it, since the character it begins with is not a mark.
        let mut waiting: Vec<(String, bool)> = Vec::new();
        let parser = Parser::new_ext(note, options).into_offset_iter();
        for (event, range) in marker::events(note, parser) {
            if let Event::Text(piece) = &event
                && !self.in_metadata
                && self.code.is_none()
            {
                let escaped = note[..range.start].ends_with('\\');
                match waiting.last_mut() {
                    Some((text, _)) if !escaped => text.push_str(piece),
                    _ => waiting.push((piece.to_string(), escaped)),
                }
                continue;
            }
            self.say(&mut waiting);
            if self.in_metadata {
                if matches!(event, Event::End(TagEnd::MetadataBlock(_))) {
                    self.in_metadata = false;
                }
                continue;
            }
            if let Some((_, text)) = self.code.as_mut() {
                match event {
                    Event::Text(piece) => text.push_str(&piece),
                    Event::End(TagEnd::CodeBlock) => self.end_code(),
                    _ => {}
                }
                continue;
            }
            match event {
                Event::Start(Tag::BlockQuote(None)) if self.shown.contains(&range.start) => {
                    self.close_label();
                    self.lead = None;
                    // It ends as a callout does.
                    self.quotes.push(true);
                    self.floors.push(self.elements.len());
                    self.out.push_str("<div class=\"embed\">\n");
                }
                Event::Start(tag) => {
                    if matches!(
                        tag,
                        Tag::Paragraph
                            | Tag::Heading { .. }
                            | Tag::BlockQuote(_)
                            | Tag::Item
                            | Tag::TableCell
                            | Tag::FootnoteDefinition(_)
                    ) {
                        self.floors.push(self.elements.len());
                    }
                    self.start(tag);
                }
                Event::End(tag) => {
                    // What the note's HTML opened inside a block is closed with it.
                    if matches!(
                        tag,
                        TagEnd::Paragraph
                            | TagEnd::Heading(_)
                            | TagEnd::BlockQuote(_)
                            | TagEnd::Item
                            | TagEnd::TableCell
                            | TagEnd::FootnoteDefinition
                    ) {
                        let floor = self.floors.pop().unwrap_or_default();
                        self.close_elements(floor);
                    }
                    self.end(tag);
                }
                Event::Text(text) => self.text(&text),
                Event::Code(code) => {
                    self.said(&code);
                    if self.in_image() {
                        // Inside an image everything is its alternative text.
                        self.out.push_str(&escape(&code));
                    } else {
                        let _ = write!(self.out, "<code>{}</code>", escape(&code));
                    }
                }
                Event::InlineMath(math) | Event::DisplayMath(math) => {
                    self.said(&math);
                    let written = &note[range.clone()];
                    if self.in_image() || !maths::is_formula(note, range) {
                        // A price, or an image's alternative text: as it is written.
                        self.out.push_str(&escape(written));
                    } else {
                        self.maths(&math, written.starts_with("$$"), written);
                    }
                }
                Event::Html(html) if self.html.is_some() => {
                    if let Some(block) = self.html.as_mut() {
                        block.push_str(&html);
                    }
                }
                Event::Html(html) | Event::InlineHtml(html) => self.written(&html),
                Event::FootnoteReference(name) => {
                    let number = self.footnote_number(&name);
                    let id = slug(&name);
                    let _ = write!(
                        self.out,
                        "<sup class=\"fn\"><a href=\"#fn-{id}\">{number}</a></sup>"
                    );
                }
                Event::SoftBreak => {
                    self.said(" ");
                    self.out.push(if self.in_image() { ' ' } else { '\n' });
                }
                Event::HardBreak => {
                    self.said(" ");
                    self.out
                        .push_str(if self.in_image() { " " } else { "<br>\n" });
                }
                Event::Rule => {
                    self.close_label();
                    self.lead = None;
                    self.out.push_str("<hr>\n");
                }
                Event::TaskListMarker(done) => self.task(done),
            }
        }
        self.say(&mut waiting);
    }

    /// The body of the page: the note, then its footnotes.
    fn finish(&mut self) -> String {
        self.close_elements(0);
        if let Some(parked) = self.parked.take() {
            // A footnote that was never closed; put its text back where it was.
            let rest = std::mem::replace(&mut self.out, parked);
            self.out.push_str(&rest);
        }
        let mut out = std::mem::take(&mut self.out);
        if !self.footnotes.is_empty() {
            let mut notes = std::mem::take(&mut self.footnotes);
            let numbers: Vec<usize> = notes
                .iter()
                .map(|(name, _)| self.footnote_number(name))
                .collect();
            let mut order: Vec<usize> = (0..notes.len()).collect();
            order.sort_by_key(|&index| numbers[index]);
            out.push_str("<section class=\"footnotes\">\n");
            for index in order {
                let (name, body) = std::mem::take(&mut notes[index]);
                let _ = writeln!(
                    out,
                    "<div class=\"note\" id=\"fn-{}\"><span class=\"n\">{}</span><div>{}</div></div>",
                    slug(&name),
                    numbers[index],
                    body.trim_end()
                );
            }
            out.push_str("</section>\n");
        }
        out
    }

    /// HTML written in the note: the tags the page keeps are written out again, a
    /// comment is dropped, and anything else is shown as the text it was typed as.
    fn written(&mut self, html: &str) {
        if self.in_image() {
            return;
        }
        for piece in html::pieces(html) {
            match piece {
                Piece::Text(range) => self.out.push_str(&escape_text(&html[range])),
                Piece::Comment(_) => {}
                Piece::Tag(tag) => {
                    let name = tag.name.as_str();
                    if KEPT.contains(&name) || KEPT_ALSO.contains(&name) {
                        self.element(html, &tag);
                    } else {
                        let shown = escape_text(&html[tag.range]);
                        self.out.push_str(&shown.replacen('<', "&lt;", 1));
                    }
                }
            }
        }
    }

    /// One tag the page keeps.
    fn element(&mut self, html: &str, tag: &html::Tag) {
        let name = tag.name.as_str();
        if tag.closing {
            let floor = self.floors.last().copied().unwrap_or_default();
            // One that closes nothing is dropped, so that it cannot close the page's own.
            if let Some(at) = self.elements.iter().rposition(|(open, _)| open == name)
                && at >= floor
            {
                self.close_elements(at);
            }
            return;
        }
        let value = |key: &str| {
            tag.value(key)
                .map(|range| html[range].replace("&quot;", "\"").replace("&amp;", "&"))
        };
        let number = |key: &str| {
            value(key).filter(|value| {
                let digits = value.strip_suffix('%').unwrap_or(value);
                !digits.is_empty()
                    && digits.len() <= 5
                    && digits.bytes().all(|b| b.is_ascii_digit())
            })
        };
        let align = match value("align").map(|value| value.to_ascii_lowercase()) {
            Some(value) if value == "center" => " style=\"text-align: center\"",
            Some(value) if value == "right" => " style=\"text-align: right\"",
            Some(value) if value == "left" => " style=\"text-align: left\"",
            _ => "",
        };
        match name {
            "br" => self.out.push_str("<br>"),
            "hr" => self.out.push_str("<hr>"),
            "picture" | "source" => {}
            "img" => {
                let Some(mut address) = value("src") else {
                    return;
                };
                if let Some(dark) = self.dark.get(&address) {
                    address.clone_from(dark);
                }
                let alt = value("alt").unwrap_or_default();
                let at = self.out.len();
                self.image(&address, &alt, &value("title").unwrap_or_default());
                // A link cannot hold another, which is what an image from the web is.
                let in_link = self
                    .elements
                    .iter()
                    .any(|(open, written)| open == "a" && written.is_some());
                if in_link && self.out[at..].starts_with("<a ") {
                    self.out.truncate(at);
                    self.out.push_str(&escape(&alt));
                } else if self.out[at..].starts_with("<img ") {
                    let size: String = ["width", "height"]
                        .into_iter()
                        .filter_map(|key| Some(format!("{key}=\"{}\" ", number(key)?)))
                        .collect();
                    self.out.insert_str(at + "<img ".len(), &size);
                }
            }
            "a" => {
                let address = value("href").unwrap_or_default();
                let href = match reading::link_target(self.options.rel, &address) {
                    LinkTarget::Web(address) => Some(address),
                    LinkTarget::Anchor => Some(format!(
                        "#{}",
                        slug(&reading::percent_decode(address.trim_start_matches('#')))
                    )),
                    _ => None,
                };
                match href {
                    Some(href) => {
                        let _ = write!(self.out, "<a href=\"{}\">", escape(&href));
                        self.elements.push((name.to_owned(), Some("a")));
                    }
                    None => self.elements.push((name.to_owned(), None)),
                }
            }
            _ => {
                let written: &'static str = if name == "center" {
                    "div"
                } else {
                    match KEPT.iter().chain(&KEPT_ALSO).find(|kept| **kept == name) {
                        Some(kept) => kept,
                        None => return,
                    }
                };
                let _ = write!(self.out, "<{written}");
                if name == "center" {
                    self.out.push_str(" style=\"text-align: center\"");
                } else {
                    self.out.push_str(align);
                }
                let keys: &[&str] = match name {
                    "td" | "th" => &["colspan", "rowspan"],
                    "ol" => &["start"],
                    _ => &[],
                };
                for key in keys {
                    if let Some(number) = number(key) {
                        let _ = write!(self.out, " {key}=\"{number}\"");
                    }
                }
                if name == "details" && tag.value("open").is_some() {
                    self.out.push_str(" open");
                }
                self.out.push('>');
                self.elements.push((name.to_owned(), Some(written)));
            }
        }
    }

    /// Closes what the note's HTML opened, down to the `floor`th element.
    fn close_elements(&mut self, floor: usize) {
        while self.elements.len() > floor {
            if let Some((_, Some(written))) = self.elements.pop() {
                let _ = write!(self.out, "</{written}>");
            }
        }
    }

    fn in_image(&self) -> bool {
        self.held
            .iter()
            .any(|held| matches!(held, Held::Image { .. }))
    }

    /// Notes text that a heading says, for its id.
    fn said(&mut self, text: &str) {
        if let Some((_, said)) = self.heading.as_mut() {
            said.push_str(text);
        }
    }

    /// Writes the text that has been waiting.
    fn say(&mut self, waiting: &mut Vec<(String, bool)>) {
        for (text, escaped) in waiting.drain(..) {
            let mut characters = text.chars();
            if escaped && let Some(first) = characters.next() {
                let first = first.to_string();
                self.said(&first);
                self.out.push_str(&escape(&first));
            }
            self.text(characters.as_str());
        }
    }

    fn text(&mut self, text: &str) {
        self.said(text);
        // An address shown as itself is not text to read an emoji or a tag in.
        if self
            .held
            .iter()
            .any(|held| matches!(held, Held::Address | Held::WikiLink { .. }))
        {
            self.out.push_str(&escape(text));
            return;
        }
        let shown = emoji::shown_in_text(text);
        if !self.held.is_empty() {
            self.out.push_str(&escape(&shown));
            return;
        }
        // A tag is a chip, as in the read view.
        let mut written = 0;
        for (at, _) in shown.match_indices('#') {
            if at < written {
                continue;
            }
            if let Some(end) = tags::at(&shown, at) {
                self.out.push_str(&escape(&shown[written..at]));
                let _ = write!(
                    self.out,
                    "<span class=\"tag\">{}</span>",
                    escape(&shown[at..end])
                );
                written = end;
            }
        }
        self.out.push_str(&escape(&shown[written..]));
    }

    /// Writes a tag that marks text, unless the text is an image's alternative text,
    /// which has no marks.
    fn mark(&mut self, tag: &str) {
        if !self.in_image() {
            self.out.push_str(tag);
        }
    }

    fn footnote_number(&mut self, name: &str) -> usize {
        let next = self.footnote_numbers.len() + 1;
        *self.footnote_numbers.entry(name.to_owned()).or_insert(next)
    }

    /// Ends the part of a task that is struck through when the task is done: its own
    /// text, and not a list or a block inside it.
    fn close_label(&mut self) {
        if self.label_open {
            self.label_open = false;
            self.out.push_str("</span>");
        }
    }

    fn task(&mut self, done: bool) {
        if let Some(&at) = self.items.last()
            && self.out[at..].starts_with("<li>")
        {
            let class = if done {
                "<li class=\"task done\">"
            } else {
                "<li class=\"task\">"
            };
            self.out.replace_range(at..at + "<li>".len(), class);
        }
        // In a list whose items are spaced apart the task's text is a paragraph, which
        // has begun. The label stands in for it, and ends where it would have.
        if self.out.ends_with("<p>") {
            self.out.truncate(self.out.len() - "<p>".len());
        }
        self.out
            .push_str("<span class=\"box\"></span><span class=\"label\">");
        self.label_open = true;
    }

    fn start(&mut self, tag: Tag) {
        match tag {
            Tag::Paragraph => {
                self.close_label();
                self.paragraph = Some(self.out.len());
                self.out.push_str("<p>");
            }
            Tag::Heading { .. } => {
                self.close_label();
                // A heading under a heading joins it; after a paragraph it starts anew.
                if !matches!(&self.lead, Some(lead) if !lead.has_paragraph) {
                    self.lead = Some(Lead {
                        at: self.out.len(),
                        has_paragraph: false,
                    });
                }
                self.heading = Some((self.out.len(), String::new()));
            }
            Tag::BlockQuote(kind) => {
                self.close_label();
                self.lead = None;
                self.quotes.push(kind.is_some());
                match kind.map(callout_of) {
                    None => self.out.push_str("<blockquote>\n"),
                    Some(callout) => {
                        // Inside a page a drawing needs no name for its own language, and
                        // it takes the colour of the words beside it.
                        let icon = callout
                            .svg()
                            .trim()
                            .replace(" xmlns=\"http://www.w3.org/2000/svg\"", "")
                            .replace("stroke=\"#000\"", "stroke=\"currentColor\"");
                        let _ = writeln!(
                            self.out,
                            "<div class=\"callout {}\">\n<p class=\"title\">{icon}{}</p>",
                            callout.name(),
                            callout.label()
                        );
                    }
                }
            }
            Tag::CodeBlock(kind) => {
                self.close_label();
                let language = match kind {
                    CodeBlockKind::Fenced(info) => info
                        .split([' ', ',', '\t'])
                        .next()
                        .unwrap_or_default()
                        .to_owned(),
                    CodeBlockKind::Indented => String::new(),
                };
                self.code = Some((language, String::new()));
            }
            Tag::HtmlBlock => {
                self.close_label();
                self.lead = None;
                self.html = Some(String::new());
            }
            Tag::List(start) => {
                self.close_label();
                self.lead = None;
                match start {
                    Some(1) => self.out.push_str("<ol>\n"),
                    Some(start) => {
                        let _ = writeln!(self.out, "<ol start=\"{start}\">");
                    }
                    None => self.out.push_str("<ul>\n"),
                }
            }
            Tag::Item => {
                self.lead = None;
                self.items.push(self.out.len());
                self.out.push_str("<li>");
            }
            Tag::FootnoteDefinition(name) => {
                self.close_label();
                self.lead = None;
                self.footnote_number(&name);
                self.footnotes.push((name.to_string(), String::new()));
                if self.parked.is_none() {
                    self.parked = Some(std::mem::take(&mut self.out));
                }
            }
            Tag::DefinitionList => {
                self.lead = None;
                self.out.push_str("<dl>\n");
            }
            Tag::DefinitionListTitle => self.out.push_str("<dt>"),
            Tag::DefinitionListDefinition => self.out.push_str("<dd>"),
            Tag::Table(alignments) => {
                self.close_label();
                self.alignments = alignments;
                self.out.push_str("<div class=\"table\"><table>\n");
            }
            Tag::TableHead => {
                self.in_table_head = true;
                self.cell = 0;
                self.out.push_str("<thead><tr>");
            }
            Tag::TableRow => {
                self.cell = 0;
                self.out.push_str("<tr>");
            }
            Tag::TableCell => {
                let name = if self.in_table_head { "th" } else { "td" };
                let align = match self.alignments.get(self.cell) {
                    Some(Alignment::Center) => " style=\"text-align: center\"",
                    Some(Alignment::Right) => " style=\"text-align: right\"",
                    _ => "",
                };
                let _ = write!(self.out, "<{name}{align}>");
            }
            Tag::Emphasis => self.mark("<em>"),
            Tag::Strong => self.mark("<strong>"),
            Tag::Strikethrough => self.mark("<del>"),
            Tag::Superscript => self.mark("<sup>"),
            Tag::Subscript => self.mark("<sub>"),
            Tag::Link {
                link_type,
                dest_url,
                title,
                ..
            } => self.start_link(link_type, &dest_url, &title),
            Tag::Image {
                link_type,
                dest_url,
                title,
                ..
            } => {
                if matches!(link_type, LinkType::WikiLink { .. }) {
                    // `![[Note]]` asks for a note to be shown in place. One that can be has
                    // been written out by now, and this one is the link it otherwise is.
                    self.held.push(Held::WikiLink {
                        at: self.out.len(),
                        shown: links::parts(&dest_url).shown(),
                    });
                } else {
                    self.held.push(Held::Image {
                        at: self.out.len(),
                        address: dest_url.to_string(),
                        title: title.to_string(),
                    });
                }
            }
            Tag::MetadataBlock(_) => self.in_metadata = true,
        }
    }

    fn start_link(&mut self, link_type: LinkType, address: &str, title: &str) {
        if self.in_image() {
            self.held.push(Held::Plain);
            return;
        }
        if let LinkType::WikiLink { has_pothole } = link_type {
            // A wiki link leads to another note, and an exported page stands alone.
            self.held.push(if has_pothole {
                Held::Plain
            } else {
                Held::WikiLink {
                    at: self.out.len(),
                    shown: links::parts(address).shown(),
                }
            });
            return;
        }
        let address = if link_type == LinkType::Email && !address.contains(':') {
            format!("mailto:{address}")
        } else {
            address.to_owned()
        };
        let href = match reading::link_target(self.options.rel, &address) {
            LinkTarget::Web(address) => Some(address),
            LinkTarget::Anchor => Some(format!(
                "#{}",
                slug(&reading::percent_decode(address.trim_start_matches('#')))
            )),
            // Another note, or a file: there is nothing for it to lead to from here.
            LinkTarget::Note(_)
            | LinkTarget::Wiki { .. }
            | LinkTarget::Tag(_)
            | LinkTarget::App(_)
            | LinkTarget::File(_)
            | LinkTarget::Other => None,
        };
        match href {
            Some(href) => {
                let at = self.out.len();
                let _ = write!(self.out, "<a href=\"{}\"", escape(&href));
                if !title.is_empty() {
                    let _ = write!(self.out, " title=\"{}\"", escape(title));
                }
                self.out.push('>');
                let bare = matches!(link_type, LinkType::Autolink | LinkType::Email);
                self.held.push(match clip::card(&href, title) {
                    _ if bare => Held::Address,
                    Some(card) => Held::Clip { at, card },
                    None => Held::Anchor,
                });
            }
            None => self.held.push(Held::Plain),
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => {
                if self.label_open {
                    self.close_label();
                    self.out.push('\n');
                    self.paragraph = None;
                    self.lead = None;
                } else {
                    self.out.push_str("</p>\n");
                    self.end_paragraph();
                }
            }
            TagEnd::Heading(level) => self.end_heading(level),
            TagEnd::BlockQuote(_) => {
                self.lead = None;
                let callout = self.quotes.pop().unwrap_or_default();
                self.out.push_str(if callout {
                    "</div>\n"
                } else {
                    "</blockquote>\n"
                });
            }
            TagEnd::CodeBlock => {}
            TagEnd::HtmlBlock => {
                if let Some(block) = self.html.take() {
                    self.written(&block);
                }
            }
            TagEnd::List(ordered) => {
                self.lead = None;
                self.out
                    .push_str(if ordered { "</ol>\n" } else { "</ul>\n" });
            }
            TagEnd::Item => {
                self.close_label();
                self.lead = None;
                self.items.pop();
                self.out.push_str("</li>\n");
            }
            TagEnd::FootnoteDefinition => {
                self.close_label();
                self.lead = None;
                if let Some(parked) = self.parked.take() {
                    let body = std::mem::replace(&mut self.out, parked);
                    if let Some((_, text)) = self.footnotes.last_mut() {
                        *text = body;
                    }
                }
            }
            TagEnd::DefinitionList => {
                self.lead = None;
                self.out.push_str("</dl>\n");
            }
            TagEnd::DefinitionListTitle => self.out.push_str("</dt>\n"),
            TagEnd::DefinitionListDefinition => self.out.push_str("</dd>\n"),
            TagEnd::Table => {
                self.out.push_str("</tbody></table></div>\n");
                self.keep_with_lead();
            }
            TagEnd::TableHead => {
                self.in_table_head = false;
                self.out.push_str("</tr></thead>\n<tbody>\n");
            }
            TagEnd::TableRow => self.out.push_str("</tr>\n"),
            TagEnd::TableCell => {
                self.out
                    .push_str(if self.in_table_head { "</th>" } else { "</td>" });
                self.cell += 1;
            }
            TagEnd::Emphasis => self.mark("</em>"),
            TagEnd::Strong => self.mark("</strong>"),
            TagEnd::Strikethrough => self.mark("</del>"),
            TagEnd::Superscript => self.mark("</sup>"),
            TagEnd::Subscript => self.mark("</sub>"),
            TagEnd::Link | TagEnd::Image => match self.held.pop() {
                Some(Held::Anchor | Held::Address) => self.out.push_str("</a>"),
                Some(Held::Clip { at, card }) => {
                    self.out.push_str("</a>");
                    if let Some(drawn) = clip_card(&self.out[at..], &card) {
                        self.out.replace_range(at.., &drawn);
                    } else if !card.is_video {
                        // With no picture in it, it is a card only if it is all there is
                        // in the paragraph.
                        self.page_link = Some((at..self.out.len(), card));
                    }
                }
                Some(Held::Plain) | None => {}
                Some(Held::WikiLink { at, shown }) => {
                    self.out.truncate(at);
                    self.out.push_str(&escape(&shown));
                }
                Some(Held::Image { at, address, title }) => {
                    // What was written since the image began is its alternative text.
                    let alt = unescape(&self.out[at..]);
                    self.out.truncate(at);
                    self.image(&address, &alt, &title);
                }
            },
            TagEnd::MetadataBlock(_) => {}
        }
    }

    /// A paragraph has been written. One that is only an image is a block that is not
    /// split, so what led in to it is kept with it; a short one may lead in to the block
    /// after it; anything longer is ordinary text.
    fn end_paragraph(&mut self) {
        let Some(at) = self.paragraph.take() else {
            self.lead = None;
            return;
        };
        if let Some((link, card)) = self.page_link.take()
            && link.start == at + "<p>".len()
            && self.out[link.end..].trim_end() == "</p>"
            && let Some(card) = page_card(&self.out[link.clone()], &card, None)
        {
            self.out.replace_range(link, &card);
        }
        let written = &self.out[at..];
        let only_an_image = written.starts_with("<p><img ")
            && written.ends_with("></p>\n")
            && written.matches('<').count() == 3;
        if only_an_image {
            // A picture on a line of its own is centred, with its title under it.
            let caption = written
                .split_once(" title=\"")
                .and_then(|(_, rest)| rest.split_once('"'))
                .map(|(title, _)| format!("<p class=\"caption\">{title}</p>\n"));
            self.out
                .replace_range(at..at + "<p>".len(), "<p class=\"picture\">");
            self.out.push_str(&caption.unwrap_or_default());
            self.keep_with_lead();
        } else if only_files(written) {
            // Cards, where a file named in a sentence is a chip.
            self.out
                .replace_range(at..at + "<p>".len(), "<p class=\"files\">");
            self.keep_with_lead();
        } else if written.len() > LEAD_PARAGRAPH {
            self.lead = None;
        } else if let Some(lead) = self.lead.as_mut().filter(|lead| !lead.has_paragraph) {
            lead.has_paragraph = true;
        } else {
            self.lead = Some(Lead {
                at,
                has_paragraph: true,
            });
        }
    }

    /// A block that is not split across printed pages has just been written. What led
    /// in to it, if anything did, is wrapped with it so that the two stay on one page:
    /// WebKit does not keep a heading with what follows it when asked to in the style
    /// sheet alone.
    fn keep_with_lead(&mut self) {
        if let Some(lead) = self.lead.take() {
            self.out.insert_str(lead.at, "<div class=\"keep\">\n");
            self.out.push_str("</div>\n");
        }
    }

    fn end_heading(&mut self, level: HeadingLevel) {
        let Some((at, said)) = self.heading.take() else {
            return;
        };
        let number = level as usize;
        let base = slug(&said);
        let base = if base.is_empty() {
            "section".to_owned()
        } else {
            base
        };
        let seen = self.ids.entry(base.clone()).or_insert(0);
        let id = if *seen == 0 {
            base
        } else {
            format!("{base}-{seen}")
        };
        *seen += 1;
        if level == HeadingLevel::H2 && self.quotes.is_empty() && self.parked.is_none() {
            self.sections
                .push((id.clone(), emoji::shown(&said).trim().to_owned()));
        }
        self.out.insert_str(at, &format!("<h{number} id=\"{id}\">"));
        let _ = writeln!(self.out, "</h{number}>");
    }

    fn end_code(&mut self) {
        let Some((language, code)) = self.code.take() else {
            return;
        };
        if language.eq_ignore_ascii_case(maths::MATHS) {
            self.out.push_str("<p>");
            self.maths(&code, true, &code);
            self.out.push_str("</p>\n");
            return;
        }
        if language.eq_ignore_ascii_case(MERMAID) {
            self.diagram(&code);
            return;
        }
        let code = code.strip_suffix('\n').unwrap_or(&code);
        if !language.is_empty() {
            let _ = writeln!(
                self.out,
                "<figure class=\"code\"><figcaption>{}</figcaption>",
                escape(&language_name(&language))
            );
        }
        self.out.push_str("<pre><code>");
        let mut written = 0;
        // A block that names no language is in the text colour throughout.
        let pieces = if language.is_empty() {
            Vec::new()
        } else {
            self.options.highlighter.highlight(&language, code)
        };
        for (range, token) in pieces {
            let sound = range.start >= written
                && range.start < range.end
                && range.end <= code.len()
                && code.is_char_boundary(range.start)
                && code.is_char_boundary(range.end);
            if !sound {
                continue;
            }
            self.out.push_str(&escape(&code[written..range.start]));
            let _ = write!(
                self.out,
                "<span class=\"{}\">{}</span>",
                token.class(),
                escape(&code[range.clone()])
            );
            written = range.end;
        }
        self.out.push_str(&escape(&code[written..]));
        self.out.push_str("</code></pre>\n");
        if !language.is_empty() {
            self.out.push_str("</figure>\n");
        }
        self.keep_with_lead();
    }

    /// A formula, drawn in the colour of the text round it, or as it is written if it cannot
    /// be read. One that is `displayed` has a line to itself.
    fn maths(&mut self, notation: &str, displayed: bool, written: &str) {
        #[cfg(feature = "maths")]
        if let Ok(formula) = maths::Formula::read(notation.trim(), displayed) {
            self.formula(&formula, notation, displayed);
            return;
        }
        #[cfg(not(feature = "maths"))]
        let _ = (notation, displayed);
        self.failed_maths += 1;
        let _ = write!(self.out, "<code>{}</code>", escape(written.trim()));
    }

    #[cfg(feature = "maths")]
    fn formula(&mut self, formula: &maths::Formula, notation: &str, displayed: bool) {
        let drawing = formula.draw(MATHS_SIZE, maths::Ink::Current);
        let ems = |points: f32| points / MATHS_SIZE * maths::SCALE;
        let svg = drawing.svg.replacen(
            "<svg xmlns=\"http://www.w3.org/2000/svg\"",
            &format!(
                "<svg role=\"img\" aria-label=\"{}\" style=\"width:{:.3}em;height:{:.3}em;\
                 vertical-align:{:.3}em\"",
                escape(notation.trim()),
                ems(drawing.width),
                ems(drawing.height),
                ems(drawing.baseline - drawing.height),
            ),
            1,
        );
        let class = if displayed { "math display" } else { "math" };
        let _ = write!(self.out, "<span class=\"{class}\">{svg}</span>");
    }

    fn diagram(&mut self, source: &str) {
        if self.diagram_theme.is_none() {
            self.diagram_theme = DiagramTheme::new(self.options.tokens, DIAGRAM_FONT).ok();
        }
        let number = self.diagrams + self.failed_diagrams + 1;
        let drawn = match &self.diagram_theme {
            // Each drawing has its own id, so that two in one page do not share marks.
            Some(theme) => diagram::render_as(source, theme, &format!("diagram-{number}")),
            None => Err(lang::exporting::the_diagrams_colours_could_not_be().to_owned()),
        };
        match drawn {
            Ok(drawing) => {
                self.diagrams += 1;
                let svg = drawing.svg.trim();
                // In a page the drawing is an element, not a document of its own.
                let svg = match svg.find("<svg") {
                    Some(at) => &svg[at..],
                    None => svg,
                };
                let _ = writeln!(self.out, "<figure class=\"diagram\">{svg}</figure>");
                self.keep_with_lead();
            }
            Err(reason) => {
                self.failed_diagrams += 1;
                let _ = writeln!(
                    self.out,
                    "<pre><code>{}</code></pre>\n<p class=\"diagram-error\">{}</p>",
                    escape(source.strip_suffix('\n').unwrap_or(source)),
                    escape(&reason)
                );
                self.keep_with_lead();
            }
        }
    }

    fn image(&mut self, address: &str, alt: &str, title: &str) {
        let address = address.trim();
        let title_attribute = if title.is_empty() {
            String::new()
        } else {
            format!(" title=\"{}\"", escape(title))
        };
        // An image already written into the note is carried as it is.
        if address
            .get(..11)
            .is_some_and(|start| start.eq_ignore_ascii_case("data:image/"))
        {
            self.images += 1;
            let _ = write!(
                self.out,
                "<img src=\"{}\" alt=\"{}\"{title_attribute}>",
                escape(address),
                escape(alt)
            );
            return;
        }
        match reading::image_target(self.options.rel, address) {
            ImageTarget::File(rel) if self.file(&rel, address, alt) => {}
            ImageTarget::File(rel) => match self.embedded(&rel) {
                Some(source) => {
                    self.images += 1;
                    let _ = write!(
                        self.out,
                        "<img src=\"{source}\" alt=\"{}\"{title_attribute}>",
                        escape(alt)
                    );
                }
                None => {
                    self.missing_images.push(address.to_owned());
                    self.missing(alt, address);
                }
            },
            ImageTarget::Remote => {
                self.remote_images.push(address.to_owned());
                let shown = if alt.trim().is_empty() { address } else { alt };
                let href = if address.starts_with("//") {
                    format!("https:{address}")
                } else {
                    address.to_owned()
                };
                let _ = write!(
                    self.out,
                    "<a class=\"missing\" href=\"{}\">{}</a>",
                    escape(&href),
                    escape(shown)
                );
            }
            ImageTarget::Other => {
                self.missing_images.push(address.to_owned());
                self.missing(alt, address);
            }
        }
    }

    fn missing(&mut self, alt: &str, address: &str) {
        let shown = if alt.trim().is_empty() { address } else { alt };
        let _ = write!(self.out, "<span class=\"missing\">{}</span>", escape(shown));
    }

    /// Writes a file that is not an ordinary image: its picture, its card, or both. The
    /// file itself does not go with the page. `false` when it is an image, or not there.
    fn file(&mut self, rel: &Path, address: &str, alt: &str) -> bool {
        let shown = attachment::shown(address);
        if shown == Shown::Image {
            return false;
        }
        let Ok(path) = vault::resolve(self.options.root, rel) else {
            return false;
        };
        let Some(about) = std::fs::metadata(&path)
            .ok()
            .filter(|about| about.is_file())
        else {
            return false;
        };
        let preview = match shown {
            Shown::Photo | Shown::Pdf | Shown::Video => self.options.previews.preview(&path),
            Shown::Image | Shown::Card => None,
        };
        let picture = preview.as_ref().map(|preview| {
            format!(
                "<img src=\"data:image/png;base64,{}\" alt=\"{}\">",
                base64(&preview.png),
                escape(alt)
            )
        });
        if shown == Shown::Photo {
            if let Some(picture) = picture {
                self.images += 1;
                self.out.push_str(&picture);
            }
            return preview.is_some();
        }
        let name = rel
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let called = if alt.trim().is_empty() { &name } else { alt };
        let page = picture.map_or(String::new(), |picture| {
            let class = if shown == Shown::Video {
                "page still"
            } else {
                "page"
            };
            format!("<span class=\"{class}\">{picture}</span>")
        });
        let _ = write!(
            self.out,
            "<span class=\"file\">{page}<span class=\"about\">{}<span><b>{}</b><small>{}</small>{FILE_END}",
            attachment::describe(&name).0.svg(),
            escape(called),
            escape(&attachment::detail(
                &name,
                about.len(),
                preview.and_then(|preview| preview.extent)
            )),
        );
        true
    }

    /// The image file at `rel` in the notes folder as an address that carries it.
    fn embedded(&self, rel: &Path) -> Option<String> {
        let path = vault::resolve(self.options.root, rel).ok()?;
        let size = std::fs::metadata(&path).ok()?.len();
        if size > IMAGE_LIMIT {
            return None;
        }
        let bytes = std::fs::read(&path).ok()?;
        let kind = Kind::sniff(&bytes)?;
        if self.options.on_paper
            && kind == Kind::Svg
            && let Some(still) = std::str::from_utf8(&bytes).ok().and_then(flipbook::still)
        {
            return Some(format!(
                "data:{};base64,{}",
                kind.mime(),
                base64(still.as_bytes())
            ));
        }
        Some(format!("data:{};base64,{}", kind.mime(), base64(&bytes)))
    }
}

// ----- Small things --------------------------------------------------------------------------

/// How what [`Writer::file`] writes for a file ends, after its size.
const FILE_END: &str = "</span></span></span>";

/// The card for a video or a page on the web, from the link to it as written, if all that
/// is in the link is its picture. The whole card is the link.
fn clip_card(link: &str, card: &clip::Card) -> Option<String> {
    let (_, inside) = link.strip_suffix("</a>")?.split_once('>')?;
    if !inside.starts_with("<img src=\"data:") || inside.matches('<').count() != 1 {
        return None;
    }
    if !card.is_video {
        return page_card(link, card, Some(inside));
    }
    let href = escape(&card.address);
    let title = alt_in(inside).unwrap_or(&href);
    Some(format!(
        "<a class=\"file\" href=\"{href}\"><span class=\"page still clip\">{inside}{PLAY}</span><span class=\"about\">{}<span><b>{title}</b><small>{}</small></span></span></a>",
        attachment::Sort::Video.svg(),
        escape(&card.detail),
    ))
}

/// The card for a page: its picture on the left, if it has one, and what it says on the
/// right. With no picture its title is the words of the link.
fn page_card(link: &str, card: &clip::Card, picture: Option<&str>) -> Option<String> {
    let (_, inside) = link.strip_suffix("</a>")?.split_once('>')?;
    let detail = escape(&card.detail);
    let title = match picture {
        Some(picture) => alt_in(picture).unwrap_or(&detail),
        None => inside,
    };
    let shot = picture.map_or(String::new(), |picture| {
        format!("<span class=\"shot\">{picture}</span>")
    });
    let says = match card.about.as_str() {
        "" => String::new(),
        about => format!("<span class=\"says\">{}</span>", escape(about)),
    };
    Some(format!(
        "<a class=\"file web\" href=\"{}\">{shot}<span class=\"about\"><b>{title}</b>{says}<small>{detail}</small></span></a>",
        escape(&card.address),
    ))
}

/// The description of an image as written, if it has one.
fn alt_in(image: &str) -> Option<&str> {
    let alt = image.split_once(" alt=\"")?.1.split('"').next()?;
    (!alt.trim().is_empty()).then_some(alt)
}

/// The mark over a picture that plays when it is clicked.
const PLAY: &str = r#"<span class="play"><svg viewBox="0 0 16 16" fill="currentColor" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"><path d="M5.75 4v8l6.5-4Z"/></svg></span>"#;

/// Whether a paragraph, as written, holds files and nothing else.
fn only_files(written: &str) -> bool {
    let Some(mut rest) = written
        .strip_prefix("<p>")
        .and_then(|rest| rest.trim_end().strip_suffix("</p>"))
    else {
        return false;
    };
    let end = format!("</small>{FILE_END}");
    let mut found = false;
    while !rest.trim().is_empty() {
        rest = rest.trim_start();
        let file = rest
            .strip_prefix("<span class=\"file\">")
            .and_then(|rest| rest.split_once(&end));
        // A card that is a link has no other link in it.
        let clip = || {
            rest.strip_prefix("<a class=\"file")
                .and_then(|rest| rest.split_once("</a>"))
        };
        let Some((_, after)) = file.or_else(clip) else {
            return false;
        };
        found = true;
        rest = after;
    }
    found
}

fn callout_of(kind: BlockQuoteKind) -> Callout {
    match kind {
        BlockQuoteKind::Note => Callout::Note,
        BlockQuoteKind::Tip => Callout::Tip,
        BlockQuoteKind::Important => Callout::Important,
        BlockQuoteKind::Warning => Callout::Warning,
        BlockQuoteKind::Caution => Callout::Caution,
    }
}

/// The name of a code block's language, as its own users write it. One that is not in
/// the list is shown as the note wrote it.
fn language_name(written: &str) -> String {
    let name = match written.to_ascii_lowercase().as_str() {
        "rust" | "rs" => "Rust",
        "python" | "py" => "Python",
        "javascript" | "js" => "JavaScript",
        "typescript" | "ts" => "TypeScript",
        "jsx" => "JSX",
        "tsx" => "TSX",
        "bash" | "sh" | "shell" | "zsh" | "console" => "Shell",
        "fish" => "Fish",
        "powershell" | "ps1" => "PowerShell",
        "go" | "golang" => "Go",
        "swift" => "Swift",
        "java" => "Java",
        "kotlin" | "kt" => "Kotlin",
        "ruby" | "rb" => "Ruby",
        "php" => "PHP",
        "c" => "C",
        "cpp" | "c++" => "C++",
        "csharp" | "cs" | "c#" => "C#",
        "html" => "HTML",
        "css" => "CSS",
        "json" => "JSON",
        "yaml" | "yml" => "YAML",
        "toml" => "TOML",
        "xml" => "XML",
        "sql" => "SQL",
        "markdown" | "md" => "Markdown",
        "dockerfile" | "docker" => "Dockerfile",
        "hcl" | "terraform" | "tf" => "Terraform",
        "diff" | "patch" => "Diff",
        "text" | "txt" | "plain" | "plaintext" => "Text",
        _ => return written.to_owned(),
    };
    name.to_owned()
}

/// Text as it is written in a page, between tags or inside an attribute.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// What [`escape`] wrote, as the text it was.
fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

/// A heading's id: its words in lower case with `-` between them, as an address after
/// `#` names it. `Project plan: 2027` is `project-plan-2027`, and `The app's icon` is
/// `the-apps-icon`, as on GitHub.
pub fn slug(text: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in text.trim().chars() {
        if c.is_alphanumeric() {
            if gap && !out.is_empty() {
                out.push('-');
            }
            gap = false;
            out.extend(c.to_lowercase());
        } else if c == '_' {
            gap = false;
            out.push('_');
        } else if !matches!(c, '\'' | '’') {
            gap = true;
        }
    }
    out
}

/// The tags of HTML written in a note that the page keeps, those that lay out or mark
/// text, as GitHub does. None is kept with its attributes as written: the few that are
/// used are written out again. An `<a>` and an `<img>` go by the rules for links and
/// images, and a `<picture>` has been chosen from by then.
const KEPT: [&str; 45] = [
    "a",
    "b",
    "blockquote",
    "br",
    "caption",
    "center",
    "code",
    "dd",
    "del",
    "details",
    "div",
    "dl",
    "dt",
    "em",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "hr",
    "i",
    "img",
    "ins",
    "kbd",
    "li",
    "mark",
    "ol",
    "p",
    "picture",
    "pre",
    "s",
    "small",
    "source",
    "span",
    "strong",
    "sub",
    "summary",
    "sup",
    "table",
    "tbody",
    "td",
    "th",
    "tr",
    "u",
];

/// Lists and the rest of a table, which are kept too.
const KEPT_ALSO: [&str; 3] = ["ul", "thead", "tfoot"];

/// Text between tags in HTML a note wrote: an entity such as `&amp;` stays one.
fn escape_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['&', '>', '"']) {
        out.push_str(&rest[..at]);
        let found = &rest[at..];
        if let Some(after) = found.strip_prefix('&') {
            // The name of an entity, up to and including its `;`.
            let entity = after.find(';').filter(|&end| {
                end > 0
                    && end <= 10
                    && after[..end]
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '#')
            });
            match entity {
                Some(end) => {
                    out.push_str(&found[..end + 2]);
                    rest = &after[end + 1..];
                    continue;
                }
                None => out.push_str("&amp;"),
            }
        } else if found.starts_with('>') {
            out.push_str("&gt;");
        } else {
            out.push_str("&quot;");
        }
        rest = &found[1..];
    }
    out.push_str(rest);
    out
}

/// Bytes as base64, as an address that carries an image holds them.
pub fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(LETTERS[(n >> 18) as usize & 63] as char);
        out.push(LETTERS[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            LETTERS[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            LETTERS[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::images::tests::PNG;
    use crate::theme::Accent;
    use std::fs;

    fn page_in(root: &Path, rel: &str, note: &str, tokens: &ThemeTokens) -> Page {
        html(
            note,
            &Options {
                tokens,
                root,
                rel: Path::new(rel),
                title: "A note",
                changed: None,
                highlighter: &Plain,
                embeds: Embeds::default(),
                previews: &Plain,
                on_paper: false,
            },
        )
    }

    fn page(note: &str) -> Page {
        let folder = tempfile::tempdir().unwrap();
        page_in(
            folder.path(),
            "Note.md",
            note,
            &ThemeTokens::pro_light(Accent::InkBlue),
        )
    }

    /// What is between `<main>` and `</main>`.
    fn body(note: &str) -> String {
        let html = page(note).html;
        let start = html.find("<main>\n").unwrap() + 7;
        let end = html.rfind("</main>").unwrap();
        html[start..end].to_owned()
    }

    #[test]
    fn what_leads_in_to_a_block_is_kept_on_a_page_with_it() {
        // A heading, a short line under it, and the code they introduce.
        let kept = body("Before.\n\n## Code\n\nIn Rust:\n\n```\nlet a = 1;\n```\n\nAfter.\n");
        assert_eq!(
            kept,
            "<p>Before.</p>\n<div class=\"keep\">\n<h2 id=\"code\">Code</h2>\n<p>In Rust:</p>\n\
             <pre><code>let a = 1;</code></pre>\n</div>\n<p>After.</p>\n"
        );
        // A table and a diagram are kept with their heading too.
        let table = body("### Sizes\n\n| a |\n|---|\n| b |\n");
        assert!(table.starts_with("<div class=\"keep\">\n<h3"), "{table}");
        assert!(table.ends_with("</table></div>\n</div>\n"), "{table}");
        let diagram = body("A chart:\n\n```mermaid\nflowchart LR\n  a --> b\n```\n");
        assert!(diagram.starts_with("<div class=\"keep\">\n<p>A chart:</p>\n<figure"));
        assert!(diagram.ends_with("</figure>\n</div>\n"));
        // The print rules are what act on it.
        assert!(
            page("x")
                .html
                .contains("li, .footnotes, .keep { break-inside: avoid; }")
        );
    }

    #[test]
    fn ordinary_text_is_not_held_to_the_block_after_it() {
        // A long paragraph is text, not a lead-in.
        let long = "word ".repeat(80);
        let text = body(&format!("## Heading\n\n{long}\n\n```\ncode\n```\n"));
        assert!(!text.contains("class=\"keep\""), "{text}");
        // Only the last short paragraph leads in.
        let two = body("One.\n\nTwo:\n\n```\ncode\n```\n");
        assert!(
            two.starts_with("<p>One.</p>\n<div class=\"keep\">\n<p>Two:</p>\n<pre>"),
            "{two}"
        );
        // A heading followed by a list, a quote or text is left alone, and nothing is
        // kept across the edge of a list or a quote.
        for note in [
            "## Heading\n\n- one\n- two\n\n```\ncode\n```\n",
            "## Heading\n\n> quoted\n\n```\ncode\n```\n",
            "## Heading\n\nText.\n\nMore text.\n",
            "Short:\n\n---\n\n```\ncode\n```\n",
        ] {
            let written = body(note);
            assert!(!written.contains("class=\"keep\""), "{written}");
        }
        // Inside a list item the pair is kept inside the item.
        let item = body("- Step:\n\n  ```\n  code\n  ```\n\n- Next\n");
        assert!(
            item.contains("<li><div class=\"keep\">\n<p>Step:</p>\n<pre><code>code</code></pre>\n</div>\n</li>"),
            "{item}"
        );
    }

    #[test]
    fn an_image_on_a_line_of_its_own_is_kept_with_its_heading() {
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir_all(folder.path().join("assets")).unwrap();
        fs::write(folder.path().join("assets/a.png"), PNG).unwrap();
        let tokens = ThemeTokens::pro_light(Accent::InkBlue);
        let html = page_in(
            folder.path(),
            "Note.md",
            "## Picture\n\n![A](assets/a.png)\n\nText with ![A](assets/a.png) in it.\n",
            &tokens,
        )
        .html;
        assert_eq!(html.matches("<div class=\"keep\">").count(), 1);
        let at = html
            .find(
                "<div class=\"keep\">\n<h2 id=\"picture\">Picture</h2>\n<p class=\"picture\"><img ",
            )
            .unwrap();
        assert!(html[at..].contains("></p>\n</div>\n<p>Text with <img "));
    }

    #[test]
    fn the_page_stands_alone_and_allows_itself_nothing() {
        let html = page("# Title\n\nText.\n").html;
        assert!(html.starts_with("<!DOCTYPE html>"));
        assert!(html.contains("<meta charset=\"utf-8\">"));
        assert!(html.contains("default-src 'none'; img-src data:; style-src 'unsafe-inline'"));
        assert!(html.contains("<title>A note</title>"));
        // Nothing in it reaches for anything: no script, no link to a style sheet or a
        // font, no address but the ones a note wrote.
        for reaching in [
            "<script", "<link", "@import", "url(", "http://", "https://", "<iframe",
        ] {
            assert!(!html.contains(reaching), "{reaching}");
        }
    }

    #[test]
    fn the_style_sheet_is_the_theme_s_colours_and_the_measure() {
        let light = page("# T\n").html;
        assert!(light.contains("--bg: #ffffff;"));
        assert!(light.contains("--fg: #1c2026;"));
        assert!(light.contains("--keyword: #a32881;"));
        assert!(light.contains("--measure: 640px;"));
        assert!(light.contains("content=\"light\""));
        let folder = tempfile::tempdir().unwrap();
        let dark = page_in(
            folder.path(),
            "N.md",
            "# T\n",
            &ThemeTokens::pro_dark(Accent::InkBlue),
        )
        .html;
        assert!(dark.contains("--bg: #202124;"));
        assert!(dark.contains("--fg: #f1f2f5;"));
        assert!(dark.contains("content=\"dark\""));
        // The accent is the theme's, whichever was chosen.
        let green = ThemeTokens::pro_light(Accent::Forest);
        let page = page_in(folder.path(), "N.md", "# T\n", &green).html;
        assert!(page.contains(&format!("--accent: {};", green.accent)));
    }

    #[test]
    fn headings_paragraphs_and_marks() {
        assert_eq!(
            body(
                "# Project plan: 2027\n\nSome **bold**, *slanted*, ~~gone~~ and `code`.\nSame paragraph.\n\n## Goals\n\n## Goals\n"
            ),
            "<h1 id=\"project-plan-2027\">Project plan: 2027</h1>\n\
             <p>Some <strong>bold</strong>, <em>slanted</em>, <del>gone</del> and <code>code</code>.\nSame paragraph.</p>\n\
             <h2 id=\"goals\">Goals</h2>\n<h2 id=\"goals-1\">Goals</h2>\n"
        );
    }

    #[test]
    fn what_a_note_says_cannot_become_markup() {
        let written = body(
            "A <script>alert(1)</script> & a \"quote\" <img src=x onerror=y>\n\n<div onclick=\"x()\" style=\"x\">block</div>\n\n<iframe src=x></iframe> <a href=\"javascript:x()\">go</a>\n\n`<b>`\n",
        );
        assert!(!written.contains("<script"));
        assert!(!written.contains("<img"));
        assert!(!written.contains("onclick") && !written.contains("onerror"));
        assert!(!written.contains("javascript:") && !written.contains("<iframe"));
        assert!(written.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(written.contains("<div>block</div>"), "{written}");
        assert!(written.contains("<code>&lt;b&gt;</code>"));
    }

    #[test]
    fn a_highlight_is_marked() {
        let written = body("## A ==b==\n\n- [x] ==c **d**== `==e==` x==1 y==2\n");
        assert!(written.contains("A <mark>b</mark></h2>"), "{written}");
        assert!(written.contains("<mark>c <strong>d</strong></mark> <code>==e==</code> x==1 y==2"));
    }

    #[test]
    fn tags_that_only_mark_text_are_kept() {
        let written = body(
            "Press <kbd>⌘</kbd><kbd>S</kbd>, H<sub>2</sub>O, a<br>break, &amp; <!-- hidden --> <KBD class=\"x\">no</KBD>\n",
        );
        assert!(written.contains("<kbd>⌘</kbd><kbd>S</kbd>"));
        assert!(written.contains("H<sub>2</sub>O"));
        assert!(written.contains("a<br>break"));
        assert!(written.contains("&amp;"));
        assert!(!written.contains("hidden"));
        // Its attributes are not.
        assert!(written.contains("<kbd>no</kbd>"), "{written}");
    }

    #[test]
    fn html_that_lays_out_a_note_is_written_as_layout() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("light.png"), PNG).unwrap();
        fs::write(folder.path().join("dark.png"), PNG.repeat(2)).unwrap();
        let note = "<div align=\"center\">\n\n<picture>\n  <source media=\"(prefers-color-scheme: dark)\"\n    srcset=\"dark.png\">\n  <img src=\"light.png\" alt=\"Logo\" width=\"420\">\n</picture>\n\n### See it\n\n<a href=\"https://a.com\"><img src=\"https://a.com/badge.svg\" alt=\"build\"></a> <a href=\"other.md\">Other</a>\n\n</div>\n\nAfter.\n";
        let written = |tokens: &ThemeTokens| {
            let html = page_in(folder.path(), "Note.md", note, tokens).html;
            let start = html.find("<main>\n").unwrap() + 7;
            html[start..html.rfind("</main>").unwrap()].to_owned()
        };
        let light = written(&ThemeTokens::pro_light(Accent::InkBlue));
        assert!(
            light.starts_with("<div style=\"text-align: center\">"),
            "{light}"
        );
        assert!(light.contains(&format!(
            "<img width=\"420\" src=\"data:image/png;base64,{}\" alt=\"Logo\">",
            base64(PNG)
        )));
        assert!(!light.contains("picture") && !light.contains("srcset"));
        // A badge from the web is its words in its link, and a note is its words.
        assert!(
            light.contains("<a href=\"https://a.com\">build</a> Other"),
            "{light}"
        );
        assert!(light.find("</div>").unwrap() < light.find("After.").unwrap());
        let dark = written(&ThemeTokens::pro_dark(Accent::InkBlue));
        assert!(dark.contains(&base64(&PNG.repeat(2))));
    }

    #[test]
    fn html_cannot_close_what_it_did_not_open() {
        let written = body(
            "</div></div>\n\n> <div>\n> quoted\n\n</div>\n\nText <span>open\n\n<p align=\"right\">never closed\n",
        );
        assert_eq!(
            written.matches("<div").count(),
            written.matches("</div>").count(),
            "{written}"
        );
        assert!(written.contains("<span>open</span></p>"), "{written}");
        assert!(written.trim_end().ends_with("</p>"), "{written}");
    }

    #[test]
    fn front_matter_is_not_shown() {
        let written = body("\u{feff}---\ntags: [secret]\n---\n# Title\n");
        assert_eq!(written, "<h1 id=\"title\">Title</h1>\n");
    }

    #[test]
    fn lists_and_tasks() {
        assert_eq!(
            body("- one\n- two\n\n3. three\n4. four\n"),
            "<ul>\n<li>one</li>\n<li>two</li>\n</ul>\n<ol start=\"3\">\n<li>three</li>\n<li>four</li>\n</ol>\n"
        );
        assert_eq!(
            body("- [ ] to do\n- [x] done\n  - inside\n"),
            "<ul>\n<li class=\"task\"><span class=\"box\"></span><span class=\"label\">to do</span></li>\n\
             <li class=\"task done\"><span class=\"box\"></span><span class=\"label\">done</span><ul>\n<li>inside</li>\n</ul>\n</li>\n</ul>\n"
        );
        // Spaced apart, each task's text is a paragraph; it is still one label.
        let spaced = body("- [x] done\n\n- [ ] to do\n");
        assert!(spaced.contains("<li class=\"task done\"><span class=\"box\"></span><span class=\"label\">done</span>\n</li>"));
    }

    #[test]
    fn a_table_keeps_its_alignment() {
        let written = body("| Item | Cost |\n|:-----|-----:|\n| Tea | 3 |\n");
        assert_eq!(
            written,
            "<div class=\"table\"><table>\n<thead><tr><th>Item</th><th style=\"text-align: right\">Cost</th></tr></thead>\n\
             <tbody>\n<tr><td>Tea</td><td style=\"text-align: right\">3</td></tr>\n</tbody></table></div>\n"
        );
    }

    #[test]
    fn links_lead_only_where_a_page_can_follow() {
        let written = body(
            "[site](https://example.com/a?b=1&c=2 \"Example\") <https://example.com> <me@example.com> \
             [note](Other.md) [[Kickoff]] [[Kickoff#Agenda|the agenda]] [[Work/Budget]]\n",
        );
        assert!(
            written.contains(
                "<a href=\"https://example.com/a?b=1&amp;c=2\" title=\"Example\">site</a>"
            )
        );
        assert!(written.contains("<a href=\"https://example.com\">https://example.com</a>"));
        assert!(written.contains("<a href=\"mailto:me@example.com\">me@example.com</a>"));
        // A link to another note is its text: there is no note beside an exported page.
        assert!(written.contains(" note Kickoff the agenda Work/Budget"));
        assert!(!written.contains("Other.md"));
        assert_eq!(written.matches("<a ").count(), 3);
    }

    #[test]
    fn a_link_to_a_heading_goes_to_its_id() {
        let written = body("## Project plan\n\n[up](#Project%20plan) and [again](#project-plan)\n");
        assert!(written.contains("<h2 id=\"project-plan\">"));
        assert!(written.contains("<a href=\"#project-plan\">up</a>"));
        assert!(written.contains("<a href=\"#project-plan\">again</a>"));
    }

    #[test]
    fn code_is_written_as_typed_and_coloured_by_what_the_app_knows() {
        struct Words;
        impl Highlighter for Words {
            fn highlight(&self, language: &str, code: &str) -> Vec<(Range<usize>, Token)> {
                assert_eq!(language, "rust");
                let at = code.find("fn").unwrap();
                let string = code.find("\"<hi>\"").unwrap();
                vec![
                    (at..at + 2, Token::Keyword),
                    (string..string + 6, Token::String),
                    // Not sound: out of order, and past the end. Both are passed over.
                    (0..1, Token::Type),
                    (code.len()..code.len() + 4, Token::Function),
                ]
            }
        }
        let folder = tempfile::tempdir().unwrap();
        let tokens = ThemeTokens::pro_light(Accent::InkBlue);
        let page = html(
            "```rust title=x\nfn main() { print(\"<hi>\"); }\n```\n\n    indented <b>\n",
            &Options {
                tokens: &tokens,
                root: folder.path(),
                rel: Path::new("N.md"),
                title: "T",
                changed: None,
                highlighter: &Words,
                embeds: Embeds::default(),
                previews: &Plain,
                on_paper: false,
            },
        );
        assert!(page.html.contains(
            "<figure class=\"code\"><figcaption>Rust</figcaption>\n<pre><code><span class=\"k\">fn</span> main() { print(<span class=\"s\">&quot;&lt;hi&gt;&quot;</span>); }</code></pre>"
        ));
    }

    #[test]
    fn an_image_in_the_notes_folder_is_carried_in_the_page() {
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir_all(folder.path().join("assets")).unwrap();
        fs::write(folder.path().join("assets/Team chart.png"), PNG).unwrap();
        fs::write(folder.path().join("assets/not.png"), "text").unwrap();
        let tokens = ThemeTokens::pro_light(Accent::InkBlue);
        let page = page_in(
            folder.path(),
            "Work/Note.md",
            "![The *team* chart](../assets/Team%20chart.png \"Chart\") ![gone](../assets/gone.png) \
             ![not one](../assets/not.png) ![out](../../outside.png) ![](../assets/gone2.png)\n",
            &tokens,
        );
        assert_eq!(page.images, 1);
        assert!(page.html.contains(&format!(
            "<img src=\"data:image/png;base64,{}\" alt=\"The team chart\" title=\"Chart\">",
            base64(PNG)
        )));
        assert_eq!(
            page.missing_images,
            [
                "../assets/gone.png",
                "../assets/not.png",
                "../../outside.png",
                "../assets/gone2.png"
            ]
        );
        assert!(page.html.contains("<span class=\"missing\">gone</span>"));
        // With no alternative text, the address is what is shown.
        assert!(
            page.html
                .contains("<span class=\"missing\">../assets/gone2.png</span>")
        );
    }

    #[test]
    fn an_image_on_the_web_is_never_fetched_or_referred_to_as_an_image() {
        let page = page("![A chart](https://example.com/chart.png) ![](//example.com/b.png)\n");
        assert_eq!(page.images, 0);
        assert_eq!(
            page.remote_images,
            ["https://example.com/chart.png", "//example.com/b.png"]
        );
        assert!(!page.html.contains("<img"));
        assert!(
            page.html.contains(
                "<a class=\"missing\" href=\"https://example.com/chart.png\">A chart</a>"
            )
        );
        assert!(page.html.contains(
            "<a class=\"missing\" href=\"https://example.com/b.png\">//example.com/b.png</a>"
        ));
    }

    #[test]
    fn a_diagram_is_drawn_into_the_page() {
        let page = page(
            "# Flow\n\n```mermaid\nflowchart TD\n    a[\"Start\"] --> b[\"End\"]\n```\n\nBetween.\n\n\
             ```mermaid\nflowchart LR\n    c[\"One\"] --> d[\"Two\"]\n```\n\n```mermaid\nthis is not a diagram\n```\n",
        );
        assert_eq!(page.diagrams, 2);
        assert_eq!(page.failed_diagrams, 1);
        assert_eq!(
            page.html.matches("<figure class=\"diagram\"><svg").count(),
            2
        );
        // Each has its own id, and neither is a document inside the page.
        assert!(page.html.contains("id=\"diagram-1\""));
        assert!(page.html.contains("id=\"diagram-2\""));
        assert!(!page.html.contains("<?xml"));
        assert!(page.html.contains("Start") && page.html.contains("Two"));
        // The one that could not be drawn shows its source and why.
        assert!(page.html.contains(
            "<pre><code>this is not a diagram</code></pre>\n<p class=\"diagram-error\">"
        ));
        // Still nothing in the page that runs or reaches out.
        assert!(!page.html.contains("<script"));
    }

    #[test]
    fn footnotes_are_gathered_at_the_end_in_the_order_they_are_cited() {
        let written = body(
            "First[^b] and second[^a].\n\n[^a]: The A note.\n[^b]: The B note.\n\nLast paragraph.\n",
        );
        let notes = written.find("<section class=\"footnotes\">").unwrap();
        assert!(written.find("Last paragraph.").unwrap() < notes);
        assert!(written.contains("First<sup class=\"fn\"><a href=\"#fn-b\">1</a></sup>"));
        let b = written.find("id=\"fn-b\"").unwrap();
        let a = written.find("id=\"fn-a\"").unwrap();
        assert!(notes < b && b < a);
    }

    #[test]
    fn a_callout_is_a_card_with_its_name() {
        let written = body("> [!warning]\n> Mind the *gap*.\n\n> [!NOTE] Title\n");
        assert!(
            written.starts_with("<div class=\"callout warning\">\n<p class=\"title\"><svg "),
            "{written}"
        );
        assert!(written.contains("</svg>Warning</p>\n<p>Mind the <em>gap</em>.</p>\n</div>\n"));
        assert!(!written.contains("http://"));
        // With anything after the marker it is a quotation, as it is on GitHub.
        assert!(written.contains("<blockquote>"), "{written}");
        assert!(page("x").html.contains("--warning-wash: rgba("));
    }

    #[test]
    fn emoji_and_tags_are_shown_as_the_read_view_shows_them() {
        let written = body(
            "Done :white_check_mark: \\:tada: `:tada:` [:rocket: go](https://a.b) <https://a.b/:tada:> #work/home now \\#not\n",
        );
        assert_eq!(
            written,
            "<p>Done ✅ :tada: <code>:tada:</code> <a href=\"https://a.b\">🚀 go</a> \
             <a href=\"https://a.b/:tada:\">https://a.b/:tada:</a> <span class=\"tag\">#work/home</span> now #not</p>\n"
        );
    }

    #[test]
    fn a_long_note_has_its_contents_and_a_line_about_it() {
        let words = "word ".repeat(500);
        let note = format!("# T\n\n{words}\n\n## One\n\n## Two :tada:\n\n## Three & four\n");
        let folder = tempfile::tempdir().unwrap();
        let tokens = ThemeTokens::pro_light(Accent::InkBlue);
        let options = Options {
            tokens: &tokens,
            root: folder.path(),
            rel: Path::new("N.md"),
            title: "T",
            changed: Some(jiff::civil::date(2026, 12, 22)),
            highlighter: &Plain,
            embeds: Embeds::default(),
            previews: &Plain,
            on_paper: false,
        };
        let long = html(&note, &options).html;
        assert!(long.contains("<p class=\"meta\">22 December 2026 \u{b7} 3 minute read</p>"));
        assert!(long.contains("<nav class=\"contents\">"));
        assert!(long.contains("<a href=\"#two-tada\">Two 🎉</a>"));
        assert!(long.contains("<a href=\"#three-four\">Three &amp; four</a>"));
        // A short note has neither, and a daily note does not say its date twice.
        assert!(!page("## One\n\n## Two\n").html.contains("<nav"));
        let daily = Options {
            title: "Tuesday 22 December 2026",
            ..options
        };
        assert!(!html("Short.\n", &daily).html.contains("class=\"meta\""));
    }

    #[test]
    fn a_quotation_a_rule_and_maths() {
        let written = body("> Quoted\n\n---\n\nInline $x^2$ maths for $5 and $10.\n");
        assert!(written.contains("<blockquote>\n<p>Quoted</p>\n</blockquote>"));
        assert!(written.contains("<hr>"));
        assert!(
            written.contains("<p>Inline <span class=\"math\"><svg role=\"img\" aria-label=\"x^2\"")
        );
        assert!(written.contains("currentColor") && written.contains("maths for $5 and $10.</p>"));
        // By itself, three ways of writing it.
        for note in ["$$\nx < y\n$$\n", "$$x < y$$\n", "```math\nx < y\n```\n"] {
            let written = body(note);
            assert!(
                written.starts_with("<p><span class=\"math display\"><svg")
                    && written.contains("aria-label=\"x &lt; y\""),
                "{written}"
            );
        }
        // One that cannot be read is left as it is written.
        assert_eq!(
            body("Bad $\\nosuch$.\n"),
            "<p>Bad <code>$\\nosuch$</code>.</p>\n"
        );
    }

    #[test]
    fn a_file_is_a_card_with_its_name_kind_and_size() {
        struct Drawn;
        impl Previews for Drawn {
            fn preview(&self, _: &Path) -> Option<Preview> {
                Some(Preview {
                    png: b"abc".to_vec(),
                    extent: Some(Extent::Pages(2)),
                })
            }
        }
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("a.pdf"), b"%PDF").unwrap();
        fs::write(folder.path().join("b.zip"), b"PK").unwrap();
        let tokens = ThemeTokens::pro_light(Accent::InkBlue);
        let page = html(
            "![The lease](a.pdf)\n\n![](b.zip)\n\nSee ![](b.zip) here.\n\n![](gone.pdf)\n",
            &Options {
                tokens: &tokens,
                root: folder.path(),
                rel: Path::new("N.md"),
                title: "T",
                changed: None,
                highlighter: &Plain,
                embeds: Embeds::default(),
                previews: &Drawn,
                on_paper: false,
            },
        );
        assert!(
            page.html
                .contains("<span class=\"page\"><img src=\"data:image/png;base64,YWJj\"")
        );
        assert!(
            page.html
                .contains("<b>The lease</b><small>PDF \u{b7} 2 pages \u{b7} 4 bytes</small>")
        );
        assert!(
            page.html
                .contains("<b>b.zip</b><small>ZIP archive \u{b7} 2 bytes</small>")
        );
        // The two on their own are cards; the one in a sentence is not.
        assert_eq!(page.html.matches("<p class=\"files\">").count(), 2);
        assert!(page.html.contains("<p>See <span class=\"file\">"));
        assert_eq!(page.missing_images, ["gone.pdf"]);
    }

    #[test]
    fn a_video_or_a_page_on_the_web_is_a_card_that_is_a_link() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("a.png"), crate::images::tests::PNG).unwrap();
        let tokens = ThemeTokens::pro_light(Accent::InkBlue);
        let page = html(
            "[![Tea & \"cake\"](a.png)](https://youtu.be/jNQXAC9IVRw \"jawed\")\n\n\
             See [![T](a.png)](https://youtu.be/jNQXAC9IVRw) here.\n\n\
             [![Gone](b.png)](https://youtu.be/jNQXAC9IVRw)\n\n\
             [![Badge](a.png)](https://example.com)\n\n\
             [Watch](https://youtu.be/jNQXAC9IVRw)\n\n\
             [![A page](a.png)](https://a.com/x \"a.com \u{b7} It <is>\")\n\n\
             [Words *here*](https://a.com/y \"a.com\")\n\n\
             In [a line](https://a.com/z \"a.com\")\n",
            &Options {
                tokens: &tokens,
                root: folder.path(),
                rel: Path::new("N.md"),
                title: "T",
                changed: None,
                highlighter: &Plain,
                embeds: Embeds::default(),
                previews: &Plain,
                on_paper: false,
            },
        );
        let has = |wanted: &str| assert!(page.html.contains(wanted), "{wanted}\n{}", page.html);
        has(
            "<p class=\"files\"><a class=\"file\" href=\"https://youtu.be/jNQXAC9IVRw\"><span class=\"page still clip\"><img src=\"data:image/png;",
        );
        has("<b>Tea &amp; &quot;cake&quot;</b><small>YouTube \u{b7} jawed</small>");
        // In a sentence it is not a card, and with no picture it is the link it was.
        assert_eq!(page.html.matches("<p class=\"files\">").count(), 3);
        has(
            "<p class=\"files\"><a class=\"file web\" href=\"https://a.com/x\"><span class=\"shot\"><img src=\"data:image/png;",
        );
        has(
            "<b>A page</b><span class=\"says\">It &lt;is&gt;</span><small>a.com</small></span></a>",
        );
        has(
            "<a class=\"file web\" href=\"https://a.com/y\"><span class=\"about\"><b>Words <em>here</em></b><small>a.com</small>",
        );
        has("<p>In <a href=\"https://a.com/z\" title=\"a.com\">a line</a></p>");
        has("<p>See <a class=\"file\"");
        has("<a href=\"https://youtu.be/jNQXAC9IVRw\"><span class=\"missing\">Gone</span></a>");
        has("<a href=\"https://example.com\"><img src=\"data:image/png;");
        has("<a href=\"https://youtu.be/jNQXAC9IVRw\">Watch</a>");
    }

    #[test]
    fn an_animated_drawing_goes_on_paper_as_its_still_picture() {
        let folder = tempfile::tempdir().unwrap();
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\"><style>#a{opacity:0}\
                   @media (prefers-reduced-motion:reduce){#a{opacity:1}}</style></svg>";
        fs::write(folder.path().join("a.svg"), svg).unwrap();
        let tokens = ThemeTokens::pro_light(Accent::InkBlue);
        let page = |on_paper| {
            let options = Options {
                tokens: &tokens,
                root: folder.path(),
                rel: Path::new("Note.md"),
                title: "Note",
                changed: None,
                highlighter: &Plain,
                embeds: Embeds::default(),
                previews: &Plain,
                on_paper,
            };
            html("![a](a.svg)\n", &options).html
        };
        // On a screen the browser plays it, so it goes as it is.
        assert!(page(false).contains(&base64(svg.as_bytes())));
        let still = flipbook::still(svg).unwrap();
        assert!(page(true).contains(&base64(still.as_bytes())));
    }

    #[test]
    fn base64_is_as_the_standard_has_it() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(&[0xff, 0xfe, 0xfd, 0xfc]), "//79/A==");
    }

    #[test]
    fn a_heading_s_id() {
        assert_eq!(slug("Project plan: 2027"), "project-plan-2027");
        assert_eq!(slug("  Café — menu  "), "café-menu");
        assert_eq!(slug("snake_case name"), "snake_case-name");
        assert_eq!(
            slug("A folder's icon, and Sam’s"),
            "a-folders-icon-and-sams"
        );
        assert_eq!(slug("The 'best' of it"), "the-best-of-it");
        assert_eq!(slug("!!!"), "");
    }

    #[test]
    fn a_note_it_shows_is_written_out_in_a_frame() {
        let index = crate::index::Index::of_texts([(
            "B.md",
            "# The plan\n\nSome **words** and [[A]].\n\n> Said\n",
        )]);
        let tokens = ThemeTokens::pro_light(Accent::default());
        let page = html(
            "Before\n\n![[B]]\n\n> A quotation\n",
            &Options {
                tokens: &tokens,
                root: Path::new(""),
                rel: Path::new("A.md"),
                title: "A",
                changed: None,
                highlighter: &Plain,
                embeds: Embeds::new(std::sync::Arc::new(index), Path::new("A.md")),
                previews: &Plain,
                on_paper: false,
            },
        );
        let wanted = "<div class=\"embed\">\n<p>The plan</p>\n<p>Some <strong>words</strong> and A.</p>\n<blockquote>\n<p>Said</p>\n</blockquote>\n</div>\n<blockquote>\n<p>A quotation</p>";
        assert!(page.html.contains(wanted), "{}", page.html);
    }
}
