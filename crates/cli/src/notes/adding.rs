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

#[cfg(test)]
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
}
