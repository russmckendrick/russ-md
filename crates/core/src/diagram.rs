//! Mermaid diagrams: source to a drawing, in the note's theme colours.
//!
//! `merman` does the work, in this process, with no browser and no network (the plan,
//! section 5.6). This module builds the `merman` theme from the nine theme colours (the
//! design document, section 7.7), sets the host options the renderer needs, and keeps
//! what it has drawn, so a diagram is laid out once per theme however often it is shown.
//!
//! Rendering takes from a fraction of a millisecond to a few milliseconds a diagram. It
//! is called off the main thread.

use crate::lang;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex};

use merman::theme::{Appearance as DiagramAppearance, ThemeCompiler, ThemeSelection};
use merman::{OperationControl, RenderOutput, RenderRequest, Renderer, SvgRequest};

use crate::colour::Rgb;
use crate::theme::{Appearance, ThemeTokens};

/// A drawn diagram.
#[derive(Clone, Debug, PartialEq)]
pub struct Diagram {
    /// The drawing, as an SVG document.
    pub svg: String,
    /// Its natural size in points.
    pub width: f32,
    pub height: f32,
}

/// A drawing, or the reason there is none, in words that can be shown under the source.
pub type Drawn = Result<Diagram, String>;

/// The colours and fonts diagrams are drawn in, made from a theme.
#[derive(Clone)]
pub struct DiagramTheme {
    selection: ThemeSelection,
    key: u64,
}

impl DiagramTheme {
    /// Builds the diagram theme for `tokens`, with labels in `font`.
    ///
    /// An error here means the theme document this module writes was refused by `merman`,
    /// which is a fault in the app and not in a note.
    pub fn new(tokens: &ThemeTokens, font: &str) -> Result<Self, String> {
        let document = theme_document(tokens, font);
        let appearance = match tokens.appearance {
            Appearance::Light => DiagramAppearance::Light,
            Appearance::Dark => DiagramAppearance::Dark,
        };
        let theme = ThemeCompiler::new()
            .compile_json(document.as_bytes(), Some(appearance))
            .map_err(|error| format!("the diagram theme did not compile: {error}"))?;
        let mut hasher = DefaultHasher::new();
        document.hash(&mut hasher);
        Ok(DiagramTheme {
            selection: ThemeSelection::compiled(theme),
            key: hasher.finish(),
        })
    }

    /// A number that differs between themes that draw differently.
    pub fn key(&self) -> u64 {
        self.key
    }
}

/// The `merman` theme document for a theme: every colour in a diagram comes from here.
///
/// Lines and text are `fg`, node fills the code-block background, borders a stronger
/// hairline, emphasis a wash of the accent, and the series colours of charts the accent
/// and the four syntax colours. The four status colours, which `merman` would otherwise
/// take from its own preset (an amber in Gantt charts), are mapped to tokens too.
fn theme_document(tokens: &ThemeTokens, font: &str) -> String {
    let derived = tokens.derived();
    let over = |colour: Rgb, weight: f32| colour.mix(tokens.bg, weight).to_string();
    let wash = |colour: Rgb| over(colour, 0.18);
    // Bars that carry a label (an active or a critical task in a Gantt chart) are filled
    // with a status colour. At full strength `merman` writes the label in white or black;
    // at this strength it keeps the text colour.
    let strong = |colour: Rgb| over(colour, 0.35);
    let appearance = match tokens.appearance {
        Appearance::Light => "light",
        Appearance::Dark => "dark",
    };
    let surface = derived.code_background.to_string();
    serde_json::json!({
        "schema_version": 2,
        "id": "russmd",
        "extends": "studio",
        "default_appearance": appearance,
        "typography": {
            "sans": [font, "Helvetica Neue", "Arial", "sans-serif"],
            "mono": ["Menlo", "monospace"],
            "serif": ["Georgia", "serif"],
            "body_family": "sans",
            "title_family": "sans",
            "code_family": "mono",
            "base_size_px": 14,
            "title_weight": 600,
            "label_weight": 400
        },
        "form": {
            "radius": 8,
            "container_radius": 10,
            "stroke_width": 1.2,
            "connector_width": 1.2,
            "edge_style": "curved",
            "marker_style": "filled",
            "edge_label_bg": "canvas",
            "elevation": "flat"
        },
        "appearances": {
            appearance: {
                "seed": {
                    "canvas": "transparent",
                    "surface": surface,
                    "ink": tokens.fg.to_string(),
                    "accent": tokens.accent.to_string(),
                    "callout": over(tokens.accent, 0.12)
                },
                "roles": {
                    "surface.node": surface,
                    "surface.container": over(tokens.panel, 0.25),
                    "surface.emphasis": wash(tokens.accent),
                    "stroke.border": over(tokens.fg, 0.3),
                    "stroke.connector": derived.secondary.to_string(),
                    "stroke.guide": over(tokens.fg, 0.1),
                    "text.primary": tokens.fg.to_string(),
                    "text.title": tokens.fg.to_string(),
                    "text.muted": tokens.muted.to_string(),
                    "text.callout": tokens.fg.to_string(),
                    "text.on_emphasis": tokens.fg.to_string(),
                    "status.info": strong(tokens.accent),
                    "status.success": strong(tokens.string),
                    "status.warn": tokens.type_.to_string(),
                    "status.danger": strong(tokens.keyword)
                },
                "canvas": { "textures": [] },
                "data": {
                    "ink": [
                        tokens.accent.to_string(),
                        tokens.keyword.to_string(),
                        tokens.string.to_string(),
                        tokens.type_.to_string(),
                        tokens.function.to_string()
                    ],
                    "fill": [
                        wash(tokens.accent),
                        wash(tokens.keyword),
                        wash(tokens.string),
                        wash(tokens.type_),
                        wash(tokens.function)
                    ],
                    "fill_ink": tokens.fg.to_string()
                }
            }
        }
    })
    .to_string()
}

/// What the renderer is told once, whatever the diagram: the classic look, and labels as
/// SVG text, because the SVG is painted by `resvg`, which draws no HTML.
fn host_config() -> serde_json::Value {
    serde_json::json!({
        "look": "classic",
        "htmlLabels": false,
        "flowchart": { "htmlLabels": false, "curve": "basis" },
        "class": { "htmlLabels": false },
        "state": { "htmlLabels": false }
    })
}

fn renderer() -> Renderer {
    Renderer::new().with_presentation_engine(
        merman::MermaidEngine::new()
            .with_site_config(merman::SourcePresentationConfig::from_value(host_config())),
    )
}

/// What a drawing is asked for with. Where things are is asked for with the same, or it
/// would be where they are in some other drawing.
fn request(theme: &DiagramTheme, id: &str) -> SvgRequest {
    let mut request = SvgRequest::default().with_native_theme(theme.selection.clone());
    request.options.diagram_id = Some(id.to_owned());
    request
}

/// Where the parts of a diagram are in its drawing, as `merman` laid it out: its own
/// account of it, moved so that the drawing's top left corner is nought.
pub(crate) fn layout(source: &str, theme: &DiagramTheme) -> Result<serde_json::Value, String> {
    let laid = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut out = Vec::new();
        renderer()
            .write_layout_json(
                RenderRequest::layout_json(
                    source,
                    OperationControl::new(),
                    request(theme, "diagram"),
                ),
                &mut out,
                false,
            )
            .map(|drawn| drawn.then_some(out))
    }));
    match laid {
        Ok(Ok(Some(out))) => serde_json::from_slice::<serde_json::Value>(&out)
            .ok()
            .and_then(|laid| laid.get("layout")?.as_object()?.values().next().cloned())
            .ok_or_else(|| lang::diagrams::the_diagram_was_laid_out_in().to_owned()),
        Ok(Ok(None)) => Err(lang::diagrams::this_is_not_a_kind_of().to_owned()),
        Ok(Err(error)) => Err(error.to_string()),
        Err(_) => Err(lang::diagrams::the_diagram_could_not_be_laid().to_owned()),
    }
}

/// Where a drawing's own coordinates begin, from its `viewBox`.
pub(crate) fn origin(svg: &str) -> Option<(f32, f32)> {
    let tag = &svg[svg.find("<svg")?..];
    let tag = &tag[..tag.find('>')?];
    let value = &tag[tag.find(" viewBox=\"")? + 10..];
    let mut numbers = value[..value.find('"')?]
        .split([' ', ','])
        .filter_map(|part| part.parse().ok());
    Some((numbers.next()?, numbers.next()?))
}

/// Draws one diagram. The error is the parser's own message, ready to show.
pub fn render(source: &str, theme: &DiagramTheme) -> Drawn {
    render_as(source, theme, "diagram")
}

/// Draws one diagram whose SVG is known by `id`. The marks and styles inside a drawing
/// are named after its id, so drawings that share a page, as in an exported note, each
/// need their own.
pub fn render_as(source: &str, theme: &DiagramTheme, id: &str) -> Drawn {
    // A diagram is the user's text, and `merman` is young: a panic inside it must show as
    // a diagram that could not be drawn, not end the app.
    let drawn = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        renderer().render(RenderRequest::svg(
            source,
            OperationControl::new(),
            request(theme, id),
        ))
    }));
    match drawn {
        Ok(Ok(RenderOutput::Svg(Some(svg)))) => {
            let svg = svg.svg().to_owned();
            match svg_size(&svg) {
                Some((width, height)) => Ok(Diagram { svg, width, height }),
                None => Err(lang::diagrams::the_diagram_was_drawn_without_a().to_owned()),
            }
        }
        Ok(Ok(_)) => Err(lang::diagrams::this_is_not_a_kind_of().to_owned()),
        Ok(Err(error)) => Err(error.to_string()),
        Err(_) => Err(lang::diagrams::the_diagram_could_not_be_drawn().to_owned()),
    }
}

/// The natural size of an SVG document: its `width` and `height` where they are plain
/// numbers, and otherwise the size of its `viewBox`.
fn svg_size(svg: &str) -> Option<(f32, f32)> {
    let tag = &svg[svg.find("<svg")?..];
    let tag = &tag[..tag.find('>')?];
    let attribute = |name: &str| {
        let start = tag.find(&format!(" {name}=\""))? + name.len() + 3;
        let value = &tag[start..];
        Some(&value[..value.find('"')?])
    };
    let length = |name: &str| {
        attribute(name)?
            .trim_end_matches("px")
            .parse::<f32>()
            .ok()
            .filter(|value| *value > 0.0)
    };
    if let (Some(width), Some(height)) = (length("width"), length("height")) {
        return Some((width, height));
    }
    let view_box: Vec<f32> = attribute("viewBox")?
        .split([' ', ','])
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse().ok())
        .collect();
    match view_box.as_slice() {
        [_, _, width, height] if *width > 0.0 && *height > 0.0 => Some((*width, *height)),
        _ => None,
    }
}

/// The diagrams drawn so far, by source and theme. Shared between threads.
#[derive(Default)]
pub struct Cache {
    drawn: Mutex<HashMap<(u64, u64), Arc<Drawn>>>,
}

/// More drawings than this and the cache starts again: a long session that edits one
/// diagram many times must not keep every version.
const CACHE_LIMIT: usize = 256;

impl Cache {
    pub fn new() -> Self {
        Self::default()
    }

    /// The drawing of `source` in `theme`, made now if it has not been made before.
    pub fn get(&self, source: &str, theme: &DiagramTheme) -> Arc<Drawn> {
        let mut hasher = DefaultHasher::new();
        source.hash(&mut hasher);
        let key = (hasher.finish(), theme.key());
        if let Some(drawn) = self.lock().get(&key) {
            return drawn.clone();
        }
        // Drawn outside the lock, so two threads may draw the same diagram once each.
        let drawn = Arc::new(render(source, theme));
        let mut cache = self.lock();
        if cache.len() >= CACHE_LIMIT {
            cache.clear();
        }
        cache.insert(key, drawn.clone());
        drawn
    }

    /// How many drawings are held.
    pub fn len(&self) -> usize {
        self.lock().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<(u64, u64), Arc<Drawn>>> {
        // A panic while the lock was held cannot leave the map half-written in a way that
        // matters: every entry is complete or absent.
        self.drawn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Accent;

    const FLOWCHART: &str = "flowchart TD\n    a[\"Start\"] --> b{\"Ready?\"}\n    b -- Yes --> c[\"Go\"]\n    b -. No .-> a\n";

    fn theme(tokens: &ThemeTokens) -> DiagramTheme {
        match DiagramTheme::new(tokens, "Helvetica Neue") {
            Ok(theme) => theme,
            Err(error) => panic!("{error}"),
        }
    }

    fn colours(svg: &str) -> Vec<String> {
        let mut found: Vec<String> = svg
            .match_indices('#')
            .filter_map(|(at, _)| svg.get(at..at + 7))
            .filter(|colour| colour[1..].chars().all(|c| c.is_ascii_hexdigit()))
            .map(str::to_ascii_lowercase)
            .collect();
        found.sort();
        found.dedup();
        found
    }

    /// Every colour a theme may put in a diagram: the tokens and their mixes with `bg`.
    fn allowed(tokens: &ThemeTokens) -> Vec<String> {
        let document = theme_document(tokens, "Helvetica Neue");
        let mut allowed = colours(&document);
        allowed.push(tokens.bg.to_string());
        allowed
    }

    #[test]
    fn the_common_kinds_draw_with_a_size() {
        let theme = theme(&ThemeTokens::pro_light(Accent::InkBlue));
        for source in [
            FLOWCHART,
            "sequenceDiagram\n    actor U as User\n    participant S as Server\n    U->>S: Hello\n    loop Every minute\n        S-->>U: Ping\n    end\n",
            "classDiagram\n    class Note {\n        +String title\n        +rename()\n    }\n    Vault \"1\" --> \"*\" Note : holds\n",
            "stateDiagram-v2\n    [*] --> Clean\n    Clean --> Dirty : edit\n    Dirty --> Clean : saved\n",
            "erDiagram\n    FOLDER ||--o{ NOTE : contains\n    NOTE {\n        string title\n    }\n",
            "gantt\n    dateFormat YYYY-MM-DD\n    section One\n    Done task :done, a, 2027-01-04, 3d\n    Active task :active, b, after a, 4d\n    Critical :crit, c, after b, 2d\n",
            "pie title Notes\n    \"Daily\" : 60\n    \"Inbox\" : 40\n",
        ] {
            let drawn = render(source, &theme);
            match drawn {
                Ok(diagram) => {
                    assert!(diagram.svg.starts_with("<svg"), "{source}");
                    assert!(diagram.width > 10.0 && diagram.height > 10.0, "{source}");
                }
                Err(error) => panic!("{source} did not draw: {error}"),
            }
        }
    }

    #[test]
    fn a_broken_diagram_gives_the_parsers_message() {
        let theme = theme(&ThemeTokens::pro_light(Accent::InkBlue));
        let drawn = render("flowchart TD\n    a[\"Unclosed --> b\n", &theme);
        match drawn {
            Ok(_) => panic!("a broken diagram drew"),
            Err(error) => assert!(!error.trim().is_empty()),
        }
        assert!(render("this is not a diagram", &theme).is_err());
        assert!(render("", &theme).is_err());
    }

    #[test]
    fn every_colour_in_a_diagram_comes_from_the_theme() {
        for tokens in [
            ThemeTokens::pro_light(Accent::InkBlue),
            ThemeTokens::pro_dark(Accent::Forest),
        ] {
            let theme = theme(&tokens);
            let allowed = allowed(&tokens);
            for source in [
                FLOWCHART,
                "sequenceDiagram\n    participant A\n    participant B\n    A->>B: Hello\n    Note over A,B: A note\n",
                "gantt\n    dateFormat YYYY-MM-DD\n    section One\n    Done task :done, a, 2027-01-04, 3d\n    Active task :active, b, after a, 4d\n    Critical :crit, c, after b, 2d\n    Ship :milestone, m, after c, 0d\n",
                "pie title Notes\n    \"Daily\" : 60\n    \"Inbox\" : 25\n    \"Work\" : 15\n",
            ] {
                let diagram = match render(source, &theme) {
                    Ok(diagram) => diagram,
                    Err(error) => panic!("{source} did not draw: {error}"),
                };
                for colour in colours(&diagram.svg) {
                    assert!(
                        allowed.contains(&colour),
                        "{colour} in {} is not from {}",
                        source.lines().next().unwrap_or_default(),
                        tokens.name
                    );
                }
            }
        }
    }

    #[test]
    fn themes_draw_differently_and_say_so() {
        let light = theme(&ThemeTokens::pro_light(Accent::InkBlue));
        let dark = theme(&ThemeTokens::pro_dark(Accent::InkBlue));
        let plum = theme(&ThemeTokens::pro_light(Accent::Plum));
        assert_ne!(light.key(), dark.key());
        assert_ne!(light.key(), plum.key());
        assert_eq!(
            light.key(),
            theme(&ThemeTokens::pro_light(Accent::InkBlue)).key()
        );
        let in_light = render(FLOWCHART, &light).map(|diagram| diagram.svg);
        let in_dark = render(FLOWCHART, &dark).map(|diagram| diagram.svg);
        assert!(in_light.is_ok());
        assert_ne!(in_light, in_dark);
    }

    #[test]
    fn the_cache_draws_once_per_source_and_theme() {
        let cache = Cache::new();
        let light = theme(&ThemeTokens::pro_light(Accent::InkBlue));
        let dark = theme(&ThemeTokens::pro_dark(Accent::InkBlue));
        let first = cache.get(FLOWCHART, &light);
        let again = cache.get(FLOWCHART, &light);
        assert!(Arc::ptr_eq(&first, &again));
        assert_eq!(cache.len(), 1);
        let other = cache.get(FLOWCHART, &dark);
        assert!(!Arc::ptr_eq(&first, &other));
        // A failure is kept too, so a broken diagram is not parsed on every frame.
        let broken = cache.get("flowchart TD\n    a[\"Unclosed\n", &light);
        assert!(broken.is_err());
        assert_eq!(cache.len(), 3);
    }

    #[test]
    fn sizes_are_read_from_either_form() {
        assert_eq!(
            svg_size("<svg xmlns=\"x\" width=\"120\" height=\"48.5\" viewBox=\"0 0 1 1\">"),
            Some((120.0, 48.5))
        );
        assert_eq!(
            svg_size("<svg width=\"100%\" viewBox=\"0 0 300 150.25\" style=\"max-width: 300px\">"),
            Some((300.0, 150.25))
        );
        assert_eq!(svg_size("<svg viewBox=\"0 0 0 0\">"), None);
        assert_eq!(svg_size("<p>not an svg</p>"), None);
    }
}
