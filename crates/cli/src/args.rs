//! The command line (the plan, section 3.30).

use russmd_core::lang;
use std::ffi::OsString;
use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};
use clap_complete::Shell;
use russmd_core::dates::Clock;

#[derive(Debug, Parser)]
#[command(
    name = "russmd",
    bin_name = "russmd",
    version,
    about = lang::command_help::about(),
    long_about = lang::command_help::long_about(),
    after_help = lang::command_help::examples(),
    disable_help_subcommand = true
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
    #[command(flatten)]
    pub places: Places,
}

/// Which folder and which settings: for a test or a development run.
#[derive(Clone, Debug, Default, Args)]
pub struct Places {
    #[arg(
        help = lang::command_help::use_this_notes_folder_in_place(),
        long,
        global = true,
        value_name = lang::command_help::a_folder(),
        help_heading = lang::command_help::for_trying_things_out()
    )]
    pub notes: Option<PathBuf>,
    #[arg(
        help = lang::command_help::read_the_settings_and_keep_earlier(),
        long,
        global = true,
        value_name = lang::command_help::a_folder(),
        help_heading = lang::command_help::for_trying_things_out()
    )]
    pub data_dir: Option<PathBuf>,
    #[arg(
        help = lang::command_help::look_for_the_apps_of_assistants(),
        long,
        global = true,
        value_name = lang::command_help::a_folder(),
        help_heading = lang::command_help::for_trying_things_out()
    )]
    pub clients_home: Option<PathBuf>,
    #[arg(
        help = lang::command_help::start_the_clock_at_this_local(),
        long,
        global = true,
        value_name = lang::command_help::a_date_and_time(),
        value_parser = clock,
        help_heading = lang::command_help::for_trying_things_out()
    )]
    pub now: Option<Clock>,
}

/// The option that has a word to leave out. Nobody types it.
const WITHOUT: &str = "without";
/// The options before a command that take what comes after them.
const TAKES_NEXT: [&str; 4] = ["--notes", "--data-dir", "--clients-home", "--now"];

/// What was typed, with each `-word` of a search as the option it is read as.
///
/// A search leaves out the notes with a word that has a dash before it, and `russmd search
/// budget -draft` would otherwise be asking for an option called `d`. An option that is one
/// stays one: `-n 5` and `-n5`, and all that begin with two dashes. A dash and one letter is
/// taken for an option too.
pub fn dashed(typed: impl IntoIterator<Item = OsString>) -> Vec<OsString> {
    let mut read: Vec<OsString> = Vec::new();
    let mut typed = typed.into_iter();
    read.extend(typed.next());
    // Up to the command, and whether it is the search.
    let mut searching = false;
    while let Some(next) = typed.next() {
        let is_command = !next.to_string_lossy().starts_with('-');
        let takes_next = TAKES_NEXT.iter().any(|option| next == *option);
        searching = next == "search";
        read.push(next);
        if is_command {
            break;
        }
        if takes_next {
            read.extend(typed.next());
        }
    }
    let mut only_words = !searching;
    for next in typed {
        only_words |= next == "--";
        match next.to_str().filter(|_| !only_words).and_then(left_out) {
            Some(word) => read.push(format!("--{WITHOUT}={word}").into()),
            None => read.push(next),
        }
    }
    read
}

/// The word that is to be left out, when `typed` is a dash and a word.
fn left_out(typed: &str) -> Option<&str> {
    let word = typed.strip_prefix('-')?;
    let is_most = word
        .strip_prefix('n')
        .map(|most| most.strip_prefix('=').unwrap_or(most))
        .is_some_and(|most| most.parse::<usize>().is_ok());
    let begins = word.starts_with(|first: char| first.is_alphanumeric() || "\"#".contains(first));
    (begins && !is_most && word.chars().nth(1).is_some()).then_some(word)
}

fn clock(given: &str) -> Result<Clock, String> {
    Clock::starting_at(given).ok_or_else(|| lang::command_line::it_is_not_a_date_and().to_owned())
}

#[derive(Debug, Subcommand)]
pub enum Command {
    #[command(about = lang::command_help::add_an_entry_to_todays_note())]
    Add {
        #[arg(help = lang::command_help::what_to_add_read_from_standard())]
        text: Vec<String>,
    },
    #[command(about = lang::command_help::add_a_todo_to_todays_note())]
    Todo {
        #[arg(help = lang::command_help::what_there_is_to_do_each())]
        text: Vec<String>,
    },
    #[command(about = lang::command_help::list_what_there_is_still_to())]
    Todos {
        #[arg(short, long, help = lang::command_help::list_the_ones_that_are_done())]
        all: bool,
        #[arg(short, long, help = lang::command_help::only_the_ones_in_todays_note())]
        today: bool,
        #[arg(long, help = lang::command_help::write_json())]
        json: bool,
    },
    #[command(about = lang::command_help::tick_a_todo_found_by_words())]
    Done {
        #[arg(required = true)]
        words: Vec<String>,
        #[arg(long, help = lang::command_help::clear_one_that_is_ticked())]
        undo: bool,
    },
    #[command(about = lang::command_help::show_todays_note())]
    Today,
    #[command(about = lang::command_help::show_a_note())]
    Show {
        #[arg(required = true, help = lang::command_help::the_notes_name_or_its_path())]
        note: Vec<String>,
    },
    #[command(about = lang::command_help::search_the_text_of_every_note())]
    Search {
        #[arg(required_unless_present = "without", help = lang::command_help::words_the_note_holds_tag_for())]
        words: Vec<String>,
        /// The words typed with a dash before them, as [`dashed`] gives them.
        #[arg(long = WITHOUT, value_name = "WORD", hide = true)]
        without: Vec<String>,
        #[arg(short = 'n', long, default_value_t = 20, value_name = lang::command_help::a_number(), help = lang::command_help::the_most_notes_to_list())]
        most: usize,
        #[arg(long, help = lang::command_help::write_json())]
        json: bool,
    },
    #[command(about = lang::command_help::make_a_note_in_the_inbox())]
    New {
        #[arg(help = lang::command_help::the_notes_title())]
        title: String,
        #[arg(help = lang::command_help::what_goes_under_it_to_read())]
        text: Vec<String>,
    },
    #[command(about = lang::command_help::save_a_web_page_in_links())]
    Save {
        #[arg(required = true, help = lang::command_help::the_pages_address_and_after_it())]
        page: Vec<String>,
    },
    #[command(about = lang::command_help::show_a_note_in_russ_md())]
    Open {
        #[arg(help = lang::command_help::the_notes_name_or_its_path())]
        note: Vec<String>,
    },
    #[command(hide = true, about = lang::command_help::write_a_script_that_completes_this())]
    Completions { shell: Shell },
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::*;

    #[test]
    fn the_command_line_is_put_together_soundly() {
        Cli::command().debug_assert();
    }

    /// The words of a search and those it leaves out, and how many it lists.
    fn search(typed: &str) -> Option<(String, String, usize)> {
        let typed = typed.split(' ').map(OsString::from);
        let cli = Cli::try_parse_from(dashed(typed)).ok()?;
        match cli.command? {
            Command::Search {
                words,
                without,
                most,
                ..
            } => Some((words.join(" "), without.join(" "), most)),
            _ => None,
        }
    }

    #[test]
    fn a_word_with_a_dash_is_left_out_and_an_option_is_still_one() {
        for (typed, words, without, most) in [
            ("russmd search budget -draft", "budget", "draft", 20),
            ("russmd search -draft budget --json", "budget", "draft", 20),
            ("russmd search -draft", "", "draft", 20),
            ("russmd search a -#work -in:Old", "a", "#work in:Old", 20),
            ("russmd search a -n 5 -notes", "a", "notes", 5),
            ("russmd search a -n5 -n=6x", "a", "n=6x", 5),
            ("russmd search a -é1", "a", "é1", 20),
            (
                "russmd search a -- -draft --json",
                "a -draft --json",
                "",
                20,
            ),
            ("russmd --notes search search a -draft", "a", "draft", 20),
        ] {
            let read = search(typed).unwrap_or_default();
            assert_eq!(
                read,
                (words.to_owned(), without.to_owned(), most),
                "{typed}"
            );
        }
        // Something has to be asked for, and an option there is none of is still refused.
        for typed in [
            "russmd search",
            "russmd search a -x",
            "russmd search a --draft",
        ] {
            assert_eq!(search(typed), None, "{typed}");
        }
        // Only a search has words like these.
        let add = ["russmd", "add", "-draft"].map(OsString::from);
        assert_eq!(dashed(add.clone()), add);
    }
}
