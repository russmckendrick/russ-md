//! The file itself: a zip of the parts that Word looks for, and what is the same in every
//! one of them. `walk` writes the part that is the note.

use std::fmt::Write as _;
use std::io::{Cursor, Write as _};

use jiff::Timestamp;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::Palette;
use crate::lang;

/// How far each level of a list is set in from the one before, in twentieths of a point.
pub(super) const STEP: i32 = 440;
/// How many levels a list can have in Word.
pub(super) const LEVELS: usize = 9;

/// The list that every bulleted one is part of. The numbered ones follow it, each with a
/// number of its own so that it begins where the note says.
pub(super) const BULLETS: usize = 1;

const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
const RELATIONS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const WORDS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
/// What the parts with text in them say they are written with.
const SPACES: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
     xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
     xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" \
     xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" \
     xmlns:w14=\"http://schemas.microsoft.com/office/word/2010/wordml\" mc:Ignorable=\"w14\"";

/// What a part refers to outside itself: the pictures it shows and where its links go.
#[derive(Default)]
pub(super) struct Relations(Vec<(&'static str, String, bool)>);

impl Relations {
    /// What Word looks for beside the note.
    pub(super) fn of_the_note() -> Relations {
        let parts = [
            ("styles", "styles.xml"),
            ("numbering", "numbering.xml"),
            ("settings", "settings.xml"),
            ("fontTable", "fontTable.xml"),
            ("footnotes", "footnotes.xml"),
        ];
        let parts = parts.map(|(kind, part)| (kind, part.to_owned(), false));
        Relations(parts.to_vec())
    }

    /// The name by which the text refers to `target`.
    pub(super) fn add(&mut self, kind: &'static str, target: &str, is_outside: bool) -> String {
        let known = self
            .0
            .iter()
            .position(|(is, to, _)| *is == kind && to == target);
        let at = known.unwrap_or_else(|| {
            self.0.push((kind, target.to_owned(), is_outside));
            self.0.len() - 1
        });
        format!("rId{}", at + 1)
    }

    fn written(&self) -> String {
        let mut out = format!(
            "{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">"
        );
        for (at, (kind, target, is_outside)) in self.0.iter().enumerate() {
            let mode = if *is_outside {
                " TargetMode=\"External\""
            } else {
                ""
            };
            let _ = write!(
                out,
                "<Relationship Id=\"rId{}\" Type=\"{RELATIONS}/{kind}\" Target=\"{}\"{mode}/>",
                at + 1,
                escape(target)
            );
        }
        out + "</Relationships>"
    }
}

/// A picture that goes in the file.
pub(super) struct Media {
    pub(super) name: String,
    pub(super) bytes: Vec<u8>,
}

/// A numbered list: how deep it is, and what it begins with.
pub(super) struct Numbered {
    pub(super) level: usize,
    pub(super) start: u32,
}

/// Everything that is not the same in every file.
pub(super) struct Contents {
    pub(super) body: String,
    pub(super) notes: String,
    pub(super) relations: Relations,
    pub(super) note_relations: Relations,
    pub(super) media: Vec<Media>,
    pub(super) numbered: Vec<Numbered>,
}

/// Text as it is written between tags or in an attribute. What XML has no way to say is left
/// out: one such character and Word says that the file is damaged.
pub(super) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\u{fffe}' | '\u{ffff}' => {}
            c if c.is_control() && !matches!(c, '\t' | '\n') => {}
            c => out.push(c),
        }
    }
    out
}

/// The whole file. `paper` is the width and the height of the page and `margin` what is
/// clear at each edge of it, in twentieths of a point.
pub(super) fn pack(
    contents: &Contents,
    palette: &Palette,
    title: &str,
    made: Timestamp,
    (wide, high): (i32, i32),
    margin: i32,
) -> std::io::Result<Vec<u8>> {
    let body = format!(
        "{HEAD}<w:document {SPACES}><w:body>{}<w:sectPr><w:pgSz w:w=\"{wide}\" w:h=\"{high}\"/>\
         <w:pgMar w:top=\"{margin}\" w:right=\"{margin}\" w:bottom=\"{margin}\" w:left=\"{margin}\" \
         w:header=\"708\" w:footer=\"708\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>",
        contents.body
    );
    // The line over the footnotes of a page is a note itself, and so is the one over what
    // goes on from the page before.
    let rule = |id: i32, kind: &str, mark: &str| {
        format!(
            "<w:footnote w:type=\"{kind}\" w:id=\"{id}\"><w:p><w:pPr><w:spacing w:after=\"0\" \
             w:line=\"240\" w:lineRule=\"auto\"/></w:pPr><w:r><w:{mark}/></w:r></w:p></w:footnote>"
        )
    };
    let notes = format!(
        "{HEAD}<w:footnotes {SPACES}>{}{}{}</w:footnotes>",
        rule(-1, "separator", "separator"),
        rule(0, "continuationSeparator", "continuationSeparator"),
        contents.notes
    );
    let made = made.strftime("%Y-%m-%dT%H:%M:%SZ");
    let about = format!(
        "{HEAD}<cp:coreProperties \
         xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" \
         xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:dcterms=\"http://purl.org/dc/terms/\" \
         xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"><dc:title>{}</dc:title>\
         <dcterms:created xsi:type=\"dcterms:W3CDTF\">{made}</dcterms:created>\
         <dcterms:modified xsi:type=\"dcterms:W3CDTF\">{made}</dcterms:modified></cp:coreProperties>",
        escape(title)
    );

    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let small = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    // A picture is as small as it gets.
    let as_it_is = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let parts = [
        ("[Content_Types].xml", KINDS.to_owned()),
        ("_rels/.rels", PARTS.to_owned()),
        ("docProps/core.xml", about),
        (
            "docProps/app.xml",
            format!(
                "{HEAD}<Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/extended-properties\">\
                 <Application>{}</Application></Properties>",
                crate::APP_NAME
            ),
        ),
        ("word/document.xml", body),
        ("word/_rels/document.xml.rels", contents.relations.written()),
        ("word/footnotes.xml", notes),
        (
            "word/_rels/footnotes.xml.rels",
            contents.note_relations.written(),
        ),
        ("word/styles.xml", styles(palette)),
        ("word/numbering.xml", numbering(&contents.numbered, palette)),
        ("word/settings.xml", SETTINGS.to_owned()),
        ("word/fontTable.xml", FONTS.to_owned()),
    ];
    for (name, text) in parts {
        zip.start_file(name, small)?;
        zip.write_all(text.as_bytes())?;
    }
    for media in &contents.media {
        zip.start_file(format!("word/media/{}", media.name), as_it_is)?;
        zip.write_all(&media.bytes)?;
    }
    Ok(zip.finish()?.into_inner())
}

fn styles(palette: &Palette) -> String {
    let mut styles = include_str!("styles.xml").to_owned();
    let colours = [
        ("{fg}", palette.fg),
        ("{muted}", palette.muted),
        ("{secondary}", palette.secondary),
        ("{accent}", palette.accent),
        ("{line}", palette.line),
        ("{tint}", palette.tint),
        ("{code}", palette.code),
    ];
    for (name, colour) in colours {
        styles = styles.replace(name, &super::hex(colour));
    }
    styles
        .replace("{table-text}", &escape(lang::exporting::table_text()))
        .replace("{note-table}", &escape(lang::exporting::note_table()))
}

/// The marks and the numbers of lists. Each numbered list is described by itself, with the
/// number it begins at. Word can also be told that one list begins another again, but not
/// everything that opens its files takes notice.
fn numbering(numbered: &[Numbered], palette: &Palette) -> String {
    let muted = super::hex(palette.muted);
    let list = |at: usize, kind: &str, level_of: &dyn Fn(usize) -> (String, u32)| -> String {
        let levels: String = (0..LEVELS)
            .map(|level| {
                let (mark, start) = level_of(level);
                format!(
                    "<w:lvl w:ilvl=\"{level}\"><w:start w:val=\"{start}\"/><w:numFmt \
                     w:val=\"{kind}\"/><w:lvlText w:val=\"{mark}\"/><w:lvlJc w:val=\"left\"/>\
                     <w:pPr><w:ind w:left=\"{}\" w:hanging=\"{STEP}\"/></w:pPr><w:rPr><w:rFonts \
                     w:ascii=\"Arial\" w:hAnsi=\"Arial\" w:cs=\"Arial\" w:hint=\"default\"/>\
                     <w:color w:val=\"{muted}\"/></w:rPr></w:lvl>",
                    STEP * (level as i32 + 1)
                )
            })
            .collect();
        format!(
            "<w:abstractNum w:abstractNumId=\"{at}\"><w:multiLevelType w:val=\"multilevel\"/>\
             {levels}</w:abstractNum>"
        )
    };
    let bullets = list(0, "bullet", &|level| {
        (
            ["\u{2022}", "\u{25e6}", "\u{25aa}"][level % 3].to_owned(),
            1,
        )
    });
    let mut out = format!("{HEAD}<w:numbering xmlns:w=\"{WORDS}\">{bullets}");
    for (at, numbers) in numbered.iter().enumerate() {
        out.push_str(&list(at + 1, "decimal", &|level| {
            let is_its_own = level == numbers.level;
            (
                format!("%{}.", level + 1),
                if is_its_own { numbers.start } else { 1 },
            )
        }));
    }
    for at in 0..=numbered.len() {
        let _ = write!(
            out,
            "<w:num w:numId=\"{}\"><w:abstractNumId w:val=\"{at}\"/></w:num>",
            BULLETS + at
        );
    }
    out + "</w:numbering>"
}

const KINDS: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
    "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">",
    "<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>",
    "<Default Extension=\"xml\" ContentType=\"application/xml\"/>",
    "<Default Extension=\"png\" ContentType=\"image/png\"/>",
    "<Default Extension=\"jpeg\" ContentType=\"image/jpeg\"/>",
    "<Default Extension=\"gif\" ContentType=\"image/gif\"/>",
    "<Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>",
    "<Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>",
    "<Override PartName=\"/word/numbering.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml\"/>",
    "<Override PartName=\"/word/settings.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml\"/>",
    "<Override PartName=\"/word/fontTable.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.fontTable+xml\"/>",
    "<Override PartName=\"/word/footnotes.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml\"/>",
    "<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/>",
    "<Override PartName=\"/docProps/app.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.extended-properties+xml\"/>",
    "</Types>"
);

const PARTS: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
    "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    "<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>",
    "<Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/>",
    "<Relationship Id=\"rId3\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties\" Target=\"docProps/app.xml\"/>",
    "</Relationships>"
);

/// That it is a document of today's Word: without this it is opened in compatibility mode.
const SETTINGS: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
    "<w:settings xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">",
    "<w:defaultTabStop w:val=\"720\"/><w:characterSpacingControl w:val=\"doNotCompress\"/>",
    "<w:footnotePr><w:footnote w:id=\"-1\"/><w:footnote w:id=\"0\"/></w:footnotePr>",
    "<w:compat><w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"15\"/></w:compat>",
    "</w:settings>"
);

/// The fonts of the text. Menlo comes with macOS alone, so what Windows has is named too.
const FONTS: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
    "<w:fonts xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">",
    "<w:font w:name=\"Arial\"><w:family w:val=\"swiss\"/><w:pitch w:val=\"variable\"/></w:font>",
    "<w:font w:name=\"Georgia\"><w:family w:val=\"roman\"/><w:pitch w:val=\"variable\"/></w:font>",
    "<w:font w:name=\"Menlo\"><w:altName w:val=\"Consolas\"/><w:family w:val=\"modern\"/><w:pitch w:val=\"fixed\"/></w:font>",
    "</w:fonts>"
);
