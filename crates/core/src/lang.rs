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

/// `1284` as `1,284`.
pub fn grouped(number: usize) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

include!(concat!(env!("OUT_DIR"), "/lang.rs"));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_grouped_in_threes() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1284), "1,284");
        assert_eq!(grouped(1_234_567), "1,234,567");
    }
}
