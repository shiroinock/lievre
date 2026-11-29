/// An sRGB color with alpha, as written in tokens.json (`#rrggbb` or `#rrggbbaa`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    /// `0xrrggbbaa`.
    pub const fn rgba(value: u32) -> Self {
        Self {
            r: (value >> 24) as u8,
            g: (value >> 16) as u8,
            b: (value >> 8) as u8,
            a: value as u8,
        }
    }

    pub fn hex(&self) -> String {
        if self.a == 255 {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
        }
    }

    /// This color painted over an opaque `below`.
    pub fn over(&self, below: Color) -> Color {
        let a = self.a as f32 / 255.0;
        let mix = |top: u8, bottom: u8| (top as f32 * a + bottom as f32 * (1.0 - a)).round() as u8;
        Color {
            r: mix(self.r, below.r),
            g: mix(self.g, below.g),
            b: mix(self.b, below.b),
            a: 255,
        }
    }

    /// `color-mix(in srgb, self weight, other)`.
    pub fn mix(&self, other: Color, weight: f32) -> Color {
        let m = |a: u8, b: u8| (a as f32 * weight + b as f32 * (1.0 - weight)).round() as u8;
        Color {
            r: m(self.r, other.r),
            g: m(self.g, other.g),
            b: m(self.b, other.b),
            a: 255,
        }
    }

    /// WCAG 2.x relative luminance.
    pub fn luminance(&self) -> f64 {
        let channel = |v: u8| {
            let c = v as f64 / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(self.r) + 0.7152 * channel(self.g) + 0.0722 * channel(self.b)
    }
}

/// WCAG 2.x contrast ratio. A translucent `fg` is first painted over `bg`.
pub fn contrast(fg: Color, bg: Color) -> f64 {
    let fg = if fg.a == 255 { fg } else { fg.over(bg) };
    let (a, b) = (fg.luminance(), bg.luminance());
    let (hi, lo) = if a > b { (a, b) } else { (b, a) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_on_white_is_21() {
        let ratio = contrast(Color::rgba(0x000000ff), Color::rgba(0xffffffff));
        assert!((ratio - 21.0).abs() < 1e-9);
    }

    #[test]
    fn paints_translucent_over_like_the_typescript_check() {
        // packages/tokens/test/scheme.test.mjs: over('#00000080', '#ffffff') is #7f7f7f.
        let painted = Color::rgba(0x00000080).over(Color::rgba(0xffffffff));
        assert_eq!(painted.hex(), "#7f7f7f");
    }

    #[test]
    fn matches_the_web_numbers() {
        // hunk-review#1 docs/design.md: text on success-soft in Paper is 14.70.
        let ratio = contrast(Color::rgba(0x121640ff), Color::rgba(0xddf1ebff));
        assert_eq!(format!("{ratio:.2}"), "14.70");
    }
}
