//! What macOS asks the app to open: its own `russmd://` addresses, and markdown files
//! opened from Finder or with Open With (the plan, section 3.17).
//!
//! What each address means is settled in `core::address`. Nothing here changes a note: an
//! address shows something, or puts words in a box for the user to save. A file outside
//! the notes folder opens in a window of its own and is edited where it is (section
//! 3.35).

use std::path::PathBuf;

use gpui_kit::{App, AppContext, Task};
use russmd_core::address::{self, Asked};
use russmd_core::recent::is_away;
use russmd_core::{lang, reading, vault};

use crate::capture::{self, Form};
use crate::main_window;
use crate::note_window;
use crate::notices::{self, Level};
use crate::recent;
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

/// Answers what was asked for while the app started, and from then on. It waits for the
/// windows of the last run to be open, so that what is asked for comes in front of them.
pub fn init(asked: async_channel::Receiver<Vec<String>>, reopened: Task<()>, cx: &mut App) {
    cx.spawn(async move |cx| {
        reopened.await;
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
                    lang::opening::this_link_cannot_be_opened(),
                    lang::opening::it_is_not_one_that_russ(),
                    &[],
                    cx,
                    |_, _| {},
                );
            }),
        }
    }
    files(paths, cx);
}

/// Opens files: one in the notes folder is shown, and any other markdown file is opened
/// where it is, in a window of its own.
pub fn files(paths: Vec<PathBuf>, cx: &mut App) {
    if paths.is_empty() {
        return;
    }
    let Some(root) = Session::global(cx).notes_folder().map(PathBuf::from) else {
        // The first-run choice comes before any note can be opened.
        main_window::show(cx);
        return;
    };
    let notes = root.clone();
    let sorted = cx.background_spawn(async move {
        paths
            .into_iter()
            .map(|path| {
                let inside = vault::inside(&notes, &path);
                // With its links resolved, so that one file has one window.
                let found = std::fs::canonicalize(&path)
                    .ok()
                    .filter(|path| path.is_file());
                let away = found.is_none() && is_away(&path);
                (inside, found, away, path)
            })
            .collect::<Vec<_>>()
    });
    cx.spawn(async move |cx| {
        let sorted = sorted.await;
        cx.update(|cx| {
            for (inside, found, away, path) in sorted {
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
                                lang::opening::is_not_a_note(&name),
                                lang::opening::russ_md_opens_markdown_files_whose(),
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
                    None => match found {
                        Some(found) => {
                            recent::opened(&found, cx);
                            // One that could not come back at launch comes back as it was.
                            let was = recent::remembered(&found, cx);
                            note_window::open_file(root.clone(), found, was, cx).detach();
                        }
                        None => {
                            // A file on a drive that is not there is offered still.
                            if !away {
                                recent::forget(&path, cx);
                            }
                            let why = if away {
                                lang::opening::the_drive_it_is_on_is()
                            } else {
                                lang::opening::there_is_no_file_there()
                            };
                            let name = name_of(&path);
                            main_window::show_and(cx, move |_, _, cx| {
                                notices::alert(
                                    Level::Info,
                                    lang::opening::cannot_be_opened(&name),
                                    why,
                                    &[],
                                    cx,
                                    |_, _| {},
                                );
                            });
                        }
                    },
                }
            }
        });
    })
    .detach();
}

fn name_of(path: &std::path::Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}
