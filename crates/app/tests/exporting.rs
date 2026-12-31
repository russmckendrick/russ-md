//! The app's program as the terminal version runs it: `russmd --export`, with what to make
//! on standard input (the plan, section 3.30).
#![allow(clippy::unwrap_used)]

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use russmd_core::exporting::{Answer, FLAG, Kind, LeftOut, Order};
use russmd_core::paper;

const NOTE: &str =
    "# Plan\n\nSee `code`.\n\n![[Other]]\n\n```rust\nfn main() {}\n```\n\n![Gone](gone.png)\n";

fn export(dir: &Path, kind: Kind, to: &Path, replaces: bool) -> Answer {
    let order = Order {
        kind,
        root: dir.join("notes"),
        rel: "Plan.md".into(),
        text: NOTE.to_owned(),
        theme: "pro-dark".to_owned(),
        data_dir: dir.join("data"),
        caches: dir.join("caches"),
        to: to.to_path_buf(),
        replaces,
    };
    let mut making = Command::new(env!("CARGO_BIN_EXE_russmd"))
        .arg(FLAG)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let order = serde_json::to_vec(&order).unwrap();
    making.stdin.take().unwrap().write_all(&order).unwrap();
    let made = making.wait_with_output().unwrap();
    serde_json::from_slice(&made.stdout).unwrap()
}

#[test]
fn a_note_is_exported_with_no_window() {
    let dir = tempfile::tempdir().unwrap();
    let notes = dir.path().join("notes");
    std::fs::create_dir(&notes).unwrap();
    std::fs::create_dir(dir.path().join("data")).unwrap();
    // What it is given is exported, and not what is in the file.
    std::fs::write(notes.join("Plan.md"), "# Old\n").unwrap();
    std::fs::write(notes.join("Other.md"), "# Other\n\nFrom the other.\n").unwrap();
    let without_one = LeftOut {
        images: 1,
        ..LeftOut::default()
    };

    let page = dir.path().join("Plan.html");
    assert_eq!(
        export(dir.path(), Kind::Html, &page, false),
        Ok(without_one)
    );
    let html = std::fs::read_to_string(&page).unwrap();
    assert!(html.contains("<title>Plan</title>"));
    assert!(html.contains("From the other."));
    // The app's grammars colour the code.
    assert!(html.contains("<span class=\"k\">fn</span>"), "{html}");

    // A file that is there stays, unless it was said that it can go.
    std::fs::write(&page, "mine").unwrap();
    let refused = export(dir.path(), Kind::Html, &page, false).unwrap_err();
    assert!(refused.ends_with("a file with that name is already there"));
    assert_eq!(std::fs::read_to_string(&page).unwrap(), "mine");
    assert_eq!(export(dir.path(), Kind::Html, &page, true), Ok(without_one));

    // A Word document is a zip, with the notes shown in this one and the app's colours in it.
    let word = dir.path().join("Plan.docx");
    assert_eq!(
        export(dir.path(), Kind::Word, &word, false),
        Ok(without_one)
    );
    let mut zip = zip::ZipArchive::new(std::fs::File::open(&word).unwrap()).unwrap();
    let mut text = String::new();
    let mut part = zip.by_name("word/document.xml").unwrap();
    std::io::Read::read_to_string(&mut part, &mut text).unwrap();
    assert!(text.contains(">From the other.</w:t>"));
    assert!(
        text.contains("/></w:rPr><w:t xml:space=\"preserve\">fn</w:t>"),
        "{text}"
    );

    // The system's web view prints a PDF, and nothing is left of the making of it.
    let pdf = dir.path().join("Plan.pdf");
    assert_eq!(export(dir.path(), Kind::Pdf, &pdf, false), Ok(without_one));
    assert_eq!(paper::inspect(&pdf).unwrap().pages.len(), 1);
    let left = std::fs::read_dir(dir.path().join("caches/exports")).unwrap();
    assert_eq!(left.count(), 0);
    // Nor was anything written in the notes.
    assert_eq!(std::fs::read_dir(&notes).unwrap().count(), 2);
}
