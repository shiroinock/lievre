//! Line boxes on the 4px grid, the same as CSS `round(1.7em, 4px)` in lievre.css.
use crate::tokens::line;

/// CSS `round(nearest, size * factor, 4px)`: ties go up, as in CSS.
pub fn line_box(size: f32, factor: f32) -> f32 {
    (size * factor / line::GRID + 0.5).floor() * line::GRID
}

/// `--lv-line-body` for a font size.
pub fn body(size: f32) -> f32 {
    line_box(size, line::BODY)
}

/// `--lv-line-tight` for a font size.
pub fn tight(size: f32) -> f32 {
    line_box(size, line::TIGHT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_as_design_md() {
        // DESIGN.md「余白と配置」2: 12→20, 14→24, 16→28 (body); 14→20, 16→24, 22→32 (tight).
        assert_eq!([body(12.0), body(14.0), body(16.0)], [20.0, 24.0, 28.0]);
        assert_eq!([tight(14.0), tight(16.0), tight(22.0)], [20.0, 24.0, 32.0]);
        // Mono: 14.4px → 24px.
        assert_eq!(body(14.4), 24.0);
    }
}
