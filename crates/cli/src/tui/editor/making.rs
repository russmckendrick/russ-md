//! What a command does to the text of a note while it is written in, and what the keys do in a
//! table, as in the app. What each of them writes is `core`'s work.

use std::ops::Range;
use std::time::Instant;

use russmd_core::callout::{self, Callout};
use russmd_core::formatting::{self, Block, Change, Emphasis};
use russmd_core::markdown::Scan;
use russmd_core::pasted::{self, Pasted, Saved};
use russmd_core::sketch::{self, Family};
use russmd_core::{copied, links, repeat, table};

use super::over::Asked;
use super::{Editor, Wish, is_direction};

/// Something that is done where the caret or the selection is.
#[derive(Clone, Debug, PartialEq)]
pub enum Make {
    Emphasis(Emphasis),
    Link,
    Unlink,
    Block(Block),
    Task,
    Table,
    ToTable,
    InTable(table::Command),
    Diagram(Family),
    Callout(Callout),
    Image,
    File,
    /// Put a word in the place of one that is misspelt.
    Correct(Range<usize>, String),
    Cut,
    Copy,
    CopyFormatted,
    Paste,
    PasteFormatted,
    SelectAll,
}

impl Editor {
    /// The text of the note as it is now, with `\n` between its lines.
    pub fn text(&mut self) -> &str {
        self.read_marks();
        &self.text
    }

    /// The same, with what the scan of its markdown found.
    pub fn read(&mut self) -> (&str, &Scan) {
        self.read_marks();
        (&self.text, &self.scan)
    }

    /// What is selected, or where the caret is, in bytes of the text.
    pub fn selection(&self) -> Range<usize> {
        self.area.selection_range().map_or_else(
            || {
                let caret = self.caret_at();
                caret..caret
            },
            |(from, to)| self.byte_of(from)..self.byte_of(to),
        )
    }

    /// Whether the caret, or what is selected from end to end, is in a table.
    pub fn is_in_table(&mut self) -> bool {
        let at = self.selection();
        let text = self.text();
        table::is_in_table(text, at.start) && table::is_in_table(text, at.end)
    }

    /// Does a command.
    pub fn carry_out(&mut self, make: &Make, now: Instant) -> Option<Wish> {
        self.read_marks();
        let at = self.selection();
        let literal = self.scan.literal_lines();
        let text = self.text.as_str();
        let change = match make {
            Make::Emphasis(kind) => formatting::toggle_emphasis(text, at, *kind, &literal),
            Make::Link => {
                if self.ask_for_address(&at) {
                    return None;
                }
                formatting::link(&self.text, at, &literal)
            }
            Make::Unlink => formatting::unlink(text, at, &literal),
            Make::Block(block) => formatting::toggle_block(text, at, *block, &literal),
            Make::Task => repeat::toggle_task(text, at, &literal, self.clock.today()),
            Make::Table => {
                if table::can_insert(text, &at, &literal) {
                    self.ask_for_size(at.end);
                }
                return None;
            }
            Make::ToTable => table::convert(text, at, &literal),
            Make::InTable(command) => {
                self.in_table(*command, now);
                return None;
            }
            Make::Diagram(family) => sketch::insert(text, at, &literal, *family),
            Make::Callout(kind) => callout::insert(text, at, &literal, *kind),
            Make::Image | Make::File => {
                let what = if *make == Make::Image {
                    Asked::Image
                } else {
                    Asked::File
                };
                self.ask(what, at);
                return None;
            }
            Make::Correct(word, with) => {
                let end = word.start + with.len();
                Some(Change {
                    range: word.clone(),
                    with: with.clone(),
                    select: end..end,
                })
            }
            Make::Cut => return self.cut(now),
            Make::Copy => return self.copy(),
            Make::CopyFormatted => {
                let words = text.get(at.clone())?.to_owned();
                let html = copied::html(text, &at)?;
                return Some(Wish::CopyFormatted(words, html));
            }
            Make::PasteFormatted => return Some(Wish::PasteFormatted),
            Make::Paste => {
                let text = self.area.yank_text();
                return self.paste(&text, now).map(Wish::Ask);
            }
            Make::SelectAll => {
                self.area.select_all();
                self.moved();
                return None;
            }
        };
        if let Some(change) = change {
            self.make(&change, now);
        }
        None
    }

    /// Puts in what was copied with its formatting. `false` where only words can go.
    pub fn put_formatted(&mut self, pasted: &Pasted, now: Instant) -> bool {
        let at = self.selection();
        self.read_marks();
        let literal = self.scan.literal_lines();
        let Some(mut change) = pasted::change(&self.text, at, pasted, &literal) else {
            return false;
        };
        // Nothing that a terminal would act on goes in, as with any other paste.
        let kept = |c: &char| *c == '\n' || !(c.is_control() || is_direction(*c));
        let with: String = change.with.replace('\t', "    ");
        change.with = with.chars().filter(kept).collect();
        let end = change.range.start + change.with.trim_end_matches('\n').len();
        change.select = end..end;
        self.make(&change, now);
        true
    }

    /// Puts the addresses of pictures that are saved now in the text. The caret stays with the
    /// words it is by. `false` if they are not there any more.
    pub fn put_pictures(&mut self, near: usize, saved: &Saved, now: Instant) -> bool {
        let at = self.selection();
        self.read_marks();
        let Some(swap) = pasted::swap(&self.text, &self.rel, near, saved) else {
            return false;
        };
        let select = swap.moved(at.start)..swap.moved(at.end);
        let change = Change {
            range: swap.range,
            with: swap.with,
            select,
        };
        self.make(&change, now);
        true
    }

    pub(super) fn copy(&mut self) -> Option<Wish> {
        self.area.is_selecting().then(|| {
            self.area.copy();
            Wish::Copy(self.area.yank_text())
        })
    }

    pub(super) fn cut(&mut self, now: Instant) -> Option<Wish> {
        self.area.is_selecting().then(|| {
            self.area.cut();
            self.touched(now);
            self.offer(false);
            Wish::Copy(self.area.yank_text())
        })
    }

    /// Does something to the table the caret is in. `false` if it is in none.
    pub(super) fn in_table(&mut self, command: table::Command, now: Instant) -> bool {
        let at = self.selection();
        let Some(change) = table::apply(self.text(), at, command) else {
            return false;
        };
        self.make(&change, now);
        // A cell that is gone to is selected to be typed over, and what is typed is not to be
        // taken for a format.
        self.without_bar();
        true
    }

    /// Puts in cells from a spreadsheet: over those of a table, from the caret's on, and
    /// elsewhere as a table. `false` if that is not what `pasted` is.
    pub(super) fn paste_cells(&mut self, pasted: &str, now: Instant) -> bool {
        let at = self.selection();
        let in_table = table::is_in_table(self.text(), at.start);
        let Some(rows) = table::from_spreadsheet(pasted, in_table) else {
            return false;
        };
        let literal = self.scan.literal_lines();
        let change = table::paste(&self.text, at, &rows, &literal);
        if let Some(change) = &change {
            self.make(change, now);
        }
        change.is_some()
    }

    /// Puts `new` in the place of what is at each of the `places`, which are in order, as one
    /// thing to undo.
    pub fn replace(&mut self, places: &[Range<usize>], new: &str, now: Instant) {
        let (Some(first), Some(last)) = (places.first(), places.last()) else {
            return;
        };
        let whole = first.start..last.end;
        let from = whole.start;
        let places: Vec<Range<usize>> = places
            .iter()
            .map(|place| place.start - from..place.end - from)
            .collect();
        let Some(text) = self.text().get(whole.clone()) else {
            return;
        };
        let with = links::replaced(text, &places, new);
        let end = from + with.len();
        let change = Change {
            range: whole,
            with,
            select: end..end,
        };
        self.make(&change, now);
    }
}
