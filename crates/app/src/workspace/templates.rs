//! Templates in the window (the plan, section 3.32; the design document, section 7.28):
//! the panel where one is chosen for a new note, the offer of them on a note with nothing
//! in it yet, the bar over a template that is open, and what is done to one.
//!
//! A template is a note like any other, and what is done to a note is done to it by the
//! same actions. What is here is what only a template has.

use std::path::{Path, PathBuf};

use gpui_kit::{
    Animation, AnimationExt, AnyElement, App, AppContext, Context, Entity, FocusHandle, FontWeight,
    InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, Pixels, Point,
    Role, ScrollHandle, StatefulInteractiveElement, Styled, Subscription, Window,
    component::FocusTrapElement,
    component::input::{Escape, InputEvent, InputState, MoveDown, MoveLeft, MoveRight, MoveUp},
    div, ease_out_quint,
    prelude::FluentBuilder,
    px,
};
use russmd_core::formatting::Change;
use russmd_core::library::{Folder, INBOX_FOLDER};
use russmd_core::template::{self, Part, Template};
use russmd_core::{lang, rank, vault};

use super::customise::{field, plain_input};
use super::list_header::folder_name;
use super::{Mode, SheetState, Workspace, icon};
use crate::actions::{
    AddStarterTemplate, ChooseTemplate, CloseTemplates, DuplicateNotes, InsertTemplateWord,
    MakeDailyTemplate, NewEmptyNote, NewFromStarter, NewFromTemplate, NewNote, NewTemplate,
    OpenNote, RenameNote, RevealInFinder, SaveAsTemplate, SaveOpenNoteAsTemplate, SetDailyTemplate,
    SetFolderTemplate, TrashNotes,
};
use crate::assets::Icon;
use crate::folders;
use crate::menus::{self, Entry};
use crate::motion;
use crate::session::Session;
use crate::settings_window::{button, button_labelled};
use crate::template_card::{self, PAGE_LINES, PAGE_WIDTH};
use crate::theme::{Palette, SANS};
use crate::tip;

pub const TEMPLATES_CONTEXT: &str = "Templates";

/// The panel: how far down it is, how many cards are in a row and how far apart they are.
const TOP: f32 = 96.;
const ACROSS: usize = 4;
const GAP: f32 = 20.;
const EDGE: f32 = 22.;
const WIDTH: f32 = ACROSS as f32 * PAGE_WIDTH + (ACROSS - 1) as f32 * GAP + 2. * EDGE;
/// What is above and below the cards in it, and the most room they take.
const AROUND: f32 = 190.;
const TALLEST: f32 = 430.;
/// How many are offered on a note with nothing in it yet.
const OFFERED: usize = 3;
/// How many the menu of the New note button has.
const IN_MENU: usize = 12;

/// The panel while it is open.
pub(super) struct Chooser {
    /// The folder the new note is to be in.
    folder: PathBuf,
    search: Entity<InputState>,
    /// The card that `↩` begins a note from, counted through the sections.
    at: usize,
    scroll: ScrollHandle,
    focus: FocusHandle,
    /// Where the keyboard was, and goes back to.
    back_to: Option<FocusHandle>,
    _subscriptions: Vec<Subscription>,
}

/// What a note can begin from.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Choice {
    Empty,
    Yours(Template),
    /// One that the app has ready, by name, which has not been added to the folder.
    Ready(&'static str),
}

impl Choice {
    fn name(&self) -> &str {
        match self {
            Choice::Empty => lang::templates::empty_note(),
            Choice::Yours(template) => &template.name,
            Choice::Ready(name) => name,
        }
    }
}

struct Section {
    heading: &'static str,
    choices: Vec<Choice>,
}

/// The sections of the panel for what is typed: nothing, or some of a name.
fn sections(templates: &[Template], typed: &str) -> Vec<Section> {
    let typed = typed.trim();
    let mut yours = vec![Choice::Empty];
    yours.extend(templates.iter().cloned().map(Choice::Yours));
    let ready = template::ready(templates).map(Choice::Ready).collect();
    [
        (lang::common::your_templates(), yours),
        (lang::templates::ready_made(), ready),
    ]
    .into_iter()
    .map(|(heading, choices)| Section {
        heading,
        choices: if typed.is_empty() {
            choices
        } else {
            let named = choices.iter().map(|choice| (choice, choice.name()));
            rank::rank(typed, named, choices.len())
                .into_iter()
                .map(|(choice, _)| choice.clone())
                .collect()
        },
    })
    .filter(|section| !section.choices.is_empty())
    .collect()
}

/// The card `down` rows and `across` cards from the one at `at`. The rows of a section
/// begin at the left again.
fn moved(sections: &[usize], at: usize, across: isize, down: isize) -> usize {
    let mut rows: Vec<(usize, usize)> = Vec::new();
    let mut first = 0;
    for count in sections {
        for row in (0..*count).step_by(ACROSS) {
            rows.push((first + row, ACROSS.min(count - row)));
        }
        first += count;
    }
    if down == 0 {
        return at
            .saturating_add_signed(across)
            .min(first.saturating_sub(1));
    }
    let Some(row) = rows
        .iter()
        .position(|(start, length)| (*start..start + length).contains(&at))
    else {
        return 0;
    };
    let column = at - rows[row].0;
    match row.checked_add_signed(down).and_then(|row| rows.get(row)) {
        Some((start, length)) => start + column.min(length - 1),
        None => at,
    }
}

impl Workspace {
    // ----- Templates (the plan, section 3.32) --------------------------------------------

    pub(super) fn is_template(&self, note: &Path) -> bool {
        template::is_template(&self.templates_folder, note)
    }

    /// Makes a note from a template, in the folder that was named or the one on show.
    pub fn new_from_template(
        &mut self,
        action: &NewFromTemplate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let folder = self.folder_for_copy(action.folder.as_ref());
        self.put_away_chooser(false, window, cx);
        let root = self.root.clone();
        let (template, into) = (action.template.clone(), folder.clone());
        let when = Session::global(cx).clock.now();
        self.create_with(folder, window, cx, move || {
            template::create(&root, &template, &into, when).map(|(note, at)| (note, Some(at)))
        });
    }

    /// The same from one of the templates the app has ready, which is not added to the
    /// user's.
    pub(super) fn new_from_starter(
        &mut self,
        action: &NewFromStarter,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let folder = self.folder_for_copy(action.folder.as_ref());
        self.put_away_chooser(false, window, cx);
        let root = self.root.clone();
        let (name, into) = (action.name.clone(), folder.clone());
        let when = Session::global(cx).clock.now();
        self.run(
            window,
            cx,
            false,
            move || template::create_from_starter(&root, &name, &into, when),
            move |this, made, window, cx| {
                if let Some((note, at)) = made {
                    this.show_new(note, folder, Some(at), window, cx);
                }
            },
        );
    }

    pub fn new_template(&mut self, _: &NewTemplate, window: &mut Window, cx: &mut Context<Self>) {
        self.put_away_chooser(false, window, cx);
        self.create_note(PathBuf::from(&self.templates_folder), window, cx);
    }

    /// Adds one of the templates the app has ready, and opens it.
    pub fn add_starter_template(
        &mut self,
        action: &AddStarterTemplate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.put_away_chooser(false, window, cx);
        let root = self.root.clone();
        let folder = self.templates_folder.clone();
        let name = action.name.clone();
        self.run(
            window,
            cx,
            false,
            move || template::create_starter(&root, &folder, &name),
            |this, note, window, cx| {
                if let Some(note) = note {
                    this.show_note(note, window, cx);
                }
            },
        );
    }

    /// Makes a template of what a daily note has without one, has the new daily notes begin
    /// from it, and opens it to be changed.
    pub fn make_daily_template(
        &mut self,
        _: &MakeDailyTemplate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = self.root.clone();
        let folder = self.templates_folder.clone();
        let into = PathBuf::from(&folder);
        self.run(
            window,
            cx,
            false,
            move || template::create_daily_template(&root, &folder),
            move |this, note, window, cx| {
                let within = note.strip_prefix(&into).ok().map(Path::to_path_buf);
                Session::change(cx, |session| session.settings.daily_template = within);
                this.focus_on_load = true;
                this.show_note(note, window, cx);
            },
        );
    }

    /// The template the daily notes begin from has another name, or is somewhere else in
    /// its folder. Moved out of the folder it is no longer a template.
    pub(super) fn daily_template_follows(&self, from: &Path, to: &Path, cx: &mut Context<Self>) {
        if Session::global(cx).settings.daily_template().as_deref() != Some(from) {
            return;
        }
        let within = to
            .strip_prefix(&self.templates_folder)
            .ok()
            .map(Path::to_path_buf);
        Session::change(cx, |session| session.settings.daily_template = within);
    }

    // ----- Choosing one ----------------------------------------------------------------

    /// Where a new note goes that is begun from a template: a folder that was named, and
    /// otherwise the one on show. With the templates on show the note is still a note, and
    /// not another of them.
    fn folder_for_copy(&self, named: Option<&PathBuf>) -> PathBuf {
        named
            .cloned()
            .or_else(|| self.folder_of_empty_note())
            .or_else(|| Some(self.folder_for_new()).filter(|folder| !self.is_template(folder)))
            .unwrap_or_else(|| PathBuf::from(INBOX_FOLDER))
    }

    pub fn choose_template(
        &mut self,
        action: &ChooseTemplate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(open) = &self.chooser
            && action.folder.is_none()
        {
            // The key again puts it away, as it does the palette.
            let _ = open;
            self.put_away_chooser(true, window, cx);
            return;
        }
        let folder = self.folder_for_copy(action.folder.as_ref());
        let back_to = window.focused(cx);
        let search = cx
            .new(|cx| InputState::new(window, cx).placeholder(lang::templates::search_templates()));
        search.update(cx, |search, cx| search.focus(window, cx));
        let typed = cx.subscribe_in(
            &search,
            window,
            |this, search, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    let first = this.first_card(&search.read(cx).value(), cx);
                    if let Some(chooser) = &mut this.chooser {
                        chooser.at = first;
                        chooser.scroll.scroll_to_item(0);
                    }
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => this.begin_from_chosen(window, cx),
                InputEvent::Blur | InputEvent::Focus => {}
            },
        );
        self.chooser = Some(Chooser {
            folder,
            search,
            at: 0,
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
            back_to,
            _subscriptions: vec![typed],
        });
        let first = self.first_card("", cx);
        if let Some(chooser) = &mut self.chooser {
            chooser.at = first;
        }
        cx.notify();
    }

    pub(super) fn close_templates(
        &mut self,
        _: &CloseTemplates,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.put_away_chooser(true, window, cx);
    }

    fn put_away_chooser(&mut self, restore: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chooser) = self.chooser.take() else {
            return;
        };
        if restore {
            chooser
                .back_to
                .unwrap_or_else(|| self.focus.clone())
                .focus(window, cx);
        }
        cx.notify();
    }

    fn templates(&self) -> Vec<Template> {
        template::list(&self.library, &self.templates_folder)
    }

    /// The card that is chosen to begin with: the folder's own template, or the first there
    /// is. `↩` on an empty note would be no more than New Note is.
    fn first_card(&self, typed: &str, cx: &App) -> usize {
        let folder = self
            .chooser
            .as_ref()
            .and_then(|chooser| self.folder_template(&chooser.folder, cx));
        let all: Vec<Choice> = sections(&self.templates(), typed)
            .into_iter()
            .flat_map(|section| section.choices)
            .collect();
        let of_folder = all.iter().position(|choice| {
            matches!(choice, Choice::Yours(template) if Some(&template.rel) == folder.as_ref())
        });
        of_folder
            .or_else(|| all.iter().position(|choice| *choice != Choice::Empty))
            .unwrap_or(0)
    }

    fn shown_sections(&self, cx: &App) -> Vec<Section> {
        let typed = self
            .chooser
            .as_ref()
            .map(|chooser| chooser.search.read(cx).value())
            .unwrap_or_default();
        sections(&self.templates(), &typed)
    }

    fn move_choice(&mut self, across: isize, down: isize, cx: &mut Context<Self>) {
        let sections = self.shown_sections(cx);
        let counts: Vec<usize> = sections
            .iter()
            .map(|section| section.choices.len())
            .collect();
        if let Some(chooser) = &mut self.chooser {
            chooser.at = moved(&counts, chooser.at, across, down);
            // The sections are what is scrolled to.
            let mut first = 0;
            for (nth, count) in counts.iter().enumerate() {
                if (first..first + count).contains(&chooser.at) {
                    chooser.scroll.scroll_to_item(nth);
                }
                first += count;
            }
            cx.notify();
        }
    }

    fn begin_from_chosen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chooser) = &self.chooser else {
            return;
        };
        let (at, folder) = (chooser.at, chooser.folder.clone());
        let chosen = self
            .shown_sections(cx)
            .into_iter()
            .flat_map(|section| section.choices)
            .nth(at);
        if let Some(chosen) = chosen {
            window.dispatch_action(begins(&chosen, Some(folder)), cx);
        }
    }

    /// Makes an empty note in a folder, whatever its notes begin from.
    pub(super) fn new_empty_note(
        &mut self,
        action: &NewEmptyNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.put_away_chooser(false, window, cx);
        self.begin_note(action.folder.clone(), window, cx);
    }

    // ----- Making one of a note ----------------------------------------------------------

    pub(super) fn save_open_note_as_template(
        &mut self,
        _: &SaveOpenNoteAsTemplate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(note) = self.open.clone().filter(|_| !self.is_unwritten()) {
            self.save_as_template(&SaveAsTemplate { note }, window, cx);
        }
    }

    /// Makes a template of a note, and opens it. What has been typed in the note goes with
    /// it.
    pub(super) fn save_as_template(
        &mut self,
        action: &SaveAsTemplate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_template(&action.note) {
            return;
        }
        let saved = self.leave_note(window, cx);
        let root = self.root.clone();
        let folder = self.templates_folder.clone();
        let note = action.note.clone();
        cx.spawn_in(window, async move |this, cx| {
            saved.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let into = PathBuf::from(&folder);
                this.create_with(into, window, cx, move || {
                    template::create_from_note(&root, &folder, &note).map(|made| (made, None))
                });
            });
        })
        .detach();
    }

    // ----- What one is used for ------------------------------------------------------------

    pub(super) fn set_folder_template(
        &mut self,
        action: &SetFolderTemplate,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let details = folders::get(&self.root, &action.folder, cx)
            .cloned()
            .unwrap_or_default()
            .begun_from(action.template.clone());
        let root = self.root.clone();
        folders::change(cx, |folders| folders.set(&root, &action.folder, details));
        cx.notify();
    }

    /// Whether a folder's new notes can begin from a template.
    fn can_begin_from_template(&self, folder: &Path) -> bool {
        !self.is_template(folder)
            && !folder.starts_with(&self.links_folder)
            && folder != Path::new(&self.daily_folder)
    }

    /// The folders whose new notes begin from a template, in the order of the sidebar.
    fn folders_from(&self, template: &Path, cx: &App) -> Vec<PathBuf> {
        fn all(folders: &[Folder], into: &mut Vec<PathBuf>) {
            for folder in folders {
                into.push(folder.rel.clone());
                all(&folder.children, into);
            }
        }
        let mut found = Vec::new();
        all(&self.library.folders, &mut found);
        found.retain(|folder| self.folder_template(folder, cx).as_deref() == Some(template));
        found
    }

    /// What a template is used for, in a few words. `None` when it is only there to be
    /// chosen.
    fn used_for(&self, template: &Path, cx: &App) -> Option<String> {
        let daily = Session::global(cx).settings.daily_template().as_deref() == Some(template);
        let folders = self.folders_from(template, cx);
        let folders = match folders.as_slice() {
            [] => None,
            [folder] => Some(folder_name(folder).to_string()),
            several => Some(lang::templates::folders(several.len())),
        };
        match (daily, folders) {
            (false, None) => None,
            (true, None) => Some(lang::common::for_daily_notes().to_owned()),
            (false, Some(folders)) => Some(lang::templates::for_it(&folders)),
            (true, Some(folders)) => Some(lang::templates::for_daily_notes_and(&folders)),
        }
    }

    /// The daily notes and every folder, ticked where new notes begin from this template.
    fn use_for_menu(&self, template: &Path, cx: &App) -> Vec<Entry> {
        let daily = Session::global(cx).settings.daily_template().as_deref() == Some(template);
        let within = template.strip_prefix(&self.templates_folder).ok();
        let mut entries = vec![
            Entry::ticked(
                lang::templates::daily_notes(),
                daily,
                SetDailyTemplate {
                    template: within.filter(|_| !daily).map(Path::to_path_buf),
                },
            ),
            Entry::Separator,
        ];
        fn list(
            this: &Workspace,
            folders: &[Folder],
            depth: usize,
            template: &Path,
            into: &mut Vec<Entry>,
            cx: &App,
        ) {
            for folder in folders {
                if !this.can_begin_from_template(&folder.rel) {
                    continue;
                }
                let on = this.folder_template(&folder.rel, cx).as_deref() == Some(template);
                into.push(Entry::ticked(
                    format!("{}{}", "    ".repeat(depth), folder.name),
                    on,
                    SetFolderTemplate {
                        folder: folder.rel.clone(),
                        template: (!on).then(|| template.to_path_buf()),
                    },
                ));
                list(this, &folder.children, depth + 1, template, into, cx);
            }
        }
        list(self, &self.library.folders, 0, template, &mut entries, cx);
        entries
    }

    /// The menu of a template's card.
    fn template_menu(&self, template: &Path, folder: &Path, cx: &App) -> Vec<Entry> {
        let note = template.to_path_buf();
        let notes = vec![note.clone()];
        vec![
            Entry::item(
                lang::common::new_note(),
                NewFromTemplate {
                    template: note.clone(),
                    folder: Some(folder.to_path_buf()),
                },
            ),
            Entry::item(
                lang::common::edit_template(),
                OpenNote { note: note.clone() },
            ),
            Entry::Separator,
            Entry::submenu(lang::templates::use_for(), self.use_for_menu(template, cx)),
            Entry::Separator,
            Entry::item(lang::common::rename(), RenameNote { note: note.clone() }),
            Entry::item(
                lang::common::duplicate(),
                DuplicateNotes {
                    notes: notes.clone(),
                },
            ),
            Entry::item(
                lang::common::show_in_finder(),
                RevealInFinder {
                    path: self.root.join(&note),
                },
            ),
            Entry::Separator,
            Entry::item(lang::common::move_to_trash(), TrashNotes { notes }),
        ]
    }

    /// The menu of the button for a new note: an empty one, or one of the templates.
    pub(super) fn show_new_note_menu(&self, at: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let mut entries = vec![
            Entry::item(lang::common::new_note(), NewNote),
            Entry::Separator,
        ];
        let templates = self.templates();
        entries.extend(templates.iter().take(IN_MENU).map(|template| {
            Entry::item(
                template.name.clone(),
                NewFromTemplate {
                    template: template.rel.clone(),
                    folder: None,
                },
            )
        }));
        if !templates.is_empty() {
            entries.push(Entry::Separator);
        }
        entries.push(Entry::item(
            lang::common::new_note_from_template(),
            ChooseTemplate::default(),
        ));
        menus::show(entries, at, window, cx);
    }

    // ----- Words that are filled in --------------------------------------------------------

    pub(super) fn insert_template_word(
        &mut self,
        action: &InsertTemplateWord,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The menu it was chosen in is not in the editor.
        self.editor
            .update(cx, |editor, cx| editor.focus(window, cx));
        self.format(window, cx, |_, selection, _| {
            let end = selection.start + action.word.len();
            Some(Change {
                range: selection,
                with: action.word.to_string(),
                select: end..end,
            })
        });
    }

    // ----- Drawing -----------------------------------------------------------------------

    /// The start of what a choice says, for its page.
    fn parts_of(&self, choice: &Choice, cx: &App) -> Vec<(Part, String)> {
        let text = match choice {
            Choice::Empty => None,
            Choice::Yours(template) => self.index.text(&template.rel),
            Choice::Ready(name) => template::starter(name),
        };
        let now = Session::global(cx).clock.now();
        text.map(|text| template::picture(text, now, PAGE_LINES))
            .unwrap_or_default()
    }

    pub(super) fn render_chooser(
        &self,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let chooser = self.chooser.as_ref()?;
        let place = folder_name(&chooser.folder);
        let sections = self.shown_sections(cx);
        let none = sections.is_empty();
        let mut nth = 0;
        let sections: Vec<AnyElement> = sections
            .iter()
            .map(|section| {
                let cards: Vec<AnyElement> = section
                    .choices
                    .iter()
                    .map(|choice| {
                        let card = self.render_choice(nth, choice, chooser, palette, cx);
                        nth += 1;
                        card
                    })
                    .collect();
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .pb(px(22.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(palette.secondary)
                            .child(section.heading),
                    )
                    .child(div().flex().flex_wrap().gap(px(GAP)).children(cards))
                    .into_any_element()
            })
            .collect();
        let tallest =
            (f32::from(window.viewport_size().height) - TOP - AROUND).clamp(160., TALLEST);
        let sheet = div()
            .id("templates-panel")
            .role(Role::Group)
            .aria_label(lang::templates::new_note_from_a_template())
            .key_context(TEMPLATES_CONTEXT)
            // From the field, whose own these keys are.
            .on_action(|_: &Escape, window, cx| {
                window.dispatch_action(Box::new(CloseTemplates), cx);
            })
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| {
                this.move_choice(0, -1, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| {
                this.move_choice(0, 1, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &MoveLeft, _, cx| {
                this.move_choice(-1, 0, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &MoveRight, _, cx| {
                this.move_choice(1, 0, cx);
                cx.stop_propagation();
            }))
            .mt(px(TOP))
            .w(px(WIDTH))
            .max_w_full()
            .flex_none()
            .flex()
            .flex_col()
            .py(px(16.))
            .rounded(px(18.))
            .bg(palette.bg)
            .shadow(palette.panel_shadow())
            .text_color(palette.fg)
            // A press on the panel leaves the keyboard in the field.
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_mouse_down(MouseButton::Right, |_, window, _| window.prevent_default())
            .child(
                div()
                    .px(px(EDGE))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .h(px(28.))
                    .mb(px(12.))
                    .child(icon(Icon::Template, 18., palette.secondary))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family(SANS)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(17.))
                            .child(lang::templates::new_note_in(&place)),
                    ),
            )
            .child(
                div().px(px(EDGE)).mb(px(16.)).child(
                    field(palette)
                        .h(px(28.))
                        .child(icon(Icon::Search, 14., palette.muted))
                        .child(plain_input(
                            &chooser.search,
                            lang::templates::search_templates(),
                        )),
                ),
            )
            .child(
                div()
                    .id("template-cards")
                    .max_h(px(tallest))
                    .overflow_y_scroll()
                    .track_scroll(&chooser.scroll)
                    .flex()
                    .flex_col()
                    .px(px(EDGE))
                    // Room for the shadow of the first row's pages.
                    .pt(px(2.))
                    .children(sections)
                    .children(none.then(|| {
                        div()
                            .py(px(28.))
                            .flex()
                            .justify_center()
                            .text_size(px(13.))
                            .text_color(palette.muted)
                            .child(lang::templates::no_templates_match())
                    })),
            )
            .child(
                div()
                    .px(px(EDGE))
                    .pt(px(12.))
                    .border_t_1()
                    .border_color(palette.hairline)
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(button(
                        "chooser-new-template",
                        lang::common::new_template(),
                        Some(Box::new(NewTemplate)),
                        palette,
                    ))
                    .child(div().flex_1())
                    .child(button(
                        "chooser-cancel",
                        lang::common::cancel(),
                        Some(Box::new(CloseTemplates)),
                        palette,
                    )),
            )
            .focus_trap("templates-panel", &chooser.focus);
        Some(
            div()
                .id("templates-scrim")
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_start()
                .justify_center()
                .px(px(24.))
                .bg(palette.scrim)
                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                    window.dispatch_action(Box::new(CloseTemplates), cx);
                    cx.stop_propagation();
                })
                .child(sheet)
                .with_animation(
                    "templates-fade",
                    Animation::new(motion::moving(140)).with_easing(ease_out_quint()),
                    |overlay, delta| overlay.opacity(delta),
                ),
        )
    }

    fn render_choice(
        &self,
        nth: usize,
        choice: &Choice,
        chooser: &Chooser,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let page = template_card::page(&self.parts_of(choice, cx), palette);
        let selected = chooser.at == nth;
        let begin = begins(choice, Some(chooser.folder.clone()));
        let about = match choice {
            Choice::Yours(template) => self.used_for(&template.rel, cx),
            Choice::Empty | Choice::Ready(_) => None,
        };
        let name = choice.name().to_owned();
        let (wanted, folder) = (choice.clone(), chooser.folder.clone());
        template_card::card(("template-choice", nth), page, &name, palette)
            .role(Role::Button)
            .aria_label(match choice {
                Choice::Empty => lang::templates::new_empty_note().to_owned(),
                _ => lang::templates::new_note_from(&name),
            })
            .aria_selected(selected)
            .when(selected, |card| card.bg(palette.selection))
            .children(about.map(|about| {
                div()
                    .truncate()
                    .text_size(px(11.5))
                    .text_color(palette.secondary)
                    .child(about)
            }))
            .on_click(move |_, window, cx| window.dispatch_action(begin.boxed_clone(), cx))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    let entries = match &wanted {
                        Choice::Empty => return,
                        Choice::Yours(template) => this.template_menu(&template.rel, &folder, cx),
                        Choice::Ready(name) => vec![
                            Entry::item(
                                lang::common::new_note(),
                                NewFromStarter {
                                    name: (*name).into(),
                                    folder: Some(folder.clone()),
                                },
                            ),
                            Entry::item(
                                lang::templates::add_to_your_templates(),
                                AddStarterTemplate {
                                    name: (*name).into(),
                                },
                            ),
                        ],
                    };
                    if let Some(chooser) = &mut this.chooser {
                        chooser.at = nth;
                    }
                    cx.notify();
                    menus::show(entries, event.position, window, cx);
                }),
            )
            .into_any_element()
    }

    /// The folder of the note on the sheet, if nothing has been written in it yet.
    fn folder_of_empty_note(&self) -> Option<PathBuf> {
        let doc = self.doc.as_ref()?;
        let open = self.open.as_ref()?;
        (doc.unwritten
            && !doc.dirty
            && doc.on_disk == vault::NEW_NOTE_TEXT
            && matches!(self.sheet, SheetState::Note)
            && self.daily_date(open).is_none())
        .then(|| open.parent().map(Path::to_path_buf))
        .flatten()
    }

    /// The templates offered in the middle of a note that has nothing in it yet. They go
    /// with the first letter that is typed.
    pub(super) fn render_offer(
        &self,
        palette: &Palette,
        cx: &App,
    ) -> Option<impl IntoElement + use<>> {
        if self.alone || self.mode != Mode::Edit || self.chooser.is_some() {
            return None;
        }
        let folder = self.folder_of_empty_note()?;
        let templates = self.templates();
        // The layout of the daily notes is theirs, and is in the panel.
        let daily = Session::global(cx).settings.daily_template();
        let offered: Vec<Choice> = templates
            .iter()
            .filter(|template| Some(&template.rel) != daily.as_ref())
            .cloned()
            .map(Choice::Yours)
            .chain(template::ready(&templates).map(Choice::Ready))
            .take(OFFERED)
            .collect();
        let cards = offered.iter().enumerate().map(|(nth, choice)| {
            let begin = begins(choice, Some(folder.clone()));
            let page = template_card::page(&self.parts_of(choice, cx), palette);
            template_card::card(("template-offer", nth), page, choice.name(), palette)
                .role(Role::Button)
                .aria_label(lang::templates::begin_from(choice.name()))
                .on_click(move |_, window, cx| window.dispatch_action(begin.boxed_clone(), cx))
        });
        let hover = palette.fg;
        Some(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(64.))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(14.))
                .text_size(px(12.5))
                .text_color(palette.muted)
                .child(lang::templates::or_begin_from_a_template())
                .child(
                    div()
                        .flex()
                        .gap(px(GAP))
                        .text_color(palette.secondary)
                        .children(cards),
                )
                .child(
                    div()
                        .id("all-templates")
                        .role(Role::Button)
                        .aria_label(lang::templates::all_templates())
                        .hover(move |style| style.text_color(hover))
                        .tooltip(tip::keyed(
                            lang::templates::new_note_from_template(),
                            ChooseTemplate::default(),
                        ))
                        .child(lang::templates::all_templates_dots())
                        .on_click(|_, window, cx| {
                            window.dispatch_action(Box::new(ChooseTemplate::default()), cx);
                        }),
                ),
        )
    }

    /// The bar over a template that is open: what it is, the words that are filled in, what
    /// it is used for, and a note from it.
    pub(super) fn render_template_bar(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let open = self.open.clone().filter(|open| self.is_template(open))?;
        if self.alone || !matches!(self.sheet, SheetState::Note) || self.comparing() {
            return None;
        }
        let about = self
            .used_for(&open, cx)
            .unwrap_or_else(|| lang::templates::new_notes_can_begin_as_a().to_owned());
        let chevron = |label: &'static str, id: &'static str| {
            button_labelled(id, label.into(), None, palette)
                .text_color(palette.fg)
                .gap(px(6.))
                .child(icon(Icon::ChevronDown, 10., palette.secondary))
        };
        let words = (self.mode == Mode::Edit).then(|| {
            chevron(lang::common::insert(), "template-insert")
                .aria_label(lang::templates::insert_a_word_that_is_filled())
                .on_click(|event, window, cx| {
                    menus::show(words_menu(cx), event.position(), window, cx);
                })
        });
        let template = open.clone();
        let uses = chevron(lang::templates::use_for(), "template-use").on_click(cx.listener(
            move |this, event: &gpui_kit::ClickEvent, window, cx| {
                let entries = this.use_for_menu(&template, cx);
                menus::show(entries, event.position(), window, cx);
            },
        ));
        Some(
            div()
                .id("template-bar")
                .role(Role::Group)
                .aria_label(lang::templates::template())
                .flex_none()
                .h(px(42.))
                .px(px(16.))
                .flex()
                .items_center()
                .gap(px(8.))
                .border_b_1()
                .border_color(palette.hairline)
                .text_size(px(12.5))
                .child(icon(Icon::Template, 15., palette.secondary))
                .child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(lang::templates::template()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(palette.secondary)
                        .child(about),
                )
                .children(words)
                .child(uses)
                .child(button(
                    "template-new-note",
                    lang::common::new_note(),
                    Some(Box::new(NewFromTemplate {
                        template: open,
                        folder: None,
                    })),
                    palette,
                )),
        )
    }
}

/// What makes a note from a choice.
fn begins(choice: &Choice, folder: Option<PathBuf>) -> Box<dyn gpui_kit::Action> {
    match choice {
        Choice::Empty => Box::new(NewEmptyNote {
            folder: folder.unwrap_or_else(|| PathBuf::from(INBOX_FOLDER)),
        }),
        Choice::Yours(template) => Box::new(NewFromTemplate {
            template: template.rel.clone(),
            folder,
        }),
        Choice::Ready(name) => Box::new(NewFromStarter {
            name: (*name).into(),
            folder,
        }),
    }
}

/// The words a template can have in it, each with what it would be now.
fn words_menu(cx: &App) -> Vec<Entry> {
    let now = Session::global(cx).clock.now();
    template::WORDS
        .into_iter()
        .map(|word| {
            let name = word.trim_matches(['{', '}']);
            let mut label = name[..1].to_uppercase() + &name[1..];
            label.push_str(": ");
            label.push_str(&match word {
                "{{title}}" => lang::templates::where_you_start_typing().to_owned(),
                _ => template::example(word, now),
            });
            Entry::item(label, InsertTemplateWord { word: word.into() })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str) -> Template {
        Template {
            name: name.to_owned(),
            rel: Path::new("Templates").join(name).with_extension("md"),
        }
    }

    #[test]
    fn the_ready_made_ones_are_there_until_the_user_has_their_own() {
        let names = |templates: &[Template], typed: &str| -> Vec<Vec<String>> {
            sections(templates, typed)
                .iter()
                .map(|section| {
                    let names = section.choices.iter().map(|choice| choice.name());
                    names.map(str::to_owned).collect()
                })
                .collect()
        };
        let had = [named("Day"), named("Meeting")];
        assert_eq!(
            names(&had, ""),
            [
                vec!["Empty note", "Day", "Meeting"],
                vec!["Project", "Weekly review", "Book notes"],
            ]
        );
        assert_eq!(names(&had, "meet"), [["Meeting"]]);
        assert_eq!(names(&[], "meet"), [["Meeting"]]);
        assert!(names(&had, "zzzz").is_empty());
    }

    #[test]
    fn the_arrows_go_through_the_cards_as_they_are_laid_out() {
        // Six and three: rows of four, two and three.
        let sections = [6, 3];
        assert_eq!(moved(&sections, 1, 1, 0), 2);
        assert_eq!(moved(&sections, 8, 1, 0), 8);
        assert_eq!(moved(&sections, 0, -1, 0), 0);
        assert_eq!(moved(&sections, 1, 0, 1), 5);
        // The row under is shorter.
        assert_eq!(moved(&sections, 3, 0, 1), 5);
        assert_eq!(moved(&sections, 5, 0, 1), 7);
        assert_eq!(moved(&sections, 7, 0, -1), 5);
        assert_eq!(moved(&sections, 2, 0, -1), 2);
        assert_eq!(moved(&sections, 8, 0, 1), 8);
        assert_eq!(moved(&[], 0, 0, 1), 0);
    }
}
