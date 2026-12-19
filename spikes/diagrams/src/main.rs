//! Spike 4: paint `merman` output in a GPUI window three ways and compare.
//!
//!   spike-diagrams [--theme paper-light|paper-dark|dracula] [--route svg|raster|canvas]
//!                  [--set samples|fallback] [--scale N]
//!
//! - `svg`: hand the SVG text to GPUI's `img()`, which rasterises it with `resvg`.
//! - `raster`: rasterise first with the same renderer at a chosen scale, then paint pixels.
//! - `canvas`: paint `merman`'s draw list with GPUI paths, quads and shaped text.
//!
//! Throwaway code. Findings are in docs/development/spikes.md.

use std::{sync::Arc, time::Instant};

use gpui_kit::{
    App, AppContext, Background, Bounds, Context, FontStyle, FontWeight, Hsla, Image, ImageFormat,
    ImageSource, IntoElement, ParentElement, PathBuilder, Pixels, Point, RenderImage, Rgba,
    SharedString, Styled, TaskExt, TextAlign, TextRun, Window, WindowBounds, WindowOptions, canvas,
    div, font, img, point, prelude::*, px, quad, rgb, size,
};
use merman::draw_list::{
    DrawColor, DrawFontFamily, DrawFontStyle, DrawGenericFontFamily, DrawItem, DrawPaint, DrawPath,
    DrawPathCommand, DrawTextAnchor, DrawTextBaseline, DrawTextStyle,
};
use merman::{DrawList, DrawListRequest, OperationControl, Renderer};
use spike_diagrams::{
    DIAGRAMS, DRACULA, PAPER_DARK, PAPER_LIGHT, PROBES, Route, Tokens, compact_defaults, render,
    selection,
};

const FONT: &str = "Helvetica Neue";

#[derive(Clone, Copy, PartialEq)]
enum Paint {
    Svg,
    Raster,
    Canvas,
}

enum Picture {
    Svg(Arc<Image>),
    Raster(Arc<RenderImage>),
    Canvas(Arc<DrawList>),
    Failed(String),
}

struct Entry {
    label: SharedString,
    width: f32,
    height: f32,
    picture: Picture,
}

struct Viewer {
    tokens: Tokens,
    entries: Vec<Entry>,
}

/// The intrinsic size from the root element: `width` and `height` where they are plain
/// numbers (the compact profile), otherwise the last two numbers of `viewBox` (the parity
/// profile writes `width="100%"`).
fn svg_size(svg: &str) -> (f32, f32) {
    let head = &svg[..svg.find('>').unwrap_or(svg.len())];
    let attribute = |name: &str| {
        let start = head.find(&format!(" {name}=\""))? + name.len() + 3;
        let end = head[start..].find('"')? + start;
        Some(&head[start..end])
    };
    let number = |name: &str| attribute(name)?.trim_end_matches("px").parse::<f32>().ok();
    if let (Some(width), Some(height)) = (number("width"), number("height")) {
        return (width, height);
    }
    let view_box: Vec<f32> = attribute("viewBox")
        .unwrap_or_default()
        .split([' ', ','])
        .filter_map(|part| part.parse().ok())
        .collect();
    match view_box.as_slice() {
        [_, _, width, height] => (*width, *height),
        _ => (600., 300.),
    }
}

fn draw_list(source: &str, tokens: &Tokens) -> Result<DrawList, String> {
    let theme = selection(tokens, FONT, "curved", "filled")?;
    let request = DrawListRequest::default()
        .with_expand_markers(true)
        .with_native_theme(theme);
    Renderer::new()
        .with_presentation_engine(merman::MermaidEngine::new().with_site_config(
            merman::SourcePresentationConfig::from_value(compact_defaults()),
        ))
        .render_draw_list_with(source, request, OperationControl::new())
        .map_err(|error| error.to_string())
}

fn colour(colour: &DrawColor) -> Hsla {
    Rgba {
        r: colour.red as f32 / 255.,
        g: colour.green as f32 / 255.,
        b: colour.blue as f32 / 255.,
        a: colour.alpha as f32,
    }
    .into()
}

/// Maps diagram coordinates into the element's bounds.
#[derive(Clone, Copy)]
struct Space {
    origin: Point<Pixels>,
    scale: f32,
    dx: f32,
    dy: f32,
}

impl Space {
    fn at(&self, p: [f64; 2]) -> Point<Pixels> {
        point(
            self.origin.x + px((p[0] as f32 + self.dx) * self.scale),
            self.origin.y + px((p[1] as f32 + self.dy) * self.scale),
        )
    }

    fn len(&self, value: f64) -> Pixels {
        px(value as f32 * self.scale)
    }
}

fn trace(builder: &mut PathBuilder, commands: &[DrawPathCommand], space: &Space) {
    for command in commands {
        match command {
            DrawPathCommand::MoveTo { end } => builder.move_to(space.at(*end)),
            DrawPathCommand::LineTo { end } => builder.line_to(space.at(*end)),
            DrawPathCommand::QuadTo { control, end } => {
                builder.curve_to(space.at(*end), space.at(*control))
            }
            DrawPathCommand::CubicTo {
                control1,
                control2,
                end,
            } => builder.cubic_bezier_to(space.at(*end), space.at(*control1), space.at(*control2)),
            DrawPathCommand::ArcTo {
                radii,
                x_axis_rotation_deg,
                large_arc,
                clockwise,
                end,
            } => builder.arc_to(
                point(space.len(radii[0]), space.len(radii[1])),
                px(*x_axis_rotation_deg as f32),
                *large_arc,
                *clockwise,
                space.at(*end),
            ),
            DrawPathCommand::Close => builder.close(),
        }
    }
}

fn paint_commands(
    commands: &[DrawPathCommand],
    paint: &DrawPaint,
    space: &Space,
    window: &mut Window,
) {
    if let Some(fill) = &paint.fill {
        let mut builder = PathBuilder::fill();
        trace(&mut builder, commands, space);
        if let Ok(path) = builder.build() {
            window.paint_path(path, Background::from(colour(fill)));
        }
    }
    if let Some(stroke) = &paint.stroke {
        let mut builder = PathBuilder::stroke(space.len(stroke.width));
        if let Some(dash) = stroke.dash {
            builder = builder.dash_array(&[space.len(dash[0]), space.len(dash[1])]);
        }
        trace(&mut builder, commands, space);
        if let Ok(path) = builder.build() {
            window.paint_path(path, Background::from(colour(&stroke.color)));
        }
    }
}

fn paint_path(path: &DrawPath, space: &Space, window: &mut Window) {
    paint_commands(&path.commands, &path.paint, space, window);
}

fn ellipse(center: [f64; 2], radii: [f64; 2]) -> Vec<DrawPathCommand> {
    let [cx, cy] = center;
    let [rx, ry] = radii;
    let arc = |end: [f64; 2]| DrawPathCommand::ArcTo {
        radii,
        x_axis_rotation_deg: 0.,
        large_arc: false,
        clockwise: true,
        end,
    };
    vec![
        DrawPathCommand::MoveTo { end: [cx + rx, cy] },
        arc([cx, cy + ry]),
        arc([cx - rx, cy]),
        arc([cx, cy - ry]),
        arc([cx + rx, cy]),
        DrawPathCommand::Close,
    ]
}

#[allow(clippy::too_many_arguments)]
fn paint_text(
    text: &str,
    position: [f64; 2],
    dy: f64,
    anchor: DrawTextAnchor,
    baseline: DrawTextBaseline,
    style: &DrawTextStyle,
    space: &Space,
    window: &mut Window,
    cx: &mut App,
) {
    if text.is_empty() {
        return;
    }
    let family = style
        .families
        .iter()
        .map(|family| match family {
            DrawFontFamily::Named(name) => name.clone(),
            DrawFontFamily::Generic(DrawGenericFontFamily::Monospace) => "Menlo".into(),
            DrawFontFamily::Generic(DrawGenericFontFamily::Serif) => "Georgia".into(),
            DrawFontFamily::Generic(_) => ".SystemUIFont".into(),
        })
        .next()
        .unwrap_or_else(|| ".SystemUIFont".into());
    let mut face = font(SharedString::from(family));
    face.weight = FontWeight(style.weight.unwrap_or(400) as f32);
    if !matches!(style.style, DrawFontStyle::Normal) {
        face.style = FontStyle::Italic;
    }
    let size = space.len(style.size);
    let run = TextRun {
        len: text.len(),
        font: face,
        color: colour(&style.fill),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line =
        window
            .text_system()
            .shape_line(SharedString::from(text.to_owned()), size, &[run], None);
    let at = space.at([position[0], position[1] + dy]);
    let x = match anchor {
        DrawTextAnchor::Start => at.x,
        DrawTextAnchor::Middle => at.x - line.width / 2.,
        DrawTextAnchor::End => at.x - line.width,
    };
    // `at.y` is where the given baseline sits; the line is painted from its top.
    let top = match baseline {
        DrawTextBaseline::Alphabetic => at.y - line.ascent,
        DrawTextBaseline::Central | DrawTextBaseline::Middle => {
            at.y - (line.ascent + line.descent) / 2.
        }
    };
    let _ = line.paint(
        point(x, top),
        line.ascent + line.descent,
        TextAlign::Left,
        None,
        window,
        cx,
    );
}

/// Paints the draw list. Not handled, and counted instead: group transforms, opacity and
/// clips, per-path clips, and the cut-out windows that keep an edge clear of its label.
fn paint_draw_list(list: &DrawList, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    let view = list.viewport().view_box;
    let space = Space {
        origin: bounds.origin,
        scale: f32::from(bounds.size.width) / view.width as f32,
        dx: -view.x as f32,
        dy: -view.y as f32,
    };
    for group in list.groups() {
        for item in &group.items {
            match item {
                DrawItem::Rect {
                    bounds,
                    radius,
                    paint,
                } => {
                    let rect = Bounds::new(
                        space.at([bounds.x, bounds.y]),
                        size(space.len(bounds.width), space.len(bounds.height)),
                    );
                    let fill = paint.fill.as_ref().map(colour).unwrap_or_default();
                    let (width, stroke) = paint
                        .stroke
                        .as_ref()
                        .map(|stroke| (space.len(stroke.width), colour(&stroke.color)))
                        .unwrap_or((px(0.), Hsla::default()));
                    window.paint_quad(quad(
                        rect,
                        space.len(*radius),
                        fill,
                        width,
                        stroke,
                        Default::default(),
                    ));
                }
                DrawItem::Circle {
                    center,
                    radius,
                    paint,
                } => paint_commands(&ellipse(*center, [*radius, *radius]), paint, &space, window),
                DrawItem::Ellipse {
                    center,
                    radii,
                    paint,
                } => paint_commands(&ellipse(*center, *radii), paint, &space, window),
                DrawItem::Polygon { points, paint } => {
                    let mut commands: Vec<DrawPathCommand> = points
                        .iter()
                        .enumerate()
                        .map(|(index, end)| {
                            if index == 0 {
                                DrawPathCommand::MoveTo { end: *end }
                            } else {
                                DrawPathCommand::LineTo { end: *end }
                            }
                        })
                        .collect();
                    commands.push(DrawPathCommand::Close);
                    paint_commands(&commands, paint, &space, window);
                }
                DrawItem::Path(path) => paint_path(path, &space, window),
                DrawItem::WindowedPath { path, .. } => paint_path(path, &space, window),
                DrawItem::Text(text) => paint_text(
                    &text.text,
                    text.position,
                    text.dy,
                    text.anchor,
                    text.baseline,
                    &text.style,
                    &space,
                    window,
                    cx,
                ),
                DrawItem::TextRuns(runs) => {
                    for run in &runs.runs {
                        paint_text(
                            &run.text,
                            run.position,
                            run.dy,
                            runs.anchor,
                            runs.baseline,
                            &runs.style,
                            &space,
                            window,
                            cx,
                        );
                    }
                }
            }
        }
    }
}

/// What the minimal painter above leaves out, counted across a draw list.
fn unhandled(list: &DrawList) -> String {
    let (mut transforms, mut opacity, mut clips, mut windows, mut path_clips) = (0, 0, 0, 0, 0);
    let mut items = 0;
    for group in list.groups() {
        if let Some(effects) = &group.effects {
            transforms += usize::from(effects.transform.is_some());
            opacity += usize::from(effects.opacity.is_some());
            clips += usize::from(effects.clip.is_some());
        }
        for item in &group.items {
            items += 1;
            match item {
                DrawItem::WindowedPath { .. } => windows += 1,
                DrawItem::Path(path) if !path.clips.is_empty() => path_clips += 1,
                _ => {}
            }
        }
    }
    format!(
        "{} groups, {items} items, {} markers; unhandled: {transforms} group transforms, \
         {opacity} opacities, {clips} group clips, {path_clips} path clips, {windows} windowed paths, \
         {} edge overlay layers",
        list.groups().len(),
        list.markers().len(),
        list.edge_layers().paths.iter().map(Vec::len).sum::<usize>(),
    )
}

impl Render for Viewer {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let column = 760.;
        div()
            .id("diagrams")
            .size_full()
            .overflow_y_scroll()
            .bg(rgb(self.tokens.bg))
            .text_color(rgb(self.tokens.muted))
            .text_size(px(12.))
            .child(
                div()
                    .mx_auto()
                    .w(px(column))
                    .py_6()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .children(self.entries.iter().map(|entry| {
                        let scale = (column / entry.width).min(1.);
                        let (w, h) = (px(entry.width * scale), px(entry.height * scale));
                        let picture = match &entry.picture {
                            Picture::Svg(image) => img(ImageSource::Image(image.clone()))
                                .w(w)
                                .h(h)
                                .into_any_element(),
                            Picture::Raster(image) => img(ImageSource::Render(image.clone()))
                                .w(w)
                                .h(h)
                                .into_any_element(),
                            Picture::Canvas(list) => {
                                let list = list.clone();
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, _, window, cx| {
                                        paint_draw_list(&list, bounds, window, cx)
                                    },
                                )
                                .w(w)
                                .h(h)
                                .into_any_element()
                            }
                            Picture::Failed(error) => div().child(error.clone()).into_any_element(),
                        };
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(entry.label.clone())
                            .child(picture)
                    })),
            )
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| {
        args.iter()
            .position(|arg| arg == flag)
            .and_then(|index| args.get(index + 1))
            .cloned()
    };
    let tokens = match value("--theme").as_deref() {
        Some("paper-dark") => PAPER_DARK,
        Some("dracula") => DRACULA,
        _ => PAPER_LIGHT,
    };
    let paint = match value("--route").as_deref() {
        Some("raster") => Paint::Raster,
        Some("canvas") => Paint::Canvas,
        _ => Paint::Svg,
    };
    let fallback = value("--set").as_deref() == Some("fallback");
    let scale = value("--scale")
        .and_then(|scale| scale.parse::<f32>().ok())
        .unwrap_or(1.);

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            let theme = match selection(&tokens, FONT, "curved", "filled") {
                Ok(theme) => Route::Native(theme),
                Err(error) => {
                    eprintln!("{error}");
                    cx.quit();
                    return;
                }
            };
            let sources: Vec<(&str, &str)> = if fallback {
                PROBES.to_vec()
            } else {
                DIAGRAMS.to_vec()
            };
            let renderer = cx.svg_renderer();
            let mut entries = Vec::new();
            for (name, source) in sources {
                let started = Instant::now();
                // Auto profile: compact where it can, the other emitter where it is built in.
                let svg = render(source, &theme, &format!("v-{}", entries.len()), true, false);
                let took_render = started.elapsed();
                let entry = match svg {
                    Err(error) => Entry {
                        label: format!("{name}: {error}").into(),
                        width: 600.,
                        height: 20.,
                        picture: Picture::Failed(error),
                    },
                    Ok(svg) => {
                        let (width, height) = svg_size(&svg);
                        let compact = !svg.contains("<style");
                        let (picture, note) = match paint {
                            Paint::Svg => (
                                Picture::Svg(Arc::new(Image::from_bytes(
                                    ImageFormat::Svg,
                                    svg.into_bytes(),
                                ))),
                                String::new(),
                            ),
                            Paint::Raster => {
                                let started = Instant::now();
                                match renderer.render_single_frame(svg.as_bytes(), scale) {
                                    Ok(image) => {
                                        let pixels = image.size(0);
                                        (
                                            Picture::Raster(image),
                                            format!(
                                                ", rasterised to {}x{} in {:.2?}",
                                                pixels.width.0,
                                                pixels.height.0,
                                                started.elapsed()
                                            ),
                                        )
                                    }
                                    Err(error) => {
                                        (Picture::Failed(error.to_string()), String::new())
                                    }
                                }
                            }
                            Paint::Canvas => {
                                let started = Instant::now();
                                match draw_list(source, &tokens) {
                                    Ok(list) => {
                                        let note = format!(
                                            ", draw list in {:.2?}: {}",
                                            started.elapsed(),
                                            unhandled(&list)
                                        );
                                        (Picture::Canvas(Arc::new(list)), note)
                                    }
                                    Err(error) => (Picture::Failed(error), String::new()),
                                }
                            }
                        };
                        let label = format!(
                            "{name} ({}, {width:.0}x{height:.0}, SVG in {took_render:.2?}{note})",
                            if compact { "compact" } else { "parity" },
                        );
                        eprintln!("diagrams: {label}");
                        Entry {
                            label: label.into(),
                            width,
                            height,
                            picture,
                        }
                    }
                };
                entries.push(entry);
            }

            let bounds = Bounds::centered(None, size(px(860.), px(900.)), cx);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                cx,
                move |_, cx| cx.new(|_| Viewer { tokens, entries }),
            )
            .detach_and_log_err(cx);
        });
}
