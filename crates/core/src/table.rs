//! Tables (the plan, section 3.16): finding the table and the cell the caret is in,
//! the Table commands, a table pasted from a spreadsheet or converted from comma or tab
//! separated text, and Tidy Table.
//!
//! A table is a GitHub table, as `pulldown-cmark` reads one, so a table-like run of
//! lines in a code block is not one. Its cells are split at each `|` that is not escaped
//! as `\|`, which is how GitHub splits them, inside code spans too. A table inside a
//! block quote is left alone.
//!
//! Each command is given the note's text and the selection and returns one change, as
//! the formatting commands do (`crate::formatting`): one step for undo. Only the lines
//! a command has to change are changed. A row the command writes has one space either
//! side of each cell's text; the spacing of every other row stays as it was, apart from
//! Tidy Table, which pads every column to its widest cell.
//!
//! The editor's text has `\n` line ends. A line of a file that mixes them keeps its
//! `\r`, and a line a command adds has none.

use std::ops::Range;

use pulldown_cmark::{Event, Parser, Tag};
use unicode_segmentation::UnicodeSegmentation;

use crate::formatting::Change;

/// How a column's text is aligned, as the row of dashes says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    /// `---`
    None,
    /// `:---`
    Left,
    /// `:---:`
    Centre,
    /// `---:`
    Right,
}

/// What the Table commands and the keys in a table do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// `⇥`: the next cell, with a new row after the last.
    NextCell,
    /// `⇧⇥`: the cell before.
    PreviousCell,
    /// `↩`: a new row below, or out of the table from an empty last row.
    NewRow,
    InsertRowAbove,
    InsertRowBelow,
    InsertColumnLeft,
    InsertColumnRight,
    DeleteRow,
    DeleteColumn,
    MoveRowUp,
    MoveRowDown,
    MoveColumnLeft,
    MoveColumnRight,
    Align(Align),
    Tidy,
}

/// What an empty cell a command writes holds: room for the caret between two spaces.
const EMPTY: &str = "  ";
/// The fewest dashes in a column of the row of dashes.
const DASHES: usize = 3;

/// The tables in a note, each as the bytes from the start of its first line to the end
/// of its last, without the line break after it.
pub fn tables(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    for (event, range) in Parser::new_ext(text, crate::links::options()).into_offset_iter() {
        if !matches!(event, Event::Start(Tag::Table(_))) {
            continue;
        }
        let start = text[..range.start].rfind('\n').map_or(0, |at| at + 1);
        // In a block quote the lines start with `>`; a list item's table is indented.
        if !text[start..range.start]
            .chars()
            .all(|c| c == ' ' || c == '\t')
        {
            continue;
        }
        let mut end = range.end.min(text.len());
        while end > range.start && matches!(text.as_bytes()[end - 1], b'\n' | b'\r') {
            end -= 1;
        }
        let mut end = text[end..].find('\n').map_or(text.len(), |at| end + at);
        if text[..end].ends_with('\r') {
            end -= 1;
        }
        found.push(start..end);
    }
    found
}

/// Whether `offset` is in a table: the test the keys make before they act. A line with
/// no `|` is not in a table, so most keys never look further.
pub fn is_in_table(text: &str, offset: usize) -> bool {
    Grid::at(text, offset).is_some()
}

/// A table as the inline style draws it while it is being edited (the plan, section
/// 3.16): a grid whose cells show their own markdown, with the bars and the row of dashes
/// hidden.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cells {
    /// The table's lines, from the start of the first to the end of the last.
    pub range: Range<usize>,
    /// The header, then each row, each cell as the stretch of the note its text is,
    /// without the spaces round it. An empty cell is the place a command leaves the
    /// caret in it. A row with fewer cells than the header is given empty ones at the end
    /// of its line; cells past the header's are left out, as GitHub leaves them.
    pub rows: Vec<Vec<Range<usize>>>,
    /// Each cell as all of the note between its bars, spaces included, in the same
    /// order as `rows`.
    pub between: Vec<Vec<Range<usize>>>,
    /// Each column's alignment, from the row of dashes.
    pub aligns: Vec<Align>,
}

/// The table at `offset`, as [`Cells`], if `offset` is in one.
pub fn cells_at(text: &str, offset: usize) -> Option<Cells> {
    Some(cells(Grid::at(text, offset)?))
}

/// The inline editor needs every table for hit testing. Parse their locations once
/// per revision, even when many tables are on screen.
#[derive(Default)]
pub struct TableIndex(Vec<Cells>);

impl TableIndex {
    pub fn new(text: &str) -> Self {
        if !text.contains('|') {
            return Self::default();
        }
        Self(
            tables(text)
                .into_iter()
                .filter_map(|range| Grid::from_range(text, range))
                .map(cells)
                .collect(),
        )
    }

    /// Update coordinates for a single edited block. Only reparse a grid
    /// already recognised as a standalone table by the document parser.
    pub fn replace_block(&mut self, old: Range<usize>, text: &str, grid: bool) -> bool {
        let first = self.0.partition_point(|c| c.range.end <= old.start);
        let after = self.0.partition_point(|c| c.range.start < old.end);
        if first < after
            && (!grid
                || self.0[first].range.start < old.start
                || self.0[after - 1].range.end > old.end)
        {
            return false;
        }
        fn shift(c: &mut Cells, delta: isize) {
            for r in std::iter::once(&mut c.range)
                .chain(c.rows.iter_mut().flatten())
                .chain(c.between.iter_mut().flatten())
            {
                r.start = r.start.saturating_add_signed(delta);
                r.end = r.end.saturating_add_signed(delta);
            }
        }
        let delta = text.len() as isize - old.len() as isize;
        if delta != 0 {
            for c in &mut self.0[after..] {
                shift(c, delta);
            }
        }
        if grid {
            let mut local = Self::new(text);
            for c in &mut local.0 {
                shift(c, old.start as isize);
            }
            self.0.splice(first..after, local.0);
        }
        true
    }

    pub fn at(&self, offset: usize) -> Option<&Cells> {
        let i = self.0.partition_point(|cells| cells.range.end < offset);
        self.0.get(i).filter(|cells| cells.range.start <= offset)
    }
}

fn cells(grid: Grid) -> Cells {
    let columns = grid.columns();
    let (rendered, ranges) = grid.render();
    let mut rows = Vec::with_capacity(grid.lines.len() - 1);
    let mut between = Vec::with_capacity(grid.lines.len() - 1);
    let mut line_start = 0;
    for (index, line) in rendered.split('\n').enumerate() {
        let line_end = line_start + line.trim_end_matches('\r').len();
        if index != 1 {
            let mut row: Vec<Range<usize>> = ranges[index]
                .iter()
                .take(columns)
                .map(|cell| {
                    let content = content_of(&rendered, cell);
                    grid.start + content.start..grid.start + content.end
                })
                .collect();
            let mut whole: Vec<Range<usize>> = ranges[index]
                .iter()
                .take(columns)
                .map(|cell| grid.start + cell.start..grid.start + cell.end)
                .collect();
            while row.len() < columns {
                row.push(grid.start + line_end..grid.start + line_end);
            }
            while whole.len() < columns {
                whole.push(grid.start + line_end..grid.start + line_end);
            }
            rows.push(row);
            between.push(whole);
        }
        line_start += line.len() + 1;
    }
    let aligns = (0..columns)
        .map(|column| {
            grid.lines[1]
                .cells
                .get(column)
                .map_or(Align::None, |cell| alignment(cell))
        })
        .collect();
    Cells {
        range: grid.start..grid.end,
        rows,
        between,
        aligns,
    }
}

/// Where the caret goes when it has landed in a table but outside the text of every
/// cell: on a bar, in the spaces round a cell's text, at the start of a line, or on the
/// row of dashes. Forward, `forward`, it goes to the start of the next cell's text, or
/// the end of the last; back, to the end of the cell before, or the start of the first.
/// `None` when `offset` is in a cell, or not in a table.
pub fn snap(text: &str, offset: usize, forward: bool) -> Option<usize> {
    cells_at(text, offset)?.snap(offset, forward)
}

impl Cells {
    /// The cell that `offset` is in, bars left out: its text, with any of the spaces round it
    /// that lie between the text and `offset`. A space typed at the end of a cell is one of
    /// those until something is typed after it.
    pub fn reaching(&self, offset: usize) -> Option<Range<usize>> {
        self.rows
            .iter()
            .zip(&self.between)
            .flat_map(|(row, whole)| row.iter().zip(whole))
            .find(|(_, whole)| whole.start <= offset && offset <= whole.end)
            .map(|(cell, _)| cell.start.min(offset)..cell.end.max(offset))
    }

    /// As [snap], using the grid already drawn for this revision.
    pub fn snap(&self, offset: usize, forward: bool) -> Option<usize> {
        if offset < self.range.start || offset > self.range.end {
            return None;
        }
        let all: Vec<&Range<usize>> = self.rows.iter().flatten().collect();
        if all
            .iter()
            .any(|cell| cell.start <= offset && offset <= cell.end)
        {
            return None;
        }
        let to = if forward {
            all.iter().find(|cell| cell.start >= offset).map_or_else(
                || all.last().map_or(offset, |cell| cell.end),
                |cell| cell.start,
            )
        } else {
            all.iter()
                .rev()
                .find(|cell| cell.end <= offset)
                .map_or_else(
                    || all.first().map_or(offset, |cell| cell.start),
                    |cell| cell.end,
                )
        };
        Some(to)
    }
}

/// The text of a cell without the spaces round it, from where the cell is in `rendered`;
/// for an empty cell, the place between its spaces.
fn content_of(rendered: &str, cell: &Range<usize>) -> Range<usize> {
    let content = &rendered[cell.clone()];
    let words = content.trim();
    if words.is_empty() {
        let middle = cell.start + (cell.len() / 2).min(1);
        return middle..middle;
    }
    let lead = content.len() - content.trim_start().len();
    cell.start + lead..cell.start + lead + words.len()
}

/// Does `command` where the selection is, if the selection is in a table.
pub fn apply(text: &str, selection: Range<usize>, command: Command) -> Option<Change> {
    let offset = selection.start.min(text.len());
    let grid = Grid::at(text, offset)?;
    let (row, column, within) = grid.locate(offset - grid.start);
    let mut edit = grid.clone();
    let place = match command {
        Command::NextCell => edit.next_cell(row, column)?,
        Command::PreviousCell => edit.previous_cell(row, column),
        Command::NewRow => match edit.new_row(row) {
            Some(place) => place,
            None => return grid.leave(text, row),
        },
        Command::InsertRowAbove => {
            if row < 2 {
                return None;
            }
            edit.insert_row(row);
            Place::caret(row, column)
        }
        Command::InsertRowBelow => {
            let at = row.max(1) + 1;
            edit.insert_row(at);
            Place::caret(at, column)
        }
        Command::InsertColumnLeft => {
            edit.insert_column(column);
            Place::caret(header_for(row), column)
        }
        Command::InsertColumnRight => {
            edit.insert_column(column + 1);
            Place::caret(header_for(row), column + 1)
        }
        Command::DeleteRow => {
            if row < 2 {
                return None;
            }
            edit.lines.remove(row);
            let row = if row < edit.lines.len() {
                row
            } else if row > 2 {
                row - 1
            } else {
                0
            };
            Place::caret(row, column)
        }
        Command::DeleteColumn => {
            if edit.columns() < 2 {
                return None;
            }
            for line in &mut edit.lines {
                if column < line.cells.len() {
                    line.cells.remove(column);
                }
            }
            Place::caret(header_for(row), column.min(edit.columns() - 1))
        }
        Command::MoveRowUp => {
            if row < 3 {
                return None;
            }
            edit.lines.swap(row, row - 1);
            Place::within(row - 1, column, within)
        }
        Command::MoveRowDown => {
            if row < 2 || row + 1 >= edit.lines.len() {
                return None;
            }
            edit.lines.swap(row, row + 1);
            Place::within(row + 1, column, within)
        }
        Command::MoveColumnLeft => {
            if column == 0 || column >= edit.columns() {
                return None;
            }
            edit.swap_columns(column - 1);
            Place::within(row, column - 1, within)
        }
        Command::MoveColumnRight => {
            if column + 1 >= edit.columns() {
                return None;
            }
            edit.swap_columns(column);
            Place::within(row, column + 1, within)
        }
        Command::Align(align) => {
            let line = &mut edit.lines[1];
            let cell = line.cells.get_mut(column)?;
            *cell = aligned(cell, align);
            Place::within(row, column, within)
        }
        Command::Tidy => {
            edit.tidy();
            Place::within(row, column, within)
        }
    };
    // A row with fewer cells than the header is given the one the caret goes to.
    if place.column < edit.columns() {
        edit.pad(place.row, place.column + 1);
    }
    Some(grid.change_to(text, &edit, place))
}

/// How big a new table is. The header is one of its rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub columns: usize,
    pub rows: usize,
}

impl Size {
    /// What is offered first.
    pub const USUAL: Size = Size {
        columns: 3,
        rows: 3,
    };
    /// The most that is offered. A table that is there can be made larger than this.
    pub const MOST: Size = Size {
        columns: 8,
        rows: 8,
    };

    /// So many columns and rows, or the nearest to it that is offered: a table has a column
    /// and a row under its header at the least.
    pub fn of(columns: usize, rows: usize) -> Size {
        Size {
            columns: columns.clamp(1, Self::MOST.columns),
            rows: rows.clamp(2, Self::MOST.rows),
        }
    }

    /// This size with some more columns or rows, or fewer.
    pub fn with(self, columns: isize, rows: isize) -> Size {
        Size::of(
            self.columns.saturating_add_signed(columns),
            self.rows.saturating_add_signed(rows),
        )
    }
}

/// Whether [`insert`] puts a table in here: not in a table or in code.
pub fn can_insert(text: &str, selection: &Range<usize>, code_blocks: &[Range<usize>]) -> bool {
    let offset = selection.end.min(text.len());
    Grid::at(text, offset).is_none() && !in_code(text, offset, code_blocks)
}

/// Inserts an empty table of this size, its first row the header, on lines of its own
/// after the line the caret is on, with the caret in its first cell. Nothing happens in
/// a table or in code.
pub fn insert(
    text: &str,
    selection: Range<usize>,
    code_blocks: &[Range<usize>],
    size: Size,
) -> Option<Change> {
    let offset = selection.end.min(text.len());
    if !can_insert(text, &selection, code_blocks) {
        return None;
    }
    let start = text[..offset].rfind('\n').map_or(0, |at| at + 1);
    let end = text[offset..]
        .find('\n')
        .map_or(text.len(), |at| offset + at);
    let at = if text[start..end].trim().is_empty() {
        start..end
    } else {
        end..end
    };
    let rows = vec![vec![String::new(); size.columns]; size.rows];
    Some(place_block(text, at, &rows, (0, 0)))
}

/// The cells of text from a spreadsheet: lines of cells separated by tabs, as Numbers,
/// Excel and Google Sheets put on the clipboard, with a cell that holds a tab, a line
/// break or a quote in quotes. `None` unless every line has the same number of cells,
/// two or more, the first cells are not all empty, which would be lines indented with a
/// tab, and there are two lines or more; in a table, `in_table`, one is enough.
pub fn from_spreadsheet(text: &str, in_table: bool) -> Option<Vec<Vec<String>>> {
    if !text.contains('\t') {
        return None;
    }
    let rows = cells_of(text, '\t')?;
    let width = rows[0].len();
    let enough = if in_table { 1 } else { 2 };
    if rows.len() < enough || width < 2 || rows.iter().any(|row| row.len() != width) {
        return None;
    }
    if rows.iter().all(|row| row[0].is_empty()) {
        return None;
    }
    Some(rows)
}

/// What a paste of `rows` does where the selection is: in a table, they fill its cells
/// from the caret's, with rows and columns added as needed; elsewhere, outside code,
/// they become a table, the first of them its header. `None` in code.
pub fn paste(
    text: &str,
    selection: Range<usize>,
    rows: &[Vec<String>],
    code_blocks: &[Range<usize>],
) -> Option<Change> {
    if rows.is_empty() {
        return None;
    }
    let start = selection.start.min(text.len());
    if let Some(grid) = Grid::at(text, start) {
        let (row, column, _) = grid.locate(start - grid.start);
        let mut edit = grid.clone();
        let place = edit.fill(row, column, rows);
        return Some(grid.change_to(text, &edit, place));
    }
    if in_code(text, start, code_blocks) {
        return None;
    }
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    let last = (rows.len() - 1, width.saturating_sub(1));
    // After a paste the caret is at the end of what was pasted: its last cell.
    Some(place_block(
        text,
        start..selection.end.min(text.len()),
        rows,
        last,
    ))
}

/// Turns the lines the selection touches into a table, reading them as comma separated
/// values, or as tab separated if any has a tab, with quotes as CSV has them. The first
/// line is the header. `None` if no line has a comma or a tab, in a table, or in code.
pub fn convert(
    text: &str,
    selection: Range<usize>,
    code_blocks: &[Range<usize>],
) -> Option<Change> {
    let start = selection.start.min(text.len());
    let mut end = selection.end.clamp(start, text.len());
    if end > start && text[..end].ends_with('\n') {
        end -= 1;
    }
    let first = text[..start].rfind('\n').map_or(0, |at| at + 1);
    let last = text[end..].find('\n').map_or(text.len(), |at| end + at);
    let lines = &text[first..last];
    if Grid::at(text, first).is_some() || in_code(text, first, code_blocks) {
        return None;
    }
    let delimiter = if lines.contains('\t') {
        '\t'
    } else if lines.contains(',') {
        ','
    } else {
        return None;
    };
    let mut rows = cells_of(lines, delimiter)?;
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    for row in &mut rows {
        row.resize(width, String::new());
    }
    Some(place_block(text, first..last, &rows, (0, 0)))
}

// ----- Reading a table ------------------------------------------------------------------

/// One line of a table, as written: the indentation, whether it starts with a `|`, the
/// text between its bars, cell by cell with the spaces round it, and what follows its
/// last `|` if it ends with one. Writing it back gives the line it was read from.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Line {
    indent: String,
    lead: bool,
    cells: Vec<String>,
    trail: Option<String>,
    /// The line ends `\r\n`, in a file that mixes line ends.
    cr: bool,
}

impl Line {
    fn read(line: &str) -> Line {
        let (line, cr) = match line.strip_suffix('\r') {
            Some(line) => (line, true),
            None => (line, false),
        };
        let indent = line.len() - line.trim_start_matches([' ', '\t']).len();
        let body = &line[indent..];
        let mut parts = Vec::new();
        let mut from = 0;
        let mut escaped = false;
        for (at, c) in body.char_indices() {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '|' {
                parts.push(&body[from..at]);
                from = at + 1;
            }
        }
        parts.push(&body[from..]);
        let lead = body.starts_with('|');
        if lead {
            parts.remove(0);
        }
        let trail = match parts.last() {
            Some(last) if parts.len() >= 2 && last.trim().is_empty() => {
                parts.pop().map(str::to_owned)
            }
            _ => None,
        };
        Line {
            indent: line[..indent].to_owned(),
            lead,
            cells: parts.into_iter().map(str::to_owned).collect(),
            trail,
            cr,
        }
    }

    /// A row a command writes: every cell between bars.
    fn new(indent: &str, cells: Vec<String>) -> Line {
        Line {
            indent: indent.to_owned(),
            lead: true,
            cells,
            trail: Some(String::new()),
            cr: false,
        }
    }

    /// Writes the line, and gives where each cell's text went.
    fn write(&self, out: &mut String) -> Vec<Range<usize>> {
        out.push_str(&self.indent);
        if self.lead {
            out.push('|');
        }
        let mut cells = Vec::with_capacity(self.cells.len());
        for (index, cell) in self.cells.iter().enumerate() {
            if index > 0 {
                out.push('|');
            }
            let at = out.len();
            out.push_str(cell);
            cells.push(at..out.len());
        }
        if let Some(trail) = &self.trail {
            out.push('|');
            out.push_str(trail);
        }
        if self.cr {
            out.push('\r');
        }
        cells
    }

    /// Makes the line read back as the cells it has: a first cell that is empty needs a
    /// `|` before it, and a last one a `|` after it, or they are not cells.
    fn settle(&mut self) {
        if !self.lead && self.cells.first().is_none_or(|cell| cell.trim().is_empty()) {
            self.lead = true;
        }
        if self.trail.is_none() && self.cells.last().is_some_and(|cell| cell.trim().is_empty()) {
            self.trail = Some(String::new());
        }
    }

    fn is_empty(&self) -> bool {
        self.cells.iter().all(|cell| cell.trim().is_empty())
    }
}

/// A table read from a note: where it is, and its lines. The first line is the header
/// and the second the row of dashes.
#[derive(Clone, Debug)]
struct Grid {
    start: usize,
    end: usize,
    lines: Vec<Line>,
}

/// Where the caret goes after a command: a row and a column, and in the cell either its
/// text selected, the caret in its room, or the caret where it was in the cell.
#[derive(Clone, Copy, Debug)]
struct Place {
    row: usize,
    column: usize,
    how: How,
}

#[derive(Clone, Copy, Debug)]
enum How {
    Select,
    Caret,
    Within(usize),
    End,
}

impl Place {
    fn select(row: usize, column: usize) -> Place {
        Place {
            row,
            column,
            how: How::Select,
        }
    }

    fn caret(row: usize, column: usize) -> Place {
        Place {
            row,
            column,
            how: How::Caret,
        }
    }

    fn within(row: usize, column: usize, at: usize) -> Place {
        Place {
            row,
            column,
            how: How::Within(at),
        }
    }
}

/// The header for the row of dashes, which the caret is not left in.
fn header_for(row: usize) -> usize {
    if row == 1 { 0 } else { row }
}

impl Grid {
    fn at(text: &str, offset: usize) -> Option<Grid> {
        let offset = offset.min(text.len());
        let start = text[..offset].rfind('\n').map_or(0, |at| at + 1);
        let end = text[offset..]
            .find('\n')
            .map_or(text.len(), |at| offset + at);
        if !text[start..end].contains('|') {
            return None;
        }
        let range = tables(text)
            .into_iter()
            .find(|table| table.start <= offset && offset <= table.end)?;
        Self::from_range(text, range)
    }

    fn from_range(text: &str, range: Range<usize>) -> Option<Grid> {
        let lines: Vec<Line> = text[range.clone()].split('\n').map(Line::read).collect();
        if lines.len() < 2 {
            return None;
        }
        Some(Grid {
            start: range.start,
            end: range.end,
            lines,
        })
    }

    fn columns(&self) -> usize {
        self.lines[0].cells.len()
    }

    /// The row and column of a place in the table, counted from its start, and how far
    /// into the cell's text it is.
    fn locate(&self, offset: usize) -> (usize, usize, usize) {
        let mut at = 0;
        for (row, line) in self.lines.iter().enumerate() {
            let mut out = String::new();
            let cells = line.write(&mut out);
            let length = out.len() - usize::from(line.cr);
            if offset <= at + length || row + 1 == self.lines.len() {
                let local = offset.saturating_sub(at);
                let column = cells
                    .iter()
                    .position(|cell| local <= cell.end)
                    .unwrap_or(cells.len().saturating_sub(1));
                let within = cells.get(column).map_or(0, |cell| {
                    let text = &out[cell.clone()];
                    let lead = text.len() - text.trim_start().len();
                    local.saturating_sub(cell.start + lead)
                });
                return (row, column.min(self.columns().saturating_sub(1)), within);
            }
            at += out.len() + 1;
        }
        (0, 0, 0)
    }

    fn render(&self) -> (String, Vec<Vec<Range<usize>>>) {
        let mut out = String::new();
        let mut cells = Vec::with_capacity(self.lines.len());
        for (index, line) in self.lines.iter().enumerate() {
            if index > 0 {
                out.push('\n');
            }
            cells.push(line.write(&mut out));
        }
        (out, cells)
    }

    fn empty_row(&self) -> Line {
        Line::new(
            &self.lines[0].indent,
            vec![EMPTY.to_owned(); self.columns()],
        )
    }

    fn insert_row(&mut self, at: usize) {
        let row = self.empty_row();
        self.lines.insert(at.min(self.lines.len()), row);
    }

    /// Gives a row as many cells as the header, if it has fewer.
    fn pad(&mut self, row: usize, to: usize) {
        let filler = if row == 1 {
            dashes(Align::None)
        } else {
            EMPTY.to_owned()
        };
        let line = &mut self.lines[row];
        while line.cells.len() < to {
            line.cells.push(filler.clone());
        }
    }

    fn insert_column(&mut self, at: usize) {
        for row in 0..self.lines.len() {
            self.pad(row, at);
            let cell = if row == 1 {
                dashes(Align::None)
            } else {
                EMPTY.to_owned()
            };
            let line = &mut self.lines[row];
            line.cells.insert(at, cell);
            // A cell before the first needs the bar before it.
            if at == 0 {
                line.lead = true;
            }
        }
    }

    fn swap_columns(&mut self, left: usize) {
        for row in 0..self.lines.len() {
            self.pad(row, left + 2);
            self.lines[row].cells.swap(left, left + 1);
        }
    }

    fn next_cell(&mut self, row: usize, column: usize) -> Option<Place> {
        if row != 1 && column + 1 < self.columns() {
            return Some(Place::select(row, column + 1));
        }
        let next = if row == 0 { 2 } else { row + 1 };
        if next >= self.lines.len() {
            self.insert_row(next);
            return Some(Place::caret(next, 0));
        }
        Some(Place::select(next, 0))
    }

    fn previous_cell(&mut self, row: usize, column: usize) -> Place {
        let last = self.columns().saturating_sub(1);
        match row {
            0 => Place::select(0, column.saturating_sub(1)),
            1 => Place::select(0, last),
            _ if column > 0 => Place::select(row, column - 1),
            2 => Place::select(0, last),
            _ => Place::select(row - 1, last),
        }
    }

    /// A new row below the caret's. `None` for an empty last row, which `↩` leaves.
    fn new_row(&mut self, row: usize) -> Option<Place> {
        if row >= 2 && row + 1 == self.lines.len() && self.lines[row].is_empty() {
            return None;
        }
        let at = row.max(1) + 1;
        self.insert_row(at);
        Some(Place::caret(at, 0))
    }

    /// Takes away the empty last row and puts the caret on a line of its own after the
    /// table, with a blank line between, so that what is typed there is not a row.
    fn leave(&self, text: &str, row: usize) -> Option<Change> {
        let mut edit = self.clone();
        edit.lines.remove(row);
        let (mut new, _) = edit.render();
        new.push_str("\n\n");
        let caret = self.start + new.len();
        Some(diff(text, self.start..self.end, &new, caret..caret))
    }

    fn fill(&mut self, row: usize, column: usize, rows: &[Vec<String>]) -> Place {
        let mut last = Place::caret(row, column);
        let mut line = header_for(row);
        for (index, values) in rows.iter().enumerate() {
            if index > 0 {
                line = if line == 0 { 2 } else { line + 1 };
            }
            if line >= self.lines.len() {
                self.insert_row(line);
            }
            for (offset, value) in values.iter().enumerate() {
                let at = column + offset;
                while self.columns() <= at {
                    let width = self.columns();
                    self.insert_column(width);
                }
                self.pad(line, at + 1);
                self.lines[line].cells[at] = cell_text(value);
                last = Place {
                    row: line,
                    column: at,
                    how: How::End,
                };
            }
        }
        last
    }

    fn tidy(&mut self) {
        let columns = self.columns();
        for row in 0..self.lines.len() {
            self.pad(row, columns);
        }
        let aligns: Vec<Align> = self.lines[1]
            .cells
            .iter()
            .map(|cell| alignment(cell))
            .collect();
        let mut widths = vec![DASHES; columns];
        for (row, line) in self.lines.iter().enumerate() {
            if row == 1 {
                continue;
            }
            for (column, cell) in line.cells.iter().enumerate().take(columns) {
                widths[column] = widths[column].max(width(cell.trim()));
            }
        }
        let indent = self.lines[0].indent.clone();
        for (row, line) in self.lines.iter_mut().enumerate() {
            let cells = line
                .cells
                .iter()
                .enumerate()
                .map(|(column, cell)| {
                    let Some(&size) = widths.get(column) else {
                        return cell.clone();
                    };
                    let align = aligns.get(column).copied().unwrap_or(Align::None);
                    if row == 1 {
                        format!(" {} ", dashes_of(align, size))
                    } else {
                        format!(" {} ", padded(cell.trim(), size, align))
                    }
                })
                .collect();
            let cr = line.cr;
            *line = Line::new(&indent, cells);
            line.cr = cr;
        }
    }

    /// The change from this table to `edit`, with the caret put at `place` in it.
    fn change_to(&self, text: &str, edit: &Grid, place: Place) -> Change {
        let mut edit = edit.clone();
        for line in &mut edit.lines {
            line.settle();
        }
        let (new, cells) = edit.render();
        let select = cells
            .get(place.row)
            .and_then(|row| row.get(place.column))
            .map_or(0..0, |cell| {
                let content = &new[cell.clone()];
                let lead = content.len() - content.trim_start().len();
                let words = content.trim();
                let start = cell.start + lead;
                match place.how {
                    How::Select if !words.is_empty() => start..start + words.len(),
                    How::Within(at) if !words.is_empty() => {
                        let mut at = (start + at).min(start + words.len());
                        while !new.is_char_boundary(at) {
                            at -= 1;
                        }
                        at..at
                    }
                    How::End if !words.is_empty() => {
                        let end = start + words.len();
                        end..end
                    }
                    _ => {
                        let middle = cell.start + (cell.len() / 2).min(1);
                        middle..middle
                    }
                }
            });
        let select = self.start + select.start..self.start + select.end;
        diff(text, self.start..self.end, &new, select)
    }
}

/// The smallest change that turns `text[range]` into `new`, so that the lines a command
/// did not touch are not replaced.
fn diff(text: &str, range: Range<usize>, new: &str, select: Range<usize>) -> Change {
    let old = &text[range.clone()];
    let prefix = old
        .char_indices()
        .zip(new.chars())
        .find(|((_, a), b)| a != b)
        .map_or(old.len().min(new.len()), |((at, _), _)| at);
    // `prefix` is a character boundary in both, since they agree up to it.
    let room = old.len().min(new.len()) - prefix;
    let suffix = old[prefix..]
        .chars()
        .rev()
        .zip(new[prefix..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(c, _)| c.len_utf8())
        .scan(0, |sum, length| {
            *sum += length;
            Some(*sum)
        })
        .take_while(|sum| *sum <= room)
        .last()
        .unwrap_or(0);
    Change {
        range: range.start + prefix..range.end - suffix,
        with: new[prefix..new.len() - suffix].to_owned(),
        select,
    }
}

// ----- Writing cells ----------------------------------------------------------------------

/// A cell's text as a command writes it: a space either side, `|` escaped, and a line
/// break, which a cell cannot hold, as a space.
fn cell_text(value: &str) -> String {
    let value = in_cell(value);
    let value = value.trim();
    if value.is_empty() {
        return EMPTY.to_owned();
    }
    format!(" {value} ")
}

/// Text as it can stand in a cell: `|` escaped, and a line break as a space.
pub fn in_cell(value: &str) -> String {
    let value = value.replace("\r\n", " ").replace(['\n', '\r'], " ");
    let mut out = String::with_capacity(value.len());
    let mut escaped = false;
    for c in value.chars() {
        if c == '|' && !escaped {
            out.push('\\');
        }
        escaped = c == '\\' && !escaped;
        out.push(c);
    }
    out
}

fn alignment(cell: &str) -> Align {
    let cell = cell.trim();
    match (cell.starts_with(':'), cell.ends_with(':') && cell.len() > 1) {
        (true, true) => Align::Centre,
        (true, false) => Align::Left,
        (false, true) => Align::Right,
        (false, false) => Align::None,
    }
}

fn dashes_of(align: Align, size: usize) -> String {
    let size = size.max(DASHES);
    match align {
        Align::None => "-".repeat(size),
        Align::Left => format!(":{}", "-".repeat(size - 1)),
        Align::Centre => format!(":{}:", "-".repeat(size - 2)),
        Align::Right => format!("{}:", "-".repeat(size - 1)),
    }
}

fn dashes(align: Align) -> String {
    format!(" {} ", dashes_of(align, DASHES))
}

/// A cell of the row of dashes made to say `align`, as wide as it was.
fn aligned(cell: &str, align: Align) -> String {
    let words = cell.trim();
    let before = &cell[..cell.len() - cell.trim_start().len()];
    let after = &cell[cell.trim_end().len()..];
    let before = if before.is_empty() { " " } else { before };
    let after = if after.is_empty() { " " } else { after };
    format!("{before}{}{after}", dashes_of(align, words.len()))
}

fn width(text: &str) -> usize {
    text.graphemes(true).count()
}

fn padded(text: &str, size: usize, align: Align) -> String {
    let room = size.saturating_sub(width(text));
    match align {
        Align::Right => format!("{}{text}", " ".repeat(room)),
        Align::Centre => format!(
            "{}{text}{}",
            " ".repeat(room / 2),
            " ".repeat(room - room / 2)
        ),
        Align::None | Align::Left => format!("{text}{}", " ".repeat(room)),
    }
}

/// Writes `rows` as a table in place of `text[at]`, with a blank line before and after
/// it where there is not one already, and the caret in the cell `caret` names.
fn place_block(
    text: &str,
    at: Range<usize>,
    rows: &[Vec<String>],
    caret: (usize, usize),
) -> Change {
    let width = rows.iter().map(Vec::len).max().unwrap_or(0).max(1);
    let before = &text[..at.start];
    let after = &text[at.end..];
    let opening = if before.is_empty() || before.ends_with("\n\n") {
        ""
    } else if before.ends_with('\n') {
        if before.trim_end_matches('\n').is_empty() {
            ""
        } else {
            "\n"
        }
    } else {
        "\n\n"
    };
    let closing = if after.is_empty() || after.starts_with("\n\n") {
        ""
    } else if after.starts_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    let mut lines = Vec::with_capacity(rows.len() + 1);
    for (index, row) in rows.iter().enumerate() {
        let mut cells: Vec<String> = row.iter().map(|value| cell_text(value)).collect();
        cells.resize(width, EMPTY.to_owned());
        lines.push(Line::new("", cells));
        if index == 0 {
            lines.push(Line::new("", vec![dashes(Align::None); width]));
        }
    }
    if rows.len() == 1 {
        // A header alone: give it a row to write in.
        lines.push(Line::new("", vec![EMPTY.to_owned(); width]));
    }
    let grid = Grid {
        start: 0,
        end: 0,
        lines,
    };
    let (table, cells) = grid.render();
    let row = if caret.0 == 0 { 0 } else { caret.0 + 1 };
    let cell = cells
        .get(row)
        .and_then(|cells| cells.get(caret.1))
        .cloned()
        .unwrap_or(0..0);
    let content = &table[cell.clone()];
    let caret_at = if content.trim().is_empty() {
        cell.start + (cell.len() / 2).min(1)
    } else {
        let lead = content.len() - content.trim_start().len();
        cell.start + lead + content.trim().len()
    };
    let with = format!("{opening}{table}{closing}");
    let caret = at.start + opening.len() + caret_at;
    Change {
        range: at,
        with,
        select: caret..caret,
    }
}

/// Splits delimited text into rows of cells, reading quotes as CSV does: a cell that
/// starts with `"` runs to the next `"` not doubled, and may hold the delimiter and line
/// breaks. Unquoted cells are trimmed. An empty last line is not a row.
fn cells_of(text: &str, delimiter: char) -> Option<Vec<Vec<String>>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut was_quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cell.push('"');
                } else {
                    quoted = false;
                }
            } else {
                cell.push(c);
            }
            continue;
        }
        match c {
            '"' if cell.trim().is_empty() && !was_quoted => {
                cell.clear();
                quoted = true;
                was_quoted = true;
            }
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' => {
                row.push(finish(&mut cell, &mut was_quoted));
                rows.push(std::mem::take(&mut row));
            }
            c if c == delimiter => row.push(finish(&mut cell, &mut was_quoted)),
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() || was_quoted {
        row.push(finish(&mut cell, &mut was_quoted));
        rows.push(row);
    }
    while rows
        .last()
        .is_some_and(|row| row.iter().all(|cell| cell.is_empty()))
    {
        rows.pop();
    }
    (!rows.is_empty()).then_some(rows)
}

fn finish(cell: &mut String, was_quoted: &mut bool) -> String {
    let value = std::mem::take(cell);
    if std::mem::take(was_quoted) {
        value
    } else {
        value.trim().to_owned()
    }
}

fn in_code(text: &str, offset: usize, code_blocks: &[Range<usize>]) -> bool {
    let line = text[..offset.min(text.len())].matches('\n').count();
    code_blocks.iter().any(|block| block.contains(&line))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Applies a change to the text, and marks the selection afterwards with `‸` for a
    /// caret, or `«` and `»` round what is selected.
    fn after(text: &str, change: Option<Change>) -> String {
        let Some(change) = change else {
            return "(nothing)".to_owned();
        };
        let mut out = String::new();
        out.push_str(&text[..change.range.start]);
        out.push_str(&change.with);
        out.push_str(&text[change.range.end..]);
        let select = change.select;
        if select.is_empty() {
            out.insert(select.start, '‸');
        } else {
            out.insert(select.end, '»');
            out.insert(select.start, '«');
        }
        out
    }

    /// The text with `‸` taken out, and where it was.
    fn caret(marked: &str) -> (String, Range<usize>) {
        let at = marked.find('‸').unwrap_or(marked.len());
        (marked.replacen('‸', "", 1), at..at)
    }

    fn run(marked: &str, command: Command) -> String {
        let (text, selection) = caret(marked);
        after(&text, apply(&text, selection, command))
    }

    const TABLE: &str =
        "Before\n\n| Name | Age |\n| --- | --- |\n| Ann | 30 |\n| Bob | 41 |\n\nAfter\n";

    #[test]
    fn editing_a_grid_preserves_neighbouring_grids_and_moves_their_cells() {
        let grid = "| one | two |\n| --- | --- |\n| a | b |\n\n";
        let original = grid.repeat(3);
        let mut tables = TableIndex::new(&original);
        let edit = grid.replace("one", "longer café");
        let new = format!("{grid}{edit}{grid}");
        assert!(tables.replace_block(grid.len()..grid.len() * 2, &edit, true));
        assert_eq!(tables.0, TableIndex::new(&new).0);
        assert!(!tables.replace_block(1..3, "abc", false));
        assert_eq!(tables.0, TableIndex::new(&new).0);
    }

    #[test]
    fn finds_tables_and_not_lookalikes_in_code_or_quotes() {
        assert_eq!(tables(TABLE), vec![8..62]);
        assert_eq!(
            &TABLE[8..62],
            "| Name | Age |\n| --- | --- |\n| Ann | 30 |\n| Bob | 41 |"
        );
        let code = "```\n| a | b |\n| - | - |\n```\n";
        assert!(tables(code).is_empty());
        let quoted = "> | a | b |\n> | - | - |\n> | 1 | 2 |\n";
        assert!(tables(quoted).is_empty());
        assert!(!is_in_table(TABLE, 2));
        assert!(is_in_table(TABLE, 10));
        assert!(!is_in_table(TABLE, TABLE.len() - 2));
    }

    #[test]
    fn indexed_grids_match_individual_lookups_across_notes() -> std::io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("tables.md");
        std::fs::write(&path, format!("{TABLE}\n\n```\n{TABLE}\n```\n\n{TABLE}"))?;
        let text = std::fs::read_to_string(path)?;
        let index = TableIndex::new(&text);
        assert_eq!(index.0.len(), 2);
        for offset in 0..=text.len() {
            assert_eq!(index.at(offset), cells_at(&text, offset).as_ref());
            if let Some(grid) = index.at(offset) {
                for forward in [true, false] {
                    assert_eq!(grid.snap(offset, forward), snap(&text, offset, forward));
                }
            }
        }
        Ok(())
    }

    #[test]
    fn a_line_reads_back_as_it_was_written() {
        for line in [
            "| a | b |",
            "a | b",
            "  | a |b| c ||  ",
            "| `x \\| y` | z |",
            "|---|:---:|",
            "| a | b |\r",
        ] {
            let mut out = String::new();
            Line::read(line).write(&mut out);
            assert_eq!(out, line);
        }
        let line = Line::read("| `x \\| y` | z |");
        assert_eq!(line.cells, vec![" `x \\| y` ", " z "]);
    }

    #[test]
    fn tab_moves_through_the_cells_selecting_each() {
        assert_eq!(
            run(
                "| Na‸me | Age |\n| --- | --- |\n| Ann | 30 |",
                Command::NextCell
            ),
            "| Name | «Age» |\n| --- | --- |\n| Ann | 30 |"
        );
        assert_eq!(
            run(
                "| Name | A‸ge |\n| --- | --- |\n| Ann | 30 |",
                Command::NextCell
            ),
            "| Name | Age |\n| --- | --- |\n| «Ann» | 30 |"
        );
        assert_eq!(
            run(
                "| Name | Age |\n| --- | --- |\n| ‸Ann | 30 |",
                Command::PreviousCell
            ),
            "| Name | «Age» |\n| --- | --- |\n| Ann | 30 |"
        );
        assert_eq!(
            run(
                "| Name | Age |\n| --- | --- |\n| Ann | 30 |\n| Bob | ‸41 |",
                Command::PreviousCell
            ),
            "| Name | Age |\n| --- | --- |\n| Ann | 30 |\n| «Bob» | 41 |"
        );
        // The first cell of all stays where it is.
        assert_eq!(
            run(
                "| ‸Name | Age |\n| --- | --- |\n| Ann | 30 |",
                Command::PreviousCell
            ),
            "| «Name» | Age |\n| --- | --- |\n| Ann | 30 |"
        );
    }

    #[test]
    fn tab_in_the_last_cell_adds_a_row_and_leaves_the_rest_alone() {
        let (text, selection) = caret("Top\n\n| Name |  Age |\n|---|---|\n| Ann | 3‸0 |\n\nEnd");
        let change = apply(&text, selection, Command::NextCell);
        let Some(change) = change.clone() else {
            panic!("no change");
        };
        // Only the new row is written.
        assert_eq!(change.with, "\n|  |  |");
        assert_eq!(
            after(&text, Some(change)),
            "Top\n\n| Name |  Age |\n|---|---|\n| Ann | 30 |\n| ‸ |  |\n\nEnd"
        );
    }

    #[test]
    fn a_short_row_is_given_its_cells_when_tab_reaches_it() {
        assert_eq!(
            run(
                "| a | b | c |\n|---|---|---|\n| 1 | ‸2 |",
                Command::NextCell
            ),
            "| a | b | c |\n|---|---|---|\n| 1 | 2 | ‸ |"
        );
    }

    #[test]
    fn return_adds_a_row_below_and_leaves_from_an_empty_last_row() {
        assert_eq!(
            run(
                "| a | b |\n|---|---|\n| 1‸ | 2 |\n| 3 | 4 |",
                Command::NewRow
            ),
            "| a | b |\n|---|---|\n| 1 | 2 |\n| ‸ |  |\n| 3 | 4 |"
        );
        assert_eq!(
            run("| a‸ | b |\n|---|---|\n| 1 | 2 |", Command::NewRow),
            "| a | b |\n|---|---|\n| ‸ |  |\n| 1 | 2 |"
        );
        assert_eq!(
            run("| a | b |\n|---|---|\n| 1 | 2 |\n| ‸ |  |", Command::NewRow),
            "| a | b |\n|---|---|\n| 1 | 2 |\n\n‸"
        );
        assert_eq!(
            run(
                "| a | b |\n|---|---|\n| 1 | 2 |\n|  | ‸ |\n\nNext",
                Command::NewRow
            ),
            "| a | b |\n|---|---|\n| 1 | 2 |\n\n‸\n\nNext"
        );
    }

    #[test]
    fn rows_are_inserted_deleted_and_moved() {
        let table = "| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | ‸4 |";
        assert_eq!(
            run(table, Command::InsertRowAbove),
            "| a | b |\n|---|---|\n| 1 | 2 |\n|  | ‸ |\n| 3 | 4 |"
        );
        assert_eq!(
            run(table, Command::InsertRowBelow),
            "| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |\n|  | ‸ |"
        );
        assert_eq!(
            run(table, Command::DeleteRow),
            "| a | b |\n|---|---|\n| 1 | ‸2 |"
        );
        assert_eq!(
            run(table, Command::MoveRowUp),
            "| a | b |\n|---|---|\n| 3 | ‸4 |\n| 1 | 2 |"
        );
        assert_eq!(run(table, Command::MoveRowDown), "(nothing)");
        // The header is not a row to delete or move.
        assert_eq!(
            run("| ‸a | b |\n|---|---|\n| 1 | 2 |", Command::DeleteRow),
            "(nothing)"
        );
        assert_eq!(
            run("| ‸a | b |\n|---|---|\n| 1 | 2 |", Command::InsertRowAbove),
            "(nothing)"
        );
        assert_eq!(
            run("| a | b |\n|---|---|\n| ‸1 | 2 |", Command::MoveRowUp),
            "(nothing)"
        );
    }

    #[test]
    fn columns_are_inserted_deleted_and_moved() {
        let table = "| a | b |\n|---|:-:|\n| 1 | ‸2 |";
        assert_eq!(
            run(table, Command::InsertColumnLeft),
            "| a |  | b |\n|---| --- |:-:|\n| 1 | ‸ | 2 |"
        );
        assert_eq!(
            run(table, Command::InsertColumnRight),
            "| a | b |  |\n|---|:-:| --- |\n| 1 | 2 | ‸ |"
        );
        assert_eq!(run(table, Command::DeleteColumn), "| a |\n|---|\n| ‸1 |");
        assert_eq!(
            run(table, Command::MoveColumnLeft),
            "| b | a |\n|:-:|---|\n| ‸2 | 1 |"
        );
        assert_eq!(run(table, Command::MoveColumnRight), "(nothing)");
        assert_eq!(
            run("| ‸a |\n|---|\n| 1 |", Command::DeleteColumn),
            "(nothing)"
        );
    }

    #[test]
    fn a_column_is_inserted_before_the_first_of_a_table_without_outer_bars() {
        assert_eq!(
            run("a | b\n--|--\n‸1 | 2", Command::InsertColumnLeft),
            "|  |a | b\n| --- |--|--\n| ‸ |1 | 2"
        );
    }

    #[test]
    fn alignment_is_written_in_the_row_of_dashes() {
        let table = "| a | b |\n| --- | ---- |\n| 1 | ‸2 |";
        assert_eq!(
            run(table, Command::Align(Align::Right)),
            "| a | b |\n| --- | ---: |\n| 1 | ‸2 |"
        );
        assert_eq!(
            run(table, Command::Align(Align::Centre)),
            "| a | b |\n| --- | :--: |\n| 1 | ‸2 |"
        );
        assert_eq!(
            run(
                "| a | b |\n|---|:-:|\n| 1 | ‸2 |",
                Command::Align(Align::Left)
            ),
            "| a | b |\n|---| :-- |\n| 1 | ‸2 |"
        );
        assert_eq!(
            run(
                "| a | b |\n|---|:---:|\n| 1 | ‸2 |",
                Command::Align(Align::None)
            ),
            "| a | b |\n|---| ----- |\n| 1 | ‸2 |"
        );
    }

    #[test]
    fn tidy_pads_each_column_to_its_widest_cell() {
        assert_eq!(
            run(
                "| Name | Age | Town |\n|-|-:|:-:|\n| Ann | 3‸0 | Leeds |\n| Bartholomew | 4 |",
                Command::Tidy
            ),
            "| Name        | Age | Town  |\n| ----------- | --: | :---: |\n| Ann         |  3‸0 | Leeds |\n| Bartholomew |   4 |       |"
        );
        // Wide characters count once each.
        assert_eq!(
            run("| ‸é | b |\n|-|-|\n| 😀😀 | 1 |", Command::Tidy),
            "| ‸é   | b   |\n| --- | --- |\n| 😀😀  | 1   |"
        );
    }

    #[test]
    fn the_cells_are_the_text_between_the_bars() {
        let text = "Top\n\n| Name |  Age |\n|:--|--:|\n| Ann | |\n| Bob\n\nEnd";
        let Some(cells) = cells_at(text, 8) else {
            panic!("no table");
        };
        let words: Vec<Vec<&str>> = cells
            .rows
            .iter()
            .map(|row| row.iter().map(|cell| &text[cell.clone()]).collect())
            .collect();
        assert_eq!(
            words,
            vec![vec!["Name", "Age"], vec!["Ann", ""], vec!["Bob", ""]]
        );
        assert_eq!(cells.aligns, vec![Align::Left, Align::Right]);
        let spaced: Vec<&str> = cells.between[0]
            .iter()
            .map(|cell| &text[cell.clone()])
            .collect();
        assert_eq!(spaced, vec![" Name ", "  Age "]);
        // An empty cell is a place inside it, here after its bar, since it holds one
        // space; a missing one is the end of its line.
        let empty = &cells.rows[1][1];
        assert!(empty.is_empty());
        assert_eq!(&text[empty.start - 1..empty.end + 1], "| ");
        assert_eq!(cells.rows[2][1].start, text.find("Bob").unwrap_or(0) + 3);
        assert!(cells_at(text, 1).is_none());
    }

    #[test]
    fn a_caret_between_cells_is_moved_into_one() {
        let text = "| a | b |\n|---|---|\n| c | d |";
        let a = text.find('a').unwrap_or(0);
        let b = text.find('b').unwrap_or(0);
        let c = text.find('c').unwrap_or(0);
        // In a cell, or at either end of its text, it stays.
        assert_eq!(snap(text, a, true), None);
        assert_eq!(snap(text, a + 1, true), None);
        // On the space or the bar after a cell: on to the next, or back to it.
        assert_eq!(snap(text, a + 2, true), Some(b));
        assert_eq!(snap(text, a + 2, false), Some(a + 1));
        // At the start of a line, and on the row of dashes.
        assert_eq!(snap(text, 0, true), Some(a));
        assert_eq!(snap(text, 0, false), Some(a));
        assert_eq!(snap(text, 12, true), Some(c));
        assert_eq!(snap(text, 12, false), Some(b + 1));
        // Past the last cell.
        assert_eq!(snap(text, text.len(), true), Some(text.len() - 2));
        assert_eq!(snap("words", 2, true), None);
    }

    #[test]
    fn a_table_in_a_list_keeps_its_indentation() {
        assert_eq!(
            run(
                "- Item\n\n  | a | b |\n  |---|---|\n  | 1 | ‸2 |",
                Command::NextCell
            ),
            "- Item\n\n  | a | b |\n  |---|---|\n  | 1 | 2 |\n  | ‸ |  |"
        );
    }

    #[test]
    fn a_crlf_line_keeps_its_ending() {
        assert_eq!(
            run(
                "| a | b |\r\n|---|---|\r\n| ‸1 | 2 |",
                Command::InsertRowAbove
            ),
            "| a | b |\r\n|---|---|\r\n| ‸ |  |\n| 1 | 2 |"
        );
    }

    #[test]
    fn nothing_happens_outside_a_table() {
        assert_eq!(
            run("Just ‸text | with a bar", Command::NextCell),
            "(nothing)"
        );
        assert_eq!(
            run(
                "```\n| a | b |\n|---|---|\n| ‸1 | 2 |\n```",
                Command::NextCell
            ),
            "(nothing)"
        );
    }

    #[test]
    fn insert_table_goes_on_lines_of_its_own() {
        let (text, selection) = caret("Some ‸words\nMore");
        assert_eq!(
            after(&text, insert(&text, selection, &[], Size::of(2, 3))),
            "Some words\n\n| ‸ |  |\n| --- | --- |\n|  |  |\n|  |  |\n\nMore"
        );
        let (text, selection) = caret("Title\n\n‸\n\nMore");
        assert_eq!(
            after(&text, insert(&text, selection, &[], Size::of(2, 3))),
            "Title\n\n| ‸ |  |\n| --- | --- |\n|  |  |\n|  |  |\n\nMore"
        );
        let (text, selection) = caret("‸");
        assert_eq!(
            after(&text, insert(&text, selection, &[], Size::of(2, 3))),
            "| ‸ |  |\n| --- | --- |\n|  |  |\n|  |  |"
        );
        // Not in a table, nor in code.
        let (text, selection) = caret("| a |\n|---|\n| ‸1 |");
        assert!(insert(&text, selection, &[], Size::of(2, 3)).is_none());
        let (text, selection) = caret("```\n‸\n```");
        assert!(
            insert(
                &text,
                selection,
                &crate::markdown::scan(&text).literal_lines(),
                Size::USUAL
            )
            .is_none()
        );
    }

    #[test]
    fn spreadsheet_text_is_told_from_other_text() {
        assert_eq!(
            from_spreadsheet("Name\tAge\nAnn\t30\n", false),
            Some(vec![
                vec!["Name".to_owned(), "Age".to_owned()],
                vec!["Ann".to_owned(), "30".to_owned()],
            ])
        );
        // A cell with a line break or a tab in it is in quotes.
        assert_eq!(
            from_spreadsheet("a\tb\n\"two\nlines\"\t\"x\ty\"\n", false),
            Some(vec![
                vec!["a".to_owned(), "b".to_owned()],
                vec!["two\nlines".to_owned(), "x\ty".to_owned()],
            ])
        );
        assert_eq!(from_spreadsheet("one line\twith a tab", false), None);
        // In a table one row is enough.
        assert_eq!(
            from_spreadsheet("one line\twith a tab", true),
            Some(vec![vec!["one line".to_owned(), "with a tab".to_owned()]])
        );
        assert_eq!(from_spreadsheet("\tindented\n\tcode\n", false), None);
        assert_eq!(from_spreadsheet("a\tb\nc\n", false), None);
        assert_eq!(from_spreadsheet("no tabs\nat all\n", false), None);
    }

    #[test]
    fn a_paste_outside_a_table_makes_one() {
        let rows = from_spreadsheet("Name\tAge\nAnn | Co\t30\n", false).unwrap_or_default();
        let (text, selection) = caret("Notes\n‸");
        assert_eq!(
            after(&text, paste(&text, selection, &rows, &[])),
            "Notes\n\n| Name | Age |\n| --- | --- |\n| Ann \\| Co | 30‸ |"
        );
        let (text, selection) = caret("```\n‸\n```");
        assert!(
            paste(
                &text,
                selection,
                &rows,
                &crate::markdown::scan(&text).literal_lines()
            )
            .is_none()
        );
    }

    #[test]
    fn a_paste_inside_a_table_fills_it_from_the_caret() {
        let rows = from_spreadsheet("x\ty\nz\tw\n", false).unwrap_or_default();
        let (text, selection) = caret("| a | b |\n|---|---|\n| 1 | ‸2 |");
        assert_eq!(
            after(&text, paste(&text, selection, &rows, &[])),
            "| a | b |  |\n|---|---| --- |\n| 1 | x | y |\n|  | z | w‸ |"
        );
    }

    #[test]
    fn convert_reads_comma_and_tab_separated_lines() {
        let (text, selection) = caret("Intro\nname, age\n\"Smith, J\", 30\nAnn,‸\nEnd");
        let selection = 6..selection.end;
        assert_eq!(
            after(&text, convert(&text, selection, &[])),
            "Intro\n\n| name‸ | age |\n| --- | --- |\n| Smith, J | 30 |\n| Ann |  |\n\nEnd"
        );
        let (text, selection) = caret("‸plain words");
        assert!(convert(&text, selection, &[]).is_none());
    }

    #[test]
    fn the_change_is_only_what_differs() {
        let change = diff("abcXYZdef", 0..9, "abcQdef", 0..0);
        assert_eq!(change.range, 3..6);
        assert_eq!(change.with, "Q");
        let change = diff("aaa", 0..3, "aaaa", 0..0);
        assert_eq!(change.range, 3..3);
        assert_eq!(change.with, "a");
        let change = diff("é|é", 0..5, "é||é", 0..0);
        assert_eq!(change.with, "|");
    }

    #[test]
    fn a_table_is_as_big_as_was_asked_for() {
        let (text, selection) = caret("‸");
        assert_eq!(
            after(&text, insert(&text, selection.clone(), &[], Size::of(1, 2))),
            "| ‸ |\n| --- |\n|  |"
        );
        assert_eq!(
            after(&text, insert(&text, selection, &[], Size::of(4, 3))),
            "| ‸ |  |  |  |\n| --- | --- | --- | --- |\n|  |  |  |  |\n|  |  |  |  |"
        );
        assert_eq!(Size::USUAL.with(1, -1), Size::of(4, 2));
        assert_eq!(Size::of(1, 2).with(-1, -1), Size::of(1, 2));
        assert_eq!(Size::MOST.with(1, 1), Size::MOST);
    }

    #[test]
    fn a_caret_in_the_spaces_of_a_cell_is_in_that_cell() {
        let text = "| Name  | Place |\n| --- | --- |\n|  | York |";
        let cells = cells_at(text, 0);
        let reached = |offset: usize| {
            let cell = cells.as_ref()?.reaching(offset)?;
            Some(&text[cell])
        };
        assert_eq!(reached(6), Some("Name"));
        // After a space typed at the end of the word, and after the one before the bar.
        assert_eq!(reached(7), Some("Name "));
        assert_eq!(reached(8), Some("Name  "));
        assert_eq!(reached(9), Some(" Place"));
        assert_eq!(reached(0), None);
        assert_eq!(reached(text.find("York").unwrap_or(0)), Some("York"));
    }
}
