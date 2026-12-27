//! The box that saves a link: over the main window, and in a panel over any other app.
//!
//! It does not write or show anything itself. It says what is to be saved, and whoever
//! opened it puts it away. A page is asked at the paste of its address, so that the box
//! can show what will be saved; one that is typed, or that a browser or the clipboard
//! brought, is asked once it is saved.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Animation, AnimationExt, App, AppContext, ClipboardItem, Context, Entity, EventEmitter,
    FocusHandle, Focusable, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Render, RenderImage, Role, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Window,
    component::FocusTrapElement,
    component::input::{Escape, Input, InputEvent, InputState, TextareaState},
    div, ease_out_quint, px,
};
use russmd_core::address::BOOKMARK;
use russmd_core::callout::Callout;
use russmd_core::clip::{self, Clip};
use russmd_core::library::{Folder, Library, SavedLink};
use russmd_core::link::{self, New, Place};
use russmd_core::{dates, lang, page, vault};

use super::super::Workspace;
use super::super::list_header::folder_name;
use super::details::{TagField, ends_tag, picker, text_field};
use super::{ADD_LINK_CONTEXT, What, collection_entries, label, letter, link_title, shot};
use crate::actions::{
    AddLink, AddLinkTo, CloseAddLink, CopyBookmark, PasteLink, RemoveLinkTag, SaveLink,
    SetNewLinkFolder, ShowBookmark, ShowNewLinkCollections,
};
use crate::film;
use crate::keeping::{self, Answer, Answered, Pages, Then};
use crate::menus::{self, Entry};
use crate::motion;
use crate::session::Session;
use crate::settings_window::button;
use crate::theme::{MONO, Palette, SANS};

pub const WIDTH: f32 = 540.;
const TOP: f32 = 104.;
/// What is known of the page, as high before it has answered as after.
const FOUND: f32 = 108.;
const PICTURE: (f32, f32) = (158., 88.);

/// What the box opens with.
#[derive(Clone, Default)]
pub struct Start {
    /// The collection it is to go in. None is the links folder itself.
    pub folder: Option<PathBuf>,
    pub address: String,
    pub title: String,
    pub words: String,
    pub tags: Vec<String>,
    /// The user pasted the address, so its page may be asked before it is saved.
    pub pasted: bool,
    /// A browser sent it.
    pub sent: bool,
    /// How to save from a browser is what is shown, in place of the fields.
    pub bookmark: bool,
}

/// What the box has to know of the links there are.
#[derive(Clone, Default)]
pub struct Shelf {
    root: PathBuf,
    folder: PathBuf,
    links: Rc<Vec<SavedLink>>,
    collections: Rc<Vec<Folder>>,
}

impl Shelf {
    /// Before the notes folder has been read.
    pub fn empty(folder: &str) -> Self {
        Shelf {
            folder: PathBuf::from(folder),
            ..Shelf::default()
        }
    }

    pub fn of(library: &Library, folder: &str) -> Self {
        Shelf {
            root: library.root.clone(),
            folder: PathBuf::from(folder),
            links: Rc::new(library.links.clone()),
            collections: Rc::new(library.collections.clone()),
        }
    }
}

/// What the box asks of whoever opened it.
pub enum Asks {
    /// Put it away.
    Close,
    /// Its address is saved already: show the link.
    Show(PathBuf),
    /// The link is made.
    Saved(PathBuf),
}

pub struct LinkBox {
    shelf: Shelf,
    start: Start,
    address: Entity<InputState>,
    /// The address was pasted, and not typed, so its page may be asked.
    pasted: bool,
    /// The picture the page gave, or the one that is saved, made small, and for which
    /// address.
    picture: Option<(String, Arc<RenderImage>)>,
    folder: PathBuf,
    /// A collection to be made for it, whose name is being typed.
    new: Option<Entity<InputState>>,
    tags: TagField,
    words: Entity<TextareaState>,
    refused: Option<SharedString>,
    saving: bool,
    /// The bookmark has been put on the clipboard.
    copied: bool,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Asks> for LinkBox {}

impl Focusable for LinkBox {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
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

impl LinkBox {
    pub fn new(start: Start, shelf: Shelf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let address = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(lang::links::paste_an_address())
                .default_value(start.address.clone())
        });
        let tag = cx.new(|cx| InputState::new(window, cx).placeholder(lang::common::add_a_tag()));
        let words = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 6)
                .submit_on_enter(true)
                .placeholder(lang::links::why_you_kept_it())
                .default_value(start.words.clone())
        });
        let focus = cx.focus_handle();
        if start.bookmark {
            focus.focus(window, cx);
        } else {
            address.update(cx, |address, cx| address.focus(window, cx));
        }
        let pages = Pages::global(cx);
        pages.update(cx, |pages, _| pages.hold());
        cx.on_release(|_, cx| Pages::global(cx).update(cx, |pages, _| pages.release()))
            .detach();
        let subscriptions = vec![
            cx.subscribe_in(
                &address,
                window,
                |this, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => this.address_changed(window, cx),
                    InputEvent::PressEnter { .. } => this.save(&SaveLink, window, cx),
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
                            this.save(&SaveLink, window, cx);
                            false
                        }
                        InputEvent::PressEnter { .. } => true,
                        InputEvent::Focus | InputEvent::Blur => false,
                    };
                    if ended {
                        this.tags.take(cx);
                        this.tags.clear(window, cx);
                        cx.notify();
                    }
                },
            ),
            cx.subscribe_in(&words, window, |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { shift: false, .. }) {
                    this.save(&SaveLink, window, cx);
                }
            }),
            cx.subscribe_in(
                &pages,
                window,
                |this, _, answered: &Answered, window, cx| {
                    let bytes = answered
                        .clip
                        .as_deref()
                        .and_then(Clip::picture)
                        .map(<[u8]>::to_vec);
                    if let Some(bytes) = bytes {
                        this.show_picture(
                            answered.address.clone(),
                            Drawn::Bytes(bytes),
                            window,
                            cx,
                        );
                    }
                    cx.notify();
                },
            ),
        ];
        let mut made = LinkBox {
            folder: start.folder.clone().unwrap_or_else(|| shelf.folder.clone()),
            pasted: start.pasted,
            tags: TagField::new(start.tags.clone(), tag),
            shelf,
            start,
            address,
            picture: None,
            new: None,
            words,
            refused: None,
            saving: false,
            copied: false,
            focus,
            _subscriptions: subscriptions,
        };
        made.address_changed(window, cx);
        made
    }

    /// The links there are now, or are at last known.
    pub fn set_shelf(&mut self, shelf: Shelf, window: &mut Window, cx: &mut Context<Self>) {
        if self.folder == self.shelf.folder {
            self.folder = shelf.folder.clone();
        }
        self.shelf = shelf;
        self.address_changed(window, cx);
    }

    /// A folder has another name, and the one the link is to go in may be in it.
    pub(super) fn follow(&mut self, follow: impl Fn(&mut PathBuf)) {
        follow(&mut self.folder);
    }

    /// Whether nothing would be lost by putting it away.
    fn is_empty(&self, cx: &App) -> bool {
        self.start.bookmark
            || self.address.read(cx).value().is_empty()
                && self.words.read(cx).value().is_empty()
                && self.tags.names.is_empty()
    }

    /// What was typed and is not saved, for the box to open with again. There is none if
    /// it is as it was when it opened.
    pub fn unsent(&self, cx: &App) -> Option<Start> {
        let now = Start {
            folder: Some(self.folder.clone()),
            address: self.address.read(cx).value().to_string(),
            words: self.words.read(cx).value().to_string(),
            tags: self.tags.names.clone(),
            pasted: false,
            ..self.start.clone()
        };
        let typed = now.address != self.start.address
            || now.words != self.start.words
            || now.tags != self.start.tags;
        (typed && !self.is_empty(cx) && !self.saving).then_some(now)
    }

    fn address_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.refused = None;
        let pasted = std::mem::take(&mut self.pasted);
        let typed = self.address.read(cx).value();
        let address = link::address(&typed).ok();
        if self
            .picture
            .as_ref()
            .is_some_and(|(of, _)| Some(of) != address.as_ref())
            && let Some((_, picture)) = self.picture.take()
        {
            cx.drop_image(picture, Some(window));
        }
        let Some(address) = address else {
            cx.notify();
            return;
        };
        match link::already(&self.shelf.links, &address) {
            Some(had) => {
                if let Some(rel) = &had.page.picture
                    && self.picture.is_none()
                {
                    let path = self.shelf.root.join(rel);
                    self.show_picture(address, Drawn::File(path), window, cx);
                }
            }
            None if pasted => {
                Pages::global(cx).update(cx, |pages, cx| pages.ask(&address, cx));
            }
            None => {}
        }
        cx.notify();
    }

    fn known(&self, typed: &str, cx: &mut App) -> Known {
        if typed.trim().is_empty() {
            return Known::Nothing;
        }
        let Ok(address) = link::address(typed) else {
            return Known::NotAnAddress;
        };
        if let Some(had) = link::already(&self.shelf.links, &address) {
            return Known::Already(had.rel.clone());
        }
        match Pages::global(cx).read(cx).answer(&address) {
            Some(Answer::Asking) => Known::Asking,
            Some(Answer::Came(clip)) => Known::Came(clip.clone()),
            None if clip::pasted(&address).is_none() => Known::NeverAsked,
            None => Known::Waits,
        }
    }

    /// Makes the picture for the box, if the box is still about this address by then.
    fn show_picture(
        &mut self,
        address: String,
        from: Drawn,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let renderer = cx.svg_renderer();
        let room = (PICTURE.0 as u32 * 2, PICTURE.1 as u32 * 2);
        let job = cx.background_spawn(async move {
            match from {
                Drawn::Bytes(bytes) => film::small_of(bytes, renderer, room),
                Drawn::File(path) => film::small(&path, renderer, room),
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let Some(picture) = job.await else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| {
                let now = link::address(&this.address.read(cx).value());
                if now.is_ok_and(|now| now == address)
                    && let Some((_, before)) = this.picture.replace((address, picture))
                {
                    cx.drop_image(before, Some(window));
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ----- Saving ----------------------------------------------------------------------

    fn save(&mut self, _: &SaveLink, _: &mut Window, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        let typed = self.address.read(cx).value().to_string();
        if let Known::Already(link) = self.known(&typed, cx) {
            cx.emit(Asks::Show(link));
            return;
        }
        let Ok(address) = link::address(&typed) else {
            return;
        };
        let mut folder = self.folder.clone();
        if let Some(name) = &self.new {
            let name = name.read(cx).value().trim().to_owned();
            if !name.is_empty() {
                match vault::folder_name(&name) {
                    Ok(name) => folder = self.shelf.folder.join(name),
                    Err(why) => {
                        self.refused = Some(russmd_core::preferences::sentence(why).into());
                        cx.notify();
                        return;
                    }
                }
            }
        }
        // A tag that is typed and not ended is meant all the same.
        self.tags.take(cx);
        let mut new = New {
            address: address.clone(),
            tags: self.tags.names.clone(),
            words: self.words.read(cx).value().trim().to_owned(),
            ..New::default()
        };
        // The title a browser sent is of the page it sent.
        if link::address(&self.start.address).is_ok_and(|sent| sent == address) {
            new.title = self.start.title.clone();
        }
        if let Some(Answer::Came(Some(clip))) = Pages::global(cx).read(cx).answer(&address) {
            new.title = clip.title.clone();
            new.by = clip.by.clone();
        }
        self.saving = true;
        let job = keeping::save(new, folder, Then::Ask, cx);
        cx.spawn(async move |this, cx| {
            let made = job.await;
            let _ = this.update(cx, |this, cx| {
                match made {
                    Ok(link) => cx.emit(Asks::Saved(link)),
                    // What was typed is still in the box.
                    Err(why) => {
                        this.saving = false;
                        this.refused = Some(why);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ----- Its collection and tags -----------------------------------------------------

    fn show_collections(
        &mut self,
        _: &ShowNewLinkCollections,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (all, top) = (&self.shelf.collections, &self.shelf.folder);
        let mut entries = collection_entries(all, top, &self.folder, true, &|folder| {
            Box::new(SetNewLinkFolder {
                folder: Some(folder),
            })
        });
        entries.push(Entry::Separator);
        entries.push(Entry::item(
            lang::links::new_collection(),
            SetNewLinkFolder { folder: None },
        ));
        menus::show(entries, window.mouse_position(), window, cx);
    }

    fn set_folder(
        &mut self,
        action: &SetNewLinkFolder,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.refused = None;
        self.new = None;
        if let Some(folder) = &action.folder {
            self.folder = folder.clone();
        } else {
            let name = cx.new(|cx| {
                InputState::new(window, cx).placeholder(lang::links::name_the_collection())
            });
            name.update(cx, |name, cx| name.focus(window, cx));
            self._subscriptions.push(cx.subscribe_in(
                &name,
                window,
                |this, _, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        this.save(&SaveLink, window, cx);
                    }
                },
            ));
            self.new = Some(name);
        }
        cx.notify();
    }

    fn remove_tag(&mut self, action: &RemoveLinkTag, _: &mut Window, cx: &mut Context<Self>) {
        self.tags.remove(&action.tag);
        cx.notify();
    }

    fn collection_name(&self, folder: &Path) -> SharedString {
        if folder != self.shelf.folder && folder.starts_with(&self.shelf.folder) {
            folder_name(folder)
        } else {
            lang::links::unsorted().into()
        }
    }

    // ----- From a browser --------------------------------------------------------------

    fn show_bookmark(&mut self, _: &ShowBookmark, window: &mut Window, cx: &mut Context<Self>) {
        self.start.bookmark = true;
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn copy_bookmark(&mut self, _: &CopyBookmark, _: &mut Window, cx: &mut Context<Self>) {
        // A test must leave what the user has copied alone.
        if cfg!(feature = "driver") {
            eprintln!("russmd: would copy {BOOKMARK}");
        } else {
            cx.write_to_clipboard(ClipboardItem::new_string(BOOKMARK.to_owned()));
        }
        self.copied = true;
        cx.notify();
    }

    fn close(&mut self, _: &CloseAddLink, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(Asks::Close);
    }

    /// From a text field, which has keys of its own.
    fn escape(&mut self, _: &Escape, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(Asks::Close);
    }

    // ----- Drawing ---------------------------------------------------------------------

    /// The title a browser sent, while the address is the one it sent it for.
    fn sent_title(&self, typed: &str) -> Option<String> {
        let sent = link::address(&self.start.address).ok()?;
        let title = &self.start.title;
        (!title.is_empty() && link::address(typed).is_ok_and(|now| now == sent))
            .then(|| title.clone())
    }

    fn render_fields(
        &self,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let typed = self.address.read(cx).value().to_string();
        let known = self.known(&typed, cx);
        let (save, ready) = match &known {
            Known::Already(_) => (lang::links::show_it(), true),
            Known::Nothing | Known::NotAnAddress => (lang::common::save(), false),
            _ => (lang::common::save(), !self.saving),
        };
        let says = match (&self.refused, &known) {
            (Some(refused), _) => Some((refused.clone(), palette.callout(Callout::Warning).mark)),
            (None, Known::Asking) => {
                Some((lang::links::asking(host_of(&typed)).into(), palette.muted))
            }
            _ => None,
        };
        let weak = cx.weak_entity();
        let from = self.start.sent.then(|| {
            div()
                .px(px(24.))
                .pt(px(16.))
                .text_size(px(11.5))
                .text_color(palette.muted)
                .child(lang::links::from_your_browser())
        });
        let above = if self.start.sent { 4. } else { 20. };
        let address = div().px(px(24.)).pt(px(above)).pb(px(14.)).child(
            Input::new(&self.address)
                .aria_label(lang::links::address())
                .appearance(false)
                .bordered(false)
                .px_0()
                .py_0()
                .h(px(27.))
                .font_family(SANS)
                .text_size(px(19.))
                // It goes in as it always does. That it was pasted is what lets the page
                // be asked.
                .on_paste(move |_, _, cx| {
                    let _ = weak.update(cx, |this, _| this.pasted = true);
                    false
                }),
        );
        let collection = match &self.new {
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
                            .aria_label(lang::links::name_the_collection())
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
                self.collection_name(&self.folder),
                palette,
            )
            .on_click(|_, window, cx| {
                window.dispatch_action(Box::new(ShowNewLinkCollections), cx);
            })
            .into_any_element(),
        };
        let left = match says {
            Some((says, colour)) => Some(div().text_color(colour).child(says).into_any_element()),
            None if self.start.sent => None,
            None => Some(
                div()
                    .id("how-to-bookmark")
                    .role(Role::Button)
                    .aria_label(lang::common::save_from_your_browser())
                    .text_color(palette.muted)
                    .hover({
                        let fg = palette.fg;
                        move |style| style.text_color(fg)
                    })
                    .child(lang::common::save_from_your_browser())
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(ShowBookmark), cx))
                    .into_any_element(),
            ),
        };
        div()
            .flex()
            .flex_col()
            .children(from)
            .child(address)
            .child(self.render_page_found(&typed, known, palette, cx))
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
                            .child(label(lang::links::collection(), palette))
                            .child(collection),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(label(lang::common::tags(), palette))
                            .child(self.tags.render(palette, window, cx)),
                    ),
            )
            .child(
                div()
                    .px(px(16.))
                    .child(label(lang::links::your_note(), palette))
                    .child(text_field(
                        &self.words,
                        lang::links::your_note(),
                        30.,
                        palette,
                        window,
                        cx,
                    )),
            )
            .child(
                footer(left, palette)
                    .child(button(
                        "cancel-link",
                        lang::common::cancel(),
                        Some(Box::new(CloseAddLink)),
                        palette,
                    ))
                    .child(button(
                        "save-link",
                        save,
                        ready.then(|| Box::new(SaveLink) as Box<dyn gpui_kit::Action>),
                        palette,
                    )),
            )
    }

    /// The bookmark, and what to do with it.
    fn render_bookmark(&self, palette: &Palette) -> gpui_kit::Div {
        let step = |number: &'static str, says: &'static str| {
            div()
                .flex()
                .gap(px(8.))
                .child(
                    div()
                        .w(px(14.))
                        .flex_none()
                        .text_color(palette.muted)
                        .child(number),
                )
                .child(says)
        };
        let left = self
            .copied
            .then(|| div().child(lang::common::copied()).into_any_element());
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .px(px(24.))
                    .pt(px(20.))
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .child(link_title(19.).child(lang::links::save_from_your_browser()))
                    .child(
                        div()
                            .text_color(palette.secondary)
                            .child(lang::links::a_bookmark_that_sends_the_page()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(step("1", lang::links::copy_the_bookmark()))
                            .child(step("2", lang::links::add_a_bookmark_in_your_browser()))
                            .child(step("3", lang::links::click_it_on_any_page_you())),
                    )
                    .child(
                        div()
                            .px(px(12.))
                            .py(px(9.))
                            .rounded(px(8.))
                            .bg(palette.code_background)
                            .font_family(MONO)
                            .text_size(px(11.5))
                            .line_height(px(17.))
                            .child(BOOKMARK),
                    ),
            )
            .child(
                footer(left, palette)
                    .child(button(
                        "close-bookmark",
                        lang::common::close(),
                        Some(Box::new(CloseAddLink)),
                        palette,
                    ))
                    .child(button(
                        "copy-bookmark",
                        lang::links::copy_the_bookmark_label(),
                        Some(Box::new(CopyBookmark)),
                        palette,
                    )),
            )
    }

    /// What is known of the page.
    fn render_page_found(
        &self,
        typed: &str,
        known: Known,
        palette: &Palette,
        cx: &App,
    ) -> gpui_kit::Div {
        let host = host_of(typed);
        let picture = self.picture.as_ref().map(|(_, picture)| picture.clone());
        let (title, about, says) = match known {
            Known::Nothing | Known::NotAnAddress => {
                let says = match known {
                    Known::Nothing => lang::links::the_pages_title_and_picture_appear(),
                    _ => lang::links::that_is_not_a_web_address(),
                };
                return frame(palette)
                    .items_center()
                    .justify_center()
                    .border_1()
                    .border_color(palette.hairline)
                    .text_color(palette.muted)
                    .child(says);
            }
            Known::Already(rel) => match self.shelf.links.iter().find(|had| had.rel == rel) {
                Some(had) => {
                    let today = Session::global(cx).clock.today();
                    let day = had
                        .when()
                        .map(|when| {
                            let day = dates::relative_day(when.date, today);
                            if day == lang::common::today() {
                                lang::links::today().to_owned()
                            } else if day == lang::common::yesterday() {
                                lang::links::yesterday().to_owned()
                            } else {
                                lang::links::on(&day)
                            }
                        })
                        .unwrap_or_default();
                    let folder = self.collection_name(had.folder());
                    (
                        had.page.title.clone(),
                        had.page.about.clone(),
                        lang::links::already_saved_in(&day, &folder),
                    )
                }
                None => (
                    host.clone(),
                    String::new(),
                    lang::links::already_saved().to_owned(),
                ),
            },
            Known::Waits => match self.sent_title(typed) {
                Some(title) => (
                    title,
                    String::new(),
                    lang::links::the_rest_comes_when_you_save(&host),
                ),
                None => (
                    host.clone(),
                    String::new(),
                    lang::links::its_title_and_picture_come_when().to_owned(),
                ),
            },
            Known::NeverAsked => (
                self.sent_title(typed).unwrap_or_else(|| host.clone()),
                String::new(),
                lang::links::saved_as_it_is_russ_md().to_owned(),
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
                lang::links::the_page_did_not_answer_you().to_owned(),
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
                    .child(link_title(15.).truncate().child(title))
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

impl Render for LinkBox {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::global(cx).clone();
        let (name, inside) = if self.start.bookmark {
            (
                lang::links::save_from_your_browser(),
                self.render_bookmark(&palette),
            )
        } else {
            (
                lang::common::add_a_link_label(),
                self.render_fields(&palette, window, cx),
            )
        };
        div()
            .id("add-link-box")
            .role(Role::Dialog)
            .aria_label(name)
            .key_context(ADD_LINK_CONTEXT)
            .on_action(cx.listener(Self::save))
            .on_action(cx.listener(Self::close))
            .on_action(cx.listener(Self::escape))
            .on_action(cx.listener(Self::show_collections))
            .on_action(cx.listener(Self::set_folder))
            .on_action(cx.listener(Self::remove_tag))
            .on_action(cx.listener(Self::show_bookmark))
            .on_action(cx.listener(Self::copy_bookmark))
            .w_full()
            .font_family(SANS)
            .text_color(palette.fg)
            .child(inside)
            .focus_trap("add-link", &self.focus)
    }
}

fn footer(left: Option<gpui_kit::AnyElement>, palette: &Palette) -> gpui_kit::Div {
    div()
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
                .flex()
                .text_size(px(11.5))
                .text_color(palette.muted)
                .children(left),
        )
}

/// What a picture for the box is made from.
enum Drawn {
    Bytes(Vec<u8>),
    File(PathBuf),
}

/// The box over the main window.
pub(super) struct Adding {
    pub(super) view: Entity<LinkBox>,
    /// Where the keyboard was, and goes back to.
    back_to: Option<FocusHandle>,
    _asks: Subscription,
}

impl Workspace {
    pub fn add_link(&mut self, _: &AddLink, window: &mut Window, cx: &mut Context<Self>) {
        self.open_add_link(self.start_here(), window, cx);
    }

    pub(in crate::workspace) fn add_link_to(
        &mut self,
        action: &AddLinkTo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let start = Start {
            folder: Some(action.folder.clone()),
            ..Start::default()
        };
        self.open_add_link(start, window, cx);
    }

    /// How a link is saved from a browser.
    pub fn show_bookmark(&mut self, _: &ShowBookmark, window: &mut Window, cx: &mut Context<Self>) {
        let start = Start {
            bookmark: true,
            ..Start::default()
        };
        self.open_add_link(start, window, cx);
    }

    /// `⌘V` on the page. What is not an address is left alone.
    pub(in crate::workspace) fn paste_link(
        &mut self,
        _: &PasteLink,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(address) = copied_address(cx) else {
            return;
        };
        let start = Start {
            address,
            pasted: true,
            ..self.start_here()
        };
        self.open_add_link(start, window, cx);
    }

    /// A link added on the page is to be where it is added: in the collection that is
    /// shown, or with the tag.
    fn start_here(&self) -> Start {
        let mut start = Start::default();
        if self.shows_links() {
            match self.links_place() {
                Place::Collection(folder) => start.folder = Some(folder),
                Place::Tag(key) => start.tags.push(self.tag_written(&key)),
                _ => {}
            }
        }
        start
    }

    fn open_add_link(&mut self, start: Start, window: &mut Window, cx: &mut Context<Self>) {
        if self.alone {
            return;
        }
        let back_to = match self.saved.adding.take() {
            Some(open) => open.back_to,
            None => window.focused(cx),
        };
        let shelf = self.shelf();
        let view = cx.new(|cx| LinkBox::new(start, shelf, window, cx));
        let asks = cx.subscribe_in(&view, window, |this, _, asks: &Asks, window, cx| {
            this.close_add_link(window, cx);
            match asks {
                Asks::Close => {}
                Asks::Show(link) => this.show_saved_link(link.clone(), window, cx),
                Asks::Saved(link) => {
                    if !this.shows_links() {
                        this.show_links_page(Place::All, window, cx);
                    }
                    this.saved.reveal = Some(link.clone());
                    this.refresh_links(window, cx);
                }
            }
        });
        self.saved.adding = Some(Adding {
            view,
            back_to,
            _asks: asks,
        });
        cx.notify();
    }

    fn close_add_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(adding) = self.saved.adding.take() else {
            return;
        };
        adding
            .back_to
            .unwrap_or_else(|| self.focus.clone())
            .focus(window, cx);
        cx.notify();
    }

    /// What a box in another window has to know of the links.
    pub fn shelf(&self) -> Shelf {
        Shelf::of(&self.library, &self.links_folder)
    }

    /// The box has what it knows of the links from the library, which was read again.
    pub(super) fn refresh_add_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(adding) = &self.saved.adding {
            let shelf = self.shelf();
            adding
                .view
                .update(cx, |view, cx| view.set_shelf(shelf, window, cx));
        }
    }

    // ----- What a page says of a link that is saved ------------------------------------

    /// Asks the page of a link that is saved, and fills the link in with the answer.
    /// Says whether it is one that may be asked.
    pub(super) fn ask_for_link(
        &mut self,
        link: PathBuf,
        address: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let pages = Pages::global(cx);
        let answer = pages.read(cx).answer(&address).cloned();
        if let Some(Answer::Came(clip)) = answer {
            self.fill_link(link, clip, window, cx);
            return true;
        }
        self.saved.awaiting.push((address.clone(), link));
        let asked = pages.update(cx, |pages, cx| pages.ask(&address, cx));
        if !asked {
            self.saved.awaiting.pop();
        }
        asked
    }

    pub(in crate::workspace) fn page_answered(
        &mut self,
        answered: &Answered,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (mine, others) = std::mem::take(&mut self.saved.awaiting)
            .into_iter()
            .partition::<Vec<_>, _>(|(asked, _)| *asked == answered.address);
        self.saved.awaiting = others;
        for (_, link) in mine {
            self.fill_link(link, answered.clip.clone(), window, cx);
        }
        cx.notify();
    }

    fn fill_link(
        &mut self,
        link: PathBuf,
        clip: Option<Arc<Clip>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let today = Session::global(cx).clock.today();
        match clip {
            Some(clip) => self.edit_link(link, What::Fill(clip, today), window, cx),
            None => {
                if let Some(details) = &mut self.saved.details
                    && details.link == link
                {
                    details.said = Some(lang::links::its_page_did_not_answer().into());
                }
            }
        }
    }

    /// A link was made, from a box or from a card in a note. `ask` is its address, if its
    /// page is to be asked.
    pub fn link_is_made(
        &mut self,
        link: PathBuf,
        ask: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(address) = ask {
            self.ask_for_link(link, address, window, cx);
        }
        self.disk_changed();
        cx.notify();
    }

    /// Shows a link among the others, with the keyboard on it.
    pub fn show_saved_link(&mut self, link: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.saved.search = None;
        self.show_links_page(Place::All, window, cx);
        self.saved.reveal = Some(link);
        self.refresh_links(window, cx);
    }

    /// The box over the window, on its scrim.
    pub(in crate::workspace) fn render_add_link(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let view = self.saved.adding.as_ref()?.view.clone();
        let outside = cx.listener(|this, _, window, cx| {
            // A click outside loses nothing that was typed.
            let empty = this
                .saved
                .adding
                .as_ref()
                .is_some_and(|adding| adding.view.read(cx).is_empty(cx));
            if empty {
                this.close_add_link(window, cx);
            }
            cx.stop_propagation();
        });
        let sheet = div()
            .mt(px(TOP))
            .w(px(WIDTH))
            .max_w_full()
            .flex_none()
            .rounded(px(18.))
            .bg(palette.bg)
            .shadow(palette.panel_shadow())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(view);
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
}

/// The address on the clipboard, if that is what is on it. Nothing reads the clipboard
/// but a paste and the shortcut that saves a link.
pub fn copied_address(cx: &App) -> Option<String> {
    // A test must not depend on what the user has copied.
    let copied = if cfg!(feature = "driver") {
        std::env::var("RUSSMD_DRIVER_CLIPBOARD").ok()
    } else {
        cx.read_from_clipboard().and_then(|item| item.text())
    };
    copied.and_then(|text| link::address(&text).ok())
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
        .and_then(|address| page::host(&address))
        .unwrap_or_default()
}
