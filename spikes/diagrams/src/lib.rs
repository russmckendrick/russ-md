#![recursion_limit = "512"]
//! Spike 4, shared parts: the sample diagrams, the nine theme tokens, and the `merman`
//! theme built from them.
//!
//! Throwaway code. Findings are in docs/development/spikes.md.

use merman::theme::{Appearance, ThemeCompiler, ThemeSelection};
use merman::{OperationControl, RenderOutput, RenderRequest, Renderer, SvgRequest};

pub const DIAGRAMS: [(&str, &str); 6] = [
    (
        "flowchart",
        r#"flowchart TD
    change["A file changes on disk"] --> open{"Is it the open note?"}
    open -- No --> refresh["Update the sidebar and note list"]
    open -- Yes --> dirty{"Unsaved edits in the app?"}
    dirty -- No --> reload["Reload in place, keep the cursor"]
    dirty -- Yes --> conflict["Keep the version on disk<br/>Save a conflict copy"]
"#,
    ),
    (
        "sequence",
        r#"sequenceDiagram
    participant User
    participant A as Assistant
    participant S as russmd-mcp
    participant F as Notes folder
    User->>A: What did I agree with Sam?
    A->>S: search_notes
    S->>F: read
    S-->>A: matching lines, with paths
    A-->>User: The answer, naming the note
    Note over S,F: Atomic writes only
"#,
    ),
    (
        "class",
        r#"classDiagram
    class Vault {
        +PathBuf root
        +scan() Vec~Note~
        +watch()
    }
    class Note {
        +String title
        +PathBuf path
        +rename()
    }
    class Index {
        +search(query) Vec~Hit~
    }
    Vault "1" --> "*" Note : holds
    Index ..> Note : reads
"#,
    ),
    (
        "state",
        r#"stateDiagram-v2
    [*] --> Clean
    Clean --> Dirty : edit
    Dirty --> Saving : pause in typing
    Saving --> Clean : written
    Dirty --> Conflict : changed on disk
    Conflict --> Clean : conflict copy saved
    Clean --> [*]
"#,
    ),
    (
        "er",
        r#"erDiagram
    FOLDER ||--o{ NOTE : contains
    NOTE ||--o{ TASK : has
    NOTE }o--o{ NOTE : "links to"
    NOTE {
        string title
        string path
        date modified
    }
    TASK {
        string text
        bool done
    }
"#,
    ),
    (
        "gantt",
        r#"gantt
    title Milestones
    dateFormat YYYY-MM-DD
    section Daily notes
    Folder and shell :m1, 2027-01-04, 14d
    Writing          :m2, after m1, 21d
    Reading          :m3, after m2, 14d
    section Complete
    Search and links :m5, after m3, 14d
    AI access        :m7, after m5, 14d
"#,
    ),
];

/// The nine colours a Russ.MD theme supplies (design document, section 5.1).
#[derive(Clone, Copy)]
pub struct Tokens {
    pub name: &'static str,
    pub dark: bool,
    pub bg: u32,
    pub panel: u32,
    pub fg: u32,
    pub muted: u32,
    pub accent: u32,
    pub keyword: u32,
    pub function: u32,
    pub kind: u32,
    pub string: u32,
}

pub const PAPER_LIGHT: Tokens = Tokens {
    name: "paper-light",
    dark: false,
    bg: 0xfcfbf8,
    panel: 0xece4d8,
    fg: 0x26221e,
    muted: 0xa0968a,
    accent: 0x2f5aa8,
    keyword: 0x8f3f8c,
    function: 0x2f5aa8,
    kind: 0x9a5f14,
    string: 0x3c7a45,
};

pub const PAPER_DARK: Tokens = Tokens {
    name: "paper-dark",
    dark: true,
    bg: 0x211f1d,
    panel: 0x161412,
    fg: 0xebe5dd,
    muted: 0x7a7168,
    accent: 0x8fb0f0,
    keyword: 0xdd98d4,
    function: 0x8fb4ee,
    kind: 0xdfb074,
    string: 0x93cc98,
};

pub const DRACULA: Tokens = Tokens {
    name: "dracula",
    dark: true,
    bg: 0x282a36,
    panel: 0x21222c,
    fg: 0xf8f8f2,
    muted: 0x6272a4,
    accent: 0xbd93f9,
    keyword: 0xff79c6,
    function: 0x50fa7b,
    kind: 0x8be9fd,
    string: 0xf1fa8c,
};

/// `a` at `amount` over `b`, as an opaque colour.
pub fn mix(a: u32, b: u32, amount: f32) -> u32 {
    let channel = |shift: u32| {
        let x = ((a >> shift) & 0xff) as f32;
        let y = ((b >> shift) & 0xff) as f32;
        ((x * amount + y * (1.0 - amount)).round() as u32) << shift
    };
    channel(16) | channel(8) | channel(0)
}

fn hex(colour: u32) -> String {
    format!("#{colour:06x}")
}

/// A `merman` theme document derived from nothing but the nine tokens, following the
/// design document, section 7.7: lines and text in `fg`, node fills in the code-block
/// background, node borders as a stronger hairline, emphasis in the accent.
pub fn theme_document(tokens: &Tokens, font: &str, edge: &str, marker: &str) -> String {
    let code_background = mix(tokens.panel, tokens.bg, 0.5);
    let border = mix(tokens.fg, tokens.bg, 0.3);
    let secondary = mix(tokens.fg, tokens.bg, 0.64);
    let wash = |colour: u32| hex(mix(colour, tokens.bg, 0.18));
    let appearance = if tokens.dark { "dark" } else { "light" };
    let solid = std::env::var("SPIKE_EMPHASIS").is_ok_and(|value| value == "solid");
    format!(
        r#"{{
  "schema_version": 2,
  "id": "russmd-{name}",
  "extends": "studio",
  "default_appearance": "{appearance}",
  "typography": {{
    "sans": ["{font}", "Helvetica Neue", "Arial", "sans-serif"],
    "mono": ["Menlo", "monospace"],
    "serif": ["Georgia", "serif"],
    "body_family": "sans",
    "title_family": "sans",
    "code_family": "mono",
    "base_size_px": 14,
    "title_weight": 600,
    "label_weight": 400
  }},
  "form": {{
    "radius": 8,
    "container_radius": 10,
    "stroke_width": 1.2,
    "connector_width": 1.2,
    "edge_style": "{edge}",
    "marker_style": "{marker}",
    "edge_label_bg": "canvas",
    "elevation": "flat"
  }},
  "appearances": {{
    "{appearance}": {{
      "seed": {{
        "canvas": "transparent",
        "surface": "{surface}",
        "ink": "{fg}",
        "accent": "{accent}",
        "callout": "{callout}"
      }},
      "roles": {{
        "surface.node": "{surface}",
        "surface.container": "{container}",
        "surface.emphasis": "{emphasis}",
        "stroke.border": "{border}",
        "stroke.connector": "{secondary}",
        "stroke.guide": "{guide}",
        "text.primary": "{fg}",
        "text.title": "{fg}",
        "text.muted": "{muted}",
        "text.callout": "{fg}",
        "text.on_emphasis": "{on_emphasis}"
      }},
      "canvas": {{ "textures": [] }},
      "data": {{
        "ink": ["{accent}", "{keyword}", "{string}", "{kind}", "{function}"],
        "fill": ["{w_accent}", "{w_keyword}", "{w_string}", "{w_kind}", "{w_function}"],
        "fill_ink": "{fg}"
      }}
    }}
  }}
}}"#,
        name = tokens.name,
        // A wash of the accent keeps decision nodes and table headers quiet. Set
        // SPIKE_EMPHASIS=solid to see merman's own idea of emphasis: the full accent.
        emphasis = if solid {
            hex(tokens.accent)
        } else {
            wash(tokens.accent)
        },
        on_emphasis = if solid {
            hex(tokens.bg)
        } else {
            hex(tokens.fg)
        },
        edge = edge,
        marker = marker,
        surface = hex(code_background),
        container = hex(mix(tokens.panel, tokens.bg, 0.25)),
        callout = hex(mix(tokens.accent, tokens.bg, 0.12)),
        fg = hex(tokens.fg),
        accent = hex(tokens.accent),
        muted = hex(tokens.muted),
        border = hex(border),
        secondary = hex(secondary),
        guide = hex(mix(tokens.fg, tokens.bg, 0.1)),
        keyword = hex(tokens.keyword),
        string = hex(tokens.string),
        kind = hex(tokens.kind),
        function = hex(tokens.function),
        w_accent = wash(tokens.accent),
        w_keyword = wash(tokens.keyword),
        w_string = wash(tokens.string),
        w_kind = wash(tokens.kind),
        w_function = wash(tokens.function),
    )
}

pub fn selection(
    tokens: &Tokens,
    font: &str,
    edge: &str,
    marker: &str,
) -> Result<ThemeSelection, String> {
    let appearance = if tokens.dark {
        Appearance::Dark
    } else {
        Appearance::Light
    };
    let document = theme_document(tokens, font, edge, marker);
    let theme = ThemeCompiler::new()
        .compile_json(document.as_bytes(), Some(appearance))
        .map_err(|error| format!("theme for {} did not compile: {error}", tokens.name))?;
    Ok(ThemeSelection::compiled(theme))
}

/// Mermaid's own theming route: the `base` theme with `themeVariables` set from the tokens.
pub fn mermaid_config(tokens: &Tokens, font: &str) -> serde_json::Value {
    let code_background = mix(tokens.panel, tokens.bg, 0.5);
    let border = mix(tokens.fg, tokens.bg, 0.3);
    let secondary = mix(tokens.fg, tokens.bg, 0.64);
    serde_json::json!({
        "theme": "base",
        "fontFamily": font,
        "themeVariables": {
            "darkMode": tokens.dark,
            "background": hex(tokens.bg),
            "fontFamily": font,
            "fontSize": "14px",
            "primaryColor": hex(code_background),
            "primaryTextColor": hex(tokens.fg),
            "primaryBorderColor": hex(border),
            "secondaryColor": hex(mix(tokens.panel, tokens.bg, 0.25)),
            "secondaryTextColor": hex(tokens.fg),
            "secondaryBorderColor": hex(border),
            "tertiaryColor": hex(mix(tokens.accent, tokens.bg, 0.12)),
            "tertiaryTextColor": hex(tokens.fg),
            "tertiaryBorderColor": hex(border),
            "lineColor": hex(secondary),
            "textColor": hex(tokens.fg),
            "mainBkg": hex(code_background),
            "nodeBorder": hex(border),
            "clusterBkg": hex(mix(tokens.panel, tokens.bg, 0.25)),
            "clusterBorder": hex(border),
            "titleColor": hex(tokens.fg),
            "edgeLabelBackground": hex(tokens.bg),
            "noteBkgColor": hex(mix(tokens.accent, tokens.bg, 0.12)),
            "noteTextColor": hex(tokens.fg),
            "noteBorderColor": hex(border),
            "actorBkg": hex(code_background),
            "actorBorder": hex(border),
            "actorTextColor": hex(tokens.fg),
            "actorLineColor": hex(border),
            "signalColor": hex(secondary),
            "signalTextColor": hex(tokens.fg),
            "labelBoxBkgColor": hex(code_background),
            "labelBoxBorderColor": hex(border),
            "labelTextColor": hex(tokens.fg),
            "loopTextColor": hex(tokens.fg),
            "activationBkgColor": hex(mix(tokens.accent, tokens.bg, 0.12)),
            "activationBorderColor": hex(tokens.accent),
            "sequenceNumberColor": hex(tokens.bg),
            "classText": hex(tokens.fg),
            "labelColor": hex(tokens.fg),
            "altBackground": hex(mix(tokens.panel, tokens.bg, 0.25)),
            "attributeBackgroundColorOdd": hex(tokens.bg),
            "attributeBackgroundColorEven": hex(mix(tokens.panel, tokens.bg, 0.25)),
            "sectionBkgColor": hex(mix(tokens.panel, tokens.bg, 0.5)),
            "altSectionBkgColor": hex(tokens.bg),
            "sectionBkgColor2": hex(mix(tokens.panel, tokens.bg, 0.25)),
            "gridColor": hex(mix(tokens.fg, tokens.bg, 0.1)),
            "taskBkgColor": hex(mix(tokens.accent, tokens.bg, 0.18)),
            "taskBorderColor": hex(tokens.accent),
            "taskTextColor": hex(tokens.fg),
            "taskTextDarkColor": hex(tokens.fg),
            "taskTextLightColor": hex(tokens.fg),
            "taskTextOutsideColor": hex(tokens.fg),
            "activeTaskBkgColor": hex(mix(tokens.accent, tokens.bg, 0.35)),
            "activeTaskBorderColor": hex(tokens.accent),
            "doneTaskBkgColor": hex(mix(tokens.muted, tokens.bg, 0.3)),
            "doneTaskBorderColor": hex(tokens.muted),
            "critBkgColor": hex(mix(tokens.keyword, tokens.bg, 0.25)),
            "critBorderColor": hex(tokens.keyword),
            "todayLineColor": hex(tokens.accent),
            "transitionColor": hex(secondary),
            "transitionLabelColor": hex(tokens.fg),
            "stateLabelColor": hex(tokens.fg),
            "stateBkg": hex(code_background),
            "compositeBackground": hex(tokens.bg),
            "specialStateColor": hex(secondary),
            "innerEndBackground": hex(tokens.bg),
            "errorBkgColor": hex(mix(tokens.keyword, tokens.bg, 0.25)),
            "errorTextColor": hex(tokens.fg)
        }
    })
}

/// Host defaults that keep every diagram inside `merman`'s compact SVG profile: the
/// classic look and SVG text labels in place of HTML ones.
pub fn compact_defaults() -> serde_json::Value {
    serde_json::json!({
        "look": "classic",
        "htmlLabels": false,
        "flowchart": { "htmlLabels": false, "curve": "basis" },
        "class": { "htmlLabels": false },
        "state": { "htmlLabels": false }
    })
}

/// How the diagram is themed.
#[derive(Clone)]
pub enum Route {
    /// `merman`'s defaults, to see what renders at all.
    Plain,
    /// A compiled `merman` theme document.
    Native(ThemeSelection),
    /// Mermaid's `base` theme with `themeVariables`.
    Mermaid(serde_json::Value),
}

/// Mermaid source to SVG text.
///
/// `defaults` adds [`compact_defaults`] as host configuration. `force_compact` asks for
/// the compact profile outright; otherwise the profile is left on `Auto`.
pub fn render(
    source: &str,
    route: &Route,
    id: &str,
    defaults: bool,
    force_compact: bool,
) -> Result<String, String> {
    let mut renderer = Renderer::new();
    let mut request = SvgRequest::default();
    let mut config = if defaults {
        compact_defaults()
    } else {
        serde_json::json!({})
    };
    match route {
        Route::Plain => {}
        Route::Native(theme) => request = request.with_native_theme(theme.clone()),
        Route::Mermaid(theme) => {
            if let (Some(config), Some(theme)) = (config.as_object_mut(), theme.as_object()) {
                for (key, value) in theme {
                    config.insert(key.clone(), value.clone());
                }
            }
        }
    }
    if config.as_object().is_some_and(|config| !config.is_empty()) {
        renderer = renderer.with_presentation_engine(
            merman::MermaidEngine::new()
                .with_site_config(merman::SourcePresentationConfig::from_value(config)),
        );
    }
    if force_compact {
        request = request.with_output_profile(merman::svg::SvgOutputProfile::NativeCompact);
    }
    request.options.diagram_id = Some(id.to_owned());
    let rendered = renderer
        .render(RenderRequest::svg(source, OperationControl::new(), request))
        .map_err(|error| error.to_string())?;
    match rendered {
        RenderOutput::Svg(Some(svg)) => Ok(svg.svg().to_owned()),
        _ => Err("no Mermaid diagram detected".into()),
    }
}

/// Common constructs, one per snippet, to find the edges of the compact profile.
pub const PROBES: [(&str, &str); 22] = [
    (
        "flowchart: subgraph",
        "flowchart LR\n    subgraph app[\"The app\"]\n        a[\"Editor\"] --> b[\"Reader\"]\n    end\n    b --> c[\"Disk\"]\n",
    ),
    (
        "flowchart: shapes",
        "flowchart TD\n    a([\"Stadium\"]) --> b[(\"Database\")]\n    b --> c((\"Circle\"))\n    c --> d{{\"Hexagon\"}}\n    d --> e[/\"Slanted\"/]\n",
    ),
    (
        "flowchart: edge kinds",
        "flowchart LR\n    a -.-> b\n    b ==> c\n    c --- d\n    d --o e\n    e --x f\n    a <--> f\n",
    ),
    (
        "flowchart: classDef and style",
        "flowchart LR\n    a[\"One\"]:::hot --> b[\"Two\"]\n    classDef hot fill:#f96,stroke:#333\n    style b fill:#bbf\n",
    ),
    (
        "flowchart: markdown label",
        "flowchart LR\n    a[\"`**Bold** and *italic*`\"] --> b[\"Plain\"]\n",
    ),
    (
        "flowchart: front-matter title",
        "---\ntitle: Titled\n---\nflowchart LR\n    a --> b\n",
    ),
    (
        "flowchart: click",
        "flowchart LR\n    a --> b\n    click a \"https://example.com\" \"Tip\"\n",
    ),
    (
        "sequence: actor",
        "sequenceDiagram\n    actor U as User\n    participant S as Server\n    U->>S: Hello\n",
    ),
    (
        "sequence: note",
        "sequenceDiagram\n    participant A\n    participant B\n    A->>B: Hello\n    Note right of B: Thinking\n    B-->>A: Hi\n",
    ),
    (
        "sequence: loop and alt",
        "sequenceDiagram\n    participant A\n    participant B\n    loop Every minute\n        A->>B: Ping\n    end\n    alt ok\n        B-->>A: Pong\n    else failed\n        B--xA: Nothing\n    end\n",
    ),
    (
        "sequence: activation",
        "sequenceDiagram\n    participant A\n    participant B\n    A->>+B: Request\n    B-->>-A: Reply\n",
    ),
    (
        "sequence: autonumber",
        "sequenceDiagram\n    autonumber\n    participant A\n    participant B\n    A->>B: One\n    B->>A: Two\n",
    ),
    (
        "sequence: box",
        "sequenceDiagram\n    box Local\n    participant A\n    participant B\n    end\n    A->>B: Hello\n",
    ),
    (
        "class: relations and notes",
        "classDiagram\n    Animal <|-- Duck\n    Animal *-- Leg\n    Animal o-- Tag\n    class Animal {\n        <<interface>>\n        +int age\n        +eat() void\n    }\n    note for Duck \"Can fly\"\n",
    ),
    (
        "class: namespace",
        "classDiagram\n    namespace Core {\n        class Vault\n        class Note\n    }\n    Vault --> Note\n",
    ),
    (
        "state: composite",
        "stateDiagram-v2\n    [*] --> Active\n    state Active {\n        [*] --> Idle\n        Idle --> Typing : key\n        Typing --> Idle : pause\n    }\n    Active --> [*]\n",
    ),
    (
        "state: choice, fork, note",
        "stateDiagram-v2\n    state check <<choice>>\n    [*] --> check\n    check --> A : yes\n    check --> B : no\n    note right of A : A note\n",
    ),
    (
        "er: attributes with keys",
        "erDiagram\n    NOTE {\n        string id PK\n        string folder FK \"the parent\"\n    }\n    FOLDER ||--|{ NOTE : holds\n",
    ),
    (
        "gantt: milestones and states",
        "gantt\n    dateFormat YYYY-MM-DD\n    excludes weekends\n    section One\n    Done task :done, a, 2027-01-04, 3d\n    Active task :active, b, after a, 4d\n    Critical :crit, c, after b, 2d\n    Ship :milestone, m, after c, 0d\n",
    ),
    (
        "pie",
        "pie title Notes by folder\n    \"Daily\" : 60\n    \"Projects\" : 25\n    \"Inbox\" : 15\n",
    ),
    (
        "mindmap",
        "mindmap\n  root((Russ.MD))\n    Writing\n      Editor\n      Capture\n    Reading\n      Diagrams\n",
    ),
    (
        "timeline",
        "timeline\n    title Releases\n    2027 : Daily notes : Capture\n    2028 : Inline editing\n",
    ),
];
