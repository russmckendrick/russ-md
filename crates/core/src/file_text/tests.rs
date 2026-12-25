#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::Cell;
use std::fs::FileTimes;
use std::time::{Duration, SystemTime};

use super::*;
use crate::library::{self, Places};

const PLACES: Places = Places {
    daily: "Daily",
    links: "Links",
    templates: "Templates",
};

/// A notes folder and a folder for the caches, both of which go with the test.
struct Folder {
    root: tempfile::TempDir,
    caches: tempfile::TempDir,
}

impl Folder {
    fn new() -> Self {
        Folder {
            root: tempfile::tempdir().unwrap(),
            caches: tempfile::tempdir().unwrap(),
        }
    }

    /// Writes a file that was last changed `age` seconds before a fixed time.
    fn put(&self, rel: &str, contents: impl AsRef<[u8]>, age: u64) {
        let path = self.root.path().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, contents).unwrap();
        let when = SystemTime::UNIX_EPOCH + Duration::from_secs(1_790_000_000 - age);
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_times(FileTimes::new().set_modified(when))
            .unwrap();
    }

    fn wanted(&self) -> Wanted {
        wanted(&Index::build(
            &library::scan(self.root.path(), PLACES).unwrap(),
        ))
    }

    fn store(&self) -> Store {
        Store::open(self.caches.path(), self.root.path())
    }

    /// Everything in the caches, as paths.
    fn cached(&self) -> Vec<PathBuf> {
        fn list(dir: &Path, found: &mut Vec<PathBuf>) {
            for file in fs::read_dir(dir).unwrap() {
                let path = file.unwrap().path();
                if path.is_dir() {
                    list(&path, found);
                } else {
                    found.push(path);
                }
            }
        }
        let mut found = Vec::new();
        list(self.caches.path(), &mut found);
        found
    }
}

/// Says that a file holds what its bytes are, and counts how many it has read.
#[derive(Default)]
struct Plain(Cell<usize>);

impl Reader for Plain {
    fn read(&self, path: &Path, _: Kind, go_on: &dyn Fn() -> bool) -> Answer {
        if !go_on() {
            return Answer::Stopped;
        }
        self.0.set(self.0.get() + 1);
        Answer::Found(says(&fs::read_to_string(path).unwrap()))
    }
}

fn says(page: &str) -> Found {
    let mut text = Text::default();
    text.push(page);
    Found::Text(text)
}

fn read_all(store: &mut Store, wanted: &Wanted) -> usize {
    let reader = Plain::default();
    for file in store.to_read(wanted) {
        let answer = reader.read(&file.path, file.kind, &|| true);
        store.keep(&file, answer).unwrap();
    }
    reader.0.get()
}

fn rels(files: &[File]) -> Vec<&str> {
    files
        .iter()
        .map(|file| file.rel.to_str().unwrap())
        .collect()
}

fn page<'a>(store: &'a Store, rel: &str) -> Option<&'a str> {
    store
        .text(Path::new(rel))
        .map(|text| text.pages[0].as_str())
}

#[test]
fn what_is_read_goes_by_the_name() {
    for (name, wanted) in [
        ("lease.pdf", Some(Kind::Pdf)),
        ("Lease.PDF", Some(Kind::Pdf)),
        ("a.png", Some(Kind::Picture)),
        ("a.jpeg", Some(Kind::Picture)),
        ("a.HEIC", Some(Kind::Picture)),
        ("a.avif", Some(Kind::Picture)),
        ("a.webp", Some(Kind::Picture)),
        ("a.tiff", Some(Kind::Picture)),
        ("a.gif", Some(Kind::Picture)),
        ("a.svg", None),
        ("a.ico", None),
        ("a.mov", None),
        ("a.docx", None),
        ("a", None),
    ] {
        assert_eq!(kind(Path::new(name)), wanted, "{name}");
    }
}

#[test]
fn the_files_notes_show_are_wanted_those_of_the_newest_note_first() {
    let folder = Folder::new();
    folder.put(
        "Old.md",
        "# Old\n\n![](assets/both.png)\n\n![](assets/old.pdf)\n",
        900,
    );
    folder.put(
        "Work/New.md",
        "# New\n\n![Lease](../assets/lease%20one.pdf) ![](../assets/both.png)\n\n\
         [![A page](../assets/card.jpg)](https://example.com \"example.com\")\n\n\
         [by name]: https://example.com\n\n[![](../assets/card2.jpg)][by name]\n\n\
         ![](../assets/after.png)\n\n[a link](../assets/linked.pdf) ![](../assets/drawing.svg) \
         ![](https://example.com/web.png) ![](../../outside.png)\n\n`![](../assets/code.png)`\n",
        10,
    );
    folder.put(
        "Links/Page.md",
        "# Page\n\n[![Page](../assets/thumbnail.jpg)](https://example.com \"example.com\")\n\n\
         ![](../assets/of-a-link.png)\n",
        5,
    );
    let wanted = folder.wanted();
    assert!(wanted.all);
    assert_eq!(
        wanted.files,
        [
            "assets/lease one.pdf",
            "assets/both.png",
            "assets/after.png",
            "assets/old.pdf"
        ]
        .map(PathBuf::from)
    );
}

#[test]
fn a_file_is_read_once_and_again_when_it_changes() {
    let folder = Folder::new();
    folder.put("Note.md", "![](a.png) ![](b.pdf)", 0);
    folder.put("a.png", "whiteboard", 50);
    folder.put("b.pdf", "lease", 50);
    let wanted = folder.wanted();

    let mut store = folder.store();
    assert_eq!(rels(&store.to_read(&wanted)), ["a.png", "b.pdf"]);
    assert_eq!(read_all(&mut store, &wanted), 2);
    assert_eq!(page(&store, "a.png"), Some("whiteboard"));
    assert_eq!(read_all(&mut store, &wanted), 0);

    // The app is opened again.
    let mut store = folder.store();
    assert_eq!(page(&store, "b.pdf"), Some("lease"));
    assert_eq!(read_all(&mut store, &wanted), 0);

    // It says what it did until it has been read again.
    folder.put("b.pdf", "a new lease", 20);
    assert_eq!(rels(&store.to_read(&wanted)), ["b.pdf"]);
    assert_eq!(page(&store, "b.pdf"), Some("lease"));
    assert_eq!(read_all(&mut store, &wanted), 1);
    assert_eq!(page(&store, "b.pdf"), Some("a new lease"));

    // The same size and another time is a change too.
    folder.put("b.pdf", "a new house", 10);
    assert_eq!(read_all(&mut store, &wanted), 1);
    assert_eq!(page(&folder.store(), "b.pdf"), Some("a new house"));
}

#[test]
fn a_file_that_turns_up_while_another_is_read_is_next() {
    let folder = Folder::new();
    folder.put("Old.md", "![](a.png) ![](b.png)", 100);
    folder.put("a.png", "a", 100);
    folder.put("b.png", "b", 100);
    let mut store = folder.store();
    let first = store.to_read(&folder.wanted()).remove(0);
    assert_eq!(first.rel, Path::new("a.png"));

    folder.put("New.md", "![](new.png)", 0);
    folder.put("new.png", "new", 0);
    store.keep(&first, Answer::Found(says("a"))).unwrap();
    assert_eq!(rels(&store.to_read(&folder.wanted())), ["new.png", "b.png"]);
}

#[test]
fn a_file_changed_while_it_was_read_is_still_to_be_read() {
    let folder = Folder::new();
    folder.put("Note.md", "![](a.png)", 0);
    folder.put("a.png", "before", 50);
    let wanted = folder.wanted();
    let mut store = folder.store();
    let file = store.to_read(&wanted).remove(0);
    folder.put("a.png", "after", 10);
    store.keep(&file, Answer::Found(says("before"))).unwrap();
    assert_eq!(store.found(Path::new("a.png")), None);
    assert!(folder.cached().is_empty());
    assert_eq!(read_all(&mut store, &wanted), 1);
    assert_eq!(page(&store, "a.png"), Some("after"));
}

#[test]
fn one_that_was_stopped_is_still_to_be_read_and_one_that_failed_is_left() {
    let folder = Folder::new();
    folder.put("Note.md", "![](a.png)", 0);
    folder.put("a.png", "a", 50);
    let wanted = folder.wanted();
    let mut store = folder.store();
    let file = store.to_read(&wanted).remove(0);

    let answer = Plain::default().read(&file.path, file.kind, &|| false);
    assert_eq!(answer, Answer::Stopped);
    store.keep(&file, answer).unwrap();
    assert_eq!(store.to_read(&wanted), std::slice::from_ref(&file));

    store
        .keep(&file, Answer::Failed("no memory".to_owned()))
        .unwrap();
    assert!(store.to_read(&wanted).is_empty());
    assert!(folder.cached().is_empty());
    // It is tried again when it changes, and when the app is next opened.
    assert_eq!(folder.store().to_read(&wanted).len(), 1);
    folder.put("a.png", "b", 10);
    assert_eq!(read_all(&mut store, &wanted), 1);
}

#[test]
fn one_that_is_locked_or_damaged_is_remembered_and_says_nothing() {
    let folder = Folder::new();
    folder.put("Note.md", "![](a.pdf) ![](b.pdf) ![](c.png)", 0);
    for name in ["a.pdf", "b.pdf", "c.png"] {
        folder.put(name, name, 50);
    }
    let wanted = folder.wanted();
    let mut store = folder.store();
    for (file, found) in store.to_read(&wanted).iter().zip([
        Found::Locked,
        Found::Damaged,
        Found::Text(Text::default()),
    ]) {
        store.keep(file, Answer::Found(found)).unwrap();
    }
    let store = folder.store();
    assert!(store.to_read(&wanted).is_empty());
    assert_eq!(store.found(Path::new("a.pdf")), Some(&Found::Locked));
    assert_eq!(store.found(Path::new("b.pdf")), Some(&Found::Damaged));
    for name in ["a.pdf", "b.pdf", "c.png"] {
        assert_eq!(store.text(Path::new(name)), None, "{name}");
    }
}

#[test]
fn what_nothing_shows_and_what_is_gone_is_forgotten() {
    let folder = Folder::new();
    folder.put("One.md", "![](a.png) ![](b.png)", 0);
    folder.put("Two.md", "![](c.png)", 0);
    for name in ["a.png", "b.png", "c.png"] {
        folder.put(name, name, 50);
    }
    let mut store = folder.store();
    read_all(&mut store, &folder.wanted());
    store.forget_the_rest(&folder.wanted()).unwrap();
    assert_eq!(folder.cached().len(), 3);

    // `a` is taken out of its note, `b` is deleted, and something else is in the way.
    folder.put("One.md", "![](b.png)", 0);
    fs::remove_file(folder.root.path().join("b.png")).unwrap();
    fs::write(store.dir.join("0000.json.gz"), "not one of ours").unwrap();
    let wanted = folder.wanted();

    // Not while a note could not be read, which may show one of them.
    let unsure = Wanted {
        all: false,
        ..wanted.clone()
    };
    store.forget_the_rest(&unsure).unwrap();
    assert_eq!(folder.cached().len(), 4);

    store.forget_the_rest(&wanted).unwrap();
    assert_eq!(folder.cached(), [place(&store.dir, Path::new("c.png"))]);
    assert_eq!(page(&store, "a.png"), None);
    assert_eq!(page(&store, "b.png"), None);
    assert_eq!(page(&store, "c.png"), Some("c.png"));
}

#[test]
fn nothing_is_forgotten_while_the_notes_folder_is_away() {
    let folder = Folder::new();
    folder.put("Note.md", "![](a.png)", 0);
    folder.put("a.png", "a", 50);
    let wanted = folder.wanted();
    let mut store = folder.store();
    read_all(&mut store, &wanted);
    let away = folder.caches.path().join("away");
    fs::rename(folder.root.path(), &away).unwrap();
    store.forget_the_rest(&wanted).unwrap();
    assert!(store.to_read(&wanted).is_empty());
    assert_eq!(page(&folder.store(), "a.png"), Some("a"));
    fs::rename(&away, folder.root.path()).unwrap();
}

#[test]
fn a_note_in_the_cloud_means_not_every_file_is_known() {
    let folder = Folder::new();
    folder.put("Here.md", "![](a.png)", 0);
    folder.put("There.md", "![](b.png)", 0);
    let library = library::scan_with(folder.root.path(), PLACES, &|path, _| {
        path.ends_with("There.md")
    })
    .unwrap();
    let wanted = wanted(&Index::build(&library));
    assert_eq!(wanted.files, [PathBuf::from("a.png")]);
    assert!(!wanted.all);
}

#[test]
fn clearing_deletes_it_all_and_may_be_done_twice() {
    let folder = Folder::new();
    folder.put("Note.md", "![](a.png)", 0);
    folder.put("a.png", "a", 50);
    fs::write(folder.caches.path().join("other"), "").unwrap();
    read_all(&mut folder.store(), &folder.wanted());
    assert_eq!(folder.cached().len(), 2);
    clear(folder.caches.path()).unwrap();
    clear(folder.caches.path()).unwrap();
    assert_eq!(folder.cached(), [folder.caches.path().join("other")]);
    assert_eq!(folder.store().to_read(&folder.wanted()).len(), 1);
}

#[test]
fn two_notes_folders_are_kept_apart_and_neither_is_written_to() {
    let (one, two) = (Folder::new(), Folder::new());
    for (folder, says) in [(&one, "one"), (&two, "two")] {
        folder.put("Note.md", "![](a.png)", 0);
        folder.put("a.png", says, 50);
        let mut store = Store::open(one.caches.path(), folder.root.path());
        read_all(&mut store, &folder.wanted());
        let mut left: Vec<_> = fs::read_dir(folder.root.path())
            .unwrap()
            .map(|file| file.unwrap().file_name())
            .collect();
        left.sort();
        assert_eq!(left, ["Note.md", "a.png"]);
    }
    assert_eq!(one.cached().len(), 2);
    assert_eq!(page(&one.store(), "a.png"), Some("one"));
}

#[test]
fn what_was_kept_and_cannot_be_understood_is_read_again() {
    let folder = Folder::new();
    folder.put("Note.md", "![](a.png) ![](b.png)", 0);
    folder.put("a.png", "a", 50);
    folder.put("b.png", "b", 50);
    let wanted = folder.wanted();
    let mut store = folder.store();
    read_all(&mut store, &wanted);

    fs::write(place(&store.dir, Path::new("a.png")), "damaged").unwrap();
    let mut old = load(&place(&store.dir, Path::new("b.png"))).unwrap();
    old.format = FORMAT + 1;
    store.write(&old).unwrap();
    let mut store = folder.store();
    assert_eq!(rels(&store.to_read(&wanted)), ["a.png", "b.png"]);
    assert_eq!(read_all(&mut store, &wanted), 2);
    assert!(folder.store().to_read(&wanted).is_empty());
}

#[cfg(unix)]
#[test]
fn only_a_file_in_the_notes_folder_and_on_this_mac_is_read() {
    use std::os::unix::fs::{PermissionsExt as _, symlink};

    let folder = Folder::new();
    let elsewhere = tempfile::tempdir().unwrap();
    fs::write(elsewhere.path().join("secret.png"), "secret").unwrap();
    folder.put(
        "Note.md",
        "![](a.png) ![](gone.png) ![](folder.png) ![](out.png) ![](in.png) ![](away/secret.png)",
        0,
    );
    folder.put("a.png", "a", 50);
    let at = |rel: &str| folder.root.path().join(rel);
    fs::create_dir(at("folder.png")).unwrap();
    symlink(elsewhere.path().join("secret.png"), at("out.png")).unwrap();
    symlink(elsewhere.path(), at("away")).unwrap();
    symlink(at("a.png"), at("in.png")).unwrap();
    let mut store = folder.store();
    let wanted = folder.wanted();
    assert_eq!(rels(&store.to_read(&wanted)), ["a.png", "in.png"]);

    // Reading one a sync service has not downloaded would download it.
    let root = fs::canonicalize(folder.root.path()).unwrap();
    assert!(stamp(&at("a.png"), &root, |_| false).is_some());
    assert!(stamp(&at("a.png"), &root, |_| true).is_none());

    // What is kept is for this account alone.
    read_all(&mut store, &wanted);
    let mode = fs::metadata(&store.dir).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
}

#[test]
fn a_page_is_tidied_and_keeps_its_place() {
    let mut text = Text::default();
    assert!(text.push("  The  of\u{fb01}ce \r\n\n\tis\u{a0}shut\u{ad} \0\u{200b}\u{c}Ring  "));
    assert!(text.push(" \n \u{200b}\n"));
    assert!(text.push("Three"));
    assert_eq!(text.pages, ["The office\nis shut\nRing", "", "Three"]);
    assert!(!text.cut && !text.is_empty());
    assert!(
        Text {
            pages: vec![String::new()],
            cut: false
        }
        .is_empty()
    );
}

#[test]
fn a_very_long_file_is_cut_between_letters() {
    let mut text = Text::default();
    let half = "é".repeat(MOST_TEXT / 4);
    assert!(text.push(&half));
    assert!(!text.push(&format!("x{half}")));
    assert!(text.cut);
    let held: usize = text.pages.iter().map(String::len).sum();
    assert_eq!(held, MOST_TEXT - 1);
    // It can be kept and had back.
    let folder = Folder::new();
    folder.put("Note.md", "![](a.pdf)", 0);
    folder.put("a.pdf", "a", 50);
    let mut store = folder.store();
    let file = store.to_read(&folder.wanted()).remove(0);
    store
        .keep(&file, Answer::Found(Found::Text(text.clone())))
        .unwrap();
    assert_eq!(folder.store().text(Path::new("a.pdf")), Some(&text));
}

#[test]
fn what_is_said_can_be_searched_and_a_search_under_way_keeps_what_it_had() {
    let folder = Folder::new();
    folder.put("Note.md", "# Note\n\n![](a.png)\n\n![](b.png)\n", 0);
    folder.put("a.png", "a boiler", 0);
    folder.put("b.png", "a kettle", 0);
    let wanted = folder.wanted();
    let mut store = folder.store();
    assert!(store.texts().is_empty());
    let before = store.survey(&wanted);
    assert_eq!((before.to_read.len(), before.files), (2, 2));

    let first = &before.to_read[0];
    store
        .keep(
            first,
            Plain::default().read(&first.path, first.kind, &|| true),
        )
        .unwrap();
    let held = store.texts();
    read_all(&mut store, &wanted);
    assert_eq!((held.len(), store.texts().len()), (1, 2));
    let after = store.survey(&wanted);
    assert_eq!((after.to_read.len(), after.files), (0, 2));

    let index = Index::build(&library::scan(folder.root.path(), PLACES).unwrap());
    let found = |typed: &str, texts: &Texts| {
        index
            .search_with(typed, index::Limits::default(), texts)
            .notes
    };
    assert_eq!(found("kettle", &store.texts()), 1);
    assert_eq!(found("kettle", &held), 0);

    // It is the same once the app has been opened again, and says how much it takes.
    let again = folder.store();
    assert_eq!(found("kettle", &again.texts()), 1);
    let on_disk: u64 = folder
        .cached()
        .iter()
        .map(|path| fs::metadata(path).unwrap().len())
        .sum();
    assert_eq!((store.takes(), again.takes()), (on_disk, on_disk));

    // What no note shows is no longer found.
    folder.put("Note.md", "# Note\n\n![](a.png)\n", 0);
    store.forget_the_rest(&folder.wanted()).unwrap();
    assert_eq!(store.texts().len(), 1);
}

#[test]
fn a_file_is_found_where_the_note_shows_it() {
    let text = "# Note\n\n[![A page](a.png)](https://example.com)\n\nSee ![the [old] lease](My%20lease.pdf \"2026\") here.\n\n![](<b c.png>)\n";
    let at = |file: &str| {
        links::place_of_file(text, Path::new("Home/Note.md"), Path::new(file))
            .map(|range| &text[range])
    };
    assert_eq!(
        at("Home/My lease.pdf"),
        Some("![the [old] lease](My%20lease.pdf \"2026\")")
    );
    assert_eq!(at("Home/b c.png"), Some("![](<b c.png>)"));
    // The picture on a card is not one of the files.
    assert_eq!(at("Home/a.png"), None);
    assert_eq!(at("My lease.pdf"), None);
}

#[test]
fn another_program_can_look_at_what_is_kept_and_leaves_nothing_behind() {
    let folder = Folder::new();
    folder.put("Lease.md", "![](lease.pdf)\n", 0);
    folder.put("lease.pdf", "the boiler", 0);
    let look = |root: &Path| kept(folder.caches.path(), root);
    assert!(look(folder.root.path()).is_empty());
    assert!(folder.cached().is_empty());
    assert!(!super::folder(folder.caches.path(), folder.root.path()).exists());

    read_all(&mut folder.store(), &folder.wanted());
    let before = folder.cached();
    assert_eq!(look(folder.root.path()).len(), 1);
    // The path may have been typed with a slash at its end.
    assert_eq!(look(&folder.root.path().join("")).len(), 1);
    assert_eq!(look(Path::new("elsewhere")).len(), 0);
    assert_eq!(folder.cached(), before);
    assert!(super::folder(folder.caches.path(), folder.root.path()).is_dir());
}
