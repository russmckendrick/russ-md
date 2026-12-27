//! Saving something outside the notes: the note as a web page or a PDF, and a diagram or an
//! image of its as a file (the design document, sections 7.6 and 11).
//!
//! Where it is to go is typed at the foot, in place of the app's save panel, with the name
//! and the folder that the panel begins with. The panel asks before a file is replaced, and
//! so does this.

use std::path::{Path, PathBuf};

use russmd_core::exporting::{Kind, LeftOut, stem};
use russmd_core::reading::{self, ImageTarget};
use russmd_core::{lang, locations};

use super::{App, Ask, Input, To};
use crate::notes::file_typed;

/// Something that is to be saved outside the notes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Saving {
    Note {
        kind: Kind,
        rel: PathBuf,
        title: String,
    },
    /// What this draws, from the note.
    Diagram { rel: PathBuf, source: String },
    /// The image that is this file in the notes.
    Image(PathBuf),
}

impl Saving {
    /// What the line for its name is headed with: the command, which that line finishes.
    pub fn label(&self) -> &'static str {
        match self {
            Saving::Note { kind, .. } => kind.label().trim_end_matches('…'),
            Saving::Diagram { .. } | Saving::Image(_) => lang::common::save(),
        }
    }

    fn file_name(&self) -> String {
        match self {
            Saving::Note { kind, rel, .. } => kind.file_name(rel),
            Saving::Diagram { rel, .. } => lang::exporting::diagram_svg(stem(rel)),
            Saving::Image(rel) => {
                let name = rel.file_name().unwrap_or_default();
                name.to_string_lossy().into_owned()
            }
        }
    }

    fn is_pdf(&self) -> bool {
        matches!(self, Saving::Note { kind, .. } if *kind == Kind::Pdf)
    }

    /// That it is there, as the app's notification has it.
    fn done(&self, left_out: &LeftOut, place: &str) -> String {
        let what = match self {
            Saving::Note { kind, title, .. } => lang::exporting::exported_as_a(kind.noun(), title),
            Saving::Diagram { .. } => lang::exporting::saved_the("diagram"),
            Saving::Image(_) => lang::exporting::saved_the("image"),
        };
        format!("{what}. {}", left_out.told(place))
    }
}

/// What became of it.
pub enum Outcome {
    Saved(LeftOut),
    /// There is a file there already, and it was not said that it can go.
    InTheWay,
    Failed(String),
}

impl App {
    /// Exports the note that is on the page, as it is in its file by then. One that is being
    /// written in is saved when it is left, which is before this can be asked for.
    pub(super) fn export(&mut self, kind: Kind) {
        match self.info_note().map(Path::to_path_buf) {
            Some(rel) => {
                let title = self.title_of(&rel);
                self.begin_saving(Saving::Note { kind, rel, title });
            }
            None => self.say(
                lang::exporting::there_is_no_note_to_export().to_owned(),
                false,
            ),
        }
    }

    pub(super) fn save_diagram(&mut self, source: &str) {
        if let Some(shown) = &self.shown {
            let (rel, source) = (shown.rel.clone(), source.to_owned());
            self.begin_saving(Saving::Diagram { rel, source });
        }
    }

    pub(super) fn save_image(&mut self, address: &str) {
        let Some(shown) = &self.shown else {
            return;
        };
        match reading::image_target(&shown.rel, address) {
            ImageTarget::File(rel) => self.begin_saving(Saving::Image(rel)),
            ImageTarget::Remote | ImageTarget::Other => self.say(
                lang::exporting::the_image_cannot_be_saved().to_owned(),
                true,
            ),
        }
    }

    /// Asks where it is to go, beginning with the folder of the last one in this run, or
    /// Downloads.
    fn begin_saving(&mut self, saving: Saving) {
        if saving.is_pdf() && self.saving_pdf {
            let busy = lang::exporting::a_pdf_is_already_being_made();
            return self.say(busy.to_owned(), true);
        }
        let home = std::env::home_dir().unwrap_or_default();
        let folder = self.saved_in.clone();
        let folder = folder.unwrap_or_else(|| home.join("Downloads"));
        let place = folder.join(saving.file_name());
        let mut input = Input::default();
        input.insert(&locations::display_path(&place, &home));
        self.typing = Some((To::File(Box::new(saving)), input));
    }

    /// Asks for it to be saved at the place that was typed. A name in no folder is one in
    /// the folder that the program was started in, as for any other command.
    pub(super) fn save_at(&mut self, saving: Saving, typed: &str) -> Option<Ask> {
        let to = file_typed(typed, std::env::home_dir().as_deref());
        let mut to = std::path::absolute(&to).unwrap_or(to);
        if to.is_dir() {
            to.push(saving.file_name());
        }
        let to = match &saving {
            Saving::Note { kind, .. } => kind.named(to).0,
            Saving::Diagram { .. } | Saving::Image(_) => to,
        };
        self.saved_in = to.parent().map(Path::to_path_buf);
        let ask = Ask::SaveOutside {
            saving: Box::new(saving),
            to,
            replaces: false,
        };
        self.is_asked(&ask);
        Some(ask)
    }

    /// Something is on its way to be done.
    pub(super) fn is_asked(&mut self, ask: &Ask) {
        self.saving_pdf |= matches!(ask, Ask::SaveOutside { saving, .. } if saving.is_pdf());
    }

    pub(super) fn saved_outside(&mut self, saving: Saving, to: PathBuf, outcome: Outcome) {
        if saving.is_pdf() {
            self.saving_pdf = false;
        }
        match outcome {
            Outcome::Saved(left_out) => {
                let home = std::env::home_dir().unwrap_or_default();
                let place = locations::display_path(&to, &home);
                self.say(saving.done(&left_out, &place), false);
                self.saved_last = Some(to);
            }
            Outcome::InTheWay => {
                let name = to.file_name().unwrap_or_default().to_string_lossy();
                let title = lang::terminal::replace_the_file(name);
                let again = Ask::SaveOutside {
                    saving: Box::new(saving),
                    to,
                    replaces: true,
                };
                let what = lang::terminal::there_is_a_file_of_that().to_owned();
                self.make_sure(title, what, lang::find::replace(), again);
            }
            Outcome::Failed(why) => {
                let why = why.trim_end_matches('.');
                self.say(lang::exporting::nothing_was_saved_label(why), true);
            }
        }
    }
}
