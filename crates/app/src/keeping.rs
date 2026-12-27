//! Saving a web page to Links from anywhere in the app, and asking a page what it is (the
//! plan, section 3.31).
//!
//! A link can be saved with the main window closed: from the box the shortcut opens, from
//! the one under the menu bar icon, and from a card in a note that has its own window. So
//! none of this belongs to a window. When the main window is there it is told of the new
//! link, and what its page answers goes through the same queue as an edit made there.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::{App, AppContext, Context, Entity, EventEmitter, Global, SharedString, Task};
use russmd_core::clip::{self, Clip};
use russmd_core::dates::Date;
use russmd_core::library::SavedLink;
use russmd_core::link::{self, New};
use russmd_core::{Error, images, lang};

use crate::document;
use crate::session::Session;
use crate::workspace;

/// What a page that was asked has said.
#[derive(Clone)]
pub enum Answer {
    Asking,
    /// `None` when nothing came back.
    Came(Option<Arc<Clip>>),
}

/// A page has answered, or has not and will not.
pub struct Answered {
    pub address: String,
    pub clip: Option<Arc<Clip>>,
}

/// What pages have said that a link may yet be made of, by address. A page is asked once.
#[derive(Default)]
pub struct Pages {
    answers: HashMap<String, Answer>,
    /// How many boxes are open that may want an answer.
    held: usize,
}

impl EventEmitter<Answered> for Pages {}

struct ThePages(Entity<Pages>);

impl Global for ThePages {}

impl Pages {
    pub fn global(cx: &mut App) -> Entity<Pages> {
        if let Some(pages) = cx.try_global::<ThePages>() {
            return pages.0.clone();
        }
        let pages = cx.new(|_| Pages::default());
        cx.set_global(ThePages(pages.clone()));
        pages
    }

    pub fn answer(&self, address: &str) -> Option<&Answer> {
        self.answers.get(address)
    }

    /// Keeps what pages say until [`Self::release`].
    pub fn hold(&mut self) {
        self.held += 1;
    }

    pub fn release(&mut self) {
        self.held = self.held.saturating_sub(1);
        if self.held == 0 {
            self.answers
                .retain(|_, answer| matches!(answer, Answer::Asking));
        }
    }

    /// Asks the page at `address` what it is, unless it has been asked. Says whether it is
    /// one that may be: an address on this Mac or its network, or one that seems to hold a
    /// key, is never asked.
    pub fn ask(&mut self, address: &str, cx: &mut Context<Self>) -> bool {
        let Some(wanted) = clip::pasted(address) else {
            return false;
        };
        if self.answers.contains_key(address) {
            return true;
        }
        let address = address.to_owned();
        self.answers.insert(address.clone(), Answer::Asking);
        let text = Session::global(cx).settings.links_keep_text;
        let job = cx.background_spawn(async move { clip::fetch_with(&wanted, text) });
        cx.spawn(async move |this, cx| {
            let clip = match job.await {
                Ok(clip) => Some(Arc::new(clip)),
                Err(error) => {
                    eprintln!("russmd: {error}");
                    None
                }
            };
            let _ = this.update(cx, |this, cx| {
                if this.held > 0 {
                    this.answers
                        .insert(address.clone(), Answer::Came(clip.clone()));
                } else {
                    this.answers.remove(&address);
                }
                cx.emit(Answered { address, clip });
                cx.notify();
            });
        })
        .detach();
        true
    }
}

/// The addresses that are saved, by what is the same for two of one page, so that a card
/// in a note can say that its page is. The main window keeps it up to date.
#[derive(Default)]
pub struct Kept(HashMap<String, PathBuf>);

impl Global for Kept {}

impl Kept {
    /// The link for this address, by its path in the notes folder.
    pub fn at(address: &str, cx: &App) -> Option<PathBuf> {
        cx.try_global::<Kept>()?.0.get(&link::key(address)).cloned()
    }

    pub fn set(links: &[SavedLink], cx: &mut App) {
        let kept: HashMap<_, _> = links
            .iter()
            .filter(|link| !link.cloud)
            // The last one saved is first, and the first is the one the box shows.
            .rev()
            .map(|link| (link::key(&link.page.address), link.rel.clone()))
            .collect();
        // Every card that is on show looks at this, so it is left alone when it is right.
        if cx.try_global::<Kept>().is_none_or(|had| had.0 != kept) {
            cx.set_global(Kept(kept));
        }
    }

    fn add(address: &str, rel: &Path, cx: &mut App) {
        let mut kept = std::mem::take(&mut cx.default_global::<Kept>().0);
        kept.insert(link::key(address), rel.to_owned());
        cx.set_global(Kept(kept));
    }
}

/// Whether the page of a new link is to be asked for what it does not say yet.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Then {
    Ask,
    /// A card in a note has said it all.
    Leave,
}

/// Makes the link's file, and has the main window show it if there is one. Returns where
/// it is, or why it could not be made.
pub fn save(
    new: New,
    folder: PathBuf,
    then: Then,
    cx: &mut App,
) -> Task<Result<PathBuf, SharedString>> {
    let session = Session::global(cx);
    let Some(root) = session.notes_folder().map(PathBuf::from) else {
        return Task::ready(Err(lang::common::there_is_no_notes_folder_to().into()));
    };
    let when = session.clock.now();
    let address = new.address.clone();
    let folder_of = root.clone();
    let job = cx.background_spawn(async move {
        let picture = new
            .picture
            .as_deref()
            .and_then(|picture| copied(&root, picture, when.date));
        link::create(&root, &folder, &New { picture, ..new }, when)
    });
    cx.spawn(async move |cx| {
        let made = job.await.map_err(|error: Error| {
            eprintln!("russmd: {error}");
            document::brief(&error)
        })?;
        cx.update(|cx| {
            Kept::add(&address, &made, cx);
            is_made(&folder_of, &made, address, then, cx);
        });
        Ok(made)
    })
}

/// A copy of a picture that a note shows, for a link to have as its own. Without it the
/// link has no picture, which is no reason not to save it.
fn copied(root: &Path, picture: &Path, date: Date) -> Option<PathBuf> {
    let name = picture.file_name()?.to_string_lossy().into_owned();
    let bytes = std::fs::read(picture).ok()?;
    match images::save_file(root, date, &name, &bytes) {
        Ok(added) => Some(added.rel),
        Err(error) => {
            eprintln!("russmd: {error}");
            None
        }
    }
}

fn is_made(root: &Path, link: &Path, address: String, then: Then, cx: &mut App) {
    if let Some((window, workspace)) = workspace::Current::get(cx)
        && workspace.read(cx).root() == root
    {
        let link = link.to_owned();
        let told = window.update(cx, |_, window, cx| {
            workspace.update(cx, |workspace, cx| {
                let ask = (then == Then::Ask).then_some(address.clone());
                workspace.link_is_made(link, ask, window, cx);
            });
        });
        if told.is_ok() {
            return;
        }
    }
    if then == Then::Leave {
        return;
    }
    let pages = Pages::global(cx);
    let (root, link) = (root.to_owned(), link.to_owned());
    let today = Session::global(cx).clock.today();
    let fill = move |clip: Arc<Clip>, cx: &mut App| {
        cx.background_spawn(async move {
            if let Err(error) = link::fill(&root, &link, &clip, today) {
                eprintln!("russmd: {error}");
            }
        })
        .detach();
    };
    match pages.read(cx).answer(&address).cloned() {
        Some(Answer::Came(Some(clip))) => fill(clip, cx),
        // An answer that came to nothing is not asked for again.
        Some(Answer::Came(None)) => {}
        Some(Answer::Asking) | None => {
            if !pages.update(cx, |pages, cx| pages.ask(&address, cx)) {
                return;
            }
            let (sender, came) = async_channel::bounded(1);
            let heard = cx.subscribe(&pages, move |_, answered: &Answered, _| {
                if answered.address == address {
                    let _ = sender.try_send(answered.clip.clone());
                }
            });
            cx.spawn(async move |cx| {
                if let Ok(Some(clip)) = came.recv().await {
                    cx.update(|cx| fill(clip, cx));
                }
                drop(heard);
            })
            .detach();
        }
    }
}
