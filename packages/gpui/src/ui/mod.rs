//! The gpui side: the theme as a gpui global, fonts, and the components.
pub mod banner;
pub mod button;
pub mod checkbox;
pub mod code_view;
pub mod composer;
pub mod diff;
pub mod file_list;
mod hover;
pub mod kbd;
pub mod markdown;
pub mod popover;
pub mod prose_view;
pub mod segmented;
pub mod split;
pub mod status_bar;
pub mod table;
pub mod tabs;
pub mod text;
pub mod textarea;
pub mod thread_card;
pub mod tracked;
pub mod unified;

pub use table::Table;

use std::{borrow::Cow, path::PathBuf, sync::Arc};

use gpui::{
    App, Font, FontFallbacks, FontFeatures, FontStyle, FontWeight, Global, Hsla, SharedString,
};

use crate::core::{color::Color, theme::Theme};
use crate::tokens::{self, Palette};

/// The theme every component reads (the Provider of the React side).
pub struct LievreTheme(pub Theme);
impl Global for LievreTheme {}

pub trait ActiveTheme {
    fn theme(&self) -> &Theme;
    fn palette(&self) -> &Palette {
        self.theme().palette()
    }
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        &self.global::<LievreTheme>().0
    }
}

pub fn hsla(color: Color) -> Hsla {
    gpui::rgba(
        (color.r as u32) << 24 | (color.g as u32) << 16 | (color.b as u32) << 8 | color.a as u32,
    )
    .into()
}

/// CSS generic names that CoreText does not know; the platform picks its own for these.
const GENERIC: &[&str] = &[
    "system-ui",
    "-apple-system",
    "sans-serif",
    "ui-monospace",
    "monospace",
];

/// Families the platform can resolve, set once at startup by [`load_fonts`]. CSS skips a family
/// that is not installed and tries the next one; GPUI does not (a missing primary family drops
/// the whole stack to GPUI's own fallback, Helvetica), so the stack is filtered here.
static AVAILABLE: std::sync::OnceLock<std::collections::HashSet<String>> =
    std::sync::OnceLock::new();

fn stack(families: &[&str], features: FontFeatures, weight: u16) -> Font {
    let available = AVAILABLE.get();
    let mut names = families
        .iter()
        .filter(|name| !GENERIC.contains(name))
        .filter(|name| available.is_none_or(|set| set.contains(**name)));
    let family: SharedString = names
        .next()
        .copied()
        .unwrap_or("Lievre Sans")
        .to_string()
        .into();
    let fallbacks: Vec<String> = names.map(|name| name.to_string()).collect();
    Font {
        family,
        features,
        fallbacks: Some(FontFallbacks::from_fonts(fallbacks)),
        weight: FontWeight(weight as f32),
        style: FontStyle::Normal,
    }
}

/// Lievre Sans and its fallbacks (`--lv-font-sans`).
pub fn sans(weight: u16) -> Font {
    stack(tokens::font::SANS, FontFeatures::default(), weight)
}

/// Lievre Sans with proportional kana (`font-feature-settings: 'palt'`, headings in lievre.css).
pub fn sans_palt(weight: u16) -> Font {
    stack(
        tokens::font::SANS,
        FontFeatures(Arc::new(vec![("palt".into(), 1)])),
        weight,
    )
}

/// Lievre Sans with half-width punctuation (`halt`), for the marks kinsoku::trim_pairs finds.
pub fn sans_halt(weight: u16) -> Font {
    stack(
        tokens::font::SANS,
        FontFeatures(Arc::new(vec![("halt".into(), 1)])),
        weight,
    )
}

/// Lievre Term JP and its fallbacks (`--lv-font-mono`). 'Lievre Wide Marks' is a web-only
/// subset, so it is skipped by CoreText and the marks stay half-width (see docs).
pub fn mono(weight: u16) -> Font {
    stack(tokens::font::MONO, FontFeatures::default(), weight)
}

/// Loads the TTFs in `$LIEVRE_FONT_DIR` (the Nix wrapper sets it), else ./fonts. Missing fonts
/// are not fatal: CoreText then falls back to the system fonts, as the web does.
pub fn load_fonts(cx: &mut App) -> Vec<String> {
    let dir = std::env::var_os("LIEVRE_FONT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fonts"));
    let mut loaded = Vec::new();
    let mut fonts = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            if path.extension().is_some_and(|ext| ext == "ttf") {
                if let Ok(bytes) = std::fs::read(&path) {
                    loaded.push(path.file_name().unwrap().to_string_lossy().into_owned());
                    fonts.push(Cow::Owned(bytes));
                }
            }
        }
    }
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        eprintln!("書体を読めない：{error:#}");
    }
    AVAILABLE.get_or_init(|| cx.text_system().all_font_names().into_iter().collect());
    if loaded.is_empty() {
        eprintln!("書体が無い（LIEVRE_FONT_DIR か fonts/）。システムの書体で描く");
    }
    loaded
}
