//! Text (paragraphs) and Heading. Line boxes come from core::line, so they sit on the 4px grid.
use gpui::{
    App, Div, Hsla, IntoElement, ParentElement, RenderOnce, SharedString, Styled, StyledText,
    TextRun, Window, div, px,
};

use super::{ActiveTheme, hsla, mono, sans, sans_halt, sans_palt};
use crate::core::kinsoku;
use crate::core::line;
use crate::tokens::{text, weight};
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
    mono: Vec<Range<usize>>,
}

impl Text {
    pub fn new(content: impl Into<SharedString>) -> Self {
        Self {
            content: content.into(),
            size: TextSize::Body,
            muted: false,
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
        div()
            .font(sans(weight::REGULAR))
            .text_size(px(size))
            .line_height(px(line::body(size)))
            .text_color(color)
            .child(trimmed(self.content, color, &self.mono))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HeadingLevel {
    /// `--lv-text-2xl` (the React side clamps 2xl–3xl by viewport; the spike takes 2xl).
    Title,
    Section,
    Subsection,
    Minor,
}

impl HeadingLevel {
    pub fn size(&self) -> f32 {
        match self {
            HeadingLevel::Title => text::XL2,
            HeadingLevel::Section => text::XL,
            HeadingLevel::Subsection => text::LG,
            HeadingLevel::Minor => text::BASE,
        }
    }
    fn aria_level(&self) -> usize {
        match self {
            HeadingLevel::Title => 1,
            HeadingLevel::Section => 2,
            HeadingLevel::Subsection => 3,
            HeadingLevel::Minor => 4,
        }
    }
}

/// A heading: semibold, tight line box, proportional kana (`palt`). Letter spacing
/// (`--lv-tracking-heading` 0.04em) has no GPUI style, so it is left out (see docs).
#[derive(IntoElement)]
pub struct Heading {
    content: SharedString,
    level: HeadingLevel,
}

impl Heading {
    pub fn new(level: HeadingLevel, content: impl Into<SharedString>) -> Self {
        Self {
            content: content.into(),
            level,
        }
    }
}

impl RenderOnce for Heading {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let size = self.level.size();
        heading_box(size)
            .id(SharedString::from(format!("heading-{}", self.content)))
            .role(gpui::Role::Heading)
            .aria_level(self.level.aria_level())
            .aria_label(self.content.clone())
            .text_color(hsla(cx.palette().text))
            .child(self.content)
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
fn trimmed(content: SharedString, color: Hsla, mono_ranges: &[Range<usize>]) -> StyledText {
    let halts = kinsoku::trim_pairs(&content);
    let font_at = |i: usize| -> Font {
        if mono_ranges.iter().any(|r| r.contains(&i)) {
            mono(weight::REGULAR)
        } else if halts.iter().any(|r| r.contains(&i)) {
            sans_halt(weight::REGULAR)
        } else {
            sans(weight::REGULAR)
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
