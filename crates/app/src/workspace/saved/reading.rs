//! Reading a saved page here (the plan, section 3.31, "The reader"): its text, drawn as a
//! note is in the read view, in the place of the cards.
//!
//! The text is markdown in the link's own file. When it is not there yet the page is asked
//! for it once, because the user pressed Read, and what comes is saved. What is marked in
//! it is in the file too, as words, and is looked for in the text each time it is drawn.

use std::ops::Range;
use std::path::PathBuf;

use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, ParentElement, Role, ScrollEvent, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Window,
    base::TextSelection,
    base::text::{MarkdownExtensions, RangeHighlight, RenderedText, TextView, TextViewState},
    component::input::{InputEvent, InputState},
    div, px,
};
use russmd_core::article::{self, Places, Why};
use russmd_core::link::{self, Change};
use russmd_core::theme::Accent;
use russmd_core::{library, links, page};

use super::{What, can_be_read, link_title};
use crate::actions::{
    CloseLinkDetails, FetchPageText, HighlightPassage, OpenClip, OpenSavedLink, ReadChosenLink,
    ReadSavedLink, RemoveHighlight, ScrollPage, ToggleLinkDetails,
};
use crate::assets::Icon;
use crate::menus::{self, Entry};
use crate::reader::{self, Diagrams, NoteFolder};
use crate::settings_window::{button, counted};
use crate::theme::{NoteType, Palette};
use crate::tip;
use crate::workspace::list_header::button as header_button;
use crate::workspace::{Workspace, columns, finding, icon};

/// The key contexts of a page that is being read, and of its bare keys.
pub const PAGE_CONTEXT: &str = "SavedPage";
pub const PAGE_KEYS: &str = "SavedPage && !Input";

pub(super) struct Reading {
    pub(super) link: PathBuf,
    view: Entity<TextViewState>,
    extensions: MarkdownExtensions,
    /// The title and the text the view has.
    drawn: Option<(String, String)>,
    text: Option<String>,
    /// The site is being asked.
    asking: bool,
    /// Why there is no text, or none newer.
    why: Option<Why>,
    /// Which reading of the file or the site is the latest.
    job: u64,
    /// What is marked, as places in what the view shows, and what they were found in.
    marks: Vec<(Range<usize>, String)>,
    marked: Option<(RenderedText, Vec<String>)>,
    /// A passage to go to when it is drawn.
    go_to: Option<SharedString>,
    /// The find bar over the page.
    find: Option<PageFind>,
    _drawn: Subscription,
}

struct PageFind {
    input: Entity<InputState>,
    /// Where the words are, as places in what the view shows.
    matches: Vec<Range<usize>>,
    current: Option<usize>,
    _subscription: Subscription,
}

fn page_extensions(cx: &App) -> MarkdownExtensions {
    reader::extensions(
        &Diagrams::painter(cx),
        &NoteFolder::default(),
        Palette::global(cx).marker(),
    )
}

/// What is said when there is nothing to read.
fn reason(why: &Why) -> (&'static str, String) {
    match why {
        Why::NotAsked => (
            "This page is not asked for its text",
            "Its address is on your own network, or has a key in it.".to_owned(),
        ),
        Why::Video => ("This is a video", "Open it in your browser.".to_owned()),
        Why::Failed(detail) => ("The page did not come", first_upper(detail)),
        Why::SignIn => (
            "The site asks you to sign in",
            "Open the page in your browser to read it.".to_owned(),
        ),
        Why::NoText => (
            "No text was found on this page",
            "Some pages are only put together in a browser.".to_owned(),
        ),
    }
}

fn first_upper(detail: &str) -> String {
    let detail = detail.trim_end_matches('.');
    let mut letters = detail.chars();
    let first: String = letters
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .collect();
    format!("{first}{}.", letters.as_str())
}

impl Workspace {
    // ----- Opening and closing ---------------------------------------------------------

    pub(in crate::workspace) fn read_chosen_link(
        &mut self,
        _: &ReadChosenLink,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.saved.reading.is_some() {
            self.close_page(window, cx);
        } else if let Some(link) = self.saved.at.clone() {
            let read = ReadSavedLink {
                link,
                passage: None,
            };
            self.read_saved_link(&read, window, cx);
        }
    }

    pub(in crate::workspace) fn read_saved_link(
        &mut self,
        action: &ReadSavedLink,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let link = self.library.link_at(&action.link);
        let Some(link) = link.filter(|link| can_be_read(link)).cloned() else {
            return;
        };
        if let Some(reading) = &mut self.saved.reading
            && reading.link == link.rel
        {
            reading.go_to = action.passage.clone();
            reading.marked = None;
            self.draw_highlights(cx);
            return;
        }
        if !self.shows_links() {
            self.show_saved_link(link.rel.clone(), window, cx);
        }
        // The details stay when they are of the page that is opened.
        let others = self.saved.details.as_ref();
        if others.is_some_and(|details| details.link != link.rel) {
            self.put_link_details_away(window, cx);
        }
        let view = cx.new(|cx| TextViewState::markdown("", cx));
        // The text is parsed a moment after the view is given it, and only then can what is
        // marked be found in it.
        let drawn = cx.observe(&view, |this, _, cx| {
            this.draw_highlights(cx);
            cx.notify();
        });
        self.saved.at = Some(link.rel.clone());
        if let Some(row) = self.row_of_link(&link.rel) {
            self.saved.at_row = row;
        }
        self.saved.reading = Some(Reading {
            find: None,
            link: link.rel,
            view,
            extensions: page_extensions(cx),
            drawn: None,
            text: None,
            asking: false,
            why: None,
            job: 0,
            marks: Vec::new(),
            marked: None,
            go_to: action.passage.clone(),
            _drawn: drawn,
        });
        self.saved.focus.focus(window, cx);
        self.load_page(true, window, cx);
        cx.notify();
    }

    pub(super) fn close_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.saved.reading.take().is_some() {
            self.saved.focus.focus(window, cx);
            cx.notify();
        }
    }

    /// The folder has been read again: the file may say something else.
    pub(super) fn refresh_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(reading) = &self.saved.reading else {
            return;
        };
        if self.library.link_at(&reading.link).is_none() {
            self.close_page(window, cx);
            return;
        }
        self.load_page(false, window, cx);
        self.draw_highlights(cx);
    }

    // ----- The text --------------------------------------------------------------------

    /// Reads the text in the link's file. With `ask`, the site is asked when there is none.
    fn load_page(&mut self, ask: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(reading) = &mut self.saved.reading else {
            return;
        };
        // What is being asked for is newer than the file.
        if reading.asking {
            return;
        }
        reading.job += 1;
        let job = reading.job;
        let path = self.root.join(&reading.link);
        let read = cx.background_spawn(async move {
            library::read_note(&path).map(|contents| link::page_text(&contents))
        });
        cx.spawn_in(window, async move |this, cx| {
            let text = read.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let reading = this.saved.reading.as_mut();
                let Some(reading) = reading.filter(|reading| reading.job == job) else {
                    return;
                };
                match text {
                    Ok(Some(text)) => {
                        reading.text = Some(text);
                        this.draw_page(cx);
                    }
                    Ok(None) if ask => this.ask_for_text(window, cx),
                    // It was asked for a moment ago and is not in the file yet.
                    Ok(None) => this.draw_page(cx),
                    Err(error) => this.report(&error, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::workspace) fn fetch_page_text(
        &mut self,
        _: &FetchPageText,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ask_for_text(window, cx);
        cx.notify();
    }

    fn ask_for_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(reading) = &mut self.saved.reading else {
            return;
        };
        let Some(saved) = self.library.link_at(&reading.link) else {
            return;
        };
        if reading.asking {
            return;
        }
        reading.asking = true;
        reading.why = None;
        reading.job += 1;
        let job = reading.job;
        let address = saved.page.address.clone();
        let asked = cx.background_spawn(async move { article::fetch(&address) });
        cx.spawn_in(window, async move |this, cx| {
            let came = asked.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let reading = this.saved.reading.as_mut();
                let Some(reading) = reading.filter(|reading| reading.job == job) else {
                    return;
                };
                reading.asking = false;
                match came {
                    Ok(page) => {
                        reading.text = Some(page.text.clone());
                        let link = reading.link.clone();
                        let change = Change::Text(page.text);
                        this.edit_link(link, What::Change(change), window, cx);
                        this.draw_page(cx);
                    }
                    Err(why) => reading.why = Some(why),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Gives the view the text, under the link's title.
    fn draw_page(&mut self, cx: &mut Context<Self>) {
        let Some(reading) = &mut self.saved.reading else {
            return;
        };
        let Some(link) = self.library.link_at(&reading.link) else {
            return;
        };
        let Some(text) = reading.text.clone() else {
            return;
        };
        let next = (link.page.title.clone(), text);
        if reading.drawn.as_ref() == Some(&next) {
            return;
        }
        let shown = article::shown(&next.0, &next.1);
        reading.drawn = Some(next);
        reading.marked = None;
        reading
            .view
            .update(cx, |view, cx| view.set_text(&shown, cx));
    }

    pub(in crate::workspace) fn scroll_page(
        &mut self,
        action: &ScrollPage,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(reading) = &self.saved.reading {
            let list = reading.view.read(cx).list_state().clone();
            let height = list.viewport_bounds().size.height;
            list.scroll_by(height * (action.by as f32 / 100.));
            cx.notify();
        }
    }

    /// The theme is another one: the page and its marks are drawn in its colours.
    pub(in crate::workspace) fn restyle_page(&mut self, cx: &mut Context<Self>) {
        let extensions = page_extensions(cx);
        if let Some(reading) = &mut self.saved.reading {
            reading.extensions = extensions;
            reading.marked = None;
            self.draw_highlights(cx);
        }
    }

    // ----- What is marked --------------------------------------------------------------

    /// Finds each passage in the text and washes it with the marker's ink.
    fn draw_highlights(&mut self, cx: &mut Context<Self>) {
        let Some(reading) = &mut self.saved.reading else {
            return;
        };
        let Some(link) = self.library.link_at(&reading.link) else {
            return;
        };
        let rendered = reading.view.read(cx).rendered_text();
        let wanted = &link.page.highlights;
        let same = reading
            .marked
            .as_ref()
            .is_some_and(|(text, had)| *text == rendered && had == wanted);
        if same || rendered.as_str().is_empty() {
            return;
        }
        let places = Places::new(rendered.as_str());
        reading.marks = wanted
            .iter()
            .filter_map(|words| Some((places.find(words)?, words.clone())))
            .collect();
        let palette = Palette::global(cx);
        let (ink, wash, strong) = (palette.marker(), palette.accent_wash, palette.current_match);
        let mut washes: Vec<RangeHighlight> = reading
            .marks
            .iter()
            .map(|(at, _)| RangeHighlight::new(at.clone(), ink))
            .collect();
        // What Find has found is over what the user marked.
        if let Some(find) = &mut reading.find {
            find.matches = links::occurrences(rendered.as_str(), &find.input.read(cx).value());
            find.current = (!find.matches.is_empty())
                .then(|| find.current.unwrap_or(0).min(find.matches.len() - 1));
            washes.extend(find.matches.iter().enumerate().map(|(at, range)| {
                let colour = if find.current == Some(at) {
                    strong
                } else {
                    wash
                };
                RangeHighlight::new(range.clone(), colour)
            }));
        }
        let go_to = reading.go_to.take();
        let reveal = go_to.and_then(|words| places.find(&words));
        reading.marked = Some((rendered, wanted.clone()));
        reading.view.update(cx, |view, cx| {
            if washes.is_empty() {
                view.clear_range_highlights(cx);
            } else if let Err(error) = view.set_range_highlights(washes, cx) {
                eprintln!("russmd: marks in a saved page: {error:?}");
            }
            if let Some(at) = reveal
                && let Err(error) = view.reveal_range(at, cx)
            {
                eprintln!("russmd: going to a mark in a saved page: {error:?}");
            }
        });
    }

    // ----- Finding ---------------------------------------------------------------------

    /// Opens the find bar over the page that is being read. Says whether there is one.
    pub(in crate::workspace) fn find_in_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        // The words the links were searched for, which may be why this page is open.
        let searched = self.saved.typed(cx).trim().to_owned();
        let Some(reading) = self.saved.reading.as_mut() else {
            return false;
        };
        if reading.drawn.is_none() {
            return true;
        }
        if reading.find.is_none() {
            let known =
                !links::occurrences(reading.view.read(cx).rendered_text().as_str(), &searched)
                    .is_empty();
            let input = cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder("Find in page")
                    .default_value(if known { searched } else { String::new() })
            });
            let subscription =
                cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
                    match event {
                        InputEvent::Change => {
                            if let Some(find) = this.page_find() {
                                find.current = None;
                            }
                            this.page_found(cx);
                        }
                        InputEvent::PressEnter { .. } => this.page_find_step(true, window, cx),
                        InputEvent::Focus | InputEvent::Blur => {}
                    }
                });
            reading.find = Some(PageFind {
                input,
                matches: Vec::new(),
                current: None,
                _subscription: subscription,
            });
        }
        if let Some(find) = &reading.find {
            find.input.update(cx, |input, cx| {
                input.select_all(window, cx);
                input.focus(window, cx);
            });
        }
        self.page_found(cx);
        true
    }

    fn page_find(&mut self) -> Option<&mut PageFind> {
        self.saved.reading.as_mut()?.find.as_mut()
    }

    /// Finds and marks the words again, and brings the current ones into view.
    fn page_found(&mut self, cx: &mut Context<Self>) {
        if let Some(reading) = &mut self.saved.reading {
            reading.marked = None;
        }
        self.draw_highlights(cx);
        let Some(reading) = &self.saved.reading else {
            return;
        };
        let current = reading
            .find
            .as_ref()
            .and_then(|find| find.matches.get(find.current?).cloned());
        if let Some(range) = current {
            reading.view.update(cx, |view, cx| {
                if let Err(error) = view.reveal_range(range, cx) {
                    eprintln!("russmd: going to a match in a saved page: {error:?}");
                }
            });
        }
        cx.notify();
    }

    pub(in crate::workspace) fn page_find_step(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(find) = self.page_find() else {
            self.find_in_page(window, cx);
            return;
        };
        let count = find.matches.len();
        if count == 0 {
            return;
        }
        let on = find.current.unwrap_or(0);
        find.current = Some(if forward { on + 1 } else { on + count - 1 } % count);
        self.page_found(cx);
    }

    /// Takes the find bar off the page, and gives the page the keyboard.
    pub(in crate::workspace) fn put_away_page_find(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(reading) = &mut self.saved.reading else {
            return;
        };
        if reading.find.take().is_some() {
            self.saved.focus.focus(window, cx);
            self.page_found(cx);
        }
    }

    fn render_page_find(&self, palette: &Palette, cx: &App) -> Option<impl IntoElement + use<>> {
        let find = self.saved.reading.as_ref()?.find.as_ref()?;
        let count = match (find.current, find.matches.len()) {
            (_, 0) if find.input.read(cx).value().is_empty() => String::new(),
            (_, 0) => "No matches".to_owned(),
            (current, count) => format!("{} of {count}", current.unwrap_or(0) + 1),
        };
        Some(finding::bar(
            &find.input,
            "Find in page",
            count,
            None,
            palette,
        ))
    }

    /// The selection, as a place in what the view shows.
    fn passage(&self, cx: &App) -> Option<Range<usize>> {
        let view = self.saved.reading.as_ref()?.view.read(cx);
        let rendered = view.rendered_text();
        let at = rendered.range_for_source(view.selected_source_range()?)?;
        let words = rendered.as_str().get(at.clone())?;
        (!words.trim().is_empty()).then_some(at)
    }

    /// The passage that is marked already and has all of the selection in it.
    fn marked_passage(&self, selected: &Range<usize>) -> Option<&str> {
        let marks = &self.saved.reading.as_ref()?.marks;
        marks
            .iter()
            .find(|(at, _)| at.start <= selected.start && selected.end <= at.end)
            .map(|(_, words)| words.as_str())
    }

    pub(in crate::workspace) fn highlight_passage(
        &mut self,
        _: &HighlightPassage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(selected) = self.passage(cx) else {
            return;
        };
        let Some(reading) = &self.saved.reading else {
            return;
        };
        let link = reading.link.clone();
        let mut changes = Vec::new();
        if let Some(words) = self.marked_passage(&selected) {
            changes.push(Change::Unhighlight(words.to_owned()));
        } else {
            // Passages that meet become one.
            let mut whole = selected;
            for (at, words) in &reading.marks {
                if at.start < whole.end && whole.start < at.end {
                    whole = whole.start.min(at.start)..whole.end.max(at.end);
                    changes.push(Change::Unhighlight(words.clone()));
                }
            }
            let rendered = reading.view.read(cx).rendered_text();
            let Some(words) = rendered.as_str().get(whole) else {
                return;
            };
            changes.push(Change::Highlight(words.to_owned()));
        }
        // The selection is the window's, and the ink is seen only without it.
        TextSelection::clear(window, cx);
        for change in changes {
            self.edit_link(link.clone(), What::Change(change), window, cx);
        }
        cx.notify();
    }

    pub(in crate::workspace) fn remove_highlight(
        &mut self,
        action: &RemoveHighlight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let change = Change::Unhighlight(action.passage.to_string());
        self.edit_link(action.link.clone(), What::Change(change), window, cx);
    }

    fn page_menu(&self, cx: &App) -> Vec<Entry> {
        let Some(reading) = &self.saved.reading else {
            return Vec::new();
        };
        let mut entries = Vec::new();
        if let Some(selected) = self.passage(cx) {
            let marked = self.marked_passage(&selected).is_some();
            let label = if marked {
                "Remove Highlight"
            } else {
                "Highlight"
            };
            entries.push(Entry::item(label, HighlightPassage));
            entries.push(Entry::Separator);
        }
        entries.push(Entry::item(
            "Open in Browser",
            OpenSavedLink {
                link: reading.link.clone(),
            },
        ));
        entries.push(Entry::item("Fetch Text Again", FetchPageText));
        entries
    }

    // ----- Drawing ---------------------------------------------------------------------

    /// The passages that are marked, in the details. A click on one goes to it.
    pub(super) fn render_highlights(
        &self,
        link: &std::path::Path,
        passages: &[String],
        palette: &Palette,
    ) -> impl IntoElement + use<> {
        let ink = palette.folder_colour(Accent::Ochre);
        let hover = palette.field;
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .children(passages.iter().enumerate().map(|(at, words)| {
                let words = SharedString::from(words.clone());
                let go = ReadSavedLink {
                    link: link.to_owned(),
                    passage: Some(words.clone()),
                };
                let gone = RemoveHighlight {
                    link: link.to_owned(),
                    passage: words.clone(),
                };
                let group = SharedString::from(format!("highlight-{at}"));
                div()
                    .id(("highlight", at))
                    .role(Role::Button)
                    .aria_label(words.clone())
                    .group(group.clone())
                    .relative()
                    .pl(px(10.))
                    .pr(px(20.))
                    .py(px(3.))
                    .border_l_2()
                    .border_color(ink)
                    .rounded_r(px(6.))
                    .hover(move |style| style.bg(hover))
                    .cursor_pointer()
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .child(div().line_clamp(4).text_ellipsis().child(words))
                    .on_click(move |_, window, cx| {
                        window.dispatch_action(Box::new(go.clone()), cx);
                    })
                    .child(
                        div()
                            .id(("remove-highlight", at))
                            .role(Role::Button)
                            .aria_label("Remove highlight")
                            .absolute()
                            .top(px(4.))
                            .right(px(3.))
                            .size(px(16.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(4.))
                            .opacity(0.)
                            .group_hover(group, |button| button.opacity(1.))
                            .child(icon(Icon::Close, 9., palette.secondary))
                            .tooltip(tip::plain("Remove highlight"))
                            .on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                window.dispatch_action(Box::new(gone.clone()), cx);
                            }),
                    )
            }))
    }

    pub(super) fn render_page(
        &self,
        frame: &columns::Frame,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(reading) = &self.saved.reading else {
            return div().into_any_element();
        };
        let Some(link) = self.library.link_at(&reading.link) else {
            return div().flex_1().into_any_element();
        };
        let selected = self.passage(cx);
        let marked = selected
            .as_ref()
            .is_some_and(|selected| self.marked_passage(selected).is_some());
        let host = page::host(&link.page.address).unwrap_or_default();
        let about = match &reading.text {
            _ if reading.asking => format!("{host} · Asking for its text…"),
            Some(_) if reading.why.is_some() => {
                format!("{host} · It could not be fetched again, so this is the text you had")
            }
            Some(text) => {
                let minutes = counted(article::minutes(text), "minute", "minutes");
                format!("{host} · {minutes}")
            }
            None => host,
        };
        let header = div()
            .flex_none()
            .h(px(48.))
            .flex()
            .items_center()
            .gap(px(4.))
            .pl(px(10.))
            .pr(px(12.))
            .border_b_1()
            .border_color(palette.hairline)
            .child(frame.beside_strip())
            .child(
                header_button(
                    "close-page",
                    "Back to the links",
                    Icon::ChevronLeft,
                    palette,
                )
                .tooltip(tip::keyed("Back to the links", ReadChosenLink))
                .on_click(|_, window, cx| {
                    window.dispatch_action(Box::new(ReadChosenLink), cx);
                }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.5))
                    .text_color(palette.secondary)
                    .child(about),
            )
            .children(selected.is_some().then(|| {
                let label = if marked {
                    "Remove Highlight"
                } else {
                    "Highlight"
                };
                button(
                    "highlight-passage",
                    label,
                    Some(Box::new(HighlightPassage)),
                    palette,
                )
                .tooltip(tip::keyed(label, HighlightPassage))
            }))
            .child(
                header_button("page-details", "Details", Icon::Info, palette)
                    .tooltip(tip::plain("Details"))
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(ToggleLinkDetails), cx);
                    }),
            )
            .child(button(
                "open-page",
                "Open in Browser",
                Some(Box::new(OpenSavedLink {
                    link: reading.link.clone(),
                })),
                palette,
            ));
        let body = match (&reading.drawn, &reading.why) {
            (Some(_), _) => self.render_page_text(reading, palette, cx),
            (None, Some(why)) => render_nothing(why, &reading.link, palette),
            (None, None) => div().flex_1().into_any_element(),
        };
        div()
            .id("saved-page")
            .role(Role::Article)
            .aria_label(link.page.title.clone())
            .flex_1()
            .min_w_0()
            .m(px(10.))
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(12.))
            .bg(palette.bg)
            .shadow(palette.sheet_shadow())
            .text_color(palette.fg)
            .child(header)
            .children(self.render_callouts(palette))
            .child(body)
            .into_any_element()
    }

    fn render_page_text(
        &self,
        reading: &Reading,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let note_type = NoteType::global(cx);
        let text = reader::body(TextView::new(&reading.view), &note_type)
            .style(reader::raw_style(palette, cx))
            .markdown_extensions(reading.extensions.clone())
            .selectable(true)
            .scrollable(true)
            // There is no picture in the text, and none would be fetched if there were.
            .image_source(|address| reader::image(&PathBuf::new(), &PathBuf::new(), address))
            .on_link_click(|address, _, window, cx| {
                // Only what is on the web is a link in a page's text.
                if page::host(address).is_some() {
                    let open = OpenClip {
                        address: address.clone(),
                        whole_card: false,
                    };
                    window.dispatch_action(Box::new(open), cx);
                }
            });
        div()
            .id("saved-page-text")
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .justify_center()
            .pt(px(reader::PAGE_TOP))
            .px(px(reader::PAGE_SIDE))
            // The text scrolls under the pointer; the margins beside it scroll it too.
            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                let Some(reading) = &this.saved.reading else {
                    return;
                };
                let list = reading.view.read(cx).list_state().clone();
                if !list.viewport_bounds().contains(&event.position) {
                    let delta = event.delta.pixel_delta(window.line_height());
                    list.scroll_by(-delta.y);
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    menus::show(this.page_menu(cx), event.position, window, cx);
                }),
            )
            .child(note_type.column().h_full().child(text))
            .children(self.render_page_find(palette, cx))
            .into_any_element()
    }
}

/// The page when it has no text to show, and why.
fn render_nothing(why: &Why, link: &std::path::Path, palette: &Palette) -> AnyElement {
    let (title, about) = reason(why);
    let again = matches!(why, Why::Failed(_) | Why::NoText);
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .px(px(48.))
        .child(link_title(20.).child(title))
        .child(
            div()
                .max_w(px(420.))
                .text_center()
                .text_size(px(13.))
                .text_color(palette.secondary)
                .child(about),
        )
        .child(
            div()
                .mt(px(10.))
                .flex()
                .gap(px(8.))
                .font_weight(FontWeight::NORMAL)
                .children(again.then(|| {
                    button(
                        "ask-again",
                        "Try Again",
                        Some(Box::new(FetchPageText)),
                        palette,
                    )
                }))
                .child(button(
                    "open-instead",
                    "Open in Browser",
                    Some(Box::new(OpenSavedLink {
                        link: link.to_owned(),
                    })),
                    palette,
                ))
                .child(button(
                    "back-to-links",
                    "Back",
                    Some(Box::new(CloseLinkDetails)),
                    palette,
                )),
        )
        .into_any_element()
}
