//! Spike 1: is GPUI Kit's `Editor` good enough for prose, and how does `Textarea` compare?
//!
//! Usage: spike-editor [editor|textarea] [--lines N] [--bench] [--plain]
//!
//! Throwaway code. Findings are in docs/development/spikes.md.

use std::time::{Duration, Instant};

use gpui_kit::{
    App, AppContext, Bounds, Context, Entity, FontWeight, HighlightStyle, Hsla, InteractiveElement,
    IntoElement, ParentElement, Render, StrikethroughStyle, Styled, Subscription, TaskExt,
    TitlebarOptions, Window, WindowBounds, WindowOptions,
    component::{
        ActiveTheme,
        input::{
            Editor, EditorState, InputEvent, Position, TextDecoration, TextDecorationCollection,
            Textarea, TextareaState,
        },
    },
    div, px, relative, rgb, size,
};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Editor,
    Textarea,
}

struct Args {
    kind: Kind,
    lines: usize,
    bench: bool,
    plain: bool,
}

fn parse_args() -> Args {
    let mut args = Args {
        kind: Kind::Editor,
        lines: 10_000,
        bench: false,
        plain: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "editor" => args.kind = Kind::Editor,
            "textarea" => args.kind = Kind::Textarea,
            "--bench" => args.bench = true,
            "--plain" => args.plain = true,
            "--lines" => {
                args.lines = it.next().and_then(|n| n.parse().ok()).unwrap_or(10_000);
            }
            other => eprintln!("ignoring argument {other}"),
        }
    }
    args
}

/// A note of `lines` lines that looks like real prose: headings, long paragraphs that must
/// soft-wrap, task lists, wiki links, a code fence, and some non-Latin text.
fn sample_note(lines: usize) -> String {
    const PARAGRAPHS: [&str; 4] = [
        "The meeting ran long because nobody had read the proposal beforehand, so the first half hour went on restating it. Sam thinks the budget is fine if the start slips to the 6th; Priya wants the **risk register** updated before anyone signs. I said I would write it up and link it from [[Project kickoff]].",
        "Walked along the canal at lunch. The light was low and orange and the towpath was nearly empty, which is rare for a Saturday. Thought about how the *daily note* ought to work: one file, one day, entries stamped with the time, nothing clever. It should be possible to read a week of them in a minute.",
        "日本語の文章も折り返されるはずです。長い段落を入力して、ウィンドウの幅に合わせて正しく折り返されるかどうかを確認します。Mixed scripts — café, naïve, Zoë — and an emoji or two 🙂📓 should not upset the caret.",
        "A long line with `inline code`, a [link](https://example.com/a/rather/long/path/that/keeps/going/and/going), ~~struck text~~ and a footnote marker[^1] to see how the source view copes when marks sit in the middle of a wrapped paragraph rather than at the start of a line.",
    ];
    let mut out = String::with_capacity(lines * 120);
    out.push_str("# Saturday 19 December 2026\n");
    let mut n = 1;
    let mut section = 0;
    while n < lines {
        let block = n % 23;
        if block == 0 {
            section += 1;
            out.push_str(&format!(
                "\n## {:02}:{:02}\n\n",
                8 + section % 12,
                (section * 7) % 60
            ));
            n += 3;
        } else if block == 7 {
            out.push_str("- [ ] Ring the surveyor about the damp report\n- [x] Send Sam the revised budget\n- [ ] Read [[Risk register]] before Monday\n\n");
            n += 4;
        } else if block == 15 {
            out.push_str("```rust\nfn main() {\n    println!(\"hello\");\n}\n```\n\n");
            n += 6;
        } else {
            out.push_str(PARAGRAPHS[n % PARAGRAPHS.len()]);
            out.push_str("\n\n");
            n += 2;
        }
    }
    out
}

struct Palette {
    muted: Hsla,
    accent: Hsla,
}

/// A deliberately crude markdown scanner: enough to show that the edit view's styling
/// (design document, section 6.3) can be laid over `Editor` as text decorations.
fn decorations(text: &str, palette: &Palette) -> Vec<TextDecoration> {
    let muted = HighlightStyle {
        color: Some(palette.muted),
        ..Default::default()
    };
    let bold = HighlightStyle {
        font_weight: Some(FontWeight::BOLD),
        ..Default::default()
    };
    let done = HighlightStyle {
        color: Some(palette.muted),
        strikethrough: Some(StrikethroughStyle {
            thickness: px(1.),
            color: Some(palette.muted),
        }),
        ..Default::default()
    };
    let link = HighlightStyle {
        color: Some(palette.accent),
        ..Default::default()
    };

    let mut out = Vec::new();
    let mut offset = 0;
    let mut in_fence = false;
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches('\n');
        let start = offset;
        offset += line.len();
        if body.starts_with("```") {
            in_fence = !in_fence;
            out.push(TextDecoration::new(start..start + body.len(), muted));
            continue;
        }
        if in_fence || body.is_empty() {
            continue;
        }
        if body.starts_with('#') {
            let marks = body.bytes().take_while(|b| *b == b'#').count();
            out.push(TextDecoration::new(start..start + marks, muted));
            out.push(TextDecoration::new(start..start + body.len(), bold));
            continue;
        }
        if body.starts_with("- [x] ") {
            out.push(TextDecoration::new(start..start + body.len(), done));
            continue;
        }
        if body.starts_with("- [ ] ") {
            out.push(TextDecoration::new(start..start + 5, muted));
        }
        for (pattern, style) in [("**", muted), ("`", muted), ("~~", muted)] {
            for (at, _) in body.match_indices(pattern) {
                out.push(TextDecoration::new(
                    start + at..start + at + pattern.len(),
                    style,
                ));
            }
        }
        let mut search = 0;
        while let Some(open) = body[search..].find("[[") {
            let open = search + open;
            let Some(close) = body[open..].find("]]") else {
                break;
            };
            let close = open + close + 2;
            out.push(TextDecoration::new(start + open..start + close, link));
            search = close;
        }
    }
    out
}

struct Spike {
    kind: Kind,
    editor: Option<Entity<EditorState>>,
    textarea: Option<Entity<TextareaState>>,
    collection: Option<TextDecorationCollection>,
    _subscription: Option<Subscription>,
}

impl Spike {
    fn new(args: &Args, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text = sample_note(args.lines);
        eprintln!(
            "note: {} lines, {} bytes, longest line {} bytes",
            text.lines().count(),
            text.len(),
            text.lines().map(str::len).max().unwrap_or(0)
        );
        let mut spike = Self {
            kind: args.kind,
            editor: None,
            textarea: None,
            collection: None,
            _subscription: None,
        };
        match args.kind {
            Kind::Editor => {
                let plain = args.plain;
                let t0 = Instant::now();
                let state = cx.new(|cx| {
                    let mut state = EditorState::new(window, cx)
                        .line_number(false)
                        .folding(false)
                        .auto_close(false)
                        .soft_wrap(true);
                    if !plain {
                        state = state.language("markdown");
                    }
                    state.default_value(text.clone())
                });
                eprintln!("editor state created in {:?}", t0.elapsed());
                if !plain {
                    let palette = Palette {
                        muted: cx.theme().muted_foreground,
                        accent: rgb(0x2f5aa8).into(),
                    };
                    let t0 = Instant::now();
                    let found = decorations(&text, &palette);
                    let scan = t0.elapsed();
                    let count = found.len();
                    let t0 = Instant::now();
                    let collection = state.update(cx, |state, cx| {
                        state.create_decorations_collection(found, cx)
                    });
                    eprintln!(
                        "decorations: scanned {count} in {scan:?}, applied in {:?}",
                        t0.elapsed()
                    );
                    spike.collection = Some(collection);
                    spike._subscription = Some(cx.subscribe(
                        &state,
                        move |this: &mut Spike, state, event: &InputEvent, cx| {
                            if !matches!(event, InputEvent::Change) {
                                return;
                            }
                            let text = state.read(cx).value();
                            let found = decorations(&text, &palette);
                            if let Some(collection) = &this.collection {
                                collection.set(found, cx);
                            }
                        },
                    ));
                }
                spike.editor = Some(state);
            }
            Kind::Textarea => {
                let t0 = Instant::now();
                let state = cx.new(|cx| TextareaState::new(window, cx).default_value(text.clone()));
                eprintln!("textarea state created in {:?}", t0.elapsed());
                spike.textarea = Some(state);
            }
        }
        spike
    }
}

impl Render for Spike {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The edit view's type from the design document, section 6.3: sans 15.5 / 1.75.
        let column = div().id("column").w(px(640.)).h_full();
        let column = match self.kind {
            Kind::Editor => column.children(self.editor.as_ref().map(|state| {
                Editor::new(state)
                    .appearance(false)
                    .bordered(false)
                    .font_family(".SystemUIFont")
                    .text_size(px(15.5))
                    .line_height(relative(1.75))
                    .h_full()
            })),
            Kind::Textarea => column.children(self.textarea.as_ref().map(|state| {
                Textarea::new(state)
                    .appearance(false)
                    .bordered(false)
                    .font_family(".SystemUIFont")
                    .text_size(px(15.5))
                    .line_height(relative(1.75))
                    .h_full()
            })),
        };
        div()
            .size_full()
            .flex()
            .justify_center()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .pt(px(30.))
            .child(column)
    }
}

fn percentile(sorted: &[Duration], p: f64) -> Duration {
    if sorted.is_empty() {
        return Duration::ZERO;
    }
    let index = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[index]
}

fn report(label: &str, mut samples: Vec<Duration>) {
    samples.sort();
    eprintln!(
        "bench {label}: n={} median={:?} p95={:?} max={:?}",
        samples.len(),
        percentile(&samples, 0.5),
        percentile(&samples, 0.95),
        samples.last().copied().unwrap_or_default()
    );
}

/// Times the CPU side of a frame (layout, prepaint, paint) after an edit or a scroll.
/// It does not include the GPU presenting the frame.
fn bench(view: &Entity<Spike>, window: &mut Window, cx: &mut App) {
    let (editor, textarea) = {
        let spike = view.read(cx);
        (spike.editor.clone(), spike.textarea.clone())
    };
    let lines = 10_000u32;

    let draw = |window: &mut Window, cx: &mut App| {
        let t0 = Instant::now();
        window.refresh();
        window.draw(cx).clear(cx);
        t0.elapsed()
    };

    // A frame with nothing changed.
    let idle: Vec<_> = (0..30).map(|_| draw(window, cx)).collect();
    report("idle redraw", idle);

    for (label, line) in [("top", 2u32), ("middle", lines / 2), ("end", lines - 10)] {
        let position = Position::new(line, 5);
        let mut edit = Vec::new();
        let mut frame = Vec::new();
        if let Some(state) = &editor {
            state.update(cx, |state, cx| {
                state.set_cursor_position(position, window, cx)
            });
            draw(window, cx);
            for i in 0..100 {
                let t0 = Instant::now();
                state.update(cx, |state, cx| {
                    state.insert(if i % 7 == 6 { " " } else { "x" }, window, cx)
                });
                cx.flush_effects_for_spike();
                edit.push(t0.elapsed());
                frame.push(draw(window, cx));
            }
        }
        if let Some(state) = &textarea {
            state.update(cx, |state, cx| {
                state.set_cursor_position(position, window, cx)
            });
            draw(window, cx);
            for i in 0..100 {
                let t0 = Instant::now();
                state.update(cx, |state, cx| {
                    state.insert(if i % 7 == 6 { " " } else { "x" }, window, cx)
                });
                cx.flush_effects_for_spike();
                edit.push(t0.elapsed());
                frame.push(draw(window, cx));
            }
        }
        report(&format!("insert at {label}: edit"), edit);
        report(&format!("insert at {label}: frame"), frame);
    }

    // What restyling the whole note after every keystroke would cost (the crude way; the
    // app would rescan only the block that changed).
    if let Some(state) = &editor {
        let collection = view.read(cx).collection.clone();
        let palette = Palette {
            muted: cx.theme().muted_foreground,
            accent: rgb(0x2f5aa8).into(),
        };
        let mut restyle = Vec::new();
        for _ in 0..30 {
            state.update(cx, |state, cx| state.insert("y", window, cx));
            let t0 = Instant::now();
            let text = state.read(cx).value();
            let found = decorations(&text, &palette);
            if let Some(collection) = &collection {
                collection.set(found, cx);
            }
            restyle.push(t0.elapsed());
            draw(window, cx);
        }
        report("full restyle after an edit", restyle);
    }

    // Scroll through the whole note in 300 steps.
    let mut scroll = Vec::new();
    for step in 0..300 {
        let y = -(step as f64) * 900.0;
        if let Some(state) = &editor {
            state.update(cx, |state, cx| state.set_scroll_y_f64(y, cx));
        }
        if let Some(state) = &textarea {
            state.update(cx, |state, cx| state.set_scroll_y_f64(y, cx));
        }
        scroll.push(draw(window, cx));
    }
    report("scroll step", scroll);
    eprintln!("bench done");
}

trait FlushForSpike {
    fn flush_effects_for_spike(&mut self);
}

impl FlushForSpike for App {
    /// Subscriptions (the decoration rebuild) run when effects flush, which happens at the
    /// end of the outermost update. Inside `bench` we are already in one, so the rebuild is
    /// deferred to the following draw; this is a no-op marker to make that explicit.
    fn flush_effects_for_spike(&mut self) {}
}

fn main() {
    let args = parse_args();
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            if std::env::var_os("SPIKE_ACTIVATE").is_some() {
                cx.activate(true);
            }
            let bounds = Bounds::centered(None, size(px(1000.), px(760.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Spike 1: editor".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let run_bench = args.bench;
            let task = gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| Spike::new(&args, window, cx))
            });
            cx.spawn(async move |cx| {
                let (window, view) = task.await?;
                if run_bench {
                    cx.background_executor()
                        .timer(Duration::from_millis(1500))
                        .await;
                    window.update(cx, |_, window, cx| bench(&view, window, cx))?;
                    if !cfg!(debug_assertions) {
                        cx.update(|cx| cx.quit());
                    }
                }
                gpui_kit::Result::<()>::Ok(())
            })
            .detach_and_log_err(cx);
        });
}

#[cfg(test)]
mod tests {
    use gpui_kit::{
        AppContext, Bounds, ElementInputHandler, Entity, InputHandler, IntoElement, Render,
        TestAppContext, Window,
        component::input::{Editor, EditorState},
    };

    struct Harness {
        state: Entity<EditorState>,
    }

    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut gpui_kit::Context<Self>) -> impl IntoElement {
            Editor::new(&self.state)
        }
    }

    /// The input-method protocol (marked text, then a commit) against `EditorState`, through
    /// GPUI's public input handler. This is what the macOS IME drives; it is not the IME itself.
    #[gpui_kit::test]
    fn editor_takes_marked_text_and_commits_it(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (view, cx) = cx.add_window_view(|window, cx| Harness {
            state: cx.new(|cx| EditorState::new(window, cx).default_value("A\u{1F980}Z")),
        });
        let state = view.read_with(cx, |view, _| view.state.clone());
        cx.update(|window, cx| {
            state.update(cx, |state, cx| state.focus(window, cx));
            let mut handler = ElementInputHandler::new(Bounds::default(), state.clone());
            // Replace the crab (UTF-16 1..3) with a marked hiragana character.
            handler.replace_and_mark_text_in_range(Some(1..3), "\u{306B}", Some(1..1), window, cx);
            assert_eq!(state.read(cx).value().as_ref(), "A\u{306B}Z");
            assert_eq!(handler.marked_text_range(window, cx), Some(1..2));
            // The candidate changes: the whole preedit is replaced.
            handler.replace_and_mark_text_in_range(
                None,
                "\u{65E5}\u{672C}",
                Some(2..2),
                window,
                cx,
            );
            assert_eq!(handler.marked_text_range(window, cx), Some(1..3));
            // Commit.
            handler.replace_text_in_range(None, "\u{65E5}\u{672C}\u{8A9E}", window, cx);
            assert_eq!(
                state.read(cx).value().as_ref(),
                "A\u{65E5}\u{672C}\u{8A9E}Z"
            );
            assert_eq!(handler.marked_text_range(window, cx), None);
        });
    }
}
