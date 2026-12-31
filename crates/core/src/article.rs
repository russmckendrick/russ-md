//! The text of a web page, for reading in the app (the plan, section 3.31, "The reader").
//!
//! A page is mostly not its text: there are menus, buttons, things to buy and scripts.
//! [`read`] finds the part that is, and writes it as markdown, which the app's own reader
//! draws. What comes out is words, headings, lists, quotations, code, tables and links to
//! the web. A script, a style, a form, a frame and a picture are never in it, so nothing of
//! the page's runs and nothing more is fetched.
//!
//! Pages are untrusted and often badly written. The tags are read here with no more care
//! than that needs: a tag that is not closed ends where its parent does, and one nested
//! very deep is taken as if it were not. Every mark that markdown would act on in the
//! page's words is written with a backslash, so a page cannot make a heading, a tag of the
//! user's or a link out of what looks like text.
//!
//! The text is saved in the link's own file, as [`crate::link`] says.

use std::ops::Range;

use crate::fetch::{self, Limits};
use crate::{Error, clip, lang, link, page};

/// What a page is fetched within: as for its card.
const PAGE: Limits = Limits {
    bytes: 5 * 1024 * 1024,
    quiet: 15.,
    total: 30.,
};
/// How deep tags are followed, how many are read, and the most text that is made.
const DEEP: usize = 160;
const NODES: usize = 150_000;
const LONGEST: usize = 400 * 1024;
/// The least text, in characters, that is worth showing as a page's.
const LEAST: usize = 200;
/// The least text, in letters, that keeps what is beside the main part of a page.
const BESIDE: usize = 150;

/// A page's text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Article {
    /// What the page calls itself.
    pub title: String,
    /// The address that answered, which its links are read against.
    pub address: String,
    /// The text as markdown, without the title.
    pub text: String,
}

/// What the reader is given: the text of a page under `title`, which is the link's own.
pub fn shown(title: &str, text: &str) -> String {
    let end = crate::reading::END_OF_NOTE;
    format!("# {}\n\n{}\n\n```{end}\n```\n", plainly(title), text.trim())
}

/// How many minutes a text takes to read, at 230 words a minute, and never none.
pub fn minutes(text: &str) -> usize {
    (text.split_whitespace().count() / 230).max(1)
}

/// A passage that is marked, and where in the text it is.
pub type Marked = (Range<usize>, String);

/// A text that passages are looked for in, whatever the space between their words: a line of
/// the text may be broken where the passage has a space, or not.
pub struct Places {
    /// The text without its white space, and where each byte of that was.
    squeezed: String,
    at: Vec<usize>,
}

impl Places {
    pub fn new(text: &str) -> Places {
        let mut places = Places {
            squeezed: String::with_capacity(text.len()),
            at: Vec::with_capacity(text.len()),
        };
        for (at, c) in text.char_indices().filter(|(_, c)| !c.is_whitespace()) {
            places.squeezed.push(c);
            places.at.extend(at..at + c.len_utf8());
        }
        places
    }

    /// Where `passage` is first, from its first letter to its last.
    pub fn find(&self, passage: &str) -> Option<Range<usize>> {
        let wanted: String = passage.chars().filter(|c| !c.is_whitespace()).collect();
        if wanted.is_empty() {
            return None;
        }
        let from = self.squeezed.find(&wanted)?;
        let last = *self.at.get(from + wanted.len() - 1)?;
        Some(*self.at.get(from)?..last + 1)
    }

    /// Where each of these passages is, for those that are in the text.
    pub fn marks(&self, passages: &[String]) -> Vec<Marked> {
        let found = passages.iter();
        found
            .filter_map(|words| Some((self.find(words)?, words.clone())))
            .collect()
    }
}

/// Words on one line as markdown that says just that.
pub(crate) fn plainly(words: &str) -> String {
    let mut line = Inline::default();
    line.text(&page::one_line(words));
    not_a_mark(line.finished(false).trim())
}

/// Why there is no text to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// It is not an address that is asked: on this Mac or its network, or with a key in it.
    NotAsked,
    /// It is a video.
    Video,
    /// The site did not answer, or answered that it would not or could not.
    Failed(String),
    /// The page that came is one to sign in at.
    SignIn,
    /// It is not a page, or has no text that could be found: one that a script writes in
    /// the browser, most often.
    NoText,
}

impl Why {
    /// What is said of it, and what can be done.
    pub fn said(&self) -> (&'static str, String) {
        match self {
            Why::NotAsked => (
                lang::links::this_page_is_not_asked_for(),
                lang::links::its_address_is_on_your_own().to_owned(),
            ),
            Why::Video => (
                lang::links::this_is_a_video(),
                lang::links::open_it_in_your_browser().to_owned(),
            ),
            Why::Failed(detail) => (lang::links::the_page_did_not_come(), a_sentence(detail)),
            Why::SignIn => (
                lang::links::the_site_asks_you_to_sign(),
                lang::links::open_the_page_in_your_browser().to_owned(),
            ),
            Why::NoText => (
                lang::links::no_text_was_found_on_this(),
                lang::links::some_pages_are_only_put_together().to_owned(),
            ),
        }
    }
}

fn a_sentence(detail: &str) -> String {
    let detail = detail.trim_end_matches('.');
    let mut letters = detail.chars();
    let first: String = letters
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .collect();
    format!("{first}{}.", letters.as_str())
}

/// Whether the reader is offered for the address at all.
pub fn may_be_read(address: &str) -> std::result::Result<(), Why> {
    let is_video = clip::pasted(address).is_some_and(|link| link.site != clip::Site::Web);
    if is_video {
        Err(Why::Video)
    } else if page::may_be_asked(address) {
        Ok(())
    } else {
        Err(Why::NotAsked)
    }
}

/// Asks the site for the page and finds its text. One request, with no cookies. Blocks, so
/// it is called off the main thread.
pub fn fetch(address: &str) -> std::result::Result<Article, Why> {
    may_be_read(address)?;
    let answer = fetch::get(address, PAGE, &mut |_, _| {}).map_err(|error| {
        Why::Failed(match error {
            Error::Fetch { detail, .. } => detail,
            other => other.to_string(),
        })
    })?;
    if page::is_sign_in(address, &answer.address) {
        return Err(Why::SignIn);
    }
    // The site sent the request on to somewhere that would not have been asked.
    if !page::is_public(&answer.address) {
        return Err(Why::NotAsked);
    }
    read(&answer.bytes, &answer.address).ok_or(Why::NoText)
}

/// Finds the text of the page in `bytes`, which came from `address`.
pub fn read(bytes: &[u8], address: &str) -> Option<Article> {
    let text = page::decode(bytes)?;
    let title = page::read(bytes).map(|said| said.title).unwrap_or_default();
    let tree = Tree::parse(&text);
    let mut writer = Writer {
        tree: &tree,
        kept: tree.kept(),
        address,
        title: folded(&title),
        started: false,
        length: 0,
    };
    let root = writer.root()?;
    let mut blocks = Vec::new();
    writer.blocks(root, 0, &mut blocks);
    let mut total = 0;
    blocks.retain(|block| {
        total += block.len() + 2;
        total <= LONGEST
    });
    if blocks.last().is_some_and(|last| last == "***") {
        blocks.pop();
    }
    let text = blocks.join("\n\n");
    let letters = text.chars().filter(|c| c.is_alphanumeric()).count();
    (letters >= LEAST).then(|| Article {
        title,
        address: address.to_owned(),
        text,
    })
}

/// Words with nothing but their letters and digits, for telling whether two are the same.
fn folded(words: &str) -> String {
    words
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

// ----- The tags ----------------------------------------------------------------------------

pub(crate) enum Kind {
    Text(String),
    Element(String),
}

pub(crate) struct Node {
    pub(crate) kind: Kind,
    pub(crate) attributes: Vec<(String, String)>,
    pub(crate) parent: usize,
    pub(crate) children: Vec<usize>,
}

impl Node {
    pub(crate) fn name(&self) -> &str {
        match &self.kind {
            Kind::Element(name) => name,
            Kind::Text(_) => "",
        }
    }

    pub(crate) fn attribute(&self, wanted: &str) -> &str {
        self.attributes
            .iter()
            .find(|(name, _)| name == wanted)
            .map_or("", |(_, value)| value.as_str())
    }

    /// The words its class and its id are made of.
    fn labels(&self) -> impl Iterator<Item = String> + '_ {
        ["class", "id"].into_iter().flat_map(|name| {
            self.attribute(name)
                .split(|c: char| !c.is_ascii_alphanumeric())
                .filter(|word| !word.is_empty())
                .map(str::to_ascii_lowercase)
        })
    }
}

/// The page's tags. A node comes after its parent, so going through them backwards meets
/// every child before what it is in.
pub(crate) struct Tree(pub(crate) Vec<Node>);

const VOID: [&str; 14] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];
/// What is inside these is not tags, and is not read.
const RAW: [&str; 9] = [
    "script", "style", "noscript", "template", "textarea", "title", "iframe", "noembed", "xmp",
];
const BLOCKS: [&str; 34] = [
    "address",
    "article",
    "aside",
    "blockquote",
    "body",
    "center",
    "dd",
    "details",
    "div",
    "dl",
    "dt",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "li",
    "main",
    "nav",
    "ol",
    "p",
    "pre",
    "section",
    "summary",
    "table",
    "ul",
];
const TABLE_PARTS: [&str; 6] = ["thead", "tbody", "tfoot", "tr", "td", "th"];

pub(crate) fn is_block(name: &str) -> bool {
    BLOCKS.contains(&name) || TABLE_PARTS.contains(&name)
}

impl Tree {
    /// Reads a page from the web, or as much of it as is ever needed.
    pub(crate) fn parse(text: &str) -> Tree {
        Tree::parse_up_to(text, NODES)
    }

    /// Reads no more than `most` tags and pieces of text.
    pub(crate) fn parse_up_to(text: &str, most: usize) -> Tree {
        let mut tree = Tree(vec![Node {
            kind: Kind::Element("html".to_owned()),
            attributes: Vec::new(),
            parent: 0,
            children: Vec::new(),
        }]);
        let mut open: Vec<usize> = vec![0];
        let mut rest = text;
        while !rest.is_empty() && tree.0.len() < most {
            let Some(at) = rest.find('<') else {
                tree.text(&open, rest);
                break;
            };
            if at > 0 {
                tree.text(&open, &rest[..at]);
            }
            rest = &rest[at + 1..];
            if let Some(comment) = rest.strip_prefix("!--") {
                rest = comment.split_once("-->").map_or("", |(_, after)| after);
                continue;
            }
            if rest.starts_with(['!', '?']) {
                rest = rest.split_once('>').map_or("", |(_, after)| after);
                continue;
            }
            let closes = rest.starts_with('/');
            let named = if closes { &rest[1..] } else { rest };
            if !named.starts_with(|c: char| c.is_ascii_alphabetic()) {
                // A sign for "less than" that was not written as one.
                tree.text(&open, "<");
                continue;
            }
            let end = named
                .find(|c: char| c.is_whitespace() || matches!(c, '/' | '>'))
                .unwrap_or(named.len());
            let name = named[..end].to_ascii_lowercase();
            let (attributes, after) = page::attributes(&named[end..]);
            rest = after;
            if closes {
                if let Some(at) = open.iter().rposition(|at| tree.0[*at].name() == name)
                    && at > 0
                {
                    open.truncate(at);
                }
                continue;
            }
            if RAW.contains(&name.as_str()) {
                let close = format!("</{name}");
                let to = page::find_ignoring_case(rest, &close).unwrap_or(rest.len());
                rest = rest[to..].split_once('>').map_or("", |(_, after)| after);
                continue;
            }
            if name == "html" {
                continue;
            }
            tree.close_for(&name, &mut open);
            let new = tree.add(&open, Kind::Element(name.clone()), attributes);
            if !VOID.contains(&name.as_str()) && open.len() < DEEP {
                open.push(new);
            }
        }
        tree
    }

    fn add(&mut self, open: &[usize], kind: Kind, attributes: Vec<(String, String)>) -> usize {
        let parent = open.last().copied().unwrap_or(0);
        let new = self.0.len();
        self.0.push(Node {
            kind,
            attributes,
            parent,
            children: Vec::new(),
        });
        self.0[parent].children.push(new);
        new
    }

    fn text(&mut self, open: &[usize], written: &str) {
        let words = page::decoded(written)
            .chars()
            // A soft hyphen says where a word may be broken, and is a mark anywhere else.
            .filter(|c| *c != '\u{ad}' && !page::is_unseen(*c))
            .filter(|c| !c.is_control() || c.is_whitespace())
            .collect();
        self.add(open, Kind::Text(words), Vec::new());
    }

    /// Closes what a new `name` ends without a tag that says so: a paragraph before a
    /// block, and an item, a cell or a row before the next.
    fn close_for(&self, name: &str, open: &mut Vec<usize>) {
        let (ends, stops): (&[&str], &[&str]) = match name {
            "li" => (&["li"], &["ul", "ol"]),
            "dt" | "dd" => (&["dt", "dd"], &["dl"]),
            "td" | "th" => (&["td", "th"], &["tr", "table"]),
            "tr" => (&["tr"], &["table"]),
            "thead" | "tbody" | "tfoot" => (&["thead", "tbody", "tfoot"], &["table"]),
            _ if BLOCKS.contains(&name) => (&["p"], &["table", "td", "th", "button", "li"]),
            _ => return,
        };
        for (at, node) in open.iter().enumerate().skip(1).rev() {
            let name = self.0[*node].name();
            if ends.contains(&name) {
                open.truncate(at);
                return;
            }
            if stops.contains(&name) {
                return;
            }
        }
    }

    // ----- Which part is the text ----------------------------------------------------------

    /// Which nodes are part of what a page says: not its menus, its forms, what is hidden,
    /// or what its author has named as something beside the text.
    fn kept(&self) -> Vec<bool> {
        let mut kept: Vec<bool> = vec![true; self.0.len()];
        for at in 1..self.0.len() {
            kept[at] = kept[self.0[at].parent] && !self.is_never_text(at);
        }
        // A name such as "has-sidebar" can be on what holds the whole page, so a name only
        // counts against a small part of it.
        let weights = self.weights(&kept);
        let all = weights[0];
        for at in 1..self.0.len() {
            kept[at] = kept[at]
                && kept[self.0[at].parent]
                && !(weights[at] * 3 < all && self.is_named_as_other(at))
                // The head of a page is its name and its menu, or else how the text begins.
                && !(self.0[at].name() == "header"
                    && weights[at] < BESIDE * 2
                    && !self.is_inside(at, &["article", "main", "section"]));
        }
        kept
    }

    fn is_never_text(&self, at: usize) -> bool {
        let node = &self.0[at];
        let name = node.name();
        const NEVER: [&str; 23] = [
            "nav", "footer", "aside", "form", "button", "select", "input", "svg", "math", "canvas",
            "video", "audio", "object", "embed", "dialog", "menu", "map", "img", "picture", "head",
            "frameset", "progress", "meter",
        ];
        if NEVER.contains(&name) {
            return true;
        }
        const ROLES: [&str; 10] = [
            "navigation",
            "banner",
            "complementary",
            "contentinfo",
            "search",
            "dialog",
            "alertdialog",
            "menu",
            "toolbar",
            "button",
        ];
        let hidden = node.attributes.iter().any(|(name, _)| name == "hidden")
            || node.attribute("aria-hidden") == "true"
            || {
                let style: String = node.attribute("style").split_whitespace().collect();
                style.to_ascii_lowercase().contains("display:none")
            };
        hidden
            || ROLES.contains(&node.attribute("role"))
            || (name == "sup" && node.labels().any(|word| word == "reference"))
    }

    fn is_inside(&self, at: usize, names: &[&str]) -> bool {
        let mut at = at;
        while at != 0 {
            at = self.0[at].parent;
            if names.contains(&self.0[at].name()) {
                return true;
            }
        }
        false
    }

    fn is_named_as_other(&self, at: usize) -> bool {
        const OTHER: [&str; 47] = [
            "ad",
            "ads",
            "advert",
            "advertisement",
            "ambox",
            "breadcrumb",
            "breadcrumbs",
            "byline",
            "comment",
            "comments",
            "consent",
            "contents",
            "cookie",
            "cookies",
            "disqus",
            "editsection",
            "footer",
            "infobox",
            "masthead",
            "menu",
            "metadata",
            "modal",
            "nav",
            "navbar",
            "navbox",
            "navigation",
            "newsletter",
            "noprint",
            "outbrain",
            "pager",
            "pagination",
            "popup",
            "promo",
            "recommended",
            "reflist",
            "related",
            "share",
            "sharing",
            "sidebar",
            "signup",
            "social",
            "sponsored",
            "subscribe",
            "taboola",
            "tags",
            "toc",
            "toolbar",
        ];
        let node = &self.0[at];
        !matches!(
            node.name(),
            "" | "html" | "body" | "main" | "article" | "code" | "pre" | "span"
        ) && node.labels().any(|word| OTHER.contains(&word.as_str()))
    }

    /// How much of the page's reading is in each node: the letters of its paragraphs. A
    /// line that is mostly links is a menu, and a very short one is a label.
    fn weights(&self, kept: &[bool]) -> Vec<usize> {
        let mut plain = vec![0usize; self.0.len()];
        let mut linked = vec![0usize; self.0.len()];
        let mut weights = vec![0usize; self.0.len()];
        for at in (0..self.0.len()).rev() {
            if !kept[at] {
                continue;
            }
            let node = &self.0[at];
            let name = node.name();
            if let Kind::Text(words) = &node.kind {
                plain[at] = words.chars().filter(|c| c.is_alphanumeric()).count();
            }
            if name == "a" {
                linked[at] += plain[at];
                plain[at] = 0;
            }
            if name.is_empty() || !is_block(name) && at != 0 {
                let parent = node.parent;
                plain[parent] += plain[at];
                linked[parent] += linked[at];
                weights[parent] += weights[at];
                continue;
            }
            let own = if plain[at] < 25 || linked[at] > plain[at] {
                0
            } else if matches!(name, "li" | "td" | "th" | "dd") {
                plain[at] / 2
            } else {
                plain[at]
            };
            weights[at] += own;
            if at != 0 {
                weights[node.parent] += weights[at];
            }
        }
        weights
    }
}

// ----- As markdown -------------------------------------------------------------------------

struct Writer<'a> {
    tree: &'a Tree,
    kept: Vec<bool>,
    address: &'a str,
    /// The page's title, folded: a heading that says it again is left out.
    title: String,
    /// Whether anything but such a heading has been written.
    started: bool,
    length: usize,
}

impl Writer<'_> {
    fn node(&self, at: usize) -> &Node {
        &self.tree.0[at]
    }

    fn children(&self, at: usize) -> Vec<usize> {
        self.node(at)
            .children
            .iter()
            .copied()
            .filter(|child| self.kept[*child])
            .collect()
    }

    /// The part of the page that holds nearly all of its reading.
    fn root(&self) -> Option<usize> {
        let weights = self.tree.weights(&self.kept);
        let all = weights[0];
        if all == 0 {
            return None;
        }
        // The page may say which part it is.
        let said: Vec<usize> = (1..self.tree.0.len())
            .filter(|at| {
                self.kept[*at]
                    && (self.node(*at).name() == "article"
                        || self.node(*at).attribute("itemprop") == "articleBody")
                    && weights[*at] * 5 >= all * 2
            })
            .collect();
        let mut root = said.last().copied().unwrap_or(0);
        loop {
            let children = self.children(root);
            let within = children.iter().copied().find(|child| {
                weights[*child] * 20 >= weights[root] * 17
                    && matches!(
                        self.node(*child).name(),
                        "body"
                            | "div"
                            | "main"
                            | "article"
                            | "section"
                            | "table"
                            | "tbody"
                            | "tr"
                            | "td"
                            | "center"
                            | "span"
                            | "font"
                    )
            });
            // An introduction is often in a box of its own beside the rest of the text.
            let within = within.filter(|within| {
                let is_said = matches!(self.node(*within).name(), "main" | "article" | "body");
                !children.iter().any(|other| {
                    other != within
                        && weights[*other] >= BESIDE
                        && (!is_said || self.node(*other).name() == "header")
                })
            });
            match within {
                Some(child) => root = child,
                None => return Some(root),
            }
        }
    }

    /// Whether there is a block anywhere in it, so that it is not a run of words.
    fn has_block(&self, at: usize) -> bool {
        let mut look = self.children(at);
        while let Some(at) = look.pop() {
            if is_block(self.node(at).name()) {
                return true;
            }
            look.extend(self.children(at));
        }
        false
    }

    fn blocks(&mut self, at: usize, depth: usize, into: &mut Vec<String>) {
        let mut words = Inline::default();
        for child in self.children(at) {
            if self.length > LONGEST {
                break;
            }
            let name = self.node(child).name().to_owned();
            if !is_block(&name) && !self.has_block(child) {
                self.inline(child, &mut words);
                continue;
            }
            self.paragraph(&mut words, into);
            self.block(child, &name, depth, into);
        }
        self.paragraph(&mut words, into);
    }

    fn paragraph(&mut self, words: &mut Inline, into: &mut Vec<String>) {
        let text = std::mem::take(words).finished(true);
        if !text.is_empty() {
            self.put(text, into);
        }
    }

    fn put(&mut self, block: String, into: &mut Vec<String>) {
        self.started = true;
        self.length += block.len();
        into.push(block);
    }

    fn words_in(&self, at: usize, breaks: bool) -> String {
        let mut words = Inline::default();
        for child in self.children(at) {
            self.inline(child, &mut words);
        }
        words.finished(breaks)
    }

    fn block(&mut self, at: usize, name: &str, depth: usize, into: &mut Vec<String>) {
        // Lists and quotations inside one another go in a little at each step.
        let nested = depth < 8;
        match name {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let words = self.words_in(at, false).trim().to_owned();
                if words.is_empty() || (!self.started && self.is_the_title(at)) {
                    return;
                }
                // The first level is the title's.
                let level = name[1..].parse::<usize>().unwrap_or(2).max(2);
                self.put(format!("{} {words}", "#".repeat(level)), into);
            }
            "hr" => {
                // Not first, last or twice, where it divides nothing.
                if into.last().is_some_and(|last| last != "***") {
                    into.push("***".to_owned());
                }
            }
            "pre" => {
                if let Some(code) = self.code(at) {
                    self.put(code, into);
                }
            }
            // The places on the page that a list of contents goes to are not places here.
            "ul" | "ol" if self.is_contents(at) => {}
            "ul" | "ol" if nested => {
                let start = self.node(at).attribute("start").parse().unwrap_or(1u32);
                let mut items = Vec::new();
                for child in self.children(at) {
                    let mut inside = Vec::new();
                    if self.node(child).name().is_empty() {
                        continue;
                    }
                    self.blocks(child, depth + 1, &mut inside);
                    if inside.is_empty() {
                        continue;
                    }
                    let mark = match name {
                        "ol" => format!("{}. ", start.saturating_add(items.len() as u32)),
                        _ => "- ".to_owned(),
                    };
                    let tight = inside[1..]
                        .iter()
                        .all(|block| block.starts_with("- ") || block.starts_with("1. "));
                    let text = inside.join(if tight { "\n" } else { "\n\n" });
                    items.push(format!("{mark}{}", indented(&text, mark.len())));
                }
                if !items.is_empty() {
                    into.push(items.join("\n"));
                }
            }
            "blockquote" if nested => {
                let mut inside = Vec::new();
                self.blocks(at, depth + 1, &mut inside);
                if !inside.is_empty() {
                    let text = inside.join("\n\n");
                    let quoted: Vec<String> = text
                        .split('\n')
                        .map(|line| format!("> {line}").trim_end().to_owned())
                        .collect();
                    into.push(quoted.join("\n"));
                }
            }
            "table" => match self.table(at) {
                Some(table) => self.put(table, into),
                None => self.blocks(at, depth, into),
            },
            "dt" | "summary" => {
                let words = self.words_in(at, false).trim().to_owned();
                if !words.is_empty() {
                    self.put(strong(&words, "**"), into);
                }
            }
            "figcaption" => {
                let words = self.words_in(at, false).trim().to_owned();
                if !words.is_empty() {
                    self.put(strong(&words, "*"), into);
                }
            }
            _ => self.blocks(at, depth, into),
        }
    }

    fn is_contents(&self, at: usize) -> bool {
        let mut links = 0;
        let mut look = self.children(at);
        while let Some(at) = look.pop() {
            let node = self.node(at);
            match &node.kind {
                Kind::Element(name) if name == "a" => {
                    if !node.attribute("href").starts_with('#') {
                        return false;
                    }
                    links += 1;
                }
                Kind::Element(_) => look.extend(self.children(at)),
                Kind::Text(words) if words.trim().is_empty() => {}
                Kind::Text(_) => return false,
            }
        }
        links > 1
    }

    fn is_the_title(&self, at: usize) -> bool {
        let says = folded(&self.plain(at));
        // A site often puts its own name after the title.
        !says.is_empty()
            && (self.title.starts_with(&says) || says.starts_with(&self.title))
            && !self.title.is_empty()
    }

    fn plain(&self, at: usize) -> String {
        let mut said = String::new();
        let mut look = vec![at];
        while let Some(at) = look.pop() {
            match &self.node(at).kind {
                Kind::Text(words) => said.push_str(words),
                Kind::Element(name) if name == "br" => said.push('\n'),
                Kind::Element(_) => look.extend(self.children(at).into_iter().rev()),
            }
        }
        said
    }

    fn code(&self, at: usize) -> Option<String> {
        let text = self.plain(at);
        let text = text.trim_matches('\n').trim_end();
        if text.trim().is_empty() {
            return None;
        }
        let mut language = String::new();
        let mut look = vec![at];
        look.extend(self.children(at));
        look.push(self.node(at).parent);
        for at in look {
            let class = self.node(at).attribute("class");
            let named = class.split_whitespace().find_map(|word| {
                ["language-", "lang-", "highlight-source-"]
                    .iter()
                    .find_map(|start| word.strip_prefix(start))
            });
            if let Some(named) = named {
                language = named.to_ascii_lowercase();
                break;
            }
        }
        // A diagram's source is shown as it is on the page, and a mark of the reader's own
        // is not the page's to use.
        let plain = language.len() <= 20
            && language != "mermaid"
            && !language.starts_with("russmd")
            && language
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '#' | '_'));
        let language = if plain { language.as_str() } else { "" };
        let longest = text
            .split(|c| c != '`')
            .map(str::len)
            .max()
            .unwrap_or_default();
        let fence = "`".repeat(longest.max(2) + 1);
        Some(format!("{fence}{language}\n{text}\n{fence}"))
    }

    /// A table of words, or `None` for one that lays a page out or holds more than words.
    fn table(&self, at: usize) -> Option<String> {
        let mut rows: Vec<Vec<String>> = Vec::new();
        let mut look: Vec<usize> = self.children(at).into_iter().rev().collect();
        while let Some(at) = look.pop() {
            match self.node(at).name() {
                "thead" | "tbody" | "tfoot" => look.extend(self.children(at).into_iter().rev()),
                "tr" => {
                    let mut row = Vec::new();
                    for cell in self.children(at) {
                        let node = self.node(cell);
                        if !matches!(node.name(), "td" | "th") {
                            continue;
                        }
                        if self.has_large_block(cell) {
                            return None;
                        }
                        let across = node.attribute("colspan").parse().unwrap_or(1usize);
                        row.push(self.cell(cell));
                        row.extend((1..across.min(12)).map(|_| String::new()));
                    }
                    if row.iter().any(|cell| !cell.is_empty()) {
                        rows.push(row);
                    }
                }
                _ => {}
            }
        }
        let across = rows.iter().map(Vec::len).max()?;
        if !(2..=12).contains(&across) || rows.len() < 2 {
            return None;
        }
        let line = |row: &[String]| {
            let cells: Vec<&str> = (0..across)
                .map(|at| row.get(at).map_or("", String::as_str))
                .collect();
            format!("| {} |", cells.join(" | "))
        };
        let mut written = vec![line(&rows[0]), format!("|{}", " --- |".repeat(across))];
        written.extend(rows[1..].iter().map(|row| line(row)));
        Some(written.join("\n"))
    }

    fn has_large_block(&self, at: usize) -> bool {
        let mut look = self.children(at);
        while let Some(at) = look.pop() {
            let name = self.node(at).name();
            if is_block(name) && !matches!(name, "p" | "div") {
                return true;
            }
            look.extend(self.children(at));
        }
        false
    }

    fn cell(&self, at: usize) -> String {
        let mut words = Inline::default();
        for child in self.children(at) {
            self.inline(child, &mut words);
            words.space();
        }
        words.finished(false).trim_end().to_owned()
    }

    /// Adds the words in `at` to a run of them, with what markdown has marks for.
    fn inline(&self, at: usize, words: &mut Inline) {
        let node = self.node(at);
        let name = match &node.kind {
            Kind::Text(text) => return words.text(text),
            Kind::Element(name) => name.as_str(),
        };
        let inside = |breaks: bool| self.words_in(at, breaks);
        match name {
            "br" => words.line(),
            "b" | "strong" => words.piece(&inside(false), |text| strong(text, "**")),
            "i" | "em" | "cite" | "dfn" | "var" => {
                words.piece(&inside(false), |text| strong(text, "*"));
            }
            "code" | "kbd" | "samp" | "tt" => {
                let text = self.plain(at);
                let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
                words.piece(&text, code_words);
            }
            "a" => {
                let text = inside(false);
                let to = page::join(self.address, node.attribute("href")).filter(|to| {
                    !node.attribute("href").starts_with('#') && page::host(to).is_some()
                });
                match to {
                    // A link in a link is not one.
                    Some(to) if !text.contains("](") => {
                        // Two buttons side by side, with a space only as they are drawn.
                        words.space |= words.linked;
                        words.piece(&text, |text| {
                            format!("[{text}]({})", link::destination(&to))
                        });
                        words.linked = true;
                    }
                    _ => words.piece(&text, str::to_owned),
                }
            }
            "q" => words.piece(&inside(false), |text| format!("“{text}”")),
            _ => {
                for child in self.children(at) {
                    self.inline(child, words);
                }
                if is_block(name) {
                    words.space();
                }
            }
        }
    }
}

pub(crate) fn indented(text: &str, by: usize) -> String {
    let space = " ".repeat(by);
    let mut lines = text.split('\n');
    let mut out = lines.next().unwrap_or_default().to_owned();
    for line in lines {
        out.push('\n');
        if !line.is_empty() {
            out.push_str(&space);
            out.push_str(line);
        }
    }
    out
}

/// `text` between marks. Markdown does not see the marks when there is punctuation just
/// inside them, so that is left outside.
fn strong(text: &str, mark: &str) -> String {
    let outside = |c: char| {
        matches!(
            c,
            '.' | ','
                | ':'
                | ';'
                | '!'
                | '?'
                | '“'
                | '”'
                | '‘'
                | '’'
                | '…'
                | '—'
                | '–'
                | '"'
                | '\''
        )
    };
    let start = text.len() - text.trim_start_matches(outside).len();
    let end = text.trim_end_matches(outside).len();
    // Marks inside marks end where they should not.
    let marked = text
        .match_indices('*')
        .any(|(at, _)| !text[..at].ends_with('\\'));
    if start >= end || marked {
        return text.to_owned();
    }
    // A backslash belongs to what is after it.
    let end = if text[..end].ends_with('\\') {
        text.len()
    } else {
        end
    };
    format!(
        "{}{mark}{}{mark}{}",
        &text[..start],
        &text[start..end],
        &text[end..]
    )
}

pub(crate) fn code_words(text: &str) -> String {
    let longest = text
        .split(|c| c != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    let fence = "`".repeat(longest + 1);
    let gap = if longest > 0 { " " } else { "" };
    format!("{fence}{gap}{text}{gap}{fence}")
}

/// A run of words being put together, with one space between them.
#[derive(Default)]
struct Inline {
    written: String,
    space: bool,
    /// The last thing written was a link.
    linked: bool,
}

impl Inline {
    fn space(&mut self) {
        self.space = true;
    }

    fn line(&mut self) {
        let words = self.written.trim_end().len();
        let breaks = self.written[words..].matches('\n').count();
        self.written.truncate(words);
        self.written
            .push_str(if breaks > 0 { "\n\n" } else { "\n" });
        self.space = false;
    }

    fn put(&mut self, text: &str) {
        if self.space && !self.written.is_empty() && !self.written.ends_with('\n') {
            self.written.push(' ');
        }
        self.space = false;
        self.linked = false;
        self.written.push_str(text);
    }

    fn text(&mut self, text: &str) {
        self.space |= text.starts_with(char::is_whitespace);
        for (at, word) in text.split_whitespace().enumerate() {
            self.space |= at > 0;
            self.put(&escaped(word));
        }
        self.space |= text.ends_with(char::is_whitespace);
    }

    /// Words that are already markdown, put in as `marked` writes them. A space at either
    /// end stays outside the marks.
    fn piece(&mut self, words: &str, marked: impl Fn(&str) -> String) {
        let trimmed = words.trim();
        if trimmed.is_empty() {
            self.space |= !words.is_empty();
            return;
        }
        self.space |= words.starts_with(' ');
        self.put(&marked(trimmed));
        self.space |= words.ends_with(' ');
    }

    /// The run, with its own line breaks or on one line, and nothing at the start of a line
    /// that would make a list of it. A space at an end is kept as one for [`Self::piece`]
    /// when it is all on one line.
    fn finished(self, breaks: bool) -> String {
        let lines = || {
            self.written
                .split('\n')
                .map(str::trim)
                .filter(|line| !line.is_empty())
        };
        if breaks {
            // Two breaks are a new paragraph.
            let mut text = String::new();
            for part in self.written.trim().split("\n\n") {
                let lines: Vec<String> = part
                    .split('\n')
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .map(not_a_mark)
                    .collect();
                if !text.is_empty() && !lines.is_empty() {
                    text.push_str("\n\n");
                }
                text.push_str(&lines.join("\n"));
            }
            return text;
        }
        let mut line = lines().collect::<Vec<_>>().join(" ");
        if self.space && !line.is_empty() {
            line.push(' ');
        }
        line
    }
}

pub(crate) fn escaped(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    for c in word.chars() {
        if matches!(
            c,
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '#' | '|' | '~' | '$' | '&' | '='
        ) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// A line that begins as an item of a list does, or a rule, with its mark escaped.
pub(crate) fn not_a_mark(line: &str) -> String {
    if line.starts_with(['-', '+']) {
        return format!("\\{line}");
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0 && line[digits..].starts_with(['.', ')']) {
        return format!("{}\\{}", &line[..digits], &line[digits..]);
    }
    line.to_owned()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    const LONG: &str = "The first thing to know about a long line is that the eye loses its \
        place on the way back, and the second is that nobody notices why they stopped reading. ";

    fn text(body: &str) -> String {
        let page = format!(
            "<!doctype html><html><head><title>Lines | A site</title></head><body>{body}</body></html>"
        );
        read(page.as_bytes(), "https://example.com/a/b.html")
            .map(|article| article.text)
            .unwrap_or_default()
    }

    #[test]
    fn the_text_is_found_among_the_rest() {
        let found = text(&format!(
            "<header><h2>A site</h2></header><nav><a href=/>Home</a></nav>
             <div class=\"wrap has-sidebar\"><div id=main>
             <h1>Lines</h1><p>{LONG}<p>{LONG}
             <div class=\"share-buttons\">Share this with everybody you know, on every site there is</div>
             <h2>Why</h2><p>{LONG}</div>
             <ul><li><a href=#why>Why</a><li><a href=#how>How</a></ul><div class=sidebar><p>Buy the book today, it is a very good book about lines</p></div></div>
             <script>document.write('<p>no</p>')</script><footer>Copyright</footer>"
        ));
        let long = LONG.split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(found, format!("{long}\n\n{long}\n\n## Why\n\n{long}"));
    }

    #[test]
    fn an_introduction_beside_the_text_is_part_of_it() {
        let found = text(&format!(
            "<div><section><p>Soft\u{ad}ly, {LONG}{LONG}</section><section>{}</section></div>",
            format!("<p>{LONG}").repeat(20)
        ));
        assert!(found.starts_with("Softly, The first"), "{found}");
        assert_eq!(found.matches("\n\n").count(), 20);
    }

    #[test]
    fn what_markdown_has_marks_for_is_kept() {
        let found = text(&format!(
            "<article><p>{LONG}{LONG}</p>
             <p>An <em>odd</em> <b>bold:</b> word, <code>a `b`</code> and <a href='../c?x=1#d'>a
             link</a>, <a href='javascript:alert(1)'>not one</a>, <a href=#top>nor this</a>.<br>- next<br><br>Then</p>
             <ul><li>One<li>Two<ul><li>Inside</ul></ul><ol start=3><li><p>Three</p><p>More</p></ol>
             <blockquote><p>Said</p><p>Again</p></blockquote>
             <pre><code class='language-rust'>fn main() {{\n    a &lt; b;\n}}\n</code></pre>
             <table><tr><th>A</th><th>B|C</th></tr><tr><td>1</td><td><b>2</b></td></tr></table>
             <figure><img src=x.png onerror=alert(1) alt=Picture><figcaption>A caption</figcaption></figure></article>"
        ));
        let (_, rest) = found.split_once("\n\n").unwrap();
        assert_eq!(
            rest,
            "An *odd* **bold**: word, `` a `b` `` and [a link](https://example.com/c?x=1#d), \
             not one, nor this.\n\\- next\n\nThen\n\n\
             - One\n- Two\n  - Inside\n\n\
             3. Three\n\n   More\n\n\
             > Said\n>\n> Again\n\n\
             ```rust\nfn main() {\n    a < b;\n}\n```\n\n\
             | A | B\\|C |\n| --- | --- |\n| 1 | **2** |\n\n\
             *A caption*"
        );
    }

    #[test]
    fn a_page_cannot_write_markdown_of_its_own() {
        let found = text(&format!(
            "<p>{LONG}{LONG}</p><p># Not a heading</p><p>#tag [[Wiki]] ![x](https://a.example/p.png)
             &lt;script&gt; $x$ ~~no~~ 1. &amp;amp; ==y==</p><p>1. Not a list</p><p>---</p>
             <pre>```\nend</pre><pre class=language-mermaid>graph TD</pre>"
        ));
        let events: Vec<_> =
            pulldown_cmark::Parser::new_ext(&found, pulldown_cmark::Options::all())
                .filter(|event| {
                    use pulldown_cmark::{Event, Tag};
                    match event {
                        Event::Start(Tag::Paragraph | Tag::CodeBlock(_)) => false,
                        Event::Start(_) | Event::Html(_) | Event::InlineHtml(_) | Event::Rule => {
                            true
                        }
                        _ => false,
                    }
                })
                .collect();
        assert!(events.is_empty(), "{events:?}\n{found}");
        assert!(found.contains("````\n```\nend\n````"), "{found}");
        assert!(found.contains("```\ngraph TD\n```"), "{found}");
        assert!(found.contains("\\#tag"), "{found}");
    }

    #[test]
    fn a_page_with_no_text_has_none() {
        for body in [
            "<div id=root></div><script>start()</script>",
            "<p>Please turn on JavaScript.</p>",
            &"<li><a href=/a>A link in a very long menu of links</a>".repeat(40),
        ] {
            assert_eq!(text(body), "", "{body}");
        }
        assert_eq!(read(b"%PDF-1.7", "https://example.com/a.pdf"), None);
    }

    #[test]
    fn a_bad_page_does_no_harm() {
        let deep = "<div>".repeat(50_000);
        let _ = text(&format!("{deep}<p>{LONG}{LONG}"));
        let quotes = "<blockquote><ul><li>".repeat(5_000);
        let _ = text(&format!("{quotes}<p>{LONG}{LONG}"));
        let _ = text(&"<".repeat(100_000));
        let _ = text(&"</p><b".repeat(50_000));
        let _ = text(&"<script>".repeat(20_000));
        let _ = text(&format!(
            "<table>{}",
            "<tr><td colspan=99999999>a".repeat(2_000)
        ));
        assert!(text(&format!("<p>{LONG}{LONG}<b>open")).ends_with("**open**"));
    }

    #[test]
    fn a_passage_is_found_whatever_the_space_in_it() {
        let text = "One  thing.\nÉcole and\n\nanother thing.";
        let places = Places::new(text);
        let found = |passage: &str| places.find(passage).map(|at| &text[at]);
        assert_eq!(found("École and another"), Some("École and\n\nanother"));
        assert_eq!(found(" One thing. "), Some("One  thing."));
        assert_eq!(found("one thing"), None);
        assert_eq!(found(" "), None);
    }

    #[test]
    fn some_addresses_are_not_asked() {
        assert_eq!(may_be_read("https://example.com/a"), Ok(()));
        for private in [
            "http://192.168.1.4/",
            "http://localhost:3000/",
            "https://example.com/?token=abc",
        ] {
            assert_eq!(may_be_read(private), Err(Why::NotAsked), "{private}");
        }
        assert_eq!(may_be_read("https://youtu.be/jNQXAC9IVRw"), Err(Why::Video));
    }
}
