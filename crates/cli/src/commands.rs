//! What each command does.

use russmd_core::{BUNDLE_IDENTIFIER, lang};
use std::ffi::OsStr;
use std::io::{BufRead, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};

use russmd_core::address;
use russmd_core::embed::{self, Embeds};
use russmd_core::index::{Index, Limits};
use russmd_core::todo::{Group, Item};

use crate::args::Command;
use crate::notes::{self, Notes, clean, shown};
use crate::print::{self, Output};

/// The lines listed for each note a search finds.
const LINES: usize = 3;
/// The most that is read from standard input, in bytes. Far more than a note, and what
/// keeps a mistake such as `russmd add < disk.dmg` from filling the notes folder.
const LONGEST: u64 = 1024 * 1024;
/// How many names are offered for one that was not found.
const OFFERED: usize = 3;

/// How a command ended: what to print, and whether it found what was asked for.
pub struct Ended {
    pub said: String,
    pub found: bool,
}

fn said(text: String) -> Result<Ended, String> {
    Ok(Ended {
        said: text,
        found: true,
    })
}

pub fn run(command: Command, notes: &Notes, output: Output) -> Result<Ended, String> {
    match command {
        Command::Add { text } => {
            let text = given(&text, "add")?;
            wrote(
                lang::assistants::added_an_entry_to(),
                notes.add_entry(&text)?,
            )
        }
        Command::Todo { text } => {
            let text = given(&text, "todo")?;
            wrote(lang::assistants::added_to(), notes.add_todo(&text)?)
        }
        Command::New { title, text } => {
            let text = match text.as_slice() {
                [only] if only == "-" => read_input()?,
                words => words.join(" "),
            };
            wrote(lang::terminal::made(), notes.add_note(&title, &text)?)
        }
        Command::Todos { all, today, json } => {
            let mut groups = notes.scan(&Index::default())?.todos(notes);
            let day = notes.clock.today();
            if today {
                groups.retain(|group| group.daily == Some(day));
            }
            if !all {
                for group in &mut groups {
                    group.items.retain(|item| !item.done);
                }
            }
            groups.retain(|group| !group.items.is_empty());
            let columns = notes.settings().board_columns();
            said(if json {
                print::todos_json(&groups, &columns)
            } else {
                print::todos(&groups, &columns, day, output)
            })
        }
        Command::Done { words, undo } => done(&words.join(" "), !undo, notes),
        Command::Today => {
            let rel = notes.today();
            if !notes.root.join(&rel).exists() {
                return Err(lang::command_line::there_is_no_note_for_today().to_owned());
            }
            shown_note(&rel, notes, output)
        }
        Command::Show { note } => {
            let rel = find(&note.join(" "), notes)?;
            shown_note(&rel, notes, output)
        }
        Command::Search {
            mut words,
            without,
            most,
            json,
        } => {
            words.extend(without.iter().map(|word| format!("-{word}")));
            let limits = Limits {
                notes: most,
                lines: LINES,
                today: Some(notes.clock.today()),
            };
            // The notes and what their files say are read side by side.
            let (scanned, files) = std::thread::scope(|scope| {
                let files = scope.spawn(|| notes.file_texts());
                let scanned = notes.scan(&Index::default());
                (scanned, files.join().unwrap_or_default())
            });
            let results = scanned?
                .index
                .search_with(&searched(&words), limits, &files);
            Ok(Ended {
                found: results.notes > 0,
                said: if json {
                    print::found_json(&results)
                } else {
                    print::found(&results, output)
                },
            })
        }
        Command::Save { page } => {
            let page = notes.save_page(&page.join(" "), None)?;
            if page.already {
                return said(lang::command_line::that_page_is_saved_already(shown(
                    &page.rel,
                )));
            }
            let clip = Notes::ask(&page.address, notes.settings().links_keep_text);
            let rel = match &clip {
                Some(clip) => notes.fill(&page.rel, clip)?.unwrap_or(page.rel),
                None => page.rel,
            };
            let unsaid = match clip {
                Some(_) => "",
                None => lang::command_line::its_title_could_not_be_read(),
            };
            said(lang::command_line::saved(shown(&rel), unsaid))
        }
        Command::Open { note } => {
            let address = if note.is_empty() {
                format!("{}://today", address::SCHEME)
            } else {
                address::of_note(&find(&note.join(" "), notes)?)
            };
            open_in_app(&address)?;
            said(String::new())
        }
        // Answered before any notes are looked for.
        Command::Completions { .. } => said(String::new()),
    }
}

/// Has macOS give the app an address.
pub fn open_in_app(address: &str) -> Result<(), String> {
    open(&[address.as_ref()])
}

/// Has the app open a file, as Open With in the Finder does.
pub fn open_file_in_app(file: &Path) -> Result<(), String> {
    open(&["-b".as_ref(), BUNDLE_IDENTIFIER.as_ref(), file.as_os_str()])
}

/// Shows a file in the Finder.
pub fn show_in_finder(file: &Path) -> Result<(), String> {
    open(&["-R".as_ref(), file.as_os_str()])
}

fn open(given: &[&OsStr]) -> Result<(), String> {
    let said = std::process::Command::new("/usr/bin/open")
        .args(given)
        .output()
        .map_err(|problem| lang::command_line::the_app_could_not_be_opened(&problem))?;
    if said.status.success() {
        Ok(())
    } else {
        let why = clean(String::from_utf8_lossy(&said.stderr).trim());
        Err(lang::command_line::the_app_could_not_be_opened(why))
    }
}

/// A note, with the notes it shows drawn in it when it is drawn. Only for those are the
/// rest of the notes read.
fn shown_note(rel: &Path, notes: &Notes, output: Output) -> Result<Ended, String> {
    let text = notes.read(rel)?;
    let embeds = if output.terminal && embed::may_show(&text) {
        Embeds::new(notes.scan(&Index::default())?.index, rel)
    } else {
        Embeds::default()
    };
    said(print::note(&text, &embeds, output))
}

fn wrote(what: &str, rel: Option<PathBuf>) -> Result<Ended, String> {
    let rel = rel.ok_or(lang::command_line::there_is_nothing_to_add_the())?;
    said(format!("{what} {}\n", shown(&rel)))
}

/// The words of a search as one line. A word the shell took the quotes off is a phrase
/// again, as it was typed: after a dash, and after the `in:` that names a folder.
fn searched(words: &[String]) -> String {
    match words {
        [only] => only.clone(),
        several => several
            .iter()
            .map(|word| {
                if word.contains(char::is_whitespace) && !word.contains('"') {
                    let (dash, rest) = word
                        .strip_prefix('-')
                        .map_or(("", word.as_str()), |rest| ("-", rest));
                    let (folder, rest) = rest
                        .strip_prefix("in:")
                        .map_or(("", rest), |rest| ("in:", rest));
                    format!("{dash}{folder}\"{rest}\"")
                } else {
                    word.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
    }
}

fn read_input() -> Result<String, String> {
    let mut bytes = Vec::new();
    std::io::stdin()
        .lock()
        .take(LONGEST + 1)
        .read_to_end(&mut bytes)
        .map_err(|problem| lang::command_line::standard_input_could_not_be_read(&problem))?;
    if bytes.len() as u64 > LONGEST {
        return Err(lang::command_line::that_is_too_much_to_add().to_owned());
    }
    String::from_utf8(bytes).map_err(|_| lang::command_line::what_was_piped_in_is_not().to_owned())
}

/// The text on the command line, or what is piped in.
fn given(text: &[String], command: &str) -> Result<String, String> {
    match text {
        [] if std::io::stdin().is_terminal() => Err(match command {
            "todo" => lang::command_line::what_is_there_to_do_russmd().to_owned(),
            _ => lang::command_line::what_is_there_to_add_for(command),
        }),
        [] => read_input(),
        [only] if only == "-" => read_input(),
        words => Ok(words.join(" ")),
    }
}

fn find(named: &str, notes: &Notes) -> Result<PathBuf, String> {
    let found = notes.scan(&Index::default())?;
    if let Some(rel) = found.note(named) {
        return Ok(rel);
    }
    let mut matcher = russmd_core::rank::Matcher::new(named);
    let mut close: Vec<(i32, String)> = found
        .library
        .notes
        .iter()
        .filter_map(|note| {
            let names = std::iter::once(&note.title).chain(&note.aliases);
            let best = names.filter_map(|name| Some(matcher.score(name)?.score));
            Some((best.max()?, shown(&note.rel)))
        })
        .collect();
    close.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    let mut problem = lang::command_line::there_is_no_note_called(clean(named));
    if !close.is_empty() {
        problem.push_str(lang::command_line::these_are_close());
        for (_, rel) in close.iter().take(OFFERED) {
            problem.push_str("\n  ");
            problem.push_str(rel);
        }
    }
    Err(problem)
}

fn done(typed: &str, tick: bool, notes: &Notes) -> Result<Ended, String> {
    let words = notes::words(typed);
    if words.is_empty() {
        return Err(lang::command_line::which_todo_give_some_words_that().to_owned());
    }
    let found = notes.scan(&Index::default())?;
    let groups = found.todos(notes);
    let mut matching: Vec<(&Group, &Item)> = groups
        .iter()
        .flat_map(|group| group.items.iter().map(move |item| (group, item)))
        .filter(|(_, item)| item.done != tick && notes::holds(item, &words))
        .collect();
    // All of its text picks an item out from longer ones that hold the same words.
    let whole: Vec<_> = matching
        .iter()
        .copied()
        .filter(|(_, item)| item.shown.trim().to_lowercase() == typed.trim().to_lowercase())
        .collect();
    if whole.len() == 1 {
        matching = whole;
    }
    let (group, item) = match matching.as_slice() {
        [] => {
            let kind = if tick {
                lang::terminal::open()
            } else {
                lang::command_line::ticked()
            };
            return Err(lang::command_line::no_todo_holds(kind, clean(typed)));
        }
        [one] => *one,
        several => match choose(several)? {
            Some(one) => one,
            None => return Err(lang::command_line::nothing_was_changed().to_owned()),
        },
    };
    notes.tick(&group.rel, item, tick)?;
    said(lang::command_line::did_in_a_note(
        if tick {
            lang::command_line::ticked_label()
        } else {
            lang::command_line::cleared()
        },
        shown(&group.rel),
        clean(&item.shown),
    ))
}

/// Asks which of several todos was meant. With nobody to ask, it is an error that lists
/// them.
fn choose<'a>(several: &[(&'a Group, &'a Item)]) -> Result<Option<(&'a Group, &'a Item)>, String> {
    let list: String = several
        .iter()
        .enumerate()
        .map(|(index, (group, item))| {
            format!(
                "  {}. {}  ({})\n",
                index + 1,
                clean(&item.shown),
                shown(&group.rel)
            )
        })
        .collect();
    let mut asked = std::io::stderr();
    if !std::io::stdin().is_terminal() || !asked.is_terminal() {
        return Err(lang::command_line::todos_hold_those_words_so_nothing(
            several.len(),
            list.trim_end(),
        ));
    }
    let _ = write!(asked, "{}", lang::command_line::which_one(&list));
    let _ = asked.flush();
    let mut answer = String::new();
    std::io::stdin()
        .lock()
        .read_line(&mut answer)
        .map_err(|problem| lang::command_line::the_answer_could_not_be_read(&problem))?;
    Ok(answer
        .trim()
        .parse::<usize>()
        .ok()
        .and_then(|number| several.get(number.checked_sub(1)?))
        .copied())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phrase_the_shell_unquoted_is_one_again() {
        let words = |words: &[&str]| searched(&words.map_to_strings());
        assert_eq!(words(&["#work", "two words"]), "#work \"two words\"");
        assert_eq!(
            words(&["budget", "-two words", "in:Big Project", "-in:Old Work"]),
            "budget -\"two words\" in:\"Big Project\" -in:\"Old Work\""
        );
        // One argument is the whole search, as it would be typed in the app.
        assert_eq!(words(&["two words"]), "two words");
    }

    trait Strings {
        fn map_to_strings(&self) -> Vec<String>;
    }
    impl Strings for [&str] {
        fn map_to_strings(&self) -> Vec<String> {
            self.iter().map(|word| (*word).to_owned()).collect()
        }
    }
}
