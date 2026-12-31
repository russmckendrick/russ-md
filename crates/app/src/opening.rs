//! What macOS asks the app to open: its own `russmd://` addresses, and markdown files
//! opened from Finder or with Open With (the plan, section 3.17).
//!
//! What each address means is settled in `core::address`. An address shows something, or
//! puts words in a box for the user to save. None brings words that go in a note by
//! themselves: the one from the Share menu says where the user's own are waiting. A file outside
//! the notes folder opens in a window of its own and is edited where it is (section
//! 3.35).

use std::path::PathBuf;

use gpui_kit::{App, AppContext, Task};
use russmd_core::address::{self, Asked};
use russmd_core::lang;
use russmd_core::outside::{self, Found};

use crate::capture::{self, Form};
use crate::main_window;
use crate::note_window;
use crate::notices::{self, Level};
use crate::recent;
use crate::services;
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
            Some(Asked::Shared(board)) => services::collect(&board, cx),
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
            .map(|path| (outside::find(&notes, &path), path))
            .collect::<Vec<_>>()
    });
    cx.spawn(async move |cx| {
        let sorted = sorted.await;
        cx.update(|cx| {
            for (found, path) in sorted {
                if let Some((title, why)) = found.problem(&name_of(&path)) {
                    // A file on a drive that is not there is offered still.
                    if found == (Found::Missing { away: false }) {
                        recent::forget(&path, cx);
                    }
                    main_window::show_and(cx, move |_, _, cx| {
                        notices::alert(Level::Info, title, why, &[], cx, |_, _| {});
                    });
                    continue;
                }
                match found {
                    Found::Note(rel) => main_window::show_and(cx, move |workspace, window, cx| {
                        workspace.answer(
                            Asked::Note(rel.to_string_lossy().into_owned()),
                            window,
                            cx,
                        );
                    }),
                    Found::File(found) => {
                        recent::opened(&found, cx);
                        // One that could not come back at launch comes back as it was.
                        let was = recent::remembered(&found, cx);
                        note_window::open_file(root.clone(), found, was, cx).detach();
                    }
                    // Said above.
                    Found::NotANote | Found::Missing { .. } => {}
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
