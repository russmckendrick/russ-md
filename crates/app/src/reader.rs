//! The read view's parts: how the rendered note is styled, and the blocks it draws itself.
//!
//! The view is GPUI Kit's `TextView` (the plan, section 5.2). This module gives it the
//! design's type scale and colours (the design document, sections 6.2 and 7.5 to 7.7), and
//! three block plugins for what the Kit does not draw as the design asks:
//!
//! - a Mermaid code block becomes its diagram, or its source with the error beneath;
//! - a second-level heading is followed by a hairline that fills the rest of its line;
//! - the marker `core` puts after the note becomes the space below it.
//!
//! The workspace owns the view's state and what a click does; see `workspace/reading.rs`.

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::{
    App, FontStyle, FontWeight, Global, HighlightStyle, Image, ImageCacheError, ImageFormat,
    ImageSource, InteractiveElement, InteractiveText, IntoElement, ParentElement, Resource, Role,
    SharedString, SharedUri, StatefulInteractiveElement, StrikethroughStyle, StyleRefinement,
    Styled, StyledText, Window,
    base::text::{
        MarkdownExtensions, MarkdownNode, MarkdownParseContext, MarkdownPlugin, TextViewStyle,
        markdown_ast::Node,
    },
    div, img, px, relative, rems,
};
use russmd_core::diagram::{Cache, DiagramTheme};
use russmd_core::reading::{self, END_OF_NOTE, ImageTarget, MERMAID};
use russmd_core::theme::ThemeTokens;

use crate::actions::{EnlargeDiagram, OpenLink};
use crate::theme::{MONO, NoteType, Palette, SERIF};

/// The space below the last line of a note: 60, less the gap the last block leaves.
const SPACE_BELOW: f32 = 54.;
/// The gap between blocks, which the design gives as 6 above and below a paragraph.
const BLOCK_GAP: f32 = 6.;
/// The clear space `merman` leaves round a diagram inside its own picture.
const DIAGRAM_INSET: f32 = 8.;
/// The font diagrams are labelled in. Diagrams are painted from SVG by `resvg`, which
/// finds fonts by family name and does not know the system font's private name.
const DIAGRAM_FONT: &str = "Helvetica Neue";

// ----- Diagrams: the theme and the drawings ----------------------------------------------

/// The diagram theme for the app's theme, and the diagrams drawn so far.
pub struct Diagrams {
    tokens: Option<ThemeTokens>,
    theme: Option<DiagramTheme>,
    cache: Arc<Cache>,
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
        let cache = cx
            .try_global::<Diagrams>()
            .map(|diagrams| diagrams.cache.clone())
            .unwrap_or_default();
        cx.set_global(Diagrams {
            tokens: Some(tokens.clone()),
            theme,
            cache,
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
        }
    }
}

/// Draws diagrams in one theme, keeping what it draws. Cheap to copy and safe to send.
#[derive(Clone)]
pub struct Painter {
    theme: Option<DiagramTheme>,
    cache: Arc<Cache>,
}

impl Painter {
    /// A number that changes when diagrams would be drawn differently.
    pub fn key(&self) -> u64 {
        self.theme
            .as_ref()
            .map(DiagramTheme::key)
            .unwrap_or_default()
    }

    /// The drawing of `source`, made now if it has not been made in this theme before.
    pub fn draw(&self, source: &str) -> Arc<russmd_core::diagram::Drawn> {
        match &self.theme {
            Some(theme) => self.cache.get(source, theme),
            None => Arc::new(Err("Diagrams cannot be drawn in this theme".to_owned())),
        }
    }
}

/// A Mermaid block as the read view holds it.
struct DiagramBlock {
    /// Where the block begins in the note as the view was given it: the diagram's own
    /// name among the elements on the sheet, as for a heading.
    at: usize,
    source: SharedString,
    drawn: Result<Picture, SharedString>,
}

struct Picture {
    image: Arc<Image>,
    width: f32,
    height: f32,
}

struct DiagramPlugin {
    painter: Painter,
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
                            .aria_label("Diagram")
                            .aria_description("Shows the diagram larger")
                            .w(px(picture.width))
                            .max_w_full()
                            .cursor_pointer()
                            .child(
                                img(ImageSource::Image(picture.image.clone()))
                                    .w_full()
                                    .aspect_ratio(picture.width / picture.height),
                            )
                            .on_click(move |_, window, cx| {
                                window.dispatch_action(
                                    Box::new(EnlargeDiagram {
                                        source: source.clone(),
                                    }),
                                    cx,
                                );
                            }),
                    )
            }
            // The source as a code block, with what the parser said beneath it.
            Err(error) => div()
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
                        .children(block.source.lines().map(|line| {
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
                ),
        }
    }
}

/// Where a block begins in the note as the view was given it. The view parses a long
/// note in pieces, and a block's position is counted within its piece.
fn place(cx: &MarkdownParseContext<'_>, start: Option<usize>) -> usize {
    cx.offset() + start.unwrap_or(0)
}

// ----- Second-level headings --------------------------------------------------------------

/// A heading's text, flattened to one string with its marks as ranges.
#[derive(Default)]
struct HeadingLine {
    /// Where the heading begins in the note as the view was given it. It is the
    /// heading's own name among the elements on the sheet: two headings that shared a
    /// name would share what GPUI keeps for one, and its accessibility tree, which
    /// names every element once, would drop the second (and stop a debug build).
    at: usize,
    text: String,
    marks: Vec<(Range<usize>, Mark)>,
    links: Vec<(Range<usize>, SharedString)>,
    /// Nothing but white space comes before it in the note.
    first: bool,
}

#[derive(Clone, Copy)]
enum Mark {
    Strong,
    Emphasis,
    Strike,
    Code,
}

impl HeadingLine {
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
            for child in children {
                self.push(child);
            }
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

struct HeadingPlugin;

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
        for child in &heading.children {
            line.push(child);
        }
        line.first = cx.offset() == 0
            && heading.position.as_ref().is_some_and(|position| {
                cx.source()
                    .get(..position.start.offset)
                    .is_some_and(|before| before.trim().is_empty())
            });
        let text = line.text.clone();
        Some(MarkdownNode::new(self.name().to_owned(), line).text(text))
    }

    fn render(&self, node: &MarkdownNode, _: &mut Window, cx: &mut App) -> impl IntoElement {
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
        let text =
            StyledText::new(SharedString::from(line.text.clone())).with_highlights(highlights);
        let ranges: Vec<Range<usize>> = line.links.iter().map(|(range, _)| range.clone()).collect();
        let addresses: Vec<SharedString> = line
            .links
            .iter()
            .map(|(_, address)| address.clone())
            .collect();
        let text = InteractiveText::new(("heading", line.at), text).on_click(
            ranges,
            move |index, window, cx| {
                if let Some(address) = addresses.get(index) {
                    window.dispatch_action(
                        Box::new(OpenLink {
                            address: address.clone(),
                        }),
                        cx,
                    );
                }
            },
        );
        // 30 above and 6 below (the design document, section 6.2); the block before
        // leaves 6 of the 30 and the view adds the 6 below.
        div()
            .w_full()
            .pt(px(if line.first { 0. } else { 30. - BLOCK_GAP }))
            .flex()
            .items_center()
            .gap(px(12.))
            .font_family(SERIF)
            .text_size(NoteType::global(cx).scaled(19.))
            .line_height(relative(1.3))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(palette.fg)
            .child(div().flex_shrink(1.).min_w_0().child(text))
            .child(div().flex_1().min_w_0().h(px(1.)).bg(palette.hairline))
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

// ----- What the view is given -------------------------------------------------------------

/// The markdown the view understands beyond the Kit's own: front matter, and the three
/// blocks above. `painter` draws the diagrams; a different theme means a new parse.
pub fn extensions(painter: &Painter) -> MarkdownExtensions {
    MarkdownExtensions::default()
        .frontmatter()
        .plugin(DiagramPlugin {
            painter: painter.clone(),
        })
        .plugin(HeadingPlugin)
        .plugin(EndPlugin)
        .parser_revision(painter.key())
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
        .with_heading(move |level| {
            let heading = StyleRefinement::default();
            match level {
                1 => heading
                    .font_family(SERIF)
                    .text_size(note_type.scaled(32.))
                    .line_height(relative(1.18))
                    .font_weight(FontWeight::BOLD)
                    // The gap between blocks is all that follows the title: the mockup's
                    // 4 below it collapses into the 6 above the first paragraph.
                    .pb(px(0.)),
                // Second-level headings are drawn by the plugin; this is what one inside
                // a list or a quotation falls back to.
                2 => heading
                    .font_family(SERIF)
                    .text_size(note_type.scaled(19.))
                    .line_height(relative(1.3))
                    .font_weight(FontWeight::SEMIBOLD),
                3 => heading
                    .font_family(SERIF)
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
        .with_code_block(
            StyleRefinement::default()
                .font_family(MONO)
                .text_size(note_type.scaled(13.5))
                .line_height(relative(1.65))
                .px(px(16.))
                .py(px(14.))
                .mt(px(16. - BLOCK_GAP))
                .rounded(px(10.))
                .border_0(),
        )
}

/// Where the view gets an image from. Only a file inside the notes folder is ever read:
/// an address on the network is not fetched, and anything else is refused too. A refused
/// image, like a missing one, shows the Kit's broken-image mark and its alternative text.
pub fn image(root: &Path, note: &Path, address: &SharedUri) -> ImageSource {
    match reading::image_target(note, address.as_ref()) {
        ImageTarget::File(path) => {
            let path: PathBuf = root.join(path);
            ImageSource::Resource(Resource::Path(Arc::from(path)))
        }
        ImageTarget::Remote | ImageTarget::Other => ImageSource::Custom(Arc::new(|_, _| {
            Some(Err(ImageCacheError::Asset(
                "this image is not a file in the notes folder".into(),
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
