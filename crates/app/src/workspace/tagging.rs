//! Renaming a tag in every note that has it, or taking it out of them (the plan, section
//! 3.13; the design document, section 7.23): the sheet that shows what would change before
//! anything does. The change to a note's text is `core::retag`, and the writing is a job
//! in the filing queue, so that it can be taken back.

use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::{
    Animation, AnimationExt, App, AppContext, Context, Entity, FocusHandle, FontWeight,
    HighlightStyle, InteractiveElement, IntoElement, MouseButton, ParentElement, Role,
    SharedString, StatefulInteractiveElement, Styled, StyledText, Subscription, Task, Window,
    component::FocusTrapElement,
    component::input::{Escape, Input, InputEvent, InputState},
    div, ease_out_quint,
    prelude::FluentBuilder,
    px,
};
use russmd_core::link::Place;
use russmd_core::retagging::{self, Ready, Row, Sheet};
use russmd_core::theme::Status;
use russmd_core::{lang, tags};

use super::filing::Job;
use super::info::past::{Size, render_line};
use super::{Selection, Workspace, icon};
use crate::actions::{
    ChangeTag, CloseTagPanel, RemoveShownTag, RemoveTag, RenameShownTag, RenameTag,
};
use crate::assets::Icon;
use crate::motion;
use crate::session::Session;
use crate::settings_window::button_labelled;
use crate::theme::{NoteType, Palette, SANS};

mod adding;

pub(super) use adding::AddTagPanel;
pub use adding::{ADD_TAG_CONTEXT, ADD_TAG_KEYS};

pub const TAG_PANEL_CONTEXT: &str = "TagPanel";

const WIDTH: f32 = 480.;
const TOP: f32 = 96.;
const PREVIEW: f32 = 264.;
/// How long typing rests before the notes are gone through again.
const REST: Duration = Duration::from_millis(60);

/// The sheet while it is open.
pub(super) struct TagPanel {
    /// What it is about and what it has found.
    sheet: Sheet,
    /// Where the new name is typed. There is none when the tag is to go.
    input: Option<Entity<InputState>>,
    work: Option<Task<()>>,
    focus: FocusHandle,
    /// Where the keyboard was, and goes back to.
    back_to: Option<FocusHandle>,
    _subscriptions: Vec<Subscription>,
}

impl TagPanel {
    fn typed(&self, cx: &App) -> Option<String> {
        let input = self.input.as_ref()?;
        Some(retagging::named(&input.read(cx).value()).to_owned())
    }
}

impl Workspace {
    // ----- What opens it ---------------------------------------------------------------

    /// The tag on show, for the palette's commands.
    pub(super) fn shown_tag(&self) -> Option<SharedString> {
        self.tag_on_show().map(|key| key.to_owned().into())
    }

    /// The menu of a tag in the sidebar.
    pub(super) fn tag_menu(tag: &SharedString) -> Vec<crate::menus::Entry> {
        vec![
            crate::menus::Entry::item(lang::common::rename_tag(), RenameTag { tag: tag.clone() }),
            crate::menus::Entry::item(lang::common::remove_tag(), RemoveTag { tag: tag.clone() }),
        ]
    }

    pub(super) fn rename_tag(
        &mut self,
        action: &RenameTag,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_tag_panel(&action.tag, true, window, cx);
    }

    pub(super) fn remove_tag(
        &mut self,
        action: &RemoveTag,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_tag_panel(&action.tag, false, window, cx);
    }

    pub(super) fn rename_shown_tag(
        &mut self,
        _: &RenameShownTag,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(tag) = self.shown_tag() {
            self.open_tag_panel(&tag, true, window, cx);
        }
    }

    pub(super) fn remove_shown_tag(
        &mut self,
        _: &RemoveShownTag,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(tag) = self.shown_tag() {
            self.open_tag_panel(&tag, false, window, cx);
        }
    }

    fn open_tag_panel(
        &mut self,
        tag: &str,
        rename: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(sheet) = Sheet::new(&self.tags, &self.library, tag) else {
            return;
        };
        let name = SharedString::from(sheet.name.clone());
        let back_to = match self.tag_panel.take() {
            Some(open) => open.back_to,
            None => window.focused(cx),
        };
        let focus = cx.focus_handle();
        let mut subscriptions = Vec::new();
        let input = rename.then(|| {
            let input = cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(lang::tags::new_name())
                    .default_value(name.clone())
            });
            input.update(cx, |input, cx| {
                input.focus(window, cx);
                input.select_all(window, cx);
            });
            subscriptions.push(cx.subscribe_in(
                &input,
                window,
                |this, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => this.go_through_tagged(true, cx),
                    InputEvent::PressEnter { .. } => this.change_tag(&ChangeTag, window, cx),
                    InputEvent::Blur | InputEvent::Focus => {}
                },
            ));
            input
        });
        if input.is_none() {
            focus.focus(window, cx);
        }
        self.tag_panel = Some(TagPanel {
            sheet,
            input,
            work: None,
            focus,
            back_to,
            _subscriptions: subscriptions,
        });
        self.read_tagged(cx);
        cx.notify();
    }

    /// Reads the notes that have the tag, as they are on the disk, once what is being typed
    /// in one of them has been saved.
    fn read_tagged(&mut self, cx: &mut Context<Self>) {
        let Some(panel) = &self.tag_panel else {
            return;
        };
        let notes = retagging::with_tag(&self.library, &self.index, &panel.sheet.key);
        let root = self.root.clone();
        let work = cx.spawn(async move |this, cx| {
            let (tagged, unread) = cx
                .background_spawn(async move { retagging::read(&root, notes) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Some(panel) = &mut this.tag_panel {
                    panel.sheet.tagged = tagged.into();
                    panel.sheet.unread = unread;
                }
                this.go_through_tagged(false, cx);
            });
        });
        if let Some(panel) = &mut self.tag_panel {
            panel.work = Some(work);
        }
    }

    /// Works out what the change that is typed would do to each note, off the main thread.
    fn go_through_tagged(&mut self, rest: bool, cx: &mut Context<Self>) {
        cx.notify();
        let Some(panel) = &self.tag_panel else {
            return;
        };
        if panel.sheet.tagged.is_empty() {
            // They are still being read, and are gone through when they have been.
            return;
        }
        let retag = panel.sheet.asked(panel.typed(cx).as_deref()).ok();
        let (key, tagged) = (panel.sheet.key.clone(), panel.sheet.tagged.clone());
        let work = cx.spawn(async move |this, cx| {
            if rest {
                cx.background_executor().timer(REST).await;
            }
            let ready = cx
                .background_spawn(async move { retagging::go_through(&tagged, &key, retag) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Some(panel) = &mut this.tag_panel {
                    panel.sheet.ready = Some(ready);
                    cx.notify();
                }
            });
        });
        // What was being worked out before is dropped.
        if let Some(panel) = &mut self.tag_panel {
            panel.work = Some(work);
        }
    }

    pub(super) fn close_tag_panel(
        &mut self,
        _: &CloseTagPanel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(panel) = self.tag_panel.take() {
            panel
                .back_to
                .unwrap_or_else(|| self.focus.clone())
                .focus(window, cx);
            cx.notify();
        }
    }

    /// Does what the sheet says, as a job that can be taken back.
    pub(super) fn change_tag(
        &mut self,
        _: &ChangeTag,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tag_panel.as_ref().is_none_or(|panel| {
            let typed = panel.typed(cx);
            panel.sheet.to_do(typed.as_deref()).is_none()
        }) {
            return;
        }
        let ready = self
            .tag_panel
            .as_mut()
            .and_then(|panel| panel.sheet.ready.take());
        self.close_tag_panel(&CloseTagPanel, window, cx);
        // The sidebar has the keyboard, so that `⌘Z` takes the whole change back.
        if crate::layout::get(cx).sidebar {
            self.columns.sidebar.focus(window, cx);
        }
        if let Some(Ready {
            retag: Some(retag),
            notes,
            edits,
            ..
        }) = ready
        {
            self.file(
                Job::Retag {
                    retag,
                    notes,
                    edits,
                },
                window,
                cx,
            );
        }
    }

    /// A tag that was on show, open in the sidebar or had an order chosen for its notes
    /// goes on so under the name it has been given, once no note has the old one.
    pub(super) fn follow_renamed_tag(&mut self, cx: &mut Context<Self>) {
        let Some(retag) = self.filing.retagged() else {
            return;
        };
        let now = |key: &str| retagging::follows(&retag, &self.tags, key);
        let shown = self.tag_on_show().and_then(now);
        let open: Vec<String> = self
            .expanded_tags
            .iter()
            .filter_map(|key| now(key))
            .collect();
        let mut settings = Session::global(cx).settings.clone();
        let sorted = settings.tags_renamed(now);
        if let Some(key) = shown {
            for above in tags::with_parents(&key).filter(|above| *above != key) {
                self.expanded_tags.insert(above.to_owned());
            }
            self.selection = match self.selection {
                Selection::Links(_) => Selection::Links(Place::Tag(key)),
                _ => Selection::Tag(key),
            };
        }
        self.expanded_tags.extend(open);
        if sorted {
            Session::change(cx, |session| session.settings = settings);
        }
    }

    /// Says which notes a change to a tag has left as they were.
    pub(super) fn say_tag_left(
        &mut self,
        changed: &[PathBuf],
        failed: &[PathBuf],
        cx: &mut Context<Self>,
    ) {
        if let Some((title, said)) = retagging::left_after(&self.library, changed, failed) {
            self.call_out(Status::Warning, title, said, None, cx);
        }
    }

    // ----- The sheet -------------------------------------------------------------------

    /// The sheet, over a dimmed window. A click outside it puts it away if no other name
    /// has been typed.
    pub(super) fn render_tag_panel(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let panel = self.tag_panel.as_ref()?;
        let typed = panel.typed(cx);
        let typed = typed.as_deref();
        let title = panel.sheet.title(typed.is_some());
        let header = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(28.))
            .mb(px(10.))
            .child(icon(Icon::Tag, 18., palette.secondary))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(SANS)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(17.))
                    .child(title.clone()),
            );
        let entry = panel.input.as_ref().map(|input| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(2.))
                .h(px(30.))
                .px(px(9.))
                .rounded(px(8.))
                .bg(palette.field)
                .text_size(px(13.))
                .text_color(palette.muted)
                .child("#")
                .child(
                    div().flex_1().min_w_0().text_color(palette.fg).child(
                        Input::new(input)
                            .aria_label(lang::tags::new_name())
                            .appearance(false)
                            .bordered(false)
                            .px_0()
                            .py_0()
                            .h_5()
                            .text_size(px(13.)),
                    ),
                )
        });
        let to_do = panel.sheet.to_do(typed);
        let label = panel.sheet.button(typed);
        let footer = div()
            .flex()
            .justify_end()
            .gap(px(8.))
            .mt(px(14.))
            .child(button_labelled(
                "tag-cancel",
                lang::common::cancel().into(),
                Some(Box::new(CloseTagPanel)),
                palette,
            ))
            .child(button_labelled(
                "tag-change",
                label.into(),
                to_do.map(|_| Box::new(ChangeTag) as _),
                palette,
            ));
        let outside = cx.listener(|this, _, window, cx| {
            let untouched = this.tag_panel.as_ref().is_some_and(|panel| {
                panel
                    .typed(cx)
                    .is_none_or(|typed| typed == panel.sheet.name || typed.is_empty())
            });
            if untouched {
                this.close_tag_panel(&CloseTagPanel, window, cx);
            }
            cx.stop_propagation();
        });
        let sheet = div()
            .id("tag-panel")
            .role(Role::Group)
            .aria_label(title)
            .key_context(TAG_PANEL_CONTEXT)
            // From a text field, which has keys of its own.
            .on_action(|_: &Escape, window, cx| {
                window.dispatch_action(Box::new(CloseTagPanel), cx);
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
            .children(entry)
            .child(
                div()
                    .id("tag-told")
                    .mt(px(9.))
                    .mb(px(10.))
                    .min_h(px(36.))
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(palette.secondary)
                    .child(told(&panel.sheet.words(typed), palette)),
            )
            .child(render_preview(panel, &NoteType::global(cx), palette))
            .child(footer)
            .focus_trap("tag-panel", &panel.focus);
        Some(
            div()
                .id("tag-scrim")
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
                    "tag-panel-fade",
                    Animation::new(motion::moving(140)).with_easing(ease_out_quint()),
                    |overlay, delta| overlay.opacity(delta),
                ),
        )
    }
}

// ----- Small pieces ----------------------------------------------------------------------

fn told(words: &[(String, bool)], palette: &Palette) -> StyledText {
    let mut text = String::new();
    let mut heavy = Vec::new();
    for (words, matters) in words {
        let start = text.len();
        text.push_str(words);
        if *matters {
            heavy.push((
                start..text.len(),
                HighlightStyle {
                    color: Some(palette.fg),
                    font_weight: Some(FontWeight::SEMIBOLD),
                    ..HighlightStyle::default()
                },
            ));
        }
    }
    StyledText::new(SharedString::from(text)).with_highlights(heavy)
}

fn render_preview(
    panel: &TagPanel,
    note_type: &NoteType,
    palette: &Palette,
) -> impl IntoElement + use<> {
    let rows = panel
        .sheet
        .ready
        .iter()
        .flat_map(|ready| &ready.rows)
        .enumerate();
    let more = panel.sheet.ready.as_ref().map_or(0, |ready| ready.more);
    let rows = rows.map(|(at, row)| match row {
        Row::Note { title, folder } => div()
            .flex()
            .items_baseline()
            .gap(px(8.))
            .mx(px(16.))
            .mt(px(10.))
            .mb(px(2.))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_family(SANS)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(13.))
                    .child(title.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(11.))
                    .text_color(palette.muted)
                    .child(folder.clone()),
            )
            .into_any_element(),
        Row::Line(line) => div()
            .w_full()
            .px(px(8.))
            .child(render_line(line, at, Size::Panel, true, note_type, palette))
            .into_any_element(),
    });
    div()
        .id("tag-preview")
        .role(Role::Group)
        .aria_label(lang::tags::what_changes())
        .h(px(PREVIEW))
        .mx(px(-16.))
        .border_y(px(1.))
        .border_color(palette.hairline)
        .overflow_y_scroll()
        .child(
            div()
                .flex()
                .flex_col()
                .pb(px(10.))
                .children(rows)
                .when(more > 0, |rows| {
                    rows.child(
                        div()
                            .mx(px(16.))
                            .mt(px(10.))
                            .text_size(px(12.))
                            .text_color(palette.muted)
                            .child(lang::tags::and(lang::tags::more_notes(more))),
                    )
                }),
        )
}
