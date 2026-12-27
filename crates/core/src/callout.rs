//! Callouts in a note: a quotation that begins with `[!NOTE]`, `[!TIP]`, `[!IMPORTANT]`,
//! `[!WARNING]` or `[!CAUTION]` on a line of its own, as GitHub writes them (the plan,
//! section 3.18; the design document, section 7.17).
//!
//! ```markdown
//! > [!TIP]
//! > The rest of the quotation is what the callout says.
//! ```
//!
//! Anywhere that does not know them shows a quotation, so the note stays plain markdown.
//! The views and an export draw them; what they have in common is here. The callouts the
//! app puts above a note to say that something went wrong are another thing, and are in
//! `crates/app/src/callout.rs`.

use crate::lang;
use std::ops::Range;

use crate::formatting::Change;
use crate::theme::Accent;

/// The five callouts GitHub has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Callout {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

impl Callout {
    /// Every kind, in the order GitHub lists them.
    pub const ALL: [Callout; 5] = [
        Callout::Note,
        Callout::Tip,
        Callout::Important,
        Callout::Warning,
        Callout::Caution,
    ];

    /// The name in the marker, in lower case: `note` for `[!NOTE]`.
    pub fn name(self) -> &'static str {
        match self {
            Callout::Note => "note",
            Callout::Tip => "tip",
            Callout::Important => "important",
            Callout::Warning => "warning",
            Callout::Caution => "caution",
        }
    }

    /// The title a callout is drawn with.
    pub fn label(self) -> &'static str {
        match self {
            Callout::Note => lang::common::note_label(),
            Callout::Tip => lang::callouts::tip(),
            Callout::Important => lang::callouts::important(),
            Callout::Warning => lang::common::warning(),
            Callout::Caution => lang::callouts::caution(),
        }
    }

    /// The marker as it is written into a note.
    pub fn marker(self) -> String {
        format!("[!{}]", self.name().to_ascii_uppercase())
    }

    /// The accent a callout borrows its colour from, whatever accent the user has chosen.
    pub fn accent(self) -> Accent {
        match self {
            Callout::Note => Accent::InkBlue,
            Callout::Tip => Accent::Forest,
            Callout::Important => Accent::Plum,
            Callout::Warning => Accent::Ochre,
            Callout::Caution => Accent::Red,
        }
    }

    /// The callout's icon, a 16-point line drawing.
    pub fn svg(self) -> &'static str {
        match self {
            Callout::Note => include_str!("../icons/callout-note.svg"),
            Callout::Tip => include_str!("../icons/callout-tip.svg"),
            Callout::Important => include_str!("../icons/callout-important.svg"),
            Callout::Warning => include_str!("../icons/callout-warning.svg"),
            Callout::Caution => include_str!("../icons/callout-caution.svg"),
        }
    }

    /// The callout whose marker is all that `text` says, in capitals or not. `text` is a
    /// line without its quotation mark.
    pub fn from_marker(text: &str) -> Option<Callout> {
        let name = text.trim().strip_prefix("[!")?.strip_suffix(']')?;
        Callout::ALL
            .into_iter()
            .find(|callout| callout.name().eq_ignore_ascii_case(name))
    }
}

/// The marker being typed at the caret, for offering the five kinds. `before` is the
/// caret's line up to the caret; the answer is where the name after `[!` starts in it.
pub fn typing(before: &str) -> Option<usize> {
    let (quote, typed) = before.split_once("[!")?;
    let quoted = quote.trim_start_matches(' ').strip_prefix('>')?;
    (quoted.trim().is_empty() && typed.bytes().all(|byte| byte.is_ascii_alphabetic()))
        .then_some(quote.len() + 2)
}

/// Makes the lines the selection touches into a callout, or starts an empty one where
/// the caret's line is blank. Lines of code and of front matter are left alone.
pub fn insert(
    text: &str,
    selection: Range<usize>,
    literal: &[Range<usize>],
    callout: Callout,
) -> Option<Change> {
    let start = selection.start.min(text.len());
    let mut end = selection.end.clamp(start, text.len());
    if !text.is_char_boundary(start) || !text.is_char_boundary(end) {
        return None;
    }
    // A selection that ends at the very start of a line does not touch that line.
    if end > start && text[..end].ends_with('\n') {
        end -= 1;
    }
    let first = text[..start].rfind('\n').map_or(0, |at| at + 1);
    let last = text[end..].find('\n').map_or(text.len(), |at| end + at);
    let row = text[..first].matches('\n').count();
    let rows = row..row + text[first..last].matches('\n').count() + 1;
    if literal
        .iter()
        .any(|block| block.start < rows.end && rows.start < block.end)
    {
        return None;
    }
    let ending = if text[first..].contains("\r\n") || text[..first].ends_with("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut with = String::new();
    // A quotation just above would take the callout in as more of itself.
    let above = text[..first].lines().next_back().unwrap_or_default();
    if above.trim_start().starts_with('>') {
        with.push_str(ending);
    }
    with.push_str("> ");
    with.push_str(&callout.marker());
    for line in text[first..last].split('\n') {
        let line = line.trim_end_matches('\r');
        with.push_str(ending);
        with.push('>');
        if !line.is_empty() || first == last {
            with.push(' ');
        }
        with.push_str(line);
    }
    let caret = first + with.len();
    // And the text just below would be read as the last line of the callout.
    let below = text[last..]
        .strip_prefix("\r\n")
        .or_else(|| text[last..].strip_prefix('\n'));
    if below
        .and_then(|below| below.lines().next())
        .is_some_and(|line| !line.trim().is_empty())
    {
        with.push_str(ending);
    }
    // The line ending of the last line stays as it is, with the `\r` it may have.
    let last = first + text[first..last].trim_end_matches('\r').len();
    Some(Change {
        range: first..last,
        with,
        select: caret..caret,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marker_is_read_in_any_letters_and_only_alone() {
        assert_eq!(Callout::from_marker("[!NOTE]"), Some(Callout::Note));
        assert_eq!(Callout::from_marker(" [!Tip] "), Some(Callout::Tip));
        for other in ["[!NOTE] Title", "[NOTE]", "[!SOMETHING]", "[!]", "", "NOTE"] {
            assert_eq!(Callout::from_marker(other), None, "{other}");
        }
        for callout in Callout::ALL {
            assert_eq!(Callout::from_marker(&callout.marker()), Some(callout));
            assert!(callout.svg().starts_with("<svg"));
        }
    }

    #[test]
    fn a_marker_being_typed_is_found_only_at_the_start_of_a_quotation() {
        assert_eq!(typing("> [!"), Some(4));
        assert_eq!(typing(">[!wa"), Some(3));
        for other in [
            "[!",
            "text > [!",
            "> text [!",
            "> [!NOTE]",
            "> [",
            "> [!a b",
        ] {
            assert_eq!(typing(other), None, "{other}");
        }
    }

    fn inserted(text: &str, selection: Range<usize>) -> Option<(String, usize)> {
        let change = insert(text, selection, &[], Callout::Tip)?;
        let mut out = text.to_owned();
        out.replace_range(change.range, &change.with);
        Some((out, change.select.start))
    }

    #[test]
    fn a_callout_starts_empty_or_takes_in_the_selected_lines() {
        let (text, caret) = inserted("", 0..0).unwrap_or_default();
        assert_eq!((text.as_str(), caret), ("> [!TIP]\n> ", 11));
        let (text, _) = inserted("One\n\nTwo\nAfter\n", 0..8).unwrap_or_default();
        assert_eq!(text, "> [!TIP]\n> One\n>\n> Two\n\nAfter\n");
        // It is kept apart from a quotation above.
        let (text, _) = inserted("> Quoted\nOne\n", 9..9).unwrap_or_default();
        assert_eq!(text, "> Quoted\n\n> [!TIP]\n> One\n");
    }

    #[test]
    fn line_endings_are_kept_and_code_is_left_alone() {
        let (text, _) = inserted("One\r\nTwo\r\n", 0..7).unwrap_or_default();
        assert_eq!(text, "> [!TIP]\r\n> One\r\n> Two\r\n");
        let code = "```\nlet a;\n```\n";
        let block = 0..3;
        assert_eq!(
            insert(code, 5..5, std::slice::from_ref(&block), Callout::Note),
            None
        );
    }
}
