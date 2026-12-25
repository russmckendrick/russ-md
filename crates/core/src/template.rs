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
//! Nothing here reads a clock: the date and the time are arguments.

use std::path::{Path, PathBuf};

use jiff::civil::Date;

use crate::dates::{self, LocalTime};
use crate::library::{self, Library};
use crate::{Error, Result, note, passage, text, todo, vault};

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

/// Templates to begin with, by name. One is written only when the user asks for it, and is
/// theirs from then on.
pub const STARTERS: [(&str, &str); 4] = [
    (
        "Meeting",
        "# {{title}}\n\n{{day}}, {{time}}\n\n## Who was there\n\n- \n\n## Notes\n\n\n\n## Actions\n\n- [ ] \n",
    ),
    (
        "Project",
        "# {{title}}\n\nStarted {{date}}\n\n## Aim\n\n\n\n## Next steps\n\n- [ ] \n\n## Decisions\n\n- \n",
    ),
    (
        "Weekly review",
        "# Week of {{date}}\n\n## What went well\n\n- \n\n## What did not\n\n- \n\n## Next week\n\n- [ ] \n",
    ),
    (
        "Book notes",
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
        "{{title}}" => "Where you start typing".to_owned(),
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
}

/// The templates there are, by name.
pub fn list(library: &Library, folder: &str) -> Vec<Template> {
    let mut templates: Vec<Template> = library
        .notes
        .iter()
        .filter_map(|note| {
            let inside = note.rel.strip_prefix(folder).ok()?;
            Some(Template {
                name: inside.with_extension("").to_string_lossy().into_owned(),
                rel: note.rel.clone(),
            })
        })
        .collect();
    templates.sort_by_cached_key(|template| library::title_key(&template.name));
    templates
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
    let (written, format) = text::decode(&library::read_note(&vault::resolve(root, template)?)?);
    let filled = note_text(&written, when);
    let caret = filled.caret.unwrap_or(filled.text.len());
    let stem = note::title(&filled.text)
        .and_then(|title| note::file_stem(&title))
        .unwrap_or_else(|| vault::UNTITLED.to_owned());
    let rel = make(root, folder, &stem, &text::encode(&filled.text, format))?;
    Ok((rel, caret))
}

/// Makes a new template to be written, and returns its path inside the notes folder.
pub fn create_template(root: &Path, folder: &Path) -> Result<PathBuf> {
    make(root, folder, NEW_TEMPLATE, "# {{title}}\n\n")
}

/// Writes one of the [`STARTERS`] into the templates folder, and returns its path inside the
/// notes folder. `None` when there is none of that name.
pub fn create_starter(root: &Path, folder: &str, name: &str) -> Result<Option<PathBuf>> {
    let Some((name, text)) = STARTERS.iter().find(|(starter, _)| *starter == name) else {
        return Ok(None);
    };
    make(root, Path::new(folder), name, text).map(Some)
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
    std::fs::create_dir_all(&dir).map_err(|error| Error::io("create", &dir, error))?;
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
        for (name, _) in STARTERS {
            let rel = create_starter(dir.path(), "Templates", name)?.unwrap();
            assert_eq!(rel, Path::new("Templates").join(format!("{name}.md")));
            create(dir.path(), &rel, Path::new("Inbox"), when())?;
        }
        assert_eq!(create_starter(dir.path(), "Templates", "Nothing")?, None);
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
        let names: Vec<String> = list(&library, "Templates")
            .into_iter()
            .map(|template| template.name)
            .collect();
        assert_eq!(names, ["Daily note", "New template", "Work/Brief"]);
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
    fn the_template_made_for_the_days_changes_nothing_until_it_is_edited() -> Result<()> {
        let dir = tempfile::tempdir().unwrap();
        let rel = create_daily_template(dir.path(), "Templates")?;
        let written = fs::read_to_string(dir.path().join(rel)).unwrap();
        let day = date(2026, 12, 25);
        assert_eq!(daily_text(&written, day), crate::daily::new_text(day));
        Ok(())
    }
}
