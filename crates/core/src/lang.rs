//! Everything a person reads in the app and in the terminal version, from one file:
//! `lang/en-GB.toml`. `build.rs` makes a function of each text, named by its section and key,
//! so `[menu] new-note` is [`menu::new_note`]. A text with names in braces is given what goes
//! there, in the order of the alphabet, and one that goes by a number is given that first.
//!
//! What is written to the disk and read again stays in the code, since changing it would
//! lose what is there already: the names of the app's own folders, and headings such as
//! `## Todo`. So do the messages for whoever runs the app from a terminal to look into it.

/// A text that goes by a number, for a list of them.
pub type Counted = fn(usize) -> String;

include!(concat!(env!("OUT_DIR"), "/lang.rs"));
