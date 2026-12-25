//! Reading the files the notes show, one after another, on a thread of its own (the plan,
//! section 3.34).
//!
//! A [`Worker`] is told of each new reading of the notes with [`Worker::notes_are`], and
//! says how it stands as it goes. It reads the files of the newest note first, looks again
//! at what is to be read when the notes change, and waits while it is told that this is no
//! time to read. Whoever has it does not wait for it, except [`Worker::end`], which gives
//! the thread back.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use super::{Answer, Reader, Store, Texts, Wanted, clear};
use crate::file_text;
use crate::index::Index;

/// How often to look whether it has become a time to read.
const LOOK_AGAIN: Duration = Duration::from_millis(if cfg!(test) { 20 } else { 5_000 });

/// When what could not be read is tried again, and how many times. macOS may refuse every
/// picture for a while, as it does when two copies of a new build ask for its model at once.
const TRY_AGAIN: Duration = Duration::from_millis(if cfg!(test) { 20 } else { 60_000 });
const TRIES: usize = 3;

/// How the reading stands.
#[derive(Clone, Debug, Default)]
pub struct Standing {
    /// What the files that have been read say.
    pub texts: Texts,
    /// How many files the notes show that can be read, and how many of those have been.
    pub files: usize,
    pub read: usize,
    /// How many bytes what is kept takes on the disk.
    pub takes: u64,
}

impl Standing {
    pub fn is_reading(&self) -> bool {
        self.read < self.files
    }
}

/// What a worker is made with.
pub struct Job {
    /// The app's folder for what it can make again.
    pub caches: PathBuf,
    /// The notes folder.
    pub root: PathBuf,
    pub reader: Box<dyn Reader + Send>,
    /// Whether this is a time to read. It is asked between files and between pages.
    pub may_read: Box<dyn Fn() -> bool + Send>,
    /// Told how it stands, on the worker's thread, after each file and when the notes have
    /// changed.
    pub tell: Box<dyn Fn(Standing) + Send>,
}

/// A thread that is given back when it has ended.
pub type Ending = JoinHandle<()>;

/// The thread that reads.
pub struct Worker {
    notes: Sender<Arc<Index>>,
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

impl Worker {
    /// Begins reading for one notes folder, once `after`, whatever had the caches before,
    /// has ended.
    pub fn begin(job: Job, after: Option<Ending>) -> std::io::Result<Self> {
        let (notes, asked) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let thread = thread::Builder::new()
            .name("file text".to_owned())
            .spawn(move || {
                be_quiet();
                wait_for(after);
                if !stopped.load(Ordering::Acquire) {
                    read(&job, &asked, &stopped);
                }
            })?;
        Ok(Worker {
            notes,
            stop,
            thread,
        })
    }

    /// The notes are now these.
    pub fn notes_are(&self, index: Arc<Index>) {
        // It is gone only if it failed, and then there is nobody to tell.
        let _ = self.notes.send(index);
    }

    /// Stops it, after the page or the picture it is on, and says when it has.
    pub fn end(self) -> Ending {
        self.stop.store(true, Ordering::Release);
        drop(self.notes);
        self.thread
    }
}

/// Deletes everything that is kept, of every notes folder, once `after` has ended.
pub fn clear_after(caches: PathBuf, after: Option<Ending>) -> std::io::Result<Ending> {
    thread::Builder::new()
        .name("file text".to_owned())
        .spawn(move || {
            wait_for(after);
            if let Err(error) = clear(&caches) {
                eprintln!("russmd: {error}");
            }
        })
}

fn wait_for(after: Option<Ending>) {
    if let Some(after) = after
        && after.join().is_err()
    {
        eprintln!("russmd: reading the text of files ended badly");
    }
}

fn read(job: &Job, notes: &Receiver<Arc<Index>>, stop: &AtomicBool) {
    let mut store = Store::open(&job.caches, &job.root);
    let mut tidied = false;
    let mut next = None;
    let mut wanted = Wanted::default();
    let mut tries = 0;
    let stopped = || stop.load(Ordering::Acquire);
    loop {
        let newer = match next.take() {
            Some(newer) => Some(newer),
            None if tries < TRIES && store.has_failures() => match notes.recv_timeout(TRY_AGAIN) {
                Ok(newer) => Some(newer),
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {
                    tries += 1;
                    store.try_again();
                    None
                }
            },
            None => match notes.recv() {
                Ok(newer) => Some(newer),
                Err(_) => return,
            },
        };
        if let Some(mut index) = newer {
            // Only the last of several is worth looking at.
            while let Ok(newer) = notes.try_recv() {
                index = newer;
            }
            wanted = file_text::wanted(&index);
        }
        if !tidied {
            // Once for each launch: a file taken out of a note may be put back.
            if let Err(error) = store.forget_the_rest(&wanted) {
                eprintln!("russmd: {error}");
            }
            tidied = true;
        }
        let survey = store.survey(&wanted);
        let mut standing = Standing {
            texts: store.texts(),
            files: survey.files,
            read: survey.files - survey.to_read.len(),
            takes: store.takes(),
        };
        (job.tell)(standing.clone());
        'files: for file in &survey.to_read {
            let answer = loop {
                if stopped() {
                    return;
                }
                // The notes have changed: what is new in them is read next.
                match notes.try_recv() {
                    Ok(newer) => {
                        next = Some(newer);
                        break 'files;
                    }
                    Err(TryRecvError::Disconnected) => return,
                    Err(TryRecvError::Empty) => {}
                }
                if !(job.may_read)() {
                    match notes.recv_timeout(LOOK_AGAIN) {
                        Ok(newer) => {
                            next = Some(newer);
                            break 'files;
                        }
                        Err(RecvTimeoutError::Disconnected) => return,
                        Err(RecvTimeoutError::Timeout) => continue,
                    }
                }
                let go_on = || !stopped() && (job.may_read)();
                match job.reader.read(&file.path, file.kind, &go_on) {
                    // It is asked again when it may be read.
                    Answer::Stopped => continue,
                    answer => break answer,
                }
            };
            if stopped() {
                return;
            }
            if let Answer::Failed(why) = &answer {
                eprintln!(
                    "russmd: could not read the text of {}: {why}",
                    file.rel.display()
                );
            }
            if let Err(error) = store.keep(file, answer) {
                eprintln!("russmd: {error}");
            }
            standing.read += 1;
            standing.texts = store.texts();
            standing.takes = store.takes();
            (job.tell)(standing.clone());
        }
    }
}

/// Has macOS put this thread, and what it asks of others, behind what the user is doing.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
fn be_quiet() {
    /// `QOS_CLASS_UTILITY`, for work that goes on for a while and nobody waits for.
    const UTILITY: u32 = 0x11;
    unsafe extern "C" {
        fn pthread_set_qos_class_self_np(class: u32, relative: i32) -> i32;
    }
    // SAFETY: it takes two numbers and changes the thread it is called on alone.
    unsafe { pthread_set_qos_class_self_np(UTILITY, 0) };
}

#[cfg(not(target_os = "macos"))]
fn be_quiet() {}

#[cfg(test)]
mod tests;
