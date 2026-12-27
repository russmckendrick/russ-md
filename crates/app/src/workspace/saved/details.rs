//! The details of one link: ordinary fields on a sheet beside the others, and never the
//! editor. What is typed is saved a moment after, or when the field is left, one field at
//! a time.

use russmd_core::lang;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Animation, AnimationExt, AnyElement, App, AppContext, Context, Entity, Focusable, FontWeight,
    InteractiveElement, IntoElement, ParentElement, Role, SharedString, StatefulInteractiveElement,
    Styled, Subscription, Task, Window,
    component::input::{Escape, Input, InputEvent, InputState, Textarea, TextareaState},
    div, ease_out_quint, px, relative,
};
use russmd_core::dates;
use russmd_core::link::{Change, Page};
use russmd_core::tags;

use super::super::keyboard::Focused;
use super::super::list_header::{button as header_button, folder_name};
use super::super::{Workspace, icon};
use super::{Edit, What, can_be_read, chip, label, shot};
use crate::actions::{
    CloseLinkDetails, CopyLinkAddress, FetchLinkAgain, MoveNotes, NewCollection, OpenSavedLink,
    ReadSavedLink, RemoveLinkTag, ShowLinkCollections, ShowLinkDetails, ToggleLinkDetails,
    TrashNotes,
};
use crate::assets::Icon;
use crate::menus::{self, Entry};
use crate::motion;
use crate::settings_window::button;
use crate::theme::{Palette, SANS};
use crate::tip;

/// The sheet, and the room it takes from the links.
const WIDTH: f32 = 320.;
pub(super) const ROOM: f32 = WIDTH + 10.;
const SLIDE: u64 = 180;
/// How long a field is left alone before what is in it is saved.
const PAUSE: Duration = Duration::from_millis(800);

/// Tags in a field: the ones there are, and the one being typed.
pub(super) struct TagField {
    pub(super) names: Vec<String>,
    pub(super) input: Entity<InputState>,
}

impl TagField {
    pub(super) fn new(names: Vec<String>, input: Entity<InputState>) -> Self {
        TagField { names, input }
    }

    /// Takes what is typed as tags, if it is any. Says whether the tags are others now.
    pub(super) fn take(&mut self, cx: &App) -> bool {
        let typed = self.input.read(cx).value();
        let before = self.names.len();
        for name in typed_tags(&typed) {
            let key = tags::key(&name);
            if !self.names.iter().any(|had| tags::key(had) == key) {
                self.names.push(name);
            }
        }
        self.names.len() != before
    }

    pub(super) fn remove(&mut self, name: &str) -> bool {
        let before = self.names.len();
        self.names.retain(|had| had != name);
        self.names.len() != before
    }

    pub(super) fn clear(&self, window: &mut Window, cx: &mut App) {
        self.input
            .update(cx, |input, cx| input.set_value("", window, cx));
    }

    pub(super) fn render(&self, palette: &Palette, window: &Window, cx: &App) -> gpui_kit::Div {
        let focused = self.input.read(cx).focus_handle(cx).is_focused(window);
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(4.))
            .min_h(px(30.))
            .px(px(6.))
            .py(px(5.))
            .rounded(px(8.))
            .bg(palette.field)
            .when_focused(focused, palette)
            .children(self.names.iter().enumerate().map(|(at, name)| {
                let hover = palette.pressed;
                let tag = SharedString::from(name.clone());
                chip(name, palette).child(
                    div()
                        .id(("remove-link-tag", at))
                        .role(Role::Button)
                        .aria_label(lang::links::remove(name))
                        .ml(px(3.))
                        .size(px(14.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(4.))
                        .hover(move |style| style.bg(hover))
                        .child(icon(Icon::Close, 8., palette.muted))
                        .on_click(move |_, window, cx| {
                            window.dispatch_action(Box::new(RemoveLinkTag { tag: tag.clone() }), cx)
                        }),
                )
            }))
            .child(
                div().flex_1().min_w(px(70.)).child(
                    Input::new(&self.input)
                        .aria_label(lang::common::add_a_tag())
                        .appearance(false)
                        .bordered(false)
                        .px(px(3.))
                        .py_0()
                        .h_5()
                        .text_size(px(12.5)),
                ),
            )
    }
}

/// The tags in what was typed, without their marks. What cannot be a tag is left out.
fn typed_tags(typed: &str) -> Vec<String> {
    typed
        .split(|c: char| c.is_whitespace() || c == ',')
        .map(|word| word.trim_start_matches('#'))
        .filter(|word| tags::is_name(word))
        .map(str::to_owned)
        .collect()
}

/// Whether the tag being typed has been ended, by a space or a comma.
pub(super) fn ends_tag(typed: &str) -> bool {
    typed.ends_with([' ', ',']) && !typed_tags(typed).is_empty()
}

pub(super) struct Details {
    pub(super) link: PathBuf,
    /// What the file says, or is about to when what was typed is saved.
    page: Page,
    /// The day it was saved.
    day: String,
    title: Entity<TextareaState>,
    words: Entity<TextareaState>,
    about: Entity<TextareaState>,
    tags: TagField,
    /// What became of asking its page again, if nothing came of it.
    pub(super) said: Option<SharedString>,
    pausing: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

/// A text area without the room GPUI Kit keeps round its text, 10 across and 8 down.
fn bare_area(area: Textarea) -> gpui_kit::Div {
    div().mx(px(-10.)).my(px(-8.)).child(area)
}

/// A field of text, on the field tint, with the ring while it has the keyboard.
pub(super) fn text_field(
    state: &Entity<TextareaState>,
    name: &'static str,
    least: f32,
    palette: &Palette,
    window: &Window,
    cx: &App,
) -> gpui_kit::Div {
    let focused = state.read(cx).focus_handle(cx).is_focused(window);
    div()
        .min_h(px(least))
        .px(px(9.))
        .py(px(6.))
        .rounded(px(8.))
        .bg(palette.field)
        .when_focused(focused, palette)
        .child(bare_area(
            Textarea::new(state)
                .aria_label(name)
                .appearance(false)
                .bordered(false)
                .p_0()
                .text_size(px(13.))
                .line_height(px(18.)),
        ))
}

/// The control that says which collection a link is in, and opens the menu of them.
pub(super) fn picker(
    id: &'static str,
    name: SharedString,
    palette: &Palette,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let hover = palette.selection;
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(lang::links::said_collection_of(&name))
        .h(px(30.))
        .px(px(9.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(8.))
        .bg(palette.field)
        .hover(move |style| style.bg(hover))
        .text_size(px(13.))
        .child(div().flex_1().min_w_0().truncate().child(name))
        .child(icon(Icon::ChevronDown, 10., palette.muted))
}

/// An address as it is read: without what every one begins with.
fn shown_address(address: &str) -> String {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    rest.strip_prefix("www.")
        .unwrap_or(rest)
        .trim_end_matches('/')
        .to_owned()
}

impl Workspace {
    pub(in crate::workspace) fn show_link_details(
        &mut self,
        action: &ShowLinkDetails,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(link) = self
            .library
            .link_at(&action.link)
            .filter(|link| !link.cloud)
            .cloned()
        else {
            return;
        };
        self.keep_link_details(window, cx);
        // From the note list, where a tag's links are too.
        if !self.shows_links() {
            self.show_saved_link(link.rel.clone(), window, cx);
        }
        let day = link
            .when()
            .map(|when| dates::long_date(when.date))
            .unwrap_or_default();
        let page = link.page;
        let area = |value: &str,
                    hint: &'static str,
                    rows: (usize, usize),
                    ends: bool,
                    window: &mut Window,
                    cx: &mut Context<Self>| {
            let value = SharedString::from(value.to_owned());
            cx.new(|cx| {
                TextareaState::new(window, cx)
                    .auto_grow(rows.0, rows.1)
                    .submit_on_enter(ends)
                    .placeholder(hint)
                    .default_value(value)
            })
        };
        let title = area(&page.title, lang::common::title(), (1, 4), true, window, cx);
        let words = area(
            &page.words,
            lang::links::why_you_kept_it(),
            (2, 10),
            false,
            window,
            cx,
        );
        let about = area(
            &page.about,
            lang::links::none_given_by_the_page(),
            (1, 8),
            true,
            window,
            cx,
        );
        let tag = cx.new(|cx| InputState::new(window, cx).placeholder(lang::common::add_a_tag()));
        let subscriptions = vec![
            cx.subscribe_in(&title, window, Self::on_link_line),
            cx.subscribe_in(&about, window, Self::on_link_line),
            cx.subscribe_in(&words, window, Self::on_link_line),
            cx.subscribe_in(
                &tag,
                window,
                |this, input, event: &InputEvent, window, cx| {
                    let ended = match event {
                        InputEvent::Change => ends_tag(&input.read(cx).value()),
                        InputEvent::PressEnter { .. } | InputEvent::Blur => true,
                        InputEvent::Focus => false,
                    };
                    if ended {
                        this.take_link_tag(window, cx);
                    }
                },
            ),
        ];
        self.saved.details = Some(Details {
            link: link.rel.clone(),
            day,
            title,
            words,
            about,
            tags: TagField::new(page.tags.clone(), tag),
            page,
            said: None,
            pausing: None,
            _subscriptions: subscriptions,
        });
        self.saved.at = Some(link.rel.clone());
        if let Some(row) = self.row_of_link(&link.rel) {
            self.saved.at_row = row;
        }
        cx.notify();
    }

    pub(in crate::workspace) fn toggle_link_details(
        &mut self,
        _: &ToggleLinkDetails,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(link) = self.saved.at.clone() else {
            return;
        };
        let open = self
            .saved
            .details
            .as_ref()
            .is_some_and(|details| details.link == link);
        if open {
            self.put_link_details_away(window, cx);
        } else {
            self.show_link_details(&ShowLinkDetails { link }, window, cx);
        }
    }

    /// `esc` on the page: puts the details away, or without them ends the search.
    pub(in crate::workspace) fn close_link_details(
        &mut self,
        _: &CloseLinkDetails,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.saved.details.is_some() {
            self.put_link_details_away(window, cx);
        } else if self.saved.reading.is_some() {
            self.close_page(window, cx);
        } else {
            self.close_link_search(&crate::actions::CloseLinkSearch, window, cx);
        }
    }

    /// Saves what was typed and puts the details away.
    pub(super) fn put_link_details_away(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.keep_link_details(window, cx);
        if self.saved.details.take().is_some() {
            self.saved.focus.focus(window, cx);
            cx.notify();
        }
    }

    fn on_link_line(
        &mut self,
        _: &Entity<TextareaState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => {
                // The title names the file, so it waits until it has been written.
                let pausing = cx.spawn_in(window, async move |this, cx| {
                    cx.background_executor().timer(PAUSE).await;
                    let _ = this.update_in(cx, |this, window, cx| {
                        let typed = this.take_link_typing(false, cx);
                        this.edit_links(typed, window, cx);
                    });
                });
                if let Some(details) = &mut self.saved.details {
                    details.pausing = Some(pausing);
                }
                cx.notify();
            }
            InputEvent::PressEnter { shift: false, .. } => {
                self.keep_link_details(window, cx);
            }
            InputEvent::Blur => self.keep_link_details(window, cx),
            InputEvent::PressEnter { .. } | InputEvent::Focus => {}
        }
    }

    fn edit_links(&mut self, edits: Vec<Edit>, window: &mut Window, cx: &mut Context<Self>) {
        for edit in edits {
            self.edit_link(edit.link, edit.what, window, cx);
        }
    }

    /// Saves what has been typed in the details and is not saved yet.
    pub(in crate::workspace) fn keep_link_details(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let typed = self.take_link_typing(true, cx);
        self.edit_links(typed, window, cx);
        // A title cannot be nothing: the one it has comes back.
        if let Some(details) = &self.saved.details
            && details.title.read(cx).value().trim().is_empty()
        {
            let title = details.page.title.clone();
            details
                .title
                .update(cx, |field, cx| field.set_value(title, window, cx));
        }
    }

    /// The changes that what is typed comes to. They count as made from here on. Without
    /// `with_title` the title is left for later.
    pub(super) fn take_link_typing(&mut self, with_title: bool, cx: &App) -> Vec<Edit> {
        let Some(details) = &mut self.saved.details else {
            return Vec::new();
        };
        let mut changes = Vec::new();
        let one_line = |field: &Entity<TextareaState>| {
            let typed = field.read(cx).value();
            typed.split_whitespace().collect::<Vec<_>>().join(" ")
        };
        let title = one_line(&details.title);
        if with_title && !title.is_empty() && title != details.page.title {
            details.page.title = title.clone();
            changes.push(Change::Title(title));
        }
        let about = one_line(&details.about);
        if !details.page.is_video && about != details.page.about {
            details.page.about = about.clone();
            changes.push(Change::About(about));
        }
        let words = details.words.read(cx).value().trim().to_owned();
        if words != details.page.words {
            details.page.words = words.clone();
            changes.push(Change::Words(words));
        }
        if details.tags.names != details.page.tags {
            details.page.tags = details.tags.names.clone();
            changes.push(Change::Tags(details.page.tags.clone()));
        }
        changes
            .into_iter()
            .map(|change| Edit {
                link: details.link.clone(),
                what: What::Change(change),
            })
            .collect()
    }

    /// The file may say something else now: another app wrote it, or its page has answered.
    /// A field that is being typed in keeps what is typed.
    pub(super) fn refresh_link_details(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(details) = &mut self.saved.details else {
            return;
        };
        let Some(link) = self
            .library
            .link_at(&details.link)
            .filter(|link| !link.cloud)
        else {
            self.saved.details = None;
            return;
        };
        let now = link.page.clone();
        let was = std::mem::replace(&mut details.page, now.clone());
        let follow = |field: &Entity<TextareaState>,
                      was: &str,
                      now: &str,
                      window: &mut Window,
                      cx: &mut Context<Self>| {
            let typed = field.read(cx).value();
            if was != now && typed.trim() == was.trim() {
                let now = now.to_owned();
                field.update(cx, |field, cx| field.set_value(now, window, cx));
            }
        };
        follow(&details.title, &was.title, &now.title, window, cx);
        follow(&details.about, &was.about, &now.about, window, cx);
        follow(&details.words, &was.words, &now.words, window, cx);
        if details.tags.names == was.tags {
            details.tags.names = now.tags;
        }
    }

    fn take_link_tag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(details) = &mut self.saved.details else {
            return;
        };
        if details.tags.input.read(cx).value().is_empty() {
            return;
        }
        details.tags.take(cx);
        details.tags.clear(window, cx);
        self.keep_link_details(window, cx);
        cx.notify();
    }

    /// Takes a tag from the link whose details are shown.
    pub(in crate::workspace) fn remove_link_tag(
        &mut self,
        action: &RemoveLinkTag,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(details) = &mut self.saved.details
            && details.tags.remove(&action.tag)
        {
            self.keep_link_details(window, cx);
        }
        cx.notify();
    }

    pub(in crate::workspace) fn show_link_collections(
        &mut self,
        _: &ShowLinkCollections,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(link) = self.saved.details.as_ref().map(|open| open.link.clone()) else {
            return;
        };
        let here = link.parent().unwrap_or(Path::new("")).to_path_buf();
        let mut entries = self.collection_entries(&here, true, &|folder| {
            Box::new(MoveNotes {
                notes: vec![link.clone()],
                folder,
            })
        });
        entries.push(Entry::Separator);
        entries.push(Entry::item(
            lang::links::new_collection(),
            NewCollection {
                parent: None,
                link: Some(link.clone()),
            },
        ));
        menus::show(entries, window.mouse_position(), window, cx);
    }

    pub(in crate::workspace) fn fetch_link_again(
        &mut self,
        _: &FetchLinkAgain,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(details) = &mut self.saved.details else {
            return;
        };
        details.said = None;
        let (link, address) = (details.link.clone(), details.page.address.clone());
        if !self.ask_for_link(link, address, window, cx)
            && let Some(details) = &mut self.saved.details
        {
            details.said = Some(lang::links::this_address_is_never_asked_for().into());
        }
        cx.notify();
    }

    /// The name of the collection at `folder`, or Unsorted for the links folder itself.
    pub(super) fn collection_name(&self, folder: &Path) -> SharedString {
        if self.is_collection(folder) {
            folder_name(folder)
        } else {
            lang::links::unsorted().into()
        }
    }

    pub(super) fn render_link_details(
        &mut self,
        palette: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let path = self
            .saved
            .details
            .as_ref()?
            .page
            .picture
            .as_ref()
            .map(|rel| self.root.join(rel));
        let picture = path.and_then(|path| self.saved.pictures.get(&path));
        let details = self.saved.details.as_ref()?;
        let page = &details.page;
        let link = details.link.clone();
        let address = SharedString::from(page.address.clone());
        let asking = self.saved.awaiting.iter().any(|(_, asked)| *asked == link);
        let being_read = self.saved.reading.as_ref().map(|reading| &reading.link) == Some(&link);
        let can_read = !being_read && self.library.link_at(&link).is_some_and(can_be_read);
        let collection = self.collection_name(link.parent().unwrap_or(Path::new("")));
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .h(px(44.))
            .pl(px(16.))
            .pr(px(8.))
            .border_b_1()
            .border_color(palette.hairline)
            .child(
                div()
                    .flex_1()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(lang::links::details()),
            )
            .child(
                header_button(
                    "copy-link-address",
                    lang::links::copy_address_label(),
                    Icon::Copy,
                    palette,
                )
                .tooltip(tip::plain(lang::links::copy_address_label()))
                .on_click({
                    let address = address.clone();
                    move |_, window, cx| {
                        let copy = CopyLinkAddress {
                            address: address.clone(),
                        };
                        window.dispatch_action(Box::new(copy), cx);
                    }
                }),
            )
            .child(
                header_button(
                    "close-link-details",
                    lang::links::close_details(),
                    Icon::Close,
                    palette,
                )
                .tooltip(tip::with_key(lang::links::close_details(), "escape"))
                .on_click(|_, window, cx| {
                    window.dispatch_action(Box::new(CloseLinkDetails), cx);
                }),
            );
        let title_focused = details.title.read(cx).focus_handle(cx).is_focused(window);
        let hover = palette.field;
        let title = div()
            .id("link-title")
            .mx(px(-6.))
            .px(px(6.))
            .py(px(3.))
            .rounded(px(6.))
            .when_focused(title_focused, palette)
            .when(title_focused, |title| title.bg(palette.field))
            .hover(move |style| style.bg(hover))
            .child(bare_area(
                Textarea::new(&details.title)
                    .aria_label(lang::common::title())
                    .appearance(false)
                    .bordered(false)
                    .p_0()
                    .font_family(SANS)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(18.))
                    .line_height(px(23.)),
            ));
        let open = |link: PathBuf| {
            move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut App| {
                window.dispatch_action(Box::new(OpenSavedLink { link: link.clone() }), cx);
            }
        };
        let fields = div()
            .id("link-fields")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(16.))
            .pt(px(14.))
            .pb(px(16.))
            .children(picture.map(|picture| {
                div()
                    .relative()
                    .h(px(151.))
                    .mb(px(12.))
                    .rounded(px(9.))
                    .bg(palette.code_background)
                    .child(shot(picture).rounded(px(9.)))
            }))
            .child(title)
            .child(
                div()
                    .id("link-address")
                    .role(Role::Link)
                    .aria_label(address.clone())
                    .mt(px(4.))
                    .truncate()
                    .text_size(px(12.))
                    .text_color(palette.accent)
                    .underline()
                    .cursor_pointer()
                    .child(shown_address(&page.address))
                    .tooltip(tip::words(address))
                    .on_click(open(link.clone())),
            )
            .children(
                self.library
                    .link_at(&link)
                    .and_then(|link| self.render_dead(link, palette)),
            )
            .child(label(lang::links::your_note(), palette))
            .child(text_field(
                &details.words,
                lang::links::your_note(),
                56.,
                palette,
                window,
                cx,
            ))
            .when(!page.highlights.is_empty(), |fields| {
                fields
                    .child(label(lang::links::highlights(), palette))
                    .child(self.render_highlights(&link, &page.highlights, palette))
            })
            .child(label(lang::links::collection(), palette))
            .child(
                picker("link-collection", collection, palette).on_click(|_, window, cx| {
                    window.dispatch_action(Box::new(ShowLinkCollections), cx);
                }),
            )
            .child(label(lang::common::tags(), palette))
            .child(details.tags.render(palette, window, cx))
            // A video's line says who made it, and has no room for more.
            .when(!page.is_video, |fields| {
                fields
                    .child(label(lang::common::description(), palette))
                    .child(text_field(
                        &details.about,
                        lang::common::description(),
                        30.,
                        palette,
                        window,
                        cx,
                    ))
            })
            .child(
                div()
                    .mt(px(14.))
                    .text_size(px(11.))
                    .line_height(relative(1.45))
                    .text_color(palette.muted)
                    .child(lang::links::saved(&details.day))
                    .children(details.said.clone()),
            );
        let bin = TrashNotes {
            notes: vec![link.clone()],
        };
        let bin_hover = palette.selection;
        let footer = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .py(px(10.))
            .border_t_1()
            .border_color(palette.hairline)
            .child(
                div()
                    .id("trash-link")
                    .role(Role::Button)
                    .aria_label(lang::common::move_to_trash())
                    .mr_auto()
                    .h(px(26.))
                    .px(px(11.))
                    .flex()
                    .items_center()
                    .rounded(px(6.))
                    .bg(palette.field)
                    .hover(move |style| style.bg(bin_hover))
                    .child(icon(Icon::Trash, 13., palette.fg))
                    .tooltip(tip::plain(lang::common::move_to_trash()))
                    .on_click(move |_, window, cx| {
                        window.dispatch_action(Box::new(bin.clone()), cx);
                    }),
            )
            .child(button(
                "fetch-link-again",
                if asking {
                    lang::links::asking_dots()
                } else {
                    lang::links::fetch_again()
                },
                (!asking).then(|| Box::new(FetchLinkAgain) as Box<dyn gpui_kit::Action>),
                palette,
            ))
            .children(can_read.then(|| {
                let read = ReadSavedLink {
                    link: link.clone(),
                    passage: None,
                };
                button(
                    "read-link-here",
                    lang::common::read(),
                    Some(Box::new(read)),
                    palette,
                )
            }))
            .child(button(
                "open-link",
                lang::links::open_in_browser(),
                Some(Box::new(OpenSavedLink { link })),
                palette,
            ));
        let sheet = div()
            .id("link-details")
            .role(Role::Group)
            .aria_label(lang::links::link_details())
            // From a field, which has keys of its own.
            .on_action(|_: &Escape, window, cx| {
                window.dispatch_action(Box::new(CloseLinkDetails), cx);
            })
            .w(px(WIDTH))
            .flex_none()
            .my(px(10.))
            .mr(px(10.))
            .flex()
            .flex_col()
            .rounded(px(12.))
            .bg(palette.bg)
            .shadow(palette.sheet_shadow())
            .font_family(SANS)
            .child(header)
            .child(fields)
            .child(footer);
        Some(
            div()
                .flex_none()
                .h_full()
                .flex()
                .child(sheet)
                .with_animation(
                    "link-details-slide",
                    Animation::new(motion::moving(SLIDE)).with_easing(ease_out_quint()),
                    |room, delta| room.w(px(ROOM * delta)),
                )
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_typed_with_or_without_their_marks() {
        assert_eq!(typed_tags("#type, code/rust  12 "), ["type", "code/rust"]);
        assert!(ends_tag("type "));
        assert!(ends_tag("#type,"));
        assert!(!ends_tag("type"));
        assert!(!ends_tag(" "));
    }

    #[test]
    fn an_address_is_shown_without_what_they_all_have() {
        assert_eq!(shown_address("https://www.zed.dev/"), "zed.dev");
        assert_eq!(shown_address("http://a.org/b?c=1"), "a.org/b?c=1");
    }
}
