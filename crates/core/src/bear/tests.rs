#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::io::Write as _;
use std::time::{Duration, UNIX_EPOCH};

use zip::write::SimpleFileOptions;

use super::*;

const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 1, 2, 3];

fn info(id: &str, more: &str) -> Vec<u8> {
    format!(
        r#"{{"version": 2, "type": "net.daringfireball.markdown", "net.shinyfrog.bear": {{
            "uniqueIdentifier": "{id}", "creationDate": "2024-03-01T09:30:00Z",
            "modificationDate": "2025-07-02T10:00:00+0100"{more} }} }}"#
    )
    .into_bytes()
}

fn zipped(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, bytes) in entries {
        zip.start_file(*name, options).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn backup() -> Vec<u8> {
    zipped(&[
        ("B/Trip.textbundle/text.md", b"# Trip\n#travel/two words#\n![](assets/photo%201.png)<!-- {\"width\":9} -->\n[Tickets](assets/tickets.pdf)\n==Pack== [[Budget: 2027/Food]] and [this](bear://x-callback-url/open-note?id=B)\n![](assets/gone.png)\n".to_vec()),
        ("B/Trip.textbundle/info.json", info("A", "")),
        ("B/Trip.textbundle/assets/photo 1.png", PNG.to_vec()),
        ("B/Trip.textbundle/assets/tickets.pdf", b"%PDF-1.4".to_vec()),
        ("B/Trip.textbundle/assets/unused.png", PNG.to_vec()),
        ("B/Budget.textbundle/text.md", b"# Budget: 2027\nBack to [[Trip]]\n".to_vec()),
        ("B/Budget.textbundle/info.json", info("B", "")),
        ("B/Old.textbundle/text.md", b"# Trip\n#travel\n".to_vec()),
        ("B/Old.textbundle/info.json", info("C", ", \"archived\": 1")),
        ("B/Binned.textbundle/text.md", b"# Binned\n".to_vec()),
        ("B/Binned.textbundle/info.json", info("D", ", \"trashed\": 1")),
        ("B/Secret.textbundle/text.md", b"x".to_vec()),
        ("B/Secret.textbundle/info.json", info("E", ", \"encrypted\": 1")),
        ("B/Blank.textbundle/text.md", b" \n".to_vec()),
        ("B/Blank.textbundle/info.json", info("F", "")),
        ("../../climb.textbundle/text.md", b"# Climb\n".to_vec()),
    ])
}

struct Set {
    dir: tempfile::TempDir,
    root: PathBuf,
}

fn set() -> Set {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("notes");
    fs::create_dir(&root).unwrap();
    Set { dir, root }
}

impl Set {
    fn put(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        path
    }

    fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.root.join(rel)).unwrap_or_else(|_| panic!("no {rel}"))
    }
}

/// Every file under a folder, as paths inside it.
fn tree(root: &Path) -> Vec<String> {
    fn walk(dir: &Path, root: &Path, into: &mut Vec<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, root, into);
            } else {
                into.push(path.strip_prefix(root).unwrap().display().to_string());
            }
        }
    }
    let mut found = Vec::new();
    walk(root, root, &mut found);
    found.sort();
    found
}

#[test]
fn a_backup_is_looked_at_without_writing_anything() {
    let set = set();
    let export = Export::open(&[set.put("b.bear2bk", &backup())]).unwrap();
    assert_eq!(
        export.amount(Choices::default()),
        Amount {
            notes: 3,
            images: 1,
            files: 1,
            tags: 2
        }
    );
    let without = Choices {
        archived: false,
        ..Choices::default()
    };
    assert_eq!(export.amount(without).notes, 2);
    assert_eq!(export.archived(), 1);
    assert_eq!(
        *export.left_out(),
        LeftOut {
            trashed: 1,
            locked: 1,
            empty: 1,
            unused: 1,
            missing: 1,
            problems: Vec::new()
        }
    );
    assert!(tree(&set.root).is_empty());
}

#[test]
fn a_backup_is_brought_in() {
    let set = set();
    let mut export = Export::open(&[set.put("b.bear2bk", &backup())]).unwrap();
    let told = std::cell::RefCell::new(Vec::new());
    let done = export
        .import(&set.root, &[], Choices::default(), &|count| {
            told.borrow_mut().push(count);
        })
        .unwrap();
    assert_eq!(done.problems, Vec::<String>::new());
    assert_eq!((done.notes, done.files), (3, 2));
    assert_eq!(done.folder, Path::new("Bear"));
    assert_eq!(*told.borrow(), [1, 2, 3]);
    assert_eq!(
        tree(&set.root),
        [
            "Bear/Archive/travel/Trip.md",
            "Bear/Budget 2027.md",
            "Bear/travel/two-words/Trip.md",
            "assets/2024/03/photo 1.png",
            "assets/2024/03/tickets.pdf",
        ]
    );
    assert_eq!(
        set.read("Bear/travel/two-words/Trip.md"),
        "# Trip\n#travel/two-words\n![](../../../assets/2024/03/photo%201.png)\n[Tickets](../../../assets/2024/03/tickets.pdf)\n<mark>Pack</mark> [[Budget 2027#Food]] and [[Budget 2027|this]]\n![](assets/gone.png)\n"
    );
    // The link leads to the note that is not archived.
    let names = Names::new(tree(&set.root).iter().filter(|rel| rel.ends_with(".md")));
    let text = set.read("Bear/Budget 2027.md");
    let link = crate::links::find(&text).remove(0);
    assert_eq!(
        names.resolve(Path::new("Bear/Budget 2027.md"), link.parts(&text).target),
        Some(Path::new("Bear/travel/two-words/Trip.md"))
    );
    let metadata = fs::metadata(set.root.join("Bear/Budget 2027.md")).unwrap();
    let at = |seconds| UNIX_EPOCH + Duration::from_secs(seconds);
    assert_eq!(metadata.modified().unwrap(), at(1_751_446_800));
    #[cfg(target_os = "macos")]
    assert_eq!(metadata.created().unwrap(), at(1_709_285_400));
}

#[test]
fn nothing_that_was_there_is_changed() {
    let set = set();
    fs::create_dir_all(set.root.join("Bear")).unwrap();
    fs::write(set.root.join("Bear/Trip.md"), "mine").unwrap();
    fs::create_dir_all(set.root.join("assets/2024/03")).unwrap();
    fs::write(set.root.join("assets/2024/03/photo 1.png"), "mine too").unwrap();
    assert_eq!(next_folder(&set.root), "Bear 2");
    let mut export = Export::open(&[set.put("b.bear2bk", &backup())]).unwrap();
    let flat = Choices {
        tag_folders: false,
        archived: true,
    };
    let done = export
        .import(&set.root, &["Bear/Trip.md".into()], flat, &|_| {})
        .unwrap();
    assert_eq!(done.folder, Path::new("Bear 2"));
    assert_eq!(set.read("Bear/Trip.md"), "mine");
    assert_eq!(set.read("assets/2024/03/photo 1.png"), "mine too");
    assert!(
        set.read("Bear 2/Trip.md")
            .contains("](../assets/2024/03/photo%201%202.png)")
    );
    assert!(set.root.join("Bear 2/Archive/Trip.md").is_file());
}

#[test]
fn a_link_reaches_the_imported_note_when_another_has_its_name() {
    let set = set();
    let path = set.put(
        "b.bear2bk",
        &zipped(&[
            ("a.textbundle/text.md", b"# A\n#one\n[[Plan]]\n".to_vec()),
            ("b.textbundle/text.md", b"# Plan\n#two\n".to_vec()),
        ]),
    );
    let mut export = Export::open(&[path]).unwrap();
    export
        .import(&set.root, &["Plan.md".into()], Choices::default(), &|_| {})
        .unwrap();
    assert_eq!(
        set.read("Bear/one/A.md"),
        "# A\n#one\n[[Bear/two/Plan|Plan]]\n"
    );
}

#[test]
fn exports_of_every_shape_are_read() {
    let set = set();
    // Loose folders, one zipped to a file, and plain markdown beside its images.
    set.put(
        "out/One.textbundle/text.markdown",
        b"# One\n![](assets/a.png)",
    );
    set.put("out/One.textbundle/info.json", &info("1", ""));
    set.put("out/One.textbundle/assets/a.png", PNG);
    set.put("out/One.textbundle/assets/kept.zip", b"not a zip of notes");
    set.put(
        "out/Two.textpack",
        &zipped(&[
            ("Two.textbundle/text.md", b"# Two".to_vec()),
            ("Two.textbundle/info.json", info("2", "")),
        ]),
    );
    set.put("out/Three.md", b"# Three\n![](Three/b.png) [Two](Two.md)");
    set.put("out/Three/b.png", PNG);
    set.put("out/.hidden.md", b"# Hidden");
    let mut export = Export::open(&[set.dir.path().join("out")]).unwrap();
    assert_eq!(export.left_out().problems, Vec::<String>::new());
    assert_eq!(export.left_out().unused, 1);
    let done = export
        .import(&set.root, &[], Choices::default(), &|_| {})
        .unwrap();
    assert_eq!((done.notes, done.files), (3, 2));
    assert!(
        set.read("Bear/One.md")
            .contains("](../assets/2024/03/a.png)")
    );
    assert!(set.read("Bear/Three.md").contains("/b.png) [Two](Two.md)"));

    // A zip of backups, as Bear nests them, and a single bundle chosen on its own.
    let nested = set.put("all.zip", &zipped(&[("in/b.bear2bk", backup())]));
    assert_eq!(Export::open(&[nested]).unwrap().drafts.len(), 3);
    let one = set.dir.path().join("out/One.textbundle");
    assert_eq!(Export::open(&[one]).unwrap().drafts.len(), 1);
}

#[test]
fn names_that_are_the_same_are_numbered() {
    let set = set();
    let path = set.put(
        "b.bear2bk",
        &zipped(&[
            ("1.textbundle/text.md", b"# Same\n#Work\n".to_vec()),
            ("2.textbundle/text.md", b"# same\n#work\n".to_vec()),
            ("3.textbundle/text.md", b"# ///\n#work\n".to_vec()),
        ]),
    );
    let mut export = Export::open(&[path]).unwrap();
    export
        .import(&set.root, &[], Choices::default(), &|_| {})
        .unwrap();
    assert_eq!(
        tree(&set.root),
        [
            "Bear/Work/Same.md",
            "Bear/Work/Untitled.md",
            "Bear/Work/same 2.md"
        ]
    );
}

#[test]
fn an_accent_spelled_another_way_still_finds_its_file() {
    let set = set();
    let path = set.put(
        "b.bear2bk",
        &zipped(&[
            (
                "1.textbundle/text.md",
                "# A\n![](assets/caf\u{e9}.png)".into(),
            ),
            ("1.textbundle/assets/cafe\u{301}.png", PNG.to_vec()),
        ]),
    );
    let export = Export::open(&[path]).unwrap();
    assert_eq!(export.amount(Choices::default()).images, 1);
    assert_eq!(export.left_out().missing, 0);
}

#[test]
fn what_is_not_an_export_says_so() {
    let set = set();
    let wrong = |name: &str, bytes: &[u8]| {
        Export::open(&[set.put(name, bytes)])
            .err()
            .map(|error| error.to_string())
            .unwrap_or_default()
    };
    assert!(wrong("a.bear2bk", b"rubbish").contains("a.bear2bk"));
    assert!(wrong("b.zip", &zipped(&[("x.png", PNG.to_vec())])).contains("no notes"));
    let database = zipped(&[("Application Data/database.sqlite", b"SQLite".to_vec())]);
    assert!(wrong("c.bear2bk", &database).contains("TextBundle"));
    assert!(Export::open(&[set.dir.path().join("none.bear2bk")]).is_err());
}

#[test]
fn an_export_as_markdown_keeps_attachments_with_their_note() {
    let set = set();
    set.put(
        "out/Trip.md",
        b"# Trip\ncolour #FF4E6B\n[list.md](Trip/my%20list.md)<!-- {\"embed\":\"true\"} -->\n[a.zip](Trip/a.zip)<!-- {\"embed\":\"true\"} -->\n![](Trip/gone.png) [x](example.com/a)\n#travel\n",
    );
    set.put("out/Trip/my list.md", b"# A list\n");
    set.put(
        "out/Trip/a.zip",
        &zipped(&[("Inside.md", b"# Inside\n".to_vec())]),
    );
    set.put("out/Trip/unused.txt", b"x");
    set.put(
        "out/Deal.pdf.md",
        b"[Deal.pdf](Deal.pdf/Deal.pdf)<!-- {\"embed\":\"true\", \"preview\":\"true\"} -->\n\n#travel",
    );
    set.put("out/Deal.pdf/Deal.pdf", b"%PDF-1.4");
    set.put("out/2023-07-02T160934Z.md", b"# \n\ntext\n");
    let mut export = Export::open(&[set.dir.path().join("out")]).unwrap();
    assert_eq!(export.amount(Choices::default()).notes, 3);
    assert_eq!(export.amount(Choices::default()).files, 3);
    assert_eq!(
        (export.left_out().missing, export.left_out().unused),
        (1, 1)
    );
    let done = export
        .import(&set.root, &[], Choices::default(), &|_| {})
        .unwrap();
    assert_eq!(done.problems, Vec::<String>::new());
    let notes = tree(&set.root.join("Bear"));
    assert_eq!(
        notes,
        [
            "Note from Sunday 2 July 2023.md",
            "travel/Deal.pdf.md",
            "travel/Trip.md"
        ]
    );
    let trip = set.read("Bear/travel/Trip.md");
    assert!(trip.contains("![list.md](../../assets/"), "{trip}");
    assert!(trip.contains("/a.zip)\n"), "{trip}");
}
