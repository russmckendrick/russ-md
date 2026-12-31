//! Draws the state (the design document, section 7.24). It changes only how far things
//! are scrolled, which can be settled only when the size of the page is known.

mod calendar;
mod compared;
mod diagrams;
mod exploring;
mod form;
mod importing;
mod info;
mod lanes;
mod mentioning;
mod note_board;
mod over;
mod past;
mod picker;
mod preferences;
mod sizing;
mod tagging;

use ratatui::Frame;
use ratatui::layout::{Offset, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph, Shadow};
use russmd_core::dates;
use russmd_core::due::When;
use russmd_core::filing::stem_of;
use russmd_core::lang;
use russmd_core::library::INBOX_FOLDER;
use russmd_core::settings::SidebarRow;
use russmd_core::todo::Item;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::app::{
    App, At, Column, Do, Finding, Form, Hit, Holds, Place, Row, Side, Spot, To, View, Which,
};
use super::editor::{Asked, Editor, State};
use crate::look::Look;
use crate::notes::clean;
use crate::print::{COLUMN, marked};
use crate::render::{self, Drawn, Gallery, Goes};

/// How wide the sidebar is.
const SIDEBAR: u16 = 26;
/// How wide the window is before the sidebar is beside something else.
const ROOM_FOR_SIDEBAR: u16 = 72;
/// How wide what is left is before the list and the note are side by side.
const WIDE: u16 = 88;
/// How tall a column is before there is a blank line under what is at its top.
const AIRY: u16 = 16;
/// The lines kept between the chosen row and the edge of the page.
const NEAR: usize = 2;

const KEYS: [(&str, &[(&str, &str)]); 7] = [
    (
        lang::terminal::anywhere(),
        &[
            ("← →, h l", lang::terminal::another_column()),
            ("tab, ⇧ tab", lang::terminal::the_same_by_way_of_a()),
            ("↑ ↓, j k", lang::folders::move_it()),
            ("esc", lang::terminal::back_to_the_list_then_choose()),
            ("g G, pg up, pg dn", lang::terminal::first_last_a_page()),
            ("1 2 3 4 5", lang::terminal::today_todo_all_notes_links()),
            ("/", lang::common::search()),
            ("⌃F", lang::terminal::find_in_the_note_and_replace()),
            (":", lang::terminal::every_command_by_name()),
            (".", lang::terminal::the_menu_of_what_is_chosen()),
            ("⌃Z ⌃Y", lang::terminal::undo_redo_what_was_done_to()),
            ("⌃S", lang::terminal::keep_what_is_searched_for()),
            ("s", lang::terminal::the_next_search_that_is_kept()),
            ("b, v, z", lang::terminal::hide_the_sidebar_the_list()),
            (",", lang::common::settings_label()),
            ("p", lang::terminal::show_the_pictures_or_their_names()),
            ("m", lang::terminal::give_the_mouse_up_to_select()),
            ("q", lang::terminal::quit()),
        ],
    ),
    (
        lang::terminal::a_list(),
        &[
            ("S", lang::terminal::sort_it()),
            ("x, ⌃A", lang::terminal::select_it_as_well_as_others()),
            ("⇧ ↑ ↓, J K", lang::terminal::select_more_or_fewer()),
            ("c", lang::terminal::show_what_it_leaves_out()),
            ("B, +", lang::terminal::show_it_as_a_board_and_add_a()),
        ],
    ),
    (
        lang::common::add(),
        &[
            ("a", lang::terminal::an_entry_in_todays_note()),
            ("t", lang::terminal::a_todo_for_today()),
            ("n", lang::terminal::a_note_in_this_folder_or()),
            ("N", lang::terminal::a_note_from_a_template_or()),
            ("u", lang::terminal::a_web_page_saved_in_links()),
            ("tab", lang::terminal::while_typing_change_which()),
        ],
    ),
    (
        lang::terminal::writing(),
        &[
            ("esc", lang::terminal::save_and_go_back_to_reading()),
            ("⌃S", lang::terminal::save_now_it_is_also_done()),
            ("⌃Z ⌃Y ⌃C ⌃X ⌃V", lang::terminal::undo_redo_copy_cut_paste()),
            ("tab, ⇧ tab", lang::terminal::move_an_item_of_a_list()),
            ("/", lang::terminal::on_an_empty_line_what_can()),
            ("* _ ~ = `", lang::terminal::format_what_is_selected()),
            ("[", lang::terminal::make_it_a_link_or_change()),
            ("# + . - >", lang::terminal::make_its_lines_headings()),
            ("⌃O", lang::terminal::the_menu_of_the_text()),
        ],
    ),
    (
        lang::common::sidebar(),
        &[("space", lang::terminal::open_or_close_a_folder_or())],
    ),
    (
        lang::common::todo(),
        &[
            ("space", lang::terminal::tick_or_clear()),
            ("d", lang::terminal::change_the_day_it_is_due()),
            ("c, f", lang::terminal::the_completed_ones_a_folders()),
            ("< >, ⇧ ← →", lang::terminal::put_it_in_the_column_before()),
        ],
    ),
    (
        lang::terminal::a_note(),
        &[
            ("↩, esc", lang::terminal::go_to_it_and_back()),
            ("tab, ⇧ tab", lang::terminal::the_next_link_or_box_and()),
            ("↩", lang::terminal::follow_the_link()),
            ("space", lang::terminal::tick_the_box_or_read_on()),
            ("L", lang::terminal::what_links_to_it()),
            ("i", lang::terminal::what_is_in_it_and_its()),
            ("[ ]", lang::terminal::the_daily_note_before_and_after()),
            ("D", lang::terminal::the_days_as_a_calendar_and()),
            ("r, #", lang::terminal::rename_it_and_its_tags()),
            ("⌫", lang::terminal::move_it_to_the_trash()),
            ("e, E", lang::terminal::write_in_it_here_or_in_your()),
            ("o", lang::terminal::open_in_russ_md_or_a()),
            ("e i =", lang::terminal::in_a_saved_page()),
        ],
    ),
];

/// Those of the page of a diagram, which are told of there.
const ON_DIAGRAM: [(&str, &[(&str, &str)]); 1] = [(
    lang::common::diagram(),
    &[
        ("↑ ↓, tab", lang::terminal::the_next_part_of_it_or()),
        ("← →", lang::terminal::the_nearest_part_that_way()),
        ("↩", lang::terminal::write_on_the_part()),
        ("a", lang::terminal::add_a_part()),
        (".", lang::terminal::everything_that_can_be_done_with()),
        ("⌫", lang::terminal::remove_the_part_or_the_diagram()),
        ("e", lang::terminal::write_its_mermaid_source()),
        ("z", lang::terminal::the_drawing_alone()),
        ("s", lang::terminal::save_it_as_an_svg_file()),
        ("⌃Z ⌃Y", lang::terminal::undo_redo()),
        ("esc", lang::terminal::from_the_part_to_the_whole_and()),
    ],
)];

/// Where each column is. One that is not there has no room, or is hidden.
struct Columns {
    sidebar: Option<Rect>,
    list: Option<Rect>,
    note: Option<Rect>,
}

impl Columns {
    /// `whole` is the window without its foot.
    fn of(app: &App, whole: Rect) -> Columns {
        let area = whole;
        // A file from outside the notes has none of them beside it.
        if app.file.is_some() {
            return Columns {
                sidebar: None,
                list: None,
                note: Some(whole),
            };
        }
        // From `from` on, `width` wide.
        let part = |from: u16, width: u16| Rect {
            x: whole.x + from,
            width,
            ..whole
        };
        if area.width < ROOM_FOR_SIDEBAR {
            let only = |column| (app.column == column).then_some(whole);
            return Columns {
                sidebar: only(Column::Sidebar),
                list: only(Column::List),
                note: only(Column::Note),
            };
        }
        let has_sidebar = app.sidebar || app.column == Column::Sidebar;
        let sidebar = has_sidebar.then(|| part(0, SIDEBAR));
        let from = if has_sidebar { SIDEBAR + 1 } else { 0 };
        let rest = area.width - from;
        // Todo as a calendar or a board has the page to itself, as in the app, and so does Explore.
        if app.is_whole_page() {
            return Columns {
                sidebar,
                list: None,
                note: Some(part(from, rest)),
            };
        }
        if rest < WIDE || !app.list {
            // With the keyboard in the sidebar it is what the place is for: a page to read
            // for today, and otherwise a list.
            let reads = match app.column {
                Column::Note => true,
                Column::List => false,
                Column::Sidebar => app.place == Place::Today,
            };
            let part = part(from, rest);
            return Columns {
                sidebar,
                list: (!reads).then_some(part),
                note: reads.then_some(part),
            };
        }
        // A todo is a sentence, and a note in the list has its title.
        let list = if app.place == Place::Todo {
            (rest * 9 / 20).clamp(40, 72)
        } else {
            (rest * 7 / 20).clamp(34, 52)
        };
        Columns {
            sidebar,
            list: Some(part(from, list)),
            note: Some(part(from + list + 1, rest - list - 1)),
        }
    }
}

pub fn draw(app: &mut App, frame: &mut Frame<'_>) {
    let area = frame.area();
    frame.buffer_mut().set_style(area, app.look.text);
    app.spots.clear();
    app.backdrop.begin();
    if area.height < 6 || area.width < 24 {
        frame.render_widget(Paragraph::new(lang::terminal::make_this_wider()), area);
        return;
    }
    let look = app.look.clone();
    // The foot is known by its tone, or by a line over it.
    let foot_height = if look.toned { 1 } else { 2 };
    let page = Rect {
        height: area.height - foot_height,
        ..area
    };
    if app.panes.is_some() {
        preferences::settings(app, frame, area, page, &look);
    } else if app.board.is_some() {
        diagrams::diagram(app, frame, area, page, &look);
    } else {
        columns(app, frame, area, page, &look);
    }
    foot(app, frame, row(area, usize::from(area.height) - 1));
    if app.picker.is_some() {
        // What a field can be is listed over the box that it is in.
        form::form(app, frame, area);
        picker::picker(app, frame, area);
    } else if app.form.is_some() {
        form::form(app, frame, area);
    } else if app.tag_sheet.is_some() {
        tagging::tag_sheet(app, frame, area);
    } else if app.mentions.is_some() {
        mentioning::mentions(app, frame, area);
    }
    if app.import_box().is_some() {
        importing::import(app, frame, area);
    }
    if app.help {
        help(app, frame, area);
    }
}

/// The sidebar, the list and the note.
fn columns(app: &mut App, frame: &mut Frame<'_>, area: Rect, page: Rect, look: &Look) {
    let columns = Columns::of(app, page);
    surfaces(frame, area, page, &columns, look);
    for (area, column) in [
        (columns.sidebar, Column::Sidebar),
        (columns.list, Column::List),
        (columns.note, Column::Note),
    ] {
        if let Some(area) = area {
            app.drew(area, Spot::Column(column));
        }
    }
    if let Some(column) = columns.sidebar {
        sidebar(app, frame, column, look);
    }
    if let Some(column) = columns.list {
        list(app, frame, column, look);
    }
    if let Some(column) = columns.note {
        note(app, frame, column, look);
    }
}

/// What is under the columns: a tone each for the sidebar and the list, and the sheet for
/// the note with a hairline at its edge. Where the tones cannot be told apart, lines do it.
fn surfaces(frame: &mut Frame<'_>, area: Rect, page: Rect, columns: &Columns, look: &Look) {
    let foot = usize::from(area.height) - 1;
    frame.buffer_mut().set_style(row(area, foot), look.sidebar);
    if !look.toned {
        rule(frame, row(area, foot - 1), look);
    }
    if let Some(sidebar) = columns.sidebar {
        // It goes on to the list, and stops short of the sheet.
        let more = u16::from(columns.list.is_some());
        let under = Rect {
            width: sidebar.width + more,
            ..sidebar
        };
        frame.buffer_mut().set_style(under, look.sidebar);
    }
    if let Some(list) = columns.list {
        frame.buffer_mut().set_style(list, look.list);
        if list.x > page.x && !look.toned {
            edge(frame, area, list.x - 1, false, look);
        }
    }
    if let Some(note) = columns.note {
        rule(frame, row(note, 1), look);
        if note.x > page.x {
            edge(frame, area, note.x - 1, true, look);
        }
    }
}

/// The line between two columns, joined to the rules it meets. `ruled` is whether what is
/// at its right has a rule under its top line.
fn edge(frame: &mut Frame<'_>, area: Rect, x: u16, ruled: bool, look: &Look) {
    let last = usize::from(area.height) - 2;
    for at in 0..=last {
        let mark = match at {
            1 if ruled => "├",
            at if at == last && !look.toned => "┴",
            _ => "│",
        };
        let cell = Rect {
            x,
            width: 1,
            ..row(area, at)
        };
        put(frame, cell, Line::styled(mark, look.rule));
    }
}

/// The line at the top of a column, inside its margins: what is in it, and something about
/// that at the right if there is room.
fn heading(frame: &mut Frame<'_>, column: Rect, name: Line<'_>, end: &str, look: &Look) {
    let line = inside(row(column, 0));
    let used = name.width();
    put(frame, line, name);
    if used + end.width() + 2 <= usize::from(line.width) {
        put(
            frame,
            line_end(line, end),
            Line::styled(end.to_owned(), look.muted),
        );
    }
}

/// `area` without a cell or two at either side.
fn inside(area: Rect) -> Rect {
    Rect {
        x: area.x + 2,
        width: area.width.saturating_sub(3),
        ..area
    }
}

/// The part of a column under its top two lines, and under a blank one if there is room.
fn body(column: Rect) -> Rect {
    let top = if column.height >= AIRY { 3 } else { 2 };
    Rect {
        y: column.y + top,
        height: column.height.saturating_sub(top),
        ..column
    }
}

/// Marks the row that is chosen, in the tint of what it is on. The column that has the keyboard has a bar at its edge.
fn choose(frame: &mut Frame<'_>, area: Rect, keyboard: bool, tint: Style, look: &Look) {
    frame.buffer_mut().set_style(area, tint);
    if keyboard {
        let cell = Rect { width: 1, ..area };
        put(frame, cell, Line::styled("▌", look.strong));
        frame.buffer_mut().set_style(cell, tint);
    }
}

/// How much of what is in a column is above and below, at its right-hand edge. `top` is the
/// first of its `lines` that is in view. Nothing, when all of them are.
fn thumb(frame: &mut Frame<'_>, area: Rect, top: usize, lines: usize, look: &Look) {
    let height = usize::from(area.height);
    if height == 0 || lines <= height || area.width < 2 {
        return;
    }
    let long = (height * height / lines).max(1);
    let from = top.min(lines - height) * (height - long) / (lines - height);
    for at in from..from + long {
        let cell = Rect {
            x: area.x + area.width - 1,
            width: 1,
            ..row(area, at)
        };
        put(frame, cell, Line::styled("▐", look.rule));
    }
}

fn put(frame: &mut Frame<'_>, area: Rect, line: Line<'_>) {
    frame.render_widget(Paragraph::new(line), area);
}

/// One line of an area, by its number from the top.
fn row(area: Rect, at: usize) -> Rect {
    let at = u16::try_from(at).unwrap_or(u16::MAX).min(area.height);
    Rect {
        y: area.y + at,
        height: u16::from(at < area.height),
        ..area
    }
}

fn say(frame: &mut Frame<'_>, area: Rect, text: &str, look: &Look) {
    put(
        frame,
        row(area, 0),
        Line::styled(text.to_owned(), look.muted),
    );
}

fn rule(frame: &mut Frame<'_>, area: Rect, look: &Look) {
    let line = "─".repeat(usize::from(area.width));
    put(frame, area, Line::styled(line, look.rule));
}

/// The most lines that something is said in.
const SAID_LINES: usize = 4;

/// Says something at the foot, whole. What is longer than a line takes more of them, over
/// the end of the page.
fn tell(frame: &mut Frame<'_>, line: Rect, text: &str, style: Style, look: &Look) {
    let mut lines = wrapped(&[(text.to_owned(), style)], usize::from(line.width));
    lines.truncate(SAID_LINES.min(usize::from(line.y)));
    let more = u16::try_from(lines.len().saturating_sub(1)).unwrap_or(0);
    let over = Rect {
        y: line.y - more,
        height: more + 1,
        ..line
    };
    if more > 0 {
        let across = frame.area();
        let whole = Rect {
            x: across.x,
            width: across.width,
            ..over
        };
        frame.render_widget(Clear, whole);
        frame.buffer_mut().set_style(whole, look.text);
        frame.buffer_mut().set_style(whole, look.sidebar);
        if !look.toned {
            let edge = Rect {
                y: whole.y - 1,
                height: 1,
                ..whole
            };
            rule(frame, edge, look);
        }
    }
    frame.render_widget(Paragraph::new(lines), over);
}

fn foot(app: &App, frame: &mut Frame<'_>, foot: Rect) {
    let line = Rect {
        x: foot.x + 2,
        width: foot.width - 4,
        ..foot
    };
    let look = &app.look;
    if let Some((to, input)) = &app.typing {
        let label = format!("{}  ", cut_to(&app.typing_label(to), 40));
        let hint = match to {
            To::Name => lang::terminal::rename_foot(),
            To::Folder { .. } => lang::terminal::make_foot(),
            To::Search { .. } => lang::terminal::keep_foot(),
            To::File(_) => lang::terminal::save_foot(),
            To::Path if input.text().is_empty() => lang::terminal::type_its_path_or_drop_it(),
            To::Path => lang::terminal::open_foot(),
            _ => lang::terminal::foot_of_a_box(),
        };
        let width = usize::from(line.width);
        // The keys are said while there is room to type beside them.
        let hint = if width > label.width() + hint.width() + 30 {
            hint
        } else {
            ""
        };
        let room = width.saturating_sub(label.width() + hint.width());
        let mut spans = vec![Span::styled(label, look.strong)];
        spans.extend(input.draw(room, look));
        put(frame, line, Line::from(spans));
        put(frame, line_end(line, hint), Line::styled(hint, look.muted));
        return;
    }
    if let Some(said) = &app.said {
        let style = if said.trouble {
            look.trouble
        } else {
            Style::new()
        };
        tell(frame, line, &clean(&said.text), style, look);
        return;
    }
    let (keys, always) = keys_of(app);
    let width = usize::from(line.width);
    // In a narrow window what can be done here is worth more than the first of these.
    let always = match always {
        [_, rest @ ..] if width < usize::from(ROOM_FOR_SIDEBAR) => rest,
        all => all,
    };
    let end = hints(always, look);
    let mut room = width.saturating_sub(end.width() + 3);
    // As many as fit whole, so that none is cut in two.
    let fit = keys.iter().take_while(|(key, what)| {
        let wide = key.width() + what.width() + 4;
        let fits = wide <= room + 3;
        room = room.saturating_sub(wide);
        fits
    });
    let fit = fit.count();
    put(frame, line, hints(&keys[..fit], look));
    let at = Rect {
        x: line.x + line.width - u16::try_from(end.width()).unwrap_or(0).min(line.width),
        ..line
    };
    let at = Rect {
        width: line.x + line.width - at.x,
        ..at
    };
    put(frame, at, end);
}

/// Keys with what they do, as the foot says them.
type Keys = &'static [(&'static str, &'static str)];

fn hints(keys: &[(&'static str, &'static str)], look: &Look) -> Line<'static> {
    let mut spans = Vec::new();
    for (key, what) in keys {
        if !spans.is_empty() {
            spans.push(Span::raw("   "));
        }
        spans.push(Span::styled(*key, look.strong));
        spans.push(Span::styled(format!(" {what}"), look.muted));
    }
    Line::from(spans)
}

/// The keys of a calendar: at a day, or at something on one.
/// The keys on the map of the Explore page, and beside it.
fn keys_of_map(app: &App) -> Keys {
    if app.explore_keys() == Some(true) {
        return const {
            &[
                ("↑ ↓", lang::terminal::choose()),
                ("↩", lang::terminal::follow()),
                (".", lang::terminal::menu()),
                ("esc", lang::terminal::to_the_map()),
            ]
        };
    }
    if app.explore.on.chosen.is_some() {
        return const {
            &[
                ("↩", lang::terminal::open()),
                ("← ↑ ↓ →", lang::terminal::another_note()),
                ("tab", lang::terminal::what_it_is_linked_to()),
                ("= - 0", lang::terminal::zoom()),
                (".", lang::terminal::menu()),
                ("esc", lang::terminal::every_note()),
            ]
        };
    }
    const {
        &[
            ("← ↑ ↓ →", lang::terminal::another_note()),
            ("↩", lang::terminal::choose()),
            ("tab", lang::terminal::the_most_linked()),
            ("= - 0", lang::terminal::zoom()),
            ("f", lang::terminal::one_folder()),
            ("esc", lang::terminal::the_whole_map()),
        ]
    }
}

fn keys_of_calendar(app: &App, kind: Which) -> Keys {
    let by_week = match kind {
        Which::Days => app.settings.days_by_week,
        Which::Todos => app.settings.todos_by_week,
    };
    let at = app.calendar_at();
    let is_todo = at.is_some_and(|at| !matches!(at, At::Day(_) | At::More(_)));
    match (kind, is_todo, by_week) {
        (Which::Todos, true, _) => {
            const {
                &[
                    ("↩", lang::terminal::read()),
                    ("space", lang::terminal::tick()),
                    ("d", lang::terminal::day()),
                    (".", lang::terminal::menu()),
                    ("tab", lang::terminal::next()),
                    ("esc", lang::terminal::back()),
                ]
            }
        }
        (Which::Todos, false, true) => {
            const {
                &[
                    ("↩", lang::terminal::add()),
                    ("tab", lang::terminal::next()),
                    ("[ ]", lang::terminal::earlier_later()),
                    ("g", lang::terminal::today_word()),
                    ("w", lang::terminal::by_month()),
                    ("f", lang::terminal::filter_them()),
                    ("c", lang::terminal::completed()),
                    ("D", lang::terminal::as_a_board()),
                ]
            }
        }
        (Which::Todos, false, false) => {
            const {
                &[
                    ("↩", lang::terminal::add()),
                    ("tab", lang::terminal::next()),
                    ("[ ]", lang::terminal::earlier_later()),
                    ("g", lang::terminal::today_word()),
                    ("w", lang::terminal::by_week()),
                    ("f", lang::terminal::filter_them()),
                    ("c", lang::terminal::completed()),
                    ("D", lang::terminal::as_a_board()),
                ]
            }
        }
        (Which::Days, _, true) => {
            const {
                &[
                    ("↩", lang::terminal::read()),
                    ("tab", lang::terminal::next()),
                    ("[ ]", lang::terminal::earlier_later()),
                    ("g", lang::terminal::today_word()),
                    ("w", lang::terminal::by_month()),
                    ("esc", lang::terminal::back()),
                ]
            }
        }
        (Which::Days, _, false) => {
            const {
                &[
                    ("↩", lang::terminal::read()),
                    ("tab", lang::terminal::next()),
                    ("[ ]", lang::terminal::earlier_later()),
                    ("g", lang::terminal::today_word()),
                    ("w", lang::terminal::by_week()),
                    ("esc", lang::terminal::back()),
                ]
            }
        }
    }
}

/// The keys that do something where the keyboard is, and those that do wherever it is, which
/// are at the right.
fn keys_of(app: &App) -> (Keys, Keys) {
    if let Some(import) = app.import_box() {
        return (importing::keys_of(import), &[]);
    }
    if app.picker.is_some() {
        return (
            const {
                &[
                    ("↩", lang::terminal::choose()),
                    ("↑ ↓", lang::terminal::move_it()),
                    ("esc", lang::terminal::close()),
                ]
            },
            &[],
        );
    }
    let field = |form: &'_ Form| match form.fields.get(form.at).map(|field| &field.holds) {
        Some(Holds::Text { breaks, .. }) => Some(*breaks),
        _ => None,
    };
    if let Some(breaks) = app.form.as_ref().and_then(field) {
        let is_alone = app.form.as_ref().is_some_and(|form| form.fields.len() == 1);
        return if is_alone && breaks {
            (
                const {
                    &[
                        ("⌃J", lang::terminal::new_line()),
                        ("↩", lang::terminal::save()),
                        ("esc", lang::terminal::close()),
                    ]
                },
                &[],
            )
        } else if breaks {
            (
                const {
                    &[
                        ("↑ ↓", lang::terminal::move_it()),
                        ("⌃J", lang::terminal::new_line()),
                        ("↩", lang::terminal::save()),
                        ("esc", lang::terminal::close()),
                    ]
                },
                &[],
            )
        } else {
            (
                const {
                    &[
                        ("↑ ↓", lang::terminal::move_it()),
                        ("↩", lang::terminal::save()),
                        ("esc", lang::terminal::close()),
                    ]
                },
                &[],
            )
        };
    }
    if app.form.is_some() {
        return (
            const {
                &[
                    ("↑ ↓", lang::terminal::move_it()),
                    ("← →", lang::terminal::change_it()),
                    ("space", lang::terminal::choose()),
                    ("↩", lang::terminal::save()),
                    ("esc", lang::terminal::close()),
                ]
            },
            &[],
        );
    }
    if app.typing.is_none()
        && let Some(board) = &app.board
        && board.view != View::Source
    {
        return (diagrams::keys_of(board), &[]);
    }
    if app.tag_sheet.is_some() {
        return (
            const {
                &[
                    ("↑ ↓", lang::terminal::move_it()),
                    ("esc", lang::terminal::close()),
                ]
            },
            &[],
        );
    }
    if app.mentions.is_some() {
        return (
            const {
                &[
                    ("↑ ↓", lang::terminal::move_it()),
                    ("space", lang::terminal::tick()),
                    ("esc", lang::terminal::close()),
                ]
            },
            &[],
        );
    }
    if let Some(finding) = &app.finding {
        return if finding.in_with {
            (
                const {
                    &[
                        ("↩", lang::terminal::replace()),
                        ("⌃R", lang::terminal::replace_all()),
                        ("tab", lang::terminal::back()),
                        ("esc", lang::terminal::close()),
                    ]
                },
                &[],
            )
        } else {
            (
                const {
                    &[
                        ("↩", lang::terminal::next()),
                        ("↑", lang::terminal::previous()),
                        ("tab", lang::terminal::replace()),
                        ("esc", lang::terminal::close()),
                    ]
                },
                &[],
            )
        };
    }
    if let Some(panes) = &app.panes {
        const ALWAYS: Keys = &[
            ("?", lang::terminal::keys()),
            ("q", lang::terminal::quit_word()),
        ];
        let is_typed = panes.typing.is_some();
        let always = if is_typed { &[] } else { ALWAYS };
        return (preferences::keys_of(app, panes), always);
    }
    if let Some(keys) = info::keys_of(app) {
        return (keys, &[]);
    }
    if let Some(editor) = &app.editor {
        return if editor.is_stuck() {
            (
                const {
                    &[
                        ("esc", lang::terminal::try_to_save_again()),
                        ("⌃C", lang::terminal::close_without_saving()),
                    ]
                },
                &[],
            )
        } else if editor.over.sizing.is_some() {
            (
                const {
                    &[
                        ("↩", lang::terminal::add_the_table()),
                        ("← →", lang::terminal::columns()),
                        ("↑ ↓", lang::terminal::rows()),
                        ("esc", lang::terminal::close()),
                    ]
                },
                &[],
            )
        } else if editor.over.offered.is_some() {
            (
                const {
                    &[
                        ("↩", lang::terminal::choose()),
                        ("↑ ↓", lang::terminal::move_it()),
                        ("esc", lang::terminal::close()),
                    ]
                },
                &[],
            )
        } else if let Some(asking) = &editor.over.asking {
            if asking.what == (Asked::Link { is_link: true }) && asking.input.is_empty() {
                (
                    const {
                        &[
                            ("↩", lang::terminal::remove_the_link()),
                            ("esc", lang::terminal::leave_it()),
                        ]
                    },
                    &[],
                )
            } else if asking.waiting {
                (const { &[("esc", lang::terminal::leave_it())] }, &[])
            } else if matches!(asking.what, Asked::Image | Asked::File) {
                (
                    const {
                        &[
                            ("↩", lang::terminal::add()),
                            ("esc", lang::terminal::leave_it()),
                        ]
                    },
                    &[],
                )
            } else {
                (
                    const {
                        &[
                            ("↩", lang::terminal::link()),
                            ("esc", lang::terminal::leave_it()),
                        ]
                    },
                    &[],
                )
            }
        } else if app.board.is_some() {
            (diagrams::IN_SOURCE, &[])
        } else if editor.is_formatting() {
            (
                const {
                    &[
                        ("esc", lang::terminal::close_the_bar()),
                        ("*", lang::terminal::bold()),
                        ("_", lang::terminal::italic()),
                        ("~", lang::terminal::strike()),
                        ("=", lang::terminal::highlight()),
                        ("`", lang::terminal::code()),
                        ("[", lang::terminal::link()),
                        ("#", lang::terminal::heading()),
                        ("+", lang::terminal::bullets()),
                        (".", lang::terminal::numbers()),
                        ("-", lang::terminal::todo()),
                        (">", lang::terminal::quotation()),
                    ]
                },
                &[],
            )
        } else if editor.is_on_empty_line() {
            (
                const {
                    &[
                        ("esc", lang::terminal::save_and_close()),
                        ("/", lang::terminal::what_can_go_here()),
                        ("⌃S", lang::terminal::save()),
                        ("⌃Z", lang::terminal::undo()),
                        ("⌃Y", lang::terminal::redo()),
                        ("⌃F", lang::terminal::find()),
                        ("⌃O", lang::terminal::menu()),
                    ]
                },
                &[],
            )
        } else {
            (
                const {
                    &[
                        ("esc", lang::terminal::save_and_close()),
                        ("⌃S", lang::terminal::save()),
                        ("⌃Z", lang::terminal::undo()),
                        ("⌃Y", lang::terminal::redo()),
                        ("⌃C ⌃X ⌃V", lang::terminal::copy_cut_paste_phrase()),
                        ("⌃F", lang::terminal::find()),
                        ("⌃O", lang::terminal::menu()),
                    ]
                },
                &[],
            )
        };
    }
    if app.searching {
        return (
            const {
                &[
                    ("↩", lang::terminal::to_the_list()),
                    ("↑ ↓", lang::terminal::choose()),
                    ("⌃S", lang::terminal::keep()),
                    ("esc", lang::terminal::clear()),
                ]
            },
            &[],
        );
    }
    if app.is_marking() {
        return if app.is_in_passage() {
            (
                const {
                    &[
                        ("← → ↑ ↓", lang::terminal::move_it()),
                        ("space", lang::terminal::select()),
                        ("↩", lang::terminal::remove_the_highlight()),
                        ("esc", lang::terminal::close()),
                    ]
                },
                &[],
            )
        } else {
            (
                const {
                    &[
                        ("← → ↑ ↓", lang::terminal::move_it()),
                        ("space", lang::terminal::select()),
                        ("↩", lang::terminal::highlight()),
                        ("esc", lang::terminal::close()),
                    ]
                },
                &[],
            )
        };
    }
    let on = match app.column {
        Column::Note => app.chosen_mark().map(|mark| &mark.goes),
        Column::Sidebar | Column::List => None,
    };
    let keys: Keys = match (app.column, &app.place) {
        _ if app.explore_keys().is_some() => keys_of_map(app),
        _ if app.lanes_have_keys() => {
            const {
                &[
                    ("↩", lang::terminal::read()),
                    ("space", lang::terminal::tick()),
                    ("< >", lang::terminal::move_it()),
                    ("t", lang::terminal::add()),
                    ("f", lang::terminal::filter_them()),
                    ("c", lang::terminal::completed()),
                    ("D", lang::terminal::as_a_list()),
                    (".", lang::terminal::menu()),
                ]
            }
        }
        _ if app.note_board_has_keys() => {
            const {
                &[
                    ("↩", lang::terminal::read()),
                    ("< >", lang::terminal::move_it()),
                    ("x", lang::terminal::select()),
                    ("n", lang::terminal::new()),
                    ("+", lang::terminal::column()),
                    ("B", lang::terminal::as_a_list()),
                    (".", lang::terminal::menu()),
                ]
            }
        }
        _ if app.calendar_has_keys().is_some() => {
            let kind = app.calendar_has_keys();
            kind.map_or(&[], |kind| keys_of_calendar(app, kind))
        }
        (Column::Note, _) if matches!(on, Some(Goes::Box(_))) => {
            const {
                &[
                    ("space", lang::terminal::tick()),
                    ("d", lang::terminal::day()),
                    ("tab", lang::terminal::next()),
                    ("esc", lang::terminal::back()),
                ]
            }
        }
        (Column::Note, _) if matches!(on, Some(Goes::Heading(_))) => {
            const {
                &[
                    ("space", lang::terminal::fold_or_open()),
                    ("tab", lang::terminal::next()),
                    ("esc", lang::terminal::back()),
                ]
            }
        }
        (Column::Note, _) if matches!(on, Some(Goes::Code(_))) => {
            const {
                &[
                    ("↩", lang::terminal::copy()),
                    ("tab", lang::terminal::next()),
                    ("esc", lang::terminal::back()),
                ]
            }
        }
        (Column::Note, _) if matches!(on, Some(Goes::Diagram(_))) => {
            const {
                &[
                    ("↩", lang::terminal::open()),
                    ("tab", lang::terminal::next()),
                    ("esc", lang::terminal::back()),
                ]
            }
        }
        (Column::Note, _) if matches!(on, Some(Goes::Image(_))) => {
            const {
                &[
                    ("↩", lang::terminal::save()),
                    ("tab", lang::terminal::next()),
                    ("esc", lang::terminal::back()),
                ]
            }
        }
        (Column::Note, _) if app.chosen_page().is_some() => {
            const {
                &[
                    ("↩", lang::terminal::follow()),
                    ("u", lang::terminal::save_in_links()),
                    ("tab", lang::terminal::next()),
                    ("L", lang::terminal::links_here()),
                    ("esc", lang::terminal::back()),
                ]
            }
        }
        (Column::Note, _) if on.is_some() => {
            const {
                &[
                    ("↩", lang::terminal::follow()),
                    ("tab", lang::terminal::next()),
                    ("L", lang::terminal::links_here()),
                    ("esc", lang::terminal::back()),
                ]
            }
        }
        (Column::List, _) if app.has_selected() => {
            const {
                &[
                    ("x", lang::terminal::select()),
                    ("⇧ ↑ ↓", lang::terminal::more()),
                    (".", lang::terminal::menu()),
                    ("#", lang::terminal::tags_word()),
                    ("⌫", lang::terminal::to_the_trash()),
                    ("esc", lang::terminal::one_note()),
                ]
            }
        }
        (Column::List, _) if app.unchosen => {
            const {
                &[
                    ("↑ ↓", lang::terminal::choose()),
                    ("/", lang::terminal::search()),
                    ("n", lang::terminal::new()),
                    ("N", lang::terminal::from_a_template()),
                ]
            }
        }
        (Column::Sidebar, Place::Trash) => {
            const {
                &[
                    ("→", lang::terminal::list()),
                    (".", lang::terminal::menu()),
                    ("/", lang::terminal::search()),
                ]
            }
        }
        (Column::Sidebar, Place::Search(_)) => {
            const {
                &[
                    ("→", lang::terminal::list()),
                    (".", lang::terminal::menu()),
                    ("r", lang::terminal::rename()),
                    ("/", lang::terminal::search()),
                ]
            }
        }
        (Column::Sidebar, Place::Tag(_) | Place::Folder(_) | Place::Collection(_)) => {
            const {
                &[
                    ("→", lang::terminal::list()),
                    ("space", lang::terminal::open()),
                    (".", lang::terminal::menu()),
                    ("r", lang::terminal::rename()),
                    ("/", lang::terminal::search()),
                ]
            }
        }
        (Column::List, Place::Trash) => {
            const { &[(".", lang::terminal::menu()), ("↩", lang::terminal::read())] }
        }
        (Column::Note, Place::Trash) => {
            const {
                &[
                    (".", lang::terminal::menu()),
                    ("esc", lang::terminal::back()),
                ]
            }
        }
        (Column::Sidebar, _) => {
            const {
                &[
                    ("→", lang::terminal::list()),
                    ("space", lang::terminal::open()),
                    ("/", lang::terminal::search()),
                    ("a", lang::terminal::add()),
                    ("t", lang::terminal::todo()),
                ]
            }
        }
        (Column::List, Place::Todo) => {
            const {
                &[
                    ("space", lang::terminal::tick()),
                    ("d", lang::terminal::day()),
                    ("t", lang::terminal::add()),
                    ("↩", lang::terminal::read()),
                    ("c", lang::terminal::completed()),
                    ("f", lang::terminal::filter_them()),
                    ("D", lang::terminal::calendar()),
                    (".", lang::terminal::menu()),
                ]
            }
        }
        (
            Column::List,
            Place::Links | Place::Collection(_) | Place::Unsorted | Place::DeadLinks,
        ) => {
            const {
                &[
                    ("↩", lang::terminal::read()),
                    ("o", lang::terminal::open_in_the_browser()),
                    ("i", lang::terminal::details()),
                    ("u", lang::terminal::save_one()),
                    (".", lang::terminal::menu()),
                    ("/", lang::terminal::search()),
                ]
            }
        }
        (Column::List, Place::LinksTo(_)) => {
            const {
                &[
                    ("↩", lang::terminal::read()),
                    ("esc", lang::terminal::back()),
                ]
            }
        }
        (Column::List, _) if app.empty_days().is_some() => {
            const {
                &[
                    ("↩", lang::terminal::read()),
                    ("/", lang::terminal::search()),
                    ("n", lang::terminal::new()),
                    ("e", lang::terminal::edit()),
                    ("c", lang::terminal::empty_days()),
                    (".", lang::terminal::menu()),
                    ("o", lang::terminal::open_in_russ_md()),
                ]
            }
        }
        (Column::List, _) if app.days_in_all_notes().is_some() => {
            const {
                &[
                    ("↩", lang::terminal::read()),
                    ("/", lang::terminal::search()),
                    ("n", lang::terminal::new()),
                    ("e", lang::terminal::edit()),
                    ("c", lang::terminal::days_word()),
                    (".", lang::terminal::menu()),
                    ("r", lang::terminal::rename()),
                    ("o", lang::terminal::open_in_russ_md()),
                ]
            }
        }
        (Column::List, _) => {
            const {
                &[
                    ("↩", lang::terminal::read()),
                    ("/", lang::terminal::search()),
                    ("n", lang::terminal::new()),
                    ("e", lang::terminal::edit()),
                    (".", lang::terminal::menu()),
                    ("r", lang::terminal::rename()),
                    ("o", lang::terminal::open_in_russ_md()),
                ]
            }
        }
        (Column::Note, _) if app.is_on_link() => {
            const {
                &[
                    ("esc", lang::terminal::back()),
                    ("space", lang::terminal::read_on()),
                    ("e", lang::terminal::to_its_text()),
                    ("=", lang::terminal::highlight()),
                    ("i", lang::terminal::details()),
                    ("o", lang::terminal::open_in_the_browser()),
                    (".", lang::terminal::menu()),
                ]
            }
        }
        (Column::Note, _) if app.empty_day.is_some() => {
            const {
                &[
                    ("↩", lang::terminal::start_this_days_note()),
                    ("[ ]", lang::terminal::days()),
                    ("esc", lang::terminal::calendar()),
                ]
            }
        }
        (Column::Note, Place::Today) if !app.is_visiting() => {
            const {
                &[
                    ("a", lang::terminal::add()),
                    ("t", lang::terminal::todo()),
                    ("[ ]", lang::terminal::days()),
                    ("tab", lang::terminal::links()),
                    ("e", lang::terminal::edit()),
                    ("esc", lang::terminal::calendar()),
                ]
            }
        }
        (Column::Note, _) if app.is_on_ready_made() => {
            const {
                &[
                    ("esc", lang::terminal::back()),
                    ("space", lang::terminal::read_on()),
                    ("e", lang::terminal::edit()),
                ]
            }
        }
        (Column::Note, _) => {
            const {
                &[
                    ("esc", lang::terminal::back()),
                    ("space", lang::terminal::read_on()),
                    ("tab", lang::terminal::links()),
                    ("e", lang::terminal::edit()),
                    ("o", lang::terminal::open()),
                ]
            }
        }
    };
    (
        keys,
        const {
            &[
                (":", lang::terminal::commands()),
                ("?", lang::terminal::keys()),
                ("q", lang::terminal::quit_word()),
            ]
        },
    )
}

fn line_end(line: Rect, text: &str) -> Rect {
    let width = u16::try_from(text.width()).unwrap_or(0).min(line.width);
    Rect {
        x: line.x + line.width - width,
        width,
        ..line
    }
}

/// How wide a note's column is in `area`, clear of the mark at its edge that says how much
/// of the note is in view.
fn width_of(area: Rect) -> usize {
    usize::from(area.width).saturating_sub(2).min(COLUMN)
}

/// Draws the lines of a note from `scroll` on, and gives back how far down that can be.
fn page_of(
    frame: &mut Frame<'_>,
    area: Rect,
    lines: &[Drawn],
    scroll: usize,
    marked: &dyn Fn(usize, &Drawn) -> Vec<Marked>,
    look: &Look,
) -> usize {
    let height = usize::from(area.height);
    let scroll = scroll.min(lines.len().saturating_sub(height));
    for (at, drawn) in lines.iter().skip(scroll).take(height).enumerate() {
        put(
            frame,
            row(area, at),
            with_marks(&drawn.line, &marked(scroll + at, drawn)),
        );
    }
    thumb(frame, area, scroll, lines.len(), look);
    scroll
}

/// The words a search looks for, as the page marks them.
fn sought(typed: &str) -> Vec<String> {
    typed
        .split(['"', ' '])
        .filter(|word| !word.is_empty() && !word.starts_with('#'))
        .map(str::to_ascii_lowercase)
        .collect()
}

/// What is over and what is under anything else that is marked on a line.
type OverAndUnder = (Vec<Marked>, Vec<Marked>);

/// On each line in view of a saved page, the words that are being chosen and those that are
/// highlighted.
fn passages_in(app: &App, scroll: usize, page: Rect, look: &Look) -> Vec<OverAndUnder> {
    let styled = |parts: Vec<std::ops::Range<usize>>, style: Style| {
        parts.into_iter().map(move |part| (part, style))
    };
    let on = |line: usize| {
        let (chosen, caret) = app.chosen_on(line);
        let over = styled(caret, look.caret).chain(styled(chosen, look.chosen));
        let marks = app.page_text().map(|text| text.marked_on(line));
        let under = styled(marks.unwrap_or_default(), look.highlight);
        (over.collect(), under.collect())
    };
    (scroll..scroll + usize::from(page.height))
        .map(on)
        .collect()
}

/// Some bytes of a line, and what they are marked with.
type Marked = (std::ops::Range<usize>, Style);

/// Each of the words where it is on a line.
fn words_on(line: &Line<'static>, words: &[String], look: &Look) -> Vec<Marked> {
    if words.is_empty() {
        return Vec::new();
    }
    // Lower case for the letters of ASCII alone, which leaves every position as it was.
    let text = line.to_string().to_ascii_lowercase();
    let on = |word: &String| {
        let places = text.match_indices(word.as_str());
        let marked = places.map(|(at, found)| (at..at + found.len(), look.found));
        marked.collect::<Vec<_>>()
    };
    words.iter().flat_map(on).collect()
}

/// What the bar has found, where it is on a line of the page.
fn found_on(drawn: &Drawn, finding: &Finding, look: &Look) -> Vec<Marked> {
    let Some(from) = drawn.comes_from() else {
        return Vec::new();
    };
    let first = finding
        .matches
        .partition_point(|place| place.end <= from.start);
    let on = |(_, place): &(usize, &std::ops::Range<usize>)| place.start < from.end;
    let places = (first..).zip(&finding.matches[first..]).take_while(on);
    let marked = |(nth, place)| {
        let style = if finding.current == Some(nth) {
            look.found
        } else {
            look.also_found
        };
        let parts = drawn.shows(place).into_iter();
        parts.map(move |part| (part, style)).collect::<Vec<_>>()
    };
    places.flat_map(marked).collect()
}

/// A line with some of it marked.
fn with_marks(line: &Line<'static>, marked: &[Marked]) -> Line<'static> {
    if marked.is_empty() {
        return line.clone();
    }
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut offset = 0;
    for span in &line.spans {
        for (at, character) in span.content.char_indices() {
            let place = offset + at;
            let on = marked.iter().find(|(range, _)| range.contains(&place));
            let style = on.map_or(span.style, |(_, mark)| span.style.patch(*mark));
            match spans.last_mut() {
                Some(last) if last.style == style => last.content.to_mut().push(character),
                _ => spans.push(Span::styled(character.to_string(), style)),
            }
        }
        offset += span.content.len();
    }
    Line::from(spans)
}

fn not_here(app: &App, rel: &std::path::Path) -> String {
    if let Some(binned) = app.binned(rel).filter(|binned| binned.entry.folder) {
        return lang::trash::put_it_back_to_see_them(app.notes_in(binned));
    }
    if let Some(day) = app.empty_day {
        return lang::calendar::no_note_for(dates::long_date(day));
    }
    let said = match app.listed(rel) {
        Some(note) if note.cloud => lang::terminal::this_note_has_not_been_downloaded(),
        Some(_) => lang::terminal::this_note_could_not_be_read(),
        None => lang::terminal::nothing_is_written_here_yet_press(),
    };
    said.to_owned()
}

fn sidebar(app: &mut App, frame: &mut Frame<'_>, column: Rect, look: &Look) {
    heading(
        frame,
        column,
        Line::styled(lang::terminal::russ_md(), look.strong),
        "",
        look,
    );
    let mut rows = app.side();
    // The Trash is at the foot of the column, wherever the rest has been scrolled to, as it
    // is in the app. The blank line that is over it in the list of rows is there always.
    let trash = rows.pop();
    rows.pop();
    // Nothing is under its name but what is in it, so there is always a blank line there.
    let area = Rect {
        y: column.y + 2,
        height: column.height.saturating_sub(4),
        ..column
    };
    let height = usize::from(area.height);
    let on = |row: &Side| matches!(row, Side::Place { place, .. } if *place == app.place);
    let chosen = rows.iter().position(on);
    app.side_top = match chosen {
        Some(chosen) if !app.side_loose => kept_in_view(app.side_top, chosen, height, rows.len()),
        _ => app.side_top.min(rows.len().saturating_sub(height)),
    };
    for (at, listed) in rows.iter().enumerate().skip(app.side_top).take(height) {
        let place = row(area, at - app.side_top);
        side_row(app, frame, place, listed, chosen == Some(at), look);
    }
    thumb(frame, area, app.side_top, rows.len(), look);
    if let Some(trash) = trash {
        let foot = row(column, usize::from(column.height) - 1);
        side_row(app, frame, foot, &trash, app.place == Place::Trash, look);
    }
}

fn side_row(
    app: &mut App,
    frame: &mut Frame<'_>,
    place: Rect,
    listed: &Side,
    is_chosen: bool,
    look: &Look,
) {
    let (to, name, depth, count, open) = match listed {
        Side::Gap => return,
        Side::Heading(name) => {
            put(frame, inside(place), Line::styled(*name, look.label));
            return;
        }
        Side::Place {
            place,
            name,
            depth,
            count,
            open,
        } => (place, name, *depth, *count, *open),
    };
    let style = if is_chosen { look.strong } else { Style::new() };
    let line = inside(place);
    let end = count.map(|count| count.to_string()).unwrap_or_default();
    let before = "  ".repeat(depth);
    let (mark, tint) = mark_of(app, to, open);
    // A row that is always there keeps its icon, and has the arrow after its name.
    let after = match open {
        Some(open) if to.row().is_some() => {
            if open {
                " ▾"
            } else {
                " ▸"
            }
        }
        _ => "",
    };
    let used = before.width() + mark.width() + after.width() + end.width() + 1;
    let room = usize::from(line.width).saturating_sub(used);
    let name = cut_to(&clean(name), room);
    let arrow = before.width() + mark.width() + name.width();
    let written = Line::from(vec![
        Span::raw(before),
        Span::styled(mark, tint),
        Span::styled(name, style),
        Span::styled(after, look.muted),
    ]);
    put(frame, line, written);
    put(frame, line_end(line, &end), Line::styled(end, look.muted));
    if is_chosen {
        let keyboard = app.column == Column::Sidebar;
        choose(frame, place, keyboard, look.chosen_place, look);
    }
    app.drew(place, Spot::Place(to.clone()));
    if open.is_some() {
        let before = if after.is_empty() { depth * 2 } else { arrow };
        let before = u16::try_from(before).unwrap_or(0).min(line.width);
        let mark = Rect {
            x: line.x + before,
            width: 2.min(line.width - before),
            ..line
        };
        app.drew(mark, Spot::Opens(to.clone()));
    }
}

/// The two cells before a place in the sidebar, and their colour: for the fixed rows
/// the app's own or the one chosen for it there (the design document, section 7.1), and for a
/// folder the user's if it has one.
/// One that holds others has the arrow that opens it there.
fn mark_of(app: &App, place: &Place, open: Option<bool>) -> (&'static str, Style) {
    let look = &app.look;
    let arrow = open.map(|open| if open { "▾ " } else { "▸ " });
    match place {
        Place::Today => ("● ", look.row(SidebarRow::Today)),
        Place::All => ("≡ ", look.row(SidebarRow::AllNotes)),
        Place::Todo => ("✓ ", look.row(SidebarRow::Todo)),
        Place::Links => ("↗ ", look.row(SidebarRow::Links)),
        Place::Folder(folder) if folder == std::path::Path::new(INBOX_FOLDER) => {
            ("↓ ", look.row(SidebarRow::Inbox))
        }
        Place::Explore => ("∴ ", look.row(SidebarRow::Explore)),
        Place::Unsorted => ("■ ", look.muted),
        Place::DeadLinks => ("■ ", look.overdue),
        Place::Folder(folder) | Place::Collection(folder) => {
            let colour = app.folder_colour(folder);
            let style = colour.map_or(look.accent, |colour| look.ink(colour));
            (arrow.unwrap_or("■ "), style)
        }
        Place::Search(_) => ("/ ", look.muted),
        Place::Tag(_) | Place::LinksTo(_) => (arrow.unwrap_or("  "), look.muted),
        Place::Trash => ("⌫ ", look.muted),
    }
}

/// The end of a text, in no more than `width` cells, with `…` for what is before it.
fn cut_start(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.to_owned();
    }
    let mut room = width.saturating_sub(1);
    let mut from = text.len();
    for (at, character) in text.char_indices().rev() {
        let wide = character.width().unwrap_or(0);
        if wide > room {
            break;
        }
        room -= wide;
        from = at;
    }
    if width == 0 {
        String::new()
    } else {
        format!("…{}", &text[from..])
    }
}

/// Spans in no more than `width` cells, with `…` for what is left out.
fn cut_spans(spans: Vec<Span<'static>>, width: usize) -> Line<'static> {
    let mut line = Line::from(spans);
    if line.width() <= width {
        return line;
    }
    let mut room = width;
    let mut fits = 0;
    for span in &mut line.spans {
        fits += 1;
        if span.width() >= room {
            // One cell of it is for the mark, though the text itself may just have fitted.
            let mut short = cut_to(&span.content, room.saturating_sub(1));
            if !short.ends_with('…') {
                short.push('…');
            }
            span.content = short.into();
            break;
        }
        room -= span.width();
    }
    line.spans.truncate(fits);
    line
}

/// Pieces of text, each in its style, in lines of no more than `width` cells that are broken
/// between words. A word that is longer than a line goes on in the next.
fn wrapped(pieces: &[(String, Style)], width: usize) -> Vec<Line<'static>> {
    let width = width.max(1);
    let letters: Vec<(char, Style)> = pieces
        .iter()
        .flat_map(|(text, style)| text.chars().map(|letter| (letter, *style)))
        .collect();
    let wide = |letter: char| letter.width().unwrap_or(0);
    let mut lines = Vec::new();
    let mut from = 0;
    while from < letters.len() {
        let (mut used, mut to, mut gap) = (0, from, None);
        while let Some((letter, _)) = letters.get(to)
            && used + wide(*letter) <= width
        {
            used += wide(*letter);
            if *letter == ' ' {
                gap = Some(to);
            }
            to += 1;
        }
        // One that is wider than the line has it to itself.
        to = to.max(from + 1);
        let next = match (letters.get(to), gap) {
            (None, _) => to,
            (Some((' ', _)), _) => to + 1,
            (Some(_), Some(gap)) if gap > from => {
                to = gap;
                gap + 1
            }
            _ => to,
        };
        let mut spans: Vec<Span<'static>> = Vec::new();
        for (letter, style) in &letters[from..to] {
            match spans.last_mut() {
                Some(span) if span.style == *style => span.content.to_mut().push(*letter),
                _ => spans.push(Span::styled(letter.to_string(), *style)),
            }
        }
        lines.push(Line::from(spans));
        from = next;
    }
    lines
}

/// `text` in no more than `width` cells, with `…` for what is left out.
fn cut_to(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.to_owned();
    }
    let mut short = String::new();
    for character in text.chars() {
        if short.width() + character.to_string().width() + 1 > width {
            break;
        }
        short.push(character);
    }
    short + "…"
}

fn list(app: &mut App, frame: &mut Frame<'_>, column: Rect, look: &Look) {
    let area = under_description(app, frame, body(column), look);
    app.list_height = usize::from(area.height);
    let checked = app.check_said().filter(|_| app.place.links().is_some());
    let count = if let Some(said) = checked {
        said
    } else if app.place == Place::Todo {
        match app.open_in_scope() {
            (0, _) => String::new(),
            (open, in_notes) => lang::terminal::to_do_in(lang::common::notes(in_notes), open),
        }
    } else if app.has_selected() {
        lang::notes::notes_selected(app.all_selected().len())
    } else {
        let counted: lang::Counted = match app.place {
            _ if app.place.links().is_some() => lang::common::links,
            Place::Trash => lang::terminal::items,
            _ => lang::common::notes,
        };
        let count = counted(app.matched);
        if app.instead.is_empty() {
            count
        } else {
            lang::terminal::found_for(&count, app.instead.join(", "))
        }
    };
    let mut name = Line::from(Span::styled(clean(&app.place_name()), look.strong));
    // Its order is chosen in a menu under its name, as in the app.
    if app.can_order() {
        let room = usize::from(inside(column).width).saturating_sub(2);
        name = cut_spans(name.spans, room);
        name.push_span(Span::styled(" ▾", look.muted));
        let line = inside(row(column, 0));
        let wide = u16::try_from(name.width()).unwrap_or(line.width);
        let area = Rect {
            width: wide.min(line.width),
            ..line
        };
        app.drew(area, Spot::ListName);
    }
    // Which todos are listed is chosen in the same place.
    if app.place == Place::Todo {
        let line = inside(row(column, 0));
        let room = usize::from(line.width).saturating_sub(name.width() + 4);
        let scope = cut_to(&clean(&app.todo_scope_name()), room);
        name.push_span(Span::styled(format!("  {scope} ▾"), look.muted));
        let wide = u16::try_from(name.width()).unwrap_or(line.width);
        let area = Rect {
            width: wide.min(line.width),
            ..line
        };
        app.drew(area, Spot::Do(Do::FilterTodos));
    }
    heading(frame, column, name, &count, look);
    // The Trash is not searched, as it is not in the app.
    if app.place != Place::Trash {
        field(app, frame, row(column, 1), look);
    }
    if app.found.is_none() {
        say(
            frame,
            inside(area),
            lang::terminal::reading_your_notes(),
            look,
        );
    } else if app.place != Place::Todo {
        hits(app, frame, area, look);
    } else if app.rows.is_empty() {
        say(frame, inside(area), lang::todos::everything_is_done(), look);
    } else {
        todo(app, frame, area, look);
    }
}

/// What the folder on show is for, in three lines at most, and the room there is under it.
fn under_description(app: &App, frame: &mut Frame<'_>, area: Rect, look: &Look) -> Rect {
    const MOST: usize = 3;
    let Some(said) = app.description().filter(|_| area.height > 9) else {
        return area;
    };
    let line = inside(area);
    let room = usize::from(line.width);
    let mut lines = wrapped(&[(clean(said), look.secondary)], room);
    if lines.len() > MOST {
        lines.truncate(MOST);
        if let Some(last) = lines.pop() {
            let mut spans = last.spans;
            spans.push(Span::styled(" …", look.secondary));
            lines.push(cut_spans(spans, room));
        }
    }
    let used = u16::try_from(lines.len() + 1).unwrap_or(0);
    for (nth, text) in lines.into_iter().enumerate() {
        put(frame, row(line, nth), text);
    }
    Rect {
        y: area.y + used,
        height: area.height - used,
        ..area
    }
}

/// The field over the list: what is searched for, or the key that begins a search.
fn field(app: &mut App, frame: &mut Frame<'_>, line: Rect, look: &Look) {
    let filled = Rect {
        x: line.x + 1,
        width: line.width.saturating_sub(2),
        ..line
    };
    frame.buffer_mut().set_style(filled, look.field);
    let text = Rect {
        x: filled.x + 1,
        width: filled.width.saturating_sub(2),
        ..filled
    };
    let room = usize::from(text.width).saturating_sub(2);
    if app.searching {
        let mut spans = vec![Span::styled("/ ", look.strong)];
        spans.extend(app.query.draw(room, look));
        put(frame, text, Line::from(spans));
    } else if app.query.is_empty() {
        let what = match app.place {
            _ if app.place.links().is_some() => lang::links::search_links(),
            _ => lang::common::search(),
        };
        put(frame, text, Line::styled(what, look.muted));
        put(frame, line_end(text, "/"), Line::styled("/", look.muted));
    } else {
        let typed = cut_to(&clean(&app.query.text()), room);
        let spans = vec![Span::styled("/ ", look.muted), Span::raw(typed)];
        put(frame, text, Line::from(spans));
    }
    app.drew(filled, Spot::Search);
}

/// The note that is chosen, or the day.
/// Where a note is in its column: in the middle of it, with the scroll mark at the edge.
fn page_in(column: Rect) -> Rect {
    let area = body(column);
    let room = area.width.saturating_sub(2);
    let text = u16::try_from(COLUMN).unwrap_or(u16::MAX);
    let set_in = room.saturating_sub(2).saturating_sub(text) / 2;
    Rect {
        x: area.x + 2 + set_in,
        width: room - set_in.min(room),
        ..area
    }
}

/// The note that is written in, where it is read otherwise.
fn writing(app: &mut App, frame: &mut Frame<'_>, column: Rect, look: &Look) {
    let page = page_in(column);
    let Some(rel) = app.editor.as_ref().map(|editor| editor.rel.clone()) else {
        return;
    };
    let mut about = about(app, &rel);
    let Some(editor) = &mut app.editor else {
        return;
    };
    about.end = state_of(editor, app.asking).to_owned();
    text_in(app, frame, page, look);
    about.draw(frame, column, false, look);
}

/// What has become of what was written.
fn state_of(editor: &Editor, asking: usize) -> &'static str {
    match editor.state() {
        _ if asking > 0 => lang::terminal::asking_the_page(),
        State::Saved => lang::terminal::saved(),
        State::Edited => lang::terminal::edited(),
        State::Failed => lang::terminal::not_saved(),
    }
}

/// The text of the note that is written in, and what is up over it.
fn text_in(app: &mut App, frame: &mut Frame<'_>, page: Rect, look: &Look) {
    let Some(editor) = &mut app.editor else {
        return;
    };
    let rel = editor.rel.clone();
    editor.steady.typewriter = app.settings.typewriter;
    editor.steady.dims = app.settings.dim_paragraphs;
    // As wide as the note is when it is read, and a cell for a caret at the end of a line.
    let text = Rect {
        width: u16::try_from(width_of(page) + 1).unwrap_or(page.width),
        ..page
    };
    let shown = app.pictures.as_mut().filter(|_| app.show_pictures);
    let mut hung = shown.map(|pictures| pictures.hang(&rel, app.scan));
    let pictures = hung.as_mut().map(|hung| hung as &mut dyn Gallery);
    let (lines, top) = editor.draw(frame, text, look, pictures);
    thumb(frame, page, top, lines, look);
    over::over_text(editor, frame, text, look);
    let bar = app.finding.as_ref();
    let bar = bar.map(|finding| over::find_bar(finding, frame, text, look));
    app.spots.extend(bar.into_iter().flatten());
}

fn note(app: &mut App, frame: &mut Frame<'_>, column: Rect, look: &Look) {
    app.look_at_past();
    let page = page_in(column);
    if app.comparing() {
        app.note_height = usize::from(page.height);
        past::comparison(app, frame, column, page, look);
    } else if app.editor.is_some() {
        writing(app, frame, column, look);
    } else {
        reading(app, frame, column, page, look);
    }
    app.look_at_info();
    app.info_drawn();
    info::info(app, frame, column, look);
}

/// The note as it is read, or what is there while none is chosen.
fn reading(app: &mut App, frame: &mut Frame<'_>, column: Rect, page: Rect, look: &Look) {
    app.note_height = usize::from(page.height);
    app.page_area = None;
    if app.found.is_none() {
        say(frame, page, lang::terminal::reading_your_notes(), look);
        return;
    }
    if app.is_on_note_board() {
        return note_board::board(app, frame, column, look);
    }
    if app.has_selected() {
        return several(app, frame, page, look);
    }
    // Nothing that is gone to is under a heading that is folded.
    if let Some(at) = app.shown.as_ref().and_then(|shown| shown.from) {
        app.lift_folds(at);
    }
    if app.calendar_kind().is_some() {
        return calendar::calendar(app, frame, column, look);
    }
    if app.is_on_board() {
        return lanes::board(app, frame, column, look);
    }
    if app.is_exploring() {
        return exploring::explore(app, frame, column, look);
    }
    let Some(shown) = &app.shown else {
        // From edge to edge, under the line that is over every column.
        let sheet = Rect {
            y: column.y + 2,
            height: column.height.saturating_sub(2),
            ..column
        };
        app.backdrop.draw(frame, sheet, &app.place, look);
        return;
    };
    let (rel, from, mut scroll) = (shown.rel.clone(), shown.from, shown.scroll);
    let over = if shown.at_top {
        0
    } else {
        usize::from(page.height) / 3
    };
    let about = about(app, &rel);
    let mut words = sought(&app.query.text());
    // A file that led here is marked by its name, which is what is drawn of it.
    words.extend(
        shown
            .file
            .as_ref()
            .map(|name| clean(name).to_ascii_lowercase()),
    );
    let chosen = shown_mark(app);
    let mut spots = Vec::new();
    let mut titled = false;
    // Taken while the lines are, which are the app's too.
    let finding = app.finding.take();
    if let Some(lines) = app.drawn(&rel, width_of(page)) {
        if let Some(from) = from {
            scroll = render::line_at(lines, from).saturating_sub(over);
        }
        let most = lines.len().saturating_sub(usize::from(page.height));
        scroll = app.scroll_for_marking(scroll.min(most)).min(most);
    }
    let passages = app
        .is_there_text()
        .then(|| passages_in(app, scroll, page, look));
    let marked = |at: usize, drawn: &Drawn| {
        let mut marked = match &finding {
            Some(finding) => found_on(drawn, finding, look),
            None => words_on(&drawn.line, &words, look),
        };
        let on = passages.as_ref().and_then(|all| all.get(at - scroll));
        let (over, under) = on.cloned().unwrap_or_default();
        // What is being chosen is over what was found, and that over what is highlighted.
        marked.splice(0..0, over);
        marked.extend(under);
        marked
    };
    let is_empty_day = app.empty_day.is_some() && !app.is_visiting();
    match app.drawn(&rel, width_of(page)) {
        Some(lines) => {
            scroll = page_of(frame, page, lines, scroll, &marked, look);
            // Tags can be above the title.
            titled = lines
                .iter()
                .skip(scroll)
                .take(4)
                .any(|drawn| !about.name.is_empty() && drawn.line.to_string() == about.name);
            let mut barred = false;
            for (at, drawn) in lines
                .iter()
                .skip(scroll)
                .take(usize::from(page.height))
                .enumerate()
            {
                for mark in &drawn.marks {
                    let place = cells(row(page, at), &mark.cells);
                    if chosen == Some(mark.nth) {
                        // A box is chosen with what it is the box of.
                        // A picture is known by the colour of its cells, which stays.
                        let is_picture = matches!(mark.goes, Goes::Diagram(_) | Goes::Image(_));
                        let style = if is_picture {
                            Style::new().bg(look.chosen.bg.unwrap_or_default())
                        } else {
                            look.chosen
                        };
                        let whole = match mark.goes {
                            Goes::Box(_) => {
                                cells(row(page, at), &(mark.cells.start..drawn.line.width()))
                            }
                            Goes::Wiki(_)
                            | Goes::Address(_)
                            | Goes::Heading(_)
                            | Goes::Passage(_)
                            | Goes::Code(_)
                            | Goes::Diagram(_)
                            | Goes::Image(_) => place,
                        };
                        frame.buffer_mut().set_style(whole, style);
                        if !barred {
                            let edge = Rect {
                                x: page.x - 2,
                                width: 1,
                                ..row(page, at)
                            };
                            put(frame, edge, Line::styled("▌", look.strong));
                            barred = true;
                        }
                    }
                    spots.push((place, Spot::Mark(mark.nth, mark.goes.clone())));
                }
            }
        }
        None if is_empty_day => {
            let what = Rect {
                width: u16::try_from(3 + lang::calendar::start_this_days_note().width())
                    .unwrap_or(page.width)
                    .min(page.width),
                ..row(page, 2)
            };
            let start = Line::from(vec![
                Span::styled("↩ ", look.strong),
                Span::raw(lang::calendar::start_this_days_note()),
            ]);
            say(frame, page, &not_here(app, &rel), look);
            put(frame, what, start);
            spots.push((what, Spot::Do(Do::Edit)));
        }
        None => say(frame, page, &not_here(app, &rel), look),
    }
    about.draw(frame, column, titled, look);
    if app.file.is_some() {
        let strip = inside(row(column, 0));
        let end = line_end(strip, &about.end);
        frame.buffer_mut().set_style(end, look.secondary);
        // Its name shows it in the Finder, as in the app.
        let name = Rect {
            width: strip.width.saturating_sub(end.width + 1),
            ..strip
        };
        spots.push((name, Spot::Do(Do::ShowInFinder)));
        spots.push((end, Spot::Do(Do::AddFileToInbox)));
    }
    app.finding = finding;
    if let Some(finding) = &app.finding {
        let text = Rect {
            width: u16::try_from(width_of(page)).unwrap_or(page.width),
            ..page
        };
        spots.extend(over::find_bar(finding, frame, text, look));
    }
    app.spots.extend(spots);
    if let Some(shown) = &mut app.shown {
        shown.scroll = scroll;
        (shown.from, shown.at_top) = (None, false);
        app.page_area = Some(page);
    }
}

/// What is where the note would be while several are selected: how many, and what can be done.
fn several(app: &App, frame: &mut Frame<'_>, page: Rect, look: &Look) {
    let count = lang::notes::notes_selected(app.all_selected().len());
    let what = lang::notes::move_pin_duplicate_or_delete_them().to_owned();
    let lines = [
        vec![Line::styled(count, look.strong)],
        wrapped(&[(what, look.muted)], usize::from(page.width)),
    ];
    let lines: Vec<Line<'static>> = lines.into_iter().flatten().collect();
    let from = usize::from(page.height).saturating_sub(lines.len()) / 2;
    for (nth, line) in lines.into_iter().enumerate() {
        put(frame, row(page, from + nth), line.centered());
    }
}

/// The link or the box that is chosen, while the keyboard is in the note.
fn shown_mark(app: &App) -> Option<usize> {
    let shown = app.shown.as_ref()?;
    shown.chosen.filter(|_| app.column == Column::Note)
}

/// Some cells of a line, as far as the line goes.
fn cells(line: Rect, cells: &std::ops::Range<usize>) -> Rect {
    let at = |cell: usize| u16::try_from(cell).unwrap_or(u16::MAX).min(line.width);
    Rect {
        x: line.x + at(cells.start),
        width: at(cells.end) - at(cells.start),
        ..line
    }
}

/// What is over a note: where it is, what it is called, and when it was last changed or saved.
#[derive(Default)]
struct About {
    place: String,
    name: String,
    end: String,
    /// It is a link whose page has gone, which is said in the place of its day.
    dead: bool,
    /// The beginning of a long place is left out for the name and what is at the end.
    cuts_place: bool,
}

impl About {
    /// The name is left out while the page itself begins with it (`titled`).
    fn draw(&self, frame: &mut Frame<'_>, column: Rect, titled: bool, look: &Look) {
        let name = if titled { "" } else { self.name.as_str() };
        let room = usize::from(inside(column).width);
        let place = if self.cuts_place {
            let taken = name.width() + self.end.width() + " / ".width() + 2;
            cut_start(&self.place, room.saturating_sub(taken))
        } else {
            self.place.clone()
        };
        let place = match (place.is_empty(), name.is_empty()) {
            (false, false) => format!("{place} / "),
            _ => place,
        };
        let spans = vec![
            Span::styled(place, look.muted),
            Span::styled(name.to_owned(), look.strong),
        ];
        heading(frame, column, cut_spans(spans, room), &self.end, look);
        if self.dead {
            let end = line_end(inside(row(column, 0)), &self.end);
            frame.buffer_mut().set_style(end, look.overdue);
        }
    }
}

fn about(app: &App, rel: &std::path::Path) -> About {
    if let Some(file) = &app.file {
        return About {
            place: clean(&file.folder()),
            name: clean(&file.name()),
            end: lang::opening::add_to_inbox().to_owned(),
            cuts_place: true,
            ..About::default()
        };
    }
    if let Some(binned) = app.binned(rel) {
        return About {
            place: app.deleted_from(binned),
            ..About::default()
        };
    }
    let when = |when| dates::relative_label(when, app.today);
    let place = rel.parent().into_iter().flatten();
    let place: Vec<String> = place.map(|part| clean(&part.to_string_lossy())).collect();
    let place = place.join(" / ");
    if app.place == Place::Today
        && let Some(day) = app.day_of(rel)
    {
        return About {
            place,
            name: dates::long_date(day),
            end: dates::relative_day(day, app.today),
            ..About::default()
        };
    }
    if let Some(note) = app.listed(rel) {
        return About {
            place,
            name: clean(&note.title),
            end: dates::local(note.modified).map(when).unwrap_or_default(),
            ..About::default()
        };
    }
    if let Some(saved) = app.saved(rel) {
        return About {
            place: String::new(),
            name: clean(&saved.page.host()),
            end: if app.dead(saved).is_some() {
                lang::links::dead_link().to_owned()
            } else {
                saved.when().map(when).unwrap_or_default()
            },
            dead: app.dead(saved).is_some(),
            ..About::default()
        };
    }
    if app.ready_made(rel).is_some() {
        return About {
            place,
            name: clean(&stem_of(rel)),
            end: lang::templates::ready_made().to_owned(),
            ..About::default()
        };
    }
    About::default()
}

/// How far down a list has to begin for the chosen row to be in view.
fn kept_in_view(top: usize, chosen: usize, height: usize, rows: usize) -> usize {
    let near = NEAR.min(height.saturating_sub(1) / 2);
    let least = (chosen + near + 1).saturating_sub(height);
    let most = chosen.saturating_sub(near);
    top.clamp(least.min(most), most)
        .min(rows.saturating_sub(height))
}

fn todo(app: &mut App, frame: &mut Frame<'_>, list: Rect, look: &Look) {
    let height = usize::from(list.height);
    app.rows_top = if app.list_loose {
        app.rows_top.min(app.rows.len().saturating_sub(height))
    } else {
        kept_in_view(app.rows_top, app.row, height, app.rows.len())
    };
    let mut spots = Vec::new();
    let columns = app.settings.board_columns();
    for (at, listed) in app.rows.iter().skip(app.rows_top).take(height).enumerate() {
        let place = row(list, at);
        let line = inside(place);
        let nth = app.rows_top + at;
        // The item a row is of. The note under one is part of it.
        let item_at = match listed {
            Row::Gap => continue,
            Row::Head { title, place } => {
                let spans = vec![
                    Span::styled(clean(title), look.strong),
                    Span::styled(format!("  {place}"), look.muted),
                ];
                put(frame, line, cut_spans(spans, usize::from(line.width)));
                continue;
            }
            Row::From(title) => {
                // The day goes here, so that a long todo has its whole line.
                let end = match app.rows.get(nth - 1) {
                    Some(Row::Item { item, .. }) => {
                        let status = columns.status(item);
                        due_at(line, item, status, app.today, frame, look)
                    }
                    _ => 0,
                };
                let room = usize::from(line.width).saturating_sub(end + 2);
                let name = Line::styled(cut_to(&clean(title), room), look.muted);
                put(frame, cells(line, &(2..room + 2)), name);
                nth - 1
            }
            Row::Item { item, .. } => {
                let end = match app.rows.get(nth + 1) {
                    Some(Row::From(_)) => 0,
                    _ => due_at(line, item, columns.status(item), app.today, frame, look),
                };
                let (mark, mark_style, style) = if item.done {
                    ("☑ ", look.ticked, look.done)
                } else {
                    ("☐ ", look.muted, Style::new())
                };
                let spans = vec![
                    Span::styled(mark, mark_style),
                    Span::styled(clean(&item.shown), style),
                ];
                let room = usize::from(line.width).saturating_sub(end);
                put(frame, line, cut_spans(spans, room));
                spots.push((cells(line, &(0..2)), Spot::RowBox(nth)));
                nth
            }
        };
        if item_at == app.row && !app.unchosen {
            let keyboard = app.column == Column::List;
            choose(frame, place, keyboard, look.chosen_note, look);
        }
        // Under the box, which is a spot of its own.
        spots.insert(0, (place, Spot::Row(item_at)));
    }
    thumb(frame, list, app.rows_top, app.rows.len(), look);
    app.spots.extend(spots);
}

/// The day a todo is due, at the end of `line`, with `↻` before it if it comes round, and
/// before that the column it is in on the board if that says something. Gives back the cells
/// that takes, with the room before it.
fn due_at(
    line: Rect,
    item: &Item,
    status: Option<String>,
    today: dates::Date,
    frame: &mut Frame<'_>,
    look: &Look,
) -> usize {
    let mut label = item.due_label(today).unwrap_or_default();
    if item.every.is_some() && !label.is_empty() {
        label.insert_str(0, "↻ ");
    }
    let late = item
        .due
        .is_some_and(|due| When::of(due, today) == When::Overdue);
    let style = if !item.done && late {
        look.overdue
    } else {
        look.muted
    };
    let gap = if label.is_empty() { "" } else { "  " };
    let status = status.map(|status| cut_to(&clean(&status), 16) + gap);
    let status = status.unwrap_or_default();
    let whole = format!("{status}{label}");
    if whole.is_empty() {
        return 0;
    }
    let spans = vec![Span::styled(status, look.muted), Span::styled(label, style)];
    put(frame, line_end(line, &whole), Line::from(spans));
    whole.width() + 2
}

fn hits(app: &mut App, frame: &mut Frame<'_>, area: Rect, look: &Look) {
    let height = usize::from(area.height);
    let last = first_that_fits(&app.hits, height);
    app.hits_top = if app.list_loose {
        app.hits_top.min(last)
    } else {
        hit_in_view(app.hits_top, app.hit, height, &app.hits).min(last)
    };
    let mut spots = Vec::new();
    if app.hits.is_empty() && app.found.is_some() {
        if let Some(why) = &app.no_folder {
            // Whole, since the name of the folder is at its end.
            let area = inside(area);
            let lines = wrapped(&[(clean(why), look.muted)], usize::from(area.width));
            for (at, line) in lines.into_iter().take(height).enumerate() {
                put(frame, row(area, at), line);
            }
            return;
        }
        let none = match (app.query.is_empty(), &app.place) {
            (false, place) if place.links().is_some() => lang::terminal::no_link_holds_that(),
            (false, _) => lang::terminal::no_note_holds_that(),
            (true, Place::Links) => lang::terminal::no_links_are_saved_yet(),
            (true, Place::All) if app.has_days() => lang::terminal::no_notes_but_the_daily_ones(),
            (true, Place::All) => lang::terminal::there_are_no_notes_yet_press(),
            (true, Place::Trash) => lang::trash::the_trash_is_empty(),
            (true, _) => lang::terminal::there_is_nothing_here_yet(),
        };
        say(frame, inside(area), none, look);
        return;
    }
    let several = app.has_selected();
    let mut from = 0;
    for (nth, hit) in app.hits.iter().enumerate().skip(app.hits_top) {
        // The blank line before a group is not wanted at the top.
        let label_at = hit.group.as_ref().map(|_| from + usize::from(from > 0));
        let title_at = label_at.map_or(from, |at| at + 1);
        // One that is cut off at the foot is left out, unless it is all there is.
        if from >= height || (from > 0 && title_at + hit.lines() > height) {
            break;
        }
        if let (Some(group), Some(at)) = (&hit.group, label_at) {
            let label = Line::styled(group.clone(), look.label);
            put(frame, inside(row(area, at)), label);
        }
        // First the tint, so that what a search found can be seen on it.
        let mut whole = Rect {
            height: 0,
            ..row(area, title_at)
        };
        for at in title_at..title_at + hit.lines() {
            let line = row(area, at);
            let is_chosen = nth == app.hit && !app.unchosen;
            // With several selected, the bar goes through them and the tint is on each.
            let is_selected = if several {
                app.is_selected(&hit.rel)
            } else {
                is_chosen
            };
            let tint = if is_selected {
                look.chosen_note
            } else {
                Style::new()
            };
            let keyboard = is_chosen && app.column == Column::List;
            choose(frame, line, keyboard, tint, look);
            whole.height += line.height;
        }
        let title = inside(row(area, title_at));
        let wide = usize::from(title.width);
        // When it was gives way to what it is called.
        let named = clean(&hit.title).width();
        let when = if named + hit.when.width() + 2 <= wide || hit.when.width() * 4 < wide {
            hit.when.as_str()
        } else {
            ""
        };
        let taken = if when.is_empty() { 0 } else { when.width() + 2 };
        let mut heading = marked(&hit.title, &hit.title_ranges, look.strong, look);
        if hit.folder {
            heading.insert(0, Span::styled("■ ", look.muted));
        }
        put(frame, title, cut_spans(heading, wide.saturating_sub(taken)));
        let day = if hit.dead { look.overdue } else { look.muted };
        put(frame, line_end(title, when), Line::styled(when, day));
        let under = inside(row(area, title_at + 1));
        match (&hit.file, &hit.line) {
            (Some(file), _) => {
                let page = file.page.map(lang::search::page);
                let page = page.unwrap_or_default();
                let room = usize::from(under.width).saturating_sub(page.width() + 1);
                let name = cut_to(&clean(&file.name), room);
                put(frame, under, Line::styled(name, look.muted));
                put(
                    frame,
                    line_end(under, &page),
                    Line::styled(page.as_str(), look.muted),
                );
                let mut spans = vec![Span::raw("  ")];
                spans.extend(marked(&file.text, &file.ranges, look.muted, look));
                let last = inside(row(area, title_at + 2));
                put(frame, last, cut_spans(spans, wide));
            }
            (None, Some(line)) => {
                let spans = marked(&line.text, &line.ranges, look.muted, look);
                put(frame, under, cut_spans(spans, wide));
            }
            (None, None) => {
                let text = cut_to(&clean(&hit.under), wide);
                put(frame, under, Line::styled(text, look.muted));
            }
        }
        spots.push((whole, Spot::Hit(nth)));
        from = title_at + hit.lines();
    }
    let lines = |hits: &[Hit]| hits.iter().map(Hit::height).sum::<usize>();
    let (above, all) = (lines(&app.hits[..app.hits_top]), lines(&app.hits));
    thumb(frame, area, above, all, look);
    app.spots.extend(spots);
}

/// The first of the results at the end of the list that all fit in `height` rows, which is
/// as far down as the list goes.
fn first_that_fits(hits: &[Hit], height: usize) -> usize {
    let mut room = height;
    let fit = hits.iter().rev().take_while(|hit| {
        let fits = hit.height() <= room;
        room = room.saturating_sub(hit.height());
        fits
    });
    (hits.len() - fit.count()).min(hits.len().saturating_sub(1))
}

/// How far down the results have to begin for the chosen one to be in view, with a few on
/// either side of it. They are not all of one height, which is what [`kept_in_view`] is for.
fn hit_in_view(top: usize, chosen: usize, height: usize, hits: &[Hit]) -> usize {
    let tallest = hits.iter().map(Hit::height).max().unwrap_or(1);
    let near = NEAR.min((height / tallest).saturating_sub(1) / 2);
    let to = (chosen + near + 1).min(hits.len());
    let least = first_that_fits(&hits[..to], height);
    let most = chosen.saturating_sub(near);
    top.clamp(least.min(most), most)
}

/// A box over the page, with the page dimmed under it and a shadow beside it, as the app's
/// panels have. Gives back the room in it.
fn raise<'a>(frame: &mut Frame<'_>, over: Rect, look: &Look, dress: Dress<'a>) -> Rect {
    for cell in &mut frame.buffer_mut().content {
        cell.bg = look.dimmed(cell.bg);
        // A line that is nearly the colour of the page would be brighter than it is now.
        if is_drawn(cell.symbol()) {
            cell.fg = look.dimmed(cell.fg);
        }
    }
    boxed(frame, over, look, dress)
}

/// Whether a cell has dots of braille in it, which are part of a drawing and not text.
fn is_drawn(symbol: &str) -> bool {
    symbol.starts_with(|letter| ('\u{2800}'..='\u{28ff}').contains(&letter))
}

/// A box over the page as it is, and the area inside it.
fn boxed<'a>(frame: &mut Frame<'_>, over: Rect, look: &Look, dress: Dress<'a>) -> Rect {
    shaded(frame, over, look, dress, Offset::new(1, 1))
}

/// A box beside the line that is being written, and the area inside it. One that is over the
/// line has its shadow only at the side, as the words being typed are where the rest would be.
fn hung(frame: &mut Frame<'_>, over: Rect, is_under: bool, look: &Look) -> Rect {
    let shade = Offset::new(1, i32::from(is_under));
    shaded(frame, over, look, Box::new(|block| block), shade)
}

fn shaded<'a>(
    frame: &mut Frame<'_>,
    over: Rect,
    look: &Look,
    dress: Dress<'a>,
    shade: Offset,
) -> Rect {
    // Words can be read in the shadow. The dots of a drawing are only in the way there.
    let under = over.offset(shade);
    let buffer = frame.buffer_mut();
    for at in under.intersection(buffer.area).positions() {
        if let Some(cell) = buffer.cell_mut(at)
            && is_drawn(cell.symbol())
        {
            cell.set_char(' ');
        }
    }
    let shadow = Shadow::overlay().style(look.shadow).offset(shade);
    flat(frame, over, look, |block| dress(block).shadow(shadow))
}

/// The same with no shadow, for one that stays while the page beside it is read.
fn flat<'a>(
    frame: &mut Frame<'_>,
    over: Rect,
    look: &Look,
    dress: impl FnOnce(Block<'a>) -> Block<'a>,
) -> Rect {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(look.rule)
        .style(look.text);
    let block = dress(block);
    let page = block.inner(over);
    frame.render_widget(Clear, over);
    frame.render_widget(block, over);
    page
}

/// What a box has on its border.
type Dress<'a> = Box<dyn FnOnce(Block<'a>) -> Block<'a> + 'a>;

fn help(app: &mut App, frame: &mut Frame<'_>, area: Rect) {
    const KEY: usize = 20;
    let look = &app.look.clone();
    let group = |(name, keys): &(&'static str, Keys)| {
        let mut lines = vec![Line::styled(*name, look.label)];
        for (key, what) in *keys {
            lines.push(Line::from(vec![
                Span::styled(format!("{key:<KEY$}"), look.strong),
                Span::styled(*what, look.secondary),
            ]));
        }
        lines.push(Line::default());
        lines
    };
    let part = |keys: &[(&'static str, Keys)]| {
        let mut lines: Vec<Line<'static>> = keys.iter().flat_map(group).collect();
        lines.pop();
        lines
    };
    // Side by side where there is room for that, so that there is nothing to scroll.
    let (first, second) = if app.board.is_some() {
        (part(&ON_DIAGRAM), Vec::new())
    } else {
        (part(&KEYS[..3]), part(&KEYS[3..]))
    };
    let wide = |lines: &[Line<'_>]| lines.iter().map(Line::width).max().unwrap_or(0);
    let left = wide(&first) + 4;
    let mut lines = if second.is_empty() {
        first
    } else if left + wide(&second) + 4 <= usize::from(area.width) {
        (0..first.len().max(second.len()))
            .map(|at| {
                let mut line = first.get(at).cloned().unwrap_or_default();
                // A whole line's style is its text's, not that of what comes to be beside it.
                let style = std::mem::take(&mut line.style);
                for span in &mut line.spans {
                    span.style = style.patch(span.style);
                }
                line.push_span(" ".repeat(left - line.width()));
                let beside = second.get(at).cloned().unwrap_or_default();
                for span in beside.spans {
                    line.push_span(Span::styled(span.content, beside.style.patch(span.style)));
                }
                line
            })
            .collect()
    } else {
        part(&KEYS)
    };
    let width = u16::try_from(wide(&lines) + 4)
        .unwrap_or(area.width)
        .min(area.width);
    let height = u16::try_from(lines.len() + 2)
        .unwrap_or(area.height)
        .min(area.height);
    let over = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    };
    let hidden = (lines.len() + 2).saturating_sub(usize::from(height));
    app.help_top = app.help_top.min(hidden);
    let more = Line::styled(lang::terminal::for_the_rest(), look.muted).right_aligned();
    let page = raise(
        frame,
        over,
        look,
        Box::new(move |block| {
            let block = block.padding(ratatui::widgets::Padding::horizontal(1));
            if hidden > 0 {
                block.title_bottom(more)
            } else {
                block
            }
        }),
    );
    let lines = lines.split_off(app.help_top);
    frame.render_widget(Paragraph::new(lines), page);
}
