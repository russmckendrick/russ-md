use std::{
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
use russmd_core::{
    library::{self, Places},
    vault, watch,
};

use crate::folder::{self, Access};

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

/// The ten newest notes, about what fits, and what the scan found.
fn rows(root: &Path) -> (Vec<Row>, SharedString) {
    let start = Instant::now();
    let library = match library::scan(root, Places::default()) {
        Ok(library) => library,
        Err(error) => {
            eprintln!("spike: {error}");
            return (Vec::new(), error.to_string().into());
        }
    };
    let found = format!(
        "{} notes, {} folders, {} problems",
        library.notes.len(),
        library.folder_count(),
        library.problems.len()
    );
    eprintln!("spike: scanned {found} in {:?}", start.elapsed());
    let rows = library
        .notes
        .iter()
        .take(10)
        .map(|note| Row {
            rel: note.rel.clone(),
            title: note.title.clone().into(),
            detail: note.rel.display().to_string().into(),
        })
        .collect();
    (rows, found.into())
}

/// Tells the app when something in the folder changes.
fn watch_folder(root: &Path, cx: &mut Context<Spike>) -> Option<(watch::FolderWatcher, Task<()>)> {
    let start = Instant::now();
    let (sender, changes) = async_channel::bounded(1);
    let watcher = watch::watch(root, move || {
        sender.try_send(()).ok();
    });
    eprintln!(
        "watch: {} in {:?}, {}",
        match &watcher {
            Ok(_) => "started".to_owned(),
            Err(error) => format!("FAILED: {error}"),
        },
        start.elapsed(),
        folder::open_files()
    );
    let task = cx.spawn(async move |this, cx| {
        while changes.recv().await.is_ok() {
            cx.background_executor()
                .timer(Duration::from_millis(300))
                .await;
            while changes.try_recv().is_ok() {}
            eprintln!("watch: something changed");
            let told = this.update(cx, |this, cx| {
                (this.rows, this.found) = rows(&this.root);
                cx.notify();
            });
            if told.is_err() {
                break;
            }
        }
    });
    Some((watcher.ok()?, task))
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
    found: SharedString,
    open: Option<Open>,
    /// Dropped before the access it depends on.
    _watching: Option<(watch::FolderWatcher, Task<()>)>,
    access: Option<Access>,
    _lifecycle: Subscription,
}

impl Spike {
    fn new(cx: &mut Context<Self>) -> Self {
        folder::control();
        let access = folder::resume();
        let root = access
            .as_ref()
            .map_or_else(notes_folder, |access| access.path.clone());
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
        let (rows, found) = rows(&root);
        Self {
            rows,
            found,
            _watching: watch_folder(&root, cx),
            root,
            open: None,
            access,
            _lifecycle: lifecycle,
        }
    }

    fn choose(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            // Shown from here and not from the tap, so that UIKit does not call back into a
            // window GPUI is in the middle of.
            let Some((picked, _delegate)) = folder::choose() else {
                eprintln!("folder: nothing to show the picker over");
                return;
            };
            let Ok(Some(url)) = picked.recv().await else {
                eprintln!("folder: none chosen");
                return;
            };
            let Some(access) = Access::start(url) else {
                return;
            };
            folder::keep(&access);
            this.update(cx, |this, cx| {
                this._watching = None;
                this.root = access.path.clone();
                this.access = Some(access);
                (this.rows, this.found) = rows(&this.root);
                this._watching = watch_folder(&this.root, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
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
        (self.rows, self.found) = rows(&self.root);
        cx.notify();
    }

    fn list(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
        let place = match &self.access {
            Some(access) => access
                .path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            None => "The app's own samples".to_owned(),
        };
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
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(muted)
                    .child(format!("{place}: {}", self.found)),
            )
            .child(
                div()
                    .id("choose")
                    .py(px(14.))
                    .text_size(px(17.))
                    .on_click(cx.listener(|this, _, _, cx| this.choose(cx)))
                    .child("Choose a folder"),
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
