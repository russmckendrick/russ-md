//! The window that brings notes in from Bear (the plan, section 3.20 and decision 38; the
//! design document, section 7.18), and links from a browser or Raindrop (section 3.31).
//!
//! File → Import from Bear… and Import Links… ask for a file with the system's panel and
//! open this window on it. The window says what is in it and what an import would do, and
//! nothing is written until Import is pressed. Reading and writing are done by `core::bear`
//! and `core::bookmarks`, off the main thread. An import that has started is finished even
//! if the window is closed.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use gpui_kit::{
    Action, AnyElement, AnyWindowHandle, App, AppContext, Bounds, Context, Div, FocusHandle,
    FontWeight, Global, InteractiveElement, IntoElement, ParentElement, PathPromptOptions, Render,
    Role, SharedString, StatefulInteractiveElement, Styled, Subscription, TaskExt, TitlebarOptions,
    Window, WindowBounds, WindowOptions, component::switch::Switch, div, point, px, relative, size,
};
use russmd_core::bear::{self, Choices, Export, LeftOut};
use russmd_core::bookmarks::{self, Bookmarks};
use russmd_core::library::{self, SavedLink};

use crate::actions::{
    CloseImport, ImportFromBear, ImportLinks, SetImportArchived, SetImportTagFolders, ShowFolder,
    ShowImported, ShowLinks, StartImport,
};
use crate::main_window;
use crate::session::Session;
use crate::settings_window::{button, caption, counted, setting_row};
use crate::theme::{self, Palette, SANS};

/// The key context of the window, for the keys that belong to it alone.
pub const KEY_CONTEXT: &str = "ImportWindow";

const WIDTH: f32 = 480.;
const HEIGHT: f32 = 460.;
const TITLE_BAR: f32 = 38.;
/// How often the count of notes written is looked at while an import runs.
const LOOK_EVERY: Duration = Duration::from_millis(100);
/// How many things that went wrong are listed before the rest are only counted.
const MOST_PROBLEMS: usize = 20;

/// What is brought in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    /// Notes, from a backup or an export of Bear's.
    Bear,
    /// Saved links, from the file a browser or Raindrop exports.
    Links,
}

impl From {
    fn title(self) -> &'static str {
        match self {
            From::Bear => "Import from Bear",
            From::Links => "Import Links",
        }
    }

    fn counted(self, count: usize) -> String {
        match self {
            From::Bear => counted(count, "note", "notes"),
            From::Links => counted(count, "link", "links"),
        }
    }
}

/// The window, while there is one.
#[derive(Default)]
struct OpenWindow {
    window: Option<AnyWindowHandle>,
    /// Whether an import is being written, which another does not interrupt.
    importing: bool,
}

impl Global for OpenWindow {}

/// Asks what to import, then opens the window on it. While an import is running its
/// window is brought to the front instead.
pub fn choose(from: From, cx: &mut App) {
    let state = cx.default_global::<OpenWindow>();
    if state.importing {
        if let Some(window) = state.window {
            cx.defer(move |cx| {
                let _ = window.update(cx, |_, window, _| window.activate_window());
            });
        }
        return;
    }
    if Session::global(cx).notes_folder().is_none() {
        // The first-run choice comes before there is anywhere to put a note.
        main_window::show(cx);
        return;
    }
    // The test driver cannot work the system's panel.
    #[cfg(feature = "driver")]
    if let Some(named) = std::env::var_os("RUSSMD_DRIVER_IMPORT") {
        open(from, std::env::split_paths(&named).collect(), cx);
        return;
    }
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: from == From::Bear,
        multiple: from == From::Bear,
        prompt: Some("Choose".into()),
    });
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(paths))) = chosen.await
            && !paths.is_empty()
        {
            cx.update(|cx| open(from, paths, cx));
        }
    })
    .detach();
}

/// Opens the window on what was chosen, in place of the one that is open.
fn open(from: From, paths: Vec<PathBuf>, cx: &mut App) {
    cx.defer(move |cx| {
        if let Some(window) = cx.default_global::<OpenWindow>().window.take() {
            let _ = window.update(cx, |_, window, _| window.remove_window());
        }
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(WIDTH), px(HEIGHT)),
                cx,
            ))),
            titlebar: Some(TitlebarOptions {
                title: Some(from.title().into()),
                appears_transparent: true,
                traffic_light_position: Some(point(px(13.), px(12.))),
            }),
            is_resizable: false,
            is_minimizable: false,
            ..Default::default()
        };
        let opened = gpui_kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| ImportView::new(from, paths, window, cx))
        });
        cx.spawn(async move |cx| {
            let opened = opened.await;
            cx.update(|cx| {
                if let Ok((window, _)) = &opened {
                    cx.default_global::<OpenWindow>().window = Some(*window);
                }
            });
            opened.map(|_| ())
        })
        .detach_and_log_err(cx);
    });
}

/// Closes the window. An import that is running goes on.
pub fn close(cx: &mut App) {
    cx.defer(|cx| {
        if let Some(window) = cx.default_global::<OpenWindow>().window.take() {
            let _ = window.update(cx, |_, window, _| window.remove_window());
        }
    });
}

/// Whether this window is the one in front.
pub fn is_in_front(cx: &mut App) -> bool {
    let window = cx.default_global::<OpenWindow>().window;
    window.is_some() && window == cx.active_window()
}

enum State {
    Reading,
    /// What was chosen could not be read, and why.
    Failed(SharedString),
    Ready(Found),
    Importing {
        written: usize,
        of: usize,
    },
    Done(Done),
}

/// What was read.
enum Found {
    Bear(Box<Export>),
    Links {
        bookmarks: Box<Bookmarks>,
        /// The links that are saved now, which are not brought again.
        saved: Vec<SavedLink>,
    },
}

enum Done {
    Bear(bear::Done),
    Links(bookmarks::Done),
}

pub struct ImportView {
    from: From,
    /// The name of what was chosen.
    source: SharedString,
    state: State,
    choices: Choices,
    /// The folders of the links are made into collections.
    collections: bool,
    /// The name of the folder an import would make now, or that links go in.
    folder: SharedString,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl ImportView {
    fn new(from: From, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let source = match paths.as_slice() {
            [path] => path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            several => counted(several.len(), "item", "items"),
        };
        let session = Session::global(cx);
        let root = session
            .notes_folder()
            .map(PathBuf::from)
            .unwrap_or_default();
        let settings = session.settings.clone();
        let read = cx.background_spawn(async move {
            match from {
                From::Bear => {
                    let export = Export::open(&paths).map(|export| Found::Bear(Box::new(export)));
                    (export, bear::next_folder(&root))
                }
                From::Links => {
                    let path = paths.into_iter().next().unwrap_or_default();
                    let found = Bookmarks::open(&path).and_then(|bookmarks| {
                        Ok(Found::Links {
                            bookmarks: Box::new(bookmarks),
                            saved: library::scan(&root, settings.places())?.links,
                        })
                    });
                    (found, settings.links_folder().to_owned())
                }
            }
        });
        cx.spawn(async move |this, cx| {
            let (read, folder) = read.await;
            let _ = this.update(cx, |this, cx| {
                this.folder = folder.into();
                this.state = match read {
                    Ok(found) => State::Ready(found),
                    Err(error) => State::Failed(crate::document::sentence(&error)),
                };
                cx.notify();
            });
        })
        .detach();
        ImportView {
            from,
            source: source.into(),
            state: State::Reading,
            choices: Choices::default(),
            collections: true,
            folder: SharedString::default(),
            focus,
            _subscriptions: vec![
                cx.observe_window_appearance(window, |_, _, cx| theme::refresh(cx)),
                cx.observe_global::<Palette>(|_, cx| cx.notify()),
            ],
        }
    }

    fn start(&mut self, _: &StartImport, _: &mut Window, cx: &mut Context<Self>) {
        let session = Session::global(cx);
        let Some(root) = session.notes_folder().map(PathBuf::from) else {
            return;
        };
        let settings = session.settings.clone();
        let now = session.clock.now();
        let (choices, collections) = (self.choices, self.collections);
        let of = match &self.state {
            State::Ready(Found::Bear(export)) => export.amount(choices).notes,
            State::Ready(Found::Links { bookmarks, saved }) => {
                bookmarks.amount(saved, self.collections).links
            }
            _ => return,
        };
        if of == 0 {
            return;
        }
        let State::Ready(found) =
            std::mem::replace(&mut self.state, State::Importing { written: 0, of })
        else {
            return;
        };
        cx.default_global::<OpenWindow>().importing = true;
        cx.notify();

        let written = Arc::new(AtomicUsize::new(0));
        let counter = written.clone();
        let import = cx.background_spawn(async move {
            let library = library::scan(&root, settings.places())?;
            let count = |count| counter.store(count, Ordering::Relaxed);
            match found {
                Found::Bear(mut export) => {
                    // The notes that are there decide how a link has to be written.
                    let existing: Vec<PathBuf> =
                        library.notes.into_iter().map(|note| note.rel).collect();
                    export
                        .import(&root, &existing, choices, &count)
                        .map(Done::Bear)
                }
                Found::Links { bookmarks, .. } => Ok(Done::Links(bookmarks.import(
                    &root,
                    Path::new(settings.links_folder()),
                    &library.links,
                    collections,
                    now,
                    &count,
                ))),
            }
        });
        cx.spawn(async move |this, cx| {
            let done = import.await;
            cx.update(|cx| cx.default_global::<OpenWindow>().importing = false);
            let _ = this.update(cx, |this, cx| {
                this.state = match done {
                    Ok(done) => State::Done(done),
                    Err(error) => State::Failed(crate::document::sentence(&error)),
                };
                cx.notify();
            });
        })
        .detach();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK_EVERY).await;
                let going = this.update(cx, |this, cx| match &mut this.state {
                    State::Importing { written: shown, .. } => {
                        let now = written.load(Ordering::Relaxed);
                        if *shown != now {
                            *shown = now;
                            cx.notify();
                        }
                        true
                    }
                    _ => false,
                });
                if !going.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    fn set_tag_folders(
        &mut self,
        action: &SetImportTagFolders,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.from {
            From::Bear => self.choices.tag_folders = action.on,
            From::Links => self.collections = action.on,
        }
        cx.notify();
    }

    fn set_archived(&mut self, action: &SetImportArchived, _: &mut Window, cx: &mut Context<Self>) {
        self.choices.archived = action.on;
        cx.notify();
    }

    /// Lists what was imported in the main window, and closes this one.
    fn show_imported(&mut self, _: &ShowImported, _: &mut Window, cx: &mut Context<Self>) {
        let State::Done(done) = &self.state else {
            return;
        };
        let show: Box<dyn Action> = match done {
            Done::Bear(done) => Box::new(ShowFolder {
                folder: done.folder.clone(),
            }),
            Done::Links(_) => Box::new(ShowLinks),
        };
        close(cx);
        main_window::show_and(cx, move |_, window, cx| window.dispatch_action(show, cx));
    }

    /// What the window holds, and the buttons under it.
    fn contents(&self, palette: &Palette) -> (Div, Vec<AnyElement>) {
        let action = |id, label, action: Option<Box<dyn Action>>| {
            button(id, label, action, palette).into_any_element()
        };
        let cancel = |label| action("close", label, Some(Box::new(CloseImport)));
        let another = || {
            action(
                "choose-another",
                "Choose Another…",
                Some(match self.from {
                    From::Bear => Box::new(ImportFromBear) as Box<dyn Action>,
                    From::Links => Box::new(ImportLinks),
                }),
            )
        };
        match &self.state {
            State::Reading => (
                page("Reading…".into(), self.source.clone(), palette),
                vec![cancel("Cancel")],
            ),
            State::Failed(problem) => (
                page("Nothing was imported".into(), problem.clone(), palette),
                vec![another(), cancel("Close")],
            ),
            State::Ready(Found::Links { bookmarks, saved }) => {
                let amount = bookmarks.amount(saved, self.collections);
                let with = listed(&[
                    (amount.collections, "collection", "collections"),
                    (amount.tags, "tag", "tags"),
                ]);
                let about = match with {
                    Some(with) => format!("{}, with {with}", self.source),
                    None => self.source.to_string(),
                };
                let mut page = page(
                    self.from.counted(amount.links).into(),
                    about.into(),
                    palette,
                );
                if bookmarks.has_folders() {
                    page = page.child(card(
                        div().child(setting_row(
                            "Make collections from folders",
                            "Without it every link goes in one place, for you to sort",
                            Switch::new("import-collections")
                                .accessibility_label("Make collections from folders")
                                .checked(self.collections)
                                .color(palette.secondary)
                                .on_click(|on, window, cx| {
                                    let on = *on;
                                    window
                                        .dispatch_action(Box::new(SetImportTagFolders { on }), cx);
                                }),
                            palette,
                        )),
                        palette,
                    ));
                }
                page = page.child(caption(
                    format!(
                        "Each link is a file in {}. No site is asked for anything, so they come \
                         without pictures. Fetch Again in a link’s details brings its own.",
                        self.folder
                    ),
                    palette,
                ));
                let mut lines = Vec::new();
                for (count, why) in [
                    (amount.saved, " saved already"),
                    (amount.twice, " in the file more than once"),
                    (bookmarks.not_web, " not on the web, such as a script"),
                ] {
                    if count > 0 {
                        lines.push(format!("{}{why}", self.from.counted(count)));
                    }
                }
                if !lines.is_empty() {
                    page = page.child(sentences("Left out", lines, palette));
                }
                let start = (amount.links > 0).then(|| Box::new(StartImport) as Box<dyn Action>);
                (
                    page,
                    vec![cancel("Cancel"), action("import", "Import", start)],
                )
            }
            State::Ready(Found::Bear(export)) => {
                let amount = export.amount(self.choices);
                let title = counted(amount.notes, "note", "notes");
                let with = listed(&[
                    (amount.images, "image", "images"),
                    (amount.files, "other file", "other files"),
                    (amount.tags, "tag", "tags"),
                ]);
                let about = match with {
                    Some(with) => format!("{}, with {with}", self.source),
                    None => self.source.to_string(),
                };
                let mut rows = div().flex().flex_col().gap(px(14.)).child(setting_row(
                    "Make folders from tags",
                    "A note goes in a folder named after its first tag. The tags stay in the note",
                    Switch::new("import-tag-folders")
                        .accessibility_label("Make folders from tags")
                        .checked(self.choices.tag_folders)
                        .color(palette.secondary)
                        .on_click(|on, window, cx| {
                            window.dispatch_action(Box::new(SetImportTagFolders { on: *on }), cx);
                        }),
                    palette,
                ));
                if export.archived() > 0 {
                    rows = rows.child(setting_row(
                        "Bring archived notes",
                        "They go in a folder of their own, called Archive",
                        Switch::new("import-archived")
                            .accessibility_label("Bring archived notes")
                            .checked(self.choices.archived)
                            .color(palette.secondary)
                            .on_click(|on, window, cx| {
                                window.dispatch_action(Box::new(SetImportArchived { on: *on }), cx);
                            }),
                        palette,
                    ));
                }
                let mut page = page(title.into(), about.into(), palette)
                    .child(card(rows, palette))
                    .child(caption(
                        format!(
                            "The notes go in a new folder called {}. Nothing already in your notes is changed.",
                            self.folder
                        ),
                        palette,
                    ));
                if let Some(left_out) = left_out(export.left_out(), palette) {
                    page = page.child(left_out);
                }
                let start: Option<Box<dyn Action>> =
                    (amount.notes > 0).then(|| Box::new(StartImport) as Box<dyn Action>);
                (
                    page,
                    vec![cancel("Cancel"), action("import", "Import", start)],
                )
            }
            State::Importing { written, of } => (
                page(
                    "Importing…".into(),
                    format!("{written} of {}", self.from.counted(*of)).into(),
                    palette,
                )
                .child(progress(*written, *of, palette)),
                vec![],
            ),
            State::Done(Done::Links(done)) => {
                let place = match done.collections {
                    0 => format!("In {}", self.folder),
                    count => format!("In {}", counted(count, "collection", "collections")),
                };
                let mut page = page(
                    format!("{} imported", self.from.counted(done.links)).into(),
                    place.into(),
                    palette,
                );
                if !done.problems.is_empty() {
                    page = page.child(sentences("Not imported", problems(&done.problems), palette));
                }
                (
                    page,
                    vec![
                        action("show-links", "Show Links", Some(Box::new(ShowImported))),
                        cancel("Done"),
                    ],
                )
            }
            State::Done(Done::Bear(done)) => {
                let with = if done.files > 0 {
                    format!(", with {}", counted(done.files, "file", "files"))
                } else {
                    String::new()
                };
                let mut page = page(
                    format!("{} imported", counted(done.notes, "note", "notes")).into(),
                    format!("In the folder {}{with}", done.folder.display()).into(),
                    palette,
                );
                if !done.problems.is_empty() {
                    page = page.child(sentences("Not imported", problems(&done.problems), palette));
                }
                (
                    page,
                    vec![
                        action("show-notes", "Show Notes", Some(Box::new(ShowImported))),
                        cancel("Done"),
                    ],
                )
            }
        }
    }
}

impl Render for ImportView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::global(cx).clone();
        let (page, buttons) = self.contents(&palette);
        div()
            .id("import")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::start))
            .on_action(cx.listener(Self::set_tag_folders))
            .on_action(cx.listener(Self::set_archived))
            .on_action(cx.listener(Self::show_imported))
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.bg)
            .text_color(palette.fg)
            .font_family(SANS)
            .text_size(px(13.))
            .line_height(relative(1.4))
            .child(
                div()
                    .h(px(TITLE_BAR))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_b_1()
                    .border_color(palette.hairline)
                    .text_color(palette.secondary)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.from.title()),
            )
            .child(
                div()
                    .id("import-page")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(page),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .px(px(20.))
                    .py(px(14.))
                    .children(buttons),
            )
    }
}

/// The start of a page: what it is about, and a line under that.
fn page(title: SharedString, about: SharedString, palette: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .px(px(20.))
        .pt(px(18.))
        .pb(px(6.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(
                    div()
                        .id("import-title")
                        .role(Role::Heading)
                        .text_size(px(17.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(caption(about, palette)),
        )
}

fn card(body: Div, palette: &Palette) -> Div {
    div()
        .p(px(14.))
        .rounded(px(8.))
        .bg(palette.field)
        .child(body)
}

/// How far an import has got, as a bar.
fn progress(written: usize, of: usize, palette: &Palette) -> impl IntoElement {
    let share = if of == 0 {
        0.
    } else {
        written as f32 / of as f32
    };
    div()
        .id("import-progress")
        .role(Role::ProgressIndicator)
        .aria_label("Imported so far")
        .w_full()
        .h(px(6.))
        .rounded(px(3.))
        .bg(palette.field)
        .child(
            div()
                .h_full()
                .w(relative(share.clamp(0., 1.)))
                .rounded(px(3.))
                .bg(palette.secondary),
        )
}

/// What is in the export and will not be brought. `None` when that is nothing.
fn left_out(left_out: &LeftOut, palette: &Palette) -> Option<Div> {
    let mut lines = Vec::new();
    let mut count = |count: usize, one: &str, many: &str, why: &str| {
        if count > 0 {
            lines.push(format!("{}{why}", counted(count, one, many)));
        }
    };
    count(left_out.trashed, "note", "notes", " in Bear’s trash");
    count(
        left_out.locked,
        "locked note",
        "locked notes",
        ", which Bear keeps encrypted",
    );
    count(left_out.empty, "empty note", "empty notes", "");
    count(left_out.unused, "file", "files", " that no note shows");
    count(
        left_out.missing,
        "image or file",
        "images or files",
        " that a note shows but the export does not have",
    );
    lines.extend(problems(&left_out.problems));
    (!lines.is_empty()).then(|| sentences("Left out", lines, palette))
}

/// What went wrong, with a long list cut short and the rest counted.
fn problems(all: &[String]) -> Vec<String> {
    let mut lines: Vec<String> = all.iter().take(MOST_PROBLEMS).cloned().collect();
    if all.len() > MOST_PROBLEMS {
        lines.push(format!("And {} more", all.len() - MOST_PROBLEMS));
    }
    lines
}

fn sentences(title: &'static str, lines: Vec<String>, palette: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(3.))
        .child(
            div()
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.secondary)
                .child(title),
        )
        .children(lines.into_iter().map(|line| caption(line, palette)))
}

/// `3 images, 1 other file and 12 tags`, without those there are none of.
fn listed(counts: &[(usize, &str, &str)]) -> Option<String> {
    let mut parts: Vec<String> = counts
        .iter()
        .filter(|(count, _, _)| *count > 0)
        .map(|(count, one, many)| counted(*count, one, many))
        .collect();
    let last = parts.pop()?;
    Some(if parts.is_empty() {
        last
    } else {
        format!("{} and {last}", parts.join(", "))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_comes_with_the_notes_reads_as_a_sentence() {
        let list = |images, files, tags| {
            listed(&[
                (images, "image", "images"),
                (files, "other file", "other files"),
                (tags, "tag", "tags"),
            ])
        };
        assert_eq!(list(0, 0, 0), None);
        assert_eq!(list(1, 0, 0).as_deref(), Some("1 image"));
        assert_eq!(
            list(3, 1, 12).as_deref(),
            Some("3 images, 1 other file and 12 tags")
        );
    }

    #[test]
    fn a_long_list_of_problems_is_cut_short() {
        let all: Vec<String> = (0..25).map(|n| n.to_string()).collect();
        let shown = problems(&all);
        assert_eq!(shown.len(), MOST_PROBLEMS + 1);
        assert_eq!(shown.last().map(String::as_str), Some("And 5 more"));
    }
}
