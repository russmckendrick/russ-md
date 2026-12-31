//! Can Russ.MD have widgets, built by a script and with no Xcode project?
//!
//! A GPUI window over a folder of sample notes under `target/`. It leaves the todos that have a
//! date where its widgets can read them, and has macOS draw the widgets again. The widgets are
//! in `swift/Widgets.swift`. What happens is a line in `log/app.log`.
//!
//! Throwaway code. Findings are in docs/development/spikes.md.

use std::collections::HashMap;
use std::ffi::{CStr, c_char};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui_kit::{
    App, AppContext, Context, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, WindowOptions, div, px, rgb,
};
use russmd_core::{address, dates, library, passage, todo};

const DIR: &str = env!("SPIKE_DIR");
const SCHEME: &str = "russmd-spikewidget";
const PLACES: library::Places = library::Places {
    daily: "Daily",
    links: "Links",
    templates: "Templates",
};

unsafe extern "C" {
    /// In `swift/Reload.swift`.
    fn spike_reload_widgets();
    fn spike_list_widgets();
}

/// # Safety
/// `what` is a C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn spike_said(what: *const c_char) {
    log(&unsafe { CStr::from_ptr(what) }.to_string_lossy());
}

fn log(what: &str) {
    let path = Path::new(DIR).join("log/app.log");
    let open = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let now = now.unwrap_or_default();
    if let Ok(mut file) = open {
        let seconds = now.as_secs() % 86400;
        let _ = writeln!(file, "{seconds}.{:03} {what}", now.subsec_millis());
    }
}

fn notes() -> PathBuf {
    Path::new(DIR).join("notes")
}

fn todos() -> Vec<todo::Group> {
    let Ok(library) = library::scan(&notes(), PLACES) else {
        return Vec::new();
    };
    let tasks: HashMap<PathBuf, Vec<passage::Task>> = library
        .notes
        .iter()
        .map(|note| {
            let text = std::fs::read_to_string(notes().join(&note.rel)).unwrap_or_default();
            (note.rel.clone(), passage::tasks(&text))
        })
        .collect();
    todo::gather(&library, PLACES, |rel| tasks.get(rel).map(Vec::as_slice))
}

/// Leaves what the widgets show, and nothing else, and asks for them to be drawn again.
fn leave() {
    let began = Instant::now();
    let groups = todos();
    let left: Vec<_> = todo::dated(&groups, dates::today(), |_, item| !item.done)
        .into_iter()
        .flat_map(|(_, places)| places)
        .map(|(group, item)| {
            let (group, item) = (&groups[group], &groups[group].items[item]);
            serde_json::json!({
                "due": item.due.map(|due| due.to_string()),
                "text": item.shown,
                "note": group.title,
                "open": address::of_note(&group.rel).replace("russmd://", &format!("{SCHEME}://")),
            })
        })
        .collect();
    let folder = Path::new(DIR).join("widget");
    let written = std::fs::create_dir_all(&folder).and_then(|()| {
        let new = folder.join("todos.json.new");
        std::fs::write(&new, serde_json::json!({ "todos": left }).to_string())?;
        std::fs::rename(new, folder.join("todos.json"))
    });
    log(&format!(
        "left {} todos in {:?}: {written:?}",
        left.len(),
        began.elapsed()
    ));
    unsafe { spike_reload_widgets() };
}

fn add() {
    let clock = dates::Clock::default().now();
    let words = format!("Added at {:02}:{:02}", clock.hour, clock.minute);
    let path = notes().join("Project kickoff.md");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let line = format!("- [ ] {words} due:{}\n", dates::today());
    let _ = std::fs::write(&path, format!("{text}{line}"));
    log(&format!("added a todo: {words}"));
    leave();
}

fn tick() {
    let path = notes().join("Project kickoff.md");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let _ = std::fs::write(&path, text.replacen("- [ ]", "- [x]", 1));
    log("ticked the first todo");
    leave();
}

struct Page;

impl Page {
    fn new(cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(500))
                    .await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
        .detach();
        Page
    }
}

fn button(id: &'static str, does: fn()) -> impl IntoElement {
    div()
        .id(id)
        .px(px(14.))
        .py(px(6.))
        .rounded(px(6.))
        .bg(rgb(0xe6e6ea))
        .child(id)
        .on_click(move |_, _, _| does())
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let log = std::fs::read_to_string(Path::new(DIR).join("log/app.log")).unwrap_or_default();
        let lines: Vec<&str> = log.lines().collect();
        let open = todos()
            .into_iter()
            .flat_map(|group| group.items)
            .filter(|item| !item.done);
        let list = || div().flex().flex_col().gap(px(4.));
        div()
            .size_full()
            .p(px(28.))
            .pt(px(44.))
            .flex()
            .flex_col()
            .gap(px(18.))
            .bg(rgb(0xffffff))
            .text_color(rgb(0x1d1d1f))
            .text_size(px(13.))
            .child(
                div()
                    .text_size(px(20.))
                    .child("Russ.MD Widget Spike: sample notes of its own"),
            )
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .child(button("Add a Todo", add))
                    .child(button("Tick the First", tick))
                    .child(button("Which Widgets?", || unsafe { spike_list_widgets() })),
            )
            .child(list().children(open.map(|item| item.shown)))
            .child(
                list().children(
                    lines[lines.len().saturating_sub(12)..]
                        .iter()
                        .map(|line| line.to_string()),
                ),
            )
    }
}

fn main() {
    log("started");
    let application = gpui_kit::application();
    application.on_open_urls(|urls| {
        for url in urls {
            log(&format!("asked to open {url}"));
            match url.split_once("://").map(|(_, asked)| asked) {
                Some("try-add") => add(),
                Some("try-tick") => tick(),
                Some("try-list") => unsafe { spike_list_widgets() },
                _ => {}
            }
        }
    });
    application.run(|cx: &mut App| {
        gpui_kit::init(cx);
        leave();
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(Page::new)).detach();
    });
}
