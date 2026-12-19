//! Fuzzy ranking for the jump-to palette (the plan, section 3.8).
//!
//! What is typed matches a name when its characters appear in the name in order, not
//! necessarily together: `prki` finds "Project kickoff". Matches are scored so that the
//! likelier one comes first. A character scores more at the start of the name, at the
//! start of a word and straight after the character matched before it, and less for
//! every character skipped on the way. Case never matters, and neither do spaces in what
//! is typed.
//!
//! This is the usual dynamic programme for the problem: for each typed character and
//! each position in the name it keeps the best score that ends in a match there, and
//! the best score so far. It is written here, not taken from a crate, so that `core`
//! keeps to permissive licences (the plan, section 5.1).

/// The longest name, in characters, that is scored. The rest of a longer name is ignored.
const NAME_LIMIT: usize = 256;
/// The most typed characters that are scored.
const QUERY_LIMIT: usize = 64;

const AT_START: i32 = 90;
const AT_WORD: i32 = 70;
const AT_CAPITAL: i32 = 50;
const FOLLOWING: i32 = 60;
const SKIP_BEFORE: i32 = -1;
const SKIP_WITHIN: i32 = -4;
const SKIP_AFTER: i32 = -1;
/// The name is exactly what was typed, whatever its case.
const WHOLE: i32 = 200;

const NONE: i32 = i32::MIN / 2;

/// How well a name matched, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Match {
    /// Higher is better. Only comparable between names matched against the same typing.
    pub score: i32,
    /// The byte ranges of the name that matched, in order, joined where they touch.
    pub ranges: Vec<std::ops::Range<usize>>,
}

/// Scores names against one piece of typing. Keeps its working space between names.
pub struct Matcher {
    /// The typed characters, lower case, without white space.
    typed: Vec<char>,
    ending: Vec<i32>,
    best: Vec<i32>,
    name: Vec<(usize, char, char)>,
    bonus: Vec<i32>,
}

impl Matcher {
    pub fn new(typed: &str) -> Self {
        Self {
            typed: typed
                .chars()
                .filter(|character| !character.is_whitespace())
                .flat_map(char::to_lowercase)
                .take(QUERY_LIMIT)
                .collect(),
            ending: Vec::new(),
            best: Vec::new(),
            name: Vec::new(),
            bonus: Vec::new(),
        }
    }

    /// Whether nothing was typed. Everything matches then, with nothing to rank by.
    pub fn is_empty(&self) -> bool {
        self.typed.is_empty()
    }

    /// The match of what was typed against `name`, or `None` when it does not match.
    pub fn score(&mut self, name: &str) -> Option<Match> {
        if self.typed.is_empty() {
            return Some(Match {
                score: 0,
                ranges: Vec::new(),
            });
        }
        self.name.clear();
        self.name.extend(
            name.char_indices()
                .take(NAME_LIMIT)
                .map(|(at, character)| (at, character, lower(character))),
        );
        let (typed_len, name_len) = (self.typed.len(), self.name.len());
        if typed_len > name_len || !self.appears_in_order() {
            return None;
        }

        self.bonus.clear();
        let mut before: Option<char> = None;
        for &(_, character, _) in &self.name {
            self.bonus.push(match before {
                None => AT_START,
                Some(before) if !before.is_alphanumeric() && character.is_alphanumeric() => AT_WORD,
                Some(before) if before.is_lowercase() && character.is_uppercase() => AT_CAPITAL,
                Some(before) if before.is_alphabetic() != character.is_alphabetic() => AT_CAPITAL,
                Some(_) => 0,
            });
            before = Some(character);
        }

        // `ending[i][j]` is the best score with typed character `i` matched at name
        // position `j`; `best[i][j]` is the best score for the first `i + 1` typed
        // characters within the first `j + 1` of the name.
        self.ending.clear();
        self.ending.resize(typed_len * name_len, NONE);
        self.best.clear();
        self.best.resize(typed_len * name_len, NONE);
        for i in 0..typed_len {
            let skip = if i + 1 == typed_len {
                SKIP_AFTER
            } else {
                SKIP_WITHIN
            };
            let mut so_far = NONE;
            for j in i..name_len {
                let at = i * name_len + j;
                if self.name[j].2 == self.typed[i] {
                    self.ending[at] = if i == 0 {
                        j as i32 * SKIP_BEFORE + self.bonus[j]
                    } else if j == 0 {
                        NONE
                    } else {
                        let above = (i - 1) * name_len + j - 1;
                        let fresh = self.best[above].saturating_add(self.bonus[j]);
                        let run = self.ending[above].saturating_add(FOLLOWING.max(self.bonus[j]));
                        fresh.max(run)
                    };
                }
                so_far = self.ending[at].max(so_far.saturating_add(skip));
                self.best[at] = so_far;
            }
        }
        let mut score = self.best[typed_len * name_len - 1];
        if score <= NONE / 2 {
            return None;
        }
        if typed_len == name_len && name.chars().count() == name_len {
            score += WHOLE;
        }

        // Walk back from the end to find where each typed character matched.
        let mut places = vec![0usize; typed_len];
        let mut j = name_len;
        let mut must_match_here = false;
        for i in (0..typed_len).rev() {
            while j > 0 {
                j -= 1;
                let at = i * name_len + j;
                let matched = self.ending[at] > NONE / 2
                    && (must_match_here || self.ending[at] == self.best[at]);
                if matched {
                    // Whether this match was reached as a run from the one before it.
                    must_match_here = i > 0
                        && j > 0
                        && self.best[at]
                            == self.ending[(i - 1) * name_len + j - 1]
                                .saturating_add(FOLLOWING.max(self.bonus[j]));
                    places[i] = j;
                    break;
                }
            }
        }
        let mut ranges: Vec<std::ops::Range<usize>> = Vec::new();
        for place in places {
            let (start, character, _) = self.name[place];
            let end = start + character.len_utf8();
            match ranges.last_mut() {
                Some(last) if last.end == start => last.end = end,
                _ => ranges.push(start..end),
            }
        }
        Some(Match { score, ranges })
    }

    fn appears_in_order(&self) -> bool {
        let mut typed = self.typed.iter().peekable();
        for &(_, _, character) in &self.name {
            if typed.peek() == Some(&&character) {
                typed.next();
            }
        }
        typed.peek().is_none()
    }
}

/// One character in lower case. A character whose lower case is more than one character
/// stays as it is, so that positions in the name are not disturbed.
fn lower(character: char) -> char {
    let mut lowered = character.to_lowercase();
    match (lowered.next(), lowered.next()) {
        (Some(one), None) => one,
        _ => character,
    }
}

/// The items whose name matches what was typed, best first, at most `limit` of them.
///
/// Equal scores keep the shorter name first, and after that the order the items came in,
/// so a list given newest first stays newest first. With nothing typed every item
/// matches and the order is the order given.
pub fn rank<'a, T>(
    typed: &str,
    items: impl IntoIterator<Item = (T, &'a str)>,
    limit: usize,
) -> Vec<(T, Match)> {
    let mut matcher = Matcher::new(typed);
    let mut found: Vec<(T, Match, usize)> = items
        .into_iter()
        .filter_map(|(item, name)| {
            let matched = matcher.score(name)?;
            Some((item, matched, name.len()))
        })
        .collect();
    if !matcher.is_empty() {
        // The sort is stable, so equal names stay in the order given.
        found.sort_by(|a, b| b.1.score.cmp(&a.1.score).then_with(|| a.2.cmp(&b.2)));
    }
    found.truncate(limit);
    found
        .into_iter()
        .map(|(item, matched, _)| (item, matched))
        .collect()
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::single_range_in_vec_init
)]
mod tests {
    use super::*;

    fn order<'a>(typed: &str, names: &[&'a str]) -> Vec<&'a str> {
        rank(typed, names.iter().map(|name| (*name, *name)), usize::MAX)
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    }

    fn matched(typed: &str, name: &str) -> Option<Vec<String>> {
        Matcher::new(typed).score(name).map(|found| {
            found
                .ranges
                .into_iter()
                .map(|range| name[range].to_owned())
                .collect()
        })
    }

    #[test]
    fn characters_match_in_order_and_not_otherwise() {
        assert!(matched("prki", "Project kickoff").is_some());
        assert!(matched("PRKI", "project kickoff").is_some());
        assert!(matched("kipr", "Project kickoff").is_none());
        assert!(matched("projectx", "Project").is_none());
        assert!(matched("z", "Project kickoff").is_none());
    }

    #[test]
    fn nothing_typed_matches_everything_in_the_order_given() {
        assert_eq!(order("", &["b", "a", "c"]), ["b", "a", "c"]);
        assert_eq!(order("  ", &["b", "a"]), ["b", "a"]);
    }

    #[test]
    fn spaces_in_what_is_typed_do_not_matter() {
        assert_eq!(
            matched("pro kick", "Project kickoff"),
            matched("prokick", "Project kickoff")
        );
        assert!(matched("pro kick", "Project kickoff").is_some());
    }

    #[test]
    fn the_start_of_the_name_beats_the_middle() {
        assert_eq!(
            order("shop", &["Workshop notes", "Shopping list"]),
            ["Shopping list", "Workshop notes"]
        );
    }

    #[test]
    fn the_start_of_a_word_beats_the_inside_of_one() {
        assert_eq!(
            order("kick", &["Brickwork picks", "Project kickoff"]),
            ["Project kickoff", "Brickwork picks"]
        );
        // Initials find a name.
        assert_eq!(
            order("pk", &["Spoken keys", "Project kickoff"]),
            ["Project kickoff", "Spoken keys"]
        );
    }

    #[test]
    fn characters_together_beat_characters_apart() {
        assert_eq!(
            order("plan", &["Pool and lane notes", "Garden plan"]),
            ["Garden plan", "Pool and lane notes"]
        );
    }

    #[test]
    fn the_whole_name_beats_a_longer_name_that_starts_with_it() {
        assert_eq!(
            order("plan", &["Plan for the garden", "Planning", "Plan"]),
            ["Plan", "Planning", "Plan for the garden"]
        );
    }

    #[test]
    fn equal_matches_keep_the_order_given() {
        assert_eq!(order("note", &["Note b", "Note a"]), ["Note b", "Note a"]);
    }

    #[test]
    fn the_limit_keeps_the_best() {
        assert_eq!(
            order_limited("plan", &["Pool and lane notes", "Garden plan", "Plan"], 2),
            ["Plan", "Garden plan"]
        );
    }

    fn order_limited<'a>(typed: &str, names: &[&'a str], limit: usize) -> Vec<&'a str> {
        rank(typed, names.iter().map(|name| (*name, *name)), limit)
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    }

    #[test]
    fn the_matched_ranges_are_where_the_best_match_is() {
        assert_eq!(
            matched("kick", "Project kickoff").unwrap(),
            ["kick".to_owned()]
        );
        assert_eq!(
            matched("pk", "Project kickoff").unwrap(),
            ["P".to_owned(), "k".to_owned()]
        );
        // The match at the word start is chosen over the earlier one inside a word.
        assert_eq!(matched("no", "Piano notes").unwrap(), ["no".to_owned()]);
        let found = Matcher::new("no").score("Piano notes").unwrap();
        assert_eq!(found.ranges, [6..8]);
    }

    #[test]
    fn names_that_are_not_ascii_match_by_character() {
        assert_eq!(matched("cafe", "Café"), None);
        assert_eq!(matched("café", "CAFÉ menu").unwrap(), ["CAFÉ".to_owned()]);
        assert_eq!(matched("日記", "今日の日記").unwrap(), ["日記".to_owned()]);
        // A character whose lower case is two characters does not disturb the positions.
        assert_eq!(matched("st", "İstanbul").unwrap(), ["st".to_owned()]);
    }

    #[test]
    fn a_very_long_name_is_scored_by_its_start() {
        let long = format!("{}needle", "a".repeat(NAME_LIMIT));
        assert!(matched("needle", &long).is_none());
        assert!(matched("aaa", &long).is_some());
    }

    #[test]
    fn a_camel_case_boundary_counts_as_a_word_start() {
        assert_eq!(
            order("gk", &["agnostik", "GpuiKit"]),
            ["GpuiKit", "agnostik"]
        );
    }
}
