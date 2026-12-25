//! Render the site's guide at build time without starting the app.
#[path = "../src/code_tokens.rs"]
mod code_tokens;

use russmd_core::embed::Embeds;
use russmd_core::export;
use russmd_core::theme::{Accent, ThemeTokens};
use std::{collections::BTreeMap, io, path::Path};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let notes: BTreeMap<String, String> = serde_json::from_reader(io::stdin())?;
    let highlighter = code_tokens::KitHighlighter::new().ok_or("Cannot load code colours")?;
    let mut pages = BTreeMap::new();
    for (name, tokens) in [
        ("light", ThemeTokens::paper_light(Accent::InkBlue)),
        ("dark", ThemeTokens::paper_dark(Accent::InkBlue)),
    ] {
        let mut rendered = BTreeMap::new();
        for (file, note) in &notes {
            let page = export::html(
                note,
                &export::Options {
                    tokens: &tokens,
                    root: Path::new("docs/guide"),
                    rel: Path::new(file),
                    title: file,
                    changed: None,
                    highlighter: &highlighter,
                    embeds: Embeds::default(),
                    previews: &export::Plain,
                    on_paper: false,
                },
            );
            if page.failed_diagrams > 0 || !page.missing_images.is_empty() {
                return Err(format!("Cannot render a diagram or image in {file}").into());
            }
            rendered.insert(file, page.html);
        }
        pages.insert(name, rendered);
    }
    serde_json::to_writer(io::stdout(), &pages)?;
    Ok(())
}
