//! The colours of a code block in a terminal: the grammars the app reads code with, and
//! the same four of the theme's colours (the design document, section 7.24). An `html`
//! block is coloured as the app's source view colours HTML.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use russmd_core::markdown::colour::{Colour, html_colours};
use tree_sitter::{Language, Parser, Query, QueryCursor, StreamingIterator};

thread_local! {
    /// Each language's rules, made the first time a block is written in it.
    static QUERIES: RefCell<HashMap<&'static str, Option<Rc<Query>>>> = RefCell::default();
}

/// The coloured stretches of `code`, written in `language`, in order and none
/// overlapping. A language that is not known has none.
pub fn code(language: &str, code: &str) -> Vec<(Range<usize>, Colour)> {
    let language = language.to_ascii_lowercase();
    if matches!(language.as_str(), "html" | "htm" | "xml" | "svg") {
        return html_colours(code);
    }
    let Some((name, grammar, rules)) = grammar(&language) else {
        return Vec::new();
    };
    let query = QUERIES.with_borrow_mut(|queries| {
        queries
            .entry(name)
            .or_insert_with(|| Query::new(&grammar, &rules.concat()).ok().map(Rc::new))
            .clone()
    });
    let mut parser = Parser::new();
    let (Some(query), Ok(())) = (query, parser.set_language(&grammar)) else {
        return Vec::new();
    };
    let Some(tree) = parser.parse(code, None) else {
        return Vec::new();
    };

    let mut paint = vec![None; code.len()];
    let mut cursor = QueryCursor::new();
    let mut captures = cursor.captures(&query, tree.root_node(), code.as_bytes());
    while let Some((found, index)) = captures.next() {
        let Some(capture) = found.captures().get(*index) else {
            continue;
        };
        let Some(colour) = query
            .capture_names()
            .get(capture.index as usize)
            .and_then(|name| named(name))
        else {
            continue;
        };
        if let Some(bytes) = paint.get_mut(capture.node.byte_range()) {
            bytes.fill(Some(colour));
        }
    }

    let mut runs: Vec<(Range<usize>, Colour)> = Vec::new();
    for (at, colour) in paint.iter().enumerate() {
        let Some(colour) = *colour else { continue };
        match runs.last_mut() {
            Some((range, last)) if range.end == at && *last == colour => range.end += 1,
            _ => runs.push((at..at + 1, colour)),
        }
    }
    runs
}

/// The colour a rule's name asks for: the four the app colours code in, and no other.
fn named(name: &str) -> Option<Colour> {
    match name.split('.').next()? {
        "keyword" => Some(Colour::Keyword),
        "function" | "constructor" => Some(Colour::Function),
        "type" | "enum" => Some(Colour::Type),
        "string" => Some(Colour::String),
        _ => None,
    }
}

/// A language's name, its grammar and the rules that say what is what in it.
fn grammar(language: &str) -> Option<(&'static str, Language, Vec<&'static str>)> {
    let (name, grammar, rules) = match language {
        "bash" | "sh" | "shell" | "zsh" => (
            "bash",
            tree_sitter_bash::LANGUAGE,
            vec![tree_sitter_bash::HIGHLIGHT_QUERY],
        ),
        "css" => (
            "css",
            tree_sitter_css::LANGUAGE,
            vec![tree_sitter_css::HIGHLIGHTS_QUERY],
        ),
        "go" | "golang" => (
            "go",
            tree_sitter_go::LANGUAGE,
            vec![tree_sitter_go::HIGHLIGHTS_QUERY],
        ),
        "javascript" | "js" | "jsx" | "mjs" | "cjs" => (
            "javascript",
            tree_sitter_javascript::LANGUAGE,
            vec![tree_sitter_javascript::HIGHLIGHT_QUERY],
        ),
        "json" | "jsonc" => (
            "json",
            tree_sitter_json::LANGUAGE,
            vec![tree_sitter_json::HIGHLIGHTS_QUERY],
        ),
        "python" | "py" => (
            "python",
            tree_sitter_python::LANGUAGE,
            vec![tree_sitter_python::HIGHLIGHTS_QUERY],
        ),
        "rust" | "rs" => (
            "rust",
            tree_sitter_rust::LANGUAGE,
            vec![tree_sitter_rust::HIGHLIGHTS_QUERY],
        ),
        "sql" => (
            "sql",
            tree_sitter_sequel::LANGUAGE,
            vec![tree_sitter_sequel::HIGHLIGHTS_QUERY],
        ),
        "swift" => (
            "swift",
            tree_sitter_swift::LANGUAGE,
            vec![tree_sitter_swift::HIGHLIGHTS_QUERY],
        ),
        "toml" => (
            "toml",
            tree_sitter_toml_ng::LANGUAGE,
            vec![tree_sitter_toml_ng::HIGHLIGHTS_QUERY],
        ),
        // TypeScript's rules say only what it adds to JavaScript's.
        "typescript" | "ts" => (
            "typescript",
            tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
            vec![
                tree_sitter_javascript::HIGHLIGHT_QUERY,
                "\n",
                tree_sitter_typescript::HIGHLIGHTS_QUERY,
            ],
        ),
        "yaml" | "yml" => (
            "yaml",
            tree_sitter_yaml::LANGUAGE,
            vec![tree_sitter_yaml::HIGHLIGHTS_QUERY],
        ),
        _ => return None,
    };
    Some((name, grammar.into(), rules))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_is_read() {
        for (language, text, word) in [
            ("bash", "echo \"hi\"", "\"hi\""),
            ("css", "a { content: \"hi\"; }", "\"hi\""),
            ("go", "func main() {}", "func"),
            ("js", "function f() {}", "function"),
            ("json", "{\"a\": \"hi\"}", "\"hi\""),
            ("py", "def f(): pass", "def"),
            ("Rust", "fn main() {}", "fn"),
            ("sql", "SELECT 'hi';", "'hi'"),
            ("swift", "let a = \"hi\"", "let"),
            ("toml", "a = \"hi\"", "\"hi\""),
            ("ts", "const a: string = \"hi\";", "const"),
            ("yaml", "a: \"hi\"", "\"hi\""),
            ("html", "<p class=\"a\">", "p"),
        ] {
            let found = code(language, text);
            assert!(
                found.iter().any(|(range, _)| &text[range.clone()] == word),
                "{language}: {found:?}"
            );
        }
    }

    #[test]
    fn what_is_not_known_is_left() {
        assert!(code("", "fn main()").is_empty());
        assert!(code("cobol", "MOVE A TO B").is_empty());
    }
}
