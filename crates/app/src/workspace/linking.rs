//! Wiki links in the window (the plan, section 3.9): keeping the index of the notes'
//! text current, following a link from either view, making the note a link names when
//! there is none, offering notes after `[[`, and bringing the links in other notes up to
//! date when a note is renamed or moved.
//!
//! What a link points at, how it is rewritten and where a new note goes are all worked
//! out in `core::links`. This file is the part that needs the window: which note is in
//! front, what is in the editor, and where to say that something went wrong.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{
    App, AppContext, Context, Focusable, Result, Task, Window,
    component::input::{CompletionProvider, DefinitionProvider, Rope, RopeExt},
};
use lsp_types::{
    CompletionContext, CompletionItem, CompletionItemKind, CompletionResponse, CompletionTextEdit,
    LocationLink, ShowDocumentParams, TextEdit, Uri,
};
use russmd_core::callout::{self, Callout};
use russmd_core::dates::{self, Date};
use russmd_core::embed::{self, Embeds};
use russmd_core::history::{self, By};
use russmd_core::index::Index;
use russmd_core::library::Library;
use russmd_core::link::Place;
use russmd_core::links::{self, Names, Renames, Rewritten};
use russmd_core::markdown::Scan;
use russmd_core::theme::Status;
use russmd_core::{due, emoji, rank, reading, repeat, tags};

use super::finding::Jump;
use super::{Mode, Selection, SheetState, Workspace};
use crate::actions::{FollowLink, OpenWikiLink};
use crate::document::{InFlight, sentence};
use crate::session::Session;
use crate::versions;

/// How many notes are offered after `[[`.
const OFFERED: usize = 12;
/// How many tags are offered after `#`.
const TAGS_OFFERED: usize = 8;
/// How many emoji are offered after `:`.
const EMOJI_OFFERED: usize = 8;

/// What the callout about links that could not be brought up to date is called.
const NOT_UPDATED: &str = "Some links could not be updated";

/// What the editor's helpers answer from: the notes there are, the note in front and
/// where its wiki links are. The workspace keeps it current; the helpers only read it.
#[derive(Default)]
pub(super) struct Linked {
    index: RefCell<Arc<Index>>,
    note: RefCell<Option<PathBuf>>,
    scan: RefCell<Rc<Scan>>,
    /// The note is being edited in the inline style, which draws the list of notes
    /// offered after `[[` itself, under its own caret; the editor is then told that
    /// there is nothing to offer, so its list stays shut.
    inline: Cell<bool>,
}

impl Linked {
    pub(super) fn set_index(&self, index: Arc<Index>) {
        *self.index.borrow_mut() = index;
    }

    pub(super) fn set_note(&self, note: Option<PathBuf>) {
        *self.note.borrow_mut() = note;
    }

    /// Where the note's links and code are, as of the last edit.
    pub(super) fn scan(&self) -> Rc<Scan> {
        self.scan.borrow().clone()
    }

    pub(super) fn set_scan(&self, scan: Rc<Scan>) {
        *self.scan.borrow_mut() = scan;
    }

    pub(super) fn is_inline(&self) -> bool {
        self.inline.get()
    }

    pub(super) fn set_inline(&self, inline: bool) {
        self.inline.set(inline);
    }

    /// The notes to offer where the caret, at `offset` of `text`, is typing the target
    /// of a wiki link. Each says what to write and where.
    pub(super) fn offer(&self, text: &Rope, offset: usize, today: Date) -> Vec<CompletionItem> {
        let row = text.offset_to_point(offset).row;
        // In a fenced code block the brackets are code: a shell test is written `[[ ... ]]`.
        // The scan is the one made after the last change, which is recent enough to say
        // which lines are in a block.
        let in_code = self
            .scan
            .borrow()
            .code_blocks
            .iter()
            .any(|block| block.contains(&row));
        if in_code {
            return Vec::new();
        }
        let line_start = text.line_start_offset(row);
        let before = text.slice(line_start..offset).to_string();
        let Some(at) = links::typing(&before) else {
            return others(
                &self.index.borrow(),
                today,
                text,
                line_start,
                offset,
                &before,
            );
        };
        let typed = &before[at..];
        let closed = text
            .slice(offset..text.len())
            .chars()
            .take(2)
            .eq("]]".chars());

        let index = self.index.borrow().clone();
        let from = self.note.borrow().clone().unwrap_or_default();
        // A note is offered by its file name, which is what a link is written with, and
        // found by its title too where the two differ, as they do for a daily note.
        let notes: Vec<(&Path, &str)> = index.titles().collect();
        let stems: Vec<String> = notes
            .iter()
            .map(|(rel, _)| {
                rel.file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
                    .unwrap_or_default()
            })
            .collect();
        let candidates = notes.iter().enumerate().flat_map(|(at, (_, title))| {
            let stem = stems[at].as_str();
            let by_title = (!title.eq_ignore_ascii_case(stem)).then_some((at, *title));
            std::iter::once((at, stem)).chain(by_title)
        });
        let mut offered: Vec<usize> = Vec::new();
        for (at, _) in rank::rank(typed, candidates, OFFERED * 3) {
            if !offered.contains(&at) {
                offered.push(at);
            }
            if offered.len() == OFFERED {
                break;
            }
        }

        let range = lsp_types::Range {
            start: text.offset_to_position(line_start + at),
            end: text.offset_to_position(offset),
        };
        offered
            .into_iter()
            .map(|at| {
                let (rel, title) = notes[at];
                let target = index.names().target_for(&from, rel, false, false);
                let folder = rel
                    .parent()
                    .map(|folder| folder.to_string_lossy().into_owned())
                    .filter(|folder| !folder.is_empty());
                let detail = if title.eq_ignore_ascii_case(&stems[at]) {
                    folder
                } else {
                    Some(title.to_owned())
                };
                CompletionItem {
                    label: target.clone(),
                    detail,
                    kind: Some(CompletionItemKind::FILE),
                    text_edit: Some(CompletionTextEdit::Edit(TextEdit {
                        range,
                        new_text: if closed {
                            target
                        } else {
                            format!("{target}]]")
                        },
                    })),
                    ..Default::default()
                }
            })
            .collect()
    }
}

/// What else is offered while it is typed: the five callouts after `> [!`, the days to
/// come after `due:` in a todo, the tags there are after `#` and a letter, and emoji after
/// `:` and two letters.
fn others(
    index: &Index,
    today: Date,
    text: &Rope,
    line_start: usize,
    offset: usize,
    before: &str,
) -> Vec<CompletionItem> {
    let item = |label: String, detail: Option<String>, from: usize, new_text: String| {
        let range = lsp_types::Range {
            start: text.offset_to_position(line_start + from),
            end: text.offset_to_position(offset),
        };
        CompletionItem {
            label,
            detail,
            kind: Some(CompletionItemKind::TEXT),
            text_edit: Some(CompletionTextEdit::Edit(TextEdit { range, new_text })),
            ..Default::default()
        }
    };
    if let Some(at) = callout::typing(before) {
        let typed = before[at..].to_ascii_lowercase();
        // The rest of the line, which may already have the bracket that closes it.
        let row = text.offset_to_point(offset).row;
        let line = text.slice_line(row).to_string();
        let after = line.get(before.len()..).unwrap_or_default().trim_end();
        // The note keeps the line endings it has.
        let ending = if text.to_string().contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        if !matches!(after, "" | "]") {
            return Vec::new();
        }
        let end = if after.is_empty() {
            format!("]{ending}> ")
        } else {
            String::new()
        };
        return Callout::ALL
            .into_iter()
            .filter(|callout| callout.name().starts_with(&typed))
            .map(|callout| {
                let name = callout.name().to_ascii_uppercase();
                item(callout.label().to_owned(), None, at, format!("{name}{end}"))
            })
            .collect();
    }
    if let Some(at) = due::typing(before) {
        return due::offer(&before[at..], today)
            .into_iter()
            .map(|(name, date)| {
                let written = dates::daily_stem(date);
                item(name, Some(written.clone()), at, written)
            })
            .collect();
    }
    if let Some(at) = repeat::typing(before) {
        return repeat::offer(&before[at..])
            .into_iter()
            .map(|(written, label)| item(label, Some(written.clone()), at, written))
            .collect();
    }
    if let Some(at) = tags::typing(before) {
        let known: Vec<(&str, usize)> = index
            .tags()
            .iter()
            .map(|tag| (tag.name.as_str(), tag.notes + tag.links))
            .collect();
        return tags::offer(&before[at..], &known, TAGS_OFFERED)
            .into_iter()
            .map(|place| {
                let (name, count) = known[place];
                item(
                    format!("#{name}"),
                    Some(count.to_string()),
                    at,
                    name.to_owned(),
                )
            })
            .collect();
    }
    let Some(at) = emoji::typing(before) else {
        return Vec::new();
    };
    emoji::offer(&before[at..], EMOJI_OFFERED)
        .into_iter()
        .map(|offered| {
            item(
                format!("{}  {}", offered.emoji, offered.shortcode),
                None,
                at,
                format!("{}:", offered.shortcode),
            )
        })
        .collect()
}

/// What a note has moved from and to.
pub(super) enum Moved {
    Note {
        from: PathBuf,
        to: PathBuf,
    },
    /// Several notes at once, each from the first path to the second.
    Notes(Vec<(PathBuf, PathBuf)>),
    Folder {
        from: PathBuf,
        to: PathBuf,
    },
}

impl Moved {
    /// Each path that has gone to another.
    pub(super) fn paths(&self) -> Vec<(&Path, &Path)> {
        match self {
            Moved::Note { from, to } | Moved::Folder { from, to } => vec![(from, to)],
            Moved::Notes(notes) => notes
                .iter()
                .map(|(from, to)| (from.as_path(), to.as_path()))
                .collect(),
        }
    }

    fn renames(&self, names: Names) -> Renames {
        match self {
            Moved::Note { from, to } => Renames::one(names, from, to),
            Moved::Notes(notes) => Renames::new(names, notes.clone()),
            Moved::Folder { from, to } => Renames::folder(names, from, to),
        }
    }
}

/// The wiki link at `offset` in the text, if the edit view shows one there: what is
/// between its brackets and where the whole link is. A link in a code block is not one,
/// which is known from the same scan that colours the links.
fn link_at(text: &str, scan: &Scan, offset: usize) -> Option<(std::ops::Range<usize>, String)> {
    let offset = offset.min(text.len());
    if !text.is_char_boundary(offset) {
        return None;
    }
    let start = text[..offset].rfind('\n').map_or(0, |before| before + 1);
    let end = text[offset..]
        .find('\n')
        .map_or(text.len(), |after| offset + after);
    let (range, inner) = links::on_line(&text[start..end], offset - start)?;
    let range = start + range.start..start + range.end;
    let drawn_as_link = scan.spans.iter().any(|span| {
        span.style.link && span.range.start < range.end && range.start < span.range.end
    });
    drawn_as_link.then(|| (range, inner.to_owned()))
}

// ----- The editor's helpers --------------------------------------------------------------

/// Offers notes while the target of a wiki link is being typed.
pub(super) struct Completions(pub(super) Rc<Linked>);

impl CompletionProvider for Completions {
    fn completions(
        &self,
        text: &Rope,
        offset: usize,
        _: CompletionContext,
        _: &mut Window,
        cx: &mut App,
    ) -> Task<Result<CompletionResponse>> {
        let items = if self.0.inline.get() {
            Vec::new()
        } else {
            self.0
                .offer(text, offset, Session::global(cx).clock.today())
        };
        Task::ready(Ok(CompletionResponse::Array(items)))
    }

    fn is_completion_trigger(&self, _: usize, new_text: &str, _: &mut App) -> bool {
        // Whether the caret is in a link's target is only known from the text, which
        // `completions` is given and this is not. It answers with nothing anywhere else.
        !new_text.is_empty() && !new_text.contains('\n')
    }
}

/// Says where a wiki link leads, for the editor's `⌘`-click.
pub(super) struct Definitions(pub(super) Rc<Linked>);

impl DefinitionProvider for Definitions {
    fn definitions(
        &self,
        text: &Rope,
        offset: usize,
        _: &mut Window,
        _: &mut App,
    ) -> Task<Result<Vec<LocationLink>>> {
        let row = text.offset_to_point(offset).row;
        let line_start = text.line_start_offset(row);
        let line = text.slice_line(row).to_string();
        let scan = self.0.scan.borrow().clone();
        let found =
            links::on_line(&line, offset.saturating_sub(line_start)).and_then(|(range, inner)| {
                let range = line_start + range.start..line_start + range.end;
                let drawn_as_link = scan.spans.iter().any(|span| {
                    span.style.link && span.range.start < range.end && range.start < span.range.end
                });
                let parts = links::parts(inner);
                let address = reading::wiki_address(parts.target, parts.heading);
                let uri: Uri = address.parse().ok()?;
                drawn_as_link.then_some((range, uri))
            });
        let Some((range, target_uri)) = found else {
            return Task::ready(Ok(Vec::new()));
        };
        let origin = lsp_types::Range {
            start: text.offset_to_position(range.start),
            end: text.offset_to_position(range.end),
        };
        Task::ready(Ok(vec![LocationLink {
            origin_selection_range: Some(origin),
            target_uri,
            target_range: lsp_types::Range::default(),
            target_selection_range: lsp_types::Range::default(),
        }]))
    }
}

/// What the editor calls when a wiki link is `⌘`-clicked: the same action a click on
/// the link in the read view sends.
pub(super) fn show_document(
    params: &ShowDocumentParams,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let Some((target, heading)) = reading::wiki_target(params.uri.as_str()) else {
        return false;
    };
    window.dispatch_action(Box::new(OpenWikiLink { target, heading }), cx);
    true
}

impl Workspace {
    // ----- The index -------------------------------------------------------------------

    /// The notes' text has been read again, off the main thread.
    pub(super) fn set_index(&mut self, index: Index, window: &mut Window, cx: &mut Context<Self>) {
        for problem in &index.problems {
            eprintln!("russmd: {problem}");
        }
        self.index = Arc::new(index);
        self.indexed = true;
        if !self.alone {
            crate::file_text::notes_are(&self.root, self.index.clone(), cx);
        }
        self.linked.set_index(self.index.clone());
        self.tags = self.index.tags().to_vec();
        self.todos_from_index(cx);
        self.days.are_stale();
        self.explorer_is_stale(cx);
        self.follow_renamed_tag(cx);
        // The notes with a tag are known from the index: a tag on show is listed again,
        // and one that no note has any longer gives way to all the notes.
        if let Selection::Tag(key) = &self.selection {
            if !self.tags.iter().any(|tag| &tag.key == key) {
                self.selection = Selection::AllNotes;
            }
            let library = self.library.clone();
            self.refresh_list(Some(&library), cx);
        }
        if let Selection::Links(Place::Tag(key)) = &self.selection
            && !self.tags.iter().any(|tag| &tag.key == key)
        {
            self.selection = Selection::Links(Place::All);
        }
        let tags = &self.tags;
        self.expanded_tags
            .retain(|key| tags.iter().any(|tag| &tag.key == key));
        // The open note may show another, which may say something else now.
        if embed::may_show(&self.text) {
            self.refresh_read(cx);
            self.inline
                .update(cx, |inline, cx| inline.embeds_changed(cx));
        }
        // A search typed before the notes were read, or while they were changing.
        self.search_again(window, cx);
        cx.notify();
    }

    /// The notes that can be shown in the open one.
    pub(super) fn embeds(&self) -> Embeds {
        match &self.open {
            Some(note) => Embeds::new(self.index.clone(), note),
            None => Embeds::default(),
        }
    }

    /// The names of the notes there are, for finding what a link points at.
    fn names(&self) -> Names {
        Names::of(&self.library)
    }

    // ----- Following a link ------------------------------------------------------------

    /// Follows the wiki link the caret is in, in the edit view.
    pub(super) fn follow_link(
        &mut self,
        _: &FollowLink,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.mode != Mode::Edit || !matches!(self.sheet, SheetState::Note) {
            return;
        }
        let editor = self.editor.read(cx);
        if !editor.focus_handle(cx).is_focused(window) {
            return;
        }
        let Some((_, inner)) = link_at(&self.text, &self.scan, editor.cursor()) else {
            return;
        };
        let parts = links::parts(&inner);
        let action = OpenWikiLink {
            target: parts.target.to_owned(),
            heading: parts.heading.map(str::to_owned),
        };
        window.dispatch_action(Box::new(action), cx);
    }

    /// Follows the wiki link at `offset` of the note, if there is one there: a ⌘ click
    /// in the inline style. Says whether there was.
    pub(super) fn follow_link_at(
        &mut self,
        offset: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some((_, inner)) = link_at(&self.text, &self.scan, offset) else {
            return false;
        };
        let parts = links::parts(&inner);
        let action = OpenWikiLink {
            target: parts.target.to_owned(),
            heading: parts.heading.map(str::to_owned),
        };
        window.dispatch_action(Box::new(action), cx);
        true
    }

    /// Opens the note a wiki link names, at the heading it names if it names one. A
    /// link to a note that does not exist makes the note.
    pub(super) fn open_wiki_link(
        &mut self,
        action: &OpenWikiLink,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.outside.is_some() {
            self.call_out(
                Status::Info,
                "Wiki links are not followed here",
                "They name notes, and this file is outside your notes folder.",
                None,
                cx,
            );
            return;
        }
        let Some(from) = self.open.clone() else {
            return;
        };
        let heading = action
            .heading
            .clone()
            .filter(|heading| !heading.trim().is_empty());
        let found = self
            .names()
            .resolve(&from, &action.target)
            .map(Path::to_path_buf);
        match found {
            Some(note) => self.go_to_note(note, heading.map(Jump::Heading), window, cx),
            None => self.make_linked_note(&from, &action.target, window, cx),
        }
    }

    /// Makes the note a link asked for, off the main thread, and shows it ready to
    /// write in.
    fn make_linked_note(
        &mut self,
        from: &Path,
        target: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(new) = links::new_note(&self.daily_folder, from, target) else {
            self.call_out(
                Status::Info,
                "This link cannot name a note",
                format!("“{target}” has nothing in it a file can be called."),
                None,
                cx,
            );
            return;
        };
        let root = self.root.clone();
        let days = Session::global(cx).settings.days();
        self.run(
            window,
            cx,
            false,
            move || links::create(&root, &new, &days),
            |this, note, window, cx| {
                // The caret goes to the end of the new note, in the edit view.
                this.focus_on_load = true;
                this.show_note(note, window, cx);
            },
        );
    }

    // ----- Renames ---------------------------------------------------------------------

    /// A note or a folder has a new name or place: the wiki links that pointed at what
    /// moved are rewritten to point at it still (the plan, section 3.9).
    ///
    /// Notes on disk are rewritten off the main thread, each with one atomic write. The
    /// note in the editor is not touched on disk: its links are changed in the editor,
    /// as an edit like any other, so that nothing typed is lost and the next save is the
    /// app's own. A note that fails is reported and left as it was.
    pub(super) fn relink(&mut self, moved: Moved, window: &mut Window, cx: &mut Context<Self>) {
        // A pin goes with its note, whether or not any link names the note.
        self.pins_follow(&moved, cx);
        for (from, to) in moved.paths() {
            self.filing.follow(from, to);
            if self.alone {
                // The main window has the list of what can be taken back, and its sheet
                // may be about this note.
                let (from, to) = (from.to_path_buf(), to.to_path_buf());
                crate::note_window::tell_main(cx, move |main, _, cx| {
                    main.filing.follow(&from, &to);
                    main.placeholder_follows(&from, &to, cx);
                });
            }
        }
        self.picked_follow(|note| {
            moved.paths().into_iter().find_map(|(from, to)| {
                let inside = note.strip_prefix(from).ok()?;
                Some(if inside.as_os_str().is_empty() {
                    to.to_path_buf()
                } else {
                    to.join(inside)
                })
            })
        });
        self.disk_changed();
        let renames = moved.renames(self.names());
        if renames.is_empty() {
            return;
        }
        // The notes worth reading: those with a link in them, if that is known yet.
        let mut notes: Vec<PathBuf> = if self.indexed {
            self.index.linking(&renames)
        } else {
            // Every note, since which of them hold a link is not known yet; but not one
            // that has not been downloaded, which reading would fetch.
            renames
                .names()
                .rels()
                .filter(|rel| !self.library.note_at(rel).is_some_and(|note| note.cloud))
                .map(Path::to_path_buf)
                .collect()
        };
        let open = self
            .open
            .as_deref()
            .filter(|_| !self.is_elsewhere())
            .map(|open| renames.now(open).to_path_buf());
        if let Some(open) = &open {
            notes.retain(|note| note != open);
            if self.doc.is_some() {
                self.relink_editor(&renames, window, cx);
            } else {
                // Still being read from the disk. Its links are changed when it arrives;
                // if the workspace leaves it first, they are changed on disk.
                self.relinks.push(renames.clone());
            }
        }
        self.relink_on_disk(notes, renames, cx);
    }

    /// Changes the links in the editor's text, as an edit that `⌘Z` takes back.
    fn relink_editor(&mut self, renames: &Renames, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        let text = self.editor.read(cx).value();
        let Some(note) = doc.place.note() else {
            return;
        };
        let edits = links::edits(&text, note, renames);
        if edits.is_empty() {
            return;
        }
        self.editor.update(cx, |editor, cx| {
            let selection = editor.selected_range();
            // Where a place in the text is once the edits are made.
            let moved = |offset: usize| {
                let mut shift = 0isize;
                for (range, with) in &edits {
                    if range.end <= offset {
                        shift += with.len() as isize - range.len() as isize;
                    } else if range.start < offset {
                        return (range.start as isize + shift) as usize + with.len();
                    }
                }
                (offset as isize + shift).max(0) as usize
            };
            let selection = moved(selection.start)..moved(selection.end);
            // Last first, so that each range is still where it was found.
            for (range, with) in edits.iter().rev() {
                editor.set_selected_range(range.clone(), cx);
                editor.replace(with.as_str(), window, cx);
            }
            editor.set_selected_range(selection, cx);
        });
        self.text_changed(window, cx);
        self.save(window, cx);
    }

    /// The note in front has been read: changes the links that were waiting for it.
    pub(super) fn relink_loaded(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for renames in std::mem::take(&mut self.relinks) {
            self.relink_editor(&renames, window, cx);
        }
    }

    /// The workspace is leaving a note it never finished reading: the links that were
    /// waiting for it are changed on disk, where nothing of the app's is unsaved.
    pub(super) fn relink_unread(&mut self, cx: &mut Context<Self>) {
        let waiting = std::mem::take(&mut self.relinks);
        if self.doc.is_some() {
            return;
        }
        let Some(open) = self.open.clone() else {
            return;
        };
        for renames in waiting {
            self.relink_on_disk(vec![open.clone()], renames, cx);
        }
    }

    fn relink_on_disk(&mut self, notes: Vec<PathBuf>, renames: Renames, cx: &mut Context<Self>) {
        if notes.is_empty() {
            return;
        }
        self.filing.relinking();
        let root = self.root.clone();
        // Listed, so that a note opened while its links are being changed is read after.
        let writes = InFlight::begin_many(notes.iter().map(|note| root.join(note)), cx);
        let history = versions::of(&root, cx);
        let job = cx.background_spawn(async move {
            let _writes = writes;
            history::writing(&history, By::Links, || {
                links::rewrite_on_disk(&root, &notes, &renames, None)
            })
        });
        cx.spawn(async move |this, cx| {
            let done = job.await;
            let _ = this.update(cx, |this, cx| {
                this.filing.relinked();
                this.disk_changed();
                this.relinked(&done, cx);
            });
        })
        .detach();
    }

    /// Says which notes could not have their links changed. Each is as it was.
    fn relinked(&mut self, done: &Rewritten, cx: &mut Context<Self>) {
        let Some((note, error)) = done.failed.first() else {
            return;
        };
        for (note, error) in &done.failed {
            eprintln!("russmd: links in {}: {error}", note.display());
        }
        let name = |note: &Path| {
            note.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        let which = match done.failed.len() {
            1 => format!("“{}” still has its old links.", name(note)),
            others => format!(
                "“{}” and {} more still have their old links.",
                name(note),
                others - 1
            ),
        };
        self.call_out(
            Status::Error,
            NOT_UPDATED,
            format!("{which} {}", sentence(error)),
            None,
            cx,
        );
    }
}

/// Brings the links in the notes folder up to date after the note at `from` was renamed
/// to `to` as the app quit or the window closed, when there is no window to do it from.
/// Runs on the thread it is called on, which is a background one.
pub(super) fn relink_at_exit(library: &Library, index: Option<&Index>, from: &Path, to: &Path) {
    let renames = Renames::one(Names::of(library), from, to);
    let notes: Vec<PathBuf> = match index {
        Some(index) => index.linking(&renames),
        None => renames
            .names()
            .rels()
            .filter(|rel| !library.note_at(rel).is_some_and(|note| note.cloud))
            .map(Path::to_path_buf)
            .collect(),
    };
    let done = links::rewrite_on_disk(&library.root, &notes, &renames, None);
    for (note, error) in &done.failed {
        eprintln!("russmd: links in {}: {error}", note.display());
    }
}
