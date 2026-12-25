//! What the PDFs and pictures in the notes say, for a search to look in (the plan,
//! section 3.34).
//!
//! `core::file_text` reads them, on a thread of its own. This has the one [`Worker`] there is
//! for the notes folder in use, tells it when the notes have been read again, and holds what
//! has been read so far for the search and for Settings.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{App, Global};
use objc2_foundation::{NSProcessInfo, NSProcessInfoThermalState};
use russmd_core::file_text::system::System;
use russmd_core::file_text::work::{self, Ending, Job, Standing, Worker};
use russmd_core::index::Index;

use crate::session::Session;

/// The least time between two looks at how the reading stands. A search on show is made
/// again at each, and the files come faster than anybody can read the results.
const BETWEEN: Duration = Duration::from_millis(500);

/// How the reading stands, for the views to look at. It is not set until the notes have been
/// read, nor while the setting is off.
#[derive(Default)]
pub struct FileText {
    pub standing: Option<Standing>,
}

impl Global for FileText {}

impl FileText {
    /// How the reading stands, if it has begun.
    pub fn standing(cx: &App) -> Option<&Standing> {
        cx.try_global::<FileText>()?.standing.as_ref()
    }
}

/// What does the reading.
#[derive(Default)]
struct Reading {
    worker: Option<(PathBuf, Worker)>,
    /// The notes as they were last read, for when the setting is turned on.
    notes: Option<(PathBuf, Arc<Index>)>,
    /// What had the caches last, which has to end before anything else has them.
    last: Option<Ending>,
    /// Goes up with each worker, so that one that is ending is not listened to.
    round: usize,
}

impl Global for Reading {}

/// The notes in `root` have been read: what they show is to be read too.
pub fn notes_are(root: &Path, index: Arc<Index>, cx: &mut App) {
    cx.default_global::<Reading>().notes = Some((root.to_path_buf(), index));
    if Session::global(cx).settings.search_files {
        read(cx);
    }
}

/// The setting was turned on or off. Off deletes what was kept, of every notes folder.
pub fn turned(on: bool, cx: &mut App) {
    if on {
        read(cx);
        return;
    }
    let caches = Session::global(cx).cache_dir.clone();
    let reading = cx.default_global::<Reading>();
    end(reading);
    match work::clear_after(caches, reading.last.take()) {
        Ok(clearing) => reading.last = Some(clearing),
        Err(error) => eprintln!("russmd: the text of files could not be deleted: {error}"),
    }
    cx.set_global(FileText::default());
}

fn end(reading: &mut Reading) {
    reading.round += 1;
    if let Some((_, worker)) = reading.worker.take() {
        reading.last = Some(worker.end());
    }
}

/// Tells the worker for the notes folder of the notes as they are, and begins it when there
/// is none.
fn read(cx: &mut App) {
    let caches = Session::global(cx).cache_dir.clone();
    let reading = cx.default_global::<Reading>();
    let Some((root, index)) = reading.notes.clone() else {
        return;
    };
    if let Some((of, worker)) = &reading.worker
        && *of == root
    {
        worker.notes_are(index);
        return;
    }
    end(reading);
    let round = reading.round;
    let (tell, told) = async_channel::unbounded();
    let job = Job {
        caches,
        root: root.clone(),
        reader: Box::new(System::default()),
        may_read: Box::new(may_read),
        tell: Box::new(move |standing| {
            // Nobody listens once the app is quitting.
            let _ = tell.try_send(standing);
        }),
    };
    let worker = match Worker::begin(job, reading.last.take()) {
        Ok(worker) => worker,
        Err(error) => {
            eprintln!("russmd: the text of files cannot be read: {error}");
            return;
        }
    };
    worker.notes_are(index);
    reading.worker = Some((root, worker));
    cx.set_global(FileText::default());
    cx.spawn(async move |cx| {
        while let Ok(mut standing) = told.recv().await {
            while let Ok(newer) = told.try_recv() {
                standing = newer;
            }
            let current = cx.update(|cx| {
                let current = cx.default_global::<Reading>().round == round;
                if current {
                    cx.set_global(FileText {
                        standing: Some(standing),
                    });
                }
                current
            });
            if !current {
                return;
            }
            cx.background_executor().timer(BETWEEN).await;
        }
    })
    .detach();
}

/// Whether this is a time to read: the Mac is not saving power, and is not hot.
fn may_read() -> bool {
    let mac = NSProcessInfo::processInfo();
    !mac.isLowPowerModeEnabled()
        && !matches!(
            mac.thermalState(),
            NSProcessInfoThermalState::Serious | NSProcessInfoThermalState::Critical
        )
}
