//! Colours without a UI toolkit: the theme's nine colours and the arithmetic that derives
//! the rest from them (the design document, section 5.2).

use std::fmt;

/// An opaque sRGB colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// An sRGB colour with an opacity from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba {
    pub rgb: Rgb,
    pub alpha: f32,
}

impl Rgb {
    /// Black, used only for shadows.
    pub const BLACK: Rgb = Rgb::hex(0x000000);
    /// White, used only for a note printed on paper.
    pub const WHITE: Rgb = Rgb::hex(0xffffff);

    /// A colour from `0xRRGGBB`.
    pub const fn hex(value: u32) -> Self {
        Rgb {
            r: ((value >> 16) & 0xff) as u8,
            g: ((value >> 8) & 0xff) as u8,
            b: (value & 0xff) as u8,
        }
    }

    /// Parses `#rrggbb` or `rrggbb`.
    pub fn parse(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#').unwrap_or(text);
        if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        u32::from_str_radix(digits, 16).ok().map(Rgb::hex)
    }

    /// `weight` of this colour mixed with the rest of `other`, channel by channel in sRGB.
    /// This is CSS `color-mix(in srgb, self weight, other)`, which the mockup uses.
    pub fn mix(self, other: Rgb, weight: f32) -> Rgb {
        let weight = weight.clamp(0., 1.);
        let channel = |a: u8, b: u8| {
            (f32::from(a) * weight + f32::from(b) * (1. - weight))
                .round()
                .clamp(0., 255.) as u8
        };
        Rgb {
            r: channel(self.r, other.r),
            g: channel(self.g, other.g),
            b: channel(self.b, other.b),
        }
    }

    /// This colour at the given opacity.
    pub fn alpha(self, alpha: f32) -> Rgba {
        Rgba {
            rgb: self,
            alpha: alpha.clamp(0., 1.),
        }
    }

    /// This colour, fully opaque, as an [`Rgba`].
    pub fn opaque(self) -> Rgba {
        self.alpha(1.)
    }

    /// How well one of two colours can be read on the other, from 1 to 21, as WCAG 2 defines
    /// it. Text needs 4.5.
    pub fn contrast(self, other: Rgb) -> f32 {
        let light = |colour: Rgb| {
            let part = |value: u8| {
                let value = f32::from(value) / 255.;
                if value <= 0.03928 {
                    value / 12.92
                } else {
                    ((value + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * part(colour.r) + 0.7152 * part(colour.g) + 0.0722 * part(colour.b)
        };
        let (a, b) = (light(self), light(other));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// `0xRRGGBB`.
    pub fn to_u32(self) -> u32 {
        (u32::from(self.r) << 16) | (u32::from(self.g) << 8) | u32::from(self.b)
    }
}

impl fmt::Display for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_prints_hex() {
        assert_eq!(Rgb::parse("#fcfbf8"), Some(Rgb::hex(0xfcfbf8)));
        assert_eq!(Rgb::parse("26221E"), Some(Rgb::hex(0x26221e)));
        assert_eq!(Rgb::parse("#fff"), None);
        assert_eq!(Rgb::parse("#gggggg"), None);
        assert_eq!(Rgb::hex(0x2f5aa8).to_string(), "#2f5aa8");
        assert_eq!(Rgb::hex(0x2f5aa8).to_u32(), 0x2f5aa8);
    }

    #[test]
    fn mixes_like_css_color_mix() {
        let white = Rgb::hex(0xffffff);
        let black = Rgb::hex(0x000000);
        assert_eq!(white.mix(black, 1.), white);
        assert_eq!(white.mix(black, 0.), black);
        assert_eq!(white.mix(black, 0.5), Rgb::hex(0x808080));
        // A sample code background: half panel, half background.
        assert_eq!(
            Rgb::hex(0xece4d8).mix(Rgb::hex(0xfcfbf8), 0.5),
            Rgb::hex(0xf4f0e8)
        );
    }

    #[test]
    fn alpha_is_clamped() {
        assert_eq!(Rgb::BLACK.alpha(2.).alpha, 1.);
        assert_eq!(Rgb::BLACK.alpha(-1.).alpha, 0.);
    }
}
