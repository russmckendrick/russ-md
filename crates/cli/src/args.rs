//! The command line (the plan, section 3.30).

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};
use clap_complete::Shell;
use russmd_core::dates::Clock;

const EXAMPLES: &str = "\
Examples:
  russmd                              the terminal version
  russmd add Spoke to Dana about the budget
  russmd todo \"Call the plumber\"
  git log --oneline -5 | russmd add
  russmd done plumber
  russmd save https://example.com
  russmd search '#work budget'";

#[derive(Debug, Parser)]
#[command(
    name = "russmd",
    bin_name = "russmd",
    version,
    about = "Your Russ.MD notes, from a terminal",
    long_about = "Your Russ.MD notes, from a terminal.\n\n\
                  With no command, in a terminal, it opens a version of the app that runs there. \
                  It uses the notes folder chosen in Russ.MD.",
    after_help = EXAMPLES,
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
    /// Use this notes folder in place of the one chosen in Russ.MD
    #[arg(
        long,
        global = true,
        value_name = "FOLDER",
        help_heading = "For trying things out"
    )]
    pub notes: Option<PathBuf>,
    /// Read the settings, and keep earlier versions, in this folder
    #[arg(
        long,
        global = true,
        value_name = "FOLDER",
        help_heading = "For trying things out"
    )]
    pub data_dir: Option<PathBuf>,
    /// Start the clock at this local time, such as 2026-12-19T14:32:00
    #[arg(
        long,
        global = true,
        value_name = "DATE-TIME",
        value_parser = clock,
        help_heading = "For trying things out"
    )]
    pub now: Option<Clock>,
}

fn clock(given: &str) -> Result<Clock, String> {
    Clock::starting_at(given)
        .ok_or_else(|| "it is not a date and time such as 2026-12-19T14:32:00".to_owned())
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Add an entry to today's note, headed with the time
    Add {
        /// What to add; read from standard input when it is left out or is -
        text: Vec<String>,
    },
    /// Add a todo to today's note
    Todo {
        /// What there is to do; each line of standard input when it is left out or is -
        text: Vec<String>,
    },
    /// List what there is still to do
    Todos {
        /// List the ones that are done as well
        #[arg(short, long)]
        all: bool,
        /// Only the ones in today's note
        #[arg(short, long)]
        today: bool,
        /// Write JSON
        #[arg(long)]
        json: bool,
    },
    /// Tick a todo, found by words that are in it
    Done {
        #[arg(required = true)]
        words: Vec<String>,
        /// Clear one that is ticked
        #[arg(long)]
        undo: bool,
    },
    /// Show today's note
    Today,
    /// Show a note
    Show {
        /// The note's name, or its path in the notes folder
        #[arg(required = true)]
        note: Vec<String>,
    },
    /// Search the text of every note, and of the PDFs and pictures in them
    Search {
        /// Words the note holds; #tag for notes with a tag, "two words" for a phrase,
        /// changed:week for notes changed lately
        #[arg(required = true)]
        words: Vec<String>,
        /// The most notes to list
        #[arg(short = 'n', long, default_value_t = 20, value_name = "NUMBER")]
        most: usize,
        /// Write JSON
        #[arg(long)]
        json: bool,
    },
    /// Make a note in the Inbox
    New {
        /// The note's title
        title: String,
        /// What goes under it; - to read standard input
        text: Vec<String>,
    },
    /// Save a web page in Links
    Save {
        /// The page's address, and after it any words of your own
        #[arg(required = true)]
        page: Vec<String>,
    },
    /// Show a note in Russ.MD, or today's when none is named
    Open {
        /// The note's name, or its path in the notes folder
        note: Vec<String>,
    },
    /// Write a script that completes this command in a shell
    #[command(hide = true)]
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
