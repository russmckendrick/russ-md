//! That what a person reads stays in `lang/en-GB.toml`: that nothing in it is out of use, and
//! that no text of the interface is written in the code instead.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const LANGUAGE: &str = include_str!("../lang/en-GB.toml");

/// Files that say nothing to a person, or only to whoever is working on the app: documents
/// that are written out whole, what the app says to a terminal it is started from, and the
/// samples and drivers of a debug build.
const NOT_READ: [&str; 11] = [
    "core/src/assistant.rs",
    "core/src/diagram.rs",
    "core/src/marker.rs",
    "core/src/sketch.rs",
    "core/src/template.rs",
    "core/src/theme.rs",
    "app/src/film.rs",
    "app/src/hotkeys.rs",
    "app/src/inline_proof.rs",
    "app/src/main.rs",
    "app/src/system.rs",
];

/// Words in the other files that nobody reads, or that are names, by the file and how they
/// begin.
const NOT_SAID: [(&str, &str); 35] = [
    // Names of files and folders, of fonts, of programs, of services and of keys.
    ("app/src/reader.rs", "Helvetica Neue"),
    ("cli/src/tui/draw.rs", "g G, pg up, pg dn"),
    ("cli/src/look.rs", "Helvetica Neue"),
    ("core/src/clients.rs", "Application Support"),
    ("core/src/connecting.rs", "Claude "),
    ("core/src/export.rs", "Helvetica Neue"),
    ("core/src/file_text.rs", "File text"),
    ("core/src/link.rs", "New Collection"),
    ("core/src/locations.rs", "Mobile Documents"),
    ("core/src/locations.rs", "My Drive"),
    ("core/src/locations.rs", "Google Drive"),
    ("core/src/locations.rs", "iCloud Drive"),
    ("core/src/settings.rs", "Application Support"),
    ("core/src/settings.rs", "SF Mono"),
    ("core/src/vault.rs", "New Folder"),
    // What another program is given, or says.
    ("app/src/document.rs", " (os error"),
    ("core/src/export.rs", "math display"),
    ("core/src/export.rs", "page still"),
    ("core/src/maths.rs", " at position "),
    ("core/src/update.rs", "Permission denied"),
    ("core/src/update.rs", "brew upgrade"),
    ("core/src/update.rs", "not set"),
    // Mermaid, and the words in a new step of a diagram.
    ("core/src/sketch/flow.rs", "{id}{open}New step"),
    ("core/src/sketch/sequence.rs", "Note {who}: New note"),
    ("core/src/sketch/sequence.rs", "left of "),
    ("core/src/sketch/sequence.rs", "right of "),
    ("core/src/sketch/sequence.rs", "{key} {name} as New"),
    ("core/src/sketch/state.rs", "end note"),
    ("core/src/sketch/state.rs", "left of "),
    ("core/src/sketch/state.rs", "note right of"),
    ("core/src/sketch/state.rs", "right of "),
    // Names inside the app: of a thread, of a place that keys work in.
    ("app/src/workspace/info.rs", "NoteInfo "),
    ("app/src/workspace/saved/checking.rs", "link checks"),
    ("core/src/file_text/work.rs", "file text"),
    // A sample.
    ("core/src/paper.rs", "the sample"),
];
fn crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn rust_files(folder: &Path, into: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, into);
        } else if path.extension().is_some_and(|ending| ending == "rs") {
            into.push(path);
        }
    }
}

/// Every source file of the shared code, the app, the terminal version and the extension for
/// the Share menu: its name, as `app/src/main.rs`, and its text.
fn sources() -> Vec<(String, String)> {
    let mut files = Vec::new();
    for name in ["core", "app", "cli", "share"] {
        rust_files(&crates().join(name).join("src"), &mut files);
    }
    files
        .into_iter()
        .filter(|path| !path.components().any(|part| part.as_os_str() == "tests"))
        .filter(|path| !path.ends_with("tests.rs"))
        .map(|path| {
            let name = path.strip_prefix(crates()).unwrap().display().to_string();
            let text = fs::read_to_string(&path).unwrap();
            (name, text)
        })
        .collect()
}

/// The strings of a file with the line each is on and what stands before it, without those
/// of its comments, its attributes, its tests and what is only in a `driver` build.
fn strings(source: &str) -> Vec<(usize, String, String)> {
    let (mut at, mut found) = (0, Vec::new());
    // How many brackets are open, and how many were at an item that is to be left out.
    let (mut open, mut leave_out) = (0, None);
    while at < source.len() {
        let rest = &source[at..];
        if rest.starts_with("//") {
            at += rest.find('\n').unwrap_or(rest.len());
        } else if rest.starts_with("#[") {
            let attribute = &rest[..rest.find("]\n").unwrap_or(1)];
            let left_out = attribute.starts_with("#[cfg(")
                && !attribute.contains("not(")
                && (attribute.contains("test") || attribute.contains("\"driver\""));
            if left_out {
                leave_out = leave_out.or(Some(open));
            }
            at += attribute.len() + 1;
        } else if rest.starts_with("'\"'") || rest.starts_with("'\\\"'") {
            at += rest[1..].find('\'').unwrap() + 2;
        } else if ["'('", "')'", "'['", "']'", "'{'", "'}'"].contains(&rest.get(..3).unwrap_or(""))
        {
            at += 3;
        } else if rest.starts_with("r\"") || rest.starts_with("r#\"") {
            let close = if rest.starts_with("r#") { "\"#" } else { "\"" };
            let begins = rest.find('"').unwrap() + 1;
            at += begins + rest[begins..].find(close).unwrap() + close.len();
        } else if rest.starts_with('"') {
            let mut end = 1;
            while rest.as_bytes()[end] != b'"' {
                end += if rest.as_bytes()[end] == b'\\' { 2 } else { 1 };
            }
            if leave_out.is_none() {
                let line = source[..at].matches('\n').count() + 1;
                let before = source[..at].trim_end();
                let from = before.char_indices().rev().nth(24);
                let before = &before[from.map_or(0, |(from, _)| from)..];
                found.push((line, rest[1..end].to_owned(), before.to_owned()));
            }
            at += end + 1;
        } else {
            let letter = rest.chars().next().unwrap();
            match letter {
                '(' | '[' | '{' => open += 1,
                ')' | ']' | '}' => open -= 1,
                _ => {}
            }
            // An item ends at its last bracket, or at the mark after it if it has none.
            if matches!(letter, '}' | ';' | ',') && leave_out.is_some_and(|from| open <= from) {
                leave_out = None;
            }
            at += letter.len_utf8();
        }
    }
    found
}

/// Two words with a space between them, of letters alone: what a sentence or a label has, and
/// a name, a path or a key does not.
fn reads_as_words(text: &str) -> bool {
    let mut bare = String::new();
    let mut depth = 0;
    for letter in text.chars() {
        match letter {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ if depth == 0 => bare.push(letter),
            _ => {}
        }
    }
    if bare.contains(['<', '=', '\\', '%', '$', '#', '/', '&', '>']) || bare.contains("::") {
        return false;
    }
    let is_word = |word: &str| {
        let word = word.trim_matches(['.', ',', '…', ':', ';', '“', '”', '(', ')', '’', '?']);
        word.chars().count() > 1
            && word
                .chars()
                .all(|letter| letter.is_alphabetic() || letter == '’')
    };
    let words: Vec<bool> = bare.split(' ').map(is_word).collect();
    words.windows(2).any(|pair| pair[0] && pair[1])
}

#[test]
fn no_text_of_the_interface_is_in_the_code() {
    let mut left = Vec::new();
    for (name, source) in sources() {
        if NOT_READ.contains(&name.as_str()) {
            continue;
        }
        for (line, text, before) in strings(&source) {
            let to_a_developer = [
                "eprintln!(",
                "expect(",
                "panic!(",
                "unreachable!(",
                "ns_string!(",
            ]
            .iter()
            .any(|call| before.ends_with(call));
            let known = NOT_SAID
                .iter()
                .any(|(file, start)| *file == name && text.starts_with(start));
            if reads_as_words(&text) && !to_a_developer && !known {
                left.push(format!("crates/{name}:{line}: {text:?}"));
            }
        }
    }
    assert!(
        left.is_empty(),
        "these belong in crates/core/lang/en-GB.toml (docs/development/language.md), or in \
         NOT_SAID if nobody reads them:\n{}",
        left.join("\n")
    );
}

#[test]
fn every_text_is_in_use() {
    let sources = sources();
    let all: String = sources
        .iter()
        .flat_map(|(_, source)| source.chars().filter(|letter| !letter.is_whitespace()))
        .collect();
    let used: BTreeSet<&str> = all
        .split("lang::")
        .skip(1)
        .map(|rest| {
            let end = rest
                .find(|letter: char| !(letter.is_alphanumeric() || letter == '_' || letter == ':'))
                .unwrap_or(rest.len());
            &rest[..end]
        })
        .collect();
    let mut section = "";
    let mut idle = Vec::new();
    for line in LANGUAGE.lines() {
        if let Some(name) = line.strip_prefix('[') {
            section = name.trim_end_matches(']');
        } else if let Some((key, _)) = line.split_once(" = ")
            && !section.is_empty()
            && key
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        {
            let call = format!("{section}::{key}").replace('-', "_");
            if !used.contains(call.as_str()) {
                idle.push(format!("[{section}] {key}"));
            }
        }
    }
    assert!(idle.is_empty(), "nothing says these any more: {idle:#?}");
}
