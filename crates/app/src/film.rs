//! Images that play in a note: a GIF, an animated WebP or PNG, and an SVG that steps from
//! frame to frame, such as a terminal recording (the plan, section 3.27).
//!
//! GPUI plays a GIF by holding every frame in memory as it is on the screen, and by
//! drawing the window again at every refresh of the display. A recording has a hundred
//! frames, each of several megabytes, and may be in the middle of a long note. So here
//! the frames are kept compressed, one is unpacked at a time, and the note is drawn again
//! only when the picture changes.
//!
//! The still picture is what gives an image its size and is what shows until the frames
//! are ready, with Reduce Motion on, and where an image is in a line of text. All the
//! reading and drawing is off the main thread, and nothing is written to the disk.

use std::io::{BufReader, Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use gpui_kit::{
    App, Asset, Context, Image, ImageCacheError, ImageFormat, RenderImage, SvgRenderer, Window,
};
use image::AnimationDecoder;
use image::codecs::png::PngDecoder;
use russmd_core::flipbook::{self, Flipbook};
use russmd_core::images::{self, Kind};

use crate::motion;

/// The largest file read, as GPUI has it.
const MAX_FILE: u64 = 128 * 1024 * 1024;
/// The most a film may come to: in pixels, over all its frames, which is what drawing it
/// costs, and in bytes once compressed, which is what keeping it does. One that is longer
/// is a still.
const MAX_PIXELS: usize = 400_000_000;
const MAX_KEPT: usize = 128 * 1024 * 1024;
/// How many frames of a drawing are drawn at once.
const DRAWN_AT_ONCE: usize = 4;
/// What a frame that asks for less than two hundredths of a second gets, as in a browser.
const SHORTEST: Duration = Duration::from_millis(20);
const INSTEAD: Duration = Duration::from_millis(100);

/// Whether a file is of a kind whose still picture is made here, by its name. A PNG can
/// play too, but its still picture is the one GPUI draws, animated or not.
pub fn has_still(path: &Path) -> bool {
    matches!(kind(path), Some(Kind::Svg | Kind::Gif | Kind::Webp))
}

fn may_play(path: &Path) -> bool {
    has_still(path) || kind(path) == Some(Kind::Png)
}

fn kind(path: &Path) -> Option<Kind> {
    Kind::of_name(&path.to_string_lossy())
}

/// The frame of the image at `path` to draw now, where the note has it at `at`. `None`
/// when it is to be the still picture.
pub fn playing(
    path: &PathBuf,
    at: usize,
    window: &mut Window,
    cx: &mut App,
) -> Option<Arc<RenderImage>> {
    if !may_play(path) || motion::still() {
        return None;
    }
    let film = window.use_asset::<Films>(path, cx)??;
    let player = window.use_keyed_state(("film", at), cx, |_, cx| {
        cx.on_release(|player: &mut Player, cx| player.clear(None, cx))
            .detach();
        Player::default()
    });
    player.update(cx, |player, cx| player.frame(film, window, cx))
}

// ----- Playing -----------------------------------------------------------------------------

/// A film being shown in one place. It is let go when that place is no longer drawn, so
/// an image that is scrolled out of sight stops, and starts again when it comes back.
#[derive(Default)]
struct Player {
    film: Option<Arc<Film>>,
    showing: Option<Arc<RenderImage>>,
    /// The frame to show next, or `None` when a film that plays once is over.
    next: Option<usize>,
    running: bool,
}

impl Player {
    fn frame(
        &mut self,
        film: Arc<Film>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Arc<RenderImage>> {
        if !self
            .film
            .as_ref()
            .is_some_and(|held| Arc::ptr_eq(held, &film))
        {
            self.clear(Some(window), cx);
            self.film = Some(film);
            self.next = Some(0);
        }
        // A window comes back to the front by being drawn again, which starts it again.
        if !self.running && self.next.is_some() && motion::plays_in(window) {
            self.running = true;
            self.run(window, cx);
        }
        self.showing.clone()
    }

    fn run(&self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            let mut due = Instant::now();
            loop {
                let Ok(Some((film, frame))) =
                    this.read_with(cx, |player, _| Some((player.film.clone()?, player.next?)))
                else {
                    break;
                };
                let unpacking = cx.background_executor().spawn({
                    let film = film.clone();
                    async move { film.unpack(frame) }
                });
                let picture = unpacking.await;
                let wait = due.saturating_duration_since(Instant::now());
                cx.background_executor().timer(wait).await;
                let going = this.update_in(cx, |player, window, cx| {
                    // Another film may have taken its place meanwhile.
                    if !player
                        .film
                        .as_ref()
                        .is_some_and(|held| Arc::ptr_eq(held, &film))
                    {
                        return true;
                    }
                    let Some(picture) = picture else {
                        player.next = None;
                        return false;
                    };
                    let before = player.showing.replace(picture);
                    if let Some(before) = before {
                        cx.drop_image(before, Some(window));
                    }
                    player.next = film.after(frame);
                    due = Instant::now() + film.lasts(frame);
                    cx.notify();
                    player.next.is_some() && motion::plays_in(window)
                });
                if !matches!(going, Ok(true)) {
                    break;
                }
            }
            let _ = this.update(cx, |player, _| player.running = false);
        })
        .detach();
    }

    fn clear(&mut self, window: Option<&mut Window>, cx: &mut App) {
        if let Some(picture) = self.showing.take() {
            cx.drop_image(picture, window);
        }
    }
}

// ----- Reading -----------------------------------------------------------------------------

/// The frames of an image that plays, each compressed.
pub struct Film {
    size: (u32, u32),
    frames: Vec<(Vec<u8>, Duration)>,
    loops: bool,
}

impl Film {
    fn lasts(&self, frame: usize) -> Duration {
        let lasts = self
            .frames
            .get(frame)
            .map_or(Duration::ZERO, |(_, lasts)| *lasts);
        if lasts < SHORTEST { INSTEAD } else { lasts }
    }

    fn after(&self, frame: usize) -> Option<usize> {
        if frame + 1 < self.frames.len() {
            Some(frame + 1)
        } else {
            self.loops.then_some(0)
        }
    }

    fn unpack(&self, frame: usize) -> Option<Arc<RenderImage>> {
        let (packed, _) = self.frames.get(frame)?;
        let mut pixels = Vec::with_capacity(self.size.0 as usize * self.size.1 as usize * 4);
        ZlibDecoder::new(packed.as_slice())
            .read_to_end(&mut pixels)
            .ok()?;
        picture(self.size, pixels)
    }
}

/// A picture of pixels that are already in the order GPUI has them.
fn picture((width, height): (u32, u32), pixels: Vec<u8>) -> Option<Arc<RenderImage>> {
    let buffer = image::RgbaImage::from_raw(width, height, pixels)?;
    Some(Arc::new(RenderImage::new([image::Frame::new(buffer)])))
}

fn size(picture: &RenderImage, frame: usize) -> (u32, u32) {
    let size = picture.size(frame);
    let side = |side: i32| u32::try_from(side).unwrap_or(0);
    (side(size.width.into()), side(size.height.into()))
}

fn pack(pixels: &[u8]) -> Option<Vec<u8>> {
    let mut packed = ZlibEncoder::new(Vec::new(), Compression::fast());
    packed.write_all(pixels).ok()?;
    packed.finish().ok()
}

fn read(path: &Path) -> Result<Vec<u8>, ImageCacheError> {
    let problem = |said: String| ImageCacheError::Asset(said.into());
    let about = std::fs::metadata(path)
        .map_err(|error| problem(format!("{} cannot be read: {error}", path.display())))?;
    if !about.is_file() || about.len() > MAX_FILE {
        return Err(problem(format!(
            "{} is not a file, or is larger than an image may be",
            path.display()
        )));
    }
    std::fs::read(path)
        .map_err(|error| problem(format!("{} cannot be read: {error}", path.display())))
}

/// Decodes a file that is not a drawing, by what is in it and not by its name.
fn decode(bytes: Vec<u8>, renderer: SvgRenderer) -> Result<Arc<RenderImage>, ImageCacheError> {
    let format = match Kind::sniff(&bytes) {
        Some(Kind::Gif) => ImageFormat::Gif,
        Some(Kind::Webp) => ImageFormat::Webp,
        Some(Kind::Png) => ImageFormat::Png,
        Some(Kind::Jpeg) => ImageFormat::Jpeg,
        Some(Kind::Bmp) => ImageFormat::Bmp,
        Some(Kind::Tiff) => ImageFormat::Tiff,
        Some(Kind::Ico) => ImageFormat::Ico,
        Some(Kind::Svg) | None => ImageFormat::Svg,
    };
    Image::from_bytes(format, bytes)
        .to_image_data(renderer)
        .map_err(|error| ImageCacheError::Asset(format!("{error:#}").into()))
}

/// The still picture of the image at `path`, no larger than it takes to cover `room`.
/// `None` if there is none to be had. Blocks, so it is called off the main thread.
pub fn small(path: &Path, renderer: SvgRenderer, room: (u32, u32)) -> Option<Arc<RenderImage>> {
    small_of(read(path).ok()?, renderer, room)
}

/// The same, of an image that is not in a file yet.
pub fn small_of(
    bytes: Vec<u8>,
    renderer: SvgRenderer,
    room: (u32, u32),
) -> Option<Arc<RenderImage>> {
    let bytes = match drawing(&bytes).and_then(flipbook::still) {
        Some(still) => still.into_bytes(),
        None => bytes,
    };
    let whole = decode(bytes, renderer).ok()?;
    let (wide, high) = size(&whole, 0);
    let covers = covering((wide, high), room)?;
    if covers == (wide, high) && whole.frame_count() == 1 {
        return Some(whole);
    }
    let pixels = image::RgbaImage::from_raw(wide, high, whole.as_bytes(0)?.to_vec())?;
    let small = image::imageops::thumbnail(&pixels, covers.0, covers.1);
    picture(covers, small.into_raw())
}

/// The size at which a picture just covers `room`, or its own if it is smaller.
fn covering((wide, high): (u32, u32), room: (u32, u32)) -> Option<(u32, u32)> {
    if wide == 0 || high == 0 {
        return None;
    }
    let by = (f64::from(room.0) / f64::from(wide)).max(f64::from(room.1) / f64::from(high));
    if by >= 1. {
        return Some((wide, high));
    }
    let side = |side: u32| ((f64::from(side) * by).round() as u32).max(1);
    Some((side(wide), side(high)))
}

/// The text of a drawing, or `None` when the file is something else.
fn drawing(bytes: &[u8]) -> Option<&str> {
    (Kind::sniff(bytes) == Some(Kind::Svg))
        .then(|| std::str::from_utf8(bytes).ok())
        .flatten()
}

/// An image that may play, as it is when it does not.
pub enum Stills {}

impl Asset for Stills {
    type Source = PathBuf;
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    fn load(path: PathBuf, cx: &mut App) -> impl Future<Output = Self::Output> + Send + 'static {
        let renderer = cx.svg_renderer();
        async move {
            let bytes = read(&path)?;
            let bytes = match drawing(&bytes).and_then(flipbook::still) {
                Some(still) => still.into_bytes(),
                None => bytes,
            };
            let whole = decode(bytes, renderer)?;
            if whole.frame_count() < 2 {
                return Ok(whole);
            }
            // The rest of the frames are not kept as they are: see the top of the file.
            let first = whole.as_bytes(0).map(<[u8]>::to_vec);
            Ok(first
                .and_then(|first| picture(size(&whole, 0), first))
                .unwrap_or(whole))
        }
    }
}

/// The frames of an image that plays. `None` when it does not, or is too long to.
enum Films {}

impl Asset for Films {
    type Source = PathBuf;
    type Output = Option<Arc<Film>>;

    fn load(path: PathBuf, cx: &mut App) -> impl Future<Output = Self::Output> + Send + 'static {
        let renderer = cx.svg_renderer();
        let executor = cx.background_executor().clone();
        async move {
            // Most PNGs do not move, and may be large, so only the start of one is read.
            if kind(&path) == Some(Kind::Png) {
                let file = std::fs::File::open(&path).ok()?;
                if !images::is_animated_png(&mut BufReader::new(file)).ok()? {
                    return None;
                }
                return animated_png(&read(&path).ok()?).map(Arc::new);
            }
            let bytes = read(&path).ok()?;
            let Some(svg) = drawing(&bytes) else {
                return decoded(&*decode(bytes, renderer).ok()?).map(Arc::new);
            };
            let book = Arc::new(Flipbook::read(svg)?);
            let first = draw(&book, 0, &renderer)?;
            let size = first.0;
            if pixels(size, book.count())? > MAX_PIXELS {
                return None;
            }
            // Each takes every fourth frame.
            let drawing: Vec<_> = (0..DRAWN_AT_ONCE)
                .map(|from| {
                    let (book, renderer) = (book.clone(), renderer.clone());
                    executor.spawn(async move {
                        let mut kept = 0;
                        (from..book.count())
                            .step_by(DRAWN_AT_ONCE)
                            .map(|frame| {
                                let (drawn, packed) = draw(&book, frame, &renderer)?;
                                kept += packed.len();
                                (drawn == size && kept <= MAX_KEPT / DRAWN_AT_ONCE)
                                    .then_some((frame, packed))
                            })
                            .collect::<Option<Vec<_>>>()
                    })
                })
                .collect();
            let mut frames = Vec::with_capacity(book.count());
            for some in drawing {
                frames.extend(some.await?);
            }
            frames.sort_by_key(|(frame, _)| *frame);
            Some(Arc::new(Film {
                size,
                frames: frames
                    .into_iter()
                    .map(|(frame, packed)| (packed, book.lasts(frame)))
                    .collect(),
                loops: book.loops(),
            }))
        }
    }
}

fn pixels((width, height): (u32, u32), frames: usize) -> Option<usize> {
    (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(frames)
}

/// One frame of a drawing: its size, and its pixels compressed.
fn draw(book: &Flipbook, frame: usize, renderer: &SvgRenderer) -> Option<((u32, u32), Vec<u8>)> {
    let svg = book.svg(frame)?;
    let drawn = renderer.render_single_frame(svg.as_bytes(), 1.).ok()?;
    Some((size(&drawn, 0), pack(drawn.as_bytes(0)?)?))
}

/// The frames of a GIF or a WebP.
fn decoded(whole: &RenderImage) -> Option<Film> {
    let count = whole.frame_count();
    if pixels(size(whole, 0), count)? > MAX_PIXELS {
        return None;
    }
    film((0..count).map(|frame| {
        Some((
            size(whole, frame),
            pack(whole.as_bytes(frame)?)?,
            Duration::from(whole.delay(frame)),
        ))
    }))
}

/// The frames of an animated PNG, which GPUI does not read. One whose colours are deeper
/// than the decoder can lay over each other stays still.
fn animated_png(bytes: &[u8]) -> Option<Film> {
    let decoder = PngDecoder::new(Cursor::new(bytes)).ok()?.apng().ok()?;
    film(decoder.into_frames().map(|frame| {
        let frame = frame.ok()?;
        let lasts = Duration::from(frame.delay());
        let mut buffer = frame.into_buffer();
        // GPUI has blue first.
        for pixel in buffer.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        Some((buffer.dimensions(), pack(buffer.as_raw())?, lasts))
    }))
}

/// A film of frames that are all one size, each with how long it lasts. It goes round for
/// as long as it is looked at, whatever the file says, as GPUI has a GIF do.
fn film(frames: impl Iterator<Item = Option<((u32, u32), Vec<u8>, Duration)>>) -> Option<Film> {
    let mut film: Option<Film> = None;
    let mut kept = 0;
    for frame in frames {
        let (size, packed, lasts) = frame?;
        kept += packed.len();
        let film = film.get_or_insert_with(|| Film {
            size,
            frames: Vec::new(),
            loops: true,
        });
        film.frames.push((packed, lasts));
        if film.size != size || kept > MAX_KEPT || pixels(size, film.frames.len())? > MAX_PIXELS {
            return None;
        }
    }
    film.filter(|film| film.frames.len() > 1)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const APNG: &[u8] =
        b"\x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\x44\x52\x00\x00\x00\x01\
          \x00\x00\x00\x01\x08\x06\x00\x00\x00\x1f\x15\xc4\x89\x00\x00\x00\x08\x61\x63\x54\
          \x4c\x00\x00\x00\x02\x00\x00\x00\x00\xf3\x8d\x93\x70\x00\x00\x00\x1a\x66\x63\x54\
          \x4c\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\
          \x00\x00\x01\x00\x05\x00\x00\x51\x23\x77\xed\x00\x00\x00\x0d\x49\x44\x41\x54\x78\
          \x9c\x63\xf8\xcf\xc0\xf0\x1f\x00\x05\x00\x01\xff\x89\x99\x3d\x1d\x00\x00\x00\x1a\
          \x66\x63\x54\x4c\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x00\
          \x00\x00\x00\x00\x00\x03\x00\x0a\x00\x00\xbb\xcc\x89\x64\x00\x00\x00\x11\x66\x64\
          \x41\x54\x00\x00\x00\x02\x78\x9c\x63\x60\x60\xf8\xff\x1f\x00\x03\x02\x01\xff\xf5\
          \x7b\xa5\xd7\x00\x00\x00\x00\x49\x45\x4e\x44\xae\x42\x60\x82";

    fn frame(shade: u8, milliseconds: u32) -> image::Frame {
        let buffer = image::RgbaImage::from_pixel(3, 2, image::Rgba([shade, 1, 2, 255]));
        let delay = image::Delay::from_numer_denom_ms(milliseconds, 1);
        image::Frame::from_parts(buffer, 0, 0, delay)
    }

    #[test]
    fn a_small_picture_covers_its_room_and_no_more() {
        assert_eq!(covering((1200, 630), (600, 304)), Some((600, 315)));
        assert_eq!(covering((400, 4000), (600, 304)), Some((400, 4000)));
        assert_eq!(covering((3000, 1000), (600, 300)), Some((900, 300)));
        assert_eq!(covering((0, 10), (600, 304)), None);
    }

    #[test]
    fn a_film_gives_back_each_frame_as_it_was_and_goes_round() {
        let whole = RenderImage::new(vec![frame(10, 250), frame(20, 0), frame(30, 40)]);
        let film = decoded(&whole).unwrap();
        for at in 0..3 {
            let picture = film.unpack(at).unwrap();
            assert_eq!(size(&picture, 0), (3, 2));
            assert_eq!(picture.as_bytes(0), whole.as_bytes(at));
        }
        assert!(film.unpack(3).is_none());
        let lasts: Vec<u128> = (0..3).map(|at| film.lasts(at).as_millis()).collect();
        assert_eq!(lasts, [250, 100, 40]);
        assert_eq!(
            [film.after(0), film.after(1), film.after(2)],
            [Some(1), Some(2), Some(0)]
        );

        let once = Film {
            loops: false,
            ..film
        };
        assert_eq!(once.after(2), None);
    }

    #[test]
    fn a_picture_of_one_frame_is_not_a_film() {
        assert!(decoded(&RenderImage::new(vec![frame(10, 250)])).is_none());
    }

    #[test]
    fn an_animated_png_is_read_with_its_colours_and_times() {
        // Two frames of one pixel, red for 200 ms and then blue for 300, made by Pillow.
        let film = animated_png(APNG).unwrap();
        assert_eq!(film.frames.len(), 2);
        assert_eq!(film.lasts(0), Duration::from_millis(200));
        assert_eq!(film.lasts(1), Duration::from_millis(300));
        let pixel = |at| film.unpack(at).unwrap().as_bytes(0).unwrap().to_vec();
        assert_eq!(pixel(0), [0, 0, 255, 255]);
        assert_eq!(pixel(1), [255, 0, 0, 255]);
        assert!(animated_png(b"not a picture").is_none());
    }

    #[test]
    fn only_the_kinds_that_can_play_are_looked_into() {
        for name in ["a.svg", "a.GIF", "b/a.webp"] {
            assert!(has_still(Path::new(name)), "{name}");
        }
        assert!(may_play(Path::new("a.png")) && !has_still(Path::new("a.png")));
        for name in ["a.jpg", "a.heic", "a.pdf", "svg"] {
            assert!(!may_play(Path::new(name)), "{name}");
        }
    }
}
