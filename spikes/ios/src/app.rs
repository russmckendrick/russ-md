use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use gpui_kit::{
    AppContext, AppLifecyclePhase, Application, Autocapitalize, Context, Entity, FontWeight,
    InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Task, TaskExt, Window, WindowOptions,
    base::text::TextView,
    component::{
        ActiveTheme,
        input::{Editor, EditorState, InputEvent},
    },
    div, px, relative,
};
use russmd_core::{note, vault};

/// How long after the last keystroke a note is saved.
const SAVE_AFTER: Duration = Duration::from_millis(800);

const WELCOME: &str = "# Welcome to the spike\n\nThis note is a plain file in the app's own folder. Tap here and type.\n\n- [ ] Open a note\n- [ ] Type in it\n- [x] Build for iOS\n\n## A second heading\n\nSome **bold**, some *italic*, a `code` word and a [[wiki link]]. 日本語の文章, café and 🙂📓.\n\n> A quote, to see how it is drawn.\n";

fn long_note() -> String {
    let mut out = String::from("# A long note\n\n");
    for section in 1..=1000 {
        out.push_str(&format!(
            "## Section {section}\n\nThe meeting ran long because nobody had read the proposal beforehand, so the first half hour went on restating it. Sam thinks the budget is fine if the start slips to the 6th.\n\n- [ ] Ring the surveyor about report {section}\n\n"
        ));
    }
    out
}

/// The notes folder: `Documents/Notes` in the app's container. Samples are written once.
fn notes_folder() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let root = home.join("Documents/Notes");
    if !root.exists() {
        for (name, text) in [
            ("Welcome to the spike.md", WELCOME.to_owned()),
            ("A long note.md", long_note()),
        ] {
            if let Err(error) = vault::save_note(&root.join(name), &text, Some("")) {
                eprintln!("spike: could not write {name}: {error}");
            }
        }
    }
    root
}

struct Row {
    rel: PathBuf,
    title: SharedString,
    detail: SharedString,
}

fn rows(root: &Path) -> Vec<Row> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut rows: Vec<_> = entries
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "md"))
        .filter_map(|entry| {
            let rel = PathBuf::from(entry.file_name());
            let text = vault::read_whole(root, &rel).ok()?;
            let stem = rel.file_stem()?.to_string_lossy().into_owned();
            Some(Row {
                title: note::title(&text).unwrap_or(stem).into(),
                detail: format!("{} lines, {} bytes", text.lines().count(), text.len()).into(),
                rel,
            })
        })
        .collect();
    rows.sort_by(|a, b| b.title.cmp(&a.title));
    rows
}

struct Open {
    rel: PathBuf,
    editor: Entity<EditorState>,
    /// What the file held when it was last read or written.
    on_disk: String,
    status: SharedString,
    reading: bool,
    saving: Option<Task<()>>,
    _changes: Subscription,
}

struct Spike {
    root: PathBuf,
    rows: Vec<Row>,
    open: Option<Open>,
    _lifecycle: Subscription,
}

impl Spike {
    fn new(cx: &mut Context<Self>) -> Self {
        let root = notes_folder();
        eprintln!("spike: notes are in {}", root.display());
        let this = cx.weak_entity();
        let lifecycle = cx.on_app_lifecycle(move |phase, cx| {
            eprintln!("spike: lifecycle {phase:?}");
            if matches!(
                phase,
                AppLifecyclePhase::Inactive | AppLifecyclePhase::Background
            ) {
                this.update(cx, |this, cx| this.save("leaving the app", cx))
                    .ok();
            }
        });
        Self {
            rows: rows(&root),
            root,
            open: None,
            _lifecycle: lifecycle,
        }
    }

    fn open(&mut self, rel: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let start = Instant::now();
        let text = match vault::read_whole(&self.root, &rel) {
            Ok(text) => text,
            Err(error) => {
                eprintln!("spike: {error}");
                return;
            }
        };
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .line_number(false)
                .folding(false)
                .auto_close(false)
                .soft_wrap(true)
                .autocorrect(true)
                .autocapitalize(Autocapitalize::Sentences)
                .default_value(text.clone())
        });
        let changes = cx.subscribe(&editor, |this, _, event: &InputEvent, cx| {
            if !matches!(event, InputEvent::Change) {
                return;
            }
            if let Some(open) = &mut this.open {
                open.status = "Editing".into();
                // Replacing the task drops the one before it, so only the last one saves.
                open.saving = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(SAVE_AFTER).await;
                    this.update(cx, |this, cx| this.save("a pause in typing", cx))
                        .ok();
                }));
                cx.notify();
            }
        });
        eprintln!("spike: opened {} in {:?}", rel.display(), start.elapsed());
        self.open = Some(Open {
            rel,
            editor,
            on_disk: text,
            status: "Opened".into(),
            reading: false,
            saving: None,
            _changes: changes,
        });
        cx.notify();
    }

    fn save(&mut self, why: &str, cx: &mut Context<Self>) {
        let Some(open) = &mut self.open else {
            return;
        };
        let text = open.editor.read(cx).value().to_string();
        if text == open.on_disk {
            return;
        }
        let path = self.root.join(&open.rel);
        open.status = match vault::save_note(&path, &text, Some(&open.on_disk)) {
            Ok(vault::Saved::Written) => {
                open.on_disk = text;
                "Saved".into()
            }
            Ok(vault::Saved::Changed { .. }) => "Changed on disk, not saved".into(),
            Err(error) => format!("Not saved: {error}").into(),
        };
        eprintln!("spike: {} after {why}", open.status);
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save("Back", cx);
        window.blur(cx);
        self.open = None;
        self.rows = rows(&self.root);
        cx.notify();
    }

    fn list(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
        div()
            .size_full()
            .flex()
            .flex_col()
            .px(px(20.))
            .child(
                div()
                    .py(px(16.))
                    .text_size(px(32.))
                    .font_weight(FontWeight::BOLD)
                    .child("Notes"),
            )
            .children(self.rows.iter().enumerate().map(|(at, row)| {
                let rel = row.rel.clone();
                div()
                    .id(("note", at))
                    .py(px(14.))
                    .border_b_1()
                    .border_color(border)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open(rel.clone(), window, cx);
                    }))
                    .child(div().text_size(px(17.)).child(row.title.clone()))
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(muted)
                            .child(row.detail.clone()),
                    )
            }))
    }

    fn note(&self, open: &Open, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let (muted, accent) = (theme.muted_foreground, theme.link);
        let bar = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .h(px(44.))
            .px(px(16.))
            .child(
                div()
                    .id("back")
                    .p(px(8.))
                    .text_color(accent)
                    .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)))
                    .child("Back"),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(muted)
                    .child(open.status.clone()),
            )
            .child(
                div()
                    .id("mode")
                    .p(px(8.))
                    .text_color(accent)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.save("changing mode", cx);
                        window.blur(cx);
                        if let Some(open) = &mut this.open {
                            open.reading = !open.reading;
                        }
                        cx.notify();
                    }))
                    .child(if open.reading { "Edit" } else { "Read" }),
            );
        let sheet = div().flex_1().min_h_0().w_full().px(px(12.));
        let sheet = if open.reading {
            sheet.child(
                TextView::markdown("read", open.editor.read(cx).value())
                    .selectable(true)
                    .scrollable(true),
            )
        } else {
            sheet.child(
                Editor::new(&open.editor)
                    .appearance(false)
                    .bordered(false)
                    .font_family(".SystemUIFont")
                    .text_size(px(17.))
                    .line_height(relative(1.6))
                    .h_full(),
            )
        };
        div().size_full().flex().flex_col().child(bar).child(sheet)
    }
}

impl Render for Spike {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The notch, the home indicator and the keyboard.
        let inset = window.insets().effective();
        let body = match &self.open {
            Some(open) => self.note(open, cx).into_any_element(),
            None => self.list(cx).into_any_element(),
        };
        div()
            .size_full()
            .pt(inset.top)
            .pb(inset.bottom)
            .pl(inset.left)
            .pr(inset.right)
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(body)
    }
}

pub fn run() {
    Application::with_platform(gpui_platform_ios::current_platform(false))
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(Spike::new))
                .detach_and_log_err(cx);
        });
}
