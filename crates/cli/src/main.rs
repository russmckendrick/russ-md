//! `russmd`: adds to a Russ.MD notes folder and reads it, from a terminal (the plan,
//! section 3.30).
//!
//! In the app's bundle the program is `russmd-cli`, since the app's own is `russmd`; the
//! Homebrew cask links it by its shorter name. It acts as the user, so the limits of
//! Settings → AI access, which are for assistants, are not for it.

mod args;
mod colouring;
mod commands;
mod look;
mod notes;
mod print;
mod render;
mod tui;

use std::io::{IsTerminal, Write};
use std::process::ExitCode;

use clap::{CommandFactory, Parser};
use ratatui::crossterm::terminal;

use crate::args::{Cli, Command};
use crate::notes::Notes;
use crate::print::Output;

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(problem) => {
            eprintln!("russmd: {problem}");
            ExitCode::FAILURE
        }
    }
}

/// Does what was asked, and says whether it found it.
fn run(cli: Cli) -> Result<bool, String> {
    let terminal = std::io::stdout().is_terminal();
    let Some(command) = cli.command else {
        if !terminal || !std::io::stdin().is_terminal() {
            return Err(
                "the terminal version needs a terminal. russmd --help lists the commands"
                    .to_owned(),
            );
        }
        return tui::run(Notes::open(cli.places)?).map(|()| true);
    };
    if let Command::Completions { shell } = command {
        let mut script = Vec::new();
        clap_complete::generate(shell, &mut Cli::command(), "russmd", &mut script);
        return put(&script).map(|()| true);
    }
    let output = Output {
        terminal,
        // Some that are not quite terminals say they have no width.
        width: match terminal::size() {
            Ok((width, _)) if width > 0 => usize::from(width),
            _ => 80,
        },
    };
    let notes = Notes::open(cli.places)?;
    let ended = commands::run(command, &notes, output)?;
    put(ended.said.as_bytes())?;
    Ok(ended.found)
}

/// Writes to standard output. A reader that has gone away, as `head` does, is no fault.
fn put(bytes: &[u8]) -> Result<(), String> {
    let mut out = std::io::stdout().lock();
    match out.write_all(bytes).and_then(|()| out.flush()) {
        Err(problem) if problem.kind() != std::io::ErrorKind::BrokenPipe => {
            Err(format!("the output could not be written: {problem}"))
        }
        _ => Ok(()),
    }
}
