//! What macOS asks the app to open: its own `russmd://` addresses, and markdown files
//! opened from Finder or with Open With (the plan, section 3.17).
//!
//! What each address means is settled in `core::address`. Nothing here changes a note: an
//! address shows something, or puts words in a box for the user to save. A file outside
//! the notes folder is never edited where it is; the user is asked whether to add a copy.

use std::path::PathBuf;

use gpui_kit::{App, AppContext};
use russmd_core::address::{self, Asked};
use russmd_core::{reading, vault};

use crate::capture::{self, Form};
use crate::main_window;
use crate::notices::{self, Answer, Level};
use crate::session::Session;
use crate::workspace::Start;

/// Hears what macOS asks for. It may ask before the app has finished starting, so what it
/// says waits in a channel until [`init`] reads it.
pub fn listen(application: &gpui_kit::Application) -> async_channel::Receiver<Vec<String>> {
    let (sender, asked) = async_channel::unbounded();
    application.on_open_urls(move |addresses| {
        let _ = sender.try_send(addresses);
    });
    asked
}

/// Answers what was asked for while the app started, and from then on.
pub fn init(asked: async_channel::Receiver<Vec<String>>, cx: &mut App) {
    cx.spawn(async move |cx| {
        while let Ok(addresses) = asked.recv().await {
            cx.update(|cx| answer(addresses, cx));
        }
    })
    .detach();
}

/// Does what each of these addresses asks for.
pub fn answer(addresses: Vec<String>, cx: &mut App) {
    let mut paths = Vec::new();
    for address in addresses {
        match address::read(&address) {
            Some(Asked::File(path)) => paths.push(path),
            Some(Asked::Capture(words)) => capture::with_words(Form::Panel, words, cx),
            Some(Asked::AddTodo(words)) => capture::with_words(Form::Todo, words, cx),
            Some(Asked::SaveLink {
                address,
                title,
                words,
            }) => {
                let page = Start {
                    address,
                    title,
                    words,
                    sent: true,
                    ..Start::default()
                };
                capture::link::with_page(page, cx);
            }
            Some(asked) => {
                main_window::show_and(cx, move |workspace, window, cx| {
                    workspace.answer(asked, window, cx);
                });
            }
            None => main_window::show_and(cx, |_, _, cx| {
                notices::alert(
                    Level::Info,
                    "This link cannot be opened",
                    "It is not one that Russ.MD knows.",
                    &[],
                    cx,
                    |_, _| {},
                );
            }),
        }
    }
    files(paths, cx);
}

/// Opens files: one in the notes folder is shown, and a copy of any other is offered.
pub fn files(paths: Vec<PathBuf>, cx: &mut App) {
    if paths.is_empty() {
        return;
    }
    let Some(root) = Session::global(cx).notes_folder().map(PathBuf::from) else {
        // The first-run choice comes before any note can be opened.
        main_window::show(cx);
        return;
    };
    let sorted = cx.background_spawn(async move {
        paths
            .into_iter()
            .map(|path| (vault::inside(&root, &path), path))
            .collect::<Vec<_>>()
    });
    cx.spawn(async move |cx| {
        let sorted = sorted.await;
        cx.update(|cx| {
            let mut elsewhere = Vec::new();
            for (inside, path) in sorted {
                let is_note = path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(reading::is_markdown);
                match inside {
                    _ if !is_note => {
                        let name = name_of(&path);
                        main_window::show_and(cx, move |_, _, cx| {
                            notices::alert(
                                Level::Info,
                                format!("“{name}” is not a note"),
                                "Russ.MD opens markdown files, whose names end in .md or .markdown.",
                                &[],
                                cx,
                                |_, _| {},
                            );
                        });
                    }
                    Some(rel) => main_window::show_and(cx, move |workspace, window, cx| {
                        workspace.answer(
                            Asked::Note(rel.to_string_lossy().into_owned()),
                            window,
                            cx,
                        );
                    }),
                    None => elsewhere.push(path),
                }
            }
            offer_copies(elsewhere, cx);
        });
    })
    .detach();
}

fn name_of(path: &std::path::Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn offer_copies(paths: Vec<PathBuf>, cx: &mut App) {
    let (title, detail) = match paths.as_slice() {
        [] => return,
        [path] => (
            format!("“{}” is not in your notes folder", name_of(path)),
            "Russ.MD can add a copy to the Inbox. The file itself is left as it is.",
        ),
        several => (
            format!("{} files are not in your notes folder", several.len()),
            "Russ.MD can add copies to the Inbox. The files themselves are left as they are.",
        ),
    };
    let add = if paths.len() == 1 {
        "Add a Copy"
    } else {
        "Add Copies"
    };
    main_window::show_and(cx, move |_, _, cx| {
        notices::alert(
            Level::Info,
            title,
            detail,
            &[Answer::Default(add), Answer::Cancel("Cancel")],
            cx,
            move |answer, cx| {
                if answer == 0 {
                    main_window::show_and(cx, move |workspace, window, cx| {
                        workspace.bring_in(paths, window, cx);
                    });
                }
            },
        );
    });
}
