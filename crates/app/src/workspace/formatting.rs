//! The editor's formatting: `⌘L` for a task, `⌘B` for bold and `⌘I` for italic (the
//! plan, sections 3.7 and 3.9), `⇧⌘H` for a highlight, and strikethrough, code and a link, which are in the
//! Format menu and the inline style's bar. What each does to the source is worked out in
//! `russmd_core::formatting`; here it is put into the editor as one step for undo.
//!
//! Tables are here too (the plan, section 3.16): Insert Table, Convert to Table, the
//! Table submenu, and `⇥`, `⇧⇥` and `↩` in a table, which the two editor styles take
//! before the editor state sees them and send on as the named actions below. What each
//! does is worked out in `russmd_core::table`.

use std::ops::Range;

use gpui_kit::{App, ClipboardItem, Context, Focusable, Window};
use russmd_core::callout;
use russmd_core::formatting::{self, Change, Emphasis};
use russmd_core::repeat;
use russmd_core::sketch;
use russmd_core::table::{self, Align, Command};

use super::{Mode, SheetState, Workspace};
use crate::actions::{
    AlignTableColumnCentre, AlignTableColumnLeft, AlignTableColumnRight, ConvertToTable,
    DeleteTableColumn, DeleteTableRow, InsertCallout, InsertDiagram, InsertTableColumnLeft,
    InsertTableColumnRight, InsertTableRowAbove, InsertTableRowBelow, MakeLink,
    MoveTableColumnLeft, MoveTableColumnRight, MoveTableRowDown, MoveTableRowUp, NewTableRow,
    NextListItem, NextTableCell, PreviousTableCell, RemoveLink, TidyTable, ToggleBlock, ToggleBold,
    ToggleCode, ToggleHighlight, ToggleItalic, ToggleStrikethrough, ToggleTaskAtCaret,
};
use crate::session::Session;

/// Declares the handler of each table action, which does its command.
macro_rules! table_actions {
    ($($name:ident: $action:ty => $command:expr;)*) => {
        impl Workspace {
            $(
                pub(super) fn $name(
                    &mut self,
                    _: &$action,
                    window: &mut Window,
                    cx: &mut Context<Self>,
                ) {
                    self.table(window, cx, $command);
                }
            )*
        }
    };
}

table_actions! {
    next_table_cell: NextTableCell => Command::NextCell;
    previous_table_cell: PreviousTableCell => Command::PreviousCell;
    new_table_row: NewTableRow => Command::NewRow;
    insert_table_row_above: InsertTableRowAbove => Command::InsertRowAbove;
    insert_table_row_below: InsertTableRowBelow => Command::InsertRowBelow;
    insert_table_column_left: InsertTableColumnLeft => Command::InsertColumnLeft;
    insert_table_column_right: InsertTableColumnRight => Command::InsertColumnRight;
    delete_table_row: DeleteTableRow => Command::DeleteRow;
    delete_table_column: DeleteTableColumn => Command::DeleteColumn;
    move_table_row_up: MoveTableRowUp => Command::MoveRowUp;
    move_table_row_down: MoveTableRowDown => Command::MoveRowDown;
    move_table_column_left: MoveTableColumnLeft => Command::MoveColumnLeft;
    move_table_column_right: MoveTableColumnRight => Command::MoveColumnRight;
    align_table_column_left: AlignTableColumnLeft => Command::Align(Align::Left);
    align_table_column_centre: AlignTableColumnCentre => Command::Align(Align::Centre);
    align_table_column_right: AlignTableColumnRight => Command::Align(Align::Right);
    tidy_table: TidyTable => Command::Tidy;
}

impl Workspace {
    pub(super) fn toggle_task_at_caret(
        &mut self,
        _: &ToggleTaskAtCaret,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let today = Session::global(cx).clock.today();
        self.format(window, cx, |text, selection, literal| {
            repeat::toggle_task(text, selection, literal, today)
        });
    }

    pub(super) fn toggle_bold(
        &mut self,
        _: &ToggleBold,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.format(window, cx, |text, selection, literal| {
            formatting::toggle_emphasis(text, selection, Emphasis::Bold, literal)
        });
    }

    pub(super) fn toggle_italic(
        &mut self,
        _: &ToggleItalic,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.format(window, cx, |text, selection, literal| {
            formatting::toggle_emphasis(text, selection, Emphasis::Italic, literal)
        });
    }

    pub(super) fn toggle_strikethrough(
        &mut self,
        _: &ToggleStrikethrough,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.format(window, cx, |text, selection, literal| {
            formatting::toggle_emphasis(text, selection, Emphasis::Strike, literal)
        });
    }

    pub(super) fn toggle_code(
        &mut self,
        _: &ToggleCode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.format(window, cx, |text, selection, literal| {
            formatting::toggle_emphasis(text, selection, Emphasis::Code, literal)
        });
    }

    pub(super) fn toggle_highlight(
        &mut self,
        _: &ToggleHighlight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.format(window, cx, |text, selection, literal| {
            formatting::toggle_emphasis(text, selection, Emphasis::Highlight, literal)
        });
    }

    /// Link: asks where the words that are selected are to go, on the bar, or where the link
    /// they are in goes. With nothing to ask about, an empty link is written to type in.
    pub(super) fn make_link(&mut self, _: &MakeLink, window: &mut Window, cx: &mut Context<Self>) {
        if !self.ask_for_address(window, cx) {
            self.format(window, cx, formatting::link);
        }
    }

    pub(super) fn remove_link(
        &mut self,
        _: &RemoveLink,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.format(window, cx, formatting::unlink);
    }

    pub(super) fn toggle_block(
        &mut self,
        action: &ToggleBlock,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let block = action.block;
        self.format(window, cx, |text, selection, literal| {
            formatting::toggle_block(text, selection, block, literal)
        });
    }

    pub(super) fn convert_to_table(
        &mut self,
        _: &ConvertToTable,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.format(window, cx, table::convert);
    }

    pub(super) fn insert_callout(
        &mut self,
        action: &InsertCallout,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let kind = action.callout;
        self.format(window, cx, |text, selection, literal| {
            callout::insert(text, selection, literal, kind)
        });
    }

    pub(super) fn insert_diagram(
        &mut self,
        action: &InsertDiagram,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let family = action.family;
        let made = self.format(window, cx, |text, selection, literal| {
            sketch::insert(text, selection, literal, family)
        });
        if made {
            // In the inline style it is drawn at once, and selected.
            self.inline.update(cx, |inline, _| inline.settle());
        }
    }

    fn table(&mut self, window: &mut Window, cx: &mut Context<Self>, command: Command) {
        let goes_on = [Command::NextCell, Command::PreviousCell, Command::NewRow];
        if goes_on.contains(&command) {
            self.replace_before_caret(window, cx);
        }
        self.format(window, cx, |text, selection, _| {
            table::apply(text, selection, command)
        });
    }

    /// Whether `⇥`, `⇧⇥` and `↩` are the table's: the note is being edited and the
    /// selection is in a table, from end to end, with no notes offered after `[[`. The
    /// editor having the keyboard is for the caller to know, since only a key the
    /// editor would have had comes here.
    pub(super) fn takes_table_keys(&self, cx: &App) -> bool {
        if self.mode != Mode::Edit || !matches!(self.sheet, SheetState::Note) {
            return false;
        }
        // The keys are the field's while a link's address is being typed on the bar.
        if self.is_asking_for_address() {
            return false;
        }
        let editor = self.editor.read(cx);
        if editor.completion_menu_state().open {
            return false;
        }
        let text = editor.value();
        let selection = editor.selected_range();
        table::is_in_table(&text, selection.start) && table::is_in_table(&text, selection.end)
    }

    /// Whether `↩` carries on the list that the caret is in, or ends it.
    pub(super) fn takes_list_keys(&self, cx: &App) -> bool {
        self.next_item(cx).is_some()
    }

    /// What `↩` does in a list, if the caret is in an item of one.
    fn next_item(&self, cx: &App) -> Option<Change> {
        if self.mode != Mode::Edit
            || !matches!(self.sheet, SheetState::Note)
            || self.is_asking_for_address()
        {
            return None;
        }
        let editor = self.editor.read(cx);
        if editor.completion_menu_state().open {
            return None;
        }
        let text = editor.value();
        let selection = editor.selected_range();
        // Most lines are no item, and the note is not looked at any further for them.
        formatting::next_item(&text, selection.clone(), &[])?;
        let literal = russmd_core::markdown::scan(&text).literal_lines();
        formatting::next_item(&text, selection, &literal)
    }

    /// `↩` in a list: another item, or the end of the list if this one is empty.
    pub(super) fn next_list_item(
        &mut self,
        _: &NextListItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(change) = self.next_item(cx) {
            let was = self.text.clone();
            self.make(change, window, cx);
            self.replace_finished(&was, window, cx);
        }
    }

    /// Text from a spreadsheet pasted into the note: in a table it fills the cells from
    /// the caret's, and elsewhere it becomes a table. Says whether it was taken; anything
    /// else is pasted as it would be.
    pub(super) fn pasted_table(
        &mut self,
        item: &ClipboardItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.mode != Mode::Edit || !matches!(self.sheet, SheetState::Note) {
            return false;
        }
        let Some(pasted) = item.text() else {
            return false;
        };
        let editor = self.editor.read(cx);
        let in_table = table::is_in_table(&editor.value(), editor.selected_range().start);
        let Some(rows) = table::from_spreadsheet(&pasted, in_table) else {
            return false;
        };
        self.format(window, cx, |text, selection, literal| {
            table::paste(text, selection, &rows, literal)
        })
    }

    /// Makes one formatting change where the caret or the selection is. Nothing happens
    /// unless the note's source has the keyboard: not in the read view, and not while a
    /// search field or a folder's name is being typed in. Says whether it made one.
    pub(super) fn format(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&str, Range<usize>, &[Range<usize>]) -> Option<Change>,
    ) -> bool {
        if self.mode != Mode::Edit || !matches!(self.sheet, SheetState::Note) {
            return false;
        }
        let editor = self.editor.read(cx);
        if !editor.focus_handle(cx).is_focused(window) {
            return false;
        }
        let text = editor.value();
        let selection = editor.selected_range();
        // The scan kept with the workspace is of the text as of the last edit, which is
        // this text; it is scanned again all the same, so that a line is never taken for
        // code, or for prose, on the word of a scan that is a keystroke behind.
        let literal = russmd_core::markdown::scan(&text).literal_lines();
        let Some(change) = change(&text, selection, &literal) else {
            return false;
        };
        self.make(change, window, cx);
        true
    }

    /// Puts one change into the note, as one step for undo.
    pub(super) fn make(&mut self, change: Change, window: &mut Window, cx: &mut Context<Self>) {
        let edits = !change.range.is_empty() || !change.with.is_empty();
        self.editor.update(cx, |editor, cx| {
            if edits {
                editor.set_selected_range(change.range.clone(), cx);
                editor.replace(change.with, window, cx);
            }
            editor.set_selected_range(change.select, cx);
        });
        if edits {
            self.text_changed(window, cx);
        }
    }
}
