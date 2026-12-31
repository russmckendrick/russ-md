//! Diagrams, formulas and SVG files as pictures, for an export that cannot hold a drawing
//! (`core::word`). They are painted by what GPUI paints them with in the read view.

use std::sync::{Arc, LazyLock};

use resvg::{tiny_skia, usvg};
use russmd_core::export::DIAGRAM_FONT;
use russmd_core::word::{Drawer, Painted};

static FONTS: LazyLock<Arc<usvg::fontdb::Database>> = LazyLock::new(|| {
    let mut fonts = usvg::fontdb::Database::new();
    fonts.load_system_fonts();
    Arc::new(fonts)
});

/// Paints drawings for an exported document.
pub struct Painter;

impl Drawer for Painter {
    fn paint(&self, svg: &str, scale: f32, longest: u32) -> Option<Painted> {
        // A drawing is the user's or came from anywhere. What goes wrong in it is not to end
        // the export.
        let painted = std::panic::catch_unwind(|| paint(svg, scale, longest));
        painted.ok().flatten()
    }
}

fn paint(svg: &str, scale: f32, longest: u32) -> Option<Painted> {
    let options = usvg::Options {
        fontdb: FONTS.clone(),
        font_family: DIAGRAM_FONT.to_owned(),
        // No other file is read because a drawing names it.
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..usvg::Options::default()
    };
    let tree = usvg::Tree::from_str(svg, &options).ok()?;
    let (width, height) = (tree.size().width(), tree.size().height());
    let scale = scale.min(longest as f32 / width.max(height));
    let pixels = |side: f32| ((side * scale).round() as u32).max(1);
    let mut page = tiny_skia::Pixmap::new(pixels(width), pixels(height))?;
    let scaled = tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, scaled, &mut page.as_mut());
    Some(Painted {
        png: page.encode_png().ok()?,
        width,
        height,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_drawing_is_painted_no_larger_than_it_may_be() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="#0068d4"/></svg>"##;
        let size = |png: &[u8]| {
            let page = tiny_skia::Pixmap::decode_png(png).unwrap();
            (page.width(), page.height())
        };
        let painted = Painter.paint(svg, 3., 4000).unwrap();
        assert_eq!((painted.width, painted.height), (40., 20.));
        assert_eq!(size(&painted.png), (120, 60));
        assert_eq!(size(&Painter.paint(svg, 3., 60).unwrap().png), (60, 30));
        assert!(Painter.paint("not a drawing", 3., 60).is_none());
    }
}
