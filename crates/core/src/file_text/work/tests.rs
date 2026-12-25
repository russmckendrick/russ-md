#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::sync::mpsc::Receiver as Heard;

use super::super::{Found, Kind, Text};
use super::*;
use crate::library::{self, Places};

const PLACES: Places = Places {
    daily: "Daily",
    links: "Links",
    templates: "Templates",
};
/// Far longer than anything here takes, so that a test that waits for nothing ends.
const LONG: Duration = Duration::from_secs(20);

/// Says that a file holds what its bytes are, and tells of each file as it comes to it. It
/// goes on only when it is let.
struct Slow {
    came_to: Sender<String>,
    go: Mutex<Heard<()>>,
}

impl Reader for Slow {
    fn read(&self, path: &Path, _: Kind, go_on: &dyn Fn() -> bool) -> Answer {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        self.came_to.send(name).unwrap();
        let _ = self.go.lock().unwrap().recv();
        if !go_on() {
            return Answer::Stopped;
        }
        let mut text = Text::default();
        text.push(&fs::read_to_string(path).unwrap());
        Answer::Found(Found::Text(text))
    }
}

struct Setting {
    root: tempfile::TempDir,
    caches: tempfile::TempDir,
    came_to: Heard<String>,
    go: Sender<()>,
    told: Heard<Standing>,
    may_read: Arc<AtomicBool>,
}

impl Setting {
    fn begin() -> (Setting, Worker) {
        let (root, caches) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (came, came_to) = mpsc::channel();
        let (go, gone) = mpsc::channel();
        let (tell, told) = mpsc::channel();
        let may_read = Arc::new(AtomicBool::new(true));
        let may = may_read.clone();
        let worker = Worker::begin(
            Job {
                caches: caches.path().to_path_buf(),
                root: root.path().to_path_buf(),
                reader: Box::new(Slow {
                    came_to: came,
                    go: Mutex::new(gone),
                }),
                may_read: Box::new(move || may.load(Ordering::Acquire)),
                tell: Box::new(move |standing| {
                    let _ = tell.send(standing);
                }),
            },
            None,
        )
        .unwrap();
        let setting = Setting {
            root,
            caches,
            came_to,
            go,
            told,
            may_read,
        };
        (setting, worker)
    }

    fn put(&self, rel: &str, says: &str) {
        fs::write(self.root.path().join(rel), says).unwrap();
    }

    fn index(&self) -> Arc<Index> {
        Arc::new(Index::build(
            &library::scan(self.root.path(), PLACES).unwrap(),
        ))
    }

    /// How many are read and how many there are, the next time it is told.
    fn stands(&self) -> (usize, usize) {
        let standing = self.told.recv_timeout(LONG).unwrap();
        assert_eq!(standing.texts.len(), standing.read);
        (standing.read, standing.files)
    }

    fn comes_to(&self) -> String {
        self.came_to.recv_timeout(LONG).unwrap()
    }
}

#[test]
fn files_are_read_one_by_one_and_what_a_changed_note_shows_is_next() {
    let (setting, worker) = Setting::begin();
    setting.put("Note.md", "![](a.png)\n\n![](b.png)\n\n![](c.png)\n");
    for name in ["a.png", "b.png", "c.png", "d.png"] {
        setting.put(name, "a boiler");
    }
    worker.notes_are(setting.index());
    assert_eq!(setting.stands(), (0, 3));
    assert_eq!(setting.comes_to(), "a.png");

    // While it is on the first, another file comes to the top of the note.
    setting.put(
        "Note.md",
        "![](d.png)\n\n![](a.png)\n\n![](b.png)\n\n![](c.png)\n",
    );
    worker.notes_are(setting.index());
    setting.go.send(()).unwrap();
    assert_eq!(setting.stands(), (1, 3));
    assert_eq!(setting.stands(), (1, 4));
    assert_eq!(setting.comes_to(), "d.png");
    for (read, next) in [(2, "b.png"), (3, "c.png")] {
        setting.go.send(()).unwrap();
        assert_eq!(setting.stands(), (read, 4));
        assert_eq!(setting.comes_to(), next);
    }
    setting.go.send(()).unwrap();
    assert_eq!(setting.stands(), (4, 4));

    // With nothing left it waits for the notes, and ends when it is told to.
    worker.end().join().unwrap();
    assert!(setting.came_to.try_recv().is_err());
}

#[test]
fn it_waits_while_this_is_no_time_to_read_and_loses_nothing() {
    let (setting, worker) = Setting::begin();
    setting.put("Note.md", "![](a.png)\n");
    setting.put("a.png", "a boiler");
    setting.may_read.store(false, Ordering::Release);
    worker.notes_are(setting.index());
    assert_eq!(setting.stands(), (0, 1));
    assert!(
        setting
            .came_to
            .recv_timeout(Duration::from_millis(200))
            .is_err()
    );
    // It becomes one, and stops being one while the file is read: it is read again.
    setting.may_read.store(true, Ordering::Release);
    assert_eq!(setting.comes_to(), "a.png");
    setting.may_read.store(false, Ordering::Release);
    setting.go.send(()).unwrap();
    assert!(
        setting
            .told
            .recv_timeout(Duration::from_millis(200))
            .is_err()
    );
    setting.may_read.store(true, Ordering::Release);
    assert_eq!(setting.comes_to(), "a.png");
    setting.go.send(()).unwrap();
    assert_eq!(setting.stands(), (1, 1));
    worker.end().join().unwrap();
}

#[test]
fn what_is_kept_is_deleted_only_after_the_reading_has_ended() {
    let (setting, worker) = Setting::begin();
    setting.put("Note.md", "![](a.png)\n\n![](b.png)\n");
    setting.put("a.png", "a boiler");
    setting.put("b.png", "a kettle");
    worker.notes_are(setting.index());
    assert_eq!(setting.comes_to(), "a.png");
    setting.go.send(()).unwrap();
    // It is turned off in the middle of the second.
    assert_eq!(setting.comes_to(), "b.png");
    let clearing = clear_after(setting.caches.path().to_path_buf(), Some(worker.end())).unwrap();
    assert!(!clearing.is_finished());
    setting.go.send(()).unwrap();
    clearing.join().unwrap();
    assert_eq!(fs::read_dir(setting.caches.path()).unwrap().count(), 0);
}

/// Cannot read anything until it has been asked so many times.
struct Refuses {
    left: Mutex<usize>,
}

impl Reader for Refuses {
    fn read(&self, _: &Path, _: Kind, _: &dyn Fn() -> bool) -> Answer {
        let mut left = self.left.lock().unwrap();
        if *left > 0 {
            *left -= 1;
            return Answer::Failed("not now".to_owned());
        }
        let mut text = Text::default();
        text.push("a boiler");
        Answer::Found(Found::Text(text))
    }
}

#[test]
fn what_could_not_be_read_is_tried_again_but_not_for_ever() {
    // One picture, refused once, and refused every time.
    for (refusals, reads) in [(1, 1), (100, 0)] {
        let (root, caches) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        fs::write(root.path().join("Note.md"), "![](a.png)\n").unwrap();
        fs::write(root.path().join("a.png"), "").unwrap();
        let (tell, told) = mpsc::channel();
        let worker = Worker::begin(
            Job {
                caches: caches.path().to_path_buf(),
                root: root.path().to_path_buf(),
                reader: Box::new(Refuses {
                    left: Mutex::new(refusals),
                }),
                may_read: Box::new(|| true),
                tell: Box::new(move |standing| {
                    let _ = tell.send(standing);
                }),
            },
            None,
        )
        .unwrap();
        worker.notes_are(Arc::new(Index::build(
            &library::scan(root.path(), PLACES).unwrap(),
        )));
        // It is told of twice a try: before the file, and after it.
        let tries = if reads == 1 { 2 } else { 1 + TRIES };
        let mut last = Standing::default();
        for _ in 0..2 * tries {
            last = told.recv_timeout(LONG).unwrap();
        }
        assert_eq!((last.texts.len(), last.read, last.files), (reads, 1, 1));
        assert!(told.recv_timeout(Duration::from_millis(200)).is_err());
        worker.end().join().unwrap();
    }
}
