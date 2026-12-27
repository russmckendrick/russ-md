//! The command line (the plan, section 3.30).

use russmd_core::lang;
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
        #[arg(required = true, help = lang::command_help::words_the_note_holds_tag_for())]
        words: Vec<String>,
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
}
