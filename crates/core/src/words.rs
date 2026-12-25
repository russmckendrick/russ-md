//! Words that are nearly the one that was typed (the plan, section 3.8): other forms of it,
//! `invoice` for `invoices`, and the nearest word there is to one with a slip in it.
//!
//! The forms are those of English, and only the regular ones. Both words are cut down by
//! the same rules, so a word of another language, or a name, is at worst not helped.

use std::ops::Range;

/// The shortest word that has forms looked for, and the shortest that is cut down.
const SHORTEST: usize = 3;
const CUT: usize = 4;

/// Words that end in `ing` and are not a form of a shorter one.
const WHOLE: [&str; 6] = [
    "during",
    "evening",
    "morning",
    "nothing",
    "something",
    "wedding",
];

/// A word without its ending, for comparing with another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stem {
    root: String,
    /// It ended in `ing` or `ed`, and may have lost an `e` to it: `invoic` for `invoicing`.
    lost: bool,
}

impl Stem {
    fn whole(root: String) -> Self {
        Stem { root, lost: false }
    }

    /// Whether both can be of one word.
    fn is_of(&self, other: &Stem) -> bool {
        let with_e = |one: &Stem, other: &Stem| {
            one.lost && other.root.strip_suffix('e') == Some(one.root.as_str())
        };
        self.root == other.root || with_e(self, other) || with_e(other, self)
    }
}

/// What a word is without its ending. `word` is in lower case. `None` for one that is left
/// alone: short, or with anything but the letters `a` to `z` in it.
pub fn stem(word: &str) -> Option<Stem> {
    if word.len() < SHORTEST || !word.bytes().all(|byte| byte.is_ascii_lowercase()) {
        return None;
    }
    let mut stem = word.to_owned();
    if stem.len() < CUT {
        return Some(Stem::whole(stem));
    }
    let mut lost = false;
    let cut = |stem: &mut String, count: usize| stem.truncate(stem.len() - count);
    if stem.ends_with("ies") && stem.len() > CUT {
        cut(&mut stem, 3);
        stem.push('y');
    } else if ["sses", "xes", "ches", "shes", "zes"]
        .iter()
        .any(|end| stem.ends_with(end))
    {
        cut(&mut stem, 2);
    } else if stem.ends_with('s') && !["ss", "us", "is"].iter().any(|end| stem.ends_with(end)) {
        cut(&mut stem, 1);
    }
    let vowel = |part: &str| part.bytes().any(|byte| b"aeiouy".contains(&byte));
    if !WHOLE.contains(&stem.as_str()) {
        let ending = if stem.ends_with("ied") && stem.len() > CUT {
            cut(&mut stem, 3);
            stem.push('y');
            0
        } else if stem.ends_with("ing") {
            3
        } else if stem.ends_with("ed") && !stem.ends_with("eed") {
            2
        } else {
            0
        };
        let root = stem.len() - ending;
        if ending > 0 && root > 2 && vowel(&stem[..root]) {
            cut(&mut stem, ending);
            lost = true;
            let bytes = stem.as_bytes();
            let last = bytes[bytes.len() - 1];
            // `planned` is of `plan`, but `called` is of `call`.
            if last == bytes[bytes.len() - 2] && !b"aeioulsz".contains(&last) {
                cut(&mut stem, 1);
                lost = false;
            }
        } else if stem.ends_with("eed") && stem.len() > CUT {
            cut(&mut stem, 1);
        }
    }
    Some(Stem { root: stem, lost })
}

/// Every place in `text`, which is in lower case, that has a word with that stem.
pub fn with_stem(text: &str, stem: &Stem) -> Vec<Range<usize>> {
    // A `y` may be an `i` in the word, `companies`, and an `e` may be gone, `baking`.
    let root = match stem.root.strip_suffix(['y', 'e']) {
        Some(root) if root.len() > 1 => root,
        _ => stem.root.as_str(),
    };
    let mut places = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find(root).map(|at| from + at) {
        from = at + root.len();
        if text[..at]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric)
        {
            continue;
        }
        let end = text[at..]
            .find(|character: char| !character.is_alphanumeric())
            .map_or(text.len(), |length| at + length);
        if self::stem(&text[at..end]).is_some_and(|word| word.is_of(stem)) {
            places.push(at..end);
        }
        from = from.max(end);
    }
    places
}

/// The words of `text`, in order.
pub fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
}

/// How many slips a word of this many letters is forgiven.
fn forgiven(letters: usize) -> usize {
    match letters {
        0..=3 => 0,
        4..=7 => 1,
        _ => 2,
    }
}

/// Finds the nearest word there is to one that was typed.
pub struct Nearest {
    typed: Vec<char>,
    most: usize,
    /// The three rows of the table that [`Nearest::slips`] fills in.
    rows: [Vec<usize>; 3],
}

impl Nearest {
    /// `None` for a word that is too short to say what was meant, or has a figure in it.
    pub fn new(typed: &str) -> Option<Self> {
        let typed: Vec<char> = typed.chars().collect();
        let most = forgiven(typed.len());
        (most > 0 && typed.iter().all(|character| character.is_alphabetic())).then(|| Nearest {
            typed,
            most,
            rows: Default::default(),
        })
    }

    /// How many slips it takes to get what was typed from `word`: a letter left out, added,
    /// changed, or two beside each other the wrong way round. `None` for more than are
    /// forgiven. The first letter is nearly always right, and must be, unless it changed
    /// places with the second.
    pub fn slips(&mut self, word: &str) -> Option<usize> {
        let typed = &self.typed;
        // Four bytes a letter at the most, so this many are too many whatever they are.
        if word.len() > (typed.len() + self.most) * 4 || word.len() + self.most < typed.len() {
            return None;
        }
        let mut letters = word.chars();
        let (first, second) = (letters.next()?, letters.next());
        let swapped = typed.get(1) == Some(&first) && second == Some(typed[0]);
        if first != typed[0] && !swapped {
            return None;
        }
        let letters: Vec<char> = word.chars().collect();
        if letters.len().abs_diff(typed.len()) > self.most {
            return None;
        }
        let [before, above, row] = &mut self.rows;
        above.clear();
        above.extend(0..=letters.len());
        before.clear();
        before.resize(letters.len() + 1, 0);
        for (i, typed_letter) in typed.iter().enumerate() {
            row.clear();
            row.push(i + 1);
            for (j, letter) in letters.iter().enumerate() {
                let changed = above[j] + usize::from(typed_letter != letter);
                let mut least = changed.min(above[j + 1] + 1).min(row[j] + 1);
                if i > 0 && j > 0 && *typed_letter == letters[j - 1] && typed[i - 1] == *letter {
                    least = least.min(before[j - 1] + 1);
                }
                row.push(least);
            }
            std::mem::swap(before, above);
            std::mem::swap(above, row);
        }
        above.last().copied().filter(|slips| *slips <= self.most)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn same(one: &str, other: &str) -> bool {
        stem(one).unwrap().is_of(&stem(other).unwrap())
    }

    #[test]
    fn the_forms_of_a_word_have_one_stem() {
        for forms in [
            &["invoice", "invoices", "invoiced", "invoicing"][..],
            &["plan", "plans", "planned", "planning"],
            &["company", "companies"],
            &["carry", "carries", "carried", "carrying"],
            &["battery", "batteries"],
            &["box", "boxes", "boxed"],
            &["run", "runs", "running"],
            &["shoe", "shoes"],
            &["match", "matches", "matched", "matching"],
            &["call", "calls", "called", "calling"],
            &["agree", "agrees", "agreed"],
            &["meet", "meeting", "meetings"],
            &["bake", "bakes", "baked", "baking"],
            &["morning", "mornings"],
        ] {
            for (one, other) in forms
                .iter()
                .flat_map(|one| forms.iter().map(move |to| (one, to)))
            {
                assert!(same(one, other), "{one} {other}");
            }
        }
        for (one, other) in [
            ("plans", "plane"),
            ("planning", "plane"),
            ("plan", "plant"),
            ("cars", "care"),
            ("evening", "even"),
            ("bus", "business"),
            ("string", "str"),
        ] {
            assert!(!same(one, other), "{one} {other}");
        }
        assert_eq!(stem("ox"), None);
        assert_eq!(stem("café"), None);
        assert_eq!(stem("b2b4"), None);
    }

    #[test]
    fn a_form_is_found_as_a_whole_word() {
        let text = "a plant, the plan. replan? planning; plan-b planet";
        let found: Vec<&str> = with_stem(text, &stem("planned").unwrap())
            .into_iter()
            .map(|place| &text[place])
            .collect();
        assert_eq!(found, ["plan", "planning", "plan"]);
        assert_eq!(
            with_stem("the companies’ company", &stem("company").unwrap()).len(),
            2
        );
        assert_eq!(
            with_stem("café plans", &stem("plan").unwrap()).first(),
            Some(&(6..11))
        );
    }

    #[test]
    fn slips_are_counted_up_to_what_is_forgiven() {
        let slips = |typed: &str, word: &str| Nearest::new(typed).and_then(|mut to| to.slips(word));
        assert_eq!(slips("budget", "budget"), Some(0));
        assert_eq!(slips("budgte", "budget"), Some(1));
        assert_eq!(slips("ubdget", "budget"), Some(1));
        assert_eq!(slips("cafe", "café"), Some(1));
        assert_eq!(slips("accomodation", "accommodation"), Some(1));
        assert_eq!(slips("definately", "definitely"), Some(1));
        assert_eq!(slips("bgdte", "budget"), None);
        assert_eq!(slips("judget", "budget"), None);
        // Too short to say, or a number.
        assert_eq!(slips("cta", "cat"), None);
        assert_eq!(slips("20266", "2026"), None);
    }
}
