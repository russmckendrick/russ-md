//! The lines of a note that a change was made to, so that it can be taken back when the rest
//! of the note has been written in since (the plan, section 3.14).
//!
//! A todo that is ticked, or a note that goes to another column, changes a line or two of a
//! note that may be written in at any time. A copy of the whole note could only be put back
//! while nothing else in it had changed.

/// Some lines of a note as they were, and as they are now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lines {
    /// The number of the first of them, from 0.
    at: usize,
    was: Vec<String>,
    now: Vec<String>,
}

impl Lines {
    /// The lines that differ between two texts of a note with plain line endings. `None` when
    /// they are the same.
    ///
    /// Neither side is ever empty: where lines were only put in or only taken out, the one
    /// before them that says something is with them, to say where they belong.
    pub fn between(was: &str, now: &str) -> Option<Lines> {
        if was == now {
            return None;
        }
        let (was, now): (Vec<&str>, Vec<&str>) =
            (was.split('\n').collect(), now.split('\n').collect());
        let same = |(was, now): &(&&str, &&str)| was == now;
        let mut start = was.iter().zip(&now).take_while(same).count();
        let short = was.len().min(now.len());
        let ends = was.iter().rev().zip(now.iter().rev());
        let mut end = ends.take(short - start).take_while(same).count();
        let says = |line: &str| !line.trim().is_empty();
        if start + end == short {
            let before = was[..start].iter().rposition(|line| says(line));
            match before {
                Some(before) => start = before,
                None => {
                    let after = was[was.len() - end..].iter().position(|line| says(line));
                    (start, end) = (0, after.map_or(0, |after| end - after - 1));
                }
            }
        }
        let owned = |lines: &[&str]| {
            let lines = &lines[start..lines.len() - end];
            lines.iter().map(|line| (*line).to_owned()).collect()
        };
        Some(Lines {
            at: start,
            was: owned(&was),
            now: owned(&now),
        })
    }

    /// The change that takes this one back.
    pub fn back(self) -> Lines {
        Lines {
            at: self.at,
            was: self.now,
            now: self.was,
        }
    }

    /// `whole` with the lines as they are now where they still are as they were: in the same
    /// place, or in the only other place that has them. `None` when there is neither.
    pub fn put(&self, whole: &str) -> Option<String> {
        let lines: Vec<&str> = whole.split('\n').collect();
        let here = |at: usize| {
            let there = lines.get(at..at + self.was.len());
            there.is_some_and(|there| there.iter().zip(&self.was).all(|(there, was)| there == was))
        };
        let at = if here(self.at) {
            self.at
        } else {
            let mut places = (0..lines.len()).filter(|at| here(*at));
            places.next().filter(|_| places.next().is_none())?
        };
        let now = self.now.iter().map(String::as_str);
        let before = lines[..at].iter().copied();
        let after = lines[at + self.was.len()..].iter().copied();
        Some(
            before
                .chain(now)
                .chain(after)
                .collect::<Vec<_>>()
                .join("\n"),
        )
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const NOTE: &str = "# Plan\n\n- [ ] One\n- [ ] Two\n\nThe end\n";

    /// A change, and the note it is taken back in. What it gives is put in again too.
    fn back(was: &str, now: &str, since: &str) -> Option<String> {
        let lines = Lines::between(was, now).unwrap();
        assert_eq!(lines.put(was).as_deref(), Some(now));
        let back = lines.clone().back();
        assert_eq!(back.put(now).as_deref(), Some(was));
        let then = back.put(since)?;
        let again = Lines::between(since, &then).unwrap().back();
        assert_eq!(again.put(&then).as_deref(), Some(since));
        Some(then)
    }

    #[test]
    fn the_same_text_has_no_lines_that_differ() {
        assert_eq!(Lines::between(NOTE, NOTE), None);
        assert_eq!(Lines::between("", ""), None);
    }

    #[test]
    fn a_line_goes_back_wherever_it_is_now() {
        let now = NOTE.replace("[ ] Two", "[x] Two");
        let since = format!("Something new\n\n{now}And more");
        let then = back(NOTE, &now, &since);
        assert_eq!(then, Some(since.replace("[x] Two", "[ ] Two")));
    }

    #[test]
    fn a_line_that_was_changed_again_is_left_alone() {
        let now = NOTE.replace("[ ] Two", "[x] Two");
        assert_eq!(back(NOTE, &now, &now.replace("Two", "Two more")), None);
        // So is one that is in two places by now, neither of them its own.
        let twice = format!("- [x] Two\n{now}");
        assert_eq!(back(NOTE, &now, &twice), None);
    }

    #[test]
    fn one_of_two_that_say_the_same_goes_back_where_it_was() {
        let was = "- [ ] Water\n- [ ] Water\n";
        let now = "- [ ] Water\n- [x] Water\n";
        assert_eq!(back(was, now, now).as_deref(), Some(was));
    }

    #[test]
    fn a_line_that_was_put_in_is_taken_out_and_put_in_again() {
        let now = NOTE.replace("- [ ] Two", "- [ ] One again\n- [ ] Two");
        let since = format!("New\n{now}");
        assert_eq!(back(NOTE, &now, &since), Some(format!("New\n{NOTE}")));
        // At the start, with only blank lines before it, and at the end.
        assert_eq!(
            back("\n\nText", "\nIn\n\nText", "\nIn\n\nText").as_deref(),
            Some("\n\nText")
        );
        assert_eq!(
            back("Text", "In\nText", "In\nText").as_deref(),
            Some("Text")
        );
        assert_eq!(
            back("Text\n", "Text\nIn\n", "Text\nIn\n").as_deref(),
            Some("Text\n")
        );
        assert_eq!(back("", "In\n", "In\n").as_deref(), Some(""));
    }
}
