//! Exporting a note, as far as the app and the terminal version do it in the same way: what
//! it can be exported as, what the file is called, and what is said of what could not go in
//! (the plan, sections 3.7 and 3.30).
//!
//! The page itself is written by [`crate::export`], with the app's own grammars, previews
//! and web view. Those are in the app's program and not in the terminal version's, which
//! would start slower for having them. So the terminal version runs the app's program, which
//! sits beside it, and hands it an [`Order`]. Both make the same file that way.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::export::Page;
use crate::lang;

/// The app's own program, in the bundle and in a build.
pub const APP_PROGRAM: &str = "russmd";
/// What it is told, to make an export and stop.
pub const FLAG: &str = "--export";

/// What a note is exported as.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Html,
    Pdf,
    Word,
}

impl Kind {
    pub fn extension(self) -> &'static str {
        match self {
            Kind::Html => "html",
            Kind::Pdf => "pdf",
            Kind::Word => "docx",
        }
    }

    /// As in "exported as a ...".
    pub fn noun(self) -> &'static str {
        match self {
            Kind::Html => lang::exporting::web_page(),
            Kind::Pdf => lang::common::pdf(),
            Kind::Word => lang::exporting::word_document(),
        }
    }

    /// The command that does it.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Html => lang::common::export_as_web_page(),
            Kind::Pdf => lang::common::export_as_pdf(),
            Kind::Word => lang::common::export_as_word_document(),
        }
    }

    /// What the file of the note at `rel` is called, until it is given another name.
    pub fn file_name(self, rel: &Path) -> String {
        format!("{}.{}", stem(rel), self.extension())
    }

    /// `path` with the extension of this, and whether that is the name as it was given. A
    /// name typed without the extension is given it; one that already has it is left alone.
    pub fn named(self, path: PathBuf) -> (PathBuf, bool) {
        let has_it = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case(self.extension()));
        if has_it {
            return (path, true);
        }
        let mut name = path.into_os_string();
        name.push(".");
        name.push(self.extension());
        (PathBuf::from(name), false)
    }
}

/// The name of a note's file, which what is made from it is called by.
pub fn stem(rel: &Path) -> String {
    rel.file_stem().map_or_else(
        || lang::common::note_label().to_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    )
}

/// How many of each thing an export could not carry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeftOut {
    /// Images that could not be read.
    pub images: usize,
    /// Images on the web, which are not fetched.
    pub web_images: usize,
    pub diagrams: usize,
    pub formulas: usize,
}

impl LeftOut {
    pub fn of(page: &Page) -> LeftOut {
        LeftOut {
            images: page.missing_images.len(),
            web_images: page.remote_images.len(),
            diagrams: page.failed_diagrams,
            formulas: page.failed_maths,
        }
    }

    /// What is said of it, without the full stop. `None` when everything went in.
    pub fn sentence(&self) -> Option<String> {
        type Said = fn(usize) -> String;
        let parts: [(usize, Said); 4] = [
            (self.images, |count| {
                lang::exporting::images_could_not_be_read_and(count)
            }),
            (self.web_images, |count| {
                lang::exporting::images_on_the_web_were_not(count)
            }),
            (self.diagrams, |count| {
                lang::exporting::diagrams_could_not_be_drawn_and(count)
            }),
            (self.formulas, |count| {
                lang::exporting::formulas_could_not_be_read_and(count)
            }),
        ];
        let said: Vec<String> = parts
            .into_iter()
            .filter(|(count, _)| *count > 0)
            .map(|(count, said)| said(count))
            .collect();
        (!said.is_empty()).then(|| crate::preferences::sentence(&said.join("; ")))
    }

    /// Where the file is, and then what is not in it.
    pub fn told(&self, place: &str) -> String {
        match self.sentence() {
            None => lang::exporting::it_is_at(place),
            Some(left_out) => lang::exporting::it_is_at_label(place, left_out),
        }
    }
}

/// An export that the app's program is asked for, as JSON on its standard input.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Order {
    pub kind: Kind,
    /// The notes folder, and the note's path in it.
    pub root: PathBuf,
    pub rel: PathBuf,
    /// The note's text.
    pub text: String,
    /// The name of the theme in use, which an export is in only if the settings say so.
    pub theme: String,
    pub data_dir: PathBuf,
    pub caches: PathBuf,
    /// Where the file is to be, as a whole path.
    pub to: PathBuf,
    /// Whether it may take the place of a file that is there.
    pub replaces: bool,
}

/// What it answers, as JSON on its standard output: what is not in the file, or why there is
/// none, as a sentence with no full stop.
pub type Answer = Result<LeftOut, String>;

/// The app's program beside the one at `own`, with links followed: the command in
/// `/usr/local/bin` is a link into the bundle. `None` when it is not there.
pub fn app_beside(own: &Path) -> Option<PathBuf> {
    let own = std::fs::canonicalize(own).ok()?;
    let app = own.parent()?.join(APP_PROGRAM);
    app.is_file().then_some(app)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_name_typed_without_its_extension_is_given_it() {
        let html = |name: &str| Kind::Html.named(PathBuf::from(name));
        assert_eq!(html("/x/Note.html"), (PathBuf::from("/x/Note.html"), true));
        assert_eq!(html("/x/Note.HTML"), (PathBuf::from("/x/Note.HTML"), true));
        assert_eq!(html("/x/Note"), (PathBuf::from("/x/Note.html"), false));
        // A full stop in the name is not an extension to be replaced.
        assert_eq!(
            html("/x/Plan v1.2"),
            (PathBuf::from("/x/Plan v1.2.html"), false)
        );
        assert_eq!(
            Kind::Pdf.named(PathBuf::from("/x/Note.html")),
            (PathBuf::from("/x/Note.html.pdf"), false)
        );
        assert_eq!(Kind::Pdf.file_name(Path::new("Work/Plan.md")), "Plan.pdf");
    }

    #[test]
    fn what_was_left_out_is_said_in_one_sentence() {
        assert_eq!(LeftOut::default().sentence(), None);
        assert_eq!(
            LeftOut::default().told("~/Plan.pdf"),
            "It is at ~/Plan.pdf."
        );
        let some = LeftOut {
            images: 1,
            web_images: 2,
            diagrams: 1,
            formulas: 0,
        };
        assert_eq!(
            some.sentence().unwrap(),
            "1 image could not be read and shows its description; 2 images on the web were \
             not fetched and are links; 1 diagram could not be drawn and shows its source"
        );
    }

    #[test]
    fn an_order_and_its_answer_survive_the_way_there_and_back() {
        let order = Order {
            kind: Kind::Pdf,
            root: "/notes".into(),
            rel: "Work/Plan.md".into(),
            text: "# Plan\n\n“Now”.\n".to_owned(),
            theme: "pro-dark".to_owned(),
            data_dir: "/data".into(),
            caches: "/caches".into(),
            to: "/out/Plan.pdf".into(),
            replaces: false,
        };
        let written = serde_json::to_string(&order).unwrap();
        assert_eq!(serde_json::from_str::<Order>(&written).unwrap(), order);
        let answers: [Answer; 2] = [
            Ok(LeftOut {
                images: 3,
                ..LeftOut::default()
            }),
            Err("printing took too long".to_owned()),
        ];
        for answer in answers {
            let written = serde_json::to_string(&answer).unwrap();
            assert_eq!(serde_json::from_str::<Answer>(&written).unwrap(), answer);
        }
    }

    #[test]
    fn the_app_is_found_beside_the_command_through_a_link() {
        let dir = tempfile::tempdir().unwrap();
        let (bundle, bin) = (dir.path().join("bundle"), dir.path().join("bin"));
        std::fs::create_dir_all(&bundle).unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bundle.join("russmd-cli"), "").unwrap();
        let link = bin.join("russmd");
        std::os::unix::fs::symlink(bundle.join("russmd-cli"), &link).unwrap();
        assert_eq!(app_beside(&link), None);
        std::fs::write(bundle.join(APP_PROGRAM), "").unwrap();
        let app = std::fs::canonicalize(bundle.join(APP_PROGRAM)).unwrap();
        assert_eq!(app_beside(&link), Some(app));
    }
}
