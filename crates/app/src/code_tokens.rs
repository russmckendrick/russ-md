//! Which words of a code block an export colours, and as what (the design document,
//! sections 7.6 and 11).
//!
//! `core::export` writes the page and knows nothing of Tree-sitter; the grammars are
//! GPUI Kit's and live in the app. This is the bridge: the same highlighter the read
//! view uses reads the code, and each stretch it would colour is named as one of the
//! theme's four syntax colours. The page then colours them from its own style sheet, so
//! exported code looks as it does in the app.

use std::ops::Range;
use std::sync::Arc;

use gpui_kit::Hsla;
use gpui_kit::component::Rope;
use gpui_kit::component::highlighter::{HighlightTheme, SyntaxHighlighter};
use russmd_core::colour::Rgb;
use russmd_core::export::{Highlighter, Token};
use russmd_core::theme::{Accent, Appearance, ThemeTokens};

/// The colours of highlighted code in the read view: the theme's four syntax colours, and
/// nothing else, so that everything the four do not name stays in the text colour (the
/// design document, section 7.6).
///
/// GPUI Kit's highlight theme cannot be built field by field from outside the Kit, so it
/// is read from the same JSON a theme file would hold.
pub fn syntax_colours(theme: &ThemeTokens) -> Option<Arc<HighlightTheme>> {
    let colour = |colour: Rgb| serde_json::json!({ "color": colour.to_string() });
    let appearance = match theme.appearance {
        Appearance::Light => "light",
        Appearance::Dark => "dark",
    };
    let syntax = serde_json::json!({
        "name": theme.name,
        "appearance": appearance,
        "style": {
            // What GPUI Kit underlines a misspelt word with in a text area: the capture
            // panel's. The editor's underlines are drawn by the workspace in the same red.
            "error": Accent::Red.colour(theme.appearance).to_string(),
            "syntax": {
                "keyword": colour(theme.keyword),
                "function": colour(theme.function),
                "constructor": colour(theme.function),
                "type": colour(theme.type_),
                "enum": colour(theme.type_),
                "string": colour(theme.string),
                "string.escape": colour(theme.string),
                "string.regex": colour(theme.string),
                "string.special": colour(theme.string),
                "string.special.symbol": colour(theme.string)
            }
        }
    });
    match serde_json::from_value::<HighlightTheme>(syntax) {
        Ok(syntax) => Some(Arc::new(syntax)),
        Err(error) => {
            eprintln!("russmd: the code colours could not be set: {error}");
            None
        }
    }
}

/// GPUI Kit's highlighter, answering in the four kinds an export knows.
pub struct KitHighlighter {
    /// The app's code colours with four stand-in colours, one for each kind, so that
    /// what the highlighter would colour says which kind it is.
    theme: Arc<HighlightTheme>,
    marks: [(Hsla, Token); 4],
}

impl KitHighlighter {
    /// `None` if the code colours cannot be built, which leaves exported code plain.
    pub fn new() -> Option<Self> {
        let mut marked = ThemeTokens::paper_light(Accent::InkBlue);
        marked.keyword = Rgb::hex(0x01_00_00);
        marked.function = Rgb::hex(0x00_01_00);
        marked.type_ = Rgb::hex(0x00_00_01);
        marked.string = Rgb::hex(0x01_01_01);
        let theme = syntax_colours(&marked)?;
        let mark = |name: &str, token: Token| {
            theme
                .style(name)
                .and_then(|style| style.color)
                .map(|colour| (colour, token))
        };
        let marks = [
            mark("keyword", Token::Keyword)?,
            mark("function", Token::Function)?,
            mark("type", Token::Type)?,
            mark("string", Token::String)?,
        ];
        Some(KitHighlighter { theme, marks })
    }
}

impl Highlighter for KitHighlighter {
    fn highlight(&self, language: &str, code: &str) -> Vec<(Range<usize>, Token)> {
        let mut highlighter = SyntaxHighlighter::new(language);
        highlighter.update(None, &Rope::from_str(code), None);
        highlighter
            .styles(&(0..code.len()), &*self.theme)
            .into_iter()
            .filter_map(|(range, style)| {
                let colour = style.color?;
                let (_, token) = self.marks.iter().find(|(mark, _)| *mark == colour)?;
                Some((range, *token))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(language: &str, code: &str) -> Vec<(String, Token)> {
        let highlighter = KitHighlighter::new();
        assert!(highlighter.is_some());
        highlighter
            .map(|highlighter| highlighter.highlight(language, code))
            .unwrap_or_default()
            .into_iter()
            .map(|(range, token)| (code[range].to_owned(), token))
            .collect()
    }

    #[test]
    fn code_is_named_in_the_four_kinds() {
        let found = kinds("rust", "fn main() { let s: String = \"hi\".into(); }");
        assert!(
            found.contains(&("fn".to_owned(), Token::Keyword)),
            "{found:?}"
        );
        assert!(
            found.contains(&("main".to_owned(), Token::Function)),
            "{found:?}"
        );
        assert!(
            found.contains(&("String".to_owned(), Token::Type)),
            "{found:?}"
        );
        assert!(
            found
                .iter()
                .any(|(text, token)| text.contains("hi") && *token == Token::String),
            "{found:?}"
        );
    }

    #[test]
    fn a_language_with_no_grammar_is_left_plain() {
        assert!(kinds("no-such-language", "let x = 1;").is_empty());
    }

    #[test]
    fn it_can_be_used_off_the_main_thread() {
        let found = std::thread::spawn(|| kinds("python", "def f():\n    return \"x\"\n"))
            .join()
            .unwrap_or_default();
        assert!(
            found.contains(&("def".to_owned(), Token::Keyword)),
            "{found:?}"
        );
    }
}
