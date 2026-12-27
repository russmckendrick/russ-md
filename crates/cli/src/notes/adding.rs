//! Putting an image or another file in the notes folder, for a note to show (the plan,
//! sections 3.7 and 3.21). It goes in `assets/`, as it does from the app.

use std::path::{Path, PathBuf};

use russmd_core::fetch::{self, Fetched};
use russmd_core::images::{self, Added};
use russmd_core::reading;

use super::Notes;

impl Notes {
    /// Fetches the image at an address. It blocks, and nothing is written.
    pub fn fetch_image(address: &str) -> Result<Fetched, String> {
        fetch::image(address).map_err(|problem| problem.to_string())
    }

    /// Saves what was fetched, and gives back the markdown that shows it in `note`.
    pub fn add_image(
        &self,
        note: &Path,
        address: &str,
        fetched: &Fetched,
    ) -> Result<String, String> {
        let added = fetch::save(&self.root, self.clock.today(), address, fetched);
        shown_in(note, added)
    }

    /// Copies a file into the notes folder, unless it is there already, and gives back the
    /// markdown that shows it in `note`.
    pub fn add_file(&self, note: &Path, file: &Path) -> Result<String, String> {
        let added = images::add_file(&self.root, self.clock.today(), file);
        shown_in(note, added)
    }
}

fn shown_in(note: &Path, added: russmd_core::Result<Added>) -> Result<String, String> {
    let rel = added.map_err(|problem| problem.to_string())?.rel;
    Ok(images::markdown(note, &rel, &images::alt_for(&rel)))
}

/// The file at a path as it is typed, or as a terminal writes one that is dropped on it:
/// with a `\` before each space, in quotes, or as an address. `~` is the home folder.
pub fn file_typed(typed: &str, home: Option<&Path>) -> PathBuf {
    let typed = typed.trim();
    if let Some(address) = typed.strip_prefix("file://") {
        // What is before the path is the name of this Mac, if anything is.
        let path = address.find('/').map_or("", |at| &address[at..]);
        return PathBuf::from(reading::percent_decode(path));
    }
    let quoted = ['\'', '"'].into_iter().find_map(|quote| {
        let inside = typed.strip_prefix(quote)?.strip_suffix(quote)?;
        (!inside.is_empty()).then_some(inside)
    });
    let path = quoted.map_or_else(
        || {
            let mut path = String::new();
            let mut letters = typed.chars();
            while let Some(letter) = letters.next() {
                let letter = if letter == '\\' {
                    letters.next()
                } else {
                    Some(letter)
                };
                path.extend(letter);
            }
            path
        },
        str::to_owned,
    );
    match (path.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(path),
    }
}

/// The same for as many as were typed or dropped. A path with spaces in it that were typed as
/// they are is one path if there is something there.
pub fn files_typed(typed: &str, home: Option<&Path>) -> Vec<PathBuf> {
    let whole = |typed: &str| {
        let path = file_typed(typed, home);
        std::path::absolute(&path).unwrap_or(path)
    };
    let one = whole(typed);
    if one.exists() {
        return vec![one];
    }
    let several: Vec<PathBuf> = apart(typed).into_iter().map(whole).collect();
    if several.len() > 1 && several.iter().all(|path| path.exists()) {
        return several;
    }
    vec![one]
}

/// What is between the spaces that are not in quotes or after a `\`.
fn apart(typed: &str) -> Vec<&str> {
    let (mut parts, mut from) = (Vec::new(), 0);
    let (mut quote, mut is_escaped) = (None, false);
    for (at, letter) in typed.char_indices() {
        if std::mem::take(&mut is_escaped) {
            continue;
        }
        match (quote, letter) {
            (None, '\\') => is_escaped = true,
            (None, '\'' | '"') => quote = Some(letter),
            (Some(open), letter) if letter == open => quote = None,
            (None, letter) if letter.is_whitespace() => {
                parts.push(&typed[from..at]);
                from = at + letter.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&typed[from..]);
    parts.retain(|part| !part.is_empty());
    parts
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_read_however_a_terminal_writes_it() {
        let home = Path::new("/Users/someone");
        for typed in [
            "/Users/someone/A picture.png",
            "/Users/someone/A\\ picture.png ",
            "'/Users/someone/A picture.png'",
            "\"/Users/someone/A picture.png\"",
            "file:///Users/someone/A%20picture.png",
            "~/A picture.png",
        ] {
            let path = file_typed(typed, Some(home));
            assert_eq!(path, home.join("A picture.png"), "{typed}");
        }
        // A quote that is part of the name stays.
        let path = file_typed("/tmp/It\\'s.png", None);
        assert_eq!(path, Path::new("/tmp/It's.png"));
    }

    #[test]
    fn several_that_are_dropped_are_each_a_path() {
        let dir = std::env::temp_dir().join(format!("russmd-typed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let (one, two) = (dir.join("One note.md"), dir.join("Two.md"));
        for path in [&one, &two] {
            std::fs::write(path, "").expect("a file");
        }
        let typed = |text: &str| files_typed(text, None);
        let shown = |path: &Path| path.display().to_string();
        let escaped = |path: &Path| shown(path).replace(' ', "\\ ");
        let both = format!("{} {}", escaped(&one), escaped(&two));
        assert_eq!(typed(&both), [one.clone(), two.clone()]);
        let quoted = format!("'{}' {}", shown(&one), shown(&two));
        assert_eq!(typed(&quoted), [one.clone(), two.clone()]);
        // One that was typed as it is, with its spaces.
        assert_eq!(typed(&shown(&one)), [one]);
        // Where nothing is, it is what was typed.
        assert_eq!(typed("/no/such file"), [PathBuf::from("/no/such file")]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
