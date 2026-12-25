//! Reminders of todos that are due (the plan, section 3.14; the design document, section
//! 7.15). What is to be said and when is worked out in `russmd_core::remind`; this looks at
//! the clock, says it in the app's own notifications ([`crate::notices`]), and answers their
//! button.
//!
//! The todos are the main window's, as it last read them. While it is closed the notes
//! folder is read here, off the main thread, every few minutes, so reminders go on for as
//! long as the app is running. An app that has been quit says nothing; what it missed that
//! day it says when it is opened.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{App, AppContext, BorrowAppContext, Global, SharedString};
use russmd_core::index::Index;
use russmd_core::library;
use russmd_core::remind::{self, Of, Said};
use russmd_core::todo::Group;

use crate::actions::{SetTodo, ShowTodo};
use crate::document::{self, TodoChange};
use crate::main_window;
use crate::notices::{self, Answer, Button, Level};
use crate::session::Session;
use crate::workspace;

/// How often the clock is looked at. A reminder is given within this of its time.
const LOOK_EVERY: Duration = Duration::from_secs(10);

/// How often the notes are read while the main window, which watches them, is closed.
const READ_EVERY: Duration = Duration::from_secs(5 * 60);

/// What the tag of every reminder starts with, so that a click on one is known.
const TAG: &str = "todo:";

#[derive(Default)]
struct Reminders {
    /// The notes folder the todos are of.
    root: Option<PathBuf>,
    groups: Arc<Vec<Group>>,
    index: Arc<Index>,
    /// When the notes were last read here, or `None` when the main window has read them
    /// since.
    read: Option<Instant>,
    reading: bool,
    said: Said,
    /// The reminders that may still be in Notification Centre, by their tags.
    given: HashMap<SharedString, Of>,
    /// Counts the reminders, so that each has a tag of its own.
    count: usize,
}

impl Global for Reminders {}

/// Starts reminding. Called once, when the app starts.
pub fn init(cx: &mut App) {
    let dir = Session::global(cx).data_dir.clone();
    let said = Said::load(&dir).unwrap_or_else(|problem| {
        eprintln!("russmd: {problem}");
        Said::default()
    });
    cx.set_global(Reminders {
        said,
        ..Reminders::default()
    });
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(LOOK_EVERY).await;
            cx.update(look);
        }
    })
    .detach();
}

/// The main window has read the todos in the notes folder at `root`.
pub fn read(root: PathBuf, groups: Arc<Vec<Group>>, cx: &mut App) {
    if !cx.has_global::<Reminders>() {
        return;
    }
    cx.update_global::<Reminders, _>(|reminders, _| {
        reminders.root = Some(root);
        reminders.groups = groups;
        reminders.read = None;
    });
    look(cx);
}

/// Says what is due now and has not been said.
fn look(cx: &mut App) {
    let session = Session::global(cx);
    let Some(root) = session.notes_folder().map(PathBuf::from) else {
        return;
    };
    if !session.settings.todo_reminders {
        return;
    }
    let now = session.clock.now();
    let morning = session.settings.reminder_time();
    let dir = session.data_dir.clone();
    if !main_window::is_open(cx) {
        read_here(root.clone(), cx);
    }
    let (due, done, said) = cx.update_global::<Reminders, _>(|reminders, _| {
        // Until the notes have been read there may be todos that are not known of.
        if reminders.root.as_ref() != Some(&root) {
            return (Vec::new(), Vec::new(), None);
        }
        let before = reminders.said.clone();
        let due = remind::now(&reminders.groups, &mut reminders.said, now, morning);
        let done: Vec<SharedString> = reminders
            .given
            .iter()
            .filter(|(_, of)| find(&reminders.groups, of).is_none())
            .map(|(tag, _)| tag.clone())
            .collect();
        for tag in &done {
            reminders.given.remove(tag);
        }
        let due: Vec<_> = due
            .into_iter()
            .map(|reminder| {
                reminders.count += 1;
                // The morning's takes the place of the day before's.
                let tag: SharedString = match &reminder.of {
                    Some(_) => format!("{TAG}{}", reminders.count).into(),
                    None => format!("{TAG}day").into(),
                };
                if let Some(of) = &reminder.of {
                    reminders.given.insert(tag.clone(), of.clone());
                }
                (tag, reminder)
            })
            .collect();
        let said = (reminders.said != before).then(|| reminders.said.clone());
        (due, done, said)
    });
    for tag in done {
        notices::withdraw(&tag, cx);
    }
    for (tag, reminder) in due {
        let buttons: &[Button] = match reminder.of {
            Some(_) => &[Button::MarkAsDone],
            None => &[],
        };
        notices::post(tag, reminder.title, reminder.body, buttons, cx);
    }
    if let Some(said) = said {
        cx.background_spawn(async move {
            if let Err(problem) = said.save(&dir) {
                eprintln!("russmd: {problem}");
            }
        })
        .detach();
    }
}

/// Reads the todos off the main thread, if it is time to.
fn read_here(root: PathBuf, cx: &mut App) {
    let settings = Session::global(cx).settings.clone();
    let index = cx.update_global::<Reminders, _>(|reminders, _| {
        let fresh = reminders.root.as_ref() == Some(&root)
            && reminders
                .read
                .is_some_and(|read| read.elapsed() < READ_EVERY);
        if fresh || reminders.reading {
            return None;
        }
        reminders.reading = true;
        Some(reminders.index.clone())
    });
    let Some(index) = index else {
        return;
    };
    let reading = cx.background_spawn({
        let root = root.clone();
        async move {
            let library = library::scan(&root, settings.places())?;
            let index = index.updated(&library);
            let groups = index.todos(&library, settings.places());
            Ok::<_, russmd_core::Error>((index, groups))
        }
    });
    cx.spawn(async move |cx| {
        let read = reading.await;
        cx.update(|cx| {
            // The main window may have opened and read them meanwhile, and knows better.
            let open = main_window::is_open(cx);
            cx.update_global::<Reminders, _>(|reminders, _| {
                reminders.reading = false;
                reminders.read = Some(Instant::now());
                match read {
                    Ok((index, groups)) if !open => {
                        reminders.root = Some(root);
                        reminders.index = Arc::new(index);
                        reminders.groups = Arc::new(groups);
                    }
                    Ok(_) => {}
                    Err(problem) => eprintln!("russmd: {problem}"),
                }
            });
            if !open {
                look(cx);
            }
        });
    })
    .detach();
}

/// Where the todo a reminder was of is now, if it is still to do. Something may have been
/// written above it since, so it is found by what it says, nearest to where it was.
fn find(groups: &[Group], of: &Of) -> Option<usize> {
    groups
        .iter()
        .filter(|group| group.rel == of.note)
        .flat_map(|group| &group.items)
        .filter(|item| !item.done && item.text == of.text)
        .map(|item| item.line)
        .min_by_key(|line| line.abs_diff(of.line))
}

/// Whether `tag` is a reminder's. A click on one shows the Todo page, and its button ticks
/// the todo.
pub fn answered(tag: &str, button: Option<Button>, cx: &mut App) -> bool {
    if !tag.starts_with(TAG) {
        return false;
    }
    let todo = cx.update_global::<Reminders, _>(|reminders, _| {
        let of = reminders.given.remove(tag)?;
        let line = find(&reminders.groups, &of)?;
        Some(SetTodo {
            note: of.note,
            line,
            text: of.text.into(),
            done: true,
        })
    });
    match (button, todo) {
        (Some(Button::MarkAsDone), Some(todo)) => tick(todo, cx),
        // It has been done, or this is a reminder from before the app was last opened: the
        // page shows how things are.
        _ => cx.dispatch_action(&ShowTodo),
    }
    true
}

fn tick(todo: SetTodo, cx: &mut App) {
    // In the main window if there is one, which may have the note open.
    if let Some((window, workspace)) = workspace::Current::get(cx) {
        let _ = window.update(cx, |_, window, cx| {
            workspace.update(cx, |workspace, cx| workspace.set_todo(&todo, window, cx));
        });
        return;
    }
    let session = Session::global(cx);
    let Some(root) = session.notes_folder().map(PathBuf::from) else {
        return;
    };
    let written = document::change_todo_in_file(
        root,
        todo.note,
        todo.line,
        todo.text.to_string(),
        TodoChange::Done(true),
        cx,
    );
    cx.spawn(async move |cx| {
        let outcome = written.recv().await;
        cx.update(|cx| {
            // What was ticked is read again at the next look.
            cx.update_global::<Reminders, _>(|reminders, _| reminders.read = None);
            if let Ok(Err(problem)) = outcome {
                notices::alert(
                    Level::Warning,
                    "The todo could not be changed",
                    problem.to_string(),
                    &[],
                    cx,
                    |_, _| {},
                );
            }
        });
    })
    .detach();
}

/// Gives a reminder now, so that the user can see one, and macOS can ask whether the app
/// may.
pub fn try_one(cx: &mut App) {
    let title = "This is a reminder";
    let body = "Todos that are due are said like this";
    if notices::post(format!("{TAG}try"), title, body, &[], cx) {
        return;
    }
    notices::alert(
        Level::Info,
        "Reminders need the installed app",
        "macOS shows notifications only for an app that runs from its bundle.",
        &[Answer::Default("OK")],
        cx,
        |_, _| {},
    );
}
