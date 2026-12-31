//! The menu bar.
//!
//! Every item sends a named action, the same one its key and the palette send. An item
//! that shows or hides something names what it would do next, as such items do on macOS,
//! so the bar is made again whenever one of those states changes.
//!
//! The bar follows what macOS expects of every app. The app's own menu has About, Check
//! for Updates, Settings, Services, the three items that hide and show apps, and Quit, in
//! that order.
//! The Window menu has Minimise and Zoom, and macOS lists the open windows under them.
//! Help opens the pages of the guide, and macOS puts its search of the menus in it.
//! An item that needs something typed before it does anything ends in an ellipsis. GPUI
//! dims an item whose action nothing in the window in front would answer, and shows
//! beside each item the key its action is bound to.

use russmd_core::lang;
use std::path::PathBuf;

use gpui_kit::{
    App, Global, Menu, MenuItem, OsAction, SystemMenuType,
    component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo},
};

use crate::actions::{
    AddImageFromUrl, AddImageOrFile, AddTagToOpenNote, AlignTableColumnCentre,
    AlignTableColumnLeft, AlignTableColumnRight, BringUpToday, CheckForUpdates, ChooseTemplate,
    CloseWindow, ConvertToTable, DecreaseTextSize, DeleteTableColumn, DeleteTableRow, DeselectNote,
    DuplicateOpenNote, EmptyTrash, ExportHtml, ExportPdf, ExportWord, FindInNote, FindNext,
    FindPrevious, FocusNote, FocusNoteList, FocusSidebar, FoldAllHeadings, FoldHeading, FollowLink,
    HideApp, HideOtherApps, ImportFromBear, ImportLinks, IncreaseTextSize, InsertCallout,
    InsertDiagram, InsertTable, InsertTableColumnLeft, InsertTableColumnRight, InsertTableRowAbove,
    InsertTableRowBelow, LinkMentions, MakeLink, ManageTemplates, MergeInto, MinimiseWindow,
    MoveTableColumnLeft, MoveTableColumnRight, MoveTableRowDown, MoveTableRowUp, MoveToNewNote,
    NewFolder, NewFromTemplate, NewNote, NewTemplate, NextDay, OpenGuide, OpenMarkdownFile,
    OpenNoteWindow, OpenPalette, OpenReleaseNotes, OpenSettings, OpenShortcutsGuide,
    OpenTroubleshooting, PreviousDay, PrintNote, Quit, RemoveLink, RenameOpenNote, ReplaceInNote,
    ResetTextSize, SaveOpenNoteAsTemplate, SearchNotes, SetHighlight, SetListReversed, SetNoteSort,
    ShareOpenNote, ShowAbout, ShowAllApps, ShowAllNotes, ShowDays, ShowExplore, ShowHistory,
    ShowInbox, ShowLinks, ShowMainWindow, ShowToday, ShowTodo, ShowTrash, TidyTable, ToggleBlock,
    ToggleBoard, ToggleBold, ToggleCapture, ToggleCode, ToggleDimming, ToggleEditRead,
    ToggleFocusMode, ToggleFullWidth, ToggleHighlight, ToggleItalic, ToggleLinkCapture,
    ToggleNoteInfo, ToggleNoteList, TogglePinOpenNote, ToggleSidebar, ToggleStrikethrough,
    ToggleTaskAtCaret, ToggleTodoCapture, ToggleTypewriter, TrashOpenNote, UnfoldAllHeadings,
    UnfoldHeading, ZoomWindow,
};
use crate::actions::{ClearRecentFiles, OpenRecentFile};
use crate::actions::{PasteWithFormatting, SetNoteMode};
use crate::layout;
use crate::main_window;
use crate::pins;
use crate::recent;
use crate::session::Session;
use crate::workspace::templates_of;
use russmd_core::callout::Callout;
use russmd_core::formatting::Block;
use russmd_core::library::{Order, SortBy};
use russmd_core::settings::EditorStyle;
use russmd_core::sketch::Family;
use russmd_core::template::Template;
use russmd_core::theme::Highlight;

/// What the items that show or hide something are named for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    pub sidebar: bool,
    pub list: bool,
    /// The note info overlay is open.
    pub info: bool,
    /// The note on the sheet is pinned.
    pub pinned: bool,
    /// There is a main window. macOS lists it in the Window menu itself; while there is
    /// none, the menu has an item of ours that opens it.
    pub window: bool,
    pub full_width: bool,
    /// The line being written stays at the middle of the page.
    pub typewriter: bool,
    /// The paragraphs that are not being written are faded.
    pub dimmed: bool,
    /// The pen for highlighted words.
    pub highlight: Highlight,
    pub told: Told,
    /// The templates a note can be made from.
    pub templates: Vec<Template>,
    /// The files of Open Recent, each with what it is called.
    pub recent: Vec<(String, PathBuf)>,
}

/// What the main window tells the bar: what its items are named for that only the window
/// knows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Told {
    /// What `⌘Z` and `⇧⌘Z` would take back, when they are about notes and folders.
    pub undo: Option<&'static str>,
    pub redo: Option<&'static str>,
    /// The order of the list on show. The Todo view and the Trash have none to choose.
    pub order: Option<Order>,
    /// Whether the list on show is also a board, if it can be.
    pub board: Option<bool>,
}

impl Global for Told {}

pub fn told(cx: &App) -> Told {
    cx.try_global::<Told>().copied().unwrap_or_default()
}

pub fn tell(now: Told, cx: &mut App) {
    if told(cx) != now {
        cx.set_global(now);
        refresh(cx);
    }
}

/// Sets the menu bar from the state of the app as it is now.
pub fn refresh(cx: &mut App) {
    let columns = layout::get(cx);
    let shown = Shown {
        full_width: Session::global(cx).settings.editor_full_width,
        typewriter: Session::global(cx).settings.typewriter,
        dimmed: Session::global(cx).settings.dim_paragraphs,
        highlight: Session::global(cx).settings.highlight,
        told: told(cx),
        sidebar: columns.sidebar,
        list: columns.list,
        info: columns.note_info,
        pinned: pins::open_pinned(cx),
        window: main_window::is_open(cx),
        templates: Session::global(cx)
            .notes_folder()
            .map(|root| templates_of(root, cx))
            .unwrap_or_default(),
        recent: russmd_core::recent::labelled(&recent::files(cx), &Session::global(cx).home),
    };
    cx.set_menus(menus(shown));
    native::finish();
}

/// Sets the menu the Dock shows for the app, above what macOS puts there itself: the open
/// windows, Options and Quit. It is made once, since nothing in it changes.
pub fn set_dock_menu(cx: &App) {
    cx.set_dock_menu(vec![
        MenuItem::action(lang::common::new_note(), NewNote),
        MenuItem::action(lang::menus::todays_note(), BringUpToday),
        MenuItem::separator(),
        MenuItem::action(lang::common::quick_capture(), ToggleCapture),
        MenuItem::action(lang::common::add_a_todo(), ToggleTodoCapture),
        MenuItem::action(lang::common::add_a_link(), ToggleLinkCapture),
    ]);
}

/// The Open Recent submenu of the File menu (the plan, section 3.35).
fn recent_menu(files: &[(String, PathBuf)]) -> Menu {
    let mut items: Vec<MenuItem> = files
        .iter()
        .map(|(label, path)| {
            let action = OpenRecentFile { path: path.clone() };
            MenuItem::action(label.clone(), action)
        })
        .collect();
    if !items.is_empty() {
        items.push(MenuItem::separator());
    }
    items.push(
        MenuItem::action(lang::common::clear_menu(), ClearRecentFiles).disabled(files.is_empty()),
    );
    Menu {
        name: lang::menus::open_recent().into(),
        items,
        disabled: false,
    }
}

fn block_item(name: &'static str, block: Block) -> MenuItem {
    MenuItem::action(name, ToggleBlock { block })
}

/// The Insert Diagram submenu of the Format menu (the plan, section 3.26).
fn diagram_menu() -> Menu {
    Menu {
        name: lang::menus::insert_diagram().into(),
        items: Family::ALL
            .into_iter()
            .map(|family| MenuItem::action(family.name(), InsertDiagram { family }))
            .collect(),
        disabled: false,
    }
}

/// The New from Template submenu of the File menu (the plan, section 3.32).
fn template_menu(templates: &[Template]) -> Menu {
    let mut items = vec![
        MenuItem::action(lang::menus::choose_template(), ChooseTemplate::default()),
        MenuItem::separator(),
    ];
    items.extend(templates.iter().map(|template| {
        let action = NewFromTemplate {
            template: template.rel.clone(),
            folder: None,
        };
        MenuItem::action(template.name.clone(), action)
    }));
    if !templates.is_empty() {
        items.push(MenuItem::separator());
    }
    items.push(MenuItem::action(lang::common::new_template(), NewTemplate));
    items.push(MenuItem::action(
        lang::common::save_note_as_template(),
        SaveOpenNoteAsTemplate,
    ));
    items.push(MenuItem::separator());
    items.push(MenuItem::action(
        lang::common::manage_templates(),
        ManageTemplates,
    ));
    Menu {
        name: lang::menus::new_from_template().into(),
        items,
        disabled: false,
    }
}

/// The Insert Callout submenu of the Format menu (the plan, section 3.18).
fn callout_menu() -> Menu {
    Menu {
        name: lang::menus::insert_callout().into(),
        items: Callout::ALL
            .into_iter()
            .map(|callout| MenuItem::action(callout.label(), InsertCallout { callout }))
            .collect(),
        disabled: false,
    }
}

/// The Table submenu of the Format menu (the plan, section 3.16). Its items work on the
/// table the caret is in; `⇥`, `⇧⇥` and `↩` move through it.
fn table_menu() -> Menu {
    Menu {
        name: lang::common::table().into(),
        items: vec![
            MenuItem::action(lang::common::insert_row_above(), InsertTableRowAbove),
            MenuItem::action(lang::common::insert_row_below(), InsertTableRowBelow),
            MenuItem::action(lang::common::insert_column_left(), InsertTableColumnLeft),
            MenuItem::action(lang::common::insert_column_right(), InsertTableColumnRight),
            MenuItem::separator(),
            MenuItem::action(lang::common::delete_row(), DeleteTableRow),
            MenuItem::action(lang::common::delete_column(), DeleteTableColumn),
            MenuItem::separator(),
            MenuItem::action(lang::common::move_row_up(), MoveTableRowUp),
            MenuItem::action(lang::common::move_row_down(), MoveTableRowDown),
            MenuItem::action(lang::common::move_column_left(), MoveTableColumnLeft),
            MenuItem::action(lang::common::move_column_right(), MoveTableColumnRight),
            MenuItem::separator(),
            MenuItem::action(lang::common::align_left(), AlignTableColumnLeft),
            MenuItem::action(lang::common::align_centre(), AlignTableColumnCentre),
            MenuItem::action(lang::common::align_right(), AlignTableColumnRight),
            MenuItem::separator(),
            MenuItem::action(lang::common::tidy_table(), TidyTable),
        ],
        disabled: false,
    }
}

/// The Highlight Colour submenu of the Format menu.
fn highlight_menu(chosen: Highlight) -> Menu {
    Menu {
        name: lang::common::highlight_colour().into(),
        items: Highlight::ALL
            .map(|highlight| {
                MenuItem::action(highlight.label(), SetHighlight { highlight })
                    .checked(highlight == chosen)
            })
            .into(),
        disabled: false,
    }
}

/// The Sort Notes By submenu of the View menu. The daily notes have only a direction.
fn sort_menu(order: Option<Order>) -> Menu {
    let enabled = order.is_some();
    let order = order.unwrap_or_default();
    let mut items = Vec::new();
    if let Order::By { sort, .. } = order {
        items.extend(
            SortBy::ALL
                .map(|by| MenuItem::action(by.label(), SetNoteSort { by }).checked(by == sort)),
        );
        items.push(MenuItem::separator());
    }
    items.extend(
        order
            .directions()
            .into_iter()
            .zip([false, true])
            .map(|(label, on)| {
                MenuItem::action(label, SetListReversed { on }).checked(order.is_reversed() == on)
            }),
    );
    Menu {
        name: lang::menus::sort_notes_by().into(),
        items,
        disabled: !enabled,
    }
}

/// The name of the last menu, which macOS puts its search of the menus in.
const HELP: &str = lang::menus::help();
/// The name of the submenu macOS fills with what other apps offer.
const SERVICES: &str = lang::menus::services();

/// "Show" or "Hide" before the name of something, by whether it is on show.
fn show_or_hide(shown: bool, what: &str) -> String {
    if shown {
        lang::menus::hide(what)
    } else {
        lang::menus::show(what)
    }
}

/// "Undo", or "Undo Move" when it is known what would be taken back.
fn named(verb: &str, what: Option<&str>) -> String {
    match what {
        Some(what) => format!("{verb} {what}"),
        None => verb.to_owned(),
    }
}

fn menus(shown: Shown) -> Vec<Menu> {
    let app = russmd_core::APP_NAME;
    vec![
        Menu {
            name: app.into(),
            items: vec![
                MenuItem::action(lang::menus::about(app), ShowAbout),
                MenuItem::action(lang::common::check_for_updates(), CheckForUpdates),
                MenuItem::separator(),
                MenuItem::action(lang::common::settings(), OpenSettings),
                MenuItem::separator(),
                // Filled by macOS with what other apps offer to do with the selection.
                MenuItem::os_submenu(SERVICES, SystemMenuType::Services),
                MenuItem::separator(),
                MenuItem::action(lang::menus::hide_label(app), HideApp),
                MenuItem::action(lang::menus::hide_others(), HideOtherApps),
                MenuItem::action(lang::menus::show_all(), ShowAllApps),
                MenuItem::separator(),
                MenuItem::action(lang::menus::quit(app), Quit),
            ],
            disabled: false,
        },
        Menu {
            name: lang::common::file().into(),
            items: vec![
                MenuItem::action(lang::common::new_note(), NewNote),
                MenuItem::submenu(template_menu(&shown.templates)),
                MenuItem::action(lang::common::new_folder(), NewFolder),
                MenuItem::action(lang::common::quick_capture(), ToggleCapture),
                MenuItem::separator(),
                MenuItem::action(lang::menus::open(), OpenMarkdownFile),
                MenuItem::submenu(recent_menu(&shown.recent)),
                MenuItem::action(lang::common::open_note_in_new_window(), OpenNoteWindow),
                MenuItem::action(lang::common::close_window(), CloseWindow),
                MenuItem::separator(),
                MenuItem::action(lang::common::share(), ShareOpenNote),
                MenuItem::action(lang::common::export_as_web_page(), ExportHtml),
                MenuItem::action(lang::common::export_as_pdf(), ExportPdf),
                MenuItem::action(lang::common::export_as_word_document(), ExportWord),
                MenuItem::action(lang::common::print(), PrintNote),
                MenuItem::separator(),
                MenuItem::action(lang::common::import_from_bear(), ImportFromBear),
                MenuItem::action(lang::common::import_links(), ImportLinks),
                MenuItem::separator(),
                MenuItem::action(
                    if shown.pinned {
                        lang::common::unpin_note()
                    } else {
                        lang::common::pin_note()
                    },
                    TogglePinOpenNote,
                ),
                MenuItem::action(lang::common::rename_note(), RenameOpenNote),
                MenuItem::action(lang::common::duplicate_note(), DuplicateOpenNote),
                MenuItem::action(lang::common::add_tag(), AddTagToOpenNote),
                MenuItem::action(lang::mentions::link_mentions(), LinkMentions),
                MenuItem::action(lang::moving_text::merge_into(), MergeInto),
                MenuItem::action(lang::common::move_to_trash(), TrashOpenNote),
                MenuItem::action(lang::common::empty_trash(), EmptyTrash),
            ],
            disabled: false,
        },
        Menu {
            name: lang::common::edit().into(),
            items: vec![
                MenuItem::os_action(
                    named(lang::menus::undo(), shown.told.undo),
                    Undo,
                    OsAction::Undo,
                ),
                MenuItem::os_action(
                    named(lang::menus::redo(), shown.told.redo),
                    Redo,
                    OsAction::Redo,
                ),
                MenuItem::separator(),
                MenuItem::os_action(lang::common::cut(), Cut, OsAction::Cut),
                MenuItem::os_action(lang::common::copy(), Copy, OsAction::Copy),
                MenuItem::os_action(lang::common::paste(), Paste, OsAction::Paste),
                MenuItem::action(lang::common::paste_with_formatting(), PasteWithFormatting),
                MenuItem::os_action(lang::common::select_all(), SelectAll, OsAction::SelectAll),
                MenuItem::action(lang::common::deselect_note(), DeselectNote),
                MenuItem::separator(),
                MenuItem::action(lang::common::add_image_or_file(), AddImageOrFile),
                MenuItem::action(lang::common::add_image_from_address(), AddImageFromUrl),
                MenuItem::action(lang::moving_text::move_to_new_note(), MoveToNewNote),
                MenuItem::separator(),
                MenuItem::action(lang::common::find_in_note(), FindInNote),
                MenuItem::action(lang::menus::find_and_replace(), ReplaceInNote),
                MenuItem::action(lang::menus::find_next(), FindNext),
                MenuItem::action(lang::menus::find_previous(), FindPrevious),
                MenuItem::separator(),
                MenuItem::action(lang::common::search_all_notes(), SearchNotes),
            ],
            disabled: false,
        },
        Menu {
            name: lang::menus::format().into(),
            items: vec![
                MenuItem::action(lang::common::bold(), ToggleBold),
                MenuItem::action(lang::common::italic(), ToggleItalic),
                MenuItem::action(lang::common::highlight(), ToggleHighlight),
                MenuItem::submenu(highlight_menu(shown.highlight)),
                MenuItem::action(lang::common::strikethrough(), ToggleStrikethrough),
                MenuItem::action(lang::common::code(), ToggleCode),
                MenuItem::action(lang::common::link(), MakeLink),
                MenuItem::action(lang::common::remove_link(), RemoveLink),
                MenuItem::separator(),
                block_item(lang::common::heading_1(), Block::Heading(1)),
                block_item(lang::common::heading_2(), Block::Heading(2)),
                block_item(lang::common::heading_3(), Block::Heading(3)),
                block_item(lang::common::bulleted_list(), Block::Bulleted),
                block_item(lang::common::numbered_list(), Block::Numbered),
                MenuItem::action(lang::common::toggle_todo(), ToggleTaskAtCaret),
                block_item(lang::common::quotation(), Block::Quotation),
                MenuItem::separator(),
                MenuItem::action(lang::common::insert_table(), InsertTable),
                MenuItem::submenu(table_menu()),
                MenuItem::action(lang::common::convert_to_table(), ConvertToTable),
                MenuItem::separator(),
                MenuItem::submenu(callout_menu()),
                MenuItem::submenu(diagram_menu()),
            ],
            disabled: false,
        },
        Menu {
            name: lang::menus::view().into(),
            items: vec![
                MenuItem::action(lang::common::switch_between_edit_and_read(), ToggleEditRead),
                MenuItem::action(
                    lang::common::edit_as_source(),
                    SetNoteMode {
                        editor: Some(EditorStyle::Source),
                    },
                ),
                MenuItem::action(
                    lang::common::edit_inline(),
                    SetNoteMode {
                        editor: Some(EditorStyle::Inline),
                    },
                ),
                MenuItem::action(lang::common::read_note(), SetNoteMode { editor: None }),
                MenuItem::separator(),
                // The size of a note's text, which is a setting (Settings → Editor).
                MenuItem::action(lang::common::make_text_bigger(), IncreaseTextSize),
                MenuItem::action(lang::common::make_text_smaller(), DecreaseTextSize),
                MenuItem::action(lang::common::actual_size(), ResetTextSize),
                MenuItem::action(
                    if shown.full_width {
                        lang::menus::use_saved_line_width()
                    } else {
                        lang::menus::use_full_width()
                    },
                    ToggleFullWidth,
                ),
                MenuItem::action(
                    if shown.typewriter {
                        lang::menus::stop_typewriter_scrolling()
                    } else {
                        lang::menus::use_typewriter_scrolling()
                    },
                    ToggleTypewriter,
                ),
                MenuItem::action(
                    if shown.dimmed {
                        lang::menus::stop_dimming_other_paragraphs()
                    } else {
                        lang::menus::dim_other_paragraphs()
                    },
                    ToggleDimming,
                ),
                MenuItem::submenu(Menu {
                    name: lang::menus::headings().into(),
                    items: vec![
                        MenuItem::action(lang::common::fold_heading(), FoldHeading),
                        MenuItem::action(lang::common::unfold_heading(), UnfoldHeading),
                        MenuItem::separator(),
                        MenuItem::action(lang::menus::fold_all(), FoldAllHeadings),
                        MenuItem::action(lang::menus::unfold_all(), UnfoldAllHeadings),
                    ],
                    disabled: false,
                }),
                MenuItem::separator(),
                MenuItem::action(
                    show_or_hide(shown.sidebar, lang::common::sidebar()),
                    ToggleSidebar,
                ),
                MenuItem::action(
                    show_or_hide(shown.list, lang::menus::note_list()),
                    ToggleNoteList,
                ),
                MenuItem::action(
                    if shown.sidebar || shown.list {
                        lang::menus::enter_focus_mode()
                    } else {
                        lang::menus::exit_focus_mode()
                    },
                    ToggleFocusMode,
                ),
                MenuItem::submenu(sort_menu(shown.told.order)),
                MenuItem::action(
                    if shown.told.board == Some(true) {
                        lang::board::show_notes_as_a_list()
                    } else {
                        lang::board::show_notes_as_a_board()
                    },
                    ToggleBoard,
                ),
                MenuItem::separator(),
                MenuItem::action(
                    show_or_hide(shown.info, lang::menus::note_info()),
                    ToggleNoteInfo,
                ),
                MenuItem::action(lang::common::show_earlier_versions(), ShowHistory),
                // AppKit appends its own Full Screen command when View opens.
                // The GPUI shortcut and palette action still work independently.
            ],
            disabled: false,
        },
        Menu {
            name: lang::menus::go().into(),
            items: vec![
                MenuItem::action(lang::menus::go_to_note_or_command(), OpenPalette),
                MenuItem::action(lang::menus::follow_link(), FollowLink),
                MenuItem::separator(),
                MenuItem::action(lang::common::today(), ShowToday),
                MenuItem::action(lang::menus::daily_calendar(), ShowDays),
                MenuItem::action(lang::menus::all_notes(), ShowAllNotes),
                MenuItem::action(lang::common::inbox(), ShowInbox),
                MenuItem::action(lang::common::todo(), ShowTodo),
                MenuItem::action(lang::common::links_label(), ShowLinks),
                MenuItem::action(lang::common::explore(), ShowExplore),
                MenuItem::action(lang::common::trash(), ShowTrash),
                MenuItem::separator(),
                MenuItem::action(lang::common::previous_day(), PreviousDay),
                MenuItem::action(lang::common::next_day(), NextDay),
                MenuItem::separator(),
                MenuItem::action(lang::common::sidebar(), FocusSidebar),
                MenuItem::action(lang::menus::note_list(), FocusNoteList),
                MenuItem::action(lang::common::note_label(), FocusNote),
            ],
            disabled: false,
        },
        Menu {
            // GPUI hands the menu with this name to macOS as the app's Window menu.
            name: lang::common::window().into(),
            items: if shown.window {
                // macOS adds the open windows below these, the main window among them.
                vec![
                    MenuItem::action(lang::menus::minimise(), MinimiseWindow),
                    MenuItem::action(lang::menus::zoom(), ZoomWindow),
                ]
            } else {
                vec![
                    MenuItem::action(lang::menus::minimise(), MinimiseWindow),
                    MenuItem::action(lang::menus::zoom(), ZoomWindow),
                    MenuItem::separator(),
                    // Opens the main window again after it has been closed, where macOS
                    // would list it if it were open.
                    MenuItem::action(app, ShowMainWindow),
                ]
            },
            disabled: false,
        },
        Menu {
            name: HELP.into(),
            items: vec![
                MenuItem::action(lang::menus::guide(app), OpenGuide),
                MenuItem::action(lang::common::keyboard_shortcuts(), OpenShortcutsGuide),
                MenuItem::action(lang::common::troubleshooting(), OpenTroubleshooting),
                MenuItem::separator(),
                MenuItem::action(lang::common::release_notes(), OpenReleaseNotes),
            ],
            disabled: false,
        },
    ]
}

/// Prints the menu bar as AppKit holds it, for a driver run: the driver cannot open a
/// menu, and this shows what one would hold, the keys beside each item, which items are
/// dimmed for the window in front, and what macOS has added of its own.
#[cfg(feature = "driver")]
pub fn print(cx: &mut App) {
    // AppKit asks GPUI whether each item is available, and GPUI must be free to answer.
    cx.spawn(async move |_| native::print()).detach();
}

/// What is done to the bar through AppKit, because GPUI has no way to ask for it.
mod native {
    use std::cell::RefCell;

    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    #[cfg(feature = "driver")]
    use objc2_app_kit::NSEventModifierFlags;
    use objc2_app_kit::{NSApplication, NSMenu, NSMenuItem};
    use objc2_foundation::ns_string;

    /// Puts right three things in the bar GPUI has just made. Called each time it is made.
    ///
    /// The items whose key is Return or Tab are given that key. GPUI hands AppKit the
    /// name it knows such a key by, `enter` or `tab`, where AppKit wants the character,
    /// so without this Follow Link would show five letters where `⌥↩` belongs.
    ///
    /// The Services submenu is the one macOS already knows. macOS takes an app's
    /// Services menu once and keeps to it, and GPUI makes a new, empty one with every
    /// bar, so from the second bar on the submenu on show would never be filled. The
    /// first one is moved into each new bar instead.
    pub fn finish() {
        let Some(main) = MainThreadMarker::new() else {
            return;
        };
        let app = NSApplication::sharedApplication(main);
        let Some(bar) = app.mainMenu() else {
            return;
        };
        name_keys_in(&bar);
        // macOS adds the field that searches the menus to the menu it is told is Help.
        if let Some(help) = bar
            .itemWithTitle(ns_string!(super::HELP))
            .and_then(|help| help.submenu())
        {
            app.setHelpMenu(Some(&help));
        }
        // The app's own menu is the first in the bar.
        let item = bar
            .itemAtIndex(0)
            .and_then(|own| own.submenu())
            .and_then(|own| own.itemWithTitle(ns_string!(super::SERVICES)));
        let (Some(item), Some(known)) = (item, app.servicesMenu()) else {
            return;
        };
        let shown = item
            .submenu()
            .is_some_and(|shown| std::ptr::eq(&*shown, &*known));
        HOLDER.with_borrow_mut(|holder| {
            if !shown {
                // A menu hangs from one item at a time, so it is taken from the bar
                // before. If that item is not known, the new bar is left as GPUI made it.
                let Some(before) = holder.as_ref() else {
                    return;
                };
                before.setSubmenu(None);
                item.setSubmenu(Some(&known));
            }
            *holder = Some(item);
        });
    }

    thread_local! {
        /// The item the Services menu hangs from, in the bar there is now.
        static HOLDER: RefCell<Option<Retained<NSMenuItem>>> = const { RefCell::new(None) };
    }

    fn name_keys_in(menu: &NSMenu) {
        let items = menu.itemArray();
        for index in 0..items.count() {
            let item = items.objectAtIndex(index);
            let key = item.keyEquivalent().to_string();
            match key.as_str() {
                "enter" => item.setKeyEquivalent(ns_string!("\r")),
                "tab" => item.setKeyEquivalent(ns_string!("\t")),
                _ => {}
            }
            if let Some(submenu) = item.submenu() {
                name_keys_in(&submenu);
            }
        }
    }

    #[cfg(feature = "driver")]
    pub fn print() {
        let Some(main) = MainThreadMarker::new() else {
            return;
        };
        let app = NSApplication::sharedApplication(main);
        let Some(bar) = app.mainMenu() else {
            eprintln!("russmd: menu bar: none");
            return;
        };
        let services = app.servicesMenu();
        let items = bar.itemArray();
        for index in 0..items.count() {
            let top = items.objectAtIndex(index);
            eprintln!("russmd: menu bar: [{}]", top.title());
            if let Some(menu) = top.submenu() {
                print_menu(&menu, services.as_deref(), 1);
            }
        }
        eprintln!("russmd: menu bar: end");
    }

    #[cfg(feature = "driver")]
    fn print_menu(menu: &NSMenu, services: Option<&NSMenu>, depth: usize) {
        // Has each item ask whether it is available now, as opening the menu would.
        menu.update();
        let indent = "  ".repeat(depth);
        let items = menu.itemArray();
        for index in 0..items.count() {
            let item = items.objectAtIndex(index);
            if item.isSeparatorItem() {
                eprintln!("russmd: menu bar: {indent}-");
                continue;
            }
            let mut line = format!("{indent}{}", item.title());
            let keys = keys(&item);
            if !keys.is_empty() {
                line.push_str(&format!("  {keys}"));
            }
            if !item.isEnabled() {
                line.push_str("  (dimmed)");
            }
            // macOS keeps other keys for its own items in items that are never drawn.
            if item.isHidden() {
                line.push_str("  (not drawn)");
            } else if item.isAlternate() {
                line.push_str("  (drawn only while its keys are held)");
            }
            // An item macOS put there, or one of ours that AppKit answers itself.
            if let Some(action) = item.action()
                && action.name() != c"handleGPUIMenuItem:"
                && action.name() != c"submenuAction:"
            {
                line.push_str(&format!("  [{}]", action.name().to_string_lossy()));
            }
            match item.submenu() {
                // What other apps offer is the user's own business: counted, not listed.
                Some(submenu) if item.title().to_string() == super::SERVICES => {
                    let known = services.is_some_and(|services| std::ptr::eq(services, &*submenu));
                    // As opening it would.
                    submenu.update();
                    line.push_str(&format!(
                        "  ({} items; {})",
                        submenu.numberOfItems(),
                        if known {
                            "the menu macOS fills with services"
                        } else {
                            "not the menu macOS fills with services"
                        }
                    ));
                    eprintln!("russmd: menu bar: {line}");
                }
                Some(submenu) => {
                    eprintln!("russmd: menu bar: {line}  (submenu)");
                    print_menu(&submenu, services, depth + 1);
                }
                None => eprintln!("russmd: menu bar: {line}"),
            }
        }
    }

    /// The keys beside an item, as the menu draws them.
    #[cfg(feature = "driver")]
    fn keys(item: &NSMenuItem) -> String {
        let key = item.keyEquivalent().to_string();
        if key.is_empty() {
            return String::new();
        }
        let mask = item.keyEquivalentModifierMask();
        let mut keys = String::new();
        for (flag, glyph) in [
            (NSEventModifierFlags::Control, '⌃'),
            (NSEventModifierFlags::Option, '⌥'),
            (NSEventModifierFlags::Shift, '⇧'),
            (NSEventModifierFlags::Command, '⌘'),
        ] {
            if mask.contains(flag) {
                keys.push(glyph);
            }
        }
        keys.push_str(&match key.as_str() {
            "\u{8}" | "\u{7f}" => "⌫".to_owned(),
            "\r" => "↩".to_owned(),
            "\u{1b}" => "⎋".to_owned(),
            "\u{f700}" => "↑".to_owned(),
            "\u{f701}" => "↓".to_owned(),
            "\u{f702}" => "←".to_owned(),
            "\u{f703}" => "→".to_owned(),
            other => other.to_uppercase(),
        });
        keys
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names of the items of one menu, with `-` for a separator.
    fn names(menus: &[Menu], menu: &str) -> Vec<String> {
        menus
            .iter()
            .find(|candidate| candidate.name == menu)
            .map(|menu| {
                menu.items
                    .iter()
                    .map(|item| match item {
                        MenuItem::Action { name, .. } => name.to_string(),
                        MenuItem::Separator => "-".to_owned(),
                        MenuItem::SystemMenu(menu) => format!("{} ▸", menu.name),
                        MenuItem::Submenu(menu) => format!("{} ▸", menu.name),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    #[test]
    fn the_bar_has_the_menus_and_the_items_macos_expects() {
        let menus = menus(Shown::default());
        let bar: Vec<&str> = menus.iter().map(|menu| menu.name.as_ref()).collect();
        assert_eq!(
            bar,
            [
                "Russ.MD", "File", "Edit", "Format", "View", "Go", "Window", "Help"
            ]
        );
        assert_eq!(
            names(&menus, "Russ.MD"),
            [
                "About Russ.MD",
                "Check for Updates",
                "-",
                "Settings…",
                "-",
                "Services ▸",
                "-",
                "Hide Russ.MD",
                "Hide Others",
                "Show All",
                "-",
                "Quit Russ.MD"
            ]
        );
        // With no main window the Window menu offers one. With one, macOS lists it.
        assert_eq!(
            names(&menus, "Window"),
            ["Minimise", "Zoom", "-", "Russ.MD"]
        );
        let open = Shown {
            window: true,
            ..Shown::default()
        };
        assert_eq!(names(&super::menus(open), "Window"), ["Minimise", "Zoom"]);
        // What opens something to type in ends in an ellipsis, and nothing else does.
        let asking: Vec<String> = menus
            .iter()
            .flat_map(|menu| names(&menus, &menu.name))
            .filter(|name| name.ends_with('…'))
            .collect();
        assert_eq!(
            asking,
            [
                "Settings…",
                "Open…",
                "Share…",
                "Export as Web Page…",
                "Export as PDF…",
                "Export as Word Document…",
                "Print…",
                "Import from Bear…",
                "Import Links…",
                "Add Tag…",
                "Link Mentions…",
                "Merge Into…",
                "Empty Trash…",
                "Add Image or File…",
                "Add Image from Address…",
                "Move to New Note…",
                "Find in Note…",
                "Find and Replace…",
                "Search All Notes…",
                "Insert Table…",
                "Go to Note or Command…"
            ]
        );
        // No menu opens or closes on a separator, and none has two together.
        for menu in &menus {
            let names = names(&menus, &menu.name);
            assert_ne!(
                names.first().map(String::as_str),
                Some("-"),
                "{}",
                menu.name
            );
            assert_ne!(names.last().map(String::as_str), Some("-"), "{}", menu.name);
            assert!(
                !names
                    .windows(2)
                    .any(|pair| pair[0] == "-" && pair[1] == "-"),
                "{}",
                menu.name
            );
        }
    }

    #[test]
    fn the_view_menu_names_what_each_item_would_do() {
        let all = Shown {
            sidebar: true,
            list: true,
            info: false,
            window: true,
            ..Shown::default()
        };
        assert!(names(&menus(all.clone()), "File").contains(&"Pin Note".to_owned()));
        assert_eq!(
            names(&menus(all), "View"),
            [
                "Switch Between Edit and Read",
                "Edit as Source",
                "Edit Inline",
                "Read Note",
                "-",
                "Make Text Bigger",
                "Make Text Smaller",
                "Actual Size",
                "Use Full Width",
                "Use Typewriter Scrolling",
                "Dim Other Paragraphs",
                "Headings ▸",
                "-",
                "Hide Sidebar",
                "Hide Note List",
                "Enter Focus Mode",
                "Sort Notes By ▸",
                "Show Notes as a Board",
                "-",
                "Show Note Info",
                "Show Earlier Versions",
            ]
        );
        let sheet_alone = Shown {
            pinned: true,
            window: true,
            full_width: true,
            typewriter: true,
            dimmed: true,
            info: true,
            ..Shown::default()
        };
        assert!(names(&menus(sheet_alone.clone()), "File").contains(&"Unpin Note".to_owned()));
        assert_eq!(
            names(&menus(sheet_alone), "View"),
            [
                "Switch Between Edit and Read",
                "Edit as Source",
                "Edit Inline",
                "Read Note",
                "-",
                "Make Text Bigger",
                "Make Text Smaller",
                "Actual Size",
                "Use Saved Line Width",
                "Stop Typewriter Scrolling",
                "Stop Dimming Other Paragraphs",
                "Headings ▸",
                "-",
                "Show Sidebar",
                "Show Note List",
                "Exit Focus Mode",
                "Sort Notes By ▸",
                "Show Notes as a Board",
                "-",
                "Hide Note Info",
                "Show Earlier Versions",
            ]
        );
        let list_only = Shown {
            list: true,
            info: false,
            ..Shown::default()
        };
        assert!(names(&menus(list_only), "View").contains(&"Enter Focus Mode".to_owned()));
    }

    #[test]
    fn undo_says_what_it_takes_back_and_the_days_have_only_a_direction() {
        let shown = Shown {
            told: Told {
                undo: Some("Move"),
                redo: None,
                order: None,
                board: None,
            },
            ..Shown::default()
        };
        let edit = names(&menus(shown), "Edit");
        assert_eq!(edit[..2], ["Undo Move", "Redo"]);

        let items = |order| -> Vec<(String, bool)> {
            sort_menu(Some(order))
                .items
                .into_iter()
                .filter_map(|item| match item {
                    MenuItem::Action { name, checked, .. } => Some((name.to_string(), checked)),
                    _ => None,
                })
                .collect()
        };
        let days = Order::Days { oldest_first: true };
        assert_eq!(
            items(days),
            [
                ("Newest First".to_owned(), false),
                ("Oldest First".to_owned(), true)
            ]
        );
        let by_title = Order::By {
            sort: SortBy::Title,
            reversed: false,
        };
        assert_eq!(
            items(by_title),
            [
                ("Date Edited".to_owned(), false),
                ("Date Created".to_owned(), false),
                ("Name".to_owned(), true),
                ("A to Z".to_owned(), true),
                ("Z to A".to_owned(), false)
            ]
        );
    }
}
