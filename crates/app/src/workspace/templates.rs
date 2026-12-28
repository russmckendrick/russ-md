//! Templates in the window (the plan, section 3.32; the design document, section 7.28):
//! the panel where one is chosen for a new note, the offer of them on a note with nothing
//! in it yet, the bar over a template that is open, and what is done to one.
//!
//! A template is a note like any other, and what is done to a note is done to it by the
//! same actions. What is here is what only a template has. Renaming, copying and deleting
//! one is asked for in Settings (decision 94), whose window has the workspace do it.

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
use russmd_core::{lang, preferences, rank, vault};

use super::customise::{field, plain_input};
use super::filing::Job;
use super::list_header::folder_name;
use super::{Current, Mode, SheetState, Workspace, icon};
use crate::actions::{
    ChooseTemplate, CloseTemplates, InsertTemplateWord, MakeDailyTemplate, ManageTemplates,
    NameTemplate, NewEmptyNote, NewFromTemplate, NewNote, NewTemplate, RemoveTemplate,
    SaveAsTemplate, SaveOpenNoteAsTemplate, SetDailyTemplate, SetFolderTemplate,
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
    From(Template),
}

impl Choice {
    fn name(&self) -> &str {
        match self {
            Choice::Empty => lang::templates::empty_note(),
            Choice::From(template) => &template.name,
        }
    }
}

/// The cards of the panel for what is typed: nothing, or some of a name.
fn choices(templates: Vec<Template>, typed: &str) -> Vec<Choice> {
    let typed = typed.trim();
    let mut choices = vec![Choice::Empty];
    choices.extend(templates.into_iter().map(Choice::From));
    if typed.is_empty() {
        return choices;
    }
    let named = choices.iter().map(|choice| (choice, choice.name()));
    rank::rank(typed, named, choices.len())
        .into_iter()
        .map(|(choice, _)| choice.clone())
        .collect()
}

/// The card `down` rows and `across` cards from the one at `at`, of `count` in rows.
fn moved(count: usize, at: usize, across: isize, down: isize) -> usize {
    let last = count.saturating_sub(1);
    if down == 0 {
        return at.saturating_add_signed(across).min(last);
    }
    match (at / ACROSS).checked_add_signed(down) {
        Some(row) if row <= last / ACROSS => (row * ACROSS + at % ACROSS).min(last),
        _ => at,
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

    pub fn new_template(&mut self, _: &NewTemplate, window: &mut Window, cx: &mut Context<Self>) {
        self.put_away_chooser(false, window, cx);
        self.create_note(PathBuf::from(&self.templates_folder), window, cx);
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

    /// A note that may be a template has another path: the daily notes go on beginning from
    /// it, and a ready-made one does not come back under the name it had. Moved out of the
    /// folder it is no longer a template.
    pub(super) fn template_follows(&self, from: &Path, to: &Path, cx: &mut Context<Self>) {
        let mut settings = Session::global(cx).settings.clone();
        if settings.template_moved(&self.root, from, to) {
            Session::change(cx, |session| {
                session.settings.template_moved(&self.root, from, to);
            });
        }
    }

    // ----- What is done to one in Settings ----------------------------------------------

    pub fn name_template(
        &mut self,
        action: &NameTemplate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let job = Job::RenameNote {
            note: action.template.clone(),
            title: action.name.split_whitespace().collect::<Vec<_>>().join(" "),
        };
        self.file(job, window, cx);
    }

    /// Offers a ready-made template no more. It has no file, so there is nothing for the
    /// Trash: Settings can put it back.
    pub fn remove_template(
        &mut self,
        action: &RemoveTemplate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let template = action.template.clone();
        let is_shown = self.open.as_ref() == Some(&template) && self.is_unwritten();
        if is_shown && self.doc.as_ref().is_some_and(|doc| !doc.dirty) {
            self.close_note(window, cx);
        }
        let root = self.root.clone();
        Session::change(cx, move |session| {
            session.settings.remove_ready_made(&root, &template);
        });
    }

    pub fn put_back_templates(&mut self, cx: &mut Context<Self>) {
        let library = self.library.clone();
        Session::change(cx, move |session| {
            session.settings.put_back_ready_made(&library);
        });
    }

    /// What the ready-made template at `rel` holds, while it is offered and has no file.
    pub(super) fn ready_made(&self, rel: &Path, cx: &App) -> Option<&'static str> {
        Session::global(cx).settings.ready_made_at(&self.root, rel)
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

    pub(super) fn templates(&self, cx: &App) -> Vec<Template> {
        Session::global(cx).settings.templates(&self.library)
    }

    /// The card that is chosen to begin with: the folder's own template, or the first there
    /// is. `↩` on an empty note would be no more than New Note is.
    fn first_card(&self, typed: &str, cx: &App) -> usize {
        let folder = self
            .chooser
            .as_ref()
            .and_then(|chooser| self.folder_template(&chooser.folder, cx));
        let all = choices(self.templates(cx), typed);
        let of_folder = all.iter().position(|choice| {
            matches!(choice, Choice::From(template) if Some(&template.rel) == folder.as_ref())
        });
        of_folder
            .or_else(|| all.iter().position(|choice| *choice != Choice::Empty))
            .unwrap_or(0)
    }

    fn shown_choices(&self, cx: &App) -> Vec<Choice> {
        let typed = self
            .chooser
            .as_ref()
            .map(|chooser| chooser.search.read(cx).value())
            .unwrap_or_default();
        choices(self.templates(cx), &typed)
    }

    fn move_choice(&mut self, across: isize, down: isize, cx: &mut Context<Self>) {
        let count = self.shown_choices(cx).len();
        if let Some(chooser) = &mut self.chooser {
            chooser.at = moved(count, chooser.at, across, down);
            // The rows are what is scrolled to.
            chooser.scroll.scroll_to_item(chooser.at / ACROSS);
            cx.notify();
        }
    }

    fn begin_from_chosen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chooser) = &self.chooser else {
            return;
        };
        let (at, folder) = (chooser.at, chooser.folder.clone());
        let chosen = self.shown_choices(cx).into_iter().nth(at);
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

    pub fn set_folder_template(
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
        preferences::template_used_for(daily, &self.folders_from(template, cx))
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

    /// The menu of a template's card. What else can be done to one is in Settings.
    fn template_menu(template: &Path, folder: &Path) -> Vec<Entry> {
        vec![
            Entry::item(
                lang::common::new_note(),
                NewFromTemplate {
                    template: template.to_path_buf(),
                    folder: Some(folder.to_path_buf()),
                },
            ),
            Entry::Separator,
            Entry::item(lang::common::manage_templates(), ManageTemplates),
        ]
    }

    /// The menu of the button for a new note: an empty one, or one of the templates.
    pub(super) fn show_new_note_menu(&self, at: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let mut entries = vec![
            Entry::item(lang::common::new_note(), NewNote),
            Entry::Separator,
        ];
        let templates = self.templates(cx);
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
            Choice::From(template) if template.ready => self.ready_made(&template.rel, cx),
            Choice::From(template) => self.index.text(&template.rel),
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
        let choices = self.shown_choices(cx);
        let none = choices.is_empty();
        let rows: Vec<AnyElement> = choices
            .chunks(ACROSS)
            .enumerate()
            .map(|(row, choices)| {
                let cards = choices.iter().enumerate().map(|(nth, choice)| {
                    self.render_choice(row * ACROSS + nth, choice, chooser, palette, cx)
                });
                let cards: Vec<AnyElement> = cards.collect();
                div()
                    .flex_none()
                    .flex()
                    .gap(px(GAP))
                    .pb(px(22.))
                    .children(cards)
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
                div().px(px(EDGE)).mb(px(10.)).child(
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
                    // Room for the tint round the first row's pages.
                    .pt(px(template_card::ROOM + 2.))
                    .children(rows)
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
                    .child(button(
                        "chooser-manage",
                        lang::common::manage_templates(),
                        Some(Box::new(ManageTemplates)),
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
            Choice::From(template) => self.used_for(&template.rel, cx),
            Choice::Empty => None,
        };
        let name = choice.name().to_owned();
        let (wanted, folder) = (choice.clone(), chooser.folder.clone());
        template_card::card(("template-choice", nth), page, name.clone(), palette)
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
                    let Choice::From(template) = &wanted else {
                        return;
                    };
                    let entries = Self::template_menu(&template.rel, &folder);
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
        // The layout of the daily notes is theirs, and is in the panel.
        let daily = Session::global(cx).settings.daily_template();
        // The user's own come before the ready-made ones, since there is room for a few.
        let mut offered = self.templates(cx);
        offered.sort_by_key(|template| template.ready);
        let offered: Vec<Choice> = offered
            .into_iter()
            .filter(|template| Some(&template.rel) != daily.as_ref())
            .map(Choice::From)
            .take(OFFERED)
            .collect();
        let cards = offered.iter().enumerate().map(|(nth, choice)| {
            let begin = begins(choice, Some(folder.clone()));
            let page = template_card::page(&self.parts_of(choice, cx), palette);
            template_card::card(
                ("template-offer", nth),
                page,
                choice.name().to_owned(),
                palette,
            )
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
        let about = if self.is_unwritten() && self.ready_made(&open, cx).is_some() {
            lang::templates::ready_made_until_changed().to_owned()
        } else {
            self.used_for(&open, cx)
                .unwrap_or_else(|| lang::templates::new_notes_can_begin_as_a().to_owned())
        };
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
        Choice::From(template) => Box::new(NewFromTemplate {
            template: template.rel.clone(),
            folder,
        }),
    }
}

/// What a template is used for, and the menu that changes it, for Settings. The folders are
/// the main window's to know.
pub fn uses_of(template: &Path, cx: &App) -> (Option<String>, Vec<Entry>) {
    match Current::get(cx) {
        Some((_, workspace)) => {
            let workspace = workspace.read(cx);
            (
                workspace.used_for(template, cx),
                workspace.use_for_menu(template, cx),
            )
        }
        None => (None, Vec::new()),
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
            ready: false,
        }
    }

    #[test]
    fn what_is_typed_narrows_the_cards() {
        let names = |typed: &str| -> Vec<String> {
            let had = vec![named("Day"), named("Meeting"), named("Team meeting")];
            let found = choices(had, typed);
            found.iter().map(|one| one.name().to_owned()).collect()
        };
        assert_eq!(names(""), ["Empty note", "Day", "Meeting", "Team meeting"]);
        assert_eq!(names(" meet "), ["Meeting", "Team meeting"]);
        assert!(names("zzzz").is_empty());
    }

    #[test]
    fn the_arrows_go_through_the_cards_as_they_are_laid_out() {
        // Rows of four, four and one.
        assert_eq!(moved(9, 1, 1, 0), 2);
        assert_eq!(moved(9, 3, 1, 0), 4);
        assert_eq!(moved(9, 8, 1, 0), 8);
        assert_eq!(moved(9, 0, -1, 0), 0);
        assert_eq!(moved(9, 1, 0, 1), 5);
        // The last row is shorter.
        assert_eq!(moved(9, 6, 0, 1), 8);
        assert_eq!(moved(9, 8, 0, 1), 8);
        assert_eq!(moved(9, 8, 0, -1), 4);
        assert_eq!(moved(9, 2, 0, -1), 2);
        assert_eq!(moved(0, 0, 0, 1), 0);
        assert_eq!(moved(0, 0, 1, 0), 0);
    }
}
