//! Formulas: `$x^2$` in a line of text, and `$$` on the lines round one that stands by
//! itself, in the notation of LaTeX (the plan, section 3.33).
//!
//! `ratex` reads a formula and works out where each part goes, as KaTeX does. The drawing is
//! made here, as an SVG document whose letters are outlines from KaTeX's fonts, which come
//! with the app: the same drawing goes in the app, in a web page and in a PDF, and nothing is
//! fetched. A formula that cannot be read is a reason in words, never a panic.
//!
//! [`at`] says what is a formula and what is a price. It needs none of the drawing, so the
//! editor's colours and the browser's build have it too.

use std::ops::Range;

/// The language that marks a fenced block as a formula, as on GitHub.
pub const MATHS: &str = "math";

/// The size a formula is drawn at against the text round it. KaTeX's letters are small for
/// their size.
pub const SCALE: f32 = 1.1;

/// The formula that begins with the `$` at `start` of `line`, whole, and the notation inside
/// it. "It costs $5 and $10" holds none: the marks sit against what they are round, on the
/// inside, and against no letter or digit on the outside.
pub fn at(line: &str, start: usize) -> Option<(Range<usize>, Range<usize>)> {
    let rest = line.get(start..)?;
    let marks = rest.bytes().take_while(|byte| *byte == b'$').count();
    if !(1..=2).contains(&marks) {
        return None;
    }
    let bytes = line.as_bytes();
    let inside = start + marks;
    let mut place = inside;
    while place < bytes.len() {
        match bytes[place] {
            b'\\' => place += 2,
            b'$' => {
                let closing = bytes[place..]
                    .iter()
                    .take_while(|byte| **byte == b'$')
                    .count();
                if closing == marks {
                    let whole = start..place + marks;
                    return is_formula(line, whole.clone()).then_some((whole, inside..place));
                }
                place += closing;
            }
            _ => place += 1,
        }
    }
    None
}

/// Whether what a parser took for a formula at `range` of `text`, its marks included, is
/// one, by the rule of [`at`].
pub fn is_formula(text: &str, range: Range<usize>) -> bool {
    let (Some(before), Some(whole), Some(after)) = (
        text.get(..range.start),
        text.get(range.clone()),
        text.get(range.end..),
    ) else {
        return false;
    };
    let two = whole.len() >= 4 && whole.starts_with("$$") && whole.ends_with("$$");
    let marks = if two { 2 } else { 1 };
    if whole.len() <= marks * 2 {
        return false;
    }
    let inside = &whole[marks..whole.len() - marks];
    if two {
        return !inside.trim().is_empty();
    }
    !inside.starts_with(char::is_whitespace)
        && !inside.ends_with(char::is_whitespace)
        && !before.ends_with(char::is_alphanumeric)
        && !after.starts_with(char::is_alphanumeric)
}

#[cfg(feature = "maths")]
pub use drawing::{Cache, Drawing, Formula, Ink};

#[cfg(feature = "maths")]
mod drawing {
    use std::collections::HashMap;
    use std::fmt::Write;
    use std::sync::{Arc, Mutex, OnceLock};

    use ratex_font::{FontId, katex_ttf_glyph_char};
    use ratex_layout::{LayoutOptions, layout, to_display_list};
    use ratex_types::color::Color;
    use ratex_types::display_item::{DisplayItem, DisplayList};
    use ratex_types::math_style::MathStyle;
    use ratex_types::path_command::PathCommand;
    use ttf_parser::{Face, OutlineBuilder};

    use crate::colour::Rgb;
    use crate::lang;

    /// What stands for the colour of the text round a formula until it is drawn. No colour
    /// that can be written in one is this.
    const TEXT: Color = Color {
        r: -1.,
        g: -1.,
        b: -1.,
        a: 1.,
    };

    /// The room left round a drawing, in points: some letters lean out of their own width.
    const ROOM: f64 = 2.;

    /// The width of the lines drawn as strokes, against the size of the text.
    const STROKE: f64 = 0.04;

    /// Longer notation than this is not read. Nobody writes one, and a file may hold one.
    const LONGEST: usize = 20_000;

    /// A formula that has been read, with every part in its place.
    #[derive(Clone, Debug)]
    pub struct Formula {
        list: DisplayList,
    }

    /// The colour a formula is drawn in, where it does not say itself.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Ink {
        Colour(Rgb),
        /// The colour of the text round it, for a web page.
        Current,
    }

    /// A formula drawn at a size.
    #[derive(Clone, Debug, PartialEq)]
    pub struct Drawing {
        /// An SVG document.
        pub svg: String,
        /// Its size in points, the room round it included.
        pub width: f32,
        pub height: f32,
        /// How far below its top the line of the text round it runs.
        pub baseline: f32,
    }

    impl Formula {
        /// Reads `notation`. One that is `displayed` stands by itself and is laid out with
        /// more room than one in a line of text.
        pub fn read(notation: &str, displayed: bool) -> Result<Formula, String> {
            if notation.len() > LONGEST {
                return Err(lang::diagrams::the_formula_is_too_long_to().to_owned());
            }
            // Its limits hold for every formula tried, but a note must never take the app
            // down, and this is another's parser at work on what somebody typed.
            std::panic::catch_unwind(|| {
                let nodes =
                    ratex_parser::parse(notation).map_err(|error| said(&error.to_string()))?;
                let style = if displayed {
                    MathStyle::Display
                } else {
                    MathStyle::Text
                };
                let options = LayoutOptions::default().with_style(style).with_color(TEXT);
                let list = to_display_list(&layout(&nodes, &options));
                if list.width <= 0. || !(list.width + list.total_height()).is_finite() {
                    return Err(lang::diagrams::there_is_nothing_to_draw().to_owned());
                }
                Ok(Formula { list })
            })
            .unwrap_or_else(|_| Err(lang::diagrams::the_formula_could_not_be_read().to_owned()))
        }

        /// Draws it for text of `size` points.
        pub fn draw(&self, size: f32, ink: Ink) -> Drawing {
            let em = f64::from(size);
            let width = self.list.width * em + ROOM * 2.;
            let height = self.list.total_height() * em + ROOM * 2.;
            let mut svg = String::new();
            let _ = write!(
                svg,
                "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" \
                 width=\"{w}\" height=\"{h}\">",
                w = number(width),
                h = number(height),
            );
            for item in &self.list.items {
                draw(item, em, ink, &mut svg);
            }
            svg.push_str("</svg>");
            Drawing {
                svg,
                width: width as f32,
                height: height as f32,
                baseline: (self.list.height * em + ROOM) as f32,
            }
        }
    }

    /// What the parser said, for the user: its own name for the error and the place are left
    /// out.
    fn said(error: &str) -> String {
        let error = error.strip_prefix("ParseError").unwrap_or(error);
        let error = match error.strip_prefix(" at position ") {
            Some(rest) => rest.trim_start_matches(|c: char| c.is_ascii_digit()),
            None => error,
        };
        error.trim_start_matches(':').trim().to_owned()
    }

    /// To a thousandth, which is less than any screen or printer shows.
    fn number(value: f64) -> f64 {
        (value * 1000.).round() / 1000.
    }

    /// `name="colour"`, and how solid it is if that is not wholly.
    fn paint(name: &str, colour: &Color, ink: Ink) -> String {
        let written = if *colour == TEXT {
            match ink {
                Ink::Colour(colour) => colour.to_string(),
                Ink::Current => "currentColor".to_owned(),
            }
        } else {
            let byte = |part: f32| (part.clamp(0., 1.) * 255.).round() as u8;
            let (r, g, b) = (byte(colour.r), byte(colour.g), byte(colour.b));
            format!("#{r:02x}{g:02x}{b:02x}")
        };
        let mut paint = format!(" {name}=\"{written}\"");
        if colour.a < 1. {
            let _ = write!(paint, " {name}-opacity=\"{}\"", colour.a.max(0.));
        }
        paint
    }

    fn draw(item: &DisplayItem, em: f64, ink: Ink, svg: &mut String) {
        let place = |x: f64, y: f64| (x * em + ROOM, y * em + ROOM);
        let _ = match item {
            DisplayItem::GlyphPath {
                x,
                y,
                scale,
                font,
                char_code,
                color,
            } => {
                let (x, y) = place(*x, *y);
                glyph((x, y), scale * em, font, *char_code, color, ink, svg);
                Ok(())
            }
            DisplayItem::Line {
                x,
                y,
                width,
                thickness,
                color,
                dashed,
            } => {
                let (x, y) = place(*x, *y);
                let thick = thickness * em;
                if *dashed {
                    write!(
                        svg,
                        "<path d=\"M{} {}h{}\" fill=\"none\"{} stroke-width=\"{}\" \
                         stroke-dasharray=\"{}\"/>",
                        number(x),
                        number(y),
                        number(width * em),
                        paint("stroke", color, ink),
                        number(thick),
                        number(thick * 3.),
                    )
                } else {
                    rect((x, y - thick / 2.), (width * em, thick), color, ink, svg)
                }
            }
            DisplayItem::Rect {
                x,
                y,
                width,
                height,
                color,
            } => rect(place(*x, *y), (width * em, height * em), color, ink, svg),
            DisplayItem::Path {
                x,
                y,
                commands,
                fill,
                color,
            } => {
                let path = outline(commands, place(*x, *y), em);
                if *fill {
                    let paint = paint("fill", color, ink);
                    write!(svg, "<path d=\"{path}\"{paint}/>")
                } else {
                    write!(
                        svg,
                        "<path d=\"{path}\" fill=\"none\"{} stroke-width=\"{}\" \
                         stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
                        paint("stroke", color, ink),
                        number(STROKE * em),
                    )
                }
            }
        };
    }

    fn rect(
        (x, y): (f64, f64),
        (width, height): (f64, f64),
        colour: &Color,
        ink: Ink,
        svg: &mut String,
    ) -> std::fmt::Result {
        write!(
            svg,
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{}/>",
            number(x),
            number(y),
            number(width),
            number(height),
            paint("fill", colour, ink),
        )
    }

    fn outline(commands: &[PathCommand], (left, top): (f64, f64), em: f64) -> String {
        let mut path = String::new();
        let at = |x: &f64, y: &f64| format!("{} {}", number(left + x * em), number(top + y * em));
        for command in commands {
            let _ = match command {
                PathCommand::MoveTo { x, y } => write!(path, "M{}", at(x, y)),
                PathCommand::LineTo { x, y } => write!(path, "L{}", at(x, y)),
                PathCommand::QuadTo { x1, y1, x, y } => {
                    write!(path, "Q{} {}", at(x1, y1), at(x, y))
                }
                PathCommand::CubicTo {
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                } => write!(path, "C{} {} {}", at(x1, y1), at(x2, y2), at(x, y)),
                PathCommand::Close => write!(path, "Z"),
            };
        }
        path
    }

    /// A letter's outline, put in its place and written as a path.
    struct Letter {
        path: String,
        x: f64,
        y: f64,
        scale: f64,
    }

    impl Letter {
        fn at(&self, x: f32, y: f32) -> String {
            let x = self.x + f64::from(x) * self.scale;
            let y = self.y - f64::from(y) * self.scale;
            format!("{} {}", number(x), number(y))
        }
    }

    impl OutlineBuilder for Letter {
        fn move_to(&mut self, x: f32, y: f32) {
            let _ = write!(self.path, "M{}", self.at(x, y));
        }

        fn line_to(&mut self, x: f32, y: f32) {
            let _ = write!(self.path, "L{}", self.at(x, y));
        }

        fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
            let _ = write!(self.path, "Q{} {}", self.at(x1, y1), self.at(x, y));
        }

        fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
            let (one, two, end) = (self.at(x1, y1), self.at(x2, y2), self.at(x, y));
            let _ = write!(self.path, "C{one} {two} {end}");
        }

        fn close(&mut self) {
            self.path.push('Z');
        }
    }

    fn glyph(
        (x, y): (f64, f64),
        size: f64,
        font: &str,
        code: u32,
        colour: &Color,
        ink: Ink,
        svg: &mut String,
    ) {
        let id = FontId::parse(font).unwrap_or(FontId::MainRegular);
        let character = katex_ttf_glyph_char(id, code);
        let paint = paint("fill", colour, ink);
        let drawn = face(id.as_str()).and_then(|face| {
            let glyph = face.glyph_index(character)?;
            let mut letter = Letter {
                path: String::new(),
                x,
                y,
                scale: size / f64::from(face.units_per_em()),
            };
            // A space has no outline, and nothing to draw.
            face.outline_glyph(glyph, &mut letter);
            Some(letter.path)
        });
        match drawn {
            Some(path) if path.is_empty() => {}
            Some(path) => {
                let _ = write!(svg, "<path d=\"{path}\"{paint}/>");
            }
            // KaTeX's fonts have the letters of mathematics. Others, as in `\text{café}`, are
            // left to the fonts of whatever shows the drawing.
            None if !character.is_control() => {
                let character = match character {
                    '&' => "&amp;".to_owned(),
                    '<' => "&lt;".to_owned(),
                    '>' => "&gt;".to_owned(),
                    other => other.to_string(),
                };
                let _ = write!(
                    svg,
                    "<text x=\"{}\" y=\"{}\" font-family=\"Times New Roman, serif\" \
                     font-size=\"{}\"{paint}>{character}</text>",
                    number(x),
                    number(y),
                    number(size),
                );
            }
            None => {}
        }
    }

    /// One of KaTeX's fonts, read the first time it is needed.
    fn face(name: &'static str) -> Option<Face<'static>> {
        type Faces = Mutex<HashMap<&'static str, Option<Face<'static>>>>;
        static FACES: OnceLock<Faces> = OnceLock::new();
        let mut faces = FACES
            .get_or_init(Faces::default)
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        faces
            .entry(name)
            .or_insert_with(
                || match ratex_katex_fonts::ttf_bytes(&format!("KaTeX_{name}.ttf"))? {
                    std::borrow::Cow::Borrowed(bytes) => Face::parse(bytes, 0).ok(),
                    std::borrow::Cow::Owned(_) => None,
                },
            )
            .clone()
    }

    /// What was read for each formula, and whether it was read as one by itself.
    type Read = HashMap<(String, bool), Arc<Result<Formula, String>>>;

    /// The formulas read so far. Shared between threads.
    #[derive(Default)]
    pub struct Cache {
        read: Mutex<Read>,
    }

    /// More formulas than this and the cache starts again, as the diagrams' does.
    const CACHE_LIMIT: usize = 1024;

    impl Cache {
        /// [`Formula::read`], done once for each formula.
        pub fn get(&self, notation: &str, displayed: bool) -> Arc<Result<Formula, String>> {
            let key = (notation.to_owned(), displayed);
            if let Some(read) = self.lock().get(&key) {
                return read.clone();
            }
            let formula = Arc::new(Formula::read(notation, displayed));
            let mut cache = self.lock();
            if cache.len() >= CACHE_LIMIT {
                cache.clear();
            }
            cache.insert(key, formula.clone());
            formula
        }

        fn lock(&self) -> std::sync::MutexGuard<'_, Read> {
            self.read
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn found(line: &str) -> Vec<&str> {
        let mut found = Vec::new();
        let mut place = 0;
        while let Some(next) = line[place..].find('$') {
            let start = place + next;
            match at(line, start) {
                Some((whole, inside)) => {
                    found.push(&line[inside]);
                    place = whole.end;
                }
                None => place = start + 1,
            }
        }
        found
    }

    #[test]
    fn a_formula_is_told_from_a_price() {
        assert_eq!(found("So $x^2$, and ($y$)."), ["x^2", "y"]);
        assert_eq!(found("$$x$$ and $a\\$b$"), ["x", "a\\$b"]);
        for prose in [
            "It costs $5 and $10",
            "$5-$10",
            "US$5 or A$6",
            "from $HOME/$USER",
            "$ x $",
            "a $ sign",
            "$$",
            "$$$$",
            "$",
            "$x",
        ] {
            assert!(found(prose).is_empty(), "{prose}");
        }
    }

    #[cfg(feature = "maths")]
    mod drawn {
        use super::super::*;
        use crate::colour::Rgb;

        const INK: Ink = Ink::Colour(Rgb::hex(0x123456));

        #[test]
        fn the_common_ones_draw() {
            for notation in [
                "x^2",
                r"e^{i\pi} + 1 = 0",
                r"\frac{-b \pm \sqrt{b^2 - 4ac}}{2a}",
                r"\int_0^\infty e^{-x^2}\,dx",
                r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}",
                r"\begin{aligned} f(x) &= (x+1)^2 \\ &= x^2 + 2x + 1 \end{aligned}",
                r"\sum_{n=1}^{\infty} \frac{1}{n^2}",
                r"\text{if } x \in \mathbb{R}, \mathcal{L}",
                r"\ce{H2O}",
            ] {
                let formula = Formula::read(notation, true).expect(notation);
                let drawing = formula.draw(16., INK);
                assert!(drawing.width > 8. && drawing.height > 8., "{notation}");
                assert!(drawing.baseline > 0. && drawing.baseline < drawing.height);
                assert!(drawing.svg.contains("#123456"), "{notation}");
                assert!(!drawing.svg.contains("NaN") && !drawing.svg.contains("<text"));
            }
        }

        #[test]
        fn it_is_the_size_and_the_colour_it_is_asked_for() {
            let formula = Formula::read(r"x + \color{red}{y}", false).unwrap();
            let (small, large) = (formula.draw(16., INK), formula.draw(32., Ink::Current));
            // The room round it does not grow with it.
            assert!((large.width - 4. - (small.width - 4.) * 2.).abs() < 0.01);
            assert!(large.svg.contains("currentColor") && !large.svg.contains("#123456"));
            assert!(large.svg.contains("#ff0000") || large.svg.contains("#f00"));
        }

        #[test]
        fn a_sum_stands_taller_by_itself_than_in_a_line() {
            let notation = r"\sum_{n=1}^{9} n";
            let alone = Formula::read(notation, true).unwrap().draw(16., INK);
            let within = Formula::read(notation, false).unwrap().draw(16., INK);
            assert!(alone.height > within.height);
        }

        #[test]
        fn a_letter_the_fonts_lack_is_left_to_the_system() {
            let formula = Formula::read(r"\text{Ж}", false).unwrap();
            assert!(formula.draw(16., INK).svg.contains(">Ж</text>"));
        }

        #[test]
        fn what_cannot_be_read_is_said_and_never_panics() {
            let reason = |notation: &str| Formula::read(notation, true).err();
            assert_eq!(
                reason(r"\nosuch").as_deref(),
                Some(r"Undefined control sequence: \nosuch")
            );
            for notation in [
                r"\frac{1}".to_owned(),
                String::new(),
                "{".repeat(9_000) + &"}".repeat(9_000),
                r"\frac{1}{".repeat(1_000) + "1" + &"}".repeat(1_000),
                r"\def\a{\a\a}\a".to_owned(),
                "x".repeat(20_001),
            ] {
                let said = reason(&notation).expect("it should not draw");
                assert!(!said.is_empty() && !said.contains("ParseError"), "{said}");
            }
        }

        #[test]
        fn the_cache_reads_once() {
            let cache = Cache::default();
            let first = cache.get("x", false);
            assert!(std::sync::Arc::ptr_eq(&first, &cache.get("x", false)));
            assert!(!std::sync::Arc::ptr_eq(&first, &cache.get("x", true)));
        }
    }
}
