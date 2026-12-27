//! Tagging notes from a menu (the plan, decision 66 and section 3.13; the design document,
//! section 7.23): the Tags menu of a note or of several, and the sheet where a tag that is
//! not in it is typed. The tag is written in the text of each note by `core::retag`, as a
//! job in the filing queue, so that it can be taken back.

use std::path::PathBuf;

use gpui_kit::{
    Animation, AnimationExt, AppContext, Context, Entity, FocusHandle, FontWeight,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Role, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Window,
    component::FocusTrapElement,
    component::input::{Escape, Input, InputEvent, InputState},
    div, ease_out_quint,
    prelude::FluentBuilder,
    px,
};
use russmd_core::rank;
use russmd_core::retag::Retag;
use russmd_core::theme::Status;
use russmd_core::{tags, vault};

use super::{in_a_row, named, trouble};
use crate::actions::{
    AddTagTo, AddTagToOpenNote, CloseAddTag, NextTagChoice, PreviousTagChoice, SaveNewTag,
    SetNotesTag,
};
use crate::assets::Icon;
use crate::menus::Entry;
use crate::motion;
use crate::settings_window::{button_labelled, counted};
use crate::theme::{Palette, SANS};
use crate::workspace::filing::{Job, stem_of};
use crate::workspace::{Workspace, icon};

pub const ADD_TAG_CONTEXT: &str = "AddTag";
/// The keys that choose from the list while the field has the keyboard.
pub const ADD_TAG_KEYS: &str = "AddTag > Input";

const WIDTH: f32 = 380.;
const TOP: f32 = 96.;
/// How many tags the menu has. The sheet finds the rest.
const IN_MENU: usize = 12;
/// How many tags the sheet offers.
const OFFERED: usize = 7;

/// The sheet while it is open.
pub(in crate::workspace) struct AddTagPanel {
    notes: Vec<PathBuf>,
    input: Entity<InputState>,
    /// The tags that match what is typed, by name, with how many notes have each.
    offered: Vec<(SharedString, usize)>,
    /// Which of them is chosen, or `None` for what is typed.
    chosen: Option<usize>,
    focus: FocusHandle,
    back_to: Option<FocusHandle>,
    _subscription: Subscription,
}

impl Workspace {
    /// The Tags menu of `notes`: the tags most used and those the notes have. One that all
    /// of them have is ticked, and choosing it takes it off.
    pub(in crate::workspace) fn tags_menu(&self, notes: &[PathBuf]) -> Vec<Entry> {
        let has = |key: &str| {
            let count = notes
                .iter()
                .filter(|note| {
                    self.index
                        .tags_of(note)
                        .iter()
                        .any(|name| tags::key(name) == key)
                })
                .count();
            (count > 0, count == notes.len())
        };
        let mut listed: Vec<_> = self.tags.iter().filter(|tag| tag.notes > 0).collect();
        listed.sort_by_key(|tag| std::cmp::Reverse(tag.notes));
        let mut listed: Vec<_> = listed
            .into_iter()
            .enumerate()
            .filter_map(|(at, tag)| {
                let (some, all) = has(&tag.key);
                (at < IN_MENU || some).then_some((tag, all))
            })
            .collect();
        listed.sort_by(|(one, _), (other, _)| one.key.cmp(&other.key));
        let mut entries: Vec<Entry> = listed
            .into_iter()
            .map(|(tag, all)| {
                let action = SetNotesTag {
                    notes: notes.to_vec(),
                    tag: tag.name.clone().into(),
                    on: !all,
                };
                Entry::ticked(format!("#{}", tag.name), all, action)
            })
            .collect();
        entries.push(Entry::Separator);
        entries.push(Entry::item(
            "Add Tag…",
            AddTagTo {
                notes: notes.to_vec(),
            },
        ));
        entries
    }

    pub(in crate::workspace) fn add_tag_to_open_note(
        &mut self,
        _: &AddTagToOpenNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let notes = self.selected_notes();
        if !notes.is_empty() {
            self.add_tag_to(&AddTagTo { notes }, window, cx);
        }
    }

    /// Opens the sheet.
    pub(in crate::workspace) fn add_tag_to(
        &mut self,
        action: &AddTagTo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let back_to = match self.add_tag.take() {
            Some(open) => open.back_to,
            None => window.focused(cx),
        };
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Name of the tag"));
        input.update(cx, |input, cx| input.focus(window, cx));
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => this.offer_tags(cx),
                InputEvent::PressEnter { .. } => this.save_new_tag(&SaveNewTag, window, cx),
                InputEvent::Blur | InputEvent::Focus => {}
            },
        );
        self.add_tag = Some(AddTagPanel {
            notes: action.notes.clone(),
            input,
            offered: Vec::new(),
            chosen: None,
            focus: cx.focus_handle(),
            back_to,
            _subscription: subscription,
        });
        self.offer_tags(cx);
    }

    /// Lists the tags that match what is typed, those most used first when nothing is.
    fn offer_tags(&mut self, cx: &mut Context<Self>) {
        let Some(panel) = &self.add_tag else {
            return;
        };
        let typed = named(&panel.input.read(cx).value()).to_owned();
        // One that every note has already is left out.
        let has_it = |key: &str| {
            panel.notes.iter().all(|note| {
                let mut names = self.index.tags_of(note).iter();
                names.any(|name| tags::key(name) == key)
            })
        };
        let mut all: Vec<_> = self
            .tags
            .iter()
            .filter(|tag| tag.notes > 0 && !has_it(&tag.key))
            .collect();
        all.sort_by_key(|tag| std::cmp::Reverse(tag.notes));
        let offered = rank::rank(
            &typed,
            all.into_iter().map(|tag| (tag, tag.name.as_str())),
            OFFERED,
        )
        .into_iter()
        .map(|(tag, _)| (SharedString::from(tag.name.clone()), tag.notes))
        .collect();
        if let Some(panel) = &mut self.add_tag {
            panel.offered = offered;
            panel.chosen = None;
        }
        cx.notify();
    }

    pub(in crate::workspace) fn next_tag_choice(
        &mut self,
        _: &NextTagChoice,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(panel) = &mut self.add_tag {
            let next = panel.chosen.map_or(0, |chosen| chosen + 1);
            if next < panel.offered.len() {
                panel.chosen = Some(next);
            }
            cx.notify();
        }
    }

    pub(in crate::workspace) fn previous_tag_choice(
        &mut self,
        _: &PreviousTagChoice,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(panel) = &mut self.add_tag {
            panel.chosen = panel.chosen.and_then(|chosen| chosen.checked_sub(1));
            cx.notify();
        }
    }

    pub(in crate::workspace) fn close_add_tag(
        &mut self,
        _: &CloseAddTag,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(panel) = self.add_tag.take() {
            panel
                .back_to
                .unwrap_or_else(|| self.focus.clone())
                .focus(window, cx);
            cx.notify();
        }
    }

    /// The tag the sheet's button adds: the one chosen, or what is typed if it can be one.
    fn new_tag(&self, cx: &gpui_kit::App) -> Option<SharedString> {
        let panel = self.add_tag.as_ref()?;
        if let Some((name, _)) = panel.chosen.and_then(|at| panel.offered.get(at)) {
            return Some(name.clone());
        }
        let typed = named(&panel.input.read(cx).value()).to_owned();
        if !tags::is_name(&typed) {
            return None;
        }
        // A tag there is keeps the spelling it has.
        let key = tags::key(&typed);
        let there = self.tags.iter().find(|tag| tag.key == key);
        Some(there.map_or(typed, |tag| tag.name.clone()).into())
    }

    pub(in crate::workspace) fn save_new_tag(
        &mut self,
        _: &SaveNewTag,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tag) = self.new_tag(cx) else {
            return;
        };
        let Some(notes) = self.add_tag.as_ref().map(|panel| panel.notes.clone()) else {
            return;
        };
        self.close_add_tag(&CloseAddTag, window, cx);
        let action = SetNotesTag {
            notes,
            tag,
            on: true,
        };
        self.set_notes_tag(&action, window, cx);
    }

    /// Puts a tag in notes, or takes it off them. What each is to hold is worked out from
    /// its file, off the main thread, and written as one job.
    pub(in crate::workspace) fn set_notes_tag(
        &mut self,
        action: &SetNotesTag,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let retag = if action.on {
            Retag::add(&action.tag)
        } else {
            Retag::take_off(&action.tag)
        };
        let Some(retag) = retag else {
            return;
        };
        // One that is still in the cloud is not fetched for this.
        let (away, notes): (Vec<PathBuf>, Vec<PathBuf>) = action
            .notes
            .iter()
            .cloned()
            .partition(|rel| self.library.note_at(rel).is_some_and(|note| note.cloud));
        let (root, how) = (self.root.clone(), retag.clone());
        let work = cx.background_spawn(async move {
            let mut left = Vec::new();
            let (mut changed, mut edits) = (Vec::new(), Vec::new());
            for rel in notes {
                let Ok(text) = vault::read_whole(&root, &rel) else {
                    left.push(rel);
                    continue;
                };
                match how.apply(&text) {
                    Ok(Some(after)) => {
                        changed.push(rel);
                        edits.push((text, after));
                    }
                    Ok(None) => {}
                    Err(_) => left.push(rel),
                }
            }
            (changed, edits, left)
        });
        cx.spawn_in(window, async move |this, cx| {
            let (notes, edits, left) = work.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.say_not_tagged(&left, &away, cx);
                if !notes.is_empty() {
                    let job = Job::Retag {
                        retag,
                        notes,
                        edits,
                    };
                    this.file(job, window, cx);
                }
            });
        })
        .detach();
    }

    fn say_not_tagged(&mut self, left: &[PathBuf], away: &[PathBuf], cx: &mut Context<Self>) {
        if left.is_empty() && away.is_empty() {
            return;
        }
        let names = |notes: &[PathBuf]| {
            let names: Vec<String> = notes
                .iter()
                .map(|rel| {
                    let title = self.library.note_at(rel).map(|note| note.title.clone());
                    format!("“{}”", title.unwrap_or_else(|| stem_of(rel)))
                })
                .collect();
            in_a_row(&names)
        };
        let mut said = Vec::new();
        if !left.is_empty() {
            said.push(format!(
                "{} could not be changed without changing more than the tag.",
                names(left)
            ));
        }
        if !away.is_empty() {
            let verb = if away.len() == 1 { "has" } else { "have" };
            said.push(format!("{} {verb} not been downloaded.", names(away)));
        }
        let title = format!(
            "The tag was not changed in {}",
            counted(left.len() + away.len(), "note", "notes")
        );
        self.call_out(Status::Warning, title, said.join(" "), None, cx);
    }

    /// The sheet, over a dimmed window.
    pub(in crate::workspace) fn render_add_tag(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let panel = self.add_tag.as_ref()?;
        let title = match panel.notes.as_slice() {
            [_] => "Add a tag".to_owned(),
            notes => format!("Add a tag to {} notes", notes.len()),
        };
        let typed = named(&panel.input.read(cx).value()).to_owned();
        let tag = self.new_tag(cx);
        let known = tag
            .as_ref()
            .is_some_and(|tag| self.tags.iter().any(|other| other.key == tags::key(tag)));
        let said = match &tag {
            _ if typed.is_empty() || known => None,
            Some(tag) => Some(format!("#{tag} is a new tag")),
            None => trouble(&typed, "").map(str::to_owned),
        };
        let field = div()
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
                    Input::new(&panel.input)
                        .aria_label("Name of the tag")
                        .appearance(false)
                        .bordered(false)
                        .px_0()
                        .py_0()
                        .h_5()
                        .text_size(px(13.)),
                ),
            );
        let (hover, selection) = (palette.hover, palette.selection);
        let rows = panel.offered.iter().enumerate().map(|(at, (name, count))| {
            let chosen = panel.chosen == Some(at);
            let action = SetNotesTag {
                notes: panel.notes.clone(),
                tag: name.clone(),
                on: true,
            };
            div()
                .id(("tag-offered", at))
                .role(Role::ListBoxOption)
                .aria_label(SharedString::from(format!("#{name}")))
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
                .child(div().flex_1().min_w_0().truncate().child(name.clone()))
                .child(
                    div()
                        .flex_none()
                        .text_size(px(11.))
                        .text_color(palette.muted)
                        .child(count.to_string()),
                )
                .on_click(move |_, window, cx| {
                    window.dispatch_action(Box::new(CloseAddTag), cx);
                    window.dispatch_action(Box::new(action.clone()), cx);
                })
        });
        let footer = div()
            .flex()
            .justify_end()
            .gap(px(8.))
            .mt(px(14.))
            .child(button_labelled(
                "add-tag-cancel",
                "Cancel".into(),
                Some(Box::new(CloseAddTag)),
                palette,
            ))
            .child(button_labelled(
                "add-tag-save",
                "Add".into(),
                tag.map(|_| Box::new(SaveNewTag) as _),
                palette,
            ));
        let outside = cx.listener(|this, _, window, cx| {
            // A click outside loses nothing that was typed.
            let empty = this
                .add_tag
                .as_ref()
                .is_some_and(|panel| panel.input.read(cx).value().trim().is_empty());
            if empty {
                this.close_add_tag(&CloseAddTag, window, cx);
            }
            cx.stop_propagation();
        });
        let sheet = div()
            .id("add-tag")
            .role(Role::Group)
            .aria_label(title.clone())
            .key_context(ADD_TAG_CONTEXT)
            // From a text field, which has keys of its own.
            .on_action(|_: &Escape, window, cx| {
                window.dispatch_action(Box::new(CloseAddTag), cx);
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
                    .child(icon(Icon::Tag, 18., palette.secondary))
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
            .child(field)
            .child(div().mt(px(8.)).flex().flex_col().children(rows))
            .children(said.map(|said| {
                div()
                    .mt(px(6.))
                    .px(px(9.))
                    .text_size(px(12.5))
                    .text_color(palette.secondary)
                    .child(said)
            }))
            .child(footer)
            .focus_trap("add-tag", &panel.focus);
        Some(
            div()
                .id("add-tag-scrim")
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
                    "add-tag-fade",
                    Animation::new(motion::moving(140)).with_easing(ease_out_quint()),
                    |overlay, delta| overlay.opacity(delta),
                ),
        )
    }
}
