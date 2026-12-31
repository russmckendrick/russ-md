//! What a Word document has in it, for each thing a note can have. The files themselves were
//! checked against the schemas of the format, and opened (the plan, section 3.40).
#![allow(clippy::unwrap_used)]

use std::io::{Cursor, Read};
use std::path::Path;

use super::*;
use crate::embed::Embeds;
use crate::export::{self, base64};
use crate::images::tests::PNG;
use crate::theme::Accent;

/// Paints every drawing as one small picture, which it says is 200 by 100.
struct Stub;

impl Drawer for Stub {
    fn paint(&self, svg: &str, _: f32, _: u32) -> Option<Painted> {
        assert!(svg.starts_with("<svg xmlns="), "{svg}");
        assert!(svg.ends_with("</svg>") && !svg.contains("currentColor"));
        Some(Painted {
            png: PNG.to_vec(),
            width: 200.,
            height: 100.,
        })
    }
}

struct File {
    bytes: Vec<u8>,
    left_out: LeftOut,
}

impl File {
    fn part(&self, name: &str) -> String {
        let mut zip = zip::ZipArchive::new(Cursor::new(&self.bytes)).unwrap();
        let mut text = String::new();
        zip.by_name(name)
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        text
    }

    fn names(&self) -> Vec<String> {
        let zip = zip::ZipArchive::new(Cursor::new(&self.bytes)).unwrap();
        zip.file_names()
            .map(|name| name.unwrap().into_owned())
            .collect()
    }

    /// The text of the document, between the head of it and the page it is on.
    fn body(&self) -> String {
        let text = self.part("word/document.xml");
        let (_, text) = text.split_once("<w:body>").unwrap();
        text.split_once("<w:sectPr>").unwrap().0.to_owned()
    }
}

fn made_in(root: &Path, note: &str, drawer: &dyn Drawer) -> File {
    let tokens = ThemeTokens::pro_light(Accent::InkBlue);
    let page = export::html(
        note,
        &export::Options {
            tokens: &tokens,
            root,
            rel: Path::new("Note.md"),
            title: "A note",
            changed: None,
            highlighter: &Plain,
            embeds: Embeds::default(),
            previews: &Plain,
            on_paper: true,
        },
    );
    let options = Options {
        tokens: &tokens,
        title: "A <note> & more",
        made: "2026-12-31T10:00:00Z".parse().unwrap(),
        paper: (595., 842.),
        drawer,
    };
    let (bytes, left_out) = document(&page, &options).unwrap();
    File { bytes, left_out }
}

fn made(note: &str) -> File {
    made_in(tempfile::tempdir().unwrap().path(), note, &Stub)
}

fn body(note: &str) -> String {
    made(note).body()
}

/// Each paragraph as its style, `Normal` where it has none, and its words.
fn paragraphs(body: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for piece in body.split("<w:p>").skip(1) {
        let piece = piece.split("</w:p>").next().unwrap();
        let style = piece
            .split_once("<w:pStyle w:val=\"")
            .map_or("Normal", |(_, rest)| rest.split('"').next().unwrap());
        out.push((style.to_owned(), words(piece)));
    }
    out
}

fn words(xml: &str) -> String {
    let mut out = String::new();
    for piece in xml.split('<').skip(1) {
        let (tag, text) = piece.split_once('>').unwrap();
        match tag.split(' ').next().unwrap() {
            "w:t" => out.push_str(text),
            "w:br/" => out.push('\n'),
            "w:tab/" if tag == "w:tab/" => out.push('\t'),
            _ => {}
        }
    }
    out
}

fn said(note: &str) -> Vec<(String, String)> {
    paragraphs(&body(note))
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    let own = |(style, words): &(&str, &str)| ((*style).to_owned(), (*words).to_owned());
    list.iter().map(own).collect()
}

/// Every element that is opened is closed, in order.
fn is_well_formed(xml: &str) {
    let mut open = Vec::new();
    for piece in xml.split('<').skip(1) {
        let (tag, _) = piece.split_once('>').unwrap();
        if tag.starts_with(['?', '!']) || tag.ends_with('/') {
            continue;
        }
        let name = tag.split(' ').next().unwrap();
        match name.strip_prefix('/') {
            Some(name) => assert_eq!(open.pop(), Some(name), "{tag}"),
            None => open.push(name),
        }
    }
    assert!(open.is_empty(), "{open:?}");
}

#[test]
fn a_file_has_every_part_that_word_looks_for() {
    let file = made("# Plan\n\n![a](data:image/png;base64,AAAA)\n\nWords[^1].\n\n[^1]: Note.\n");
    let names = file.names();
    assert_eq!(names[0], "[Content_Types].xml");
    // A folder with an entry of its own is one that Word has refused.
    assert!(names.iter().all(|name| !name.ends_with('/')));
    let kinds = file.part("[Content_Types].xml");
    for name in names.iter().filter(|name| name.ends_with(".xml")).skip(1) {
        assert!(kinds.contains(&format!("PartName=\"/{name}\"")), "{name}");
    }
    for name in names.iter().filter(|name| !name.contains("media/")) {
        is_well_formed(&file.part(name));
    }
    let relations = file.part("word/_rels/document.xml.rels");
    for part in relations.split("Target=\"").skip(1) {
        let part = part.split('"').next().unwrap();
        assert!(names.contains(&format!("word/{part}")), "{part}");
    }
    let about = file.part("docProps/core.xml");
    assert!(about.contains("<dc:title>A &lt;note&gt; &amp; more</dc:title>"));
    assert!(about.contains(">2026-12-31T10:00:00Z</dcterms:created>"));
    // A4, in twentieths of a point.
    let page = file.part("word/document.xml");
    assert!(page.contains("<w:pgSz w:w=\"11900\" w:h=\"16840\"/>"));
    let styles = file.part("word/styles.xml");
    assert!(!styles.contains('{'), "a colour was not filled in");
    // The styles that are used are there.
    for used in page.split("Style w:val=\"").skip(1) {
        let used = used.split('"').next().unwrap();
        assert!(styles.contains(&format!("w:styleId=\"{used}\"")), "{used}");
    }
}

#[test]
fn headings_and_paragraphs_have_words_own_styles() {
    assert_eq!(
        said("# Plan\n\nSome\nwords  here.\\\nA new line.\n\n## Costs\n\n###### Small\n"),
        pairs(&[
            ("Heading1", "Plan"),
            ("Normal", "Some words here.\nA new line."),
            ("Heading2", "Costs"),
            ("Heading6", "Small"),
        ])
    );
}

#[test]
fn text_has_its_marks() {
    let run = |marks: &str, text: &str| {
        format!("<w:r><w:rPr>{marks}</w:rPr><w:t xml:space=\"preserve\">{text}</w:t></w:r>")
    };
    let body = body("**bold** *slant* ~~gone~~ `a < b` ==ink== <u>under</u> x<sup>2</sup>\n");
    for (marks, text) in [
        ("<w:b/><w:bCs/>", "bold"),
        ("<w:i/><w:iCs/>", "slant"),
        ("<w:strike/>", "gone"),
        ("<w:rStyle w:val=\"HTMLCode\"/>", "a &lt; b"),
        ("<w:u w:val=\"single\"/>", "under"),
        ("<w:vertAlign w:val=\"superscript\"/>", "2"),
    ] {
        assert!(body.contains(&run(marks, text)), "{text}: {body}");
    }
    assert!(body.contains("w:fill=\"FFEB85\"/></w:rPr><w:t xml:space=\"preserve\">ink"));
    // What XML cannot say would make the file one that Word does not open.
    let odd = words(&self::body("a\u{1}b\u{fffe}c 👩‍💻\n"));
    assert_eq!(odd, "abc 👩‍💻");
}

#[test]
fn links_go_where_they_went() {
    let file = made(
        "[site](https://example.com/a?b=1&c=2 \"Its title\"), [costs](#costs), [none](#gone), \
         [[Other]], [`code`](https://example.com/a?b=1&c=2)\n\n## Costs\n",
    );
    let body = file.body();
    assert!(body.contains(
        "<w:hyperlink r:id=\"rId6\" w:tooltip=\"Its title\" w:history=\"1\"><w:r><w:rPr>\
         <w:rStyle w:val=\"Hyperlink\"/></w:rPr><w:t xml:space=\"preserve\">site</w:t></w:r>\
         </w:hyperlink>"
    ));
    // The heading it goes to has the name that the link has.
    let (_, name) = body.split_once("w:anchor=\"").unwrap();
    let name = name.split('"').next().unwrap();
    assert!(body.contains(&format!("w:name=\"{name}\"/>")));
    assert_eq!(body.matches("<w:hyperlink ").count(), 3);
    assert!(words(&body).contains("none, Other, code"));
    let relations = file.part("word/_rels/document.xml.rels");
    // Two links to one place are one relation.
    assert_eq!(relations.matches("External").count(), 1);
    assert!(relations.contains("Target=\"https://example.com/a?b=1&amp;c=2\""));
}

#[test]
fn an_address_is_written_so_that_word_opens_the_file() {
    let file = made("[a](<https://example.com/a b/[c]?q=\"é\"#x#y>) [b](mailto:a@example.com)\n");
    let relations = file.part("word/_rels/document.xml.rels");
    assert!(
        relations.contains("\"https://example.com/a%20b/%5Bc%5D?q=%22%C3%A9%22#x%23y\""),
        "{relations}"
    );
    assert!(relations.contains("\"mailto:a@example.com\""));
    let long = format!("[words](https://example.com/{})\n", "a".repeat(3000));
    let body = body(&long);
    assert!(!body.contains("<w:hyperlink") && words(&body) == "words");
}

#[test]
fn lists_are_words_own() {
    let file = made("- a\n  - b\n    1. c\n- d\n\n5. e\n6. f\n");
    let body = file.body();
    let items: Vec<(&str, &str)> = body
        .split("<w:ilvl w:val=\"")
        .skip(1)
        .map(|item| {
            let level = item.split('"').next().unwrap();
            let list = item.split("w:numId w:val=\"").nth(1).unwrap();
            (level, list.split('"').next().unwrap())
        })
        .collect();
    let expected = [
        ("0", "1"),
        ("1", "1"),
        ("2", "2"),
        ("0", "1"),
        ("0", "3"),
        ("0", "3"),
    ];
    assert_eq!(items, expected);
    let numbering = file.part("word/numbering.xml");
    let last = numbering.split("<w:abstractNum ").nth(3).unwrap();
    assert!(last.contains("<w:lvl w:ilvl=\"0\"><w:start w:val=\"5\"/>"));
    // An item that goes on is as far in as its words, and one with nothing in it is there.
    let body = self::body("- a\n\n  more\n-\n- > said\n");
    assert!(body.contains("<w:ind w:left=\"440\"/>"));
    assert_eq!(body.matches("<w:numPr>").count(), 3);
}

#[test]
fn a_todo_has_a_box_to_tick() {
    let body = body("- [ ] open\n- [x] done **well**\n  - [ ] inside\n");
    assert_eq!(body.matches("<w14:checkbox>").count(), 3);
    assert_eq!(body.matches("<w14:checked w14:val=\"1\"/>").count(), 1);
    assert_eq!(
        paragraphs(&body),
        pairs(&[
            ("ListParagraph", "☐\topen"),
            ("ListParagraph", "☒\tdone well"),
            ("ListParagraph", "☐\tinside"),
        ])
    );
    // Only what is done is struck through.
    let (_, inside) = body.split_once("well").unwrap();
    assert!(body.contains("<w:strike/>") && !inside.contains("<w:strike/>"));
    assert!(!body.contains("<w:numPr>"));
}

#[test]
fn a_table_is_a_table() {
    let body = body("| A | B |\n|---|--:|\n| one | 1 |\n\n| C |\n|---|\n\nAfter.\n");
    assert_eq!(body.matches("<w:tbl>").count(), 2);
    assert_eq!(body.matches("<w:tblHeader/>").count(), 2);
    assert!(body.contains("<w:jc w:val=\"right\"/></w:pPr><w:r><w:t xml:space=\"preserve\">1<"));
    // Two that touch would be one, and what is after one is not against it.
    assert!(body.contains("</w:tbl><w:p><w:pPr><w:spacing w:before=\"0\""));
    assert!(body.contains("</w:tbl><w:p><w:pPr><w:spacing w:before=\"240\"/></w:pPr>"));
    // The columns are as wide as the page together.
    let grid = body.split("</w:tblGrid>").next().unwrap();
    let widths = grid.split("<w:gridCol w:w=\"").skip(1);
    let widths = widths.map(|width| width.split('"').next().unwrap().parse::<i32>().unwrap());
    assert_eq!(widths.sum::<i32>(), 11900 - 2 * MARGIN);
}

#[test]
fn cells_that_run_over_others_do_in_word() {
    let body = body(
        "<table><tr><th rowspan=\"2\">a</th><th colspan=\"2\">b</th></tr><tr><td>c</td>\
         <td>d</td></tr><tr><td>e</td></tr></table>\n",
    );
    let rows: Vec<&str> = body.split("<w:tr>").skip(1).collect();
    assert_eq!(rows.len(), 3);
    assert!(rows[0].contains("<w:vMerge w:val=\"restart\"/>"));
    assert!(rows[0].contains("<w:gridSpan w:val=\"2\"/>"));
    assert!(rows[1].contains("<w:vMerge/>") && rows[1].matches("<w:tc>").count() == 3);
    // A row that is short is made as wide as the others.
    assert_eq!(rows[2].matches("<w:tc>").count(), 2);
    assert!(rows[2].contains("<w:gridSpan w:val=\"2\"/>"));
    // A cell has a paragraph in it, whatever else it has.
    assert_eq!(
        body.matches("<w:tc>").count(),
        body.matches("</w:p></w:tc>").count()
    );
}

#[test]
fn a_table_wider_than_word_has_is_lines() {
    let row = |cell: &str| format!("|{}\n", format!("{cell}|").repeat(70));
    let body = body(&format!("{}{}{}", row("h"), row("-"), row("c")));
    assert!(!body.contains("<w:tbl>"));
    assert_eq!(paragraphs(&body).len(), 2);
    assert_eq!(words(&body).matches('\t').count(), 138);
}

#[test]
fn quotations_callouts_and_code_have_their_look() {
    assert_eq!(
        said("> one\n>\n> > two\n\n```rust\nfn a() {\n\tb();\n}\n```\n"),
        pairs(&[
            ("Quote", "one"),
            ("Quote", "two"),
            ("HTMLPreformatted", "fn a() {\n\tb();\n}"),
        ])
    );
    // A tab is as wide as four letters.
    let tabs =
        "<w:tabs><w:tab w:val=\"left\" w:pos=\"603\"/><w:tab w:val=\"left\" w:pos=\"1036\"/>";
    assert!(body("```\n\ta\n```\n").contains(tabs) && !body("```\na\n```\n").contains("<w:tabs>"));
    // With a list in it, a quotation is a box with a line at its side.
    let listed = body("> - one\n");
    assert!(listed.contains("<w:tblBorders><w:top w:val=\"nil\"/><w:left w:val=\"single\""));
    let callout = body("> [!TIP]\n> Try it.\n>\n> | a |\n> |---|\n");
    assert_eq!(callout.matches("<w:tbl>").count(), 2);
    assert_eq!(
        paragraphs(&callout)[..2],
        pairs(&[("Normal", "Tip"), ("Normal", "Try it.")])
    );
    // Neither the box nor the document ends with a table.
    assert!(callout.ends_with("</w:tbl><w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"200\" w:lineRule=\"exact\"/></w:pPr></w:p>"));
    assert_eq!(
        callout.matches("<w:tc>").count(),
        callout.matches("</w:p></w:tc>").count()
    );
}

#[test]
fn a_footnote_is_a_footnote() {
    let file = made(
        "One[^a], two[^b] and one again[^a].\n\n[^a]: First, [here](https://example.com).\n\
         [^b]:\n    Second.\n\n    More of it.\n[^c]: Nobody asked.\n",
    );
    let body = file.body();
    assert_eq!(body.matches("<w:footnoteReference ").count(), 2);
    // Word would count a second one as another note, so it says what the first says.
    assert!(body.contains("NOTEREF _Note1 ") && body.contains("w:name=\"_Note1\""));
    assert_eq!(paragraphs(&body).last().unwrap().1, "3. Nobody asked.");
    let notes = file.part("word/footnotes.xml");
    assert_eq!(notes.matches("<w:footnoteRef/>").count(), 2);
    assert_eq!(notes.matches("<w:footnote ").count(), 4);
    let words: Vec<String> = paragraphs(&notes)
        .into_iter()
        .map(|(_, words)| words)
        .collect();
    assert_eq!(words[2..], [" First, here.", " Second.", "More of it."]);
    // What a footnote refers to is beside the footnotes.
    let relations = file.part("word/_rels/footnotes.xml.rels");
    assert!(relations.contains("https://example.com"));
    assert!(
        !file
            .part("word/_rels/document.xml.rels")
            .contains("example.com")
    );
}

#[test]
fn pictures_are_in_the_file_once_and_fit_the_page() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("assets")).unwrap();
    std::fs::write(dir.path().join("assets/a.png"), PNG).unwrap();
    std::fs::write(
        dir.path().join("assets/not.png"),
        "\u{89}PNG\r\n\u{1a}\n and no more",
    )
    .unwrap();
    let note = "![A \\<dot\\>](assets/a.png \"Its title\")\n\nIn a line ![b](assets/a.png) and \
                <img src=\"assets/a.png\" width=\"50%\" height=\"96\">\n\n![Gone](gone.png)\n";
    let file = made_in(dir.path(), note, &Stub);
    let body = file.body();
    assert_eq!(body.matches("<w:drawing>").count(), 3);
    assert_eq!(
        file.names()
            .iter()
            .filter(|name| name.contains("media/"))
            .count(),
        1
    );
    assert!(body.contains("descr=\"A &lt;dot&gt;\""));
    // A pixel is a pixel of a web page. Half of the width, and 96 of them are an inch.
    let about = crate::picture::facts(PNG).unwrap();
    let (wide, high) = (about.width * 9525, about.height * 9525);
    assert!(body.contains(&format!("<wp:extent cx=\"{wide}\" cy=\"{high}\"/>")));
    let half = (11900 - 2 * MARGIN) * 635 / 2;
    assert!(
        body.contains(&format!("<wp:extent cx=\"{half}\" cy=\"914400\"/>")),
        "{body}"
    );
    assert_eq!(paragraphs(&body)[1], pairs(&[("Caption", "Its title")])[0]);
    assert_eq!(file.left_out.images, 1);
    assert_eq!(paragraphs(&body).last().unwrap().1, "Gone");
}

#[test]
fn a_photo_that_lies_on_its_side_is_turned() {
    // A picture of 2 by 1, and the block of a JPEG that says how it was held: quarter turned.
    let svgless = made("![a](data:image/webp;base64,AAAA)\n");
    assert_eq!(svgless.left_out.images, 1);
    let mut photo = crate::picture::upright(&wide_png(), true).unwrap();
    assert_eq!(crate::picture::facts(&photo).unwrap().width, 2);
    let exif: &[u8] = b"\xff\xe1\x00\x22Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
    photo.splice(2..2, exif.iter().copied());
    let about = crate::picture::facts(&photo).unwrap();
    assert_eq!((about.width, about.height, about.is_turned), (1, 2, true));
    let file = made(&format!(
        "![a](data:image/jpeg;base64,{})\n",
        base64(&photo)
    ));
    let body = file.body();
    assert!(
        body.contains("<wp:extent cx=\"9525\" cy=\"19050\"/>"),
        "{body}"
    );
    let mut zip = zip::ZipArchive::new(Cursor::new(&file.bytes)).unwrap();
    let mut kept = Vec::new();
    let mut entry = zip.by_name("word/media/image1.jpeg").unwrap();
    entry.read_to_end(&mut kept).unwrap();
    let about = crate::picture::facts(&kept).unwrap();
    assert_eq!((about.width, about.height, about.is_turned), (1, 2, false));
}

/// A PNG of two pixels beside each other.
fn wide_png() -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |name: &[u8], data: &[u8]| {
        let mut crc = flate2::Crc::new();
        crc.update(name);
        crc.update(data);
        out.extend((data.len() as u32).to_be_bytes());
        out.extend(name);
        out.extend(data);
        out.extend(crc.sum().to_be_bytes());
    };
    chunk(b"IHDR", &[0, 0, 0, 2, 0, 0, 0, 1, 8, 2, 0, 0, 0]);
    let mut zlib = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    std::io::Write::write_all(&mut zlib, &[0, 255, 0, 0, 0, 0, 255]).unwrap();
    chunk(b"IDAT", &zlib.finish().unwrap());
    chunk(b"IEND", &[]);
    out
}

#[test]
fn drawings_are_pictures_that_say_what_they_are() {
    let file =
        made("```mermaid\nflowchart LR\n  a --> b\n```\n\nSo $\\frac{a}{b}$ is.\n\n$$x^2$$\n");
    let body = file.body();
    assert_eq!(body.matches("<w:drawing>").count(), 3);
    assert!(body.contains("descr=\"Diagram\""));
    assert!(body.contains("descr=\"\\frac{a}{b}\""));
    // A formula stands on the line of its text, and one by itself is in the middle.
    assert!(body.contains("<w:position w:val=\"-"));
    assert_eq!(body.matches("<w:jc w:val=\"center\"/>").count(), 2);
    assert_eq!(file.left_out, LeftOut::default());
    // With nothing to paint them the words are there, and it is said.
    let dir = tempfile::tempdir().unwrap();
    let file = made_in(dir.path(), "So $x^2$ is.\n", &Plain);
    assert_eq!(words(&file.body()), "So x^2 is.");
    assert_eq!(file.left_out.formulas, 1);
}

#[test]
fn a_drawing_in_a_drawing_is_taken_out_whole() {
    let (text, drawings) = walk::without_drawings("a<svg><g><svg/></svg></g></svg>b<svg></svg>c");
    assert_eq!(text, "a<img drawing=\"0\">b<img drawing=\"1\">c");
    assert_eq!(drawings, ["<svg><g><svg/></svg></g></svg>", "<svg></svg>"]);
}

#[test]
fn a_file_is_a_card_and_in_a_sentence_its_name() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Lease.zip"), "12345").unwrap();
    let file = made_in(
        dir.path(),
        "![](Lease.zip)\n\nSee ![](Lease.zip) now.\n",
        &Stub,
    );
    let body = file.body();
    assert_eq!(body.matches("<w:tbl>").count(), 1);
    let said = paragraphs(&body);
    assert!(said[0].1.starts_with("Lease.zip\n"), "{said:?}");
    assert_eq!(said[1].1, "See Lease.zip now.");
}

#[test]
fn the_picture_of_a_card_is_no_larger_than_in_the_page() {
    let page = Page {
        html: format!(
            "<main><p class=\"files\"><span class=\"file\"><span class=\"page\"><img \
             src=\"data:image/svg+xml;base64,{}\" alt=\"\"></span><b>Lease</b></span></p></main>",
            base64(b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>")
        ),
        ..Page::default()
    };
    /// A page of a PDF, which is taller than a card.
    struct Tall;
    impl Drawer for Tall {
        fn paint(&self, _: &str, _: f32, _: u32) -> Option<Painted> {
            let (width, height) = (600., 800.);
            let png = PNG.to_vec();
            Some(Painted { png, width, height })
        }
    }
    let options = Options {
        tokens: &ThemeTokens::pro_light(Accent::InkBlue),
        title: "",
        made: Timestamp::UNIX_EPOCH,
        paper: (595., 842.),
        drawer: &Tall,
    };
    let (bytes, left_out) = document(&page, &options).unwrap();
    let body = File { bytes, left_out }.body();
    // 268 pixels, and the width that goes with it.
    let high = 268 * 9525;
    let extent = format!("<wp:extent cx=\"{}\" cy=\"{high}\"/>", high * 3 / 4);
    assert!(body.contains(&extent), "{body}");
    assert!(body.contains("<w:tblW w:w=\"6600\" w:type=\"dxa\"/>"));
}

#[test]
fn html_in_a_note_keeps_what_it_lays_out() {
    let body = body(
        "<div align=\"center\"><h2>Title</h2><p>In the <b>middle</b></p></div>\n\n\
         <details><summary>More</summary><p>Inside</p></details>\n\n<div><b><p>Loud</p></b></div>\n",
    );
    assert_eq!(body.matches("<w:jc w:val=\"center\"/>").count(), 2);
    assert!(body.contains("<w:r><w:rPr><w:b/><w:bCs/></w:rPr><w:t xml:space=\"preserve\">Loud"));
    assert_eq!(
        paragraphs(&body),
        pairs(&[
            ("Heading2", "Title"),
            ("Normal", "In the middle"),
            ("Normal", "More"),
            ("Normal", "Inside"),
            ("Normal", "Loud"),
        ])
    );
}

#[test]
fn a_very_long_note_is_all_there() {
    // More pieces of text than are read of a page from the web.
    let note: String = (0..45_000).map(|n| format!("*a* {n}\n\n")).collect();
    let started = std::time::Instant::now();
    let body = body(&note);
    assert_eq!(body.matches("<w:p>").count(), 45_000);
    assert!(words(&body).ends_with("a 44999"));
    assert!(started.elapsed().as_secs() < 30, "{:?}", started.elapsed());
}

#[test]
fn a_note_that_is_very_deep_does_not_end_the_app() {
    // As much stack as a thread of the system's has.
    let deep = std::thread::Builder::new().stack_size(512 * 1024);
    let deep = deep.spawn(|| {
        let quoted = format!("{}deep\n", "> ".repeat(60));
        let listed: String = (0..60)
            .map(|n| format!("{}- a\n", "  ".repeat(n)))
            .collect();
        (
            words(&body(&quoted)),
            body(&listed).matches("<w:numPr>").count(),
        )
    });
    assert_eq!(deep.unwrap().join().unwrap(), ("deep".to_owned(), 60));
}
