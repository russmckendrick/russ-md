//! Making the file of an export (the plan, section 3.7; the design document, section 11).
//!
//! The note is written as one web page that stands alone by `core::export`: its images are
//! read into it and its diagrams drawn into it. A web page is saved as it is. For a PDF the
//! system's web view prints it to a file in the cache (`crate::pdf`), each page is given the
//! theme's paper colour (`core::paper`), and the finished file is moved to where it was asked
//! for. A Word document is made of the page by `core::word`.
//!
//! The window does this for the note in it (`workspace::exporting`), and `crate::headless`
//! for the terminal version. Only the printing is on the main thread.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use russmd_core::colour::Rgb;
use russmd_core::dates::{self, Date, Timestamp};
use russmd_core::embed::Embeds;
use russmd_core::export::{self, Highlighter, Options, Page};
use russmd_core::exporting::{Kind, LeftOut};
use russmd_core::index::Index;
use russmd_core::settings::Settings;
use russmd_core::theme::ThemeTokens;
use russmd_core::{Error, Result, emoji, fs, lang, paper, word};

use crate::code_tokens::KitHighlighter;
use crate::drawings::Painter;
use crate::pdf;

/// An export that is to be made.
pub struct Making {
    pub kind: Kind,
    /// The folder the note is looked for from: the notes folder, or for a file from
    /// elsewhere its repository or its own folder.
    pub root: PathBuf,
    /// The note's path in it.
    pub rel: PathBuf,
    /// Its text, as the editor has it.
    pub text: String,
    pub title: String,
    pub to: PathBuf,
    /// Whether it may take the place of a file that is there.
    pub replaces: bool,
    /// The colours an export is in, which are not for a Word document (`on_white`).
    pub tokens: ThemeTokens,
    /// The width and the height of the paper, in points, as `pdf::paper` has it.
    pub paper: (f32, f32),
    /// The notes that can be shown in this one.
    pub index: Arc<Index>,
    /// Where a PDF is while it is being made.
    pub cache: PathBuf,
}

/// What has become of it.
pub enum Made {
    /// The file is there, without these.
    Done(LeftOut),
    /// The page is to be printed.
    ToPrint(ToPrint),
}

/// A page that is to be printed to a file.
pub struct ToPrint {
    html: String,
    pub left_out: LeftOut,
    being_made: PathBuf,
    to: PathBuf,
    title: String,
    /// The colours of the pages and of what is at their foot.
    paper: (Rgb, Rgb),
}

impl Making {
    /// Writes the page, and for a web page that is all of it. Off the main thread.
    pub fn begin(self) -> Result<Made> {
        if !self.replaces && self.to.exists() {
            return Err(Error::Io {
                action: lang::exporting::export_to(),
                path: self.to,
                source: std::io::Error::new(
                    std::io::ErrorKind::AlreadyExists,
                    lang::exporting::a_file_with_that_name_is(),
                ),
            });
        }
        let embeds = Embeds::new(self.index, &self.rel);
        let on_paper = self.kind != Kind::Html;
        let page = page_of(
            &self.text,
            embeds,
            &self.tokens,
            &self.root,
            &self.rel,
            &self.title,
            on_paper,
        );
        let left_out = LeftOut::of(&page);
        match self.kind {
            Kind::Html => {
                fs::write_atomic(&self.to, page.html.as_bytes())?;
                return Ok(Made::Done(left_out));
            }
            Kind::Word => {
                let options = word::Options {
                    tokens: &self.tokens,
                    title: &self.title,
                    made: Timestamp::now(),
                    paper: self.paper,
                    drawer: &Painter,
                };
                let made = word::document(&page, &options);
                let (file, left_out) = made.map_err(|source| Error::Io {
                    action: lang::exporting::export_to(),
                    path: self.to.clone(),
                    source,
                })?;
                fs::write_atomic(&self.to, &file)?;
                return Ok(Made::Done(left_out));
            }
            Kind::Pdf => {}
        }
        // The system writes the PDF a page at a time. It does that in the cache, and the
        // finished file is moved to the destination.
        std::fs::create_dir_all(&self.cache).map_err(|source| Error::Io {
            action: "create",
            path: self.cache.clone(),
            source,
        })?;
        let cache = std::fs::canonicalize(&self.cache).unwrap_or(self.cache);
        let being_made = cache.join(format!("{}.pdf", std::process::id()));
        let _ = std::fs::remove_file(&being_made);
        Ok(Made::ToPrint(ToPrint {
            html: page.html,
            left_out,
            being_made,
            to: self.to,
            title: self.title,
            paper: (self.tokens.bg, self.tokens.muted),
        }))
    }
}

/// Pro Light on the paper's own white, for what is printed and for a Word document, whatever
/// the setting says. On any other colour the text would stand on a tinted patch.
pub fn on_white(settings: &Settings) -> ThemeTokens {
    let mut tokens = ThemeTokens::pro_light(settings.accent).with_highlight(settings.highlight);
    tokens.bg = Rgb::WHITE;
    tokens
}

impl ToPrint {
    /// Has the system print it. On the main thread.
    pub fn start(&mut self) -> std::result::Result<pdf::Job, String> {
        let job = pdf::Job::start(&self.html, &self.being_made);
        self.html = String::new();
        job
    }

    fn painted(&self) -> PathBuf {
        self.being_made.with_extension("paper.pdf")
    }

    /// Gives the pages that were printed their colour, and puts the file where it was asked
    /// for. The job has to be gone by then.
    pub fn finish(&self) -> Result<()> {
        let (paper, ink) = self.paper;
        let painted = self.painted();
        let title = emoji::shown(&self.title);
        paper::paint(&self.being_made, &painted, paper, ink, &title)?;
        fs::move_into_place(&painted, &self.to)
    }

    /// Takes away what was made on the way, whether it came to anything or not.
    pub fn tidy(&self) {
        let _ = std::fs::remove_file(&self.being_made);
        let _ = std::fs::remove_file(self.painted());
    }
}

/// The day the note's file was last changed.
fn changed_on(path: &Path) -> Option<Date> {
    let changed = std::fs::metadata(path).ok()?.modified().ok()?;
    dates::local(changed).map(|time| time.date)
}

/// The note as a web page that stands alone, or the page a PDF or a printer is given.
pub fn page_of(
    text: &str,
    embeds: Embeds,
    tokens: &ThemeTokens,
    root: &Path,
    rel: &Path,
    title: &str,
    on_paper: bool,
) -> Page {
    let kit = KitHighlighter::new();
    let highlighter: &dyn Highlighter = match &kit {
        Some(kit) => kit,
        None => &export::Plain,
    };
    export::html(
        text,
        &Options {
            tokens,
            root,
            rel,
            title,
            changed: changed_on(&root.join(rel)),
            highlighter,
            embeds,
            previews: &crate::preview::System,
            on_paper,
        },
    )
}
