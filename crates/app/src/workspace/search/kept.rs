//! Searches that are kept (the plan, decision 67 and section 3.8; the design document,
//! section 7.9): the button in the search field, the sheet where one is named, and their
//! section of the sidebar. They are in the settings, since they are words and not notes.

use gpui_kit::{
    Animation, AnimationExt, AnyElement, App, AppContext, Context, Entity, FocusHandle, FontWeight,
    InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, Role,
    SharedString, StatefulInteractiveElement, Styled, Subscription, Window,
    component::FocusTrapElement,
    component::input::{Escape, Input, InputEvent, InputState},
    div, ease_out_quint,
    prelude::FluentBuilder,
    px,
};
use russmd_core::lang;
use russmd_core::settings::KeptSearch;

use super::super::{RowStyle, Selection, TREE_ROW, Workspace, icon};
use crate::actions::{
    CloseKeepSearch, KeepSearch, RemoveSearch, RenameSearch, SaveSearch, SearchNotes, ShowSearch,
};
use crate::assets::Icon;
use crate::menus::{self, Entry};
use crate::motion;
use crate::session::Session;
use crate::settings_window::button;
use crate::theme::{Palette, SANS};
use crate::tip;

pub const KEEP_SEARCH_CONTEXT: &str = "KeepSearch";

const WIDTH: f32 = 380.;
const TOP: f32 = 96.;

/// The sheet while it is open.
pub(in crate::workspace) struct KeepSearchPanel {
    words: String,
    /// It is kept already, and is being given another name.
    renaming: bool,
    input: Entity<InputState>,
    /// The name in it to begin with.
    had: SharedString,
    focus: FocusHandle,
    back_to: Option<FocusHandle>,
    _subscription: Subscription,
}

impl Workspace {
    fn is_kept(words: &str, cx: &App) -> bool {
        Session::global(cx).settings.kept_search(words).is_some()
    }

    /// The button in the search field: keeps what is typed, or keeps it no more.
    pub(super) fn render_keep_button(
        &self,
        typed: &str,
        palette: &Palette,
        cx: &App,
    ) -> Option<impl IntoElement + use<>> {
        let words = typed.trim().to_owned();
        if words.is_empty() {
            return None;
        }
        let kept = Self::is_kept(&words, cx);
        let label = if kept {
            lang::search::remove_from_searches()
        } else {
            lang::search::keep_this_search()
        };
        let hover = palette.hover;
        let colour = if kept { palette.fg } else { palette.muted };
        Some(
            div()
                .id("search-keep")
                .role(Role::Button)
                .aria_label(label)
                .size(px(18.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.))
                .hover(move |style| style.bg(hover))
                .child(icon(
                    if kept { Icon::Kept } else { Icon::Keep },
                    12.,
                    colour,
                ))
                .tooltip(tip::plain(label))
                .on_click(move |_, window, cx| {
                    let words = words.clone().into();
                    if kept {
                        window.dispatch_action(Box::new(RemoveSearch { words }), cx);
                    } else {
                        window.dispatch_action(Box::new(KeepSearch), cx);
                    }
                }),
        )
    }

    /// Shows what a kept search finds now.
    pub(in crate::workspace) fn show_search(
        &mut self,
        action: &ShowSearch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let words = action.words.to_string();
        self.select(Selection::Search(words.clone()), window, cx);
        self.search_notes(&SearchNotes, window, cx);
        self.search_for(words, window, cx);
    }

    /// What is searched for is no longer the kept search that is selected.
    pub(super) fn leave_kept_search(&mut self, cx: &mut Context<Self>) {
        let typed = self.search.as_ref().map(|search| search.typed.trim());
        if let Selection::Search(words) = &self.selection
            && typed != Some(words.as_str())
        {
            self.selection = Selection::AllNotes;
            self.refresh_list(None, cx);
        }
    }

    pub(in crate::workspace) fn keep_search(
        &mut self,
        _: &KeepSearch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(words) = self
            .search
            .as_ref()
            .map(|search| search.typed.trim().to_owned())
            .filter(|words| !words.is_empty())
        else {
            return;
        };
        let name = words.clone();
        self.open_keep_search(words, name, window, cx);
    }

    pub(in crate::workspace) fn rename_search(
        &mut self,
        action: &RenameSearch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let settings = &Session::global(cx).settings;
        if let Some(kept) = settings.kept_search(&action.words).cloned() {
            self.open_keep_search(kept.words, kept.name, window, cx);
        }
    }

    fn open_keep_search(
        &mut self,
        words: String,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let back_to = match self.keep_search.take() {
            Some(open) => open.back_to,
            None => window.focused(cx),
        };
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(lang::search::name_of_the_search())
                .default_value(name)
        });
        input.update(cx, |input, cx| {
            input.select_all(window, cx);
            input.focus(window, cx);
        });
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => this.save_search(&SaveSearch, window, cx),
                InputEvent::Change => cx.notify(),
                InputEvent::Blur | InputEvent::Focus => {}
            },
        );
        self.keep_search = Some(KeepSearchPanel {
            renaming: Self::is_kept(&words, cx),
            words,
            had: input.read(cx).value(),
            input,
            focus: cx.focus_handle(),
            back_to,
            _subscription: subscription,
        });
        cx.notify();
    }

    pub(in crate::workspace) fn close_keep_search(
        &mut self,
        _: &CloseKeepSearch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(panel) = self.keep_search.take() {
            panel
                .back_to
                .unwrap_or_else(|| self.focus.clone())
                .focus(window, cx);
            cx.notify();
        }
    }

    pub(in crate::workspace) fn save_search(
        &mut self,
        _: &SaveSearch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(panel) = &self.keep_search else {
            return;
        };
        let name = panel.input.read(cx).value().to_string();
        let words = panel.words.clone();
        Session::change(cx, |session| session.settings.keep_search(&name, &words));
        crate::layout::change(cx, |layout| layout.searches_closed = false);
        self.close_keep_search(&CloseKeepSearch, window, cx);
        // Its row is the one that is selected, while it is what is searched for.
        if self
            .search
            .as_ref()
            .is_some_and(|search| search.typed.trim() == words)
        {
            self.selection = Selection::Search(words);
            self.refresh_list(None, cx);
        }
    }

    pub(in crate::workspace) fn remove_search(
        &mut self,
        action: &RemoveSearch,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let words = action.words.clone();
        Session::change(cx, |session| session.settings.drop_search(&words));
        if self.selection == Selection::Search(words.to_string()) {
            self.selection = Selection::AllNotes;
            self.refresh_list(None, cx);
        }
        cx.notify();
    }

    /// The rows of the kept searches, in the order they were kept.
    pub(in crate::workspace) fn render_kept_searches(
        &self,
        searches: &[KeptSearch],
        palette: &Palette,
    ) -> gpui_kit::Div {
        let rows = searches.iter().enumerate().map(|(id, search)| {
            let words = SharedString::from(search.words.clone());
            let selected = self.selection == Selection::Search(search.words.clone());
            let show = ShowSearch {
                words: words.clone(),
            };
            let colour = if selected {
                palette.accent
            } else {
                palette.secondary
            };
            // A name says less than the words, which are then in the tooltip.
            let named = search.name != search.words;
            div()
                .id(("kept-search", id))
                .role(Role::Button)
                .aria_label(SharedString::from(lang::search::said_search(&search.name)))
                .aria_selected(selected)
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .pl(px(23.))
                .pr(px(8.))
                .h(px(TREE_ROW))
                .rounded(px(7.))
                .text_size(px(13.))
                .text_color(palette.fg)
                .map_selected(selected, palette)
                .child(icon(Icon::Search, 16., colour))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(search.name.clone()),
                )
                .when(named, |row| row.tooltip(tip::words(words.clone())))
                .on_click(move |_, window, cx| {
                    window.dispatch_action(Box::new(show.clone()), cx);
                })
                .on_mouse_down(
                    MouseButton::Right,
                    move |event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        let entries = vec![
                            Entry::item(
                                lang::search::rename(),
                                RenameSearch {
                                    words: words.clone(),
                                },
                            ),
                            Entry::item(
                                lang::common::remove(),
                                RemoveSearch {
                                    words: words.clone(),
                                },
                            ),
                        ];
                        menus::show(entries, event.position, window, cx);
                    },
                )
        });
        div().flex().flex_col().gap(px(2.)).children(rows)
    }

    /// The sheet, over a dimmed window.
    pub(in crate::workspace) fn render_keep_search(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let panel = self.keep_search.as_ref()?;
        let title = if panel.renaming {
            lang::search::rename_this_search()
        } else {
            lang::search::keep_this_search_label()
        };
        let field = div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(30.))
            .px(px(9.))
            .rounded(px(8.))
            .bg(palette.field)
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(&panel.input)
                        .aria_label(lang::search::name_of_the_search())
                        .appearance(false)
                        .bordered(false)
                        .px_0()
                        .py_0()
                        .h_5()
                        .text_size(px(13.)),
                ),
            );
        let footer = div()
            .flex()
            .justify_end()
            .gap(px(8.))
            .mt(px(14.))
            .child(button(
                "keep-search-cancel",
                lang::common::cancel(),
                Some(Box::new(CloseKeepSearch)),
                palette,
            ))
            .child(button(
                "keep-search-save",
                if panel.renaming {
                    lang::common::rename()
                } else {
                    lang::search::keep()
                },
                Some(Box::new(SaveSearch)),
                palette,
            ));
        let outside = cx.listener(|this, _, window, cx| {
            // A click outside loses nothing that was typed.
            let unchanged = this
                .keep_search
                .as_ref()
                .is_some_and(|panel| panel.input.read(cx).value() == panel.had);
            if unchanged {
                this.close_keep_search(&CloseKeepSearch, window, cx);
            }
            cx.stop_propagation();
        });
        let sheet = div()
            .id("keep-search")
            .role(Role::Group)
            .aria_label(title)
            .key_context(KEEP_SEARCH_CONTEXT)
            // From a text field, which has keys of its own.
            .on_action(|_: &Escape, window, cx| {
                window.dispatch_action(Box::new(CloseKeepSearch), cx);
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
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .h(px(28.))
                    .mb(px(10.))
                    .child(icon(Icon::Search, 18., palette.secondary))
                    .child(
                        div()
                            .font_family(SANS)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(17.))
                            .child(title),
                    ),
            )
            .child(field)
            .child(
                div()
                    .mt(px(8.))
                    .px(px(9.))
                    .text_size(px(12.5))
                    .text_color(palette.secondary)
                    .child(lang::search::looks_for(&panel.words)),
            )
            .child(footer)
            .focus_trap("keep-search", &panel.focus);
        Some(
            div()
                .id("keep-search-scrim")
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
                    "keep-search-fade",
                    Animation::new(motion::moving(140)).with_easing(ease_out_quint()),
                    |overlay, delta| overlay.opacity(delta),
                )
                .into_any_element(),
        )
    }
}
