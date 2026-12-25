//! The pictures on the Links page. Each is read and made the size of a card off the main
//! thread, and only those on show, with some to spare, are kept. Nothing is written to the
//! disk.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::{App, AppContext, Context, RenderImage, Window};

use super::super::Workspace;
use crate::film;

/// As large as a picture is shown, at two pixels to a point: it covers this. When the cards
/// are large the pictures are too, and there is room for fewer.
const SIZE: (u32, u32) = (600, 304);
const LARGE: (u32, u32) = (1100, 580);
/// How many are kept, and how many are read at once.
const KEPT: usize = 128;
const KEPT_LARGE: usize = 40;
const AT_ONCE: usize = 4;

struct Held {
    /// `None` when the file is not there, or is not a picture.
    picture: Option<Arc<RenderImage>>,
    used: u64,
}

#[derive(Default)]
pub(super) struct Pictures {
    held: HashMap<PathBuf, Held>,
    reading: HashSet<PathBuf>,
    /// What the last frame had no picture for, the first card first.
    wanted: Vec<PathBuf>,
    frame: u64,
    large: bool,
    /// Counts the sizes there have been, so that one read for another is not kept.
    sized: u64,
}

impl Pictures {
    pub(super) fn new(large: bool) -> Self {
        Pictures {
            large,
            ..Pictures::default()
        }
    }

    pub(super) fn set_large(&mut self, large: bool, window: &mut Window, cx: &mut App) {
        if self.large != large {
            self.large = large;
            self.sized += 1;
            self.reading.clear();
            self.clear(window, cx);
        }
    }

    /// A frame begins: what the one before it wanted and has not got may be out of sight.
    pub(super) fn begin(&mut self) {
        self.frame += 1;
        self.wanted.clear();
    }

    /// The picture at `path`. `None` while it is being read, and if there is none.
    pub(super) fn get(&mut self, path: &Path) -> Option<Arc<RenderImage>> {
        if let Some(held) = self.held.get_mut(path) {
            held.used = self.frame;
            return held.picture.clone();
        }
        if !self.reading.contains(path) && !self.wanted.iter().any(|wanted| wanted == path) {
            self.wanted.push(path.to_path_buf());
        }
        None
    }

    /// The picture at `path`, if it happens to have been read.
    pub(super) fn peek(&self, path: &Path) -> Option<Arc<RenderImage>> {
        self.held.get(path)?.picture.clone()
    }

    /// Whether the picture at `path` was looked for and is not to be had.
    pub(super) fn is_missing(&self, path: &Path) -> bool {
        self.held
            .get(path)
            .is_some_and(|held| held.picture.is_none())
    }

    fn keep(
        &mut self,
        path: PathBuf,
        picture: Option<Arc<RenderImage>>,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.reading.remove(&path);
        let used = self.frame;
        self.held.insert(path, Held { picture, used });
        let kept = if self.large { KEPT_LARGE } else { KEPT };
        while self.held.len() > kept {
            let oldest = self
                .held
                .iter()
                .filter(|(_, held)| held.used < self.frame)
                .min_by_key(|(_, held)| held.used)
                .map(|(path, _)| path.clone());
            // Every one of them is on show.
            let Some(oldest) = oldest else {
                break;
            };
            if let Some(picture) = self.held.remove(&oldest).and_then(|held| held.picture) {
                cx.drop_image(picture, Some(window));
            }
        }
    }

    /// The page has gone, and so do its pictures.
    pub(super) fn clear(&mut self, window: &mut Window, cx: &mut App) {
        self.wanted.clear();
        for (_, held) in self.held.drain() {
            if let Some(picture) = held.picture {
                cx.drop_image(picture, Some(window));
            }
        }
    }
}

impl Workspace {
    /// Reads what the page wants and has not got, a few at a time.
    pub(super) fn read_link_pictures(&mut self, window: &Window, cx: &mut Context<Self>) {
        while self.saved.pictures.reading.len() < AT_ONCE {
            if self.saved.pictures.wanted.is_empty() {
                return;
            }
            let path = self.saved.pictures.wanted.remove(0);
            self.saved.pictures.reading.insert(path.clone());
            let renderer = cx.svg_renderer();
            let sized = self.saved.pictures.sized;
            let size = if self.saved.pictures.large {
                LARGE
            } else {
                SIZE
            };
            let job = cx.background_spawn({
                let path = path.clone();
                async move { film::small(&path, renderer, size) }
            });
            cx.spawn_in(window, async move |this, cx| {
                let picture = job.await;
                let _ = this.update_in(cx, |this, window, cx| {
                    if sized == this.saved.pictures.sized {
                        this.saved.pictures.keep(path, picture, window, cx);
                    }
                    this.read_link_pictures(window, cx);
                    cx.notify();
                });
            })
            .detach();
        }
    }
}
