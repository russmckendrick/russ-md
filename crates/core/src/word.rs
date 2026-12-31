//! Exporting a note as a Word document (the plan, section 3.40).
//!
//! The document is made from the page that [`crate::export`] writes, and not from the note:
//! by then the links, the notes shown in this one, the callouts, the cards of files and the
//! footnotes are settled, in the same way for every kind of export. `walk` goes through that
//! page and writes each part of it as what Word has for it, so that it can be worked on
//! there: headings are heading styles, a list is a list, a footnote is a footnote and a todo
//! has a box to tick. `package` makes the file, which is a zip of XML.
//!
//! Every colour, font and space that a style can have is in `styles.xml` beside those two,
//! so that changing a style in Word changes the document.
//!
//! - A drawing goes in as a PNG, which every Word reads and every other app that opens these
//!   files too. It is painted by the app, through a [`Drawer`].
//! - The colours are Pro Light's on white, whatever theme the exports are in, as they are for
//!   printing: a page in Word is white.

mod package;
#[cfg(test)]
mod tests;
mod walk;

use jiff::Timestamp;

use crate::colour::Rgb;
use crate::export::{Page, Plain};
use crate::exporting::LeftOut;
use crate::theme::ThemeTokens;

/// What is left clear at each edge of a page, in twentieths of a point: an inch.
const MARGIN: i32 = 1440;

/// What a document is made from, besides the page.
pub struct Options<'a> {
    /// Pro Light, with the user's accent and highlight.
    pub tokens: &'a ThemeTokens,
    pub title: &'a str,
    pub made: Timestamp,
    /// The width and the height of the paper, in points.
    pub paper: (f32, f32),
    pub drawer: &'a dyn Drawer,
}

/// A drawing as a picture: its PNG, and how large the drawing says it is.
pub struct Painted {
    pub png: Vec<u8>,
    pub width: f32,
    pub height: f32,
}

/// Something that paints an SVG drawing. The app does, with what it paints them with in the
/// read view.
pub trait Drawer {
    /// The drawing at `scale` times its size, or smaller, so that neither side is more than
    /// `longest` pixels. `None` when it cannot be read.
    fn paint(&self, svg: &str, scale: f32, longest: u32) -> Option<Painted>;
}

/// No drawings: each shows its description.
impl Drawer for Plain {
    fn paint(&self, _: &str, _: f32, _: u32) -> Option<Painted> {
        None
    }
}

/// The colours of a document.
struct Palette {
    fg: Rgb,
    muted: Rgb,
    secondary: Rgb,
    accent: Rgb,
    /// The lines round a table, a card and a block of code.
    line: Rgb,
    /// Behind the head of a table and a key.
    tint: Rgb,
    code: Rgb,
    highlight: Rgb,
    keyword: Rgb,
    function: Rgb,
    type_: Rgb,
    string: Rgb,
}

impl Palette {
    fn new(tokens: &ThemeTokens) -> Palette {
        let derived = tokens.derived();
        let ink = tokens.highlight_ink();
        Palette {
            fg: tokens.fg,
            muted: tokens.muted,
            secondary: derived.secondary,
            accent: tokens.accent,
            line: tokens.fg.mix(Rgb::WHITE, 0.18),
            tint: tokens.fg.mix(Rgb::WHITE, 0.05),
            code: derived.code_background,
            highlight: ink.rgb.mix(Rgb::WHITE, ink.alpha),
            keyword: tokens.keyword,
            function: tokens.function,
            type_: tokens.type_,
            string: tokens.string,
        }
    }
}

/// A colour as Word writes one: `0068D4`.
fn hex(colour: Rgb) -> String {
    format!("{:02X}{:02X}{:02X}", colour.r, colour.g, colour.b)
}

/// The `.docx` file of the note that `page` was made from, and what could not go into it.
/// Pictures are read and drawings painted, so it is called off the main thread.
pub fn document(page: &Page, options: &Options) -> std::io::Result<(Vec<u8>, LeftOut)> {
    let twips = |points: f32| (points * 20.).round() as i32;
    let paper = (twips(options.paper.0), twips(options.paper.1));
    let palette = Palette::new(options.tokens);
    let room = (paper.0 - 2 * MARGIN, paper.1 - 2 * MARGIN);
    let (contents, lost) = walk::contents(&page.html, &palette, options.drawer, room);
    let mut left_out = LeftOut::of(page);
    left_out.images += lost.images;
    left_out.formulas += lost.formulas;
    let title = crate::emoji::shown(options.title);
    let file = package::pack(&contents, &palette, &title, options.made, paper, MARGIN)?;
    Ok((file, left_out))
}
