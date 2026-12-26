//! Exporting the open note as a web page or a PDF (the plan, section 3.7; the design
//! document, section 11).
//!
//! Both start the same way. The note as it stands in the editor, saved or not, is
//! written as one web page that stands alone by `core::export`, off the main thread: its
//! images are read into it and its diagrams drawn into it. The web page export saves
//! that page. The PDF export hands it to the system's web view to print to a file
//! (`crate::pdf`), in the app's cache, gives each page the theme's paper colour
//! (`core::paper`), and moves the finished file to where it was asked for.
//!
//! The export is in Paper Light unless the setting says to use the theme in use. The
//! app asks where to save with the system's save panel. A driver build with
//! `RUSSMD_DRIVER_EXPORT_DIR` set saves there without asking, because the driver cannot
//! work the panel.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::{AppContext, ClipboardItem, Context, Window};
use russmd_core::colour::Rgb;
use russmd_core::dates::{self, Date};
use russmd_core::embed::Embeds;
use russmd_core::export::{self, Highlighter, Options, Page};
use russmd_core::theme::ThemeTokens;
use russmd_core::{Error, emoji, fs, locations, note, paper};

use super::{SheetState, Workspace};
use crate::actions::{CopyCode, ExportHtml, ExportPdf, PrintNote, SaveDiagram, SaveImage};
use crate::code_tokens::KitHighlighter;
use crate::notices::{self, Level};
use crate::pdf::{self, Progress};
use crate::reader::{COPIED_FOR, Copied, Diagrams};
use crate::session::Session;

/// How often a PDF being printed is asked how it is getting on.
const PRINT_POLL: Duration = Duration::from_millis(100);

/// What a note is exported as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Html,
    Pdf,
}

impl Kind {
    fn extension(self) -> &'static str {
        match self {
            Kind::Html => "html",
            Kind::Pdf => "pdf",
        }
    }

    /// As in "exported as a ...".
    fn noun(self) -> &'static str {
        match self {
            Kind::Html => "web page",
            Kind::Pdf => "PDF",
        }
    }
}

/// One export, from the moment it is asked for.
struct Export {
    kind: Kind,
    /// The folder the note is looked for from: the notes folder, or for a file from
    /// elsewhere its repository or its own folder.
    root: PathBuf,
    /// The note's path in it.
    rel: PathBuf,
    /// Its text, as the editor has it.
    text: String,
    title: String,
}

/// `path` with the extension of `kind`, and whether that is the name as it was given. A
/// name typed without the extension is given it; one that already has it is left alone.
fn with_extension(path: PathBuf, kind: Kind) -> (PathBuf, bool) {
    let has_it = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(kind.extension()));
    if has_it {
        return (path, true);
    }
    let mut name = path.clone().into_os_string();
    name.push(".");
    name.push(kind.extension());
    (PathBuf::from(name), false)
}

/// The phrase for one thing, or for `count` of them.
fn phrase(count: usize, one: &str, several: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {several}")
    }
}

/// What an export could not carry, as the parts of a callout's sentence. Empty when
/// everything went in.
fn left_out(page: &Page) -> Vec<String> {
    let mut parts = Vec::new();
    if !page.missing_images.is_empty() {
        parts.push(phrase(
            page.missing_images.len(),
            "image could not be read and shows its description",
            "images could not be read and show their descriptions",
        ));
    }
    if !page.remote_images.is_empty() {
        parts.push(phrase(
            page.remote_images.len(),
            "image on the web was not fetched and is a link",
            "images on the web were not fetched and are links",
        ));
    }
    if page.failed_diagrams > 0 {
        parts.push(phrase(
            page.failed_diagrams,
            "diagram could not be drawn and shows its source",
            "diagrams could not be drawn and show their source",
        ));
    }
    if page.failed_maths > 0 {
        parts.push(phrase(
            page.failed_maths,
            "formula could not be read and is as it is written",
            "formulas could not be read and are as they are written",
        ));
    }
    parts
}

/// The day the note's file was last changed.
fn changed_on(path: &Path) -> Option<Date> {
    let changed = std::fs::metadata(path).ok()?.modified().ok()?;
    dates::local(changed).map(|time| time.date)
}

/// The note as a web page that stands alone, or the page a PDF or a printer is given.
fn page_of(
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

impl Workspace {
    /// Prints the open note: the page an export would make, in Paper Light whatever the
    /// setting, since the paper is white. The system's print panel asks the rest.
    pub(super) fn print_note(
        &mut self,
        _: &PrintNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((root, rel)) = self
            .place_on_show()
            .filter(|_| matches!(self.sheet, SheetState::Note))
        else {
            notices::alert(
                Level::Info,
                "There is no note to print",
                "Open a note, then print it.",
                &[],
                cx,
                |_, _| {},
            );
            return;
        };
        if self.printing {
            return;
        }
        let text = self.editor.read(cx).value().to_string();
        let title = note::title(&text).unwrap_or_else(|| {
            rel.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default()
        });
        let mut tokens =
            ThemeTokens::paper_light(Session::global(cx).settings.accent.unwrap_or_default());
        // The page is the paper's own white, or the text would stand on a tinted patch.
        tokens.bg = Rgb::WHITE;
        let embeds = Embeds::new(self.index.clone(), &rel);
        self.printing = true;
        let page = cx.background_spawn(async move {
            page_of(&text, embeds, &tokens, &root, &rel, &title, true).html
        });
        cx.spawn_in(window, async move |this, cx| {
            let page = page.await;
            // The driver cannot answer the system's panel, so a run stops before it.
            if cfg!(feature = "driver") && std::env::var_os("RUSSMD_DRIVER_PRINT").is_none() {
                eprintln!("russmd: print: a page of {} bytes", page.len());
                let _ = this.update(cx, |this, _| this.printing = false);
                return;
            }
            let outcome = match pdf::Job::on_paper(&page) {
                Ok(mut job) => loop {
                    cx.background_executor().timer(PRINT_POLL).await;
                    match job.progress() {
                        Progress::Working => {}
                        outcome => break outcome,
                    }
                },
                Err(reason) => Progress::Failed(reason),
            };
            let _ = this.update(cx, |this, cx| {
                this.printing = false;
                if let Progress::Failed(reason) = outcome {
                    eprintln!("russmd: print: {reason}");
                    notices::alert(
                        Level::Error,
                        "The note could not be printed",
                        format!("{reason}."),
                        &[],
                        cx,
                        |_, _| {},
                    );
                }
            });
        })
        .detach();
    }

    pub(super) fn export_html(
        &mut self,
        _: &ExportHtml,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.export(Kind::Html, window, cx);
    }

    pub(super) fn export_pdf(
        &mut self,
        _: &ExportPdf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.export(Kind::Pdf, window, cx);
    }

    // ----- What the buttons in a block's corner do --------------------------------------

    pub(super) fn copy_code(&mut self, action: &CopyCode, _: &mut Window, cx: &mut Context<Self>) {
        // A driver run that presses Copy itself can ask for the user's clipboard to be
        // left alone, and is told what would have been copied.
        let kept =
            cfg!(feature = "driver") && std::env::var_os("RUSSMD_DRIVER_KEEP_CLIPBOARD").is_some();
        if kept {
            eprintln!("russmd: copied: {}", action.code.replace('\n', "\\n"));
        } else {
            cx.write_to_clipboard(ClipboardItem::new_string(action.code.to_string()));
        }
        // The button says so for a moment, in whichever view it is.
        cx.set_global(Copied(Some(action.code.clone())));
        self.copied = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED_FOR).await;
            let _ = this.update(cx, |this, cx| {
                cx.set_global(Copied(None));
                this.copied = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Saves a diagram as an SVG file, in the colours of the theme it is drawn in.
    pub(super) fn save_diagram(
        &mut self,
        action: &SaveDiagram,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let painter = Diagrams::painter(cx);
        let source = action.source.clone();
        let stem = self
            .doc
            .as_ref()
            .and_then(|doc| doc.place.key().file_stem())
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Note".to_owned());
        self.save_as(
            format!("{stem} diagram.svg"),
            "diagram",
            window,
            cx,
            move |path| match painter.draw(&source).as_ref() {
                Ok(diagram) => fs::write_atomic(path, diagram.svg.as_bytes()),
                Err(reason) => Err(Error::Io {
                    action: "draw the diagram for",
                    path: path.to_path_buf(),
                    source: std::io::Error::other(reason.clone()),
                }),
            },
        );
    }

    /// Saves a copy of an image that is a file in the notes folder.
    pub(super) fn save_image(
        &mut self,
        action: &SaveImage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let from = self.note_folder.file(&action.address);
        let name = from
            .as_ref()
            .and_then(|from| from.file_name())
            .map(|name| name.to_string_lossy().into_owned());
        let (Some(from), Some(name)) = (from, name) else {
            notices::alert(
                Level::Info,
                "The image cannot be saved",
                "It is not a file in the notes folder.",
                &[],
                cx,
                |_, _| {},
            );
            return;
        };
        self.save_as(name, "image", window, cx, move |path| {
            fs::copy_atomic(&from, path)
        });
    }

    /// Runs `job` off the main thread and hands what it made to `done`, as `run` does,
    /// but says a failure in the system's alert and not above the note: what is saved
    /// outside the notes folder is not about the note in front (the design document,
    /// section 7.15).
    fn run_alone<T: Send + 'static>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        job: impl FnOnce() -> russmd_core::Result<T> + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let job = cx.background_spawn(async move { job() });
        cx.spawn_in(window, async move |this, cx| {
            let made = job.await;
            let _ = this.update_in(cx, |this, window, cx| match made {
                Ok(made) => done(this, made, window, cx),
                Err(error) => {
                    eprintln!("russmd: {error}");
                    let (title, text) = super::editing::failure(&error);
                    notices::alert(
                        Level::Error,
                        title.to_string(),
                        format!("{text} Nothing was saved."),
                        &[],
                        cx,
                        |_, _| {},
                    );
                }
            });
        })
        .detach();
    }

    /// Asks where to save something called `name`, and has `write` write it there, off
    /// the main thread.
    fn save_as(
        &mut self,
        name: String,
        noun: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
        write: impl FnOnce(&Path) -> russmd_core::Result<()> + Send + 'static,
    ) {
        #[cfg(feature = "driver")]
        if let Some(folder) = std::env::var_os("RUSSMD_DRIVER_EXPORT_DIR") {
            self.save_to(PathBuf::from(folder).join(&name), noun, window, cx, write);
            return;
        }

        // The folder of the last export or save in this run, or Downloads.
        let folder = self
            .export_folder
            .clone()
            .unwrap_or_else(|| Session::global(cx).home.join("Downloads"));
        let asked = cx.prompt_for_new_path(&folder, Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            let answer = asked.await;
            let _ = this.update_in(cx, |this, window, cx| match answer {
                Ok(Ok(Some(path))) => this.save_to(path, noun, window, cx, write),
                // The panel was cancelled.
                Ok(Ok(None)) | Err(_) => {}
                Ok(Err(error)) => {
                    eprintln!("russmd: the save panel failed: {error}");
                    notices::alert(
                        Level::Error,
                        "Could not ask where to save",
                        "The save panel could not be shown. Nothing was saved.",
                        &[],
                        cx,
                        |_, _| {},
                    );
                }
            });
        })
        .detach();
    }

    fn save_to(
        &mut self,
        path: PathBuf,
        noun: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
        write: impl FnOnce(&Path) -> russmd_core::Result<()> + Send + 'static,
    ) {
        self.export_folder = path.parent().map(Path::to_path_buf);
        let destination = path.clone();
        self.run_alone(
            window,
            cx,
            move || write(&destination),
            move |_, (), _, cx| {
                let place = locations::display_path(&path, &Session::global(cx).home);
                notices::saved(
                    format!("Saved the {noun}"),
                    format!("It is at {place}."),
                    &path,
                    false,
                    cx,
                );
            },
        );
    }

    /// Asks where the open note should be exported to, and exports it there.
    fn export(&mut self, kind: Kind, window: &mut Window, cx: &mut Context<Self>) {
        let open = self
            .place_on_show()
            .filter(|_| matches!(self.sheet, SheetState::Note));
        let Some((root, rel)) = open else {
            notices::alert(
                Level::Info,
                "There is no note to export",
                "Open a note, then export it.",
                &[],
                cx,
                |_, _| {},
            );
            return;
        };
        let text = self.editor.read(cx).value().to_string();
        let stem = rel
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Note".to_owned());
        let export = Export {
            kind,
            title: note::title(&text).unwrap_or_else(|| stem.clone()),
            root,
            rel,
            text,
        };
        let name = format!("{stem}.{}", kind.extension());

        #[cfg(feature = "driver")]
        if let Some(folder) = std::env::var_os("RUSSMD_DRIVER_EXPORT_DIR") {
            self.export_to(export, PathBuf::from(folder).join(name), true, window, cx);
            return;
        }

        // The folder of the last export in this run, or Downloads.
        let folder = self
            .export_folder
            .clone()
            .unwrap_or_else(|| Session::global(cx).home.join("Downloads"));
        let asked = cx.prompt_for_new_path(&folder, Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            let answer = asked.await;
            let _ = this.update_in(cx, |this, window, cx| match answer {
                Ok(Ok(Some(path))) => {
                    let (path, as_given) = with_extension(path, kind);
                    this.export_to(export, path, as_given, window, cx);
                }
                // The panel was cancelled.
                Ok(Ok(None)) | Err(_) => {}
                Ok(Err(error)) => {
                    eprintln!("russmd: the save panel failed: {error}");
                    notices::alert(
                        Level::Error,
                        "Could not ask where to save",
                        "The save panel could not be shown. Nothing was exported.",
                        &[],
                        cx,
                        |_, _| {},
                    );
                }
            });
        })
        .detach();
    }

    /// Writes the export to `path`. `as_given` says that `path` is the name the save
    /// panel was given, so that anything already there is the user's to replace; a name
    /// the app had to add an extension to replaces nothing.
    fn export_to(
        &mut self,
        export: Export,
        path: PathBuf,
        as_given: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let session = Session::global(cx);
        let tokens = session.export_tokens(cx.window_appearance());
        let cache = session.cache_dir.join("exports");
        // The colours of a PDF's pages and of what is at their foot.
        let paper = (tokens.bg, tokens.muted);
        self.export_folder = path.parent().map(Path::to_path_buf);
        let Export {
            kind,
            root,
            rel,
            text,
            title,
        } = export;
        let embeds = Embeds::new(self.index.clone(), &rel);
        let destination = path.clone();
        let page_title = title.clone();
        self.run_alone(
            window,
            cx,
            move || {
                if !as_given && destination.exists() {
                    return Err(Error::Io {
                        action: "export to",
                        path: destination,
                        source: std::io::Error::new(
                            std::io::ErrorKind::AlreadyExists,
                            "a file with that name is already there",
                        ),
                    });
                }
                let mut page = page_of(
                    &text,
                    embeds,
                    &tokens,
                    &root,
                    &rel,
                    &page_title,
                    kind == Kind::Pdf,
                );
                match kind {
                    Kind::Html => {
                        fs::write_atomic(&destination, page.html.as_bytes())?;
                        page.html.clear();
                        Ok((page, None))
                    }
                    Kind::Pdf => {
                        // The system writes the PDF a page at a time. It does that in
                        // the cache, and the finished file is moved to the destination.
                        std::fs::create_dir_all(&cache).map_err(|source| Error::Io {
                            action: "create",
                            path: cache.clone(),
                            source,
                        })?;
                        let cache = std::fs::canonicalize(&cache).unwrap_or(cache);
                        let being_made = cache.join(format!("{}.pdf", std::process::id()));
                        let _ = std::fs::remove_file(&being_made);
                        Ok((page, Some(being_made)))
                    }
                }
            },
            move |this, (page, being_made), window, cx| match being_made {
                None => this.exported(kind, &path, &title, &page, cx),
                Some(being_made) => this.print(page, being_made, path, title, paper, window, cx),
            },
        );
    }

    /// Prints the page to a PDF at `being_made`, gives its pages the paper colour, and
    /// moves the result to `path`.
    #[allow(clippy::too_many_arguments)]
    fn print(
        &mut self,
        mut page: Page,
        being_made: PathBuf,
        path: PathBuf,
        title: String,
        (paper, ink): (Rgb, Rgb),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.printing {
            notices::alert(
                Level::Info,
                "A PDF is already being made",
                "Export this note again when that one is finished.",
                &[],
                cx,
                |_, _| {},
            );
            return;
        }
        let mut job = match pdf::Job::start(&page.html, &being_made) {
            Ok(job) => job,
            Err(reason) => {
                self.could_not_print(&title, &reason, cx);
                return;
            }
        };
        page.html.clear();
        self.printing = true;
        cx.spawn_in(window, async move |this, cx| {
            let outcome = loop {
                cx.background_executor().timer(PRINT_POLL).await;
                match job.progress() {
                    Progress::Working => {}
                    outcome => break outcome,
                }
            };
            // The web view goes before anything else is done with its file.
            drop(job);
            let painted = being_made.with_extension("paper.pdf");
            let finished = match outcome {
                Progress::Failed(reason) => Err(reason),
                _ => {
                    let (printed, painted, to) =
                        (being_made.clone(), painted.clone(), path.clone());
                    let title = title.clone();
                    cx.background_spawn(async move {
                        paper::paint(&printed, &painted, paper, ink, &emoji::shown(&title))?;
                        fs::move_into_place(&painted, &to)
                    })
                    .await
                    .map_err(|error| {
                        eprintln!("russmd: {error}");
                        crate::document::sentence(&error).to_string()
                    })
                }
            };
            let _ = this.update_in(cx, |this, _, cx| {
                this.printing = false;
                match finished {
                    Ok(()) => this.exported(Kind::Pdf, &path, &title, &page, cx),
                    Err(reason) => this.could_not_print(&title, &reason, cx),
                }
            });
            // What the export made on the way.
            cx.background_spawn(async move {
                let _ = std::fs::remove_file(&being_made);
                let _ = std::fs::remove_file(&painted);
            })
            .detach();
        })
        .detach();
    }

    fn could_not_print(&mut self, title: &str, reason: &str, cx: &mut Context<Self>) {
        eprintln!("russmd: PDF export: {reason}");
        notices::alert(
            Level::Error,
            format!("Could not export “{title}” as a PDF"),
            format!("{reason}. Nothing was saved."),
            &[],
            cx,
            |_, _| {},
        );
    }

    /// Says that the export is where it was asked for, with a button that shows it in
    /// Finder, and what it could not carry.
    fn exported(
        &mut self,
        kind: Kind,
        path: &Path,
        title: &str,
        page: &Page,
        cx: &mut Context<Self>,
    ) {
        let place = locations::display_path(path, &Session::global(cx).home);
        let left_out = left_out(page);
        let (warning, text) = if left_out.is_empty() {
            (false, format!("It is at {place}."))
        } else {
            (
                true,
                format!("It is at {place}. {}.", sentence_of(&left_out)),
            )
        };
        notices::saved(
            format!("Exported “{title}” as a {}", kind.noun()),
            text,
            path,
            warning,
            cx,
        );
    }
}

/// The parts joined into one sentence, without its full stop, with a capital first.
fn sentence_of(parts: &[String]) -> String {
    let joined = parts.join("; ");
    let mut characters = joined.chars();
    match characters.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), characters.as_str()),
        None => joined,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_typed_without_its_extension_is_given_it() {
        let html = |name: &str| with_extension(PathBuf::from(name), Kind::Html);
        assert_eq!(html("/x/Note.html"), (PathBuf::from("/x/Note.html"), true));
        assert_eq!(html("/x/Note.HTML"), (PathBuf::from("/x/Note.HTML"), true));
        assert_eq!(html("/x/Note"), (PathBuf::from("/x/Note.html"), false));
        // A full stop in the name is not an extension to be replaced.
        assert_eq!(
            html("/x/Plan v1.2"),
            (PathBuf::from("/x/Plan v1.2.html"), false)
        );
        assert_eq!(
            with_extension(PathBuf::from("/x/Note.html"), Kind::Pdf),
            (PathBuf::from("/x/Note.html.pdf"), false)
        );
    }

    #[test]
    fn what_was_left_out_is_said_in_one_sentence() {
        let mut page = Page {
            html: String::new(),
            diagrams: 2,
            failed_diagrams: 0,
            failed_maths: 0,
            images: 1,
            missing_images: Vec::new(),
            remote_images: Vec::new(),
        };
        assert!(left_out(&page).is_empty());
        page.missing_images.push("a.png".into());
        page.remote_images = vec![
            "https://example.com/a.png".into(),
            "https://example.com/b.png".into(),
        ];
        page.failed_diagrams = 1;
        assert_eq!(
            sentence_of(&left_out(&page)),
            "1 image could not be read and shows its description; 2 images on the web were \
             not fetched and are links; 1 diagram could not be drawn and shows its source"
        );
    }
}
