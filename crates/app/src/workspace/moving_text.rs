//! Merging a note into another, and moving what is selected to a note of its own (the plan,
//! section 3.7; the design document, section 7.23.2): the two sheets that ask where the text
//! goes. What becomes of it and of the links is `core::text_moves`, worked out off the main
//! thread, and the writing is a job in the filing queue, so that it can be taken back.

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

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
use russmd_core::index::Index;
use russmd_core::text_moves::{self, Offered, TextMove};
use russmd_core::theme::Status;
use russmd_core::{Result, lang, note};

use super::filing::Job;
use super::{Mode, Workspace, icon};
use crate::actions::{
    ChooseMergeInto, CloseMerge, CloseNewNoteName, MergeInto, MergeIntoChosen, MergeNote,
    MoveSelected, MoveText, MoveToNewNote, NextMergeChoice, PreviousMergeChoice,
};
use crate::assets::Icon;
use crate::settings_window::button_labelled;
use crate::theme::{Palette, SANS};
use crate::{motion, note_window};

pub const MERGE_CONTEXT: &str = "Merge";
/// The keys that choose from the list while the field has the keyboard.
pub const MERGE_KEYS: &str = "Merge > Input";
pub const NEW_NOTE_NAME_CONTEXT: &str = "NewNoteName";

const WIDTH: f32 = 480.;
const TOP: f32 = 96.;
/// How many notes the sheet offers, and how many things it names that are left behind.
const OFFERED: usize = 7;
const LEFT: usize = 5;
/// How wide the names of those are.
const NAMES: f32 = 72.;
/// How often it looks whether what was asked for before is done, and for how long.
const LOOK_AGAIN: Duration = Duration::from_millis(15);
const WAIT_AT_MOST: Duration = Duration::from_secs(5);

/// The sheet that merges a note, while it is open.
pub(super) struct MergePanel {
    note: PathBuf,
    /// What the note is called.
    name: String,
    /// What is in its front matter, which is not added to the other.
    left: Vec<(String, String)>,
    input: Entity<InputState>,
    offered: Vec<Offered>,
    chosen: Option<usize>,
    focus: FocusHandle,
    back_to: Option<FocusHandle>,
    _subscription: Subscription,
}

/// The sheet that names the note that what is selected goes to, while it is open.
pub(super) struct NewNoteName {
    from: PathBuf,
    /// What the note said when it was opened, and what was selected in it.
    text: SharedString,
    range: Range<usize>,
    input: Entity<InputState>,
    /// The title that was offered.
    offered: SharedString,
    focus: FocusHandle,
    back_to: Option<FocusHandle>,
    _subscription: Subscription,
}

impl Workspace {
    // ----- Merging -----------------------------------------------------------------------

    pub(super) fn merge_into(
        &mut self,
        _: &MergeInto,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(note) = self.one_note() {
            self.merge_note(&MergeNote { note }, window, cx);
        }
    }

    /// Opens the sheet that asks for the note to add another to.
    pub(super) fn merge_note(
        &mut self,
        action: &MergeNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let note = &action.note;
        let Some(name) = self.library.note_at(note).map(|note| note.title.clone()) else {
            return;
        };
        if self.is_template(note) {
            return;
        }
        let is_open = self
            .doc
            .as_ref()
            .is_some_and(|doc| doc.place.key() == note.as_path());
        let text = if is_open {
            Some(self.text.as_ref())
        } else {
            self.index.text(note)
        };
        let left = text.map(text_moves::left_behind).unwrap_or_default();
        let back_to = match self.merge.take() {
            Some(open) => open.back_to,
            None => window.focused(cx),
        };
        let hint = lang::moving_text::name_of_the_note();
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        input.update(cx, |input, cx| input.focus(window, cx));
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => this.offer_merges(cx),
                InputEvent::PressEnter { .. } => {
                    this.merge_into_chosen(&MergeIntoChosen, window, cx);
                }
                InputEvent::Blur | InputEvent::Focus => {}
            },
        );
        self.merge = Some(MergePanel {
            note: note.clone(),
            name,
            left,
            input,
            offered: Vec::new(),
            chosen: None,
            focus: cx.focus_handle(),
            back_to,
            _subscription: subscription,
        });
        self.offer_merges(cx);
    }

    /// Lists the notes that match what is typed. The best of them is chosen, and none while
    /// nothing is typed, so that `↩` alone does nothing.
    fn offer_merges(&mut self, cx: &mut Context<Self>) {
        let Some(panel) = &self.merge else {
            return;
        };
        let typed = panel.input.read(cx).value();
        let (library, templates) = (&self.library, &self.templates_folder);
        let offered = text_moves::offered(library, templates, &panel.note, &typed, OFFERED);
        if let Some(panel) = &mut self.merge {
            panel.chosen = (!typed.trim().is_empty() && !offered.is_empty()).then_some(0);
            panel.offered = offered;
        }
        cx.notify();
    }

    pub(super) fn next_merge_choice(
        &mut self,
        _: &NextMergeChoice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(panel) = &self.merge {
            let nth = panel.chosen.map_or(0, |chosen| chosen + 1);
            self.choose_merge_into(&ChooseMergeInto { nth }, window, cx);
        }
    }

    pub(super) fn previous_merge_choice(
        &mut self,
        _: &PreviousMergeChoice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(panel) = &self.merge {
            let nth = panel.chosen.map_or(0, |chosen| chosen.saturating_sub(1));
            self.choose_merge_into(&ChooseMergeInto { nth }, window, cx);
        }
    }

    pub(super) fn choose_merge_into(
        &mut self,
        action: &ChooseMergeInto,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(panel) = &mut self.merge
            && action.nth < panel.offered.len()
        {
            panel.chosen = Some(action.nth);
            cx.notify();
        }
    }

    pub(super) fn close_merge(
        &mut self,
        _: &CloseMerge,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(panel) = self.merge.take() {
            panel
                .back_to
                .unwrap_or_else(|| self.focus.clone())
                .focus(window, cx);
            cx.notify();
        }
    }

    /// Adds the note to the one that is chosen, as a job that can be taken back.
    pub(super) fn merge_into_chosen(
        &mut self,
        _: &MergeIntoChosen,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(panel) = &self.merge else {
            return;
        };
        let Some(into) = panel.chosen.and_then(|nth| panel.offered.get(nth)) else {
            return;
        };
        let (from, into) = (panel.note.clone(), into.rel.clone());
        self.close_merge(&CloseMerge, window, cx);
        self.work_out_move(window, cx, move |root, index| {
            text_moves::merge(root, index, &from, &into)
        });
    }

    // ----- Moving what is selected ---------------------------------------------------------

    /// Whether something is selected in the note that could be moved to one of its own.
    pub(super) fn can_move_selected(&self, cx: &App) -> bool {
        let is_note = |note: &Path| !self.is_template(note) && !self.is_unwritten();
        self.mode == Mode::Edit
            && self.outside.is_none()
            && self.open.as_deref().is_some_and(is_note)
            && self.doc.as_ref().is_some_and(|doc| !doc.busy)
            && !self.editor.read(cx).selected_range().is_empty()
    }

    /// Asks for the title of the note that what is selected is to go to, in the main window.
    pub(super) fn move_to_new_note(
        &mut self,
        _: &MoveToNewNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(note) = self.open.clone().filter(|_| self.can_move_selected(cx)) else {
            return;
        };
        let editor = self.editor.read(cx);
        let action = MoveText {
            note,
            text: editor.value(),
            range: editor.selected_range(),
        };
        if text_moves::passage(&action.text, action.range.clone()).is_none() {
            let title = lang::moving_text::nothing_was_moved();
            let said = lang::moving_text::a_notes_title_and_front_matter();
            self.call_out(Status::Info, title, said, None, cx);
            return;
        }
        window.dispatch_action(Box::new(action), cx);
    }

    pub(super) fn move_text(
        &mut self,
        action: &MoveText,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(passage) = text_moves::passage(&action.text, action.range.clone()) else {
            return;
        };
        let offered = SharedString::from(passage.title.unwrap_or_default());
        let back_to = match self.new_note_name.take() {
            Some(open) => open.back_to,
            None => window.focused(cx),
        };
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(lang::moving_text::title_of_the_new_note())
                .default_value(offered.clone())
        });
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => cx.notify(),
                InputEvent::PressEnter { .. } => this.move_selected(&MoveSelected, window, cx),
                InputEvent::Blur | InputEvent::Focus => {}
            },
        );
        self.new_note_name = Some(NewNoteName {
            from: action.note.clone(),
            text: action.text.clone(),
            range: action.range.clone(),
            input,
            offered,
            focus: cx.focus_handle(),
            back_to,
            _subscription: subscription,
        });
        cx.notify();
    }

    pub(super) fn close_new_note_name(
        &mut self,
        _: &CloseNewNoteName,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(panel) = self.new_note_name.take() {
            panel
                .back_to
                .unwrap_or_else(|| self.focus.clone())
                .focus(window, cx);
            cx.notify();
        }
    }

    /// The title that is typed, if a note can have it.
    fn typed_title(&self, cx: &App) -> Option<String> {
        let typed = self.new_note_name.as_ref()?.input.read(cx).value();
        let typed = typed.trim();
        note::file_stem(typed).is_some().then(|| typed.to_owned())
    }

    /// Moves it, as a job that can be taken back.
    pub(super) fn move_selected(
        &mut self,
        _: &MoveSelected,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(title) = self.typed_title(cx) else {
            return;
        };
        let Some(panel) = &self.new_note_name else {
            return;
        };
        let (from, text, range) = (panel.from.clone(), panel.text.clone(), panel.range.clone());
        let daily = self.daily_folder.clone();
        self.close_new_note_name(&CloseNewNoteName, window, cx);
        self.work_out_move(window, cx, move |root, index| {
            text_moves::to_new_note(root, index, &daily, (&from, &text), range, &title)
        });
    }

    // ----- What both do ----------------------------------------------------------------------

    /// Works out what moving text comes to and asks for it to be done, once what is being
    /// typed has been saved and what was asked for before is done and has been read.
    fn work_out_move(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(&Path, &Index) -> Result<TextMove> + Send + 'static,
    ) {
        // The sidebar has the keyboard, so that `⌘Z` takes the whole change back.
        if crate::layout::get(cx).sidebar {
            self.columns.sidebar.focus(window, cx);
        }
        let mut saves = note_window::save_all(cx);
        saves.push(self.saved_now(window, cx));
        cx.spawn_in(window, async move |this, cx| {
            for save in saves {
                save.await;
            }
            let since = Instant::now();
            while since.elapsed() < WAIT_AT_MOST
                && let Ok(false) = this.read_with(cx, |this, _| this.is_settled())
            {
                cx.background_executor().timer(LOOK_AGAIN).await;
            }
            let with = this.read_with(cx, |this, _| (this.root.clone(), this.index.clone()));
            let Ok((root, index)) = with else {
                return;
            };
            let moved = cx
                .background_spawn(async move { work(&root, &index) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match moved {
                Ok(moved) => this.file(Job::MoveText(moved), window, cx),
                Err(error) => this.report(&error, cx),
            });
        })
        .detach();
    }

    // ----- The sheets --------------------------------------------------------------------------

    pub(super) fn render_merge(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let panel = self.merge.as_ref()?;
        let title = SharedString::from(lang::moving_text::merge_of(&panel.name));
        let into = panel.chosen.and_then(|nth| panel.offered.get(nth));
        let said = text_moves::merge_words(into.map(|into| into.name.as_str()));
        let rows = panel
            .offered
            .iter()
            .enumerate()
            .map(|(nth, note)| render_offered(nth, note, panel.chosen == Some(nth), palette));
        let is_typed = !panel.input.read(cx).value().trim().is_empty();
        let none = (panel.offered.is_empty() && is_typed).then(|| {
            div()
                .px(px(9.))
                .py(px(5.))
                .text_size(px(12.5))
                .text_color(palette.muted)
                .child(lang::moving_text::no_note_is_called_that())
        });
        let (left, more) = text_moves::first_of(&panel.left, LEFT);
        let left = (!left.is_empty()).then(|| {
            let more = (more > 0).then(|| {
                let more = lang::moving_text::more_fields(more);
                div().text_color(palette.muted).child(more)
            });
            words(palette)
                .mt(px(10.))
                .pt(px(10.))
                .border_t(px(1.))
                .border_color(palette.hairline)
                .child(lang::moving_text::its_front_matter_goes_to_the())
                .children(left.iter().map(|(name, value)| {
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex_none()
                                .w(px(NAMES))
                                .truncate()
                                .text_color(palette.muted)
                                .child(name.clone()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_color(palette.fg)
                                .child(value.clone()),
                        )
                }))
                .children(more)
        });
        let footer = footer([
            button_labelled(
                "merge-cancel",
                lang::common::cancel().into(),
                Some(Box::new(CloseMerge)),
                palette,
            )
            .into_any_element(),
            button_labelled(
                "merge-merge",
                lang::moving_text::merge_into_step().into(),
                into.map(|_| Box::new(MergeIntoChosen) as _),
                palette,
            )
            .into_any_element(),
        ]);
        let outside = cx.listener(move |this, _: &MouseDownEvent, window, cx| {
            // A click outside loses nothing that was typed.
            if !is_typed {
                this.close_merge(&CloseMerge, window, cx);
            }
            cx.stop_propagation();
        });
        let sheet = sheet("merge", title, palette)
            .key_context(MERGE_CONTEXT)
            // From a text field, which has keys of its own.
            .on_action(|_: &Escape, window, cx| {
                window.dispatch_action(Box::new(CloseMerge), cx);
            })
            .child(field(
                &panel.input,
                lang::moving_text::name_of_the_note(),
                palette,
            ))
            .child(
                div()
                    .mt(px(8.))
                    .flex()
                    .flex_col()
                    .children(rows)
                    .children(none),
            )
            .child(words(palette).mt(px(8.)).child(said))
            .children(left)
            .child(footer)
            .focus_trap("merge", &panel.focus);
        Some(over("merge", sheet, palette, outside))
    }

    pub(super) fn render_new_note_name(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let panel = self.new_note_name.as_ref()?;
        let typed = panel.input.read(cx).value();
        let title = SharedString::from(lang::moving_text::move_to_new_note_step());
        let (daily, from) = (self.daily_folder.as_str(), panel.from.as_path());
        let mut said = text_moves::new_note_words(daily, from);
        if let Some(name) = text_moves::other_name(&self.library, daily, from, typed.trim()) {
            said.push(' ');
            said.push_str(&lang::moving_text::there_is_a_note_called_that(name));
        }
        let footer = footer([
            button_labelled(
                "move-text-cancel",
                lang::common::cancel().into(),
                Some(Box::new(CloseNewNoteName)),
                palette,
            )
            .into_any_element(),
            button_labelled(
                "move-text-move",
                lang::folders::move_it().into(),
                self.typed_title(cx).map(|_| Box::new(MoveSelected) as _),
                palette,
            )
            .into_any_element(),
        ]);
        let is_untouched = typed == panel.offered;
        let outside = cx.listener(move |this, _: &MouseDownEvent, window, cx| {
            if is_untouched {
                this.close_new_note_name(&CloseNewNoteName, window, cx);
            }
            cx.stop_propagation();
        });
        let sheet = sheet("move-text", title, palette)
            .key_context(NEW_NOTE_NAME_CONTEXT)
            .on_action(|_: &Escape, window, cx| {
                window.dispatch_action(Box::new(CloseNewNoteName), cx);
            })
            .child(field(
                &panel.input,
                lang::moving_text::title_of_the_new_note(),
                palette,
            ))
            .child(words(palette).mt(px(8.)).min_h(px(36.)).child(said))
            .child(footer)
            .focus_trap("move-text", &panel.focus);
        Some(over("move-text", sheet, palette, outside))
    }
}

// ----- Small pieces ----------------------------------------------------------------------------

/// A sheet with its icon and title.
fn sheet(
    id: &'static str,
    title: SharedString,
    palette: &Palette,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .role(Role::Group)
        .aria_label(title.clone())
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
                .child(icon(Icon::Notes, 18., palette.secondary))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(SANS)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(17.))
                        .child(title),
                ),
        )
}

/// A sheet over a dimmed window.
fn over(
    id: &'static str,
    sheet: impl IntoElement,
    palette: &Palette,
    outside: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id((id, 1usize))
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
            (id, 2usize),
            Animation::new(motion::moving(140)).with_easing(ease_out_quint()),
            |overlay, delta| overlay.opacity(delta),
        )
        .into_any_element()
}

fn field(input: &Entity<InputState>, name: &'static str, palette: &Palette) -> impl IntoElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(px(30.))
        .px(px(9.))
        .rounded(px(8.))
        .bg(palette.field)
        .text_size(px(13.))
        .child(
            div().flex_1().min_w_0().text_color(palette.fg).child(
                Input::new(input)
                    .aria_label(name)
                    .appearance(false)
                    .bordered(false)
                    .px_0()
                    .py_0()
                    .h_5()
                    .text_size(px(13.)),
            ),
        )
}

/// What a sheet says.
fn words(palette: &Palette) -> gpui_kit::Div {
    div()
        .flex()
        .flex_col()
        .text_size(px(12.5))
        .line_height(px(18.))
        .text_color(palette.secondary)
}

fn footer(buttons: [AnyElement; 2]) -> impl IntoElement {
    div()
        .flex()
        .justify_end()
        .gap(px(8.))
        .mt(px(14.))
        .children(buttons)
}

/// A note that can be added to. A click chooses it, and the button merges.
fn render_offered(nth: usize, note: &Offered, chosen: bool, palette: &Palette) -> impl IntoElement {
    let (hover, selection) = (palette.hover, palette.selection);
    div()
        .id(("merge-into", nth))
        .role(Role::ListBoxOption)
        .aria_label(SharedString::from(note.name.clone()))
        .aria_selected(chosen)
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(28.))
        .px(px(9.))
        .rounded(px(7.))
        .text_size(px(13.))
        .when(chosen, |row| row.bg(selection))
        .when(!chosen, |row| row.hover(move |style| style.bg(hover)))
        .child(div().min_w_0().truncate().child(note.name.clone()))
        .child(div().flex_1())
        .child(
            div()
                .flex_none()
                .max_w(px(180.))
                .truncate()
                .text_size(px(11.))
                .text_color(palette.muted)
                .child(note.about.clone()),
        )
        .on_click(move |_, window, cx| {
            window.dispatch_action(Box::new(ChooseMergeInto { nth }), cx);
        })
}
