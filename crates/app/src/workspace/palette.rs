//! The palette (`⌘K`): type to jump to a note by its title, or to run a command (the
//! plan, section 3.7; the design document, section 7.9).
//!
//! It is GPUI Kit's `Command`, which gives the field, the list and the keys. What it
//! lists is worked out here: the notes ranked against what is typed by `core::rank`,
//! and the app's commands and the notes' tags ranked the same way. Choosing a row sends the row's named
//! action from where the keyboard was before the palette opened, so a command chosen
//! here takes exactly the path its key or its menu item takes.

use russmd_core::lang;
use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::{
    Action, Animation, AnimationExt, AppContext, Context, Entity, FocusHandle, FontWeight,
    InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString, Styled, Window,
    component::IndexPath,
    component::command::{Command, CommandGroup, CommandItem, CommandState},
    div, ease_out_quint, px,
};
use russmd_core::emoji;
use russmd_core::rank;
use russmd_core::settings::Hotkey;
use russmd_core::shortcut;
use russmd_core::todo_scope::TodoScope;

use super::{Workspace, icon};
use crate::actions::{
    self, AddLink, ClosePalette, CustomiseShownFolder, KeepSearch, LinkMentions, MergeInto,
    MoveToNewNote, NewColumn, NewFromTemplate, OpenNote, OpenPalette, OpenSavedLink,
    RemoveShownTag, RenameShownTag, SetNoteSort, SetShowEmptyDays, SetTodoScope, ShowSearch,
    ShowTag, ToggleBoard, ToggleCapture, ToggleTodoCapture,
};
use crate::assets::Icon;
use crate::motion;
use crate::session::Session;
use crate::theme::Palette;

/// The palette's width and how far down the window it sits (the capture panel's width;
/// the design document, section 7.8).
const WIDTH: f32 = 580.;
const TOP: f32 = 96.;
/// The most rows of each kind it lists.
const NOTES: usize = 8;
const LINKS: usize = 5;
const RECENT: usize = 6;

/// One row: a note to open, a command to run or a tag to list the notes of.
struct Row {
    label: SharedString,
    /// For a note, the folder it is in; for a command, its keys.
    hint: SharedString,
    icon: Icon,
    action: Box<dyn Action>,
}

struct Group {
    heading: &'static str,
    rows: Vec<Row>,
}

/// The palette while it is open.
pub(super) struct JumpPalette {
    command: Entity<CommandState>,
    /// The app's commands with their keys, looked up once when the palette opens.
    commands: Vec<(SharedString, SharedString, Box<dyn Action>)>,
    groups: Vec<Group>,
    /// The row the list has highlighted, so that the row can be drawn as selected.
    selected: Rc<Cell<Option<IndexPath>>>,
    /// Where the keyboard was, and goes back to.
    back_to: Option<FocusHandle>,
    /// Which showing this is, so that each one fades in.
    showing: u64,
}

/// The keys bound to `action` where `focus` has the keyboard, as macOS writes them.
fn keys_for(action: &dyn Action, focus: &FocusHandle, window: &Window) -> Option<String> {
    let bindings = window.bindings_for_action_in(action, focus);
    // The last binding is the one in force.
    let binding = bindings.last()?;
    let shown: Vec<String> = binding
        .keystrokes()
        .iter()
        .map(|keystroke| {
            let modifiers = keystroke.modifiers();
            shortcut::glyphs(
                modifiers.control,
                modifiers.alt,
                modifiers.shift,
                modifiers.platform,
                keystroke.key(),
            )
        })
        .collect();
    (!shown.is_empty()).then(|| shown.join(" "))
}

impl Workspace {
    pub(super) fn open_palette(
        &mut self,
        _: &OpenPalette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette.is_some() {
            self.put_away_palette(true, window, cx);
            return;
        }
        let back_to = window.focused(cx);
        // The keys are the ones in force where the keyboard was.
        let from = back_to.clone().unwrap_or_else(|| self.focus.clone());
        let settings = &Session::global(cx).settings;
        let capture = settings.hotkey(Hotkey::Capture).map(|keys| keys.glyphs());
        let todo = settings.hotkey(Hotkey::Todo).map(|keys| keys.glyphs());
        let link = settings.hotkey(Hotkey::Link).map(|keys| keys.glyphs());
        let sorts = self.can_sort();
        let folder = self.shown_folder().is_some();
        let tag = self.shown_tag().is_some();
        let board = self.is_board();
        let one_note = self.one_note().is_some();
        let can_merge = self.one_note().is_some_and(|note| !self.is_template(&note));
        let can_move = self.can_move_selected(cx);
        let filtered = settings.todo_scope() != TodoScope::All;
        let empty_days = self.empty_days(cx);
        let templates = self.templates(cx).into_iter().map(|template| {
            let label = lang::commands::new_note_from_template(&template.name);
            let action = NewFromTemplate {
                template: template.rel,
                folder: None,
            };
            (label.into(), action.boxed_clone())
        });
        let searches = settings.searches.iter().map(|search| {
            let action = ShowSearch {
                words: search.words.clone().into(),
            };
            (
                SharedString::from(lang::commands::search(&search.name)),
                action.boxed_clone(),
            )
        });
        let searching = self
            .search
            .as_ref()
            .is_some_and(|search| search.is_for_something());
        let commands = actions::palette_commands()
            .into_iter()
            .map(|(label, action)| (SharedString::from(label), action))
            .chain(templates)
            .chain(searches)
            .filter(|(_, action)| sorts || !action.as_any().is::<SetNoteSort>())
            .filter(|(_, action)| searching || !action.as_any().is::<KeepSearch>())
            .filter(|(_, action)| folder || !action.as_any().is::<CustomiseShownFolder>())
            .filter(
                |(label, action)| match (action.as_any().is::<ToggleBoard>(), board) {
                    (true, Some(on)) => (label == lang::board::show_notes_as_a_list()) == on,
                    (true, None) => false,
                    (false, _) => board == Some(true) || !action.as_any().is::<NewColumn>(),
                },
            )
            .filter(|(_, action)| {
                let action = action.as_any();
                (one_note || !action.is::<LinkMentions>())
                    && (can_merge || !action.is::<MergeInto>())
            })
            .filter(|(_, action)| can_move || !action.as_any().is::<MoveToNewNote>())
            .filter(|(_, action)| filtered || !action.as_any().is::<SetTodoScope>())
            // The one of the two that would change the list, where there are such days.
            .filter(|(_, action)| {
                let set = action.as_any().downcast_ref::<SetShowEmptyDays>();
                set.is_none_or(|set| empty_days == Some(!set.on))
            })
            .filter(|(_, action)| {
                let action = action.as_any();
                tag || !(action.is::<RenameShownTag>() || action.is::<RemoveShownTag>())
            })
            .map(|(label, action)| {
                let keys = if action.partial_eq(&ToggleCapture) {
                    // A system-wide shortcut, which is not in the window's key map.
                    capture.clone()
                } else if action.partial_eq(&ToggleTodoCapture) {
                    todo.clone()
                } else if action.partial_eq(&AddLink) {
                    link.clone()
                } else {
                    keys_for(action.as_ref(), &from, window)
                        .or_else(|| keys_for(action.as_ref(), &self.focus, window))
                };
                (label, SharedString::from(keys.unwrap_or_default()), action)
            })
            .collect();
        let command = cx.new(|cx| CommandState::new(window, cx));
        command.update(cx, |command, cx| command.focus(window, cx));
        self.palette_showing += 1;
        self.palette = Some(JumpPalette {
            command,
            commands,
            groups: Vec::new(),
            selected: Rc::new(Cell::new(Some(IndexPath::new(0)))),
            back_to,
            showing: self.palette_showing,
        });
        self.palette_typed("", cx);
    }

    pub(super) fn close_palette(
        &mut self,
        _: &ClosePalette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.put_away_palette(true, window, cx);
    }

    /// Takes the palette off the window. With `restore`, the keyboard goes back to
    /// where it was.
    pub(super) fn put_away_palette(
        &mut self,
        restore: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(palette) = self.palette.take() else {
            return;
        };
        if restore {
            match palette.back_to {
                Some(back_to) => back_to.focus(window, cx),
                None => self.focus.focus(window, cx),
            }
        }
        cx.notify();
    }

    /// What is typed has changed: ranks the notes and the commands against it.
    fn palette_typed(&mut self, typed: &str, cx: &mut Context<Self>) {
        let Some(palette) = self.palette.as_mut() else {
            return;
        };
        let typed = typed.trim();
        let library = self.library.clone();
        let note_row = |note: &russmd_core::library::Note| Row {
            label: emoji::shown(&note.title).into_owned().into(),
            hint: note
                .rel
                .parent()
                .map(|folder| {
                    folder
                        .components()
                        .map(|part| part.as_os_str().to_string_lossy().into_owned())
                        .collect::<Vec<_>>()
                        .join(" / ")
                })
                .unwrap_or_default()
                .into(),
            icon: Icon::Notes,
            action: Box::new(OpenNote {
                note: note.rel.clone(),
            }),
        };
        // Found by another name it has, a note is listed by that, with its title beside it.
        let named_row = |note: &russmd_core::library::Note, alias: Option<&str>| match alias {
            Some(alias) => Row {
                label: emoji::shown(alias).into_owned().into(),
                hint: emoji::shown(&note.title).into_owned().into(),
                ..note_row(note)
            },
            None => note_row(note),
        };
        let command_row =
            |(label, keys, action): &(SharedString, SharedString, Box<dyn Action>)| Row {
                label: label.clone(),
                hint: keys.clone(),
                icon: Icon::ChevronRight,
                action: action.boxed_clone(),
            };

        let (notes, commands, notes_first) = if typed.is_empty() {
            // Nothing typed: the notes changed most recently, then every command.
            (
                library.notes.iter().take(RECENT).map(note_row).collect(),
                palette.commands.iter().map(command_row).collect(),
                true,
            )
        } else {
            let names = library.notes.iter().flat_map(|note| {
                let aliases = note.aliases.iter().map(String::as_str);
                std::iter::once(((note, None), note.title.as_str()))
                    .chain(aliases.map(move |alias| ((note, Some(alias)), alias)))
            });
            // A note that two of its names bring up is listed once, by the better one.
            let mut seen = HashSet::new();
            let mut notes = rank::rank(typed, names, usize::MAX);
            notes.retain(|((note, _), _)| seen.len() < NOTES && seen.insert(note.rel.as_path()));
            let commands = rank::rank(
                typed,
                palette
                    .commands
                    .iter()
                    .map(|command| (command, command.0.as_ref())),
                NOTES,
            );
            // Whichever kind has the better match is listed first.
            let best = |score: Option<i32>| score.unwrap_or(i32::MIN);
            let notes_first = best(notes.first().map(|(_, found)| found.score))
                >= best(commands.first().map(|(_, found)| found.score));
            (
                notes
                    .into_iter()
                    .map(|((note, alias), _)| named_row(note, alias))
                    .collect(),
                commands
                    .into_iter()
                    .map(|(command, _)| command_row(command))
                    .collect(),
                notes_first,
            )
        };
        let notes = Group {
            heading: if typed.is_empty() {
                lang::commands::recent()
            } else {
                lang::common::notes_label()
            },
            rows: notes,
        };
        let commands = Group {
            heading: lang::commands::commands(),
            rows: commands,
        };
        let mut groups = if notes_first {
            vec![notes, commands]
        } else {
            vec![commands, notes]
        };
        // The saved web pages come after the notes and the commands, and each opens its page.
        if !typed.is_empty() {
            let links = library
                .links
                .iter()
                .map(|link| (link, link.page.title.as_str()));
            groups.push(Group {
                heading: lang::common::links_label(),
                rows: rank::rank(typed, links, LINKS)
                    .into_iter()
                    .map(|(link, _)| Row {
                        label: link.page.title.clone().into(),
                        hint: link.page.host().into(),
                        icon: Icon::Links,
                        action: Box::new(OpenSavedLink {
                            link: link.rel.clone(),
                        }),
                    })
                    .collect(),
            });
        }
        // The tags whose names match, once something is typed: first when it starts with
        // `#`, and otherwise after the rest.
        if !typed.is_empty() {
            let wanted = typed.trim_start_matches('#');
            let tags = if wanted.is_empty() {
                self.tags.iter().take(NOTES).collect()
            } else {
                rank::rank(
                    wanted,
                    self.tags.iter().map(|tag| (tag, tag.name.as_str())),
                    NOTES,
                )
                .into_iter()
                .map(|(tag, _)| tag)
                .collect::<Vec<_>>()
            };
            let tags = Group {
                heading: lang::common::tags(),
                rows: tags
                    .into_iter()
                    .map(|tag| Row {
                        label: format!("#{}", tag.name).into(),
                        hint: russmd_core::retagging::notes_and_links(tag.notes, tag.links).into(),
                        icon: Icon::Tag,
                        action: Box::new(ShowTag {
                            tag: tag.key.clone().into(),
                        }),
                    })
                    .collect(),
            };
            if typed.starts_with('#') {
                groups.insert(0, tags);
            } else {
                groups.push(tags);
            }
        }
        groups.retain(|group| !group.rows.is_empty());
        palette.groups = groups;
        palette.selected.set(Some(IndexPath::new(0)));
        cx.notify();
    }

    /// A row was chosen: the palette goes, the keyboard goes back to where it was, and
    /// the row's action is sent from there.
    fn palette_chosen(&mut self, index: IndexPath, window: &mut Window, cx: &mut Context<Self>) {
        let action = self.palette.as_ref().and_then(|palette| {
            let row = palette.groups.get(index.section)?.rows.get(index.row)?;
            Some(row.action.boxed_clone())
        });
        self.put_away_palette(true, window, cx);
        if let Some(action) = action {
            window.dispatch_action(action, cx);
        }
    }

    /// The palette, over a dimmed window. A click outside it, or `Esc` with nothing
    /// typed, puts it away.
    pub(super) fn render_palette(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let jump = self.palette.as_ref()?;
        let weak = cx.weak_entity();
        let mut command = Command::new(&jump.command)
            .filterable(false)
            .bordered(false)
            .placeholder(lang::commands::jump_to_a_note_or_run())
            .aria_label(lang::commands::jump_to_a_note_or_run())
            .max_h(px(336.))
            // The panel behind it has the colour and the corners; a background of the
            // list's own would be square and cover them.
            .bg(palette.bg.opacity(0.))
            .on_query({
                let weak = weak.clone();
                move |typed, _, cx| {
                    let _ = weak.update(cx, |this, cx| this.palette_typed(typed, cx));
                }
            })
            .on_select({
                let weak = weak.clone();
                let selected = jump.selected.clone();
                move |index, _, cx| {
                    selected.set(Some(index));
                    let _ = weak.update(cx, |_, cx| cx.notify());
                }
            })
            .on_confirm({
                let weak = weak.clone();
                move |index, window, cx| {
                    let _ = weak.update(cx, |this, cx| this.palette_chosen(index, window, cx));
                }
            })
            .on_cancel(|window, cx| window.dispatch_action(Box::new(ClosePalette), cx))
            .empty({
                let muted = palette.muted;
                move |_, _, _| {
                    div()
                        .py(px(22.))
                        .w_full()
                        .flex()
                        .justify_center()
                        .text_size(px(13.))
                        .text_color(muted)
                        .child(lang::commands::no_notes_or_commands_match())
                }
            });
        for (section, group) in jump.groups.iter().enumerate() {
            let rows = group.rows.iter().enumerate().map(|(at, row)| {
                let label = row.label.clone();
                let hint = row.hint.clone();
                let glyph = row.icon;
                let selected = jump.selected.clone();
                let here = IndexPath::new(at).section(section);
                let (fg, secondary, muted) = (palette.fg, palette.secondary, palette.muted);
                CommandItem::new()
                    .label(row.label.clone())
                    .child(move |_, _| {
                        // A sidebar row (the design document, section 7.1): 13-point text,
                        // weight 600 when selected, and its hint in `muted`.
                        let is_selected = selected.get() == Some(here);
                        div()
                            .flex()
                            .flex_1()
                            .min_w_0()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(13.))
                            .text_color(fg)
                            .font_weight(if is_selected {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .child(icon(glyph, 16., secondary))
                            .child(div().flex_1().min_w_0().truncate().child(label.clone()))
                            .child(
                                div()
                                    .flex_none()
                                    .max_w(px(220.))
                                    .truncate()
                                    .font_weight(FontWeight::NORMAL)
                                    .text_size(px(11.))
                                    .text_color(muted)
                                    .child(hint.clone()),
                            )
                    })
            });
            command = command.group(CommandGroup::new().label(group.heading).items(rows));
        }

        // The design document, section 9: 140 ms, or a plain 80 ms with Reduce Motion.
        let duration = motion::moving(140);
        let panel = div()
            .id("palette")
            .mt(px(TOP))
            .w(px(WIDTH))
            .max_w_full()
            .flex_none()
            .rounded(px(18.))
            // The capture panel's tint is made to sit over a blur, which GPUI gives a
            // window and not a part of one. Here it would sit over the notes
            // themselves, so the palette is solid, as the tint is with Reduce
            // Transparency on.
            .bg(palette.bg)
            .shadow(palette.panel_shadow())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(command);
        Some(
            div()
                .id("palette-scrim")
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_start()
                .justify_center()
                .px(px(24.))
                .bg(palette.scrim)
                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                    window.dispatch_action(Box::new(ClosePalette), cx);
                })
                .child(panel)
                .with_animation(
                    ("palette-fade", jump.showing),
                    Animation::new(duration).with_easing(ease_out_quint()),
                    |overlay, delta| overlay.opacity(delta),
                ),
        )
    }
}
