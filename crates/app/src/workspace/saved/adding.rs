//! The box that saves a link, and what its page is asked.
//!
//! A page is asked once: at the paste of its address, so that the box can show what will
//! be saved, or for one that is typed, when it is saved. Saving does not wait for the
//! answer. The link is there at once and is filled in when the answer comes.

use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Animation, AnimationExt, AppContext, Context, Entity, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, MouseButton, ParentElement, RenderImage, Role, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Window,
    component::FocusTrapElement,
    component::input::{Escape, Input, InputEvent, InputState, TextareaState},
    div, ease_out_quint, px,
};
use russmd_core::callout::Callout;
use russmd_core::clip::{self, Clip};
use russmd_core::link::{self, New, Place};
use russmd_core::{dates, vault};

use super::super::Workspace;
use super::details::{TagField, ends_tag, picker, text_field};
use super::{ADD_LINK_CONTEXT, What, label, letter, serif, shot};
use crate::actions::{
    AddLink, AddLinkTo, CloseAddLink, PasteLink, SaveLink, SetNewLinkFolder, ShowNewLinkCollections,
};
use crate::film;
use crate::menus::{self, Entry};
use crate::motion;
use crate::session::Session;
use crate::settings_window::button;
use crate::theme::{Palette, SANS, SERIF};

const WIDTH: f32 = 540.;
const TOP: f32 = 104.;
/// What is known of the page, as high before it has answered as after.
const FOUND: f32 = 108.;
const PICTURE: (f32, f32) = (158., 88.);

/// What a page that was asked has said.
pub(super) enum Answer {
    Asking,
    /// `None` when nothing came back.
    Came(Option<Arc<Clip>>),
}

pub(super) struct Adding {
    address: Entity<InputState>,
    /// The address was pasted, and not typed, so its page may be asked.
    pasted: bool,
    /// The picture the page gave, made small.
    picture: Option<Arc<RenderImage>>,
    pub(super) folder: PathBuf,
    /// A collection to be made for it, whose name is being typed.
    new: Option<Entity<InputState>>,
    pub(super) tags: TagField,
    words: Entity<TextareaState>,
    refused: Option<SharedString>,
    focus: FocusHandle,
    /// Where the keyboard was, and goes back to.
    back_to: Option<FocusHandle>,
    _subscriptions: Vec<Subscription>,
}

/// What can be said of the address in the box.
enum Known {
    Nothing,
    NotAnAddress,
    /// It is saved, at this path.
    Already(PathBuf),
    /// Nothing is asked until it is saved.
    Waits,
    /// Nothing is ever asked of it: it is on this Mac or its network, or holds a key.
    NeverAsked,
    Asking,
    Came(Option<Arc<Clip>>),
}

impl Workspace {
    pub fn add_link(&mut self, _: &AddLink, window: &mut Window, cx: &mut Context<Self>) {
        let folder = match self.links_place() {
            Place::Collection(folder) if self.shows_links() => folder,
            _ => PathBuf::from(&self.links_folder),
        };
        self.open_add_link(folder, None, window, cx);
    }

    pub(in crate::workspace) fn add_link_to(
        &mut self,
        action: &AddLinkTo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_add_link(action.folder.clone(), None, window, cx);
    }

    /// `⌘V` on the page. What is not an address is left alone.
    pub(in crate::workspace) fn paste_link(
        &mut self,
        _: &PasteLink,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A test must not depend on what the user has copied.
        let copied = if cfg!(feature = "driver") {
            std::env::var("RUSSMD_DRIVER_CLIPBOARD").ok()
        } else {
            cx.read_from_clipboard().and_then(|item| item.text())
        };
        let Some(address) = copied.and_then(|text| link::address(&text).ok()) else {
            return;
        };
        let folder = match self.links_place() {
            Place::Collection(folder) => folder,
            _ => PathBuf::from(&self.links_folder),
        };
        self.open_add_link(folder, Some(address), window, cx);
    }

    fn open_add_link(
        &mut self,
        folder: PathBuf,
        pasted: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.alone {
            return;
        }
        let back_to = match self.saved.adding.take() {
            Some(open) => open.back_to,
            None => window.focused(cx),
        };
        let address = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Paste an address")
                .default_value(pasted.clone().unwrap_or_default())
        });
        let tag = cx.new(|cx| InputState::new(window, cx).placeholder("Add a tag"));
        let words = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 6)
                .submit_on_enter(true)
                .placeholder("Why you kept it")
        });
        address.update(cx, |address, cx| address.focus(window, cx));
        let subscriptions = vec![
            cx.subscribe_in(
                &address,
                window,
                |this, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => this.address_changed(window, cx),
                    InputEvent::PressEnter { .. } => this.save_link(&SaveLink, window, cx),
                    InputEvent::Focus | InputEvent::Blur => {}
                },
            ),
            cx.subscribe_in(
                &tag,
                window,
                |this, input, event: &InputEvent, window, cx| {
                    let typed = input.read(cx).value();
                    let ended = match event {
                        InputEvent::Change => ends_tag(&typed),
                        // With no tag typed, `↩` saves the link.
                        InputEvent::PressEnter { .. } if typed.trim().is_empty() => {
                            this.save_link(&SaveLink, window, cx);
                            false
                        }
                        InputEvent::PressEnter { .. } => true,
                        InputEvent::Focus | InputEvent::Blur => false,
                    };
                    if ended && let Some(adding) = &mut this.saved.adding {
                        adding.tags.take(cx);
                        adding.tags.clear(window, cx);
                        cx.notify();
                    }
                },
            ),
            cx.subscribe_in(&words, window, |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { shift: false, .. }) {
                    this.save_link(&SaveLink, window, cx);
                }
            }),
        ];
        let was_pasted = pasted.is_some();
        self.saved.adding = Some(Adding {
            address,
            pasted: was_pasted,
            picture: None,
            folder,
            new: None,
            // On a tag's page the link is to have it.
            tags: TagField::new(
                match self.links_place() {
                    Place::Tag(key) => vec![self.tag_written(&key)],
                    _ => Vec::new(),
                },
                tag,
            ),
            words,
            refused: None,
            focus: cx.focus_handle(),
            back_to,
            _subscriptions: subscriptions,
        });
        if was_pasted {
            self.address_changed(window, cx);
        }
        cx.notify();
    }

    pub(in crate::workspace) fn close_add_link(
        &mut self,
        _: &CloseAddLink,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(adding) = self.saved.adding.take() else {
            return;
        };
        if let Some(picture) = adding.picture {
            cx.drop_image(picture, Some(window));
        }
        adding
            .back_to
            .unwrap_or_else(|| self.focus.clone())
            .focus(window, cx);
        self.forget_answers();
        cx.notify();
    }

    /// What a page said is kept only while a link may yet be made of it.
    fn forget_answers(&mut self) {
        if self.saved.adding.is_none() && self.saved.creating == 0 {
            self.saved
                .answers
                .retain(|_, answer| matches!(answer, Answer::Asking));
        }
    }

    fn address_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(adding) = &mut self.saved.adding else {
            return;
        };
        adding.refused = None;
        if let Some(picture) = adding.picture.take() {
            cx.drop_image(picture, Some(window));
        }
        let pasted = std::mem::take(&mut adding.pasted);
        let typed = adding.address.read(cx).value();
        if pasted
            && let Ok(address) = link::address(&typed)
            && link::already(&self.library.links, &address).is_none()
        {
            self.ask_page(address, window, cx);
        }
        cx.notify();
    }

    fn known(&self, typed: &str) -> Known {
        if typed.trim().is_empty() {
            return Known::Nothing;
        }
        let Ok(address) = link::address(typed) else {
            return Known::NotAnAddress;
        };
        if let Some(had) = link::already(&self.library.links, &address) {
            return Known::Already(had.rel.clone());
        }
        match self.saved.answers.get(&address) {
            Some(Answer::Asking) => Known::Asking,
            Some(Answer::Came(clip)) => Known::Came(clip.clone()),
            None if clip::pasted(&address).is_none() => Known::NeverAsked,
            None => Known::Waits,
        }
    }

    // ----- Asking ----------------------------------------------------------------------

    /// Asks the page at `address` what it is, unless it has been asked. Says whether it
    /// is a page that may be.
    fn ask_page(&mut self, address: String, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(wanted) = clip::pasted(&address) else {
            return false;
        };
        match self.saved.answers.get(&address) {
            Some(Answer::Asking) => return true,
            Some(Answer::Came(clip)) => {
                let clip = clip.clone();
                self.page_answered(address, clip, window, cx);
                return true;
            }
            None => {}
        }
        self.saved.answers.insert(address.clone(), Answer::Asking);
        let job = cx.background_spawn(async move { clip::fetch(&wanted) });
        cx.spawn_in(window, async move |this, cx| {
            let clip = match job.await {
                Ok(clip) => Some(Arc::new(clip)),
                Err(error) => {
                    eprintln!("russmd: {error}");
                    None
                }
            };
            let _ = this.update_in(cx, |this, window, cx| {
                this.page_answered(address, clip, window, cx);
            });
        })
        .detach();
        true
    }

    fn page_answered(
        &mut self,
        address: String,
        clip: Option<Arc<Clip>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (mine, others) = std::mem::take(&mut self.saved.awaiting)
            .into_iter()
            .partition::<Vec<_>, _>(|(asked, _)| *asked == address);
        self.saved.awaiting = others;
        let today = Session::global(cx).clock.today();
        for (_, link) in &mine {
            match &clip {
                Some(clip) => {
                    self.edit_link(link.clone(), What::Fill(clip.clone(), today), window, cx);
                }
                None => {
                    if let Some(details) = &mut self.saved.details
                        && details.link == *link
                    {
                        details.said = Some("Its page did not answer".into());
                    }
                }
            }
        }
        if mine.is_empty() {
            self.show_answer_picture(&address, clip.as_deref(), window, cx);
            self.saved.answers.insert(address, Answer::Came(clip));
            self.forget_answers();
        } else {
            self.saved.answers.remove(&address);
        }
        cx.notify();
    }

    /// Makes the picture for the box, if the box is still about this address.
    fn show_answer_picture(
        &mut self,
        address: &str,
        clip: Option<&Clip>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(bytes) = clip.and_then(Clip::picture).map(<[u8]>::to_vec) else {
            return;
        };
        let renderer = cx.svg_renderer();
        let room = (PICTURE.0 as u32 * 2, PICTURE.1 as u32 * 2);
        let job = cx.background_spawn(async move { film::small_of(bytes, renderer, room) });
        let address = address.to_owned();
        cx.spawn_in(window, async move |this, cx| {
            let Some(picture) = job.await else {
                return;
            };
            let _ = this.update_in(cx, |this, _, cx| {
                if let Some(adding) = &mut this.saved.adding
                    && link::address(&adding.address.read(cx).value())
                        .is_ok_and(|now| now == address)
                {
                    adding.picture = Some(picture);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Asks the page of a link that is saved, and fills the link in with the answer.
    /// Says whether it is one that may be asked.
    pub(super) fn ask_for_link(
        &mut self,
        link: PathBuf,
        address: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if clip::pasted(&address).is_none() {
            return false;
        }
        self.saved.awaiting.push((address.clone(), link));
        self.ask_page(address, window, cx)
    }

    // ----- Saving ----------------------------------------------------------------------

    pub(in crate::workspace) fn save_link(
        &mut self,
        _: &SaveLink,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(adding) = &self.saved.adding else {
            return;
        };
        let typed = adding.address.read(cx).value().to_string();
        if let Known::Already(link) = self.known(&typed) {
            self.close_add_link(&CloseAddLink, window, cx);
            self.show_saved_link(link, window, cx);
            return;
        }
        let Ok(address) = link::address(&typed) else {
            return;
        };
        let mut folder = adding.folder.clone();
        if let Some(name) = &adding.new {
            let name = name.read(cx).value().trim().to_owned();
            if !name.is_empty() {
                match vault::folder_name(&name) {
                    Ok(name) => folder = PathBuf::from(&self.links_folder).join(name),
                    Err(why) => {
                        if let Some(adding) = &mut self.saved.adding {
                            adding.refused = Some(crate::settings_window::sentence(why).into());
                        }
                        cx.notify();
                        return;
                    }
                }
            }
        }
        let Some(adding) = &mut self.saved.adding else {
            return;
        };
        // A tag that is typed and not ended is meant all the same.
        adding.tags.take(cx);
        let mut new = New {
            address: address.clone(),
            tags: adding.tags.names.clone(),
            words: adding.words.read(cx).value().trim().to_owned(),
            ..New::default()
        };
        if let Some(Answer::Came(Some(clip))) = self.saved.answers.get(&address) {
            new.title = clip.title.clone();
            new.by = clip.by.clone();
        }
        self.saved.creating += 1;
        self.close_add_link(&CloseAddLink, window, cx);
        if !self.shows_links() {
            self.show_links_page(Place::All, window, cx);
        }
        let when = Session::global(cx).clock.now();
        let root = self.root.clone();
        let job = cx.background_spawn(async move { link::create(&root, &folder, &new, when) });
        cx.spawn_in(window, async move |this, cx| {
            let made = job.await;
            let _ = this.update_in(cx, |this, window, cx| {
                match made {
                    Ok(link) => {
                        this.saved.reveal = Some(link.clone());
                        // An answer that came to nothing is not asked for again.
                        if !matches!(this.saved.answers.get(&address), Some(Answer::Came(None))) {
                            this.ask_for_link(link, address, window, cx);
                        }
                        this.disk_changed();
                    }
                    Err(error) => this.report(&error, cx),
                }
                this.saved.creating = this.saved.creating.saturating_sub(1);
                this.forget_answers();
                cx.notify();
            });
        })
        .detach();
    }

    /// Shows a link among the others, with the keyboard on it.
    pub(super) fn show_saved_link(
        &mut self,
        link: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.saved.search = None;
        self.show_links_page(Place::All, window, cx);
        self.saved.reveal = Some(link);
        self.refresh_links(window, cx);
    }

    // ----- Its collection --------------------------------------------------------------

    pub(in crate::workspace) fn show_new_link_collections(
        &mut self,
        _: &ShowNewLinkCollections,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(here) = self.saved.adding.as_ref().map(|open| open.folder.clone()) else {
            return;
        };
        let mut entries = self.collection_entries(&here, true, &|folder| {
            Box::new(SetNewLinkFolder {
                folder: Some(folder),
            })
        });
        entries.push(Entry::Separator);
        entries.push(Entry::item(
            "New Collection…",
            SetNewLinkFolder { folder: None },
        ));
        menus::show(entries, window.mouse_position(), window, cx);
    }

    pub(in crate::workspace) fn set_new_link_folder(
        &mut self,
        action: &SetNewLinkFolder,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = action.folder.is_none().then(|| {
            let name = cx.new(|cx| InputState::new(window, cx).placeholder("Name the collection"));
            name.update(cx, |name, cx| name.focus(window, cx));
            name
        });
        let subscription = name.as_ref().map(|name| {
            cx.subscribe_in(name, window, |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.save_link(&SaveLink, window, cx);
                }
            })
        });
        if let Some(adding) = &mut self.saved.adding {
            adding.new = name;
            adding.refused = None;
            adding._subscriptions.extend(subscription);
            if let Some(folder) = &action.folder {
                adding.folder = folder.clone();
            }
        }
        cx.notify();
    }

    // ----- Drawing ---------------------------------------------------------------------

    pub(in crate::workspace) fn render_add_link(
        &self,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let adding = self.saved.adding.as_ref()?;
        let typed = adding.address.read(cx).value().to_string();
        let known = self.known(&typed);
        let (save, ready) = match &known {
            Known::Already(_) => ("Show It ↩", true),
            Known::Nothing | Known::NotAnAddress => ("Save ↩", false),
            _ => ("Save ↩", true),
        };
        let says = match (&adding.refused, &known) {
            (Some(refused), _) => Some((refused.clone(), palette.callout(Callout::Warning).mark)),
            (None, Known::Asking) => {
                Some((format!("Asking {}…", host_of(&typed)).into(), palette.muted))
            }
            _ => None,
        };
        let weak = cx.weak_entity();
        let address = div().px(px(24.)).pt(px(20.)).pb(px(14.)).child(
            Input::new(&adding.address)
                .aria_label("Address")
                .appearance(false)
                .bordered(false)
                .px_0()
                .py_0()
                .h(px(27.))
                .font_family(SERIF)
                .text_size(px(19.))
                // It goes in as it always does. That it was pasted is what lets the page
                // be asked.
                .on_paste(move |_, _, cx| {
                    let _ = weak.update(cx, |this, _| {
                        if let Some(adding) = &mut this.saved.adding {
                            adding.pasted = true;
                        }
                    });
                    false
                }),
        );
        let collection = match &adding.new {
            Some(name) => {
                let focused = name.read(cx).focus_handle(cx).is_focused(window);
                div()
                    .h(px(30.))
                    .px(px(9.))
                    .flex()
                    .items_center()
                    .rounded(px(8.))
                    .bg(palette.field)
                    .when(focused, |field| field.shadow(palette.drop_ring_shadow()))
                    .child(
                        Input::new(name)
                            .aria_label("Name the collection")
                            .appearance(false)
                            .bordered(false)
                            .px_0()
                            .py_0()
                            .h_5()
                            .text_size(px(13.)),
                    )
                    .into_any_element()
            }
            None => picker(
                "new-link-collection",
                self.collection_name(&adding.folder),
                palette,
            )
            .on_click(|_, window, cx| {
                window.dispatch_action(Box::new(ShowNewLinkCollections), cx);
            })
            .into_any_element(),
        };
        let footer = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .mt(px(16.))
            .px(px(16.))
            .py(px(10.))
            .border_t_1()
            .border_color(palette.hairline)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(11.5))
                    .text_color(palette.muted)
                    .children(says.map(|(says, colour)| div().text_color(colour).child(says))),
            )
            .child(button(
                "cancel-link",
                "Cancel",
                Some(Box::new(CloseAddLink)),
                palette,
            ))
            .child(button(
                "save-link",
                save,
                ready.then(|| Box::new(SaveLink) as Box<dyn gpui_kit::Action>),
                palette,
            ));
        let outside = cx.listener(|this, _, window, cx| {
            // A click outside loses nothing that was typed.
            let empty = this.saved.adding.as_ref().is_some_and(|adding| {
                adding.address.read(cx).value().is_empty()
                    && adding.words.read(cx).value().is_empty()
                    && adding.tags.names.is_empty()
            });
            if empty {
                this.close_add_link(&CloseAddLink, window, cx);
            }
            cx.stop_propagation();
        });
        let sheet = div()
            .id("add-link-box")
            .role(Role::Dialog)
            .aria_label("Add a link")
            .key_context(ADD_LINK_CONTEXT)
            // From a text field, which has keys of its own.
            .on_action(|_: &Escape, window, cx| {
                window.dispatch_action(Box::new(CloseAddLink), cx);
            })
            .mt(px(TOP))
            .w(px(WIDTH))
            .max_w_full()
            .flex_none()
            .flex()
            .flex_col()
            .rounded(px(18.))
            .bg(palette.bg)
            .shadow(palette.panel_shadow())
            .font_family(SANS)
            .text_color(palette.fg)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(address)
            .child(self.render_page_found(adding, &typed, known, palette, cx))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(10.))
                    .px(px(16.))
                    .child(
                        div()
                            .flex_none()
                            .w(px(200.))
                            .child(label("Collection", palette))
                            .child(collection),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(label("Tags", palette))
                            .child(adding.tags.render(palette, window, cx)),
                    ),
            )
            .child(
                div()
                    .px(px(16.))
                    .child(label("Your note", palette))
                    .child(text_field(
                        &adding.words,
                        "Your note",
                        30.,
                        palette,
                        window,
                        cx,
                    )),
            )
            .child(footer)
            .focus_trap("add-link", &adding.focus);
        Some(
            div()
                .id("add-link-scrim")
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
                    "add-link-fade",
                    Animation::new(motion::moving(120)).with_easing(ease_out_quint()),
                    |overlay, delta| overlay.opacity(delta),
                ),
        )
    }

    /// What is known of the page.
    fn render_page_found(
        &self,
        adding: &Adding,
        typed: &str,
        known: Known,
        palette: &Palette,
        cx: &Context<Self>,
    ) -> gpui_kit::Div {
        let host = host_of(typed);
        let picture = match &known {
            Known::Already(rel) => self
                .library
                .link_at(rel)
                .and_then(|had| had.page.picture.as_ref())
                .and_then(|rel| self.saved.pictures.peek(&self.root.join(rel))),
            _ => adding.picture.clone(),
        };
        let (title, about, says) = match known {
            Known::Nothing | Known::NotAnAddress => {
                let says = match known {
                    Known::Nothing => "The page’s title and picture appear here",
                    _ => "That is not a web address yet",
                };
                return frame(palette)
                    .items_center()
                    .justify_center()
                    .border_1()
                    .border_color(palette.hairline)
                    .text_color(palette.muted)
                    .child(says);
            }
            Known::Already(rel) => match self.library.link_at(&rel) {
                Some(had) => {
                    let today = Session::global(cx).clock.today();
                    let day = had
                        .when()
                        .map(
                            |when| match dates::relative_day(when.date, today).as_str() {
                                "Today" => "today".to_owned(),
                                "Yesterday" => "yesterday".to_owned(),
                                day => format!("on {day}"),
                            },
                        )
                        .unwrap_or_default();
                    let folder = self.collection_name(had.folder());
                    (
                        had.page.title.clone(),
                        had.page.about.clone(),
                        format!("Already saved {day}, in {folder}"),
                    )
                }
                None => (host.clone(), String::new(), "Already saved".to_owned()),
            },
            Known::Waits => (
                host.clone(),
                String::new(),
                "Its title and picture come when you save".to_owned(),
            ),
            Known::NeverAsked => (
                host.clone(),
                String::new(),
                "Saved as it is. Russ.MD does not contact this address".to_owned(),
            ),
            Known::Asking => (host.clone(), String::new(), String::new()),
            Known::Came(Some(clip)) => {
                let card = link::address(typed)
                    .ok()
                    .and_then(|address| clip::card(&address, &clip.by));
                let (about, from) = card.map_or_else(
                    || (String::new(), host.clone()),
                    |card| (card.about, card.detail),
                );
                (clip.title.clone(), about, from)
            }
            Known::Came(None) => (
                host.clone(),
                String::new(),
                "The page did not answer. You can write a title after saving".to_owned(),
            ),
        };
        let title = if title.is_empty() { host } else { title };
        frame(palette)
            .gap(px(14.))
            .p(px(10.))
            .shadow(palette.paper_shadow())
            .child(
                div()
                    .relative()
                    .flex_none()
                    .w(px(PICTURE.0))
                    .h(px(PICTURE.1))
                    .rounded(px(7.))
                    .bg(palette.code_background)
                    .child(match picture {
                        Some(picture) => shot(picture).rounded(px(7.)).into_any_element(),
                        None => letter(&title, 30., palette).into_any_element(),
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(serif(15.).truncate().child(title))
                    .children((!about.is_empty()).then(|| {
                        div()
                            .mt(px(3.))
                            .text_size(px(12.5))
                            .line_height(px(18.))
                            .font_weight(FontWeight::NORMAL)
                            .text_color(palette.secondary)
                            .line_clamp(2)
                            .text_ellipsis()
                            .child(about)
                    }))
                    .child(div().flex_1())
                    .child(
                        div()
                            .truncate()
                            .text_size(px(11.))
                            .text_color(palette.muted)
                            .child(says),
                    ),
            )
    }
}

fn frame(palette: &Palette) -> gpui_kit::Div {
    div()
        .flex()
        .flex_none()
        .h(px(FOUND))
        .mx(px(16.))
        .rounded(px(12.))
        .bg(palette.bg)
}

/// The server of what is typed, or nothing.
fn host_of(typed: &str) -> String {
    link::address(typed)
        .ok()
        .and_then(|address| russmd_core::page::host(&address))
        .unwrap_or_default()
}
