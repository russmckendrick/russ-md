//! The window's columns: dragging the sidebar and the note list wider or narrower, hiding
//! and showing each, and focus mode, which is the sheet alone (the plan, sections 3.1 and
//! 3.9; the design document, sections 3 and 9).
//!
//! What is remembered, and how the columns share a narrow window, is `core::layout`. The
//! dividers are GPUI Kit's resize handles with nothing drawn in them: the band, the
//! cursor and the drag are the Kit's, and the sidebar is told from the note list by the
//! tone of its glass.

use std::rc::Rc;

use gpui_kit::{
    Animation, AnimationExt, AnyElement, AppContext, Axis, Context, DragMoveEvent, Empty,
    IntoElement, ParentElement, Render, Styled, Window,
    base::{InteractiveElementExt, resize_handle},
    div, ease_out_quint, px,
};
use russmd_core::layout::{Columns, LIST_DEFAULT, Layout, SIDEBAR_DEFAULT};

use super::Workspace;
use crate::actions::{CancelName, CloseSearch, ToggleFocusMode, ToggleNoteList, ToggleSidebar};
use crate::layout;
use crate::motion;
use crate::theme::Palette;

/// How long a column takes to slide away or back (the design document, section 9).
/// The design document, section 9, in milliseconds.
const SLIDE: u64 = 180;
/// The room the traffic lights need above the note list when it is the first column.
const LIGHTS_ABOVE_LIST: f32 = 28.;
/// The room the traffic lights need at the left of the note header in focus mode.
const LIGHTS_BESIDE_STRIP: f32 = 56.;
/// What is added to the sheet's left margin with no note list beside it, to make its inset
/// 10 all round.
const LONE_INSET: f32 = 8.;

/// The sidebar's edge is being dragged.
#[derive(Clone)]
pub(super) struct ResizeSidebar;

/// The note list's edge is being dragged.
#[derive(Clone)]
pub(super) struct ResizeList;

// A drag has to draw something that follows the pointer. The divider itself is what is
// seen to move, so these draw nothing.
impl Render for ResizeSidebar {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

impl Render for ResizeList {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// A column was hidden or shown and is sliding to its place.
#[derive(Clone, Copy)]
pub(super) struct Slide {
    /// Counts the slides, so that each one is an animation of its own.
    number: usize,
    /// The layout it slides from.
    from: Layout,
}

/// The measurements that depend on which columns are on show.
#[derive(Clone, Copy, PartialEq)]
struct Shape {
    columns: Columns,
    above_list: f32,
    beside_strip: f32,
    sheet_inset: f32,
}

fn shape(layout: &Layout, window_width: f32) -> Shape {
    let focus = layout.is_focus_mode();
    Shape {
        columns: layout.columns(window_width),
        above_list: if layout.sidebar {
            0.
        } else {
            LIGHTS_ABOVE_LIST
        },
        beside_strip: if focus { LIGHTS_BESIDE_STRIP } else { 0. },
        sheet_inset: if layout.list { 0. } else { LONE_INSET },
    }
}

/// The widths and insets to draw with, and where they are sliding from.
#[derive(Clone, Copy)]
pub(super) struct Frame {
    now: Shape,
    /// Set while a column slides.
    from: Option<(usize, Shape)>,
    pub sidebar_shown: bool,
    pub list_shown: bool,
}

impl Frame {
    /// Whether the sidebar is drawn: it is on show, or it is sliding away.
    pub fn draws_sidebar(&self) -> bool {
        self.sidebar_shown || self.from.is_some_and(|(_, from)| from.columns.sidebar > 0.)
    }

    pub fn draws_list(&self) -> bool {
        self.list_shown || self.from.is_some_and(|(_, from)| from.columns.list > 0.)
    }

    /// The width the sidebar's rows are laid out in, whatever is on show of it.
    pub fn sidebar_width(&self) -> f32 {
        if self.now.columns.sidebar > 0. {
            self.now.columns.sidebar
        } else {
            self.from.map_or(0., |(_, from)| from.columns.sidebar)
        }
    }

    pub fn list_width(&self) -> f32 {
        if self.now.columns.list > 0. {
            self.now.columns.list
        } else {
            self.from.map_or(0., |(_, from)| from.columns.list)
        }
    }

    /// Where the dividers are, from the window's left side: the sidebar's and the note
    /// list's. `None` for a column that is hidden, and for both while a column slides.
    pub fn dividers(&self) -> (Option<f32>, Option<f32>) {
        if self.from.is_some() {
            return (None, None);
        }
        let columns = self.now.columns;
        (
            self.sidebar_shown.then_some(columns.sidebar),
            self.list_shown.then_some(columns.sidebar + columns.list),
        )
    }

    /// A box that is `pick(shape)` wide, sliding there from where it was. What is inside
    /// keeps its own width and its right-hand edge, so it slides and is not squeezed.
    fn sliding_width(
        &self,
        key: &'static str,
        pick: fn(&Shape) -> f32,
        content: Option<AnyElement>,
    ) -> AnyElement {
        let to = pick(&self.now);
        let holder = div()
            .flex_none()
            .h_full()
            .overflow_hidden()
            .flex()
            .justify_end()
            .children(content);
        match self.from {
            Some((number, from)) if pick(&from) != to => {
                let from = pick(&from);
                holder
                    .with_animation(
                        (key, number),
                        Animation::new(motion::lasting(SLIDE)).with_easing(ease_out_quint()),
                        move |holder, delta| holder.w(px(from + (to - from) * delta)),
                    )
                    .into_any_element()
            }
            _ => holder.w(px(to)).into_any_element(),
        }
    }

    /// The sidebar on its glass, at its width or on its way there.
    pub fn sidebar(&self, content: AnyElement, palette: &Palette) -> AnyElement {
        let glazed = div()
            .h_full()
            .flex_none()
            .bg(palette.sidebar_glass)
            .child(content)
            .into_any_element();
        self.sliding_width("slide-sidebar", |shape| shape.columns.sidebar, Some(glazed))
    }

    /// How wide the line between the sidebar and the note list is. The two tones of glass
    /// part them, and there is none; Increase Contrast asks for one.
    pub fn rule_beside_list(&self, palette: &Palette) -> f32 {
        if self.sidebar_shown && palette.increase_contrast {
            1.
        } else {
            0.
        }
    }

    /// Where the note list's header is, from the window's top left corner.
    pub fn list_header(&self) -> (f32, f32) {
        (self.now.columns.sidebar, self.now.above_list)
    }

    pub fn list(&self, content: AnyElement) -> AnyElement {
        self.sliding_width("slide-list", |shape| shape.columns.list, Some(content))
    }

    /// The extra margin at the sheet's left with no note list beside it.
    pub fn sheet_inset(&self) -> AnyElement {
        self.sliding_width("slide-inset", |shape| shape.sheet_inset, None)
    }

    /// The room left for the traffic lights at the start of the note header.
    pub fn beside_strip(&self) -> AnyElement {
        self.sliding_width("slide-strip", |shape| shape.beside_strip, None)
    }

    /// The room left for the traffic lights above the note list.
    pub fn above_list(&self) -> AnyElement {
        let to = self.now.above_list;
        let space = div().flex_none();
        match self.from {
            Some((number, from)) if from.above_list != to => {
                let from = from.above_list;
                space
                    .with_animation(
                        ("slide-above-list", number),
                        Animation::new(motion::lasting(SLIDE)).with_easing(ease_out_quint()),
                        move |space, delta| space.h(px(from + (to - from) * delta)),
                    )
                    .into_any_element()
            }
            _ => space.h(px(to)).into_any_element(),
        }
    }
}

impl Workspace {
    /// `⌘\`: hides the sidebar, or shows it.
    pub(super) fn toggle_sidebar(
        &mut self,
        _: &ToggleSidebar,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.change_columns(window, cx, Layout::toggle_sidebar);
    }

    /// Hides the note list, or shows it.
    pub(super) fn toggle_note_list(
        &mut self,
        _: &ToggleNoteList,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.change_columns(window, cx, Layout::toggle_list);
    }

    /// `⌘⇧\`: the sheet alone, or back to the columns there were.
    pub(super) fn toggle_focus_mode(
        &mut self,
        _: &ToggleFocusMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.change_columns(window, cx, Layout::toggle_focus_mode);
    }

    /// Shows the sidebar if it is hidden: something in it is about to be used.
    pub(super) fn reveal_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !layout::get(cx).sidebar {
            self.change_columns(window, cx, Layout::toggle_sidebar);
        }
    }

    /// Shows the note list if it is hidden.
    pub(super) fn reveal_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !layout::get(cx).list {
            self.change_columns(window, cx, Layout::toggle_list);
        }
    }

    /// Hides or shows columns, with the slide. With Reduce Motion the change is at once.
    fn change_columns(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: fn(&mut Layout),
    ) {
        let from = layout::get(cx);
        layout::change(cx, change);
        let now = layout::get(cx);
        if now == from {
            return;
        }
        // What was being typed in a column that is going is put away with it.
        if !now.list && self.search.is_some() {
            self.close_search(&CloseSearch, window, cx);
        }
        if !now.sidebar {
            self.put_away_calendar(window, cx);
        }
        if !now.sidebar && self.renaming.is_some() {
            self.cancel_name(&CancelName, window, cx);
        }
        self.keyboard_leaves_hidden_columns(window, cx);
        if motion::still() {
            self.slide = None;
        } else {
            let number = self.slide.map_or(1, |slide| slide.number + 1);
            self.slide = Some(Slide { number, from });
            // When it has arrived, a hidden column is no longer drawn at all.
            cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(motion::lasting(SLIDE)).await;
                let _ = this.update(cx, |this, cx| {
                    if this.slide.is_some_and(|slide| slide.number == number) {
                        this.slide = None;
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        cx.notify();
    }

    pub(super) fn drag_sidebar_edge(
        &mut self,
        event: &DragMoveEvent<ResizeSidebar>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let edge = f32::from(event.event.position.x);
        let width = f32::from(window.viewport_size().width);
        layout::change(cx, |layout| layout.drag_sidebar(edge, width));
    }

    pub(super) fn drag_list_edge(
        &mut self,
        event: &DragMoveEvent<ResizeList>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let edge = f32::from(event.event.position.x);
        let width = f32::from(window.viewport_size().width);
        layout::change(cx, |layout| layout.drag_list(edge, width));
    }

    /// The widths and insets for this frame.
    pub(super) fn frame(&self, window: &Window, cx: &Context<Self>) -> Frame {
        let width = f32::from(window.viewport_size().width);
        let mut layout = layout::get(cx);
        if self.alone {
            // The sheet and nothing else, as in focus mode.
            layout.sidebar = false;
            layout.list = false;
        }
        // The Explore and Links pages are as wide as the list and the sheet. A search still
        // has its field and its results in the list.
        if (self.exploring() || self.shows_links()) && self.search.is_none() {
            layout.list = false;
        }
        Frame {
            now: shape(&layout, width),
            from: self
                .slide
                .map(|slide| (slide.number, shape(&slide.from, width))),
            sidebar_shown: layout.sidebar,
            list_shown: layout.list,
        }
    }

    /// The two dividers, over the boundaries they move. Nothing is drawn in them: the
    /// pointer changes over a divider, as it does in Finder and in Notes. A double click
    /// puts the column back to the width it started with.
    pub(super) fn render_dividers(&self, frame: &Frame) -> Vec<AnyElement> {
        let (sidebar, list) = frame.dividers();
        let nothing = Rc::new(
            |_: &gpui_kit::base::ResizeHandleContext,
             _: &mut Window,
             _: &mut gpui_kit::App|
             -> Option<AnyElement> { Some(Empty.into_any_element()) },
        );
        let mut dividers = Vec::new();
        if let Some(at) = sidebar {
            dividers.push(
                div()
                    .absolute()
                    .top_0()
                    .left(px(at))
                    .w_0()
                    .h_full()
                    .child(
                        resize_handle("sidebar-divider", Axis::Horizontal)
                            .with_appearance(nothing.clone())
                            .on_drag(ResizeSidebar, |drag, _, _, cx| cx.new(|_| drag.clone()))
                            .on_double_click(|_, _, cx| {
                                layout::change(cx, |layout| {
                                    layout.sidebar_width = SIDEBAR_DEFAULT;
                                });
                            }),
                    )
                    .into_any_element(),
            );
        }
        if let Some(at) = list {
            dividers.push(
                div()
                    .absolute()
                    .top_0()
                    .left(px(at))
                    .w_0()
                    .h_full()
                    .child(
                        resize_handle("list-divider", Axis::Horizontal)
                            .with_appearance(nothing)
                            .on_drag(ResizeList, |drag, _, _, cx| cx.new(|_| drag.clone()))
                            .on_double_click(|_, _, cx| {
                                layout::change(cx, |layout| layout.list_width = LIST_DEFAULT);
                            }),
                    )
                    .into_any_element(),
            );
        }
        dividers
    }
}
