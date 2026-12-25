//! Renaming a tag in every note that has it, or taking it out of them (the plan, section
//! 3.13; the design document, section 7.23): the sheet that shows what would change before
//! anything does. The change to a note's text is `core::retag`, and the writing is a job
//! in the filing queue, so that it can be taken back.

use std::path::{Path, PathBuf};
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
use russmd_core::compare::Kind;
use russmd_core::compared::{self, Drawn};
use russmd_core::link::{self, Place};
use russmd_core::retag::{NotExactly, Retag};
use russmd_core::theme::Status;
use russmd_core::{tags, vault};

use super::filing::Job;
use super::info::past::{Size, render_line};
use super::{Selection, Workspace, icon};
use crate::actions::{
    ChangeTag, CloseTagPanel, RemoveShownTag, RemoveTag, RenameShownTag, RenameTag,
};
use crate::assets::Icon;
use crate::motion;
use crate::session::Session;
use crate::settings_window::{button_labelled, counted};
use crate::theme::{NoteType, Palette, SERIF};

mod adding;

pub(super) use adding::AddTagPanel;
pub use adding::{ADD_TAG_CONTEXT, ADD_TAG_KEYS};

pub const TAG_PANEL_CONTEXT: &str = "TagPanel";

const WIDTH: f32 = 480.;
const TOP: f32 = 96.;
const PREVIEW: f32 = 264.;
/// How many lines of the notes are shown. The rest are counted.
const SHOWN: usize = 300;
/// How long typing rests before the notes are gone through again.
const REST: Duration = Duration::from_millis(60);

/// A note that has the tag, as it is on the disk.
struct Tagged {
    rel: PathBuf,
    title: SharedString,
    folder: SharedString,
    text: String,
    /// It is a saved web page and not a note.
    link: bool,
}

/// What the sheet's button would do, and what is said about it.
#[derive(Default)]
struct Ready {
    retag: Option<Retag>,
    /// The notes that change, with what each holds and is to hold.
    notes: Vec<PathBuf>,
    edits: Vec<(String, String)>,
    /// How many of them are links.
    links: usize,
    /// How many of them change in their front matter.
    in_front: usize,
    /// Those that cannot be changed without changing something else, by title.
    left: Vec<SharedString>,
    rows: Vec<Row>,
    /// How many notes are not among the rows.
    more: usize,
}

enum Row {
    Note {
        title: SharedString,
        folder: SharedString,
    },
    Line(Drawn),
}

/// The sheet while it is open.
pub(super) struct TagPanel {
    /// The tag, by its key, and its name as the sidebar has it.
    key: String,
    name: SharedString,
    /// Where the new name is typed. There is none when the tag is to go.
    input: Option<Entity<InputState>>,
    /// The tags nested under it, by name.
    under: Vec<SharedString>,
    /// Every tag there is, by key, to know when two become one.
    keys: Vec<String>,
    tagged: std::sync::Arc<Vec<Tagged>>,
    /// How many notes were not looked at, since they have not been downloaded, and how
    /// many could not be read.
    away: usize,
    unread: usize,
    ready: Option<Ready>,
    work: Option<Task<()>>,
    focus: FocusHandle,
    /// Where the keyboard was, and goes back to.
    back_to: Option<FocusHandle>,
    _subscriptions: Vec<Subscription>,
}

/// What is wrong with a name that is typed for the tag `name`.
fn trouble(typed: &str, name: &str) -> Option<&'static str> {
    if typed.is_empty() {
        Some("Type the tag’s new name.")
    } else if typed == name {
        Some("That is its name now. Type another.")
    } else if tags::is_name(typed) {
        None
    } else if typed.chars().any(char::is_alphabetic)
        || !typed
            .chars()
            .all(|character| character.is_numeric() || matches!(character, '_' | '-' | '/'))
    {
        Some("A tag can hold letters, digits, _, - and /, with no spaces.")
    } else {
        Some("A tag needs at least one letter.")
    }
}

/// The name that is typed, without the `#` that may be typed out of habit.
fn named(typed: &str) -> &str {
    let typed = typed.trim();
    typed.strip_prefix('#').unwrap_or(typed)
}

fn changed(note: &Tagged, retag: &Retag) -> Result<Option<String>, NotExactly> {
    if note.link {
        link::retagged(&note.text, &note.rel, retag)
    } else {
        retag.apply(&note.text)
    }
}

/// Goes through the notes that have the tag. Without a change to make, the lines that have
/// the tag are shown as they are.
fn go_through(tagged: &[Tagged], key: &str, retag: Option<Retag>) -> Ready {
    let mut ready = Ready::default();
    // Any other name finds the lines that have the tag.
    let other = Retag::rename(key, &format!("{key}-"));
    let mut full = false;
    for note in tagged {
        let after = match &retag {
            Some(retag) => match changed(note, retag) {
                Ok(Some(after)) => Some(after),
                Ok(None) => continue,
                Err(_) => {
                    ready.left.push(note.title.clone());
                    continue;
                }
            },
            None => None,
        };
        if !full {
            let lines: Vec<Drawn> = match &after {
                Some(after) => compared::changed(&note.text, after),
                None => other
                    .as_ref()
                    .and_then(|other| changed(note, other).ok().flatten())
                    .map(|after| compared::changed(&note.text, &after))
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|line| line.kind == Kind::Removed)
                    .map(Drawn::unmarked)
                    .collect(),
            };
            ready.rows.push(Row::Note {
                title: note.title.clone(),
                folder: note.folder.clone(),
            });
            ready.rows.extend(lines.into_iter().map(Row::Line));
            full = ready.rows.len() >= SHOWN;
        } else {
            ready.more += 1;
        }
        if let Some(after) = after {
            if tags::front_matter(&note.text) != tags::front_matter(&after) {
                ready.in_front += 1;
            }
            ready.links += usize::from(note.link);
            ready.notes.push(note.rel.clone());
            ready.edits.push((note.text.clone(), after));
        }
    }
    ready.retag = retag;
    ready
}

impl TagPanel {
    fn typed(&self, cx: &App) -> Option<String> {
        let input = self.input.as_ref()?;
        Some(named(&input.read(cx).value()).to_owned())
    }

    /// The change that is asked for, or what stands in its way.
    fn asked(&self, cx: &App) -> Result<Retag, &'static str> {
        const NOT_A_TAG: &str = "This tag cannot be changed.";
        match self.typed(cx) {
            Some(typed) => match trouble(&typed, &self.name) {
                Some(trouble) => Err(trouble),
                None => Retag::rename(&self.key, &typed).ok_or(NOT_A_TAG),
            },
            None => Retag::remove(&self.key).ok_or(NOT_A_TAG),
        }
    }

    /// What is ready to be done, if it is what is asked for now.
    fn to_do(&self, cx: &App) -> Option<&Ready> {
        let asked = self.asked(cx).ok()?;
        self.ready
            .as_ref()
            .filter(|ready| ready.retag.as_ref() == Some(&asked) && !ready.notes.is_empty())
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
            crate::menus::Entry::item("Rename Tag…", RenameTag { tag: tag.clone() }),
            crate::menus::Entry::item("Remove Tag…", RemoveTag { tag: tag.clone() }),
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
        let key = tags::key(tag.trim_start_matches('#'));
        let Some(name) = self.tags.iter().find(|tag| tag.key == key) else {
            return;
        };
        let name: SharedString = name.name.clone().into();
        let back_to = match self.tag_panel.take() {
            Some(open) => open.back_to,
            None => window.focused(cx),
        };
        let focus = cx.focus_handle();
        let mut subscriptions = Vec::new();
        let input = rename.then(|| {
            let input = cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder("New name")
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
        let under = self
            .tags
            .iter()
            .filter(|tag| tag.key != key && tags::is_under(&tag.key, &key))
            .map(|tag| tag.name.clone().into())
            .collect();
        self.tag_panel = Some(TagPanel {
            name,
            input,
            under,
            keys: self.tags.iter().map(|tag| tag.key.clone()).collect(),
            tagged: Default::default(),
            away: self.library.notes.iter().filter(|note| note.cloud).count()
                + self.library.links.iter().filter(|link| link.cloud).count(),
            unread: 0,
            ready: None,
            work: None,
            focus,
            back_to,
            _subscriptions: subscriptions,
            key,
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
        let has = self.index.tagged(&panel.key);
        let links = self.links_with_tag(&panel.key);
        let named = |rel: &Path, title: &str, link: bool| {
            let folder = rel.parent().unwrap_or(Path::new(""));
            let folder = folder.display().to_string().replace('/', " / ");
            let title = SharedString::from(title.to_owned());
            (rel.to_owned(), title, SharedString::from(folder), link)
        };
        let library = &self.library;
        let notes: Vec<(PathBuf, SharedString, SharedString, bool)> = library
            .notes
            .iter()
            .filter(|note| has.contains(&note.rel) && !note.cloud)
            .map(|note| named(&note.rel, &note.title, false))
            .chain(
                library
                    .links
                    .iter()
                    .filter(|link| links.contains(&link.rel) && !link.cloud)
                    .map(|link| named(&link.rel, &link.page.title, true)),
            )
            .collect();
        let root = self.root.clone();
        let work = cx.spawn(async move |this, cx| {
            let (tagged, unread) = cx
                .background_spawn(async move {
                    let count = notes.len();
                    let tagged: Vec<Tagged> = notes
                        .into_iter()
                        .filter_map(|(rel, title, folder, link)| {
                            let text = vault::read_whole(&root, &rel).ok()?;
                            Some(Tagged {
                                rel,
                                title,
                                folder,
                                text,
                                link,
                            })
                        })
                        .collect();
                    let unread = count - tagged.len();
                    (tagged, unread)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Some(panel) = &mut this.tag_panel {
                    panel.tagged = tagged.into();
                    panel.unread = unread;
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
        if panel.tagged.is_empty() {
            // They are still being read, and are gone through when they have been.
            return;
        }
        let retag = panel.asked(cx).ok();
        let (key, tagged) = (panel.key.clone(), panel.tagged.clone());
        let work = cx.spawn(async move |this, cx| {
            if rest {
                cx.background_executor().timer(REST).await;
            }
            let ready = cx
                .background_spawn(async move { go_through(&tagged, &key, retag) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Some(panel) = &mut this.tag_panel {
                    panel.ready = Some(ready);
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
        if self
            .tag_panel
            .as_ref()
            .is_none_or(|panel| panel.to_do(cx).is_none())
        {
            return;
        }
        let ready = self.tag_panel.as_mut().and_then(|panel| panel.ready.take());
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
        let there = |key: &str| self.tags.iter().any(|tag| tag.key == key);
        let now = |key: &str| {
            let now = tags::key(&retag.named(key)?);
            (!there(key) && there(&now)).then_some(now)
        };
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
        if changed.is_empty() && failed.is_empty() {
            return;
        }
        let names = |notes: &[PathBuf]| {
            let names: Vec<String> = notes
                .iter()
                .map(|rel| {
                    let note = self.library.note_at(rel).map(|note| note.title.clone());
                    let link = || Some(self.library.link_at(rel)?.page.title.clone());
                    let title = note.or_else(link);
                    format!("“{}”", title.unwrap_or_else(|| super::filing::stem_of(rel)))
                })
                .collect();
            in_a_row(&names)
        };
        let mut said = Vec::new();
        if !changed.is_empty() {
            let verb = if changed.len() == 1 { "has" } else { "have" };
            said.push(format!(
                "{} {verb} changed since, so the tag was left as it is there.",
                names(changed)
            ));
        }
        if !failed.is_empty() {
            said.push(format!("{} could not be written.", names(failed)));
        }
        let count = changed.len() + failed.len();
        self.call_out(
            Status::Warning,
            format!(
                "The tag was not changed in {}",
                counted(count, "file", "files")
            ),
            said.join(" "),
            None,
            cx,
        );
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
        let rename = panel.input.is_some();
        let title = format!(
            "{} “{}”",
            if rename { "Rename" } else { "Remove" },
            panel.name
        );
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
                    .font_family(SERIF)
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
                            .aria_label("New name")
                            .appearance(false)
                            .bordered(false)
                            .px_0()
                            .py_0()
                            .h_5()
                            .text_size(px(13.)),
                    ),
                )
        });
        let to_do = panel.to_do(cx);
        let count = to_do.map_or(0, |ready| ready.notes.len());
        let links = to_do.map_or(0, |ready| ready.links);
        let what = match links {
            0 => counted(count, "Note", "Notes"),
            links if links == count => counted(count, "Link", "Links"),
            // Which are which is said above the lines.
            _ => format!("{count} Places"),
        };
        let label = match (rename, count) {
            (true, 0) => "Rename".to_owned(),
            (true, _) => format!("Rename in {}", what),
            (false, 0) => "Remove".to_owned(),
            (false, _) => format!("Remove from {}", what),
        };
        let footer = div()
            .flex()
            .justify_end()
            .gap(px(8.))
            .mt(px(14.))
            .child(button_labelled(
                "tag-cancel",
                "Cancel".into(),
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
                    .is_none_or(|typed| typed == *panel.name || typed.is_empty())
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
                    .child(told(&self.tag_words(panel, cx), palette)),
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

    /// What is said of the change, in pieces, those that matter most in a heavier weight.
    fn tag_words(&self, panel: &TagPanel, cx: &App) -> Vec<(String, bool)> {
        let retag = match panel.asked(cx) {
            Ok(retag) => retag,
            Err(trouble) => return vec![(trouble.to_owned(), false)],
        };
        let Some(ready) = panel
            .ready
            .as_ref()
            .filter(|ready| ready.retag.as_ref() == Some(&retag))
        else {
            // For a moment, while it is worked out.
            return Vec::new();
        };
        let mut words: Vec<(String, bool)> = Vec::new();
        let mut say = |text: &str| words.push((text.to_owned(), false));
        let count = ready.notes.len();
        let notes = notes_and_links(count - ready.links, ready.links);
        let front = match ready.in_front {
            0 => String::new(),
            _ if count == 1 => ", in its front matter".to_owned(),
            front if front == count => ", in their front matter".to_owned(),
            front => format!(", {front} of them in their front matter"),
        };
        let under = panel
            .under
            .first()
            .map(|first| (first, retag.named(first), panel.under.len()));
        if count == 0 {
            say("Nothing changes.");
        } else if let Some(to) = retag.to() {
            let to_key = tags::key(to);
            if to_key != panel.key && panel.keys.contains(&to_key) {
                say("There is already a ");
                words.push((format!("#{to}"), true));
                words.push((". The two become one. ".into(), false));
            }
            words.push((notes, true));
            let verb = if count == 1 { "changes" } else { "change" };
            words.push((format!(" {verb}{front}."), false));
            if let Some((first, Some(now), under)) = under {
                let more = match under {
                    1 => " ".to_owned(),
                    more => format!(" The {more} tags under it go with it: "),
                };
                words.push((more, false));
                words.push((format!("#{first}"), true));
                words.push((" becomes ".into(), false));
                words.push((format!("#{now}"), true));
                let rest = if under == 1 { "." } else { ", and so on." };
                words.push((rest.into(), false));
            }
        } else {
            say("It is taken out of ");
            words.push((notes, true));
            words.push((format!("{front}."), false));
            if let Some((first, _, under)) = under {
                words.push((" ".into(), false));
                words.push((format!("#{first}"), true));
                let rest = match under {
                    1 => " is under it and goes too.".to_owned(),
                    2 => " and one more under it go too.".to_owned(),
                    more => format!(" and {} more under it go too.", more - 1),
                };
                words.push((rest, false));
            }
        }
        if !ready.left.is_empty() {
            let names: Vec<String> = ready
                .left
                .iter()
                .map(|title| format!("“{title}”"))
                .collect();
            let stays = if names.len() == 1 { "stays" } else { "stay" };
            words.push((
                format!(
                    " {} {stays} as written: changing the tag there would change more than the tag.",
                    in_a_row(&names)
                ),
                false,
            ));
        }
        for (count, one, many) in [
            (
                panel.away,
                " One file is not downloaded and is not looked at.",
                "files are not downloaded and are not looked at.",
            ),
            (
                panel.unread,
                " One file could not be read.",
                "files could not be read.",
            ),
        ] {
            match count {
                0 => {}
                1 => words.push((one.to_owned(), false)),
                count => words.push((format!(" {count} {many}"), false)),
            }
        }
        words
    }
}

// ----- Small pieces ----------------------------------------------------------------------

/// How many notes and links there are, without the kind of which there are none.
pub(super) fn notes_and_links(notes: usize, links: usize) -> String {
    let (n, l) = (
        counted(notes, "note", "notes"),
        counted(links, "link", "links"),
    );
    match (notes, links) {
        (_, 0) => n,
        (0, _) => l,
        _ => format!("{n} and {l}"),
    }
}

/// `a`, `a and b`, `a, b and c`; of more than four, the first three and how many more.
fn in_a_row(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [name] => name.clone(),
        [first @ .., last] if names.len() <= 4 => format!("{} and {last}", first.join(", ")),
        names => format!("{} and {} more", names[..3].join(", "), names.len() - 3),
    }
}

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
    let rows = panel.ready.iter().flat_map(|ready| &ready.rows).enumerate();
    let more = panel.ready.as_ref().map_or(0, |ready| ready.more);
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
                    .font_family(SERIF)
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
        .aria_label("What changes")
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
                            .child(format!("And {}", counted(more, "more note", "more notes"))),
                    )
                }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_is_not_a_tag_is_told_why() {
        assert_eq!(trouble("job", "work"), None);
        assert_eq!(trouble("Work", "work"), None);
        for (typed, starts) in [
            ("", "Type the"),
            ("work", "That is its name"),
            ("two words", "A tag can hold"),
            ("a//b", "A tag can hold"),
            ("a.b", "A tag can hold"),
            ("2027!", "A tag can hold"),
            ("2027", "A tag needs"),
        ] {
            let told = trouble(typed, "work").unwrap_or_default();
            assert!(told.starts_with(starts), "{typed:?}: {told}");
        }
        assert_eq!(named(" #job "), "job");
    }

    #[test]
    fn notes_are_gone_through_with_what_changes_in_each() {
        let note = |name: &str, text: &str| Tagged {
            rel: format!("{name}.md").into(),
            title: name.to_owned().into(),
            folder: "".into(),
            text: text.to_owned(),
            link: false,
        };
        let notes = [
            note("A", "---\ntags: [work]\n---\nOne #work line\nAnother\n"),
            note("B", "#work - and a list\n"),
            note("C", "Nothing\n"),
        ];
        let renamed = go_through(&notes, "work", Retag::rename("work", "job"));
        assert_eq!(renamed.notes, [Path::new("A.md"), Path::new("B.md")]);
        assert_eq!((renamed.in_front, renamed.left.len()), (1, 0));
        // A note's name, then two lines each before and after; then one.
        assert_eq!(renamed.rows.len(), 1 + 4 + 1 + 2);

        let removed = go_through(&notes, "work", Retag::remove("work"));
        assert_eq!(removed.notes, [Path::new("A.md")]);
        assert_eq!(removed.left, ["B"]);

        // Nothing asked for yet: the lines that have the tag, as they are.
        let before = go_through(&notes[..1], "work", None);
        assert!(before.notes.is_empty());
        let lines: Vec<_> = before
            .rows
            .iter()
            .filter_map(|row| match row {
                Row::Line(line) => Some((line.kind, line.text.as_str())),
                Row::Note { .. } => None,
            })
            .collect();
        assert_eq!(
            lines,
            [(Kind::Same, "tags: [work]"), (Kind::Same, "One #work line")]
        );
    }

    #[test]
    fn names_are_put_in_a_row() {
        let names: Vec<String> = ["a", "b", "c", "d", "e"].map(str::to_owned).into();
        assert_eq!(in_a_row(&names[..1]), "a");
        assert_eq!(in_a_row(&names[..2]), "a and b");
        assert_eq!(in_a_row(&names[..4]), "a, b, c and d");
        assert_eq!(in_a_row(&names), "a, b, c and 2 more");
    }
}
