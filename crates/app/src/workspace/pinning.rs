//! The pinned group at the top of the note list (the plan, section 3.1; the design
//! document, section 7.2). Which notes are pinned is `core::pins`, held for the app by
//! `crate::pins`; this is the list's rows, the two commands, and the hooks that carry a
//! pin with its note.

use russmd_core::lang;
use std::path::{Path, PathBuf};

use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled, Window, div,
    px,
};

use russmd_core::dates::{self, Date};

use super::Workspace;
use super::linking::Moved;
use crate::actions::{SetNotesPinned, TogglePinOpenNote};
use crate::pins;
use crate::theme::Palette;

/// One row of the note list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Row {
    /// A group's label. `second` is any but the first, which stands off what is above it.
    Label { text: SharedString, second: bool },
    /// A note, by its place among the notes the list shows.
    Note(usize),
    /// Today, among the days, while nothing is written in it and it has no note.
    Unwritten(Date),
    /// A saved web page with the tag that is listed, by its place in the library.
    Link(usize),
}

/// Puts `today` among the rows of the days, where its note will be, under its month. `day`
/// gives the day of the note at a place among those the list shows, of which the first
/// `pinned` are pinned and out of the order.
pub(super) fn put_today(
    rows: &mut Vec<Row>,
    today: Date,
    oldest_first: bool,
    pinned: usize,
    day: impl Fn(usize) -> Option<Date>,
) {
    let after = |row: &Row| match row {
        Row::Note(at) if *at >= pinned => day(*at).is_none_or(|day| {
            if oldest_first {
                day > today
            } else {
                day < today
            }
        }),
        _ => false,
    };
    let at = rows.iter().position(after).unwrap_or(rows.len());
    let month = month_group(Some(today));
    let is_label = |row: Option<&Row>| matches!(row, Some(Row::Label { .. }));
    let is_month =
        |row: Option<&Row>| matches!(row, Some(Row::Label { text, .. }) if *text == month);
    let above = at.checked_sub(1);
    if is_month(above.and_then(|above| rows.get(above))) {
        rows.insert(at, Row::Unwritten(today));
        return;
    }
    // The label over the note that comes after is of another month, and goes with it.
    let at = match above {
        Some(above) if at < rows.len() && is_label(rows.get(above)) => above,
        _ => at,
    };
    if is_month(rows[..at].iter().rfind(|row| is_label(Some(row)))) {
        rows.insert(at, Row::Unwritten(today));
        return;
    }
    if at == 0
        && let Some(Row::Label { second, .. }) = rows.first_mut()
    {
        *second = true;
    }
    let label = Row::Label {
        text: month,
        second: at > 0,
    };
    rows.splice(at..at, [label, Row::Unwritten(today)]);
}

/// The rows for `notes` notes of which the first `pinned` are pinned. The pinned ones
/// have a label over them. `group` names the group each of the others is in, and a label
/// goes in wherever that changes; without groups they have a label only to part them from
/// the pinned ones.
pub(super) fn rows(
    notes: usize,
    pinned: usize,
    group: impl Fn(usize) -> Option<SharedString>,
) -> Vec<Row> {
    let pinned = pinned.min(notes);
    let mut rows = Vec::with_capacity(notes + 2);
    if pinned > 0 {
        rows.push(Row::Label {
            text: lang::notes::pinned().into(),
            second: false,
        });
        rows.extend((0..pinned).map(Row::Note));
    }
    let mut last = None;
    for at in pinned..notes {
        let group = group(at).or_else(|| (pinned > 0).then(|| lang::common::notes_caps().into()));
        if group != last {
            if let Some(text) = &group {
                rows.push(Row::Label {
                    text: text.clone(),
                    second: !rows.is_empty(),
                });
            }
            last = group;
        }
        rows.push(Row::Note(at));
    }
    rows
}

/// The group a note is in when the list is of the days: the month of its day, and one at
/// the end for what is in the folder and is for no day.
pub(super) fn month_group(daily: Option<Date>) -> SharedString {
    match daily {
        Some(day) => dates::month_label(day).to_uppercase().into(),
        None => lang::notes::other_notes().into(),
    }
}

/// A group's label: the sidebar's section label, in line with the titles under it.
pub(super) fn render_label(text: SharedString, second: bool, palette: &Palette) -> AnyElement {
    div()
        .w_full()
        .px(px(12.))
        .pt(px(if second { 14. } else { 4. }))
        .pb(px(2.))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(palette.muted)
        .child(text)
        .into_any_element()
}

impl Workspace {
    pub(super) fn toggle_pin_open_note(
        &mut self,
        _: &TogglePinOpenNote,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let notes = self.selected_notes();
        let pinned = notes
            .iter()
            .all(|note| pins::is_pinned(&self.root, note, cx));
        self.pin(&notes, !pinned, cx);
    }

    pub(super) fn set_notes_pinned(
        &mut self,
        action: &SetNotesPinned,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pin(&action.notes, action.pinned, cx);
    }

    /// Notes put back from the Trash are pinned again if they were.
    pub(super) fn pin_again(&mut self, notes: &[PathBuf], cx: &mut Context<Self>) {
        self.pin(notes, true, cx);
    }

    fn pin(&mut self, notes: &[PathBuf], pinned: bool, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let changed = pins::change(cx, |pins| {
            let mut changed = false;
            for note in notes {
                changed |= pins.set(&root, note, pinned);
            }
            changed
        });
        if changed {
            self.pins_changed(cx);
        }
    }

    /// The list is put in order again, keeping its place.
    pub fn pins_changed(&mut self, cx: &mut Context<Self>) {
        if self.alone {
            crate::note_window::tell_main(cx, |main, _, cx| main.pins_changed(cx));
            cx.notify();
            return;
        }
        self.saved.take_checks(cx);
        let library = self.library.clone();
        self.refresh_list(Some(&library), cx);
        cx.notify();
    }

    /// A note or a folder has a new path, by a move or a rename made here: the pins of
    /// the notes concerned go with them, and what is folded in them.
    pub(super) fn pins_follow(&mut self, moved: &Moved, cx: &mut Context<Self>) {
        let root = self.root.clone();
        crate::folds::change(cx, |folds| match moved {
            Moved::Note { from, to } | Moved::Folder { from, to } => folds.moved(&root, from, to),
            Moved::Notes(notes) => notes.iter().fold(false, |changed, (from, to)| {
                folds.moved(&root, from, to) || changed
            }),
        });
        let changed = pins::change(cx, |pins| match moved {
            Moved::Note { from, to } => pins.note_moved(&root, from, to),
            Moved::Notes(notes) => notes.iter().fold(false, |changed, (from, to)| {
                pins.note_moved(&root, from, to) || changed
            }),
            Moved::Folder { from, to } => pins.folder_moved(&root, from, to),
        });
        if changed {
            self.pins_changed(cx);
        }
    }

    /// A note has gone to the Trash, and its pin with it.
    pub(super) fn note_trashed(&mut self, note: &Path, cx: &mut Context<Self>) {
        let root = self.root.clone();
        crate::folds::change(cx, |folds| folds.removed(&root, note));
        if pins::change(cx, |pins| pins.note_removed(&root, note)) {
            self.pins_changed(cx);
        }
    }

    /// A folder has gone to the Trash, and the pins of the notes in it.
    pub(super) fn folder_trashed(&mut self, folder: &Path, cx: &mut Context<Self>) {
        let root = self.root.clone();
        crate::folds::change(cx, |folds| folds.removed(&root, folder));
        if pins::change(cx, |pins| pins.folder_removed(&root, folder)) {
            self.pins_changed(cx);
        }
    }

    /// Lets the menu bar know whether the note on the sheet is pinned, so that File's
    /// item reads "Pin Note" or "Unpin Note". Called as the window is drawn, which is
    /// after anything that could have changed the answer; the menu bar is set after the
    /// frame, and only when the answer is a new one.
    pub(super) fn tell_menu_bar_of_pin(&mut self, cx: &mut Context<Self>) {
        let pinned = self
            .open
            .as_ref()
            .is_some_and(|open| pins::is_pinned(&self.root, open, cx));
        if pinned != pins::open_pinned(cx) {
            cx.defer(move |cx| pins::show_open(pinned, cx));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_appear_only_when_something_is_pinned() {
        let note = Row::Note;
        let label = |text: &'static str, second| Row::Label {
            text: text.into(),
            second,
        };
        let rows = |notes, pinned| rows(notes, pinned, |_| None);
        assert_eq!(rows(0, 0), []);
        assert_eq!(rows(2, 0), [note(0), note(1)]);
        assert_eq!(
            rows(3, 1),
            [
                label("PINNED", false),
                note(0),
                label("NOTES", true),
                note(1),
                note(2)
            ]
        );
        // Every note shown is pinned: there is nothing for a second label to head.
        assert_eq!(rows(2, 2), [label("PINNED", false), note(0), note(1)]);
        // A count that is too high is brought in.
        assert_eq!(rows(1, 5), [label("PINNED", false), note(0)]);
    }

    #[test]
    fn today_has_its_place_among_the_days_before_it_has_a_note() {
        let today = dates::parse_daily_stem("2026-12-26").unwrap_or_default();
        // The rows as one line: a month, `|` for one that stands off, and days by number.
        let listed = |stems: &[&str], pinned: usize, oldest_first: bool| {
            let days: Vec<_> = stems
                .iter()
                .map(|day| dates::parse_daily_stem(day))
                .collect();
            let mut all = rows(days.len(), pinned, |at| Some(month_group(days[at])));
            put_today(&mut all, today, oldest_first, pinned, |at| days[at]);
            let shown = all.iter().map(|row| match row {
                Row::Label { text, second } => {
                    format!("{}{}", if *second { "|" } else { "" }, &text[..3])
                }
                Row::Note(at) => days[*at].map_or("-".into(), |day| day.day().to_string()),
                Row::Unwritten(day) => format!("({})", day.day()),
                Row::Link(_) => String::new(),
            });
            shown.collect::<Vec<_>>().join(" ")
        };
        assert_eq!(listed(&[], 0, false), "DEC (26)");
        assert_eq!(listed(&["2026-12-25"], 0, false), "DEC (26) 25");
        // One written ahead is above it, in this month or in the next.
        assert_eq!(
            listed(&["2027-01-02", "2026-12-31", "2026-12-25"], 0, false),
            "JAN 2 |DEC 31 (26) 25"
        );
        assert_eq!(
            listed(&["2027-01-02", "2026-12-25"], 0, false),
            "JAN 2 |DEC (26) 25"
        );
        assert_eq!(listed(&["2027-01-02"], 0, false), "JAN 2 |DEC (26)");
        // The first of a month, and a folder with notes for no day.
        assert_eq!(listed(&["2026-11-30"], 0, false), "DEC (26) |NOV 30");
        assert_eq!(listed(&["Ideas"], 0, false), "DEC (26) |OTH -");
        assert_eq!(
            listed(&["2026-12-25", "Ideas"], 0, false),
            "DEC (26) 25 |OTH -"
        );
        // Turned round, it is after the days before it.
        assert_eq!(
            listed(&["2026-11-30", "2026-12-25", "2027-01-02"], 0, true),
            "NOV 30 |DEC 25 (26) |JAN 2"
        );
        assert_eq!(
            listed(&["2026-12-25", "Ideas"], 0, true),
            "DEC 25 (26) |OTH -"
        );
        // A pinned day is out of the order.
        assert_eq!(listed(&["2026-12-01"], 1, false), "PIN 1 |DEC (26)");
        assert_eq!(
            listed(&["2026-11-01", "2026-12-25"], 1, false),
            "PIN 1 |DEC (26) 25"
        );
    }

    #[test]
    fn a_label_goes_in_wherever_the_month_changes() {
        let note = Row::Note;
        let label = |text: &'static str, second| Row::Label {
            text: text.into(),
            second,
        };
        let days = [
            dates::parse_daily_stem("2027-01-01"),
            dates::parse_daily_stem("2026-12-22"),
            dates::parse_daily_stem("2026-12-01"),
            dates::parse_daily_stem("2025-12-31"),
            None,
        ];
        let group = |at: usize| Some(month_group(days[at]));
        assert_eq!(
            rows(5, 0, group),
            [
                label("JANUARY 2027", false),
                note(0),
                label("DECEMBER 2026", true),
                note(1),
                note(2),
                label("DECEMBER 2025", true),
                note(3),
                label("OTHER NOTES", true),
                note(4),
            ]
        );
        // The pinned ones are out of the months, whatever day they are for.
        assert_eq!(
            rows(3, 1, group),
            [
                label("PINNED", false),
                note(0),
                label("DECEMBER 2026", true),
                note(1),
                note(2),
            ]
        );
    }
}
