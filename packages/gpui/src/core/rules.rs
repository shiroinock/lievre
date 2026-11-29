//! Contrast pairs the spike's components and the diff rows rely on. The minimums are DESIGN.md's
//! (text 4.5:1, outlines and focus 3:1, a selected surface 1.3:1 from the surface). The full list
//! moves to @lievre/tokens' contrast-rules.json when #74 lands; then this reads that file.
use crate::core::color::contrast;
use crate::core::theme::Mode;
use crate::tokens::{Palette, Scheme};

pub struct Rule {
    pub fg: &'static str,
    pub bg: &'static str,
    pub min: f64,
    pub what: &'static str,
}

const fn r(fg: &'static str, bg: &'static str, min: f64, what: &'static str) -> Rule {
    Rule { fg, bg, min, what }
}

pub const RULES: &[Rule] = &[
    // Paragraph and headings.
    r("text", "bg", 4.5, "本文"),
    r("text", "surface", 4.5, "本文"),
    r("text", "surface-raised", 4.5, "本文"),
    r("muted", "surface", 4.5, "補助の文"),
    r("muted", "bg", 4.5, "補助の文"),
    // Buttons.
    r("on-accent", "accent", 4.5, "主なボタンの字"),
    r("on-accent", "accent-hover", 4.5, "主なボタンの字（ホバー）"),
    r("text", "surface-raised", 4.5, "副のボタンの字"),
    r("border-strong", "surface-raised", 3.0, "副のボタンの輪郭"),
    r("muted", "surface", 4.5, "控えめなボタンの字"),
    r("on-danger", "danger", 4.5, "危ないボタンの字"),
    r("muted", "surface-sunken", 4.5, "押せないボタンの字"),
    r("success", "success-soft", 4.5, "印（Badge の成功）"),
    r("focus", "surface", 3.0, "フォーカスの輪郭"),
    r("focus", "bg", 3.0, "フォーカスの輪郭"),
    // Tabs.
    r("muted", "bg", 4.5, "選んでいないタブ"),
    r("accent", "bg", 3.0, "選んだタブの線"),
    r("muted", "surface-sunken", 4.5, "印（Badge の中立）"),
    // Diff rows (hunk-review#1 docs/design.md「外観」).
    r("text", "success-soft", 4.5, "足した行"),
    r("text", "danger-soft", 4.5, "消した行"),
    r("success", "success-soft", 4.5, "+ の印"),
    r("danger", "danger-soft", 4.5, "− の印"),
    r("subtle", "success-soft", 4.5, "足した行の行番号"),
    r("subtle", "danger-soft", 4.5, "消した行の行番号"),
    r("subtle", "surface-raised", 4.5, "文脈の行の行番号"),
    r("text", "diff-add-emphasis", 4.5, "足した語（案）"),
    r("text", "diff-del-emphasis", 4.5, "消した語（案）"),
    // Hunk gutter.
    r(
        "border-strong",
        "surface-sunken",
        3.0,
        "見ていない hunk の溝のチェック",
    ),
    // A viewed hunk's box is filled with accent, so its edge against the band is accent/selected.
    // An empty box (border-strong) never sits on selected: border-strong/selected is 2.67 in
    // Paper and 2.47 in Ink, under 3:1.
    r("accent", "selected", 3.0, "見た hunk のチェックの塗り"),
    r("on-accent", "accent", 4.5, "チェックの印"),
    r("accent", "selected", 3.0, "見た hunk の溝の線"),
    r("muted", "surface-sunken", 4.5, "溝の + のボタン"),
    r("muted", "selected", 4.5, "見た hunk の + のボタン"),
    r("focus", "surface-sunken", 3.0, "溝の操作のフォーカス"),
    r("focus", "selected", 3.0, "見た hunk の溝の操作のフォーカス"),
    r(
        "selected",
        "surface-raised",
        1.3,
        "見た hunk の溝と文脈の行",
    ),
];

pub struct Measured {
    pub rule: &'static Rule,
    pub ratio: f64,
}

impl Measured {
    pub fn pass(&self) -> bool {
        self.ratio + 1e-9 >= self.rule.min
    }
}

pub fn measure(palette: &Palette) -> Vec<Measured> {
    RULES
        .iter()
        .map(|rule| {
            let fg = palette
                .get(rule.fg)
                .unwrap_or_else(|| panic!("no token {}", rule.fg));
            let bg = palette
                .get(rule.bg)
                .unwrap_or_else(|| panic!("no token {}", rule.bg));
            Measured {
                rule,
                ratio: contrast(fg, bg),
            }
        })
        .collect()
}

/// A Markdown table of every rule for every scheme and theme.
pub fn report(schemes: &[Scheme]) -> String {
    let mut out = String::from("| 前 | 地 | 下限 | 何 |");
    let mut columns = Vec::new();
    for scheme in schemes {
        for mode in [Mode::Paper, Mode::Ink] {
            out.push_str(&format!(" {} {} |", scheme.name, mode.name()));
            columns.push(measure(match mode {
                Mode::Paper => &scheme.paper,
                Mode::Ink => &scheme.ink,
            }));
        }
    }
    out.push_str("\n|---|---|--:|---|");
    out.push_str(&"--:|".repeat(columns.len()));
    for (i, rule) in RULES.iter().enumerate() {
        out.push_str(&format!(
            "\n| `{}` | `{}` | {} | {} |",
            rule.fg, rule.bg, rule.min, rule.what
        ));
        for column in &columns {
            let m = &column[i];
            let cell = format!("{:.2}", m.ratio);
            out.push_str(&if m.pass() {
                format!(" {cell} |")
            } else {
                format!(" **{cell} ✗** |")
            });
        }
    }
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::SCHEMES;

    #[test]
    fn every_scheme_passes_in_both_themes() {
        let mut failures = Vec::new();
        for scheme in SCHEMES {
            for (mode, palette) in [("paper", &scheme.paper), ("ink", &scheme.ink)] {
                for m in measure(palette) {
                    if !m.pass() {
                        failures.push(format!(
                            "{} {mode}: {} / {} {:.2} < {}（{}）",
                            scheme.name, m.rule.fg, m.rule.bg, m.ratio, m.rule.min, m.rule.what
                        ));
                    }
                }
            }
        }
        assert!(failures.is_empty(), "\n{}", failures.join("\n"));
    }
}
