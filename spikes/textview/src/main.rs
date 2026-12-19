//! Spike 3: what GPUI Kit's `TextView` renders, and whether a block plugin can replace a
//! fenced code block with an element of ours.
//!
//! Usage: spike-textview <path to a markdown note>
//!
//! Throwaway code. Findings are in docs/development/spikes.md.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use gpui_kit::{
    App, AppContext, Bounds, Context, FontWeight, ImageSource, InteractiveElement, IntoElement,
    ParentElement, Render, Resource, StatefulInteractiveElement, StyleRefinement, Styled, TaskExt,
    TitlebarOptions, WeakEntity, Window, WindowBounds, WindowOptions,
    base::text::{
        MarkdownExtensions, MarkdownNode, MarkdownParseContext, MarkdownPlugin, TextView,
        TextViewStyle, markdown_ast,
    },
    component::ActiveTheme,
    div, px, relative, size,
};

/// Claims fenced code blocks marked `mermaid` and draws something of its own in their place.
/// The real diagram is spike 4; here a labelled box proves the replacement works.
struct MermaidPlugin;

impl MarkdownPlugin for MermaidPlugin {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        "mermaid"
    }

    fn parse(
        &self,
        node: &markdown_ast::Node,
        _: &MarkdownParseContext<'_>,
    ) -> Option<MarkdownNode> {
        let markdown_ast::Node::Code(code) = node else {
            return None;
        };
        if code.lang.as_deref() != Some("mermaid") {
            return None;
        }
        eprintln!(
            "plugin: claimed a mermaid block of {} bytes",
            code.value.len()
        );
        Some(MarkdownNode::new("mermaid", code.value.clone()).text(code.value.clone()))
    }

    fn render(&self, node: &MarkdownNode, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let source = node.data::<String>().cloned().unwrap_or_default();
        div()
            .w_full()
            .my(px(16.))
            .p(px(16.))
            .rounded(px(10.))
            .border_1()
            .border_color(cx.theme().foreground.opacity(0.3))
            .text_color(cx.theme().foreground)
            .child(format!(
                "Our own element in place of a mermaid block ({} lines of source)",
                source.lines().count()
            ))
    }
}

/// Shows one line in each candidate family name, to find which name reaches the system serif.
struct Fonts;

const CANDIDATES: [&str; 7] = [
    ".SystemUIFont",
    "New York",
    ".New York",
    ".AppleSystemUIFontSerif",
    ".NewYork-Regular",
    "Iowan Old Style",
    "Georgia",
];

impl Render for Fonts {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .children(CANDIDATES.iter().map(|name| {
                div()
                    .font_family(*name)
                    .text_size(px(26.))
                    .font_weight(FontWeight::BOLD)
                    .child(format!("{name}: Saturday 19 December Rag"))
            }))
    }
}

struct Reader {
    note: PathBuf,
    source: String,
}

impl Render for Reader {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let note_dir: Arc<Path> = self
            .note
            .parent()
            .map(Arc::from)
            .unwrap_or_else(|| Arc::from(Path::new(".")));
        let this: WeakEntity<Reader> = cx.weak_entity();

        // Headings from the design document, section 6.2: serif, 32 and 19.
        // The Base `TextView` is used directly: its style takes a full refinement per
        // heading level (font family included). The component-level wrapper only takes a
        // heading font size.
        let base_theme = gpui_kit::base::Theme::global(cx);
        let style = TextViewStyle::from_theme(&base_theme).with_heading(|level| {
            let mut heading = StyleRefinement::default().font_family(".AppleSystemUIFontSerif");
            heading = match level {
                1 => heading.text_size(px(32.)).font_weight(FontWeight::BOLD),
                _ => heading.text_size(px(19.)).font_weight(FontWeight::SEMIBOLD),
            };
            heading
        });

        let view = TextView::markdown("note", self.source.clone())
            .style(style)
            .selectable(true)
            .markdown_extensions(
                MarkdownExtensions::default()
                    .frontmatter()
                    .plugin(MermaidPlugin),
            )
            .image_source(move |uri| {
                // Resolve a relative link against the note's own folder, as the app will.
                let raw: &str = uri.as_ref();
                if raw.contains("://") {
                    return ImageSource::Resource(Resource::Uri(uri.clone()));
                }
                let path = note_dir.join(raw);
                eprintln!("image: {raw} -> {}", path.display());
                ImageSource::Resource(Resource::Path(Arc::from(path)))
            })
            .on_task_toggle(move |event, _, cx| {
                let marker = event.marker_range();
                let checked = event.checked();
                eprintln!("task: toggle at {marker:?} to checked={checked}");
                let _ = this.update(cx, |reader, cx| {
                    reader
                        .source
                        .replace_range(marker, if checked { "[x]" } else { "[ ]" });
                    cx.notify();
                });
            })
            .on_link_click(|link, _, _, _| {
                eprintln!("link: clicked {link:?}");
            });

        div()
            .id("scroll")
            .size_full()
            .overflow_y_scroll()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                div()
                    .mx_auto()
                    .w(px(640.))
                    .pt(px(30.))
                    .pb(px(60.))
                    .text_size(px(16.))
                    .line_height(relative(1.72))
                    .child(view),
            )
    }
}

fn main() {
    let Some(note) = std::env::args().nth(1).map(PathBuf::from) else {
        eprintln!("usage: spike-textview <note.md>");
        return;
    };
    if note.as_os_str() == "--fonts" {
        gpui_kit::application().run(|cx: &mut App| {
            gpui_kit::init(cx);
            let bounds = Bounds::centered(None, size(px(900.), px(420.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, |_, cx| cx.new(|_| Fonts)).detach_and_log_err(cx);
        });
        return;
    }
    let source = match std::fs::read_to_string(&note) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("could not read {}: {error}", note.display());
            return;
        }
    };
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            let bounds = Bounds::centered(None, size(px(900.), px(1100.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Spike 3: read view".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, move |_, cx| {
                cx.new(|_| Reader { note, source })
            })
            .detach_and_log_err(cx);
        });
}
