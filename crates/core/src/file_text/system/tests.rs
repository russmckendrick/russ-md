//! These have macOS read files made here. The everyday ones read pictures at the fast
//! level, because each new build of the tests would otherwise wait half a minute for the
//! accurate one's model. The one that reads as the app does is run by name:
//!
//! ```text
//! cargo test -p russmd-core reads_as_the_app_does -- --ignored
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used, unsafe_code)]

use std::cell::Cell;
use std::fs;
use std::path::PathBuf;

use objc2::runtime::AnyObject;
use objc2_pdf_kit::{PDFDocumentOwnerPasswordOption, PDFDocumentUserPasswordOption};

use super::*;

const FAST: System = System { level: Level::Fast };
const WORDS: [&str; 3] = [
    "The boiler was serviced in October",
    "Next visit from the plumber",
    "Reference 48213",
];

enum Page<'a> {
    Words(&'a [&'a str]),
    /// Grey pixels, as a scanner makes: width, height and a byte for each.
    Scan(&'a (usize, usize, Vec<u8>)),
    Blank,
}

/// A PDF written by hand.
fn pdf(pages: &[Page]) -> Vec<u8> {
    let mut objects: Vec<Vec<u8>> = vec![
        b"<</Type/Catalog/Pages 2 0 R>>".to_vec(),
        Vec::new(),
        b"<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>".to_vec(),
    ];
    let stream = |head: &str, body: &[u8]| {
        let mut out = format!("<<{head}/Length {}>>stream\n", body.len()).into_bytes();
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendstream");
        out
    };
    let mut kids = String::new();
    for page in pages {
        let (picture, drawing) = match page {
            Page::Blank => (stream("", b""), String::new()),
            Page::Words(lines) => {
                let lines: String = lines
                    .iter()
                    .map(|line| format!("({line}) Tj T* "))
                    .collect();
                (
                    stream("", b""),
                    format!("BT /F 18 Tf 30 TL 40 340 Td {lines}ET"),
                )
            }
            Page::Scan((width, height, grey)) => (
                stream(
                    &format!(
                        "/Type/XObject/Subtype/Image/Width {width}/Height {height}\
                         /ColorSpace/DeviceGray/BitsPerComponent 8"
                    ),
                    grey,
                ),
                "400 0 0 400 0 0 cm /P Do".to_owned(),
            ),
        };
        let first = objects.len() + 1;
        objects.push(picture);
        objects.push(stream("", drawing.as_bytes()));
        objects.push(
            format!(
                "<</Type/Page/Parent 2 0 R/MediaBox[0 0 400 400]/Contents {} 0 R\
                 /Resources<</Font<</F 3 0 R>>/XObject<</P {first} 0 R>>>>>>",
                first + 1
            )
            .into_bytes(),
        );
        kids.push_str(&format!("{} 0 R ", first + 2));
    }
    objects[1] = format!("<</Type/Pages/Count {}/Kids[{kids}]>>", pages.len()).into_bytes();

    let mut out = b"%PDF-1.4\n".to_vec();
    let mut places = String::new();
    for (index, object) in objects.iter().enumerate() {
        places.push_str(&format!("{:010} 00000 n \n", out.len()));
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(object);
        out.extend_from_slice(b"\nendobj\n");
    }
    let table = out.len();
    let count = objects.len() + 1;
    out.extend_from_slice(
        format!(
            "xref\n0 {count}\n0000000000 65535 f \n{places}trailer<</Size {count}/Root 1 0 R>>\n\
             startxref\n{table}\n%%EOF"
        )
        .as_bytes(),
    );
    out
}

struct Files(tempfile::TempDir);

impl Files {
    fn new() -> Self {
        Files(tempfile::tempdir().unwrap())
    }

    fn put(&self, name: &str, contents: &[u8]) -> PathBuf {
        let path = self.0.path().join(name);
        fs::write(&path, contents).unwrap();
        path
    }

    fn open(&self, contents: &[u8]) -> Retained<PDFDocument> {
        let url = NSURL::from_file_path(self.put("open.pdf", contents)).unwrap();
        unsafe { PDFDocument::initWithURL(PDFDocument::alloc(), &url) }.unwrap()
    }

    /// A page with these words on it, as a picture.
    fn picture(&self, words: &[&str]) -> CFRetained<CGImage> {
        let document = self.open(&pdf(&[Page::Words(words)]));
        drawn(&unsafe { document.pageAtIndex(0) }.unwrap()).unwrap()
    }

    /// The same as grey pixels.
    fn scan(&self, words: &[&str]) -> (usize, usize, Vec<u8>) {
        let image = self.picture(words);
        let (width, height) = picture::size(&image);
        let mut grey = vec![0u8; width * height];
        let space = CGColorSpace::new_device_gray().unwrap();
        let context = unsafe {
            CGBitmapContextCreate(
                grey.as_mut_ptr().cast(),
                width,
                height,
                8,
                width,
                Some(&space),
                CGImageAlphaInfo::None.0,
            )
        }
        .unwrap();
        let whole = CGSize::new(width as CGFloat, height as CGFloat);
        CGContext::draw_image(
            Some(&context),
            CGRect::new(CGPoint::new(0., 0.), whole),
            Some(&image),
        );
        drop(context);
        (width, height, grey)
    }
}

fn read(system: System, path: &Path, kind: Kind) -> Vec<String> {
    match system.read(path, kind, &|| true) {
        Answer::Found(Found::Text(text)) => {
            assert!(!text.cut);
            text.pages
        }
        other => panic!("{other:?}"),
    }
}

fn holds(page: &str) {
    for word in WORDS.iter().flat_map(|line| line.split(' ')) {
        assert!(page.contains(word), "no {word:?} in {page:?}");
    }
}

#[test]
fn a_pdf_says_what_is_written_on_each_page() {
    let files = Files::new();
    let path = files.put(
        "lease.pdf",
        &pdf(&[
            Page::Words(&WORDS),
            Page::Blank,
            Page::Words(&["Signed by both"]),
        ]),
    );
    assert_eq!(
        read(FAST, &path, Kind::Pdf),
        [WORDS.join("\n").as_str(), "", "Signed by both"]
    );
}

#[test]
fn a_page_that_is_a_scan_is_read_as_a_picture() {
    let files = Files::new();
    let scan = files.scan(&WORDS);
    let path = files.put(
        "scan.pdf",
        &pdf(&[Page::Words(&["A cover"]), Page::Scan(&scan)]),
    );
    let document = files.open(&fs::read(&path).unwrap());
    let page = unsafe { document.pageAtIndex(1) }.unwrap();
    let written = unsafe { page.string() }.map(|written| written.to_string());
    assert_eq!(written.unwrap_or_default().trim(), "");

    let pages = read(FAST, &path, Kind::Pdf);
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0], "A cover");
    holds(&pages[1]);
}

#[test]
fn a_picture_says_the_words_in_it_or_nothing() {
    let files = Files::new();
    let png = picture::png(&files.picture(&WORDS)).unwrap();
    holds(&read(FAST, &files.put("board.png", &png), Kind::Picture)[0]);
    let blank = picture::png(&files.picture(&[])).unwrap();
    let blank = files.put("blank.png", &blank);
    assert_eq!(read(FAST, &blank, Kind::Picture), [""]);
}

#[test]
fn a_picture_is_never_made_larger_to_be_read() {
    let files = Files::new();
    let image = files.picture(&WORDS);
    let path = files.put("small.png", &picture::png(&image).unwrap());
    let opened = picture::photo(&path, PICTURE_SIDE).unwrap();
    assert_eq!(picture::size(&opened), picture::size(&image));
}

#[test]
fn a_locked_a_damaged_and_an_unopened_file_are_told_apart() {
    let files = Files::new();
    let locked = files.0.path().join("locked.pdf");
    let document = files.open(&pdf(&[Page::Words(&WORDS)]));
    let password = NSString::from_str("open sesame");
    let written = unsafe {
        let password: &AnyObject = password.as_ref();
        let options = NSDictionary::from_slices(
            &[
                PDFDocumentUserPasswordOption,
                PDFDocumentOwnerPasswordOption,
            ],
            &[password, password],
        );
        document.writeToURL_withOptions(&NSURL::from_file_path(&locked).unwrap(), Some(&options))
    };
    assert!(written);
    let encrypted = fs::read(&locked).unwrap();
    assert!(encrypted.windows(8).any(|bytes| bytes == b"/Encrypt"));
    let ask = |path: &Path, kind| FAST.read(path, kind, &|| true);
    assert_eq!(ask(&locked, Kind::Pdf), Answer::Found(Found::Locked));

    for (name, kind) in [("not.pdf", Kind::Pdf), ("not.png", Kind::Picture)] {
        for contents in [&b"not what its name says"[..], b""] {
            let path = files.put(name, contents);
            assert_eq!(ask(&path, kind), Answer::Found(Found::Damaged), "{name}");
        }
    }
    let gone = files.0.path().join("gone.pdf");
    assert!(matches!(ask(&gone, Kind::Pdf), Answer::Failed(_)));
}

#[test]
fn a_long_file_can_be_stopped_between_pages() {
    let files = Files::new();
    let pages: Vec<Page> = (0..20).map(|_| Page::Words(&WORDS)).collect();
    let path = files.put("long.pdf", &pdf(&pages));
    let asked = Cell::new(0);
    let answer = FAST.read(&path, Kind::Pdf, &|| {
        asked.set(asked.get() + 1);
        asked.get() < 5
    });
    assert_eq!(answer, Answer::Stopped);
    assert_eq!(asked.get(), 5);
}

#[test]
#[ignore = "a new build waits up to half a minute for macOS to get the model ready"]
fn reads_as_the_app_does() {
    let files = Files::new();
    let png = picture::png(&files.picture(&WORDS)).unwrap();
    let png = files.put("board.png", &png);
    let scan = files.scan(&WORDS);
    let scan = files.put("scan.pdf", &pdf(&[Page::Scan(&scan)]));
    let system = System::default();
    assert_eq!(system.level, Level::Accurate);
    holds(&read(system, &png, Kind::Picture)[0]);
    holds(&read(system, &scan, Kind::Pdf)[0]);
}
