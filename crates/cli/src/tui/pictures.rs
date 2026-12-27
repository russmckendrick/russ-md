//! Pictures in a note, in a terminal that can draw them (the plan, section 3.30).
//!
//! It is Kitty's graphics protocol, with its placeholders: a picture is sent once with a
//! number, and is then drawn wherever there are cells that hold a certain character, in the
//! colour that is the number, with marks that say which part of the picture goes there. So a
//! picture is lines of the note as any others are. It scrolls, is cut off at the edge of the
//! page and goes behind a box over it with nothing more done.
//! <https://sw.kovidgoyal.net/kitty/graphics-protocol/#unicode-placeholders>
//!
//! Reading a picture and drawing a diagram are done on a thread of their own ([`draw_all`]).
//! Until one is here the note has its name, as it does in any other terminal.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};
use std::time::SystemTime;

use ratatui::crossterm::terminal;
use ratatui::style::{Color, Style};
use ratatui::text::Span;
use resvg::{tiny_skia, usvg};
use russmd_core::attachment::{self, Shown};
use russmd_core::colour::Rgb;
use russmd_core::diagram::{self, DiagramTheme};
use russmd_core::export::base64;
use russmd_core::images::Kind;
use russmd_core::reading::{self, ImageTarget};
use russmd_core::sketch::{Area, Arrangement, Part, Sketch};
use russmd_core::theme::ThemeTokens;
use russmd_core::{picture, vault};

use super::app::Told;
use crate::print::COLUMN;
use crate::render::{Gallery, Placed};

/// The most lines a picture takes.
const MOST_ROWS: usize = 24;
/// The most pictures that are held. Those of the note that is shown are always.
const MOST_HELD: usize = 48;
/// A cell when the terminal does not say how large it is, in pixels.
const CELL: (u16, u16) = (10, 20);
/// The height of a line of text beside a diagram drawn at its own size, in points.
const LINE: f32 = 18.;
/// How many times its own size a diagram is at the most on its own page.
const LARGEST: f32 = 1.75;
/// The most of a picture that goes in one escape code.
const CHUNK: usize = 4096;
/// The font diagrams are labelled in, as in the app.
const FONT: &str = crate::look::DIAGRAM_FONT;
/// The largest file that is read as an SVG.
const LARGEST_SVG: u64 = 10 * 1024 * 1024;

/// The character that stands for a part of a picture.
const PLACEHOLDER: char = '\u{10eeee}';
/// The marks on it that say which row and column, by number: the first of those that Kitty
/// lists in `rowcolumn-diacritics.txt`.
const NUMBERS: [char; 100] = [
    '\u{0305}', '\u{030d}', '\u{030e}', '\u{0310}', '\u{0312}', '\u{033d}', '\u{033e}', '\u{033f}',
    '\u{0346}', '\u{034a}', '\u{034b}', '\u{034c}', '\u{0350}', '\u{0351}', '\u{0352}', '\u{0357}',
    '\u{035b}', '\u{0363}', '\u{0364}', '\u{0365}', '\u{0366}', '\u{0367}', '\u{0368}', '\u{0369}',
    '\u{036a}', '\u{036b}', '\u{036c}', '\u{036d}', '\u{036e}', '\u{036f}', '\u{0483}', '\u{0484}',
    '\u{0485}', '\u{0486}', '\u{0487}', '\u{0592}', '\u{0593}', '\u{0594}', '\u{0595}', '\u{0597}',
    '\u{0598}', '\u{0599}', '\u{059c}', '\u{059d}', '\u{059e}', '\u{059f}', '\u{05a0}', '\u{05a1}',
    '\u{05a8}', '\u{05a9}', '\u{05ab}', '\u{05ac}', '\u{05af}', '\u{05c4}', '\u{0610}', '\u{0611}',
    '\u{0612}', '\u{0613}', '\u{0614}', '\u{0615}', '\u{0616}', '\u{0617}', '\u{0657}', '\u{0658}',
    '\u{0659}', '\u{065a}', '\u{065b}', '\u{065d}', '\u{065e}', '\u{06d6}', '\u{06d7}', '\u{06d8}',
    '\u{06d9}', '\u{06da}', '\u{06db}', '\u{06dc}', '\u{06df}', '\u{06e0}', '\u{06e1}', '\u{06e2}',
    '\u{06e4}', '\u{06e7}', '\u{06e8}', '\u{06eb}', '\u{06ec}', '\u{0730}', '\u{0732}', '\u{0733}',
    '\u{0735}', '\u{0736}', '\u{073a}', '\u{073d}', '\u{073f}', '\u{0740}', '\u{0741}', '\u{0743}',
    '\u{0745}', '\u{0747}', '\u{0749}', '\u{074a}',
];

/// Whether the terminal draws pictures in this way, as far as it says what it is. Others
/// that know the protocol do not know the placeholders, and would show them as they are, so
/// being asked is not enough.
pub fn can_draw() -> bool {
    can(|name| std::env::var(name).ok())
}

fn can(value: impl Fn(&str) -> Option<String>) -> bool {
    // A program between us and the terminal draws the page itself, and takes the codes out.
    let between = ["TMUX", "STY", "ZELLIJ"];
    if between.iter().any(|name| value(name).is_some()) {
        return false;
    }
    let is = |name, wanted: &[&str]| value(name).is_some_and(|value| wanted.contains(&&*value));
    is("TERM", &["xterm-ghostty", "xterm-kitty"]) || is("TERM_PROGRAM", &["ghostty"])
}

/// How large a cell is, in pixels.
fn cell_now() -> (u16, u16) {
    terminal::window_size()
        .ok()
        .filter(|size| size.columns > 0 && size.rows > 0)
        .map(|size| (size.width / size.columns, size.height / size.rows))
        .filter(|(width, height)| *width > 0 && *height > 0)
        .unwrap_or(CELL)
}

/// What a picture is of.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// A file, by its path in the notes folder.
    File(PathBuf),
    /// A Mermaid diagram, by its source.
    Diagram(String),
    /// The same on its own page, as large as there is room for there, in cells, and with a
    /// part of it marked.
    Board {
        source: String,
        part: Option<Part>,
        room: (usize, usize),
    },
}

/// A picture that is wanted.
pub struct Want {
    key: Key,
    cell: (u16, u16),
    /// The theme a diagram is drawn in.
    tokens: Option<Arc<ThemeTokens>>,
    /// When the file that is held was last changed. One that has not been since is not read
    /// again.
    had: Option<SystemTime>,
}

/// A picture, as PNG, and its size in pixels.
pub struct Picture {
    png: Vec<u8>,
    width: usize,
    height: usize,
}

/// What came of wanting one.
pub struct Came {
    key: Key,
    cell: (u16, u16),
    tokens: Option<Arc<ThemeTokens>>,
    changed: Option<SystemTime>,
    picture: Option<Picture>,
}

struct Held {
    /// `None` until it is here, and for good if there is no picture.
    picture: Option<Picture>,
    changed: Option<SystemTime>,
    id: u32,
    sent: bool,
    placed: Option<(usize, usize)>,
    /// The reading of the folder it was last asked for after.
    scan: u64,
    /// The drawing of a note it was last in.
    used: u64,
}

pub struct Pictures {
    cell: (u16, u16),
    tokens: Option<Arc<ThemeTokens>>,
    held: HashMap<Key, Held>,
    wants: Vec<Want>,
    /// What is to be written to the terminal before the page is.
    codes: Vec<u8>,
    next: u32,
    drawing: u64,
    /// The drawing that is on the page of a diagram, which stays until the next is here.
    board: Option<Key>,
}

impl Pictures {
    pub fn new(tokens: Option<ThemeTokens>) -> Pictures {
        Pictures::with_cell(tokens, cell_now())
    }

    pub fn with_cell(tokens: Option<ThemeTokens>, cell: (u16, u16)) -> Pictures {
        Pictures {
            cell,
            tokens: tokens.map(Arc::new),
            held: HashMap::new(),
            wants: Vec::new(),
            codes: Vec::new(),
            // Numbers of our own, clear of what another program may have left in the terminal.
            next: 0x0010_0000 | (std::process::id() & 0xfff) << 8,
            drawing: 0,
            board: None,
        }
    }

    /// What the note at `note` hangs its pictures from, for one drawing of it.
    pub fn hang<'a>(&'a mut self, note: &'a Path, scan: u64) -> Hung<'a> {
        self.drawing += 1;
        Hung {
            pictures: self,
            note,
            scan,
        }
    }

    pub fn take_wants(&mut self) -> Vec<Want> {
        std::mem::take(&mut self.wants)
    }

    pub fn take_codes(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.codes)
    }

    /// Diagrams are drawn afresh in another theme.
    pub fn restyle(&mut self, tokens: Option<ThemeTokens>) {
        self.tokens = tokens.map(Arc::new);
        self.drop_where(|key, _| !matches!(key, Key::File(_)));
        self.board = None;
    }

    /// The page has been cleared, or is another size. The terminal may have let the pictures
    /// go, so they are sent again as they are drawn.
    pub fn send_again(&mut self) {
        let cell = cell_now();
        if cell != self.cell {
            self.cell = cell;
            self.drop_where(|_, _| true);
        }
        for held in self.held.values_mut() {
            held.sent = false;
            held.placed = None;
        }
    }

    /// Has the terminal let every picture go, as the program should leave it.
    pub fn let_go(&mut self) -> Vec<u8> {
        self.codes.clear();
        for held in self.held.values_mut().filter(|held| held.sent) {
            self.codes.extend(forget(held.id));
            held.sent = false;
            held.placed = None;
        }
        self.take_codes()
    }

    fn drop_where(&mut self, gone: impl Fn(&Key, &Held) -> bool) {
        let codes = &mut self.codes;
        self.held.retain(|key, held| {
            let goes = gone(key, held);
            if goes && held.sent {
                codes.extend(forget(held.id));
            }
            !goes
        });
    }

    /// Takes in a picture. Says whether the note has to be drawn again.
    pub fn came(&mut self, came: Came) -> bool {
        // One that was asked for before the theme or the size of the text was changed.
        let old_theme = !matches!(came.key, Key::File(_)) && came.tokens != self.tokens;
        if came.cell != self.cell || old_theme {
            return false;
        }
        let Some(held) = self.held.get_mut(&came.key) else {
            return false;
        };
        if held.sent {
            self.codes.extend(forget(held.id));
        }
        held.sent = false;
        held.placed = None;
        held.changed = came.changed;
        held.picture = came.picture;
        // Each is large, and there is one for every part and every change.
        let is_board = matches!(came.key, Key::Board { .. });
        let drawing = self.drawing;
        if self.held.len() > MOST_HELD {
            self.drop_where(|_, held| held.used != drawing);
        } else if is_board {
            self.drop_where(|key, held| matches!(key, Key::Board { .. }) && held.used != drawing);
        }
        true
    }

    /// The next diagram that has the page to itself is another one.
    pub fn another_board(&mut self) {
        self.board = None;
    }

    /// The drawing of a diagram on its own page, in `room`. Until the one that is asked for
    /// is here, or if it cannot be drawn, it is the last that was.
    pub fn board(
        &mut self,
        source: &str,
        part: Option<&Part>,
        room: (usize, usize),
    ) -> Option<Placed> {
        self.drawing += 1;
        let room = (room.0.min(NUMBERS.len()), room.1.min(NUMBERS.len()));
        if room.0 == 0 || room.1 == 0 {
            return None;
        }
        let key = Key::Board {
            source: source.to_owned(),
            part: part.cloned(),
            room,
        };
        if !self.held.contains_key(&key) {
            // Those that were asked for before it and are not here yet are not wanted now.
            self.drop_where(|key, held| matches!(key, Key::Board { .. }) && held.picture.is_none());
        }
        let last = self.board.clone().filter(|last| *last != key);
        let placed = self.place(key.clone(), 0, room.0, Some(room.1));
        if placed.is_some() {
            self.board = Some(key);
            return placed;
        }
        let last = last.filter(|last| self.held.contains_key(last))?;
        self.place(last, 0, room.0, Some(room.1))
    }

    fn place(&mut self, key: Key, scan: u64, width: usize, rows: Option<usize>) -> Option<Placed> {
        let (cell, used) = (self.cell, self.drawing);
        let mut want = |key: &Key, had| {
            self.wants.push(Want {
                key: key.clone(),
                cell,
                tokens: self.tokens.clone(),
                had,
            });
        };
        let Some(held) = self.held.get_mut(&key) else {
            want(&key, None);
            let id = self.next;
            self.next += 1;
            self.held.insert(
                key,
                Held {
                    picture: None,
                    changed: None,
                    id,
                    sent: false,
                    placed: None,
                    scan,
                    used,
                },
            );
            return None;
        };
        // A file may have been changed since, which the folder being read again says.
        if held.scan != scan && matches!(key, Key::File(_)) {
            want(&key, held.changed);
        }
        held.scan = scan;
        held.used = used;
        let picture = held.picture.as_ref()?;
        let most = match key {
            Key::Board { .. } => NUMBERS.len(),
            Key::File(_) | Key::Diagram(_) => MOST_ROWS,
        };
        let rows = rows.unwrap_or(most).clamp(1, most);
        let size = fitted((picture.width, picture.height), cell, width, rows);
        if !held.sent {
            self.codes.extend(send(held.id, &picture.png));
            held.sent = true;
        }
        if held.placed != Some(size) {
            self.codes.extend(put(held.id, size, held.placed.is_some()));
            held.placed = Some(size);
        }
        Some(Placed {
            id: held.id,
            columns: size.0,
            rows: size.1,
        })
    }
}

/// The pictures of one note, for one drawing of it.
pub struct Hung<'a> {
    pictures: &'a mut Pictures,
    note: &'a Path,
    scan: u64,
}

impl Gallery for Hung<'_> {
    fn image(&mut self, address: &str, width: usize, rows: Option<usize>) -> Option<Placed> {
        // One on the web is not fetched, as it is not in the app.
        let ImageTarget::File(rel) = reading::image_target(self.note, address) else {
            return None;
        };
        let name = rel.file_name()?.to_string_lossy().into_owned();
        if !matches!(attachment::shown(&name), Shown::Image | Shown::Photo) {
            return None;
        }
        self.pictures.place(Key::File(rel), self.scan, width, rows)
    }

    fn diagram(&mut self, source: &str, width: usize) -> Option<Placed> {
        let key = Key::Diagram(source.to_owned());
        self.pictures.place(key, self.scan, width, None)
    }
}

/// The cells a picture takes: its own size, or as much of that as there is room for.
fn fitted(
    (wide, high): (usize, usize),
    cell: (u16, u16),
    width: usize,
    most: usize,
) -> (usize, usize) {
    let (across, down) = (usize::from(cell.0), usize::from(cell.1));
    let width = width.clamp(1, NUMBERS.len());
    let (room_wide, room_high) = (width * across, most * down);
    // The one that is the tighter fit decides, in whole numbers.
    let (wide, high) = if wide <= room_wide && high <= room_high {
        (wide, high)
    } else if wide * room_high >= high * room_wide {
        (room_wide, high * room_wide / wide)
    } else {
        (wide * room_high / high, room_high)
    };
    (
        wide.div_ceil(across).clamp(1, width),
        high.div_ceil(down).clamp(1, most),
    )
}

/// One row of a picture, as text.
pub fn row_of(placed: Placed, row: usize) -> Span<'static> {
    let number = |at: usize| NUMBERS.get(at).copied().unwrap_or(NUMBERS[0]);
    let mut text = String::with_capacity(placed.columns * 8);
    for column in 0..placed.columns {
        text.extend([PLACEHOLDER, number(row), number(column)]);
    }
    let [_, red, green, blue] = placed.id.to_be_bytes();
    Span::styled(text, Style::new().fg(Color::Rgb(red, green, blue)))
}

// ----- The codes -----------------------------------------------------------------------------

/// Gives the terminal a picture, in parts as the protocol has it.
fn send(id: u32, png: &[u8]) -> Vec<u8> {
    let whole = base64(png);
    let mut codes = Vec::with_capacity(whole.len() + whole.len() / 64 + 64);
    let parts = whole.as_bytes().chunks(CHUNK);
    let last = parts.len().saturating_sub(1);
    for (at, part) in parts.enumerate() {
        let more = u8::from(at < last);
        let head = match at {
            0 => format!("\x1b_Gq=2,a=t,f=100,i={id},m={more};"),
            _ => format!("\x1b_Gq=2,m={more};"),
        };
        codes.extend(head.as_bytes());
        codes.extend(part);
        codes.extend(b"\x1b\\");
    }
    codes
}

/// Says how many cells it is to be drawn across, in place of what was said before.
fn put(id: u32, (columns, rows): (usize, usize), again: bool) -> Vec<u8> {
    let before = if again {
        format!("\x1b_Gq=2,a=d,d=i,i={id}\x1b\\")
    } else {
        String::new()
    };
    format!("{before}\x1b_Gq=2,a=p,U=1,i={id},c={columns},r={rows}\x1b\\").into_bytes()
}

fn forget(id: u32) -> Vec<u8> {
    format!("\x1b_Gq=2,a=d,d=I,i={id}\x1b\\").into_bytes()
}

// ----- Reading and drawing -------------------------------------------------------------------

/// Reads and draws pictures until there is nobody left to want one.
pub fn draw_all(root: &Path, wants: &Receiver<Want>, tell: &Sender<Told>) {
    let mut fonts = None;
    let mut waiting = VecDeque::new();
    loop {
        if waiting.is_empty() {
            waiting.extend(wants.recv());
        }
        waiting.extend(wants.try_iter());
        let is_board = |want: &Want| matches!(want.key, Key::Board { .. });
        let Some(want) = waiting.pop_front() else {
            return;
        };
        // Going down a list of parts asks for one drawing after another.
        if is_board(&want) && waiting.iter().any(is_board) {
            continue;
        }
        let (changed, picture) = match &want.key {
            Key::File(rel) => {
                let path = vault::resolve(root, rel).ok();
                let about = path.as_ref().and_then(|path| std::fs::metadata(path).ok());
                let changed = about.as_ref().and_then(|about| about.modified().ok());
                if want.had.is_some() && want.had == changed {
                    continue;
                }
                let size = about.map_or(0, |about| about.len());
                let picture = path.and_then(|path| read(&path, size, want.cell, &mut fonts));
                (changed, picture)
            }
            Key::Diagram(source) => {
                let theme = want.tokens.as_deref();
                let theme = theme.and_then(|tokens| DiagramTheme::new(tokens, FONT).ok());
                let drawn = theme.and_then(|theme| diagram::render(source, &theme).ok());
                let to = Fit::in_note(want.cell);
                let picture = drawn.and_then(|drawn| paint(&drawn.svg, to, None, &mut fonts));
                (None, picture)
            }
            Key::Board { source, part, room } => {
                let tokens = want.tokens.as_deref();
                let picture = tokens.and_then(|tokens| {
                    let theme = DiagramTheme::new(tokens, FONT).ok()?;
                    let drawn = diagram::render(source, &theme).ok()?;
                    let marked = part.as_ref().and_then(|part| {
                        let places = Arrangement::of(&Sketch::read(source)?, source, &theme);
                        let area = places.ok()?.area(part)?.clone();
                        Some((area, tokens.accent))
                    });
                    let to = Fit::on_page(want.cell, *room);
                    paint(&drawn.svg, to, marked.as_ref(), &mut fonts)
                });
                (None, picture)
            }
        };
        let came = Came {
            key: want.key,
            cell: want.cell,
            tokens: want.tokens,
            changed,
            picture,
        };
        if tell.send(Told::Picture(Box::new(came))).is_err() {
            return;
        }
    }
}

/// The most pixels a picture is ever drawn across and down.
fn room((across, down): (u16, u16)) -> (usize, usize) {
    (COLUMN * usize::from(across), MOST_ROWS * usize::from(down))
}

/// How large a drawing is painted: how much larger than it is, and the pixels it has at the
/// most.
#[derive(Clone, Copy)]
struct Fit {
    scale: f32,
    room: (usize, usize),
}

impl Fit {
    /// With its words as large as those round it.
    fn in_note(cell: (u16, u16)) -> Fit {
        Fit {
            scale: f32::from(cell.1) / LINE,
            room: room(cell),
        }
    }

    /// As large as there is room for on a page of its own, within reason.
    fn on_page(cell: (u16, u16), (columns, rows): (usize, usize)) -> Fit {
        Fit {
            scale: f32::from(cell.1) / LINE * LARGEST,
            room: (columns * usize::from(cell.0), rows * usize::from(cell.1)),
        }
    }
}

type Fonts = Option<Arc<usvg::fontdb::Database>>;

fn read(path: &Path, size: u64, cell: (u16, u16), fonts: &mut Fonts) -> Option<Picture> {
    let named = path.to_string_lossy();
    if Kind::of_name(&named) == Some(Kind::Svg) {
        if size > LARGEST_SVG {
            return None;
        }
        let svg = std::fs::read_to_string(path).ok()?;
        return paint(&svg, Fit::in_note(cell), None, fonts);
    }
    let (wide, high) = room(cell);
    let image = picture::photo(path, i32::try_from(wide.max(high)).ok()?)?;
    let (width, height) = picture::size(&image);
    Some(Picture {
        png: picture::png(&image)?,
        width,
        height,
    })
}

/// Paints an SVG as large as `to` says, or smaller to fit, with an outline in a colour round
/// what is `marked`.
fn paint(svg: &str, to: Fit, marked: Option<&(Area, Rgb)>, fonts: &mut Fonts) -> Option<Picture> {
    // A drawing is the user's or came from anywhere. What goes wrong in it is not to end the
    // thread.
    let painted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let fonts = fonts.get_or_insert_with(|| {
            let mut fonts = usvg::fontdb::Database::new();
            fonts.load_system_fonts();
            Arc::new(fonts)
        });
        let options = usvg::Options {
            fontdb: fonts.clone(),
            font_family: FONT.to_owned(),
            // No other file is read because a drawing names it.
            image_href_resolver: usvg::ImageHrefResolver {
                resolve_data: Box::new(|_, _, _| None),
                resolve_string: Box::new(|_, _| None),
            },
            ..usvg::Options::default()
        };
        let tree = usvg::Tree::from_str(svg, &options).ok()?;
        let (wide, high) = (tree.size().width(), tree.size().height());
        let (room_wide, room_high) = to.room;
        let scale = to
            .scale
            .min(room_wide as f32 / wide)
            .min(room_high as f32 / high);
        let width = ((wide * scale).round() as u32).max(1);
        let height = ((high * scale).round() as u32).max(1);
        let mut page = tiny_skia::Pixmap::new(width, height)?;
        let scaled = tiny_skia::Transform::from_scale(scale, scale);
        resvg::render(&tree, scaled, &mut page.as_mut());
        if let Some((area, colour)) = marked {
            outline(&mut page, area, *colour, scaled);
        }
        Some(Picture {
            png: page.encode_png().ok()?,
            width: width as usize,
            height: height as usize,
        })
    }));
    painted.ok().flatten()
}

/// Marks a part of a diagram as the app does: a box round a box, and a line along a line.
fn outline(page: &mut tiny_skia::Pixmap, area: &Area, colour: Rgb, scaled: tiny_skia::Transform) {
    const OFF: f32 = 4.;
    let mut paint = tiny_skia::Paint {
        anti_alias: true,
        ..tiny_skia::Paint::default()
    };
    let mut stroke = |path: Option<tiny_skia::Path>, width: f32, strength: u8| {
        paint.set_color_rgba8(colour.r, colour.g, colour.b, strength);
        let stroke = tiny_skia::Stroke {
            width,
            line_join: tiny_skia::LineJoin::Round,
            line_cap: tiny_skia::LineCap::Round,
            ..tiny_skia::Stroke::default()
        };
        if let Some(path) = path {
            page.stroke_path(&path, &paint, &stroke, scaled, None);
        }
    };
    let mut line = tiny_skia::PathBuilder::new();
    for (nth, (x, y)) in area.path.iter().enumerate() {
        if nth == 0 {
            line.move_to(*x, *y);
        } else {
            line.line_to(*x, *y);
        }
    }
    stroke(line.finish(), 6., 90);
    for spot in area.boxes.iter().chain(&area.label) {
        let round = tiny_skia::Rect::from_xywh(
            spot.x - OFF,
            spot.y - OFF,
            spot.width + OFF * 2.,
            spot.height + OFF * 2.,
        );
        stroke(round.map(tiny_skia::PathBuilder::from_rect), 2., 255);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use unicode_width::UnicodeWidthStr;

    use super::*;

    #[test]
    fn only_a_terminal_that_is_known_to_draw_them_is_sent_pictures() {
        let can_in = |set: &[(&str, &str)]| {
            can(|name| {
                let found = set.iter().find(|(known, _)| *known == name);
                found.map(|(_, value)| (*value).to_owned())
            })
        };
        assert!(can_in(&[("TERM", "xterm-ghostty")]));
        assert!(can_in(&[
            ("TERM", "xterm-256color"),
            ("TERM_PROGRAM", "ghostty")
        ]));
        assert!(can_in(&[("TERM", "xterm-kitty")]));
        assert!(!can_in(&[("TERM_PROGRAM", "Apple_Terminal")]));
        assert!(!can_in(&[("TERM", "xterm-ghostty"), ("TMUX", "/tmp/tmux")]));
        assert!(!can_in(&[]));
    }

    #[test]
    fn a_picture_keeps_its_shape_in_the_room_there_is() {
        let cell = (10, 20);
        assert_eq!(fitted((200, 100), cell, 88, MOST_ROWS), (20, 5));
        assert_eq!(fitted((1, 1), cell, 88, MOST_ROWS), (1, 1));
        // Too wide, and then too tall.
        assert_eq!(fitted((2000, 400), cell, 50, MOST_ROWS), (50, 5));
        assert_eq!(fitted((480, 960), cell, 88, MOST_ROWS), (24, MOST_ROWS));
        assert_eq!(fitted((9000, 10), cell, 5000, MOST_ROWS), (100, 1));
        assert_eq!(fitted((1600, 900), cell, 28, 4), (15, 4));
    }

    #[test]
    fn a_row_is_as_wide_as_its_cells_and_says_where_it_is() {
        let placed = Placed {
            id: 0x0012_3456,
            columns: 3,
            rows: 2,
        };
        let row = row_of(placed, 1);
        assert_eq!(row.content.width(), 3);
        assert_eq!(row.style.fg, Some(Color::Rgb(0x12, 0x34, 0x56)));
        let second: String = [PLACEHOLDER, NUMBERS[1], NUMBERS[1]].iter().collect();
        assert_eq!(
            row.content.chars().skip(3).take(3).collect::<String>(),
            second
        );
    }

    #[test]
    fn a_picture_is_sent_in_parts_and_the_last_says_so() {
        let codes = String::from_utf8(send(7, &[0; 5000])).unwrap();
        let parts: Vec<&str> = codes
            .split("\x1b\\")
            .filter(|part| !part.is_empty())
            .collect();
        assert_eq!(parts.len(), 2);
        assert!(parts[0].starts_with("\x1b_Gq=2,a=t,f=100,i=7,m=1;"));
        assert!(parts[1].starts_with("\x1b_Gq=2,m=0;"));
        assert!(parts.iter().all(|part| part.len() < CHUNK + 64));
    }

    #[test]
    fn a_drawing_is_painted_and_one_that_is_not_one_is_nothing() {
        let svg = "<svg xmlns='http://www.w3.org/2000/svg' width='90' height='36'><rect width='90' height='36'/></svg>";
        let picture = paint(svg, Fit::in_note((10, 20)), None, &mut None).unwrap();
        assert_eq!((picture.width, picture.height), (100, 40));
        assert!(picture.png.starts_with(b"\x89PNG"));
        assert!(paint("<svg", Fit::in_note((10, 20)), None, &mut None).is_none());
    }
}
