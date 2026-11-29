//! Themes (Paper / Ink) and schemes. A scheme is a value, not a constant baked into the
//! components, so a scheme read from JSON later (#74) can be dropped in without changes.
use crate::tokens::{self, Density, Palette, Scheme, Typography};

/// The two themes. Paper is light, Ink is dark.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    Paper,
    Ink,
}

impl Mode {
    pub fn from_dark(dark: bool) -> Self {
        if dark { Mode::Ink } else { Mode::Paper }
    }
    pub fn name(&self) -> &'static str {
        match self {
            Mode::Paper => "paper",
            Mode::Ink => "ink",
        }
    }
}

/// `[ui] theme = "system" | "paper" | "ink"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeSetting {
    /// Follow the OS appearance, and switch while open.
    System,
    Fixed(Mode),
}

impl ThemeSetting {
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "system" => ThemeSetting::System,
            "paper" => ThemeSetting::Fixed(Mode::Paper),
            "ink" => ThemeSetting::Fixed(Mode::Ink),
            _ => return None,
        })
    }

    /// The theme to draw with, given whether the OS is dark now.
    pub fn resolve(&self, os_dark: bool) -> Mode {
        match self {
            ThemeSetting::System => Mode::from_dark(os_dark),
            ThemeSetting::Fixed(mode) => *mode,
        }
    }
}

/// Everything a component reads to draw itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub scheme: Scheme,
    pub mode: Mode,
    pub density: Density,
    pub typography: Typography,
}

impl Theme {
    pub fn new(scheme: Scheme, mode: Mode) -> Self {
        Self {
            scheme,
            mode,
            density: tokens::COMFORTABLE,
            typography: tokens::STANDARD,
        }
    }

    pub fn palette(&self) -> &Palette {
        match self.mode {
            Mode::Paper => &self.scheme.paper,
            Mode::Ink => &self.scheme.ink,
        }
    }
}

/// A built-in scheme by name. Reading `$XDG_CONFIG_HOME/lievre/schemes/<name>.json` comes after
/// #74 is merged; until then only the schemes compiled in from schemes/*.json are known.
pub fn scheme(name: &str) -> Option<Scheme> {
    tokens::SCHEMES.iter().find(|s| s.name == name).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_follows_the_os() {
        assert_eq!(ThemeSetting::System.resolve(true), Mode::Ink);
        assert_eq!(ThemeSetting::System.resolve(false), Mode::Paper);
        assert_eq!(ThemeSetting::Fixed(Mode::Paper).resolve(true), Mode::Paper);
    }

    #[test]
    fn a_scheme_made_at_run_time_drops_in() {
        // What a scheme read from JSON (#74) will do: nothing in Theme is tied to the built-ins.
        let mut mine = tokens::LIEVRE.clone();
        mine.name = String::from("mine").into();
        mine.paper.accent = crate::core::color::Color::rgba(0x123456ff);
        let theme = Theme::new(mine.clone(), Mode::Paper);
        assert_eq!(theme.palette().accent, mine.paper.accent);
        assert_eq!(theme.scheme.name, "mine");
        assert!(scheme("mine").is_none());
    }

    #[test]
    fn default_scheme_is_lievre() {
        assert_eq!(tokens::SCHEMES[0].name, "lievre");
        assert!(scheme("slate").is_some());
    }
}
