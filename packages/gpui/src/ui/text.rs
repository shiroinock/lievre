//! Text (paragraphs) and Heading. Line boxes come from core::line, so they sit on the 4px grid.
use gpui::{
    App, Div, Hsla, IntoElement, ParentElement, RenderOnce, SharedString, Styled, StyledText,
    TextRun, Window, div, px,
};

use super::tracked::Tracked;
use super::{ActiveTheme, hsla, mono, sans, sans_halt, sans_palt};
use crate::core::kinsoku;
use crate::core::line;
use crate::tokens::{self, text, weight};
use gpui::Font;
use std::ops::Range;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TextSize {
    /// `--lv-body` (16px, or 14px with typography="interface").
    Body,
    /// `--lv-text-xs`.
    Small,
    /// `--lv-text-lg`.
    Lead,
}

/// A paragraph. Wraps with GPUI's line breaker (UAX #14 by ICU4X).
#[derive(IntoElement)]
pub struct Text {
    content: SharedString,
    size: TextSize,
    muted: bool,
    bold: bool,
    mono: Vec<Range<usize>>,
}

impl Text {
    pub fn new(content: impl Into<SharedString>) -> Self {
        Self {
            content: content.into(),
            size: TextSize::Body,
            muted: false,
            bold: false,
            mono: Vec::new(),
        }
    }
    pub fn size(mut self, size: TextSize) -> Self {
        self.size = size;
        self
    }
    pub fn muted(mut self) -> Self {
        self.muted = true;
        self
    }
    pub(super) fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
    /// Sets a byte range in the mono face, like `<span className="lv-mono">`.
    pub fn mono(mut self, range: Range<usize>) -> Self {
        self.mono.push(range);
        self
    }
}

impl RenderOnce for Text {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let size = match self.size {
            TextSize::Body => cx.theme().typography.body,
            TextSize::Small => text::XS,
            TextSize::Lead => text::LG,
        };
        let p = cx.palette();
        let color = hsla(if self.muted { p.muted } else { p.text });
        let weight = if self.bold {
            weight::BOLD
        } else {
            weight::REGULAR
        };
        div()
            .font(sans(weight))
            .text_size(px(size))
            .line_height(px(line::body(size)))
            .text_color(color)
            .child(trimmed(self.content, color, &self.mono, weight))
    }
}

/// The size of a heading, after `.lv-heading--*`. Chosen apart from the outline level
/// ([`Heading::level`]), as on the React side.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum HeadingSize {
    /// `--lv-text-base` (16px).
    Minor,
    /// `--lv-text-lg` (18px).
    Subsection,
    /// `--lv-text-xl` (22px). The default.
    #[default]
    Section,
    /// `--lv-text-2xl` (the React side clamps 2xl–3xl by viewport width; a window takes 2xl).
    Title,
}

impl HeadingSize {
    pub fn px(&self) -> f32 {
        match self {
            HeadingSize::Minor => text::BASE,
            HeadingSize::Subsection => text::LG,
            HeadingSize::Section => text::XL,
            HeadingSize::Title => text::XL2,
        }
    }
}

/// A heading: semibold, tight line box, proportional kana (`palt`) and letter spacing
/// (`--lv-tracking-heading`, 0.04em), which GPUI has no style for ([`Tracked`]).
///
/// The outline level (1–6, read out as the heading level) follows the document's structure and
/// the size follows the look; neither is derived from the other.
#[derive(IntoElement)]
pub struct Heading {
    content: SharedString,
    level: u8,
    size: HeadingSize,
}

impl Heading {
    /// A level-2 heading in the `Section` size, as `<Heading>` on the React side.
    pub fn new(content: impl Into<SharedString>) -> Self {
        Self {
            content: content.into(),
            level: 2,
            size: HeadingSize::default(),
        }
    }
    /// The outline level, 1–6 (`h1`–`h6`). Values outside are clamped.
    pub fn level(mut self, level: u8) -> Self {
        self.level = level.clamp(1, 6);
        self
    }
    pub fn size(mut self, size: HeadingSize) -> Self {
        self.size = size;
        self
    }
}

impl RenderOnce for Heading {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        heading_box(self.size.px())
            .id(SharedString::from(format!("heading-{}", self.content)))
            .role(gpui::Role::Heading)
            .aria_level(self.level as usize)
            .aria_label(self.content.clone())
            .text_color(hsla(cx.palette().text))
            .child(Tracked::new(self.content, tokens::line::TRACKING_HEADING))
    }
}

fn heading_box(size: f32) -> Div {
    div()
        .font(sans_palt(weight::BOLD))
        .text_size(px(size))
        .line_height(px(line::tight(size)))
}

use gpui::{InteractiveElement, StatefulInteractiveElement};

/// The text as runs: `halt` on the punctuation that meets another (kinsoku::trim_pairs), and the
/// mono face on `mono` ranges (`.lv-mono` inside a paragraph: same size, the 1:2 face).
fn trimmed(
    content: SharedString,
    color: Hsla,
    mono_ranges: &[Range<usize>],
    weight: u16,
) -> StyledText {
    let halts = kinsoku::trim_pairs(&content);
    let font_at = |i: usize| -> Font {
        if mono_ranges.iter().any(|r| r.contains(&i)) {
            mono(weight)
        } else if halts.iter().any(|r| r.contains(&i)) {
            sans_halt(weight)
        } else {
            sans(weight)
        }
    };
    let mut runs: Vec<TextRun> = Vec::new();
    for (i, c) in content.char_indices() {
        let font = font_at(i);
        match runs.last_mut() {
            Some(run) if run.font == font => run.len += c.len_utf8(),
            _ => runs.push(TextRun {
                len: c.len_utf8(),
                font,
                color,
                background_color: None,
                underline: None,
                strikethrough: None,
            }),
        }
    }
    StyledText::new(content).with_runs(runs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_and_size_are_apart() {
        // The React side: level 2 and size 'section' by default; either changes alone.
        let h = Heading::new("見出し");
        assert_eq!((h.level, h.size), (2, HeadingSize::Section));
        let h = Heading::new("見出し").level(1).size(HeadingSize::Minor);
        assert_eq!((h.level, h.size), (1, HeadingSize::Minor));
        assert_eq!(Heading::new("見出し").level(9).level, 6);
        assert_eq!(Heading::new("見出し").level(0).level, 1);
        assert_eq!(
            [
                HeadingSize::Minor,
                HeadingSize::Subsection,
                HeadingSize::Section,
                HeadingSize::Title
            ]
            .map(|s| s.px()),
            [16.0, 18.0, 22.0, 28.0]
        );
    }
}
