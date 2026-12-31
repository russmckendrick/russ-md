//! Making links of the places that name a note and have no link to it (the plan, section
//! 3.7; the design document, section 7.23.1). The sheet shows every line first, with a
//! tick to take off where the words mean something else. What is found and written is
//! `core::mentions`, and the writing is a job in the filing queue, so that it can be taken
//! back in one step.

use std::time::Duration;

use gpui_kit::{
    Animation, AnimationExt, AnyElement, AppContext, Context, FocusHandle, FontWeight,
    HighlightStyle, InteractiveElement, IntoElement, MouseButton, ParentElement, Role,
    ScrollHandle, SharedString, StatefulInteractiveElement, Styled, StyledText, Task,
    UnderlineStyle, Window, component::FocusTrapElement, component::checkbox::Checkbox, div,
    ease_out_quint, prelude::FluentBuilder, px, relative,
};
use russmd_core::lang;
use russmd_core::mentions::{self, Place, Row, Sheet};

use super::filing::Job;
use super::tagging::told;
use super::{Workspace, icon};
use crate::actions::{
    CloseMentions, FirstMention, LastMention, LinkMentions, LinkMentionsOf, LinkTicked,
    NextMention, PreviousMention, TickAllMentions, TickMention, TickMentionAt,
};
use crate::assets::Icon;
use crate::settings_window::button_labelled;
use crate::theme::{Palette, SANS};
use crate::{motion, note_window};

pub const MENTIONS_CONTEXT: &str = "Mentions";

const WIDTH: f32 = 480.;
const TOP: f32 = 96.;
const LINES: f32 = 300.;
/// How often it looks whether the notes have been read, while they have not.
const LOOK_AGAIN: Duration = Duration::from_millis(50);

/// The sheet while it is open.
pub(super) struct MentionsPanel {
    sheet: Sheet,
    scroll: ScrollHandle,
    _work: Task<()>,
    focus: FocusHandle,
    /// Where the keyboard was, and goes back to.
    back_to: Option<FocusHandle>,
}

impl Workspace {
    // ----- What opens it ---------------------------------------------------------------

    /// The one note that the commands about a note are for, if it is one.
    pub(super) fn one_note(&self) -> Option<std::path::PathBuf> {
        let mut notes = self.selected_notes();
        notes.pop().filter(|_| notes.is_empty())
    }

    pub(super) fn link_mentions(
        &mut self,
        _: &LinkMentions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(note) = self.one_note() {
            self.link_mentions_of(&LinkMentionsOf { note }, window, cx);
        }
    }

    pub(super) fn link_mentions_of(
        &mut self,
        action: &LinkMentionsOf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(sheet) = Sheet::new(&self.library, &action.note) else {
            return;
        };
        let back_to = match self.mentions.take() {
            Some(open) => open.back_to,
            None => window.focused(cx),
        };
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        self.mentions = Some(MentionsPanel {
            sheet,
            scroll: ScrollHandle::new(),
            _work: self.read_mentions(window, cx),
            focus,
            back_to,
        });
        cx.notify();
    }

    /// Reads the notes that name it, as they are on the disk, once what is being typed in
    /// one of them has been saved and the first index has been made.
    fn read_mentions(&self, window: &mut Window, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn_in(window, async move |this, cx| {
            while let Ok(false) = this.read_with(cx, |this, _| this.indexed) {
                cx.background_executor().timer(LOOK_AGAIN).await;
            }
            let Ok(saves) = this.update_in(cx, |this, window, cx| {
                let mut saves = note_window::save_all(cx);
                saves.push(this.saved_now(window, cx));
                saves
            }) else {
                return;
            };
            for save in saves {
                save.await;
            }
            let Ok(Some((root, index, note))) = this.read_with(cx, |this, _| {
                let note = this.mentions.as_ref()?.sheet.note.clone();
                Some((this.root.clone(), this.index.clone(), note))
            }) else {
                return;
            };
            let found = cx
                .background_spawn(async move { mentions::read(&root, &index, &note) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Some(panel) = &mut this.mentions {
                    panel.sheet.has(found);
                    cx.notify();
                }
            });
        })
    }

    // ----- What is done in it ----------------------------------------------------------

    pub(super) fn close_mentions(
        &mut self,
        _: &CloseMentions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(panel) = self.mentions.take() {
            panel
                .back_to
                .unwrap_or_else(|| self.focus.clone())
                .focus(window, cx);
            cx.notify();
        }
    }

    pub(super) fn next_mention(&mut self, _: &NextMention, _: &mut Window, cx: &mut Context<Self>) {
        self.step_mentions(1, cx);
    }

    pub(super) fn previous_mention(
        &mut self,
        _: &PreviousMention,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_mentions(-1, cx);
    }

    pub(super) fn first_mention(
        &mut self,
        _: &FirstMention,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_mentions(isize::MIN, cx);
    }

    pub(super) fn last_mention(&mut self, _: &LastMention, _: &mut Window, cx: &mut Context<Self>) {
        self.step_mentions(isize::MAX, cx);
    }

    fn step_mentions(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(panel) = &mut self.mentions else {
            return;
        };
        panel.sheet.step(by);
        let at = panel.sheet.at;
        // The name of the first note is brought into sight with its first line.
        let row = match at {
            0 => Some(0),
            at => panel
                .sheet
                .rows()
                .iter()
                .position(|row| matches!(row, Row::Place(nth, _) if *nth == at)),
        };
        if let Some(row) = row {
            panel.scroll.scroll_to_item(row);
        }
        cx.notify();
    }

    pub(super) fn tick_mention(
        &mut self,
        _: &TickMention,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(panel) = &self.mentions {
            let nth = panel.sheet.at;
            self.tick_mention_at(&TickMentionAt { nth }, window, cx);
        }
    }

    pub(super) fn tick_mention_at(
        &mut self,
        action: &TickMentionAt,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(panel) = &mut self.mentions {
            panel.sheet.turn(action.nth);
            cx.notify();
        }
    }

    pub(super) fn tick_all_mentions(
        &mut self,
        _: &TickAllMentions,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(panel) = &mut self.mentions {
            panel.sheet.turn_all();
            cx.notify();
        }
    }

    /// Makes links of what is ticked, as a job that can be taken back.
    pub(super) fn link_ticked(
        &mut self,
        _: &LinkTicked,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(panel) = &self.mentions else {
            return;
        };
        let (notes, edits) = panel.sheet.edits(&self.index);
        if notes.is_empty() {
            return;
        }
        self.close_mentions(&CloseMentions, window, cx);
        // The sidebar has the keyboard, so that `⌘Z` takes the whole change back.
        if crate::layout::get(cx).sidebar {
            self.columns.sidebar.focus(window, cx);
        }
        self.file(Job::LinkMentions { notes, edits }, window, cx);
    }

    // ----- The sheet -------------------------------------------------------------------

    /// The sheet, over a dimmed window. A click outside it puts it away while every line
    /// still has its tick.
    pub(super) fn render_mentions(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let panel = self.mentions.as_ref()?;
        let sheet = &panel.sheet;
        let title = SharedString::from(sheet.title());
        let header = div()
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
                    .child(title.clone()),
            );
        let said = if sheet.is_reading() && !self.indexed {
            vec![(lang::common::reading_the_notes().to_owned(), false)]
        } else {
            sheet.words()
        };
        let (count, on) = sheet.counts();
        let footer = div()
            .flex()
            .gap(px(8.))
            .mt(px(14.))
            .children((count > 0).then(|| {
                button_labelled(
                    "mentions-all",
                    sheet.all_button().into(),
                    Some(Box::new(TickAllMentions)),
                    palette,
                )
            }))
            .child(div().flex_1())
            .child(button_labelled(
                "mentions-cancel",
                lang::common::cancel().into(),
                Some(Box::new(CloseMentions)),
                palette,
            ))
            .child(button_labelled(
                "mentions-link",
                sheet.button().into(),
                (on > 0).then(|| Box::new(LinkTicked) as _),
                palette,
            ));
        let outside = cx.listener(|this, _, window, cx| {
            let untouched = this
                .mentions
                .as_ref()
                .is_some_and(|panel| panel.sheet.is_untouched());
            if untouched {
                this.close_mentions(&CloseMentions, window, cx);
            }
            cx.stop_propagation();
        });
        let lines = (count > 0).then(|| {
            let rows = sheet.rows();
            div()
                .id("mentions-lines")
                .role(Role::Group)
                .aria_label(lang::mentions::what_becomes_a_link())
                .max_h(px(LINES))
                .mx(px(-16.))
                .pb(px(10.))
                .border_y(px(1.))
                .border_color(palette.hairline)
                .flex()
                .flex_col()
                .overflow_y_scroll()
                .track_scroll(&panel.scroll)
                .children(rows.iter().map(|row| match row {
                    Row::Note(note) => note_name(&note.title, &note.folder, palette),
                    Row::Place(nth, place) => render_place(*nth, place, *nth == sheet.at, palette),
                }))
        });
        let shown = div()
            .id("mentions")
            .role(Role::Group)
            .aria_label(title)
            .key_context(MENTIONS_CONTEXT)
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
            .child(
                div()
                    .id("mentions-told")
                    .mb(px(10.))
                    .min_h(px(36.))
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(palette.secondary)
                    .child(told(&said, palette)),
            )
            .children(lines)
            .child(footer)
            .focus_trap("mentions", &panel.focus);
        Some(
            div()
                .id("mentions-scrim")
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_start()
                .justify_center()
                .px(px(24.))
                .bg(palette.scrim)
                .on_mouse_down(MouseButton::Left, outside)
                .child(shown)
                .with_animation(
                    "mentions-fade",
                    Animation::new(motion::moving(140)).with_easing(ease_out_quint()),
                    |overlay, delta| overlay.opacity(delta),
                ),
        )
    }
}

// ----- Small pieces ----------------------------------------------------------------------

/// The name of a note over its lines, with the folder it is in.
pub(super) fn note_name(title: &str, folder: &str, palette: &Palette) -> AnyElement {
    div()
        .flex_none()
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
                .child(title.to_owned()),
        )
        .child(
            div()
                .flex_none()
                .text_size(px(11.))
                .text_color(palette.muted)
                .child(folder.to_owned()),
        )
        .into_any_element()
}

/// A line that names the note, with its tick. The name is drawn as the link it is to be.
fn render_place(nth: usize, place: &Place, chosen: bool, palette: &Palette) -> AnyElement {
    let text = SharedString::from(place.line.text.clone());
    let name = HighlightStyle {
        font_weight: Some(FontWeight::MEDIUM),
        color: Some(if place.on { palette.accent } else { palette.fg }),
        underline: place.on.then(|| UnderlineStyle {
            thickness: px(1.),
            color: Some(palette.accent.opacity(0.4)),
            wavy: false,
        }),
        ..HighlightStyle::default()
    };
    let ranges = place.line.ranges.iter().cloned();
    let words = StyledText::new(text.clone()).with_highlights(ranges.map(|range| (range, name)));
    let (hover, selection) = (palette.hover, palette.selection);
    div()
        .id(("mention", nth))
        .flex_none()
        .mx(px(8.))
        .rounded(px(7.))
        .when(chosen, |row| row.bg(selection))
        .when(!chosen, |row| row.hover(move |style| style.bg(hover)))
        .child(
            Checkbox::new(("mention-tick", nth))
                .accessibility_label(text)
                .checked(place.on)
                // The arrows go through the lines, and there may be hundreds of them.
                .tab_stop(false)
                .on_click(move |_, window, cx| {
                    window.dispatch_action(Box::new(TickMentionAt { nth }), cx);
                })
                .w_full()
                .px(px(8.))
                .py(px(5.))
                .children([div()
                    .w_full()
                    .text_size(px(12.5))
                    .line_height(relative(1.45))
                    .text_color(palette.secondary)
                    .line_clamp(2)
                    .text_ellipsis()
                    .child(words)]),
        )
        .into_any_element()
}
