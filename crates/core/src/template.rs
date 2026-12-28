//! Templates: notes that new notes are begun from (the plan, section 3.32).
//!
//! A template is an ordinary markdown note in the templates folder, `Templates/` unless
//! Settings names another. A new note begun from one is a copy of its text with the words
//! in double braces filled in:
//!
//! | Written | Becomes |
//! |---------|---------|
//! | `{{title}}` | nothing, with the caret left there; in a daily note, its long date |
//! | `{{day}}` | `Friday 25 December 2026` |
//! | `{{date}}` | `2026-12-25`, which is how a link to a daily note is written |
//! | `{{yesterday}}`, `{{tomorrow}}` | the dates either side, written the same way |
//! | `{{time}}` | `14:32`; nothing in a daily note, which is for the whole day |
//!
//! Any other word in braces is left as it is, since it may be meant for something else.
//!
//! A template's name is its file's name and never its heading, which is mostly one of
//! those words. So it is not renamed after its title, and is listed by its file's name.
//!
//! The [`STARTERS`] are there from the start (decision 94). One has the path that its file
//! would have, and no file: whatever reads a template reads the app's text there. The first
//! change writes the file, which is the user's from then on. Which of them are not offered
//! any more, because the user has changed or removed them, is in
//! [`crate::settings::Settings::ready_made_gone`].
//!
//! Nothing here reads a clock: the date and the time are arguments.

use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use jiff::civil::Date;

use crate::dates::{self, LocalTime};
use crate::library::{self, Library};
use crate::{Error, Result, daily, due, lang, links, note, passage, text, todo, vault};

/// The folder templates are in unless Settings names another.
pub const TEMPLATES_FOLDER: &str = "Templates";
/// What a new template is called until it is renamed.
const NEW_TEMPLATE: &str = "New template";
/// What the template made for the daily notes is called.
const DAILY_TEMPLATE: &str = "Daily note";

/// The words that are filled in, for showing to the user. [`example`] has what each becomes.
pub const WORDS: [&str; 6] = [
    "{{title}}",
    "{{day}}",
    "{{date}}",
    "{{time}}",
    "{{yesterday}}",
    "{{tomorrow}}",
];

/// The ready-made templates, by name. One is written to the templates folder only when the
/// user changes it, and is theirs from then on.
pub const STARTERS: [(&str, &str); 4] = [
    (
        lang::templates::meeting(),
        "# {{title}}\n\n{{day}}, {{time}}\n\n## Who was there\n\n- \n\n## Notes\n\n\n\n## Actions\n\n- [ ] \n",
    ),
    (
        lang::templates::project(),
        "# {{title}}\n\nStarted {{date}}\n\n## Aim\n\n\n\n## Next steps\n\n- [ ] \n\n## Decisions\n\n- \n",
    ),
    (
        lang::templates::weekly_review(),
        "# Week of {{date}}\n\n## What went well\n\n- \n\n## What did not\n\n- \n\n## Next week\n\n- [ ] \n",
    ),
    (
        lang::templates::book_notes(),
        "# {{title}}\n\nBy \n\n## In a sentence\n\n\n\n## Worth keeping\n\n> \n\n## What I thought\n\n\n",
    ),
];

/// What a line of a template is, for a small picture of its page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Title,
    Heading,
    Task,
    Bullet,
    Text,
}

/// The first `most` lines of a template that say something, with its words filled in as
/// they would be now, for a small picture of its page.
pub fn picture(template: &str, when: LocalTime, most: usize) -> Vec<(Part, String)> {
    let named = template.replace("{{title}}", "Title");
    let filled = note_text(&named, when).text;
    let mut parts: Vec<(Part, String)> = Vec::new();
    for line in filled[passage::body_start(&filled)..].lines() {
        let line = line.trim();
        let marks = line.bytes().take_while(|byte| *byte == b'#').count();
        let part = match marks {
            1 if line[1..].starts_with(' ') && parts.is_empty() => Part::Title,
            1..=6 if line[marks..].starts_with(' ') => Part::Heading,
            _ if line.starts_with("- [") || line.starts_with("* [") => Part::Task,
            _ if ["- ", "* ", "-", "*"].contains(&line)
                || line.starts_with("- ")
                || line.starts_with("* ") =>
            {
                Part::Bullet
            }
            _ => Part::Text,
        };
        let words = note::plain_line(line);
        let words = match part {
            Part::Bullet if ["-", "*"].contains(&words.as_str()) => String::new(),
            Part::Task => words.trim_start_matches("[ ]").trim().to_owned(),
            _ => words,
        };
        if part == Part::Text && words.trim_matches(['>', ' ']).is_empty() {
            continue;
        }
        parts.push((part, words));
        if parts.len() == most {
            break;
        }
    }
    parts
}

/// What each of the [`WORDS`] would be filled in with now.
pub fn example(word: &str, when: LocalTime) -> String {
    match word {
        "{{title}}" => lang::templates::where_you_start_typing_label().to_owned(),
        word => note_text(word, when).text,
    }
}

/// A template's text with its words filled in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filled {
    pub text: String,
    /// Where `{{title}}` was, in bytes of the text, if it was there.
    pub caret: Option<usize>,
}

/// Fills in the words of a template. A daily note has no time of its own, and its title is
/// its date.
fn fill(template: &str, date: Date, time: Option<(i8, i8)>) -> Filled {
    let mut filled = Filled {
        text: String::with_capacity(template.len()),
        caret: None,
    };
    let mut rest = template;
    while let Some(open) = rest.find("{{") {
        filled.text.push_str(&rest[..open]);
        rest = &rest[open..];
        let word = rest[2..]
            .find("}}")
            .map(|close| (&rest[2..2 + close], close + 4));
        let put = word.and_then(|(word, length)| {
            let put = match word.trim().to_lowercase().as_str() {
                "title" if time.is_none() => dates::long_date(date),
                "title" => String::new(),
                "day" => dates::long_date(date),
                "date" => dates::daily_stem(date),
                "yesterday" => dates::daily_stem(dates::add_days(date, -1)),
                "tomorrow" => dates::daily_stem(dates::add_days(date, 1)),
                "time" => time
                    .map(|(hour, minute)| format!("{hour:02}:{minute:02}"))
                    .unwrap_or_default(),
                _ => return None,
            };
            Some((word.trim().eq_ignore_ascii_case("title"), put, length))
        });
        match put {
            Some((is_title, put, length)) => {
                if is_title && time.is_some() && filled.caret.is_none() {
                    filled.caret = Some(filled.text.len());
                }
                filled.text.push_str(&put);
                rest = &rest[length..];
            }
            None => {
                filled.text.push_str("{{");
                rest = &rest[2..];
            }
        }
    }
    filled.text.push_str(rest);
    filled
}

/// What a note made from `template` at `when` holds.
pub fn note_text(template: &str, when: LocalTime) -> Filled {
    fill(template, when.date, Some((when.hour, when.minute)))
}

/// What the daily note for `date` holds when `template` is what the days begin from.
pub fn daily_text(template: &str, date: Date) -> String {
    fill(template, date, None).text
}

/// Whether the note at `rel` is a template. `folder` is the templates folder.
pub fn is_template(folder: &str, rel: &Path) -> bool {
    rel.starts_with(folder)
}

/// A template, as the menus list it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
    /// Its file's name without the extension, after the folders it is in inside the
    /// templates folder: `Work/Meeting`.
    pub name: String,
    /// The path inside the notes folder.
    pub rel: PathBuf,
    /// One of the [`STARTERS`] as the app has it. There is no file at `rel` until it is
    /// changed.
    pub ready: bool,
}

/// The templates there are, by name: the user's own, and the ready-made ones but for those
/// in `gone`. One that the user has a template of the same name as is theirs.
/// [`crate::settings::Settings::templates`] knows the folder and what has gone.
pub fn list(library: &Library, folder: &str, gone: &BTreeSet<String>) -> Vec<Template> {
    let mut templates: Vec<Template> = library
        .notes
        .iter()
        .filter_map(|note| {
            let inside = note.rel.strip_prefix(folder).ok()?;
            Some(Template {
                name: inside.with_extension("").to_string_lossy().into_owned(),
                rel: note.rel.clone(),
                ready: false,
            })
        })
        .collect();
    let own = owned(&templates);
    templates.extend(
        STARTERS
            .iter()
            .filter(|(name, _)| !own.contains(name) && !gone.contains(*name))
            .map(|(name, _)| Template {
                name: (*name).to_owned(),
                rel: starter_rel(folder, name),
                ready: true,
            }),
    );
    templates.sort_by_cached_key(|template| library::title_key(&template.name));
    templates
}

/// The names of the [`STARTERS`] that the user has a template of their own by. The disk may
/// not tell `meeting` from `Meeting`, so neither does this.
pub fn owned(templates: &[Template]) -> Vec<&'static str> {
    let own: Vec<String> = templates
        .iter()
        .filter(|template| !template.ready)
        .map(|template| template.name.to_lowercase())
        .collect();
    STARTERS
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| own.contains(&name.to_lowercase()))
        .collect()
}

/// Where the file of one of the [`STARTERS`] would be.
fn starter_rel(folder: &str, name: &str) -> PathBuf {
    Path::new(folder).join(format!("{name}.md"))
}

/// The one of the [`STARTERS`] whose file would be at `rel`, by its name and its text.
/// Whether it is offered is not asked.
pub fn starter_at(rel: &Path) -> Option<(&'static str, &'static str)> {
    let folder = rel.parent()?.to_str()?;
    STARTERS
        .into_iter()
        .find(|(name, _)| starter_rel(folder, name) == rel)
        .filter(|_| Path::new(folder).components().count() == 1)
}

/// What the template at `rel` holds: its file or, while a ready-made one has none, the app's
/// text.
pub fn read(root: &Path, rel: &Path) -> Result<String> {
    match (
        library::read_note(&vault::resolve(root, rel)?),
        starter_at(rel),
    ) {
        (Err(Error::Io { source, .. }), Some((_, text)))
            if source.kind() == ErrorKind::NotFound =>
        {
            Ok(text.to_owned())
        }
        (read, _) => read,
    }
}

/// Gives the file of the template at `rel` another name, and returns its new path inside the
/// notes folder, or `None` if that is its name already. A ready-made one has a file from
/// then on.
pub fn rename(root: &Path, rel: &Path, name: &str) -> Result<Option<PathBuf>> {
    let had = rel.file_stem().and_then(|stem| stem.to_str());
    if note::file_stem(name).is_none_or(|stem| Some(stem.as_str()) == had) {
        return Ok(None);
    }
    if let Some((_, text)) = starter_at(rel) {
        let path = vault::resolve(root, rel)?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|error| Error::io(lang::doing::to_create(), dir, error))?;
        }
        // It does nothing where there is a file.
        crate::fs::create_atomic(&path, text.as_bytes())?;
    }
    vault::rename_file(root, rel, name)
}

/// Makes a copy of the template at `rel` beside it, `Meeting copy`, and returns its path
/// inside the notes folder. Its heading is for the notes made from it, and stays as it is.
pub fn duplicate(root: &Path, rel: &Path) -> Result<PathBuf> {
    let text = read(root, rel)?;
    let stem = rel
        .file_stem()
        .map_or(NEW_TEMPLATE.into(), |stem| stem.to_string_lossy());
    let folder = rel.parent().unwrap_or(Path::new(""));
    make(root, folder, &format!("{stem} copy"), &text)
}

/// Makes a note in `folder` from the template at `template`, both paths inside the notes
/// folder, and returns its path there and where the caret goes. The note is named for its
/// title when the template gives it one, as any note is.
pub fn create(
    root: &Path,
    template: &Path,
    folder: &Path,
    when: LocalTime,
) -> Result<(PathBuf, usize)> {
    let (written, format) = text::decode(&read(root, template)?);
    // Its pictures are where they were, which is another way from the new note.
    let written = links::carried(&written, template, &folder.join("note.md"));
    let filled = note_text(&written, when);
    let caret = filled.caret.unwrap_or(filled.text.len());
    let stem = stem_of(&filled.text);
    let rel = make(root, folder, &stem, &text::encode(&filled.text, format))?;
    Ok((rel, caret))
}

/// Makes a note in `folder` as [`create`] does, where the title is known and something may
/// have been written under it already. The title goes where the template has a place for it.
/// In one that has a title of its own, what was typed goes at the end instead, so that
/// nothing typed is lost.
pub fn create_titled(
    root: &Path,
    template: &Path,
    folder: &Path,
    (title, typed): (&str, &str),
    when: LocalTime,
) -> Result<PathBuf> {
    let (written, format) = text::decode(&read(root, template)?);
    let written = links::carried(&written, template, &folder.join("note.md"));
    let mut filled = note_text(&written, when);
    let title = daily::typed_title(title).unwrap_or_default();
    let mut under = typed.trim().to_owned();
    match filled.caret {
        Some(caret) => filled.text.insert_str(caret, &title),
        None if under.is_empty() => under = title,
        None => under = format!("{title}\n\n{under}"),
    }
    let under = under.trim();
    if !under.is_empty() {
        let written = filled.text.trim_end().len();
        filled.text.truncate(written);
        filled.text.push_str(&format!("\n\n{under}\n"));
    }
    let stem = stem_of(&filled.text);
    make(root, folder, &stem, &text::encode(&filled.text, format))
}

/// What the file of a note with this text is called, for its title.
fn stem_of(text: &str) -> String {
    note::title(text)
        .and_then(|title| note::file_stem(&title))
        .unwrap_or_else(|| vault::UNTITLED.to_owned())
}

/// Makes a new template to be written, and returns its path inside the notes folder.
pub fn create_template(root: &Path, folder: &Path) -> Result<PathBuf> {
    create_template_called(root, folder, NEW_TEMPLATE)
}

/// The same with a name for it, as far as a file can have that name.
pub fn create_template_called(root: &Path, folder: &Path, name: &str) -> Result<PathBuf> {
    let stem = note::file_stem(name).unwrap_or_else(|| NEW_TEMPLATE.to_owned());
    make(root, folder, &stem, "# {{title}}\n\n")
}

/// Makes a template of the note at `note`, and returns its path inside the notes folder.
/// The note is not changed.
pub fn create_from_note(root: &Path, folder: &str, note: &Path) -> Result<PathBuf> {
    let (written, format) = text::decode(&library::read_note(&vault::resolve(root, note)?)?);
    let folder = Path::new(folder);
    let written = links::carried(&written, note, &folder.join("note.md"));
    let stem = note
        .file_stem()
        .map_or(NEW_TEMPLATE.into(), |stem| stem.to_string_lossy());
    make(
        root,
        folder,
        &stem,
        &text::encode(&of_note(&written), format),
    )
}

/// What a note's text is as a template: the title is the new note's own, and nothing in it
/// is ticked or due yet. The rest is as it was written.
pub fn of_note(text: &str) -> String {
    let mut made = text.to_owned();
    // From the last, so that the places of those before it stay as they are.
    for task in passage::tasks(text).into_iter().rev() {
        let from = task.marker.end;
        let asked = text[from..].find(task.text.as_str()).unwrap_or_default() + from;
        let undated = due::without(&task.text);
        if undated != task.text {
            made.replace_range(asked..asked + task.text.len(), &undated);
        }
        made.replace_range(task.marker, "[ ]");
    }
    let titled = note::title_line(&made).filter(|line| made[line.clone()].starts_with("# "));
    match titled {
        Some(line) => made.replace_range(line, "# {{title}}"),
        // Without a heading for its title, the first line is part of what it says.
        None => made.insert_str(passage::body_start(&made), "# {{title}}\n\n"),
    }
    made
}

/// Makes a template that gives the daily notes what they have without one, to be changed,
/// and returns its path inside the notes folder.
pub fn create_daily_template(root: &Path, folder: &str) -> Result<PathBuf> {
    let text = format!("# {{{{day}}}}\n\n{}\n\n", todo::heading_line());
    make(root, Path::new(folder), DAILY_TEMPLATE, &text)
}

/// Writes a note called `stem` in `folder`, with a number after it if the name is taken.
fn make(root: &Path, folder: &Path, stem: &str, contents: &str) -> Result<PathBuf> {
    let dir = vault::resolve(root, folder)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| Error::io(lang::doing::to_create(), &dir, error))?;
    let mut number = 1u32;
    loop {
        let name = match number {
            1 => format!("{stem}.md"),
            number => format!("{stem} {number}.md"),
        };
        // It fails if the name is taken, so nothing is ever written over.
        if crate::fs::create_atomic(&dir.join(&name), contents.as_bytes())? {
            return Ok(folder.join(name));
        }
        number += 1;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::fs;

    use jiff::civil::date;

    use super::*;
    use crate::library::Places;

    fn when() -> LocalTime {
        LocalTime {
            date: date(2026, 12, 25),
            hour: 9,
            minute: 5,
        }
    }

    #[test]
    fn each_word_is_filled_in_and_any_other_is_left() {
        let filled = note_text(
            "# {{title}}\n\n{{ Day }} {{date}} {{time}}\n[[{{yesterday}}]] [[{{tomorrow}}]]\n{{name}} {{ {{date}}\n",
            when(),
        );
        assert_eq!(
            filled.text,
            "# \n\nFriday 25 December 2026 2026-12-25 09:05\n[[2026-12-24]] [[2026-12-26]]\n{{name}} {{ 2026-12-25\n"
        );
        assert_eq!(filled.caret, Some(2));
        assert_eq!(note_text("Plain", when()).caret, None);
        // Only the first says where to type.
        assert_eq!(note_text("{{title}} a {{title}}", when()).caret, Some(0));
    }

    #[test]
    fn a_daily_note_is_titled_with_its_date_and_has_no_time() {
        assert_eq!(
            daily_text(
                "# {{title}}\n\n{{time}}After [[{{yesterday}}]]\n",
                date(2027, 1, 1)
            ),
            "# Friday 1 January 2027\n\nAfter [[2026-12-31]]\n"
        );
    }

    #[test]
    fn a_note_is_made_from_a_template_and_named_for_its_title() -> Result<()> {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join("Templates")).unwrap();
        fs::write(
            root.join("Templates/Meeting.md"),
            "---\r\ntags: [meeting]\r\n---\r\n# Meeting {{date}}\r\n\r\n## Notes\r\n",
        )
        .unwrap();
        let template = Path::new("Templates/Meeting.md");
        let (rel, _) = create(root, template, Path::new("Work"), when())?;
        assert_eq!(rel, Path::new("Work/Meeting 2026-12-25.md"));
        assert_eq!(
            fs::read_to_string(root.join(&rel)).unwrap(),
            "---\r\ntags: [meeting]\r\n---\r\n# Meeting 2026-12-25\r\n\r\n## Notes\r\n"
        );
        // A second one the same day has a name of its own.
        let (again, _) = create(root, template, Path::new("Work"), when())?;
        assert_eq!(again, Path::new("Work/Meeting 2026-12-25 2.md"));
        // With the title left to be typed, the note is named once it has been.
        let blank = create_template(root, Path::new("Templates"))?;
        let (rel, caret) = create(root, &blank, Path::new("Inbox"), when())?;
        assert_eq!((rel.as_path(), caret), (Path::new("Inbox/Untitled.md"), 2));
        assert!(create(root, Path::new("../Out.md"), Path::new(""), when()).is_err());
        Ok(())
    }

    #[test]
    fn a_picture_has_the_lines_that_say_something() {
        let text = "---\ntags: [a]\n---\n# {{title}}\n\n{{day}}\n\n## Who **was** there\n\n- \n\n> \n\n- [ ] Send it\n- [ ] \n";
        let picture = picture(text, when(), 6);
        let expected = [
            (Part::Title, "Title"),
            (Part::Text, "Friday 25 December 2026"),
            (Part::Heading, "Who was there"),
            (Part::Bullet, ""),
            (Part::Task, "Send it"),
            (Part::Task, ""),
        ];
        assert_eq!(
            picture,
            expected.map(|(part, words)| (part, words.to_owned()))
        );
        assert_eq!(super::picture(text, when(), 2).len(), 2);
    }

    #[test]
    fn every_starter_is_a_template_and_each_word_has_an_example() -> Result<()> {
        let dir = tempfile::tempdir().unwrap();
        for (name, text) in STARTERS {
            let rel = starter_rel("Templates", name);
            assert_eq!(starter_at(&rel), Some((name, text)));
            create(dir.path(), &rel, Path::new("Inbox"), when())?;
        }
        for other in [
            "Templates/Nothing.md",
            "Templates/Work/Meeting.md",
            "Meeting.md",
        ] {
            assert_eq!(starter_at(Path::new(other)), None, "{other}");
        }
        for word in WORDS {
            assert!(!example(word, when()).contains("{{"), "{word}");
        }
        assert_eq!(example("{{time}}", when()), "09:05");
        Ok(())
    }

    #[test]
    fn templates_are_listed_by_their_files_names() -> Result<()> {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        create_daily_template(root, "Templates")?;
        create_template(root, Path::new("Templates"))?;
        fs::create_dir(root.join("Templates/Work")).unwrap();
        fs::write(
            root.join("Templates/Work/Brief.md"),
            "# {{title}}\n- [ ] One\n",
        )
        .unwrap();
        fs::write(root.join("Plan.md"), "# Plan\n").unwrap();
        let library = library::scan(root, Places::default())?;
        let gone = ["Meeting", "Project"].map(str::to_owned).into();
        let names: Vec<(String, bool)> = list(&library, "Templates", &gone)
            .into_iter()
            .map(|template| (template.name, template.ready))
            .collect();
        assert_eq!(
            names,
            [
                ("Book notes", true),
                ("Daily note", false),
                ("New template", false),
                ("Weekly review", true),
                ("Work/Brief", false),
            ]
            .map(|(name, ready)| (name.to_owned(), ready))
        );
        assert!(library.sidebar_folders("Templates").next().is_none());
        assert_eq!(library.sidebar_folders("Forms").count(), 1);
        assert_eq!(
            library
                .note_at(Path::new("Templates/Work/Brief.md"))
                .unwrap()
                .title,
            "Brief"
        );
        assert!(!is_template("Templates", Path::new("Templates 2/A.md")));
        Ok(())
    }

    #[test]
    fn a_note_becomes_a_template_and_is_left_as_it_was() -> Result<()> {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("Work/Site")).unwrap();
        let written = "---\ntags: [visit]\n---\n\n# Bridge Street\n\n![Plan](../../assets/plan.png)\n\n- [x] Hard hat due:2026-12-20 at:09:30\n- [ ] Photographs due:2026-12-30\n\n```\n- [x] code\n```\n";
        fs::write(root.join("Work/Site/Bridge Street.md"), written).unwrap();
        let rel = create_from_note(root, "Templates", Path::new("Work/Site/Bridge Street.md"))?;
        assert_eq!(rel, Path::new("Templates/Bridge Street.md"));
        assert_eq!(
            fs::read_to_string(root.join(&rel)).unwrap(),
            "---\ntags: [visit]\n---\n\n# {{title}}\n\n![Plan](../assets/plan.png)\n\n- [ ] Hard hat\n- [ ] Photographs\n\n```\n- [x] code\n```\n"
        );
        assert_eq!(
            fs::read_to_string(root.join("Work/Site/Bridge Street.md")).unwrap(),
            written
        );
        // And back: the picture is found from wherever the new note is.
        let (note, _) = create(root, &rel, Path::new("Work/Site"), when())?;
        let begun = fs::read_to_string(root.join(note)).unwrap();
        assert!(begun.contains("![Plan](../../assets/plan.png)"), "{begun}");
        // One with no heading keeps its first line.
        assert_eq!(of_note("Milk\nEggs\n"), "# {{title}}\n\nMilk\nEggs\n");
        assert_eq!(of_note(""), "# {{title}}\n\n");
        Ok(())
    }

    #[test]
    fn a_ready_made_template_has_no_file_until_it_is_changed() -> Result<()> {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let meeting = Path::new("Templates/Meeting.md");
        let text = starter_at(meeting).unwrap().1;
        // It is read, and notes begin from it, with nothing written to its folder.
        assert_eq!(read(root, meeting)?, text);
        let (rel, caret) = create(root, meeting, Path::new("Inbox"), when())?;
        assert_eq!((rel.as_path(), caret), (Path::new("Inbox/Untitled.md"), 2));
        let typed = create_titled(root, meeting, Path::new("Inbox"), ("Budget", ""), when())?;
        assert_eq!(typed, Path::new("Inbox/Budget.md"));
        assert_eq!(rename(root, meeting, " Meeting ")?, None);
        assert!(!root.join("Templates").exists());

        // A copy is a file, and the one it is of is not.
        assert_eq!(
            duplicate(root, meeting)?,
            Path::new("Templates/Meeting copy.md")
        );
        assert!(!root.join(meeting).exists());
        // Another name is a change.
        let renamed = rename(root, meeting, "Team meeting")?.unwrap();
        assert_eq!(renamed, Path::new("Templates/Team meeting.md"));
        assert_eq!(fs::read_to_string(root.join(&renamed)).unwrap(), text);
        assert!(!root.join(meeting).exists());

        // The user's own is what is read, renamed and copied where there is one.
        fs::write(root.join(meeting), "# {{title}}\r\nMine\r\n").unwrap();
        assert_eq!(read(root, meeting)?, "# {{title}}\r\nMine\r\n");
        let copy = duplicate(root, meeting)?;
        assert_eq!(copy, Path::new("Templates/Meeting copy 2.md"));
        let renamed = rename(root, meeting, "Mine")?.unwrap();
        for own in [copy, renamed] {
            let written = fs::read_to_string(root.join(own)).unwrap();
            assert_eq!(written, "# {{title}}\r\nMine\r\n");
        }
        assert!(read(root, Path::new("Templates/Nothing.md")).is_err());
        Ok(())
    }

    #[test]
    fn the_template_made_for_the_days_changes_nothing_until_it_is_edited() -> Result<()> {
        let dir = tempfile::tempdir().unwrap();
        let rel = create_daily_template(dir.path(), "Templates")?;
        let written = fs::read_to_string(dir.path().join(rel)).unwrap();
        let day = date(2026, 12, 25);
        assert_eq!(daily_text(&written, day), crate::daily::new_text(day));
        Ok(())
    }
}
