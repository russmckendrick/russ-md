//! The read view's parts: how the rendered note is styled, and the blocks it draws itself.
//!
//! The view is GPUI Kit's `TextView` (the plan, section 5.2). This module gives it the
//! design's type scale and colours (the design document, sections 6.2 and 7.5 to 7.7), and
//! plugins for what the Kit does not draw as the design asks:
//!
//! - a Mermaid code block becomes its diagram, or its source with the error beneath;
//! - a formula is drawn, in a line of text or by itself;
//! - an image alone in its paragraph is drawn with Save in its corner;
//! - a second-level heading is followed by a hairline that fills the rest of its line;
//! - the marker `core` puts after the note becomes the space below it;
//! - a tag is drawn as a chip (decision 31).
//!
//! A callout, `> [!NOTE]`, is a card the Kit fills with the quotation's own blocks.
//!
//! The inline editing style draws its blocks with the same style and the same plugins
//! (`workspace/inline.rs`), so what is drawn here is drawn there, and the buttons in the
//! corner of a code block, a diagram and an image are made here for both.
//!
//! The workspace owns the view's state and what a click does; see `workspace/reading.rs`.

use russmd_core::lang;
use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use std::panic::Location;

use gpui_kit::{
    AnyElement, App, AvailableSpace, Bounds, Div, Element, ElementId, FontStyle, FontWeight,
    Global, GlobalElementId, HighlightStyle, Hsla, Image, ImageCacheError, ImageFormat,
    ImageSource, ImgResourceLoader, InspectorElementId, InteractiveElement, InteractiveText,
    IntoElement, LayoutId, MouseButton, ObjectFit, ParentElement, PathBuilder, Pixels, RenderImage,
    Resource, Role, SharedString, SharedUri, Stateful, StatefulInteractiveElement,
    StrikethroughStyle, Style, StyleRefinement, Styled, StyledImage, StyledText, TextAlign, Window,
    base::text::{
        InlineElement, InlineRenderContext, MarkdownExtensions, MarkdownNode, MarkdownParseContext,
        MarkdownPlugin, TextViewStyle, markdown_ast::Node,
    },
    canvas, div, img, point,
    prelude::FluentBuilder,
    px, relative, rems, size, svg,
};
use russmd_core::attachment::{self, Shown, shown};
use russmd_core::callout::Callout;
use russmd_core::clip;
use russmd_core::diagram::{Cache, DiagramTheme};
use russmd_core::embed::EMBED;
use russmd_core::front_matter::{self, Field, Value};
use russmd_core::marker;
use russmd_core::maths::{self, Formula, Ink, MATHS};
use russmd_core::reading::{self, END_OF_NOTE, FIELDS, ImageTarget, MERMAID, TAG_SCHEME};
use russmd_core::theme::ThemeTokens;

use crate::actions::{
    CopyCode, EditCode, EnlargeDiagram, OpenClip, OpenFile, OpenLink, SaveCard, SaveDiagram,
    SaveImage, ShowKeptLink,
};
use crate::assets::{Icon, callout_icon, file_icon};
use crate::film::{self, Stills};
use crate::keeping::Kept;
use crate::preview::Looks;
use crate::theme::{MONO, NoteType, Palette, SANS};

/// The space below the last line of a note: 60, less the gap the last block leaves.
const SPACE_BELOW: f32 = 54.;
/// The gap between blocks, which the design gives as 6 above and below a paragraph.
const BLOCK_GAP: f32 = 6.;
/// The height of the first blank line after a block, which is what separates it from the
/// next. Any more blank lines are each as tall as a line of text.
const SEPARATOR: f32 = 4.;
/// The space above and below a callout, besides the gap every block has.
const CALLOUT_AROUND: f32 = 4.;

/// The two views share column insets, type and rhythm, including the style
/// in force when the Kit measures list markers and table cells.
pub const PAGE_TOP: f32 = 30.;
pub const PAGE_SIDE: f32 = 48.;
pub const CODE_SIDE: f32 = 16.;
pub const BODY_LEADING: f32 = 1.72;
const SECTION_SIZE: f32 = 20.;
const SECTION_LEADING: f32 = 1.3;
const SECTION_TOP: f32 = 26. - BLOCK_GAP;

pub fn body<T: Styled>(view: T, note_type: &NoteType) -> T {
    view.font_family(note_type.family)
        .text_size(px(note_type.size))
        .line_height(relative(BODY_LEADING))
}

/// The Kit centres the checkbox on the first text row and leaves half a rem
/// after it. Use the same rectangle for the tick and pointer hit testing.
pub fn task_box(row: Bounds<Pixels>, rem: Pixels) -> Bounds<Pixels> {
    let side = rem * 0.9375;
    Bounds::new(
        point(
            row.left() - rem * 0.5 - side,
            row.top() + (row.size.height - side) / 2.,
        ),
        size(side, side),
    )
}

/// The space below the last block of a note, which both views leave (the design
/// document, section 6.2).
pub const END_SPACE: f32 = BLOCK_GAP + SPACE_BELOW;
/// The clear space `merman` leaves round a diagram inside its own picture.
const DIAGRAM_INSET: f32 = 8.;
/// The font diagrams are labelled in. Diagrams are painted from SVG by `resvg`, which
/// finds fonts by family name and does not know the system font's private name.
const DIAGRAM_FONT: &str = "Helvetica Neue";

// ----- The buttons in a block's corner ----------------------------------------------------

/// How far a corner button sits from the top and the right of its block.
pub const CORNER_INSET: f32 = 8.;
/// The padding above the first line of a code block (the design document, section 7.6).
pub const CODE_PADDING: f32 = 14.;
/// How long Copy says Copied.
pub const COPIED_FOR: Duration = Duration::from_millis(1500);

/// The code Copy was last pressed for, for as long as its button says Copied.
#[derive(Default)]
pub struct Copied(pub Option<SharedString>);

impl Global for Copied {}

/// The height of a drawn code block's title bar, and how far below the block's top its
/// code begins.
pub const CODE_BAR: f32 = 30.;
pub const CODE_TOP: f32 = CODE_BAR + 12.;

/// The title bar of a drawn code block (the design document, section 7.6): the name of
/// its language, where the fence gives one, on the left, and Copy and Edit on the right,
/// over a hairline. The read view and the inline style both draw this, as wide as what
/// it is put in.
pub fn code_bar(lang: Option<SharedString>, code: SharedString, edit: EditCode, cx: &App) -> Div {
    let palette = Palette::global(cx);
    div()
        .h(px(CODE_BAR))
        .flex()
        .items_center()
        .pl(px(16.))
        .pr(px(8.))
        .border_b_1()
        .border_color(palette.hairline)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .font_family(SANS)
                .text_size(px(12.5))
                .line_height(px(18.))
                .text_color(palette.muted)
                .children(lang.filter(|lang| !lang.is_empty())),
        )
        .child(copy_button(code, cx))
        .child(
            bar_button(
                "edit-code",
                lang::reading::edit_code(),
                lang::common::edit(),
                palette,
            )
            .on_click(move |_, window, cx| {
                window.dispatch_action(Box::new(edit.clone()), cx);
            }),
        )
}

/// The title bar for the read view, where the Kit sets what it is given 8 in from the
/// top right corner of the code block and as wide as its content asks to be. A line of
/// no height asks for all the room there is, which is from the block's left edge, and
/// the bar is drawn back out to the block's top and right edges from there.
pub fn code_bar_in_corner(
    lang: Option<SharedString>,
    code: SharedString,
    edit: EditCode,
    cx: &App,
) -> Div {
    let inset = px(CORNER_INSET);
    div()
        .child(Fill)
        .child(code_bar(lang, code, edit, cx).mt(-inset).mr(-inset))
}

/// Nothing, as wide as the room it is offered.
struct Fill;

impl Element for Fill {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let layout = window.request_measured_layout(Style::default(), |known, available, _, _| {
            let width = known.width.unwrap_or(match available.width {
                AvailableSpace::Definite(width) => width,
                _ => px(0.),
            });
            size(width, px(0.))
        });
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Window,
        _: &mut App,
    ) -> Self::PrepaintState {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        _: &mut Window,
        _: &mut App,
    ) {
    }
}

/// Copy. It says Copied for a moment after it is pressed.
fn copy_button(code: SharedString, cx: &App) -> Stateful<Div> {
    let copied = cx
        .try_global::<Copied>()
        .is_some_and(|copied| copied.0.as_ref() == Some(&code));
    let label = if copied {
        lang::common::copied()
    } else {
        lang::common::copy()
    };
    bar_button(
        "copy-code",
        lang::reading::copy_code(),
        label,
        Palette::global(cx),
    )
    .on_click(move |_, window, cx| {
        window.dispatch_action(Box::new(CopyCode { code: code.clone() }), cx);
    })
}

/// A button in a code block's title bar.
fn bar_button(
    id: &'static str,
    name: &'static str,
    label: &'static str,
    palette: &Palette,
) -> Stateful<Div> {
    let (fg, hover) = (palette.fg, palette.hover);
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(name)
        .flex_none()
        .px(px(8.))
        .py(px(2.))
        .rounded(px(6.))
        .font_family(SANS)
        .text_size(px(12.5))
        .line_height(px(18.))
        .text_color(palette.secondary)
        .cursor_pointer()
        .hover(move |button| button.bg(hover).text_color(fg))
        .child(label)
        // The press is the button's alone: it selects nothing and moves no caret.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

/// Save, which comes up in the corner of a diagram or an image while the pointer is over
/// it (the design document, section 7.7): the sheet's colour with the find bar's edge
/// and shadow. `group` is the name the block gave itself for the pointer.
fn save_button(id: impl Into<ElementId>, group: &SharedString, palette: &Palette) -> Stateful<Div> {
    let (fg, hover) = (palette.fg, palette.hover);
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(lang::common::save())
        .absolute()
        .top(px(CORNER_INSET))
        .right(px(CORNER_INSET))
        .occlude()
        .rounded(px(7.))
        .bg(palette.bg)
        .shadow(palette.sheet_shadow())
        .opacity(0.)
        .group_hover(group.clone(), |button| button.opacity(1.))
        .child(
            div()
                .px(px(9.))
                .py(px(3.))
                .rounded(px(7.))
                .font_family(SANS)
                .text_size(px(12.5))
                .line_height(px(18.))
                .text_color(palette.secondary)
                .cursor_pointer()
                .hover(move |button| button.bg(hover).text_color(fg))
                .child(lang::common::save()),
        )
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

// ----- Where the note on show is ----------------------------------------------------------

/// The notes folder and the path in it of the note a view is drawing. The workspace sets
/// it before a view is given a note; the image plugin reads it to find a picture's file.
/// A note in the Trash is drawn from its entry's copy of the notes folder, with the notes
/// folder itself behind it for the images that did not go with the note.
#[derive(Clone, Default)]
pub struct NoteFolder(
    Arc<Mutex<(PathBuf, PathBuf, Option<PathBuf>)>>,
    /// Where the view last drew each image, file and diagram, by where its block begins. The
    /// inline style draws a ring round the ones that are selected.
    Arc<Mutex<HashMap<usize, Bounds<Pixels>>>>,
    /// The note is being edited where it is drawn, so a click on a diagram takes hold of it
    /// and what can be done with it is in the bar over it.
    Arc<AtomicBool>,
    /// The file a search result led to, which has a ring round it.
    Arc<Mutex<Option<PathBuf>>>,
    /// Something here has the outline of what is selected, which stands in place of that ring.
    Arc<AtomicBool>,
);

impl NoteFolder {
    pub fn set(&self, root: &Path, note: &Path) {
        self.set_with(root, note, None);
    }

    /// As [`NoteFolder::set`], with `behind` looked in for a file that `root` does not
    /// have.
    pub fn set_with(&self, root: &Path, note: &Path, behind: Option<&Path>) {
        if let Ok(mut held) = self.0.lock()
            && (held.0 != root || held.1 != note || held.2.as_deref() != behind)
        {
            *held = (
                root.to_path_buf(),
                note.to_path_buf(),
                behind.map(Path::to_path_buf),
            );
        }
    }

    pub(super) fn set_editing(&self, editing: bool) {
        self.2.store(editing, Ordering::Relaxed);
    }

    pub(super) fn set_outlined(&self, outlined: bool) {
        self.4.store(outlined, Ordering::Relaxed);
    }

    /// Puts the ring round this file, or takes it away. Says whether that changed anything.
    pub fn set_ringed(&self, file: Option<PathBuf>) -> bool {
        self.3.lock().is_ok_and(|mut ringed| {
            let changed = *ringed != file;
            *ringed = file;
            changed
        })
    }

    /// The ring, to go in the box of the file at `path` if it is that one, whose corners have
    /// this radius. It is 4 points clear of the box where the note is edited. In the read view
    /// it is on the box's edge, since the Kit draws nothing outside the column.
    fn ring(&self, path: &Path, radius: f32, palette: &Palette) -> Option<Div> {
        if self.4.load(Ordering::Relaxed) {
            return None;
        }
        let ringed = self.3.lock().ok()?;
        let (out, strength) = if self.2.load(Ordering::Relaxed) {
            (6., 0.55)
        } else {
            (0., 0.8)
        };
        (ringed.as_deref() == Some(path)).then(|| {
            div()
                .absolute()
                .inset(px(-out))
                .rounded(px(radius + out))
                .border_2()
                .border_color(palette.accent.opacity(strength))
        })
    }

    /// Drops the places of the frame before, as a new one is made.
    pub(super) fn forget_places(&self) {
        if let Ok(mut places) = self.1.lock() {
            places.clear();
        }
    }

    /// Where the image, file or diagram whose block begins at `at` was put in this frame.
    pub(super) fn place_of(&self, at: usize) -> Option<Bounds<Pixels>> {
        self.1.lock().ok()?.get(&at).copied()
    }

    /// Something to go in the box of the image or file at `at`, which notes the box's
    /// place and draws nothing.
    fn noting(&self, at: usize) -> impl IntoElement + use<> {
        let places = self.1.clone();
        canvas(
            move |bounds, _, _| {
                if let Ok(mut places) = places.lock() {
                    places.insert(at, bounds);
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    /// The file an image's address names, if it names one inside the notes folder. The
    /// file may not be there.
    pub fn file(&self, address: &str) -> Option<PathBuf> {
        let held = self.0.lock().ok()?;
        match reading::image_target(&held.1, address) {
            ImageTarget::File(path) => Some(either(&held.0, held.2.as_deref(), &path)),
            ImageTarget::Remote | ImageTarget::Other => None,
        }
    }
}

/// `path` in `root`, or in `behind` when `root` does not have it and `behind` does.
fn either(root: &Path, behind: Option<&Path>, path: &Path) -> PathBuf {
    let first = root.join(path);
    match behind {
        Some(behind) if !first.exists() && behind.join(path).exists() => behind.join(path),
        _ => first,
    }
}

// ----- Diagrams: the theme and the drawings ----------------------------------------------

/// The diagram theme for the app's theme, and the diagrams drawn so far.
pub struct Diagrams {
    tokens: Option<ThemeTokens>,
    theme: Option<DiagramTheme>,
    cache: Arc<Cache>,
    maths: Arc<maths::Cache>,
}

impl Global for Diagrams {}

impl Diagrams {
    /// Makes the diagram theme follow the app's. Called whenever the theme is applied,
    /// which is more often than it changes.
    pub fn set_theme(tokens: &ThemeTokens, cx: &mut App) {
        if let Some(diagrams) = cx.try_global::<Diagrams>()
            && diagrams.tokens.as_ref() == Some(tokens)
        {
            return;
        }
        let theme = match DiagramTheme::new(tokens, DIAGRAM_FONT) {
            Ok(theme) => Some(theme),
            Err(error) => {
                eprintln!("russmd: {error}");
                None
            }
        };
        let (cache, maths) = cx
            .try_global::<Diagrams>()
            .map(|diagrams| (diagrams.cache.clone(), diagrams.maths.clone()))
            .unwrap_or_default();
        cx.set_global(Diagrams {
            tokens: Some(tokens.clone()),
            theme,
            cache,
            maths,
        });
    }

    /// What drawing a diagram needs, to take to another thread.
    pub fn painter(cx: &App) -> Painter {
        let diagrams = cx.try_global::<Diagrams>();
        Painter {
            theme: diagrams.and_then(|diagrams| diagrams.theme.clone()),
            cache: diagrams
                .map(|diagrams| diagrams.cache.clone())
                .unwrap_or_default(),
            maths: diagrams
                .map(|diagrams| diagrams.maths.clone())
                .unwrap_or_default(),
        }
    }
}

/// Draws diagrams in one theme, and formulas in any, keeping what it draws. Cheap to copy and safe to send.
#[derive(Clone)]
pub struct Painter {
    theme: Option<DiagramTheme>,
    cache: Arc<Cache>,
    maths: Arc<maths::Cache>,
}

impl Painter {
    /// A number that changes when diagrams would be drawn differently.
    pub fn key(&self) -> u64 {
        self.theme
            .as_ref()
            .map(DiagramTheme::key)
            .unwrap_or_default()
    }

    /// The theme, for laying a diagram out as it is drawn.
    pub fn theme(&self) -> Option<&DiagramTheme> {
        self.theme.as_ref()
    }

    /// The drawing of `source`, made now if it has not been made in this theme before.
    pub fn draw(&self, source: &str) -> Arc<russmd_core::diagram::Drawn> {
        match &self.theme {
            Some(theme) => self.cache.get(source, theme),
            None => Arc::new(Err(
                lang::reading::diagrams_cannot_be_drawn_in_this().to_owned()
            )),
        }
    }
}

/// A Mermaid block as the read view holds it.
pub(super) struct DiagramBlock {
    /// Where the block begins in the note as the view was given it: the diagram's own
    /// name among the elements on the sheet, as for a heading.
    pub(super) at: usize,
    pub(super) source: SharedString,
    pub(super) drawn: Result<Picture, SharedString>,
}

#[derive(Clone)]
pub(super) struct Picture {
    image: Arc<Image>,
    width: f32,
    height: f32,
}

struct DiagramPlugin {
    painter: Painter,
    folder: NoteFolder,
}

/// The drawing of a diagram whose source is shown above it, as it is being typed. While
/// the source does not draw, `drawn` is the last drawing there was, faded, and `error`
/// what the parser says.
pub(super) fn diagram_preview(
    drawn: Option<&Picture>,
    error: Option<&SharedString>,
    palette: &Palette,
    note_type: &NoteType,
) -> impl IntoElement + use<> {
    div()
        .w_full()
        .py(px(12.))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(8.))
        .when_some(error.cloned(), |preview, error| {
            preview.child(
                div()
                    .w_full()
                    .text_size(note_type.scaled(13.))
                    .line_height(relative(1.4))
                    .text_color(palette.muted)
                    .child(error),
            )
        })
        .when_some(drawn, |preview, picture| {
            preview.child(
                img(ImageSource::Image(picture.image.clone()))
                    .w(px(picture.width))
                    .max_w_full()
                    .aspect_ratio(picture.width / picture.height)
                    .when(error.is_some(), |picture| picture.opacity(0.4)),
            )
        })
}

/// The source of what could not be drawn as a code block, with what the parser said beneath
/// it.
fn unread(source: &str, error: &SharedString, palette: &Palette, note_type: &NoteType) -> Div {
    div()
        .w_full()
        .pt(px(16. - BLOCK_GAP))
        .child(
            div()
                .w_full()
                .px(px(16.))
                .py(px(14.))
                .rounded(px(10.))
                .bg(palette.code_background)
                .font_family(MONO)
                .text_size(note_type.scaled(13.5))
                .line_height(relative(1.65))
                .text_color(palette.fg)
                .children(source.lines().map(|line| {
                    // An empty line still takes a line's height.
                    div()
                        .min_h(note_type.scaled(13.5) * 1.65)
                        .child(SharedString::from(line.to_owned()))
                })),
        )
        .child(
            div()
                .pt(px(6.))
                .text_size(note_type.scaled(13.))
                .line_height(relative(1.4))
                .text_color(palette.muted)
                .child(error.clone()),
        )
}

impl MarkdownPlugin for DiagramPlugin {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        "russmd-diagram"
    }

    fn parse(&self, node: &Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let Node::Code(code) = node else {
            return None;
        };
        if code.lang.as_deref() != Some(MERMAID) {
            return None;
        }
        // The workspace draws a note's diagrams before it hands the note to the view, so
        // this finds them already drawn.
        let drawn = match &*self.painter.draw(&code.value) {
            Ok(diagram) => Ok(Picture {
                image: Arc::new(Image::from_bytes(
                    ImageFormat::Svg,
                    diagram.svg.clone().into_bytes(),
                )),
                width: diagram.width,
                height: diagram.height,
            }),
            Err(error) => Err(SharedString::from(error.clone())),
        };
        let block = DiagramBlock {
            at: place(cx, code.position.as_ref().map(|at| at.start.offset)),
            source: code.value.clone().into(),
            drawn,
        };
        Some(MarkdownNode::new(self.name().to_owned(), block).text(code.value.clone()))
    }

    fn render(&self, node: &MarkdownNode, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::global(cx);
        let note_type = NoteType::global(cx);
        let Some(block) = node.data::<DiagramBlock>() else {
            return div();
        };
        match &block.drawn {
            // Centred, never wider than the column, 16 above and below, on the sheet
            // itself (the design document, section 7.7).
            Ok(picture) => {
                let source = block.source.clone();
                let saved = block.source.clone();
                let group = SharedString::from(format!("diagram-{}", block.at));
                let editing = self.folder.2.load(Ordering::Relaxed);
                div()
                    .w_full()
                    .py(px(16. - BLOCK_GAP - DIAGRAM_INSET))
                    .flex()
                    .justify_center()
                    .child(
                        // The picture has no place in the accessibility tree, so the
                        // box round it is what is named and pressed.
                        div()
                            .id(("diagram", block.at))
                            .role(Role::Button)
                            .aria_label(lang::common::diagram())
                            .aria_description(if editing {
                                lang::reading::selects_the_diagram()
                            } else {
                                lang::reading::shows_the_diagram_larger()
                            })
                            .group(group.clone())
                            .relative()
                            .w(px(picture.width))
                            .max_w_full()
                            .cursor_pointer()
                            .child(
                                img(ImageSource::Image(picture.image.clone()))
                                    .w_full()
                                    .aspect_ratio(picture.width / picture.height),
                            )
                            .child(self.folder.noting(block.at))
                            .when(!editing, |drawing| {
                                drawing
                                    .on_click(move |_, window, cx| {
                                        let source = source.clone();
                                        window.dispatch_action(
                                            Box::new(EnlargeDiagram { source }),
                                            cx,
                                        );
                                    })
                                    .child(
                                        save_button(("save-diagram", block.at), &group, palette)
                                            .aria_label(lang::common::save_diagram())
                                            .on_click(move |_, window, cx| {
                                                cx.stop_propagation();
                                                window.dispatch_action(
                                                    Box::new(SaveDiagram {
                                                        source: saved.clone(),
                                                    }),
                                                    cx,
                                                );
                                            }),
                                    )
                            }),
                    )
            }
            Err(error) => unread(&block.source, error, palette, &note_type),
        }
    }
}

// ----- Formulas ----------------------------------------------------------------------------

/// The space above and below a formula that stands by itself, besides the gap every block
/// has.
const MATHS_AROUND: f32 = 6.;
/// The room a drawing has round it, which the words either side do not need.
const MATHS_ROOM: f32 = 2.;

/// A formula that has been read, in the notation it is written in (the plan, section 3.33).
pub(super) struct MathsBlock {
    source: SharedString,
    read: Arc<Result<Formula, String>>,
}

impl MathsBlock {
    /// The drawing of it at the size of the note's text, or why there is none.
    pub(super) fn drawn(
        &self,
        palette: &Palette,
        note_type: &NoteType,
    ) -> Result<Picture, SharedString> {
        match &*self.read {
            Ok(formula) => Ok(formula_picture(formula, px(note_type.size), palette.fg).0),
            Err(error) => Err(error.clone().into()),
        }
    }
}

/// A formula drawn for text of `size` in `colour`, and how far below its top the line of
/// that text runs.
fn formula_picture(formula: &Formula, size: Pixels, colour: Hsla) -> (Picture, Pixels) {
    let ink = colour.to_rgb();
    let byte = |part: f32| (part * 255.).round() as u8;
    let ink = russmd_core::colour::Rgb {
        r: byte(ink.r),
        g: byte(ink.g),
        b: byte(ink.b),
    };
    let drawing = formula.draw(f32::from(size) * maths::SCALE, Ink::Colour(ink));
    let picture = Picture {
        image: Arc::new(Image::from_bytes(
            ImageFormat::Svg,
            drawing.svg.into_bytes(),
        )),
        width: drawing.width,
        height: drawing.height,
    };
    (picture, px(drawing.baseline))
}

/// A formula by itself: between lines of `$$`, or in a paragraph of its own between two of
/// them, or in a fenced block marked `math`.
struct MathsPlugin {
    cache: Arc<maths::Cache>,
}

impl MarkdownPlugin for MathsPlugin {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        "russmd-maths"
    }

    fn parse(&self, node: &Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let notation = match node {
            Node::Math(math) => &math.value,
            Node::Code(code) if code.lang.as_deref() == Some(MATHS) => &code.value,
            Node::Paragraph(paragraph) => match paragraph.children.as_slice() {
                [only @ Node::InlineMath(math)]
                    if cx.node_source(only)?.starts_with("$$") && !math.value.trim().is_empty() =>
                {
                    &math.value
                }
                _ => return None,
            },
            _ => return None,
        };
        let block = MathsBlock {
            source: notation.clone().into(),
            read: self.cache.get(notation.trim(), true),
        };
        Some(MarkdownNode::new(self.name().to_owned(), block).text(notation.clone()))
    }

    fn render(&self, node: &MarkdownNode, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::global(cx);
        let note_type = NoteType::global(cx);
        let Some(block) = node.data::<MathsBlock>() else {
            return div();
        };
        match block.drawn(palette, &note_type) {
            // Centred, and never wider than the column.
            Ok(picture) => div()
                .w_full()
                .py(px(MATHS_AROUND))
                .flex()
                .justify_center()
                .child(
                    div()
                        .id("formula")
                        .role(Role::Image)
                        .aria_label(block.source.clone())
                        .w(px(picture.width))
                        .max_w_full()
                        .child(
                            img(ImageSource::Image(picture.image.clone()))
                                .w_full()
                                .aspect_ratio(picture.width / picture.height),
                        ),
                ),
            Err(error) => unread(&block.source, &error, palette, &note_type),
        }
    }
}

/// A formula in a line of text. One that cannot be read is left as it is written.
struct FormulaPlugin {
    cache: Arc<maths::Cache>,
}

impl MarkdownPlugin for FormulaPlugin {
    fn name(&self) -> &str {
        "russmd-formula"
    }

    fn parse(&self, node: &Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let Node::InlineMath(math) = node else {
            return None;
        };
        let position = node.position()?;
        let range = position.start.offset..position.end.offset;
        let written = cx.node_source(node)?;
        if !maths::is_formula(cx.source(), range) {
            return None;
        }
        let read = self.cache.get(math.value.trim(), written.starts_with("$$"));
        read.is_ok()
            .then(|| MarkdownNode::new(self.name().to_owned(), read).text(written.to_owned()))
    }

    fn render_inline(
        &self,
        node: &MarkdownNode,
        context: &InlineRenderContext,
        _: &mut Window,
        _: &mut App,
    ) -> Option<InlineElement> {
        let read = node.data::<Arc<Result<Formula, String>>>()?;
        let formula = read.as_ref().as_ref().ok()?;
        let colour = context.text_style().color;
        let (picture, baseline) = formula_picture(formula, context.font_size(), colour);
        let element = div()
            .relative()
            .w(px(picture.width - MATHS_ROOM * 2.))
            .h(px(picture.height))
            .child(
                img(ImageSource::Image(picture.image))
                    .absolute()
                    .top_0()
                    .left(px(-MATHS_ROOM))
                    .w(px(picture.width))
                    .h(px(picture.height)),
            );
        Some(InlineElement::new(element).with_baseline(baseline))
    }
}

// ----- Images ------------------------------------------------------------------------------

/// A file's card: the most it is across, and how high its two parts are.
const FILE_CARD_WIDTH: f32 = 440.;
const FILE_PAGE_HEIGHT: f32 = 300.;
/// A still 16 wide to 9 high fills it, inside the card's edge.
const FILE_STILL_HEIGHT: f32 = 247.;
const FILE_ROW_HEIGHT: f32 = 62.;
/// A web page's card: the most it is across, how high it is with a picture, and how much
/// of it the picture has. The space is the shape of an Open Graph picture, 1.91 to 1.
const PAGE_CARD_WIDTH: f32 = 560.;
const PAGE_CARD_HEIGHT: f32 = 128.;
const PAGE_PICTURE_WIDTH: f32 = 0.43;

/// An image that is alone in its paragraph. One that is a file in the notes folder is
/// drawn with Save in its corner; any other is not fetched (decision 26) and gets the
/// mark of a picture that is not there. Both views draw it from here, so it is the same
/// in both. The Kit draws an image in a line of text, and one that is a link.
pub(super) struct ImageBlock {
    pub(super) at: usize,
    pub(super) address: SharedString,
    pub(super) alt: SharedString,
    /// It is the card of a video or a page on the web, with a link to it.
    pub(super) clip: Option<clip::Card>,
    /// The words that link has as its title, which the card was read from.
    pub(super) by: SharedString,
}

struct ImagePlugin {
    folder: NoteFolder,
}

impl MarkdownPlugin for ImagePlugin {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        "russmd-image"
    }

    fn parse(&self, node: &Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let Node::Paragraph(paragraph) = node else {
            return None;
        };
        let (address, alt, clip) = match paragraph.children.as_slice() {
            [Node::Image(image)] => (image.url.clone(), image.alt.clone(), None),
            [Node::Link(link)] => {
                let card = clip::card(&link.url, link.title.as_deref().unwrap_or_default())?;
                match link.children.as_slice() {
                    [Node::Image(image)] => (image.url.clone(), image.alt.clone(), Some(card)),
                    // Any other image that is a link is the Kit's to draw, and so is a
                    // plain link, unless it is the card of a page with no picture.
                    words if !card.is_video => {
                        let mut line = HeadingLine::default();
                        words.iter().for_each(|word| line.push(word));
                        (String::new(), line.text, Some(card))
                    }
                    _ => return None,
                }
            }
            _ => return None,
        };
        let block = ImageBlock {
            at: place(cx, paragraph.position.as_ref().map(|at| at.start.offset)),
            address: address.into(),
            alt: alt.clone().into(),
            clip,
            by: match paragraph.children.as_slice() {
                [Node::Link(link)] => link.title.clone().unwrap_or_default().into(),
                _ => SharedString::default(),
            },
        };
        Some(MarkdownNode::new(self.name().to_owned(), block).text(alt))
    }

    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::global(cx);
        let Some(block) = node.data::<ImageBlock>() else {
            return div();
        };
        let alt = block.alt.clone();
        let (fg, side) = (palette.fg, px(NoteType::global(cx).size));
        let path = Some(&block.address)
            .filter(|address| !address.is_empty())
            .and_then(|address| self.folder.file(address));
        if let Some(clip) = &block.clip {
            let (wide, card) = if clip.is_video {
                (FILE_CARD_WIDTH, clip_card(block, clip, path, palette, cx))
            } else {
                (PAGE_CARD_WIDTH, page_card(block, clip, path, window, cx))
            };
            return div().w_full().child(
                div()
                    .relative()
                    .max_w(px(wide))
                    .child(card)
                    .child(self.folder.noting(block.at)),
            );
        }
        let Some(path) = path else {
            return div().w_full().child(
                div()
                    .relative()
                    .child(missing_image(alt, fg, side))
                    .child(self.folder.noting(block.at)),
            );
        };
        let kind = shown(&block.address);
        if kind.is_file() {
            let ring = self.folder.ring(&path, 10., palette);
            return div().w_full().child(
                div()
                    .relative()
                    .max_w(px(FILE_CARD_WIDTH))
                    .child(file_card(block, kind, path, window, cx))
                    .child(self.folder.noting(block.at))
                    .children(ring),
            );
        }
        let group = SharedString::from(format!("image-{}", block.at));
        let address = block.address.clone();
        let ring = self.folder.ring(&path, 0., palette);
        let playing = film::playing(&path, block.at, window, cx);
        let palette = Palette::global(cx);
        // As the Kit draws an image: at its own size, and never wider than the column,
        // and placed by the `align` of any HTML block round it.
        let row = div().w_full().flex();
        let row = match window.text_style().text_align {
            TextAlign::Center => row.justify_center(),
            TextAlign::Right => row.justify_end(),
            TextAlign::Left => row,
        };
        row.child(
            div()
                .id(("image", block.at))
                .group(group.clone())
                .relative()
                .min_w_0()
                .max_w_full()
                .child(
                    img(file_image(path))
                        .object_fit(ObjectFit::Contain)
                        .max_w(relative(1.))
                        // It goes on giving the picture its size while it plays.
                        .when(playing.is_some(), |still| still.invisible())
                        .with_fallback(move || missing_image(alt.clone(), fg, side)),
                )
                .children(playing.map(|frame| {
                    img(ImageSource::Render(frame))
                        .absolute()
                        .inset_0()
                        .size_full()
                        .object_fit(ObjectFit::Contain)
                }))
                .child(self.folder.noting(block.at))
                .children(ring)
                .child(
                    save_button(("save-image", block.at), &group, palette)
                        .aria_label(lang::reading::save_image())
                        .on_click(move |_, window, cx| {
                            window.dispatch_action(
                                Box::new(SaveImage {
                                    address: address.clone(),
                                }),
                                cx,
                            );
                        }),
                ),
        )
    }
}

/// The picture in a file. One GPUI cannot read is read by macOS (see [`crate::preview`]),
/// and one that may play is drawn standing still (see [`crate::film`]).
fn file_image(path: PathBuf) -> ImageSource {
    if film::has_still(&path) {
        return ImageSource::Custom(Arc::new(move |window, cx| {
            window.use_asset::<Stills>(&path, cx)
        }));
    }
    if shown(&path.to_string_lossy()) != Shown::Photo {
        return ImageSource::Resource(Resource::Path(Arc::from(path)));
    }
    ImageSource::Custom(Arc::new(move |window, cx| {
        let look = window.use_asset::<Looks>(&path, cx)?;
        Some(look.and_then(|look| look.picture).ok_or_else(|| {
            ImageCacheError::Asset(lang::reading::macos_cannot_read_this_image().into())
        }))
    }))
}

/// A file that is not an image (the design document, section 7.19): a card with its name,
/// kind and size, and over it the first page of a PDF or a still from a video. The card is as high while the
/// file is being read as it is afterwards, so nothing below it moves.
///
/// The button works in both views. A click anywhere else on the card opens the file too
/// in the read view; in the inline style it selects the card, as a click on an image does.
fn file_card(
    block: &ImageBlock,
    kind: Shown,
    path: PathBuf,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let look = window.use_asset::<Looks>(&path, cx);
    let palette = Palette::global(cx);
    if matches!(look, Some(None)) {
        let side = px(NoteType::global(cx).size);
        return missing_image(block.alt.clone(), palette.fg, side);
    }
    let look = look.flatten();
    let file = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = if block.alt.trim().is_empty() {
        SharedString::from(file.clone())
    } else {
        block.alt.clone()
    };
    let detail = look.as_ref().map_or_else(
        || attachment::describe(&file).1,
        |look| attachment::detail(&file, look.size, look.extent),
    );
    let label = if attachment::opens(&file) {
        lang::common::open()
    } else {
        lang::common::show_in_finder()
    };
    let open = move |whole_card: bool, window: &mut Window, cx: &mut App| {
        window.dispatch_action(
            Box::new(OpenFile {
                path: path.clone(),
                whole_card,
            }),
            cx,
        );
    };
    let picture = look.and_then(|look| look.picture);
    // As large as the space above the card lets it be, less what is round it.
    let whole = |picture: Arc<RenderImage>, wide: f32, high: f32| {
        let size = picture.size(0);
        let ratio = i32::from(size.width) as f32 / i32::from(size.height).max(1) as f32;
        let high = high.min(wide / ratio);
        img(ImageSource::Render(picture))
            .h(px(high))
            .w(px(high * ratio))
            .max_w_full()
            .object_fit(ObjectFit::Contain)
    };
    let page = match kind {
        Shown::Pdf => Some(
            above(FILE_PAGE_HEIGHT, palette)
                .p(px(16.))
                .children(picture.map(|picture| {
                    whole(picture, FILE_CARD_WIDTH - 34., FILE_PAGE_HEIGHT - 33.)
                        .shadow(palette.control_shadow())
                })),
        ),
        Shown::Video => Some(
            above(FILE_STILL_HEIGHT, palette)
                .children(picture.map(|picture| {
                    let size = picture.size(0);
                    // One that is as wide as the card has the card's corners.
                    let wide = i32::from(size.width) * 9 >= i32::from(size.height) * 16;
                    whole(picture, FILE_CARD_WIDTH - 2., FILE_STILL_HEIGHT - 1.)
                        .when(wide, |still| still.rounded_t(px(9.)))
                }))
                .child(play_mark(palette)),
        ),
        Shown::Image | Shown::Photo | Shown::Card => None,
    };
    let icon = file_icon(attachment::describe(&file).0);
    card(
        block.at,
        page,
        icon,
        name,
        detail.into(),
        label,
        open,
        None,
        palette,
    )
}

/// The card for a video on the web, drawn from what is in the note: nothing is fetched. A
/// picture that is itself on the web is left out.
fn clip_card(
    block: &ImageBlock,
    clip: &clip::Card,
    picture: Option<PathBuf>,
    palette: &Palette,
    cx: &App,
) -> AnyElement {
    let keep = keep_button(block, clip, picture.clone(), palette, cx);
    let name = if block.alt.trim().is_empty() {
        SharedString::from(clip.address.clone())
    } else {
        block.alt.clone()
    };
    let still = picture.map(|path| {
        above(FILE_STILL_HEIGHT, palette)
            .child(
                img(file_image(path))
                    .w_full()
                    // The space's shape, or the picture's own would decide how high it is.
                    .h(px(FILE_STILL_HEIGHT - 1.))
                    .aspect_ratio(FILE_CARD_WIDTH / FILE_STILL_HEIGHT)
                    // YouTube puts black above and below a wide video in some sizes.
                    .object_fit(ObjectFit::Cover)
                    .rounded_t(px(9.)),
            )
            .child(play_mark(palette))
    });
    let open = opens_clip(clip);
    card(
        block.at,
        still,
        file_icon(attachment::Sort::Video),
        name,
        clip.detail.clone().into(),
        lang::common::open(),
        open,
        Some(keep),
        palette,
    )
}

/// What a click on a card for something on the web does, told whether it was on the card
/// and not on its button.
fn opens_clip(clip: &clip::Card) -> impl Fn(bool, &mut Window, &mut App) + Clone + 'static {
    let address = SharedString::from(clip.address.clone());
    move |whole_card, window, cx| {
        let address = address.clone();
        window.dispatch_action(
            Box::new(OpenClip {
                address,
                whole_card,
            }),
            cx,
        );
    }
}

/// The card for any other web page: its picture on the left, and on the right its title,
/// what it says it is about, and where it is. With no picture the words have it all. As
/// high while the picture is being read as it is afterwards.
fn page_card(
    block: &ImageBlock,
    clip: &clip::Card,
    picture: Option<PathBuf>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let keep = keep_button(
        block,
        clip,
        picture.clone(),
        &Palette::global(cx).clone(),
        cx,
    );
    let picture = picture.map(|path| {
        let source = Resource::Path(Arc::from(path));
        let loaded = window.use_asset::<ImgResourceLoader>(&source, cx);
        // One about as wide as the space fills it. A square mark, or a tall photo, would
        // lose too much, and is shown whole.
        let fills = loaded.and_then(Result::ok).is_none_or(|picture| {
            let size = picture.size(0);
            let ratio = i32::from(size.width) as f32 / i32::from(size.height).max(1) as f32;
            (1.4..2.6).contains(&ratio)
        });
        (source, fills)
    });
    let palette = Palette::global(cx);
    let detail = SharedString::from(clip.detail.clone());
    let name = if block.alt.trim().is_empty() {
        detail.clone()
    } else {
        block.alt.clone()
    };
    let open = opens_clip(clip);
    let press = open.clone();
    let high = picture.is_some();
    let shot = picture.map(|(source, fills)| {
        div()
            .flex_none()
            .w(relative(PAGE_PICTURE_WIDTH))
            .h_full()
            // The card's corners, less its edge: what is in a box is not cut to them.
            .rounded_l(px(9.))
            .bg(palette.code_background)
            .border_r_1()
            .border_color(palette.hairline)
            .child(
                img(ImageSource::Resource(source))
                    .w_full()
                    .h(px(PAGE_CARD_HEIGHT - 2.))
                    .aspect_ratio(PAGE_CARD_WIDTH * PAGE_PICTURE_WIDTH / PAGE_CARD_HEIGHT)
                    .when_else(
                        fills,
                        |shot| shot.object_fit(ObjectFit::Cover).rounded_l(px(9.)),
                        |shot| shot.object_fit(ObjectFit::Contain),
                    ),
            )
    });
    let about = Some(clip.about.clone()).filter(|about| !about.is_empty());
    div()
        .id(("page-card", block.at))
        .w_full()
        .max_w(px(PAGE_CARD_WIDTH))
        .when(high, |card| card.h(px(PAGE_CARD_HEIGHT)))
        .flex()
        .rounded(px(10.))
        .border_1()
        .border_color(palette.hairline)
        .overflow_hidden()
        .cursor_pointer()
        .on_click(move |_, window, cx| open(true, window, cx))
        .children(shot)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .px(px(14.))
                .py(px(10.))
                .flex()
                .flex_col()
                .font_family(SANS)
                .child(
                    div()
                        .line_clamp(2)
                        .text_ellipsis()
                        .text_size(px(14.))
                        .line_height(px(20.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.fg)
                        .child(name.clone()),
                )
                .children(about.map(|about| {
                    div()
                        .line_clamp(2)
                        .text_ellipsis()
                        .text_size(px(12.5))
                        .line_height(px(18.))
                        .text_color(palette.secondary)
                        .child(about)
                }))
                .child(div().flex_1())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(12.5))
                                .line_height(px(18.))
                                .text_color(palette.muted)
                                .child(detail),
                        )
                        .child(div().flex().flex_none().gap(px(6.)).child(keep).child(
                            card_button(block.at, lang::common::open(), &name, press, palette),
                        )),
                ),
        )
        .into_any_element()
}

/// The space above a card's row, `high` with the line under it.
fn above(high: f32, palette: &Palette) -> Div {
    div()
        .relative()
        .h(px(high))
        .w_full()
        .flex()
        .items_center()
        .justify_center()
        // The card's corners, less its edge: what is in a box is not cut to them.
        .rounded_t(px(9.))
        .bg(palette.code_background)
        .border_b_1()
        .border_color(palette.hairline)
}

/// The mark over a still, which says that it is one.
fn play_mark(palette: &Palette) -> Div {
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .size(px(48.))
                .rounded_full()
                .bg(palette.bg)
                .shadow(palette.control_shadow())
                .flex()
                .items_center()
                .justify_center()
                .child(
                    svg()
                        .path(Icon::Play.path())
                        .size(px(24.))
                        .text_color(palette.fg),
                ),
        )
}

/// A card: what is above its row, if anything, and the row, with a button that does what
/// a click on the rest of the card does. `open` is told whether it was the rest.
#[allow(clippy::too_many_arguments)]
fn card(
    at: usize,
    above: Option<Div>,
    icon: &'static str,
    name: SharedString,
    detail: SharedString,
    label: &'static str,
    open: impl Fn(bool, &mut Window, &mut App) + Clone + 'static,
    beside: Option<AnyElement>,
    palette: &Palette,
) -> AnyElement {
    let press = open.clone();
    div()
        .id(("file", at))
        .w_full()
        .max_w(px(FILE_CARD_WIDTH))
        .rounded(px(10.))
        .border_1()
        .border_color(palette.hairline)
        .overflow_hidden()
        .cursor_pointer()
        .on_click(move |_, window, cx| open(true, window, cx))
        .children(above)
        .child(
            div()
                .h(px(FILE_ROW_HEIGHT))
                .px(px(14.))
                .flex()
                .items_center()
                .gap(px(12.))
                .font_family(SANS)
                .child(
                    svg()
                        .path(icon)
                        .size(px(26.))
                        .flex_none()
                        .text_color(palette.secondary),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .truncate()
                                .text_size(px(14.))
                                .line_height(px(20.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(palette.fg)
                                .child(name.clone()),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(12.5))
                                .line_height(px(18.))
                                .text_color(palette.muted)
                                .child(detail),
                        ),
                )
                .children(beside)
                .child(card_button(at, label, &name, press, palette)),
        )
        .into_any_element()
}

/// Save to Links, or In Links once the page is there, beside Open.
fn keep_button(
    block: &ImageBlock,
    clip: &clip::Card,
    picture: Option<PathBuf>,
    palette: &Palette,
    cx: &App,
) -> AnyElement {
    let kept = Kept::at(&clip.address, cx);
    let label = if kept.is_some() {
        lang::reading::in_links()
    } else {
        lang::common::save_to_links()
    };
    let action: Box<dyn gpui_kit::Action> = match &kept {
        Some(link) => Box::new(ShowKeptLink { link: link.clone() }),
        None => Box::new(SaveCard {
            address: clip.address.clone().into(),
            title: block.alt.clone(),
            by: block.by.clone(),
            picture,
        }),
    };
    let (fg, hover, pressed) = (palette.fg, palette.hover, palette.pressed);
    div()
        .id(("keep-clip", block.at))
        .role(Role::Button)
        .aria_label(SharedString::from(format!("{label}: {}", block.alt)))
        .flex_none()
        .px(px(10.))
        .py(px(4.))
        .rounded(px(7.))
        .when_else(
            kept.is_some(),
            |button| button.text_color(palette.muted),
            |button| button.bg(palette.field).text_color(palette.secondary),
        )
        .text_size(px(12.5))
        .line_height(px(18.))
        .hover(move |button| button.bg(hover).text_color(fg))
        .active(move |button| button.bg(pressed))
        .child(label)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            window.dispatch_action(action.boxed_clone(), cx);
        })
        .into_any_element()
}

/// The button on a card. It is told that it was not the rest of the card.
fn card_button(
    at: usize,
    label: &'static str,
    name: &str,
    press: impl Fn(bool, &mut Window, &mut App) + 'static,
    palette: &Palette,
) -> AnyElement {
    let (fg, hover, pressed) = (palette.fg, palette.hover, palette.pressed);
    div()
        .id(("open-file", at))
        .role(Role::Button)
        .aria_label(SharedString::from(format!("{label}: {name}")))
        .flex_none()
        .px(px(10.))
        .py(px(4.))
        .rounded(px(7.))
        .bg(palette.field)
        .text_size(px(12.5))
        .line_height(px(18.))
        .text_color(palette.secondary)
        .hover(move |button| button.bg(hover).text_color(fg))
        .active(move |button| button.bg(pressed))
        .child(label)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            press(false, window, cx);
        })
        .into_any_element()
}

/// A file in a line of text, where there is no room for a card: its mark and its name.
struct FileChip {
    address: String,
    name: SharedString,
}

struct FilePlugin {
    folder: NoteFolder,
}

impl MarkdownPlugin for FilePlugin {
    fn name(&self) -> &str {
        "russmd-file"
    }

    fn parse(&self, node: &Node, _: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let Node::Image(image) = node else {
            return None;
        };
        if !shown(&image.url).is_file() {
            return None;
        }
        let name = if image.alt.trim().is_empty() {
            let last = image.url.rsplit('/').next().unwrap_or(&image.url);
            reading::percent_decode(last)
        } else {
            image.alt.clone()
        };
        let chip = FileChip {
            address: image.url.clone(),
            name: name.clone().into(),
        };
        Some(MarkdownNode::new(self.name().to_owned(), chip).text(name))
    }

    fn render_inline(
        &self,
        node: &MarkdownNode,
        context: &InlineRenderContext,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<InlineElement> {
        let chip = node.data::<FileChip>()?;
        let palette = Palette::global(cx);
        let (element, baseline) = chip_box(palette, context, window);
        let path = self.folder.file(&chip.address);
        let icon = file_icon(attachment::describe(&chip.address).0);
        let size = context.font_size() * TAG_SCALE;
        let ring = path
            .as_deref()
            .and_then(|path| self.folder.ring(path, 4., palette));
        let element = element
            .relative()
            .children(ring)
            .gap(px(4.))
            .child(svg().path(icon).size(size).text_color(palette.muted))
            .child(chip.name.clone())
            .id(SharedString::from(format!("file-chip-{}", chip.address)))
            .cursor_pointer()
            .on_click(move |_, window, cx| {
                if let Some(path) = path.clone() {
                    let whole_card = false;
                    window.dispatch_action(Box::new(OpenFile { path, whole_card }), cx);
                }
            });
        Some(InlineElement::new(element).with_baseline(baseline))
    }
}

/// What stands for a picture whose file is not there: a crossed-out frame and the
/// picture's alternative text. It is drawn to look like the mark the Kit puts in place of
/// an image it cannot load, which is what a picture in a line of text gets, so that the
/// two are told apart by nothing. `side` is the size of the note's type.
fn missing_image(alt: SharedString, colour: Hsla, side: Pixels) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(side * 0.25)
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let side = bounds.size.width.min(bounds.size.height);
                    let inset = side * 0.125;
                    let at = |x: f32, y: f32| {
                        point(
                            bounds.origin.x + inset + (side - inset * 2.) * x,
                            bounds.origin.y + inset + (side - inset * 2.) * y,
                        )
                    };
                    let mut mark = PathBuilder::stroke((side / 12.).max(px(1.)));
                    // The frame, the line of the hills inside it, and the stroke across.
                    mark.add_polygon(&[at(0., 0.), at(1., 0.), at(1., 1.), at(0., 1.)], true);
                    mark.add_polygon(
                        &[at(0., 0.8), at(0.35, 0.45), at(0.6, 0.7), at(1., 0.4)],
                        false,
                    );
                    mark.move_to(at(-0.1, -0.1));
                    mark.line_to(at(1.1, 1.1));
                    if let Ok(path) = mark.build() {
                        window.paint_path(path, colour.opacity(0.75));
                    }
                },
            )
            .flex_none()
            .size(side),
        )
        .children((!alt.is_empty()).then_some(alt))
        .into_any_element()
}

/// Where a block begins in the note as the view was given it. The view parses a long
/// note in pieces, and a block's position is counted within its piece.
fn place(cx: &MarkdownParseContext<'_>, start: Option<usize>) -> usize {
    cx.offset() + start.unwrap_or(0)
}

// ----- Second-level headings --------------------------------------------------------------

/// The first line of a second-level heading's words, in the block it is drawn as.
pub(super) fn section_line(
    block: Bounds<Pixels>,
    first: bool,
    note_type: &NoteType,
) -> Bounds<Pixels> {
    let top = px(if first { 0. } else { SECTION_TOP });
    Bounds::new(
        point(block.left(), block.top() + top),
        size(
            block.size.width,
            note_type.scaled(SECTION_SIZE) * SECTION_LEADING,
        ),
    )
}

/// What the keys of second-level headings have in them, which keeps them apart from those of
/// ordinary paragraphs and table cells.
pub(super) const HEADING_KEY: u64 = 1 << 62;

/// A heading's text, flattened to one string with its marks as ranges.
#[derive(Default)]
pub(super) struct HeadingLine {
    /// Where the heading begins in the note as the view was given it. It is the
    /// heading's own name among the elements on the sheet: two headings that shared a
    /// name would share what GPUI keeps for one, and its accessibility tree, which
    /// names every element once, would drop the second (and stop a debug build).
    at: usize,
    pub(super) text: String,
    marks: Vec<(Range<usize>, Mark)>,
    pub(super) links: Vec<(Range<usize>, SharedString)>,
    /// Where in the text a formula is, and where it is in the note as the view was given it.
    maths: Vec<(Range<usize>, Range<usize>)>,
    /// Those that can be drawn, by where they are in the text.
    pub(super) formulas: Vec<(Range<usize>, ReadFormula)>,
    /// Nothing but white space comes before it in the note.
    pub(super) first: bool,
}

type ReadFormula = Arc<Result<Formula, String>>;

#[derive(Clone, Copy)]
enum Mark {
    Strong,
    Emphasis,
    Strike,
    Code,
    Highlight,
}

impl HeadingLine {
    pub(super) fn leaf_key(&self) -> u64 {
        HEADING_KEY | self.at as u64
    }

    fn top(&self) -> Pixels {
        px(if self.first { 0. } else { SECTION_TOP })
    }

    /// The Kit normally spaces a heading according to the preceding block.
    /// Keep the plugin's margins when the inline editor reveals its marks.
    pub(super) fn edit_style(&self, palette: &Palette, cx: &App) -> TextViewStyle {
        let normal = style(palette, cx);
        let top = self.top();
        normal
            .clone()
            .with_heading(move |level| normal.heading(level).pt(top).pb(px(BLOCK_GAP)))
    }

    /// The heading a word at a time, with its formulas drawn between them. Text cannot hold
    /// a picture, so the words are set side by side and wrap as text would. `highlights` are
    /// in order and do not overlap.
    fn with_formulas(
        &self,
        highlights: &[(Range<usize>, HighlightStyle)],
        size: Pixels,
        colour: Hsla,
        window: &Window,
    ) -> AnyElement {
        // Where the line of the text is in the box it is set in, from the bottom.
        let texts = window.text_system();
        let mut font = gpui_kit::font(SANS);
        font.weight = FontWeight::SEMIBOLD;
        let font = texts.resolve_font(&font);
        let (ascent, descent) = (
            f32::from(texts.ascent(font, size)),
            f32::from(texts.descent(font, size)).abs(),
        );
        let below = (f32::from(size) * SECTION_LEADING - ascent - descent) / 2. + descent;

        let words = |range: Range<usize>| {
            let mut start = range.start;
            let ends = self.text[range.clone()]
                .split_inclusive(char::is_whitespace)
                .map(move |word| {
                    let at = start;
                    start += word.len();
                    at..start
                });
            ends.collect::<Vec<_>>()
        };
        let mut pieces: Vec<AnyElement> = Vec::new();
        let mut hangs = 0f32;
        let mut at = 0;
        let ends = self.text.len()..self.text.len();
        let formulas = self
            .formulas
            .iter()
            .map(|(range, read)| (range, Some(read)));
        for (range, read) in formulas.chain(std::iter::once((&ends, None))) {
            for word in words(at..range.start) {
                let marks: Vec<_> = highlights
                    .iter()
                    .filter(|(marked, _)| marked.start < word.end && word.start < marked.end)
                    .map(|(marked, style)| {
                        let from = marked.start.max(word.start) - word.start;
                        (from..marked.end.min(word.end) - word.start, *style)
                    })
                    .collect();
                let link = self
                    .links
                    .iter()
                    .find(|(linked, _)| linked.start <= word.start && word.start < linked.end)
                    .map(|(_, address)| address.clone());
                let text = SharedString::from(self.text[word.clone()].to_owned());
                let text = div()
                    .flex_none()
                    .whitespace_nowrap()
                    .child(StyledText::new(text).with_highlights(marks));
                pieces.push(match link {
                    Some(address) => text
                        .id(("heading-word", word.start))
                        .cursor_pointer()
                        .on_click(move |_, window, cx| {
                            let address = address.clone();
                            window.dispatch_action(Box::new(OpenLink { address }), cx);
                        })
                        .into_any_element(),
                    None => text.into_any_element(),
                });
            }
            at = range.end;
            let Some(Ok(formula)) = read.map(|read| read.as_ref()) else {
                continue;
            };
            let (picture, baseline) = formula_picture(formula, size, colour);
            let under = picture.height - f32::from(baseline);
            hangs = hangs.max(under - below);
            pieces.push(
                div()
                    .flex_none()
                    .relative()
                    .w(px(picture.width - MATHS_ROOM * 2.))
                    .h(px(picture.height))
                    .mb(px(below - under))
                    .child(
                        img(ImageSource::Image(picture.image))
                            .absolute()
                            .top_0()
                            .left(px(-MATHS_ROOM))
                            .w(px(picture.width))
                            .h(px(picture.height)),
                    )
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_wrap()
            .items_end()
            .pb(px(hangs.max(0.)))
            .children(pieces)
            .into_any_element()
    }

    /// Text side by side, some of it perhaps between the tags of a highlight.
    fn push_all(&mut self, nodes: &[Node]) {
        let mut open = None;
        for node in nodes {
            let tag = match node {
                Node::Html(html) => marker::tag(&html.value),
                _ => None,
            };
            match tag {
                Some(true) => open = Some(self.text.len()),
                Some(false) => {
                    let range = open.take().unwrap_or(self.text.len())..self.text.len();
                    if !range.is_empty() {
                        self.marks.push((range, Mark::Highlight));
                    }
                }
                None => self.push(node),
            }
        }
    }

    fn push(&mut self, node: &Node) {
        let start = self.text.len();
        let mark = match node {
            Node::Text(text) => {
                self.text.push_str(&text.value);
                None
            }
            Node::InlineCode(code) => {
                self.text.push_str(&code.value);
                Some(Mark::Code)
            }
            Node::InlineMath(math) => {
                self.text.push('$');
                self.text.push_str(&math.value);
                self.text.push('$');
                if let Some(at) = &math.position {
                    let range = at.start.offset..at.end.offset;
                    self.maths.push((start..self.text.len(), range));
                }
                None
            }
            Node::Break(_) => {
                self.text.push(' ');
                None
            }
            Node::Image(image) => {
                self.text.push_str(&image.alt);
                None
            }
            Node::Strong(_) => Some(Mark::Strong),
            Node::Emphasis(_) => Some(Mark::Emphasis),
            Node::Delete(_) => Some(Mark::Strike),
            _ => None,
        };
        if !matches!(node, Node::InlineCode(_))
            && let Some(children) = node.children()
        {
            self.push_all(children);
        }
        let range = start..self.text.len();
        if range.is_empty() {
            return;
        }
        if let Some(mark) = mark {
            self.marks.push((range.clone(), mark));
        }
        if let Node::Link(link) = node {
            self.links.push((range, link.url.clone().into()));
        }
    }
}

struct HeadingPlugin {
    cache: Arc<maths::Cache>,
}

impl MarkdownPlugin for HeadingPlugin {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        "russmd-heading"
    }

    fn parse(&self, node: &Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let Node::Heading(heading) = node else {
            return None;
        };
        if heading.depth != 2 {
            return None;
        }
        let mut line = HeadingLine {
            at: place(cx, heading.position.as_ref().map(|at| at.start.offset)),
            ..HeadingLine::default()
        };
        line.push_all(&heading.children);
        line.formulas = std::mem::take(&mut line.maths)
            .into_iter()
            .filter_map(|(within, range)| {
                if !maths::is_formula(cx.source(), range.clone()) {
                    return None;
                }
                let displayed = cx.source().get(range)?.starts_with("$$");
                let written = line.text.get(within.clone())?;
                let notation = written.strip_prefix('$')?.strip_suffix('$')?;
                let read = self.cache.get(notation.trim(), displayed);
                read.is_ok().then_some((within, read))
            })
            .collect();
        line.first = cx.offset() == 0
            && heading.position.as_ref().is_some_and(|position| {
                cx.source()
                    .get(..position.start.offset)
                    .is_some_and(|before| before.trim().is_empty())
            });
        let text = line.text.clone();
        Some(MarkdownNode::new(self.name().to_owned(), line).text(text))
    }

    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::global(cx);
        let Some(line) = node.data::<HeadingLine>() else {
            return div();
        };
        let mut highlights: Vec<(Range<usize>, HighlightStyle)> = line
            .marks
            .iter()
            .map(|(range, mark)| {
                let style = match mark {
                    Mark::Strong => HighlightStyle {
                        font_weight: Some(FontWeight::BOLD),
                        ..Default::default()
                    },
                    Mark::Emphasis => HighlightStyle {
                        font_style: Some(FontStyle::Italic),
                        ..Default::default()
                    },
                    Mark::Strike => HighlightStyle {
                        strikethrough: Some(StrikethroughStyle {
                            thickness: px(1.),
                            color: None,
                        }),
                        ..Default::default()
                    },
                    Mark::Code => HighlightStyle {
                        background_color: Some(palette.code_background),
                        ..Default::default()
                    },
                    Mark::Highlight => HighlightStyle {
                        background_color: Some(palette.marker()),
                        ..Default::default()
                    },
                };
                (range.clone(), style)
            })
            .collect();
        highlights.extend(line.links.iter().map(|(range, _)| {
            (
                range.clone(),
                HighlightStyle {
                    color: Some(palette.accent),
                    ..Default::default()
                },
            )
        }));
        // GPUI takes highlights in order and without overlaps; marks can nest, so the
        // text is cut at every edge and each piece takes all the marks over it.
        let highlights = flatten(&highlights, line.text.len());
        let drawn = (!line.formulas.is_empty()).then(|| {
            let size = NoteType::global(cx).scaled(SECTION_SIZE);
            line.with_formulas(&highlights, size, palette.fg, window)
        });
        let text =
            StyledText::new(SharedString::from(line.text.clone())).with_highlights(highlights);
        let ranges: Vec<Range<usize>> = line.links.iter().map(|(range, _)| range.clone()).collect();
        let addresses: Vec<SharedString> = line
            .links
            .iter()
            .map(|(_, address)| address.clone())
            .collect();
        let layout = text.layout().clone();
        let key = line.leaf_key();
        // Laid out for its places alone it takes no clicks: the words drawn over it do.
        let text = if drawn.is_some() {
            text.into_any_element()
        } else {
            InteractiveText::new(("heading", line.at), text)
                .on_click(ranges, move |index, window, cx| {
                    if let Some(address) = addresses.get(index) {
                        window.dispatch_action(
                            Box::new(OpenLink {
                                address: address.clone(),
                            }),
                            cx,
                        );
                    }
                })
                .into_any_element()
        };
        // 26 above and 6 below. The block before
        // leaves 6 of the 26 and the view adds the 6 below.
        div()
            .w_full()
            .pt(line.top())
            .flex()
            .items_center()
            .gap(px(12.))
            .font_family(SANS)
            .text_size(NoteType::global(cx).scaled(SECTION_SIZE))
            .line_height(relative(SECTION_LEADING))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(palette.fg)
            .child(
                div()
                    .flex_shrink(1.)
                    .min_w_0()
                    .relative()
                    .map(|heading| match drawn {
                        // The words are still laid out, unseen, for what asks where in
                        // them a point is.
                        Some(drawn) => heading
                            .child(div().absolute().inset_0().opacity(0.).child(text))
                            .child(drawn),
                        None => heading.child(text),
                    })
                    // This runs after the text's prepaint, so wrapping and font
                    // metrics are exactly those of the shared heading.
                    .child(
                        canvas(
                            move |_, _, _| {
                                gpui_kit::base::text::editor_host::report_custom_leaf(key, &layout)
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    ),
            )
    }
}

/// Turns highlights that may overlap into ones that do not, in order.
fn flatten(
    highlights: &[(Range<usize>, HighlightStyle)],
    len: usize,
) -> Vec<(Range<usize>, HighlightStyle)> {
    let mut edges: Vec<usize> = highlights
        .iter()
        .flat_map(|(range, _)| [range.start, range.end])
        .filter(|edge| *edge <= len)
        .collect();
    edges.sort_unstable();
    edges.dedup();
    edges
        .windows(2)
        .filter_map(|pair| {
            let piece = pair[0]..pair[1];
            let mut style: Option<HighlightStyle> = None;
            for (range, mark) in highlights {
                if range.start <= piece.start && piece.end <= range.end {
                    style = Some(match style {
                        Some(style) => style.highlight(*mark),
                        None => *mark,
                    });
                }
            }
            style.map(|style| (piece, style))
        })
        .collect()
}

// ----- The space below the note -----------------------------------------------------------

struct EndPlugin;

impl MarkdownPlugin for EndPlugin {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        "russmd-end"
    }

    fn parse(&self, node: &Node, _: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        match node {
            Node::Code(code) if code.lang.as_deref() == Some(END_OF_NOTE) => {
                Some(MarkdownNode::new(self.name().to_owned(), ()))
            }
            _ => None,
        }
    }

    fn render(&self, _: &MarkdownNode, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().h(px(SPACE_BELOW))
    }
}

// ----- The fields of the front matter -----------------------------------------------------

/// The size of a field's text: that of a tag's, so that the two read as one block.
const FIELD_TEXT: f32 = 14.;
const FIELD_LEADING: f32 = 1.6;
/// The room between the names and the values.
const FIELD_GAP: f32 = 16.;
/// The most room the names take. A longer one goes on to a line below.
const FIELD_NAMES: f32 = 160.;

/// A note's front matter but for its tags, each field a row with its name and its value
/// (the design document, section 7.29).
struct FieldsPlugin;

impl MarkdownPlugin for FieldsPlugin {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        "russmd-fields"
    }

    fn parse(&self, node: &Node, _: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let Node::Code(code) = node else {
            return None;
        };
        if code.lang.as_deref() != Some(FIELDS) {
            return None;
        }
        let fields = front_matter::fields(&code.value);
        let copied: Vec<String> = fields
            .iter()
            .map(|field| match (field.name.as_str(), field.value.shown()) {
                ("", value) => value.into_owned(),
                (name, value) => format!("{name}: {value}").trim_end().to_owned(),
            })
            .collect();
        (!fields.is_empty())
            .then(|| MarkdownNode::new(self.name().to_owned(), fields).text(copied.join("\n")))
    }

    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::global(cx);
        let note_type = NoteType::global(cx);
        let size = note_type.scaled(FIELD_TEXT);
        let fields = node.data::<Vec<Field>>().map_or(&[][..], Vec::as_slice);
        // The names are as wide as the widest of them, so that the values line up.
        let names = fields
            .iter()
            .map(|field| {
                let name = SharedString::from(field.name.clone());
                let run = window.text_style().to_run(name.len());
                let line = window.text_system().shape_line(name, size, &[run], None);
                line.width.ceil()
            })
            .fold(px(0.), Pixels::max)
            .min(note_type.scaled(FIELD_NAMES));
        div()
            .id("front-matter")
            .role(Role::Group)
            .aria_label(node.as_text().to_owned())
            .w_full()
            .py(px(BLOCK_GAP))
            .flex()
            .flex_col()
            .text_size(size)
            .line_height(relative(FIELD_LEADING))
            .children(fields.iter().map(|field| {
                let value = div().flex_1().min_w_0().text_color(palette.secondary);
                let value = match &field.value {
                    // As it is written: a line for each, in the face of code.
                    Value::Source(source) => value
                        .font_family(MONO)
                        .text_size(size * (13.5 / 14.))
                        .children(source.lines().map(|line| {
                            div()
                                .min_h(size * FIELD_LEADING)
                                .child(SharedString::from(line.to_owned()))
                        })),
                    value_shown => value.child(value_shown.shown().into_owned()),
                };
                div()
                    .w_full()
                    .flex()
                    .gap(px(FIELD_GAP))
                    .when(!field.name.is_empty(), |row| {
                        row.child(
                            div()
                                .w(names)
                                .flex_none()
                                .text_color(palette.muted)
                                .child(field.name.clone()),
                        )
                    })
                    .child(value)
            }))
    }
}

// ----- Tags --------------------------------------------------------------------------------

/// The size of a tag's text against the text around it: 14 in 16 (the mockup).
const TAG_SCALE: f32 = 0.875;
/// The height of a chip against the size of its text.
const TAG_LINE: f32 = 1.6;

/// A tag, as `core` gives it to the view: the text of a link to `russmd-tag:name`. The
/// link stays a link, so a click on the chip is a click on it and is followed as any
/// link is, which lists the tag's notes.
struct TagChip {
    name: SharedString,
}

/// The box of a chip in a line of text, and where its baseline is.
fn chip_box(
    palette: &Palette,
    context: &InlineRenderContext,
    window: &mut Window,
) -> (Div, Pixels) {
    let size = context.font_size() * TAG_SCALE;
    // The chip's text sits on the line's baseline, as the words either side do.
    let mut run = context.text_style().to_run(1);
    run.underline = None;
    run.strikethrough = None;
    let shaped = window
        .text_system()
        .shape_line("#".into(), size, &[run], None);
    let height = (size * TAG_LINE).max(shaped.ascent + shaped.descent);
    let baseline = (height - shaped.ascent - shaped.descent) / 2. + shaped.ascent;
    let pressed = palette.pressed;
    let element = div()
        .flex()
        .items_center()
        .h(height)
        .px(px(6.))
        .rounded(px(6.))
        .bg(palette.field)
        .hover(move |chip| chip.bg(pressed))
        .text_size(size)
        .line_height(height)
        .whitespace_nowrap()
        .text_decoration_0()
        .text_color(palette.secondary);
    (element, baseline)
}

struct TagPlugin;

impl MarkdownPlugin for TagPlugin {
    fn name(&self) -> &str {
        "russmd-tag"
    }

    fn parse(&self, node: &Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let Node::Text(text) = node else {
            return None;
        };
        let position = node.position()?;
        let source = cx.source();
        // Only the whole text of a link `core` wrote for a tag: `[#name](russmd-tag:…)`.
        let opens = source.get(..position.start.offset)?.ends_with('[');
        let closes = source
            .get(position.end.offset..)?
            .strip_prefix("](")
            .is_some_and(|address| address.starts_with(TAG_SCHEME));
        let name = text.value.strip_prefix('#')?;
        (opens && closes).then(|| {
            MarkdownNode::new(
                self.name().to_owned(),
                TagChip {
                    name: name.to_owned().into(),
                },
            )
            .text(text.value.clone())
        })
    }

    fn render_inline(
        &self,
        node: &MarkdownNode,
        context: &InlineRenderContext,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<InlineElement> {
        let chip = node.data::<TagChip>()?;
        let palette = Palette::global(cx);
        let (element, baseline) = chip_box(palette, context, window);
        let element = element
            .child(div().text_color(palette.muted).child("#"))
            .child(chip.name.clone());
        Some(InlineElement::new(element).with_baseline(baseline))
    }
}

// ----- What the view is given -------------------------------------------------------------

/// The card a callout's blocks go in (the design document, section 7.17): the kind's icon
/// and name in its own colour, over a wash of it. The Kit puts the blocks after them.
fn callout_card(callout: Callout, cx: &mut App) -> Div {
    let tint = Palette::global(cx).callout(callout);
    let note_type = NoteType::global(cx);
    div()
        .mt(px(CALLOUT_AROUND))
        .mb(px(CALLOUT_AROUND))
        .px(px(14.))
        .pt(px(10.))
        .pb(px(12. - BLOCK_GAP))
        .rounded(px(10.))
        .bg(tint.wash)
        .border_1()
        .border_color(tint.edge)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(7.))
                .mb(px(4.))
                .text_size(note_type.scaled(13.))
                .line_height(relative(1.4))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(tint.mark)
                .child(
                    svg()
                        .path(callout_icon(callout))
                        .size(note_type.scaled(16.))
                        .flex_none()
                        .text_color(tint.mark),
                )
                .child(callout.label()),
        )
}

/// The card a note shown inside another is in (the design document, section 7.26): a
/// hairline round it, and no wash, so that what is in it reads as the note's own text does.
fn embed_card(cx: &mut App) -> Div {
    let palette = Palette::global(cx);
    div()
        .mt(px(CALLOUT_AROUND))
        .mb(px(CALLOUT_AROUND))
        .px(px(16.))
        .pt(px(12.))
        .pb(px(14. - BLOCK_GAP))
        .rounded(px(10.))
        .border_1()
        .border_color(palette.hairline)
}

/// The markdown the view understands beyond the Kit's own: front matter, and the three
/// blocks above. `painter` draws the diagrams; a different theme means a new parse.
/// `marker` is the ink of a highlight, [`Palette::marker`].
pub fn extensions(painter: &Painter, folder: &NoteFolder, marker: Hsla) -> MarkdownExtensions {
    let callouts =
        Callout::ALL
            .into_iter()
            .fold(MarkdownExtensions::default(), |extensions, callout| {
                extensions.block_surface(callout.name(), move |_, cx| callout_card(callout, cx))
            });
    callouts
        .block_surface(EMBED, |_, cx| embed_card(cx))
        .frontmatter()
        .preserve_line_breaks()
        .highlight_marks(marker)
        .plugin(DiagramPlugin {
            painter: painter.clone(),
            folder: folder.clone(),
        })
        .plugin(MathsPlugin {
            cache: painter.maths.clone(),
        })
        .plugin(FormulaPlugin {
            cache: painter.maths.clone(),
        })
        .plugin(HeadingPlugin {
            cache: painter.maths.clone(),
        })
        .plugin(EndPlugin)
        .plugin(FieldsPlugin)
        .plugin(TagPlugin)
        .plugin(ImagePlugin {
            folder: folder.clone(),
        })
        .plugin(FilePlugin {
            folder: folder.clone(),
        })
        .parser_revision(painter.key())
}

/// The part of [`extensions`] that draws front matter, for tests with no window.
#[cfg(test)]
pub(super) fn field_extensions() -> MarkdownExtensions {
    MarkdownExtensions::default()
        .frontmatter()
        .preserve_line_breaks()
        .plugin(FieldsPlugin)
        .plugin(TagPlugin)
}

/// The part of [`extensions`] that draws images and files, for tests with no window.
#[cfg(test)]
pub(super) fn image_extensions() -> MarkdownExtensions {
    MarkdownExtensions::default()
        .preserve_line_breaks()
        .plugin(ImagePlugin {
            folder: NoteFolder::default(),
        })
}

/// The part of [`extensions`] that draws diagrams and formulas, for tests with no window.
#[cfg(test)]
pub(super) fn diagram_extensions() -> Result<MarkdownExtensions, String> {
    let tokens = ThemeTokens::pro_light(None);
    let painter = Painter {
        theme: Some(DiagramTheme::new(&tokens, DIAGRAM_FONT)?),
        cache: Arc::default(),
        maths: Arc::default(),
    };
    let cache = painter.maths.clone();
    Ok(MarkdownExtensions::default()
        .plugin(DiagramPlugin {
            painter,
            folder: NoteFolder::default(),
        })
        .plugin(MathsPlugin {
            cache: cache.clone(),
        })
        .plugin(HeadingPlugin {
            cache: cache.clone(),
        })
        .plugin(FormulaPlugin { cache }))
}

/// The read view's type scale and colours (the design document, section 6.2).
pub fn style(palette: &Palette, cx: &App) -> TextViewStyle {
    let muted = palette.muted;
    // The sizes are the design's at the default text size, and keep their proportion to
    // the body at any other. The fourth to sixth headings are in the body's family.
    let note_type = NoteType::global(cx);
    let family = note_type.family;
    TextViewStyle::from_theme(&gpui_kit::base::Theme::global(cx))
        .with_dark(palette.dark)
        .with_foreground(palette.fg)
        .with_muted_foreground(palette.muted)
        .with_link(palette.accent)
        .with_link_hover(palette.accent)
        .with_selection(palette.text_selection)
        .with_code_background(palette.code_background)
        .with_border(palette.hairline)
        .with_paragraph_gap(rems(BLOCK_GAP / 16.))
        .with_separator_line(px(SEPARATOR))
        .with_heading(move |level| {
            let heading = StyleRefinement::default();
            match level {
                1 => heading
                    .font_family(SANS)
                    .text_size(note_type.scaled(30.))
                    .line_height(relative(1.18))
                    .font_weight(FontWeight::BOLD)
                    // The gap between blocks is all that follows the title: the mockup's
                    // 4 below it collapses into the 6 above the first paragraph.
                    .pb(px(0.)),
                // Second-level headings are drawn by the plugin; this is what one inside
                // a list or a quotation falls back to.
                2 => heading
                    .font_family(SANS)
                    .text_size(note_type.scaled(SECTION_SIZE))
                    .line_height(relative(SECTION_LEADING))
                    .font_weight(FontWeight::SEMIBOLD),
                3 => heading
                    .font_family(SANS)
                    .text_size(note_type.scaled(17.))
                    .line_height(relative(1.35))
                    .font_weight(FontWeight::SEMIBOLD),
                4 => heading
                    .font_family(family)
                    .text_size(note_type.scaled(16.))
                    .font_weight(FontWeight::SEMIBOLD),
                5 => heading
                    .font_family(family)
                    .text_size(note_type.scaled(14.))
                    .font_weight(FontWeight::SEMIBOLD),
                _ => heading
                    .font_family(family)
                    .text_size(note_type.scaled(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(muted),
            }
        })
        // Code background, radius 10, padding 14 by 16, no border, 16 above (the design
        // document, section 7.6).
        .with_code_block(code_block(&note_type, CODE_TOP))
}

/// The style for a block that shows its markdown in the inline style: a code block has
/// no title bar there, so its code begins where the padding ends.
pub fn raw_style(palette: &Palette, cx: &App) -> TextViewStyle {
    style(palette, cx).with_code_block(code_block(&NoteType::global(cx), CODE_PADDING))
}

fn code_block(note_type: &NoteType, top: f32) -> StyleRefinement {
    StyleRefinement::default()
        .font_family(MONO)
        .text_size(note_type.scaled(13.5))
        .line_height(relative(1.65))
        .px(px(CODE_SIDE))
        .pt(px(top))
        .pb(px(CODE_PADDING))
        .mt(px(16. - BLOCK_GAP))
        .rounded(px(10.))
        .border_0()
}

/// Where the view gets an image from. Only a file inside the notes folder is ever read:
/// an address on the network is not fetched, and anything else is refused too. A refused
/// image, like a missing one, shows the Kit's broken-image mark and its alternative text.
pub fn image(root: &Path, note: &Path, address: &SharedUri) -> ImageSource {
    image_with(root, None, note, address)
}

/// As [`image`], but where `dark`, from [`reading::dark_pictures`], has another image for
/// this one, that is drawn: a dark theme's. An address it cannot read is passed over.
pub fn themed_image(
    root: &Path,
    note: &Path,
    dark: &HashMap<String, String>,
    address: &SharedUri,
) -> ImageSource {
    let other = dark
        .get(address.as_ref())
        .filter(|other| matches!(reading::image_target(note, other), ImageTarget::File(_)));
    match other {
        Some(other) => image(root, note, &SharedUri::from(other.clone())),
        None => image(root, note, address),
    }
}

/// As [`image`], with `behind` looked in for a file that `root` does not have: for a note
/// in the Trash, whose images may have stayed in the notes folder.
pub fn image_with(
    root: &Path,
    behind: Option<&Path>,
    note: &Path,
    address: &SharedUri,
) -> ImageSource {
    match reading::image_target(note, address.as_ref()) {
        ImageTarget::File(path) => {
            let path: PathBuf = either(root, behind, &path);
            file_image(path)
        }
        ImageTarget::Remote | ImageTarget::Other => ImageSource::Custom(Arc::new(|_, _| {
            Some(Err(ImageCacheError::Asset(
                lang::reading::this_image_is_not_a_file().into(),
            )))
        })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bold() -> HighlightStyle {
        HighlightStyle {
            font_weight: Some(FontWeight::BOLD),
            ..Default::default()
        }
    }

    fn italic() -> HighlightStyle {
        HighlightStyle {
            font_style: Some(FontStyle::Italic),
            ..Default::default()
        }
    }

    #[test]
    fn nested_marks_become_pieces_in_order_that_do_not_overlap() {
        // "plain bold bold-italic bold": italic inside bold.
        let pieces = flatten(&[(6..22, bold()), (11..17, italic())], 22);
        let ranges: Vec<Range<usize>> = pieces.iter().map(|(range, _)| range.clone()).collect();
        assert_eq!(ranges, vec![6..11, 11..17, 17..22]);
        assert_eq!(pieces[0].1, bold());
        assert_eq!(pieces[1].1.font_weight, Some(FontWeight::BOLD));
        assert_eq!(pieces[1].1.font_style, Some(FontStyle::Italic));
        assert_eq!(pieces[2].1, bold());
    }

    #[test]
    fn text_with_no_marks_has_no_pieces() {
        assert!(flatten(&[], 10).is_empty());
    }

    #[test]
    fn a_heading_is_flattened_to_its_text_marks_and_links() {
        let tree = gpui_kit::base::text::markdown_ast::Node::Heading(
            gpui_kit::base::text::markdown_ast::Heading {
                depth: 2,
                position: None,
                children: vec![
                    Node::Text(gpui_kit::base::text::markdown_ast::Text {
                        value: "See ".into(),
                        position: None,
                    }),
                    Node::Link(gpui_kit::base::text::markdown_ast::Link {
                        url: "Other.md".into(),
                        title: None,
                        position: None,
                        children: vec![Node::Strong(gpui_kit::base::text::markdown_ast::Strong {
                            position: None,
                            children: vec![Node::Text(gpui_kit::base::text::markdown_ast::Text {
                                value: "this".into(),
                                position: None,
                            })],
                        })],
                    }),
                ],
            },
        );
        let mut line = HeadingLine::default();
        for child in tree.children().into_iter().flatten() {
            line.push(child);
        }
        assert_eq!(line.text, "See this");
        assert_eq!(line.links.len(), 1);
        assert_eq!(line.links[0].0, 4..8);
        assert_eq!(line.links[0].1.as_ref(), "Other.md");
        assert!(matches!(line.marks.as_slice(), [(range, Mark::Strong)] if *range == (4..8)));
    }

    #[test]
    fn only_a_file_in_the_notes_folder_is_ever_read_for_an_image() {
        let root = Path::new("/notes");
        let note = Path::new("Work/Plan.md");
        match image(root, note, &SharedUri::from("../assets/a.png")) {
            ImageSource::Resource(Resource::Path(path)) => {
                assert_eq!(&*path, Path::new("/notes/assets/a.png"));
            }
            _ => panic!("a file in the folder should be read from its path"),
        }
        for address in [
            "https://example.com/a.png",
            "//example.com/a.png",
            "file:///etc/hosts",
            "../../outside.png",
            "data:image/png;base64,AAAA",
        ] {
            assert!(
                matches!(
                    image(root, note, &SharedUri::from(address)),
                    ImageSource::Custom(_)
                ),
                "{address}"
            );
        }
    }
}
