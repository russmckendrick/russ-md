//! A folder's icon, its colour and its description (the plan, section 3.22; the design document, section
//! 7.20): the panel they are given in, with the template its new notes begin from, and the
//! description over the note list. What is
//! kept is `core::folders`, held for the app by `crate::folders`.

use russmd_core::lang;
use std::path::{Path, PathBuf};

use gpui_kit::{
    Animation, AnimationExt, App, AppContext, Context, Entity, FocusHandle, FontWeight, Hsla,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Role, ScrollStrategy,
    SharedString, StatefulInteractiveElement, Styled, Subscription, UniformListScrollHandle,
    Window,
    component::FocusTrapElement,
    component::input::{Escape, Input, InputEvent, InputState},
    div, ease_out_quint, px, uniform_list,
};
use russmd_core::folder_icons;
use russmd_core::folders::Details;
use russmd_core::template;
use russmd_core::theme::Accent;

use super::{Selection, Workspace, icon, icon_at};
use crate::actions::{
    ChooseFolderColour, ChooseFolderIcon, ChooseFolderTemplate, CloseFolderPanel, CustomiseFolder,
    CustomiseShownFolder, FolderIconAbove, FolderIconBelow, NextFolderColour, NextFolderIcon,
    PreviousFolderColour, PreviousFolderIcon, SaveFolder,
};
use crate::assets::{Icon, folder_icon};
use crate::folders;
use crate::menus::{self, Entry};
use crate::motion;
use crate::settings_window::{button, button_labelled};
use crate::theme::{Palette, SANS};
use crate::tip;

/// The key contexts of the panel, and of the colours and the icons in it, where the arrow
/// keys choose.
pub const FOLDER_PANEL_CONTEXT: &str = "FolderPanel";
pub const FOLDER_COLOURS_CONTEXT: &str = "FolderColours";
pub const FOLDER_ICONS_CONTEXT: &str = "FolderIcons";

const WIDTH: f32 = 424.;
const TOP: f32 = 96.;
/// The icons: how many are in a row, the square each is in, and how far down the next row
/// is. Six rows are in sight.
const ACROSS: usize = 10;
const CELL: f32 = 36.;
const STRIDE: f32 = 38.;
const ROWS: f32 = 6.;
const SWATCH: f32 = 14.;

/// The panel while it is open.
pub(super) struct FolderPanel {
    folder: PathBuf,
    /// The icon chosen, by name. None is the plain folder.
    chosen: Option<SharedString>,
    /// The colour chosen for it. None is the neutral one.
    colour: Option<Accent>,
    /// The template chosen for new notes. None is an empty note.
    template: Option<PathBuf>,
    /// The icons that fit what is typed. None is the plain folder.
    offered: Vec<Option<&'static str>>,
    search: Entity<InputState>,
    description: Entity<InputState>,
    /// What the folder had when the panel opened.
    had: Details,
    scroll: UniformListScrollHandle,
    focus: FocusHandle,
    colours_focus: FocusHandle,
    icons_focus: FocusHandle,
    /// Where the keyboard was, and goes back to.
    back_to: Option<FocusHandle>,
    _subscriptions: Vec<Subscription>,
}

/// The icons that fit `typed`. The plain folder is first when nothing is typed, and when
/// "folder" is.
fn offered(typed: &str) -> Vec<Option<&'static str>> {
    let word = typed.trim().to_lowercase();
    let plain = "folder".starts_with(&word) || lang::folders::plain_folder().starts_with(&word);
    plain
        .then_some(None)
        .into_iter()
        .chain(folder_icons::find(typed).into_iter().map(Some))
        .collect()
}

impl FolderPanel {
    fn details(&self, cx: &App) -> Details {
        Details::new(
            self.chosen.as_deref(),
            self.description.read(cx).value().as_ref(),
        )
        .coloured(self.colour)
        .begun_from(self.template.clone())
    }

    fn at(&self) -> Option<usize> {
        self.offered
            .iter()
            .position(|name| *name == self.chosen.as_deref())
    }

    fn reveal(&self, at: usize) {
        self.scroll
            .scroll_to_item(at / ACROSS, ScrollStrategy::Nearest);
    }
}

impl Workspace {
    /// The icon of a folder in the sidebar.
    pub(super) fn folder_icon(&self, folder: &Path, cx: &App) -> SharedString {
        folder_icon(folders::get(&self.root, folder, cx).and_then(|said| said.icon.as_deref()))
    }

    /// The colour the user has given that icon.
    pub(super) fn folder_colour(&self, folder: &Path, cx: &App) -> Option<Accent> {
        folders::get(&self.root, folder, cx)?.colour
    }

    /// What the user has said a folder is for.
    pub(super) fn folder_description(&self, folder: &Path, cx: &App) -> Option<SharedString> {
        let said = folders::get(&self.root, folder, cx)?;
        said.description.clone().map(SharedString::from)
    }

    /// The template that new notes in a folder begin from. One that is no longer there is
    /// none.
    pub(super) fn folder_template(&self, folder: &Path, cx: &App) -> Option<PathBuf> {
        let template = folders::get(&self.root, folder, cx)?.template.clone()?;
        (self.is_template(&template) && self.library.note_at(&template).is_some())
            .then_some(template)
    }

    /// A template was renamed or moved: the folders whose notes begin from it go on so.
    pub(super) fn folder_templates_follow(&self, from: &Path, to: &Path, cx: &mut Context<Self>) {
        folders::change(cx, |folders| folders.template_moved(&self.root, from, to));
    }

    // ----- What a folder is given follows it -------------------------------------------

    pub(super) fn details_follow(&mut self, from: &Path, to: &Path, cx: &mut Context<Self>) {
        let root = self.root.clone();
        folders::change(cx, |folders| {
            let moved = folders.moved(&root, from, to);
            folders.template_moved(&root, from, to) || moved
        });
        if let Some(panel) = &mut self.folder_panel
            && let Ok(inside) = panel.folder.strip_prefix(from)
        {
            panel.folder = if inside.as_os_str().is_empty() {
                to.to_path_buf()
            } else {
                to.join(inside)
            };
        }
    }

    /// A folder has gone from the notes folder: to the Trash as the entry `id`, or without
    /// one, to the Finder's.
    pub(super) fn details_go(
        &mut self,
        folder: &Path,
        id: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = self.root.clone();
        folders::change(cx, |folders| match id {
            Some(id) => folders.trashed(&root, folder, id),
            None => folders.gone(&root, folder),
        });
        if self
            .folder_panel
            .as_ref()
            .is_some_and(|panel| panel.folder.starts_with(folder))
        {
            self.put_away_folder_panel(window, cx);
        }
    }

    pub(super) fn details_come_back(&self, id: &str, folder: &Path, cx: &mut Context<Self>) {
        folders::change(cx, |folders| folders.put_back(&self.root, id, folder));
    }

    // ----- The panel -------------------------------------------------------------------

    /// The folder on show, for the palette's command.
    pub(super) fn shown_folder(&self) -> Option<&Path> {
        match &self.selection {
            Selection::Folder(folder) => Some(folder),
            _ => None,
        }
    }

    pub(super) fn customise_shown_folder(
        &mut self,
        _: &CustomiseShownFolder,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(folder) = self.shown_folder().map(Path::to_path_buf) {
            self.customise_folder(&CustomiseFolder { folder }, window, cx);
        }
    }

    pub(super) fn customise_folder(
        &mut self,
        action: &CustomiseFolder,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let folder = action.folder.clone();
        let had = folders::get(&self.root, &folder, cx)
            .cloned()
            .unwrap_or_default();
        let back_to = match self.folder_panel.take() {
            Some(open) => open.back_to,
            None => window.focused(cx),
        };
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder(lang::folders::search_icons()));
        let hint = if self.is_collection(&action.folder) {
            lang::folders::what_this_collection_is_for()
        } else {
            lang::folders::what_this_folder_is_for()
        };
        let description = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(hint)
                .default_value(had.description.clone().unwrap_or_default())
        });
        search.update(cx, |search, cx| search.focus(window, cx));
        let subscriptions = vec![
            cx.subscribe_in(
                &search,
                window,
                |this, search, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => {
                        let typed = search.read(cx).value();
                        if let Some(panel) = &mut this.folder_panel {
                            panel.offered = offered(&typed);
                            panel.scroll.scroll_to_item(0, ScrollStrategy::Top);
                        }
                        cx.notify();
                    }
                    InputEvent::PressEnter { .. } => this.save_folder(&SaveFolder, window, cx),
                    InputEvent::Blur | InputEvent::Focus => {}
                },
            ),
            cx.subscribe_in(
                &description,
                window,
                |this, _, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        this.save_folder(&SaveFolder, window, cx);
                    }
                },
            ),
        ];
        let panel = FolderPanel {
            folder,
            chosen: had.icon.clone().map(SharedString::from),
            colour: had.colour,
            template: had.template.clone(),
            offered: offered(""),
            search,
            description,
            had,
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle(),
            colours_focus: cx.focus_handle().tab_stop(true),
            icons_focus: cx.focus_handle().tab_stop(true),
            back_to,
            _subscriptions: subscriptions,
        };
        if let Some(at) = panel.at() {
            panel.reveal(at);
        }
        self.folder_panel = Some(panel);
        cx.notify();
    }

    pub(super) fn close_folder_panel(
        &mut self,
        _: &CloseFolderPanel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.put_away_folder_panel(window, cx);
    }

    fn put_away_folder_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.folder_panel.take() else {
            return;
        };
        panel
            .back_to
            .unwrap_or_else(|| self.focus.clone())
            .focus(window, cx);
        cx.notify();
    }

    pub(super) fn save_folder(
        &mut self,
        _: &SaveFolder,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(panel) = &self.folder_panel else {
            return;
        };
        let (folder, details) = (panel.folder.clone(), panel.details(cx));
        let root = self.root.clone();
        folders::change(cx, |folders| folders.set(&root, &folder, details));
        self.put_away_folder_panel(window, cx);
    }

    pub(super) fn choose_folder_icon(
        &mut self,
        action: &ChooseFolderIcon,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(panel) = &mut self.folder_panel {
            panel.chosen = action.icon.clone();
            cx.notify();
        }
    }

    pub(super) fn choose_folder_colour(
        &mut self,
        action: &ChooseFolderColour,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(panel) = &mut self.folder_panel {
            panel.colour = action.colour;
            cx.notify();
        }
    }

    pub(super) fn choose_folder_template(
        &mut self,
        action: &ChooseFolderTemplate,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(panel) = &mut self.folder_panel {
            panel.template = action.template.clone();
            cx.notify();
        }
    }

    /// What new notes in the folder begin from. It is not there for the templates' own
    /// folder and for collections, whose notes are made in another way, or when there are
    /// no templates.
    fn render_folder_template(
        &self,
        panel: &FolderPanel,
        palette: &Palette,
    ) -> Option<impl IntoElement + use<>> {
        const EMPTY: &str = lang::folders::an_empty_note();
        let folder = &panel.folder;
        if self.is_template(folder) || folder.starts_with(&self.links_folder) {
            return None;
        }
        let templates = template::list(&self.library, &self.templates_folder);
        if templates.is_empty() {
            return None;
        }
        let chosen = panel.template.clone();
        let name = templates
            .iter()
            .find(|template| Some(&template.rel) == chosen.as_ref())
            .map_or(EMPTY.to_owned(), |template| template.name.clone());
        let label = SharedString::from(name.clone());
        let choose = button_labelled("folder-template", label, None, palette)
            .aria_label(SharedString::from(lang::folders::new_notes_begin_from(
                &name,
            )))
            .text_color(palette.fg)
            .flex()
            .items_center()
            .gap(px(6.))
            .child(icon(Icon::ChevronDown, 10., palette.secondary))
            .on_click(move |event, window, cx| {
                let mut entries = vec![
                    Entry::ticked(
                        EMPTY,
                        chosen.is_none(),
                        ChooseFolderTemplate { template: None },
                    ),
                    Entry::Separator,
                ];
                entries.extend(templates.iter().map(|template| {
                    let action = ChooseFolderTemplate {
                        template: Some(template.rel.clone()),
                    };
                    let on = Some(&template.rel) == chosen.as_ref();
                    Entry::ticked(template.name.clone(), on, action)
                }));
                menus::show(entries, event.position(), window, cx);
            });
        Some(
            div()
                .mt(px(14.))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.secondary)
                        .child(lang::folders::new_notes_begin_from_label()),
                )
                .child(choose),
        )
    }

    pub(super) fn previous_folder_colour(
        &mut self,
        _: &PreviousFolderColour,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_folder_colour(-1, cx);
    }

    pub(super) fn next_folder_colour(
        &mut self,
        _: &NextFolderColour,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_folder_colour(1, cx);
    }

    fn step_folder_colour(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(panel) = &mut self.folder_panel else {
            return;
        };
        let at = colours().position(|colour| colour == panel.colour);
        if let Some(to) = at.unwrap_or_default().checked_add_signed(by)
            && let Some(colour) = colours().nth(to)
        {
            panel.colour = colour;
            cx.notify();
        }
    }

    pub(super) fn previous_folder_icon(
        &mut self,
        _: &PreviousFolderIcon,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_folder_icon(-1, cx);
    }

    pub(super) fn next_folder_icon(
        &mut self,
        _: &NextFolderIcon,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_folder_icon(1, cx);
    }

    pub(super) fn folder_icon_above(
        &mut self,
        _: &FolderIconAbove,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_folder_icon(-(ACROSS as isize), cx);
    }

    pub(super) fn folder_icon_below(
        &mut self,
        _: &FolderIconBelow,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_folder_icon(ACROSS as isize, cx);
    }

    /// Chooses the icon `by` places on. With the chosen one not on offer, the first.
    fn step_folder_icon(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(panel) = &mut self.folder_panel else {
            return;
        };
        let to = match panel.at() {
            Some(at) => at.checked_add_signed(by),
            None => Some(0),
        };
        if let Some(to) = to
            && let Some(name) = panel.offered.get(to)
        {
            panel.chosen = name.map(SharedString::from);
            panel.reveal(to);
            cx.notify();
        }
    }

    /// The panel, over a dimmed window. A click outside it puts it away if nothing in it
    /// has been changed.
    pub(super) fn render_folder_panel(
        &self,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let panel = self.folder_panel.as_ref()?;
        let name = panel
            .folder
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let header = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .h(px(28.))
            .mb(px(12.))
            .child(icon_at(
                folder_icon(panel.chosen.as_deref()),
                20.,
                drawn_in(panel.colour, palette.secondary, palette),
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(SANS)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(17.))
                    .child(name.clone()),
            )
            .child(render_colours(panel, palette, window));
        let search = field(palette)
            .h(px(28.))
            .mb(px(8.))
            .child(icon(Icon::Search, 14., palette.muted))
            .child(plain_input(&panel.search, lang::folders::search_icons()));
        let description = field(palette)
            .h(px(30.))
            .child(plain_input(&panel.description, lang::common::description()));
        let footer = div()
            .flex()
            .justify_end()
            .gap(px(8.))
            .mt(px(16.))
            .child(button(
                "folder-cancel",
                lang::common::cancel(),
                Some(Box::new(CloseFolderPanel)),
                palette,
            ))
            .child(button(
                "folder-save",
                lang::common::save(),
                Some(Box::new(SaveFolder)),
                palette,
            ));
        let outside = cx.listener(|this, _, window, cx| {
            let unchanged = this
                .folder_panel
                .as_ref()
                .is_some_and(|panel| panel.details(cx) == panel.had);
            if unchanged {
                this.put_away_folder_panel(window, cx);
            }
            cx.stop_propagation();
        });
        let sheet = div()
            .id("folder-panel")
            .role(Role::Group)
            .aria_label(lang::folders::customise(&name))
            .key_context(FOLDER_PANEL_CONTEXT)
            // From a text field, which has keys of its own.
            .on_action(|_: &Escape, window, cx| {
                window.dispatch_action(Box::new(CloseFolderPanel), cx);
            })
            .mt(px(TOP))
            .w(px(WIDTH))
            .max_w_full()
            .flex_none()
            .flex()
            .flex_col()
            .p(px(16.))
            .rounded(px(18.))
            .bg(palette.bg)
            .shadow(palette.panel_shadow())
            .text_color(palette.fg)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(header)
            .child(search)
            .child(self.render_folder_icons(panel, palette, window, cx))
            .child(
                div()
                    .mt(px(12.))
                    .mb(px(6.))
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.secondary)
                    .child(lang::common::description()),
            )
            .child(description)
            .children(self.render_folder_template(panel, palette))
            .child(footer)
            .focus_trap("folder-panel", &panel.focus);
        Some(
            div()
                .id("folder-scrim")
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_start()
                .justify_center()
                .px(px(24.))
                .bg(palette.scrim)
                .on_mouse_down(MouseButton::Left, outside)
                .child(sheet)
                .with_animation(
                    "folder-panel-fade",
                    Animation::new(motion::moving(140)).with_easing(ease_out_quint()),
                    |overlay, delta| overlay.opacity(delta),
                ),
        )
    }

    fn render_folder_icons(
        &self,
        panel: &FolderPanel,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ringed = panel.icons_focus.is_focused(window) && window.last_input_was_keyboard();
        let grid = div()
            .id("folder-icons")
            .role(Role::Group)
            .aria_label(lang::folders::icons())
            .key_context(FOLDER_ICONS_CONTEXT)
            .track_focus(&panel.icons_focus)
            .h(px(ROWS * STRIDE - 2.));
        if panel.offered.is_empty() {
            return grid
                .flex()
                .justify_center()
                .pt(px(24.))
                .text_size(px(12.5))
                .text_color(palette.muted)
                .child(lang::folders::no_icons_match());
        }
        let palette = palette.clone();
        grid.child(
            uniform_list(
                "folder-icon-rows",
                panel.offered.len().div_ceil(ACROSS),
                cx.processor(move |this, rows: std::ops::Range<usize>, _, _| {
                    let Some(panel) = &this.folder_panel else {
                        return Vec::new();
                    };
                    rows.map(|row| {
                        let start = row * ACROSS;
                        let cells = (start..start + ACROSS).map(|at| {
                            // An empty place keeps the last row's icons in their columns.
                            let Some(name) = panel.offered.get(at).copied() else {
                                return div().size(px(CELL)).into_any_element();
                            };
                            let on = name == panel.chosen.as_deref();
                            icon_cell(at, name, on, on && ringed, panel.colour, &palette)
                                .into_any_element()
                        });
                        div()
                            .h(px(STRIDE))
                            .w_full()
                            .flex()
                            .justify_between()
                            .children(cells)
                    })
                    .collect()
                }),
            )
            .track_scroll(&panel.scroll)
            .size_full(),
        )
    }

    /// What the folder on show is for, over its notes.
    pub(super) fn render_folder_description(
        &self,
        palette: &Palette,
        cx: &App,
    ) -> Option<impl IntoElement + use<>> {
        if self.search.is_some() {
            return None;
        }
        let description = self.folder_description(self.shown_folder()?, cx)?;
        Some(
            div()
                .id("folder-description")
                .flex_none()
                .px(px(12.))
                .pb(px(10.))
                .text_size(px(12.5))
                .line_height(px(18.))
                .text_color(palette.secondary)
                .line_clamp(3)
                .text_ellipsis()
                .child(description),
        )
    }
}

/// The colours an icon can have: the neutral one, then the accents.
fn colours() -> impl Iterator<Item = Option<Accent>> {
    std::iter::once(None).chain(Accent::ALL.into_iter().map(Some))
}

fn drawn_in(colour: Option<Accent>, neutral: Hsla, palette: &Palette) -> Hsla {
    colour.map_or(neutral, |colour| palette.folder_colour(colour))
}

/// The colours, as the settings show the accents.
fn render_colours(
    panel: &FolderPanel,
    palette: &Palette,
    window: &Window,
) -> impl IntoElement + use<> {
    let ringed = panel.colours_focus.is_focused(window) && window.last_input_was_keyboard();
    let swatches = colours().enumerate().map(|(index, colour)| {
        let on = colour == panel.colour;
        let label = colour.map_or(lang::folders::no_colour(), Accent::label);
        div()
            .id(("folder-colour", index))
            .role(Role::RadioButton)
            .aria_label(label)
            .aria_selected(on)
            .p(px(2.))
            .rounded_full()
            .border_2()
            .border_color(if on {
                palette.fg
            } else {
                palette.bg.opacity(0.)
            })
            .child(div().size(px(SWATCH)).rounded_full().bg(drawn_in(
                colour,
                palette.secondary,
                palette,
            )))
            .tooltip(tip::plain(label))
            .on_click(move |_, window, cx| {
                window.dispatch_action(Box::new(ChooseFolderColour { colour }), cx);
            })
    });
    div()
        .id("folder-colours")
        .role(Role::Group)
        .aria_label(lang::folders::colour())
        .key_context(FOLDER_COLOURS_CONTEXT)
        .track_focus(&panel.colours_focus)
        .flex()
        .flex_none()
        .items_center()
        .rounded_full()
        .border_2()
        .border_color(if ringed {
            palette.focus_ring
        } else {
            palette.bg.opacity(0.)
        })
        .children(swatches)
}

fn icon_cell(
    at: usize,
    name: Option<&'static str>,
    on: bool,
    ringed: bool,
    colour: Option<Accent>,
    palette: &Palette,
) -> impl IntoElement + use<> {
    let label = SharedString::from(match name {
        Some(name) => folder_icons::label(name),
        None => lang::folders::plain_folder().to_owned(),
    });
    let hover = palette.hover;
    let cell = div()
        .id(("folder-icon", at))
        .role(Role::RadioButton)
        .aria_label(label.clone())
        .aria_selected(on)
        .size(px(CELL))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .border_2()
        .border_color(if ringed {
            palette.focus_ring
        } else {
            palette.bg.opacity(0.)
        })
        .child(icon_at(
            folder_icon(name),
            18.,
            if on {
                drawn_in(colour, palette.fg, palette)
            } else {
                palette.secondary
            },
        ))
        .tooltip(tip::words(label))
        .on_click(move |_, window, cx| {
            let icon = name.map(SharedString::from);
            window.dispatch_action(Box::new(ChooseFolderIcon { icon }), cx);
        });
    if on {
        cell.bg(palette.selection)
    } else {
        cell.hover(move |style| style.bg(hover))
    }
}

pub(super) fn field(palette: &Palette) -> gpui_kit::Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .px(px(9.))
        .rounded(px(8.))
        .bg(palette.field)
}

pub(super) fn plain_input(
    input: &Entity<InputState>,
    label: &'static str,
) -> impl IntoElement + use<> {
    div().flex_1().min_w_0().child(
        Input::new(input)
            .aria_label(label)
            .appearance(false)
            .bordered(false)
            .px_0()
            .py_0()
            .h_5()
            .text_size(px(13.)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plain_folder_is_offered_until_something_else_is_typed() {
        assert_eq!(offered("").first(), Some(&None));
        assert_eq!(offered("fold").first(), Some(&None));
        assert_eq!(offered("briefcase").first(), Some(&Some("briefcase")));
        assert!(offered("zzzz").is_empty());
    }
}
