//! A note's text as the file holds it, and as the editor shows it.
//!
//! The editor works with `\n` line ends and no byte order mark. A file may have either,
//! so both are taken off when a note is read and put back when it is written: existing
//! line endings are preserved (the plan, section 3.5).

/// How a file ends its lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineEnding {
    /// `\n`. Also used for a file that mixes the two, which is then shown and saved
    /// exactly as it is, so nothing the user did not touch is changed.
    #[default]
    Lf,
    /// `\r\n` on every line.
    CrLf,
}

/// What was taken off a file's text for the editor, so that it can be put back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Format {
    /// The file starts with a byte order mark.
    pub bom: bool,
    pub line_ending: LineEnding,
}

const BOM: char = '\u{feff}';

/// Splits a file's contents into the text to edit and the format to save it in.
///
/// `encode(decode(contents))` is `contents`, byte for byte, whatever the file holds.
pub fn decode(contents: &str) -> (String, Format) {
    let (bom, body) = match contents.strip_prefix(BOM) {
        Some(body) => (true, body),
        None => (false, contents),
    };
    let line_feeds = body.bytes().filter(|byte| *byte == b'\n').count();
    let pairs = body.matches("\r\n").count();
    let line_ending = if line_feeds > 0 && pairs == line_feeds {
        LineEnding::CrLf
    } else {
        LineEnding::Lf
    };
    let text = match line_ending {
        LineEnding::Lf => body.to_owned(),
        LineEnding::CrLf => body.replace("\r\n", "\n"),
    };
    (text, Format { bom, line_ending })
}

/// Turns the editor's text back into the contents of the file.
pub fn encode(text: &str, format: Format) -> String {
    let mut contents = String::with_capacity(text.len() + 3);
    if format.bom {
        contents.push(BOM);
    }
    match format.line_ending {
        LineEnding::Lf => contents.push_str(text),
        LineEnding::CrLf => {
            for (index, line) in text.split('\n').enumerate() {
                if index > 0 {
                    contents.push_str("\r\n");
                }
                contents.push_str(line);
            }
        }
    }
    contents
}

/// Words that came from another app: with plain line ends, and without characters that
/// cannot be seen.
pub fn plain(words: &str) -> String {
    let mut text = words.replace("\r\n", "\n").replace('\r', "\n");
    text.retain(|character| !character.is_control() || matches!(character, '\n' | '\t'));
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unix_line_endings_are_left_alone() {
        let (text, format) = decode("# Title\n\nBody\n");
        assert_eq!(text, "# Title\n\nBody\n");
        assert_eq!(format, Format::default());
        assert_eq!(encode(&text, format), "# Title\n\nBody\n");
    }

    #[test]
    fn windows_line_endings_are_hidden_from_the_editor_and_put_back() {
        let (text, format) = decode("# Title\r\n\r\nBody\r\n");
        assert_eq!(text, "# Title\n\nBody\n");
        assert_eq!(format.line_ending, LineEnding::CrLf);
        // A line typed in the editor ends as the rest of the file does.
        let edited = format!("{text}More\n");
        assert_eq!(encode(&edited, format), "# Title\r\n\r\nBody\r\nMore\r\n");
    }

    #[test]
    fn a_byte_order_mark_is_kept() {
        let (text, format) = decode("\u{feff}# Title\r\n");
        assert_eq!(text, "# Title\n");
        assert!(format.bom);
        assert_eq!(encode(&text, format), "\u{feff}# Title\r\n");
    }

    #[test]
    fn a_file_that_mixes_line_endings_is_saved_as_it_is() {
        let contents = "one\r\ntwo\nthree\r\n";
        let (text, format) = decode(contents);
        assert_eq!(text, contents);
        assert_eq!(format.line_ending, LineEnding::Lf);
        assert_eq!(encode(&text, format), contents);
    }

    #[test]
    fn a_file_with_no_line_end_at_all_takes_the_default() {
        let (text, format) = decode("one line");
        assert_eq!(format, Format::default());
        assert_eq!(encode(&text, format), "one line");
        assert_eq!(decode(""), (String::new(), Format::default()));
    }

    /// Every string over a small alphabet of the awkward characters comes back the same.
    #[test]
    fn decoding_then_encoding_changes_nothing() {
        let alphabet = ["a", "\n", "\r", "\r\n", "\u{feff}", "é"];
        let mut indices = [0usize; 6];
        loop {
            for length in 0..=indices.len() {
                let contents: String = indices[..length].iter().map(|i| alphabet[*i]).collect();
                let (text, format) = decode(&contents);
                assert_eq!(encode(&text, format), contents, "{contents:?}");
            }
            let mut place = 0;
            loop {
                if place == indices.len() {
                    return;
                }
                indices[place] += 1;
                if indices[place] < alphabet.len() {
                    break;
                }
                indices[place] = 0;
                place += 1;
            }
        }
    }
}
