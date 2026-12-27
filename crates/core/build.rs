//! Makes `src/lang.rs`'s functions from `lang/en-GB.toml`, one for each text in it, so that a
//! text that is not there, or is given the wrong things to put in it, does not compile.

use std::collections::BTreeSet;
use std::error::Error;
use std::fmt::Write as _;
use std::path::Path;
use std::{env, fs};

const FILE: &str = "lang/en-GB.toml";

/// What Rust will not have as the name of a function or a module.
const KEYWORDS: [&str; 51] = [
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "gen", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut",
    "pub", "ref", "return", "self", "static", "struct", "super", "trait", "true", "type", "unsafe",
    "use", "where", "while", "yield", "abstract", "become", "box", "do", "final", "macro",
    "override", "priv", "try", "typeof", "unsized", "virtual",
];

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed={FILE}");
    println!("cargo::rerun-if-changed=build.rs");
    let file: toml::Table = fs::read_to_string(FILE)
        .map_err(|error| format!("{FILE} could not be read: {error}"))?
        .parse()
        .map_err(|error| format!("{FILE} is not TOML that can be read: {error}"))?;
    let mut code = String::new();
    for (section, texts) in &file {
        let texts = texts
            .as_table()
            .ok_or_else(|| format!("{FILE}: “{section}” is not in a section"))?;
        writeln!(
            code,
            "/// `[{section}]`\npub mod {} {{",
            name(section, section)?
        )?;
        for (key, text) in texts {
            let at = format!("{section}.{key}");
            let function = name(key, &at)?;
            match text {
                toml::Value::String(text) => one(&mut code, &function, text, &at)?,
                toml::Value::Table(forms) => counted(&mut code, &function, forms, &at)?,
                _ => return Err(format!("{FILE}: {at} is not a text").into()),
            }
        }
        code.push_str("}\n");
    }
    fs::write(Path::new(&env::var("OUT_DIR")?).join("lang.rs"), code)?;
    Ok(())
}

/// `new-note` as `new_note`.
fn name(key: &str, at: &str) -> Result<String, String> {
    let fits = key.starts_with(|first: char| first.is_ascii_lowercase())
        && key
            .chars()
            .all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '-');
    let name = key.replace('-', "_");
    if !fits || KEYWORDS.contains(&name.as_str()) {
        return Err(format!(
            "{FILE}: “{at}” has to be small letters, digits and hyphens, and not a word of Rust's"
        ));
    }
    Ok(name)
}

/// The names in braces, in the order of the alphabet, so that a text can be reworded without
/// what is given to it changing places. `{{` and `}}` are braces.
fn holes(text: &str, at: &str) -> Result<BTreeSet<String>, String> {
    let mut found = BTreeSet::new();
    let bare = text.replace("{{", "").replace("}}", "");
    let mut rest = bare.as_str();
    while let Some(open) = rest.find(['{', '}']) {
        let hole = rest[open..]
            .strip_prefix('{')
            .and_then(|inside| inside.split_once('}'));
        let Some((hole, after)) = hole else {
            return Err(format!("{FILE}: {at} has a brace with no other half"));
        };
        let fits = hole.starts_with(|first: char| first.is_ascii_lowercase())
            && hole.chars().all(|letter| {
                letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '_'
            });
        if !fits || KEYWORDS.contains(&hole) {
            return Err(format!(
                "{FILE}: “{{{hole}}}” in {at} has to be a name in small letters"
            ));
        }
        found.insert(hole.to_owned());
        rest = after;
    }
    Ok(found)
}

/// Said in the documentation of the function, so that an editor shows the text at its use.
fn about(text: &str) -> String {
    text.lines()
        .map(|line| format!("    /// {}\n", line.replace('`', "'")))
        .collect()
}

fn one(code: &mut String, function: &str, text: &str, at: &str) -> Result<(), Box<dyn Error>> {
    let holes = holes(text, at)?;
    code.push_str(&about(text));
    if holes.is_empty() {
        let text = text.replace("{{", "{").replace("}}", "}");
        writeln!(
            code,
            "    pub const fn {function}() -> &'static str {{ {text:?} }}"
        )?;
    } else {
        let given: Vec<String> = holes
            .iter()
            .map(|hole| format!("{hole}: impl std::fmt::Display"))
            .collect();
        writeln!(
            code,
            "    pub fn {function}({}) -> String {{ format!({text:?}) }}",
            given.join(", ")
        )?;
    }
    Ok(())
}

/// A text that goes by a number: `{ one = "1 note", other = "{count} notes" }`.
fn counted(
    code: &mut String,
    function: &str,
    forms: &toml::Table,
    at: &str,
) -> Result<(), Box<dyn Error>> {
    let form = |which: &str| {
        forms
            .get(which)
            .and_then(toml::Value::as_str)
            .ok_or_else(|| format!("{FILE}: {at} has no “{which}”"))
    };
    let (single, many) = (form("one")?, form("other")?);
    if let Some(odd) = forms.keys().find(|key| *key != "one" && *key != "other") {
        return Err(format!("{FILE}: {at} has “{odd}”, and only one and other are known").into());
    }
    let mut holes = holes(many, at)?;
    holes.extend(self::holes(single, at)?);
    holes.remove("count");
    let given: String = holes
        .iter()
        .map(|hole| format!(", {hole}: impl std::fmt::Display"))
        .collect();
    // One that says nothing of what is given has nothing to put together.
    let made = |text: &str| -> Result<String, String> {
        Ok(if self::holes(text, at)?.is_empty() {
            format!(
                "{:?}.to_owned()",
                text.replace("{{", "{").replace("}}", "}")
            )
        } else {
            format!("format!({text:?})")
        })
    };
    code.push_str(&about(many));
    writeln!(
        code,
        "    pub fn {function}(count: usize{given}) -> String {{ \
         if count == 1 {{ {} }} else {{ {} }} }}",
        made(single)?,
        made(many)?
    )?;
    Ok(())
}
