//! The box that saves a link, over whatever app is in front (the plan, section 3.31). It is
//! the one the Links page opens, in the capture panel's window.
//!
//! It opens with what a browser sent, or with the address on the clipboard. A page is not
//! asked for either until the link is saved: a web page can open an address of the app's,
//! and what is on the clipboard was put there for some other reason.

use gpui_kit::{
    Animation, AnimationExt, AppContext, Context, Entity, Global, InteractiveElement, IntoElement,
    ParentElement, Render, Styled, Subscription, Task, Window, div, ease_out_quint, px, size,
};
use russmd_core::library::{self, Library};

use super::{APPEAR, DISAPPEAR, Form, Panel, RISE, open, open_panel, tint};
use crate::actions::CloseCapture;
use crate::main_window;
use crate::motion;
use crate::session::Session;
use crate::theme::Palette;
use crate::workspace::{self, Asks, LinkBox, Shelf, Start, copied_address};

/// What was typed in the box and not saved, for as long as the app runs, and what the box
/// is to open with next.
#[derive(Default)]
struct Unsent {
    kept: Option<Start>,
    next: Option<Start>,
}

impl Global for Unsent {}

/// Opens the box, or closes it if it is open: what its shortcut does.
pub fn toggle(cx: &mut gpui_kit::App) {
    let copied = copied_address(cx).unwrap_or_default();
    let unsent = cx.default_global::<Unsent>();
    // What was typed comes back, unless another address has been copied since.
    unsent.next = Some(match unsent.kept.take() {
        Some(kept) if copied.is_empty() || kept.address == copied => kept,
        _ => Start {
            address: copied,
            ..Start::default()
        },
    });
    super::toggle_form(Form::Link, cx);
}

/// Opens the box with a page a browser sent, in place of whatever panel is open.
pub fn with_page(page: Start, cx: &mut gpui_kit::App) {
    cx.defer(move |cx| {
        let showing = open_panel(cx);
        if let Some(window) = showing {
            let _ = window.update(cx, |_, window, cx| {
                window.dispatch_action(Box::new(CloseCapture), cx);
            });
        }
        cx.spawn(async move |cx| {
            if showing.is_some() {
                cx.background_executor().timer(super::faded_out()).await;
            }
            cx.update(|cx| {
                cx.default_global::<Unsent>().next = Some(page);
                if open_panel(cx).is_none() {
                    open(Form::Link, cx);
                }
            });
        })
        .detach();
    });
}

pub(super) struct LinkPanel {
    view: Entity<LinkBox>,
    closing: bool,
    was_active: bool,
    /// The notes folder being read, when no window has read it.
    _reading: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl LinkPanel {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let start = cx.default_global::<Unsent>().next.take();
        let session = Session::global(cx);
        let places = session.settings.places();
        let links = places.links.to_owned();
        let root = session.notes_folder().map(std::path::PathBuf::from);
        let here = workspace::Current::get(cx)
            .filter(|(_, workspace)| Some(workspace.read(cx).root()) == root.as_deref())
            .map(|(_, workspace)| workspace.read(cx).shelf());
        // With the main window closed nothing has read the folder. The box is there at
        // once, and knows of the links there are a moment later.
        let reading = match (&here, root) {
            (None, Some(root)) => {
                let settings = session.settings.clone();
                let job =
                    cx.background_spawn(async move { library::scan(&root, settings.places()) });
                Some(cx.spawn_in(window, async move |this, cx| match job.await {
                    Ok(library) => {
                        let _ = this.update_in(cx, |this: &mut LinkPanel, window, cx| {
                            let shelf = shelf_of(&library, cx);
                            this.view
                                .update(cx, |view, cx| view.set_shelf(shelf, window, cx));
                        });
                    }
                    Err(error) => eprintln!("russmd: {error}"),
                }))
            }
            _ => None,
        };
        let shelf = here.unwrap_or_else(|| Shelf::empty(&links));
        let view = cx.new(|cx| LinkBox::new(start.unwrap_or_default(), shelf, window, cx));
        let subscriptions = vec![
            cx.subscribe_in(&view, window, |this, _, asks: &Asks, window, cx| {
                match asks {
                    Asks::Close | Asks::Saved(_) => {}
                    Asks::Show(link) => {
                        let link = link.clone();
                        main_window::show_and(cx, move |workspace, window, cx| {
                            workspace.show_saved_link(link, window, cx);
                        });
                    }
                }
                this.close(window, cx);
            }),
            cx.observe_global_in::<Palette>(window, |_, window, cx| {
                tint(window, cx);
                cx.notify();
            }),
            // Clicking away closes it, and what was typed is kept.
            cx.observe_window_activation(window, |this, window, cx| {
                if window.is_window_active() {
                    this.was_active = true;
                } else if this.was_active {
                    if !this.closing {
                        let kept = this.view.read(cx).unsent(cx);
                        cx.default_global::<Unsent>().kept = kept;
                    }
                    this.close(window, cx);
                }
            }),
        ];
        LinkPanel {
            view,
            closing: false,
            was_active: false,
            _reading: reading,
            _subscriptions: subscriptions,
        }
    }

    fn close_asked(&mut self, _: &CloseCapture, window: &mut Window, cx: &mut Context<Self>) {
        if !self.closing {
            let kept = self.view.read(cx).unsent(cx);
            cx.default_global::<Unsent>().kept = kept;
        }
        self.close(window, cx);
    }

    /// Fades the panel out and closes it.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.closing, true) {
            return;
        }
        cx.notify();
        cx.spawn_in(window, async move |_, cx| {
            cx.background_executor()
                .timer(motion::lasting(DISAPPEAR))
                .await;
            let _ = cx.update(|window, cx| {
                let panel = cx.default_global::<Panel>();
                panel.window = None;
                panel.form = None;
                window.remove_window();
            });
        })
        .detach();
    }
}

fn shelf_of(library: &Library, cx: &gpui_kit::App) -> Shelf {
    let settings = &Session::global(cx).settings;
    Shelf::of(library, settings.places().links)
}

impl Render for LinkPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.was_active |= window.is_window_active();
        let still = motion::still();
        let closing = self.closing;
        let duration = motion::lasting(if closing || still { DISAPPEAR } else { APPEAR });
        let viewport = window.viewport_size();
        // The window is as tall as what is in it, as the capture panel is.
        let sheet = div()
            .w_full()
            .flex()
            .flex_col()
            .child(self.view.clone())
            .on_children_prepainted(move |children, window, _| {
                let Some(sheet) = children.first() else {
                    return;
                };
                let wanted = sheet.size.height;
                if (wanted - viewport.height).abs() > px(0.5) {
                    window.on_next_frame(move |window, _| {
                        window.resize(size(px(Form::Link.width()), wanted));
                    });
                }
            });
        let root = div()
            .id("link-panel")
            .key_context(super::LINK_KEY_CONTEXT)
            .on_action(cx.listener(Self::close_asked));
        #[cfg(feature = "driver")]
        let root = root.on_action(crate::menus::pick);
        root.size_full()
            .overflow_hidden()
            .child(sheet.relative().with_animation(
                if closing { "link-out" } else { "link-in" },
                Animation::new(duration).with_easing(ease_out_quint()),
                move |sheet, delta| {
                    if closing {
                        sheet.opacity(1. - delta)
                    } else if still {
                        sheet.opacity(delta)
                    } else {
                        sheet.top(px(RISE * (1. - delta))).opacity(delta)
                    }
                },
            ))
    }
}
