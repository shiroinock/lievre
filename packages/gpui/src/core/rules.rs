//! Contrast rules. The pairs every scheme must pass come from @lievre/tokens'
//! contrast-rules.json (docs/color-scheme.md 2.1), written into `tokens::RULES` by
//! `pnpm run tokens`; the React tests and @lievre/tokens/scheme read the same file. Only the pairs
//! of lievre-gpui's proposed tokens (proposed/tokens.json) are kept here, until those tokens move
//! into tokens.css (3.3).
use crate::core::color::contrast;
use crate::core::theme::Mode;
use crate::tokens::{Palette, RULES, Scheme};

/// How a rule limits the ratio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Limit {
    /// The ratio reaches it.
    Min(f64),
    /// The ratio exceeds it.
    Above(f64),
    /// The ratio does not exceed it (a pair that must stay close).
    Max(f64),
}

pub struct Rule {
    pub fg: &'static str,
    pub bg: &'static str,
    pub limit: Limit,
    /// Which DESIGN.md promise the pair keeps.
    pub rule: &'static str,
    /// The themes the rule applies in.
    pub modes: &'static [Mode],
}

/// The pairs of the proposed tokens, both themes.
pub const PROPOSED_RULES: &[Rule] = &[
    Rule {
        fg: "text",
        bg: "diff-add-emphasis",
        limit: Limit::Min(4.5),
        rule: "足した語（案）",
        modes: &[Mode::Paper, Mode::Ink],
    },
    Rule {
        fg: "text",
        bg: "diff-del-emphasis",
        limit: Limit::Min(4.5),
        rule: "消した語（案）",
        modes: &[Mode::Paper, Mode::Ink],
    },
];

pub struct Measured {
    pub rule: &'static Rule,
    pub mode: Mode,
    pub ratio: f64,
}

impl Measured {
    pub fn pass(&self) -> bool {
        match self.rule.limit {
            Limit::Min(min) => self.ratio >= min,
            Limit::Above(above) => self.ratio > above,
            Limit::Max(max) => self.ratio <= max,
        }
    }

    /// `paper on-accent / accent 4.04 < 4.5`, the same line as @lievre/tokens/scheme's
    /// `failureLine` (packages/tokens/fixtures/contrast/expected.json).
    pub fn line(&self) -> String {
        let (op, limit) = match self.rule.limit {
            Limit::Min(v) => ("<", v),
            Limit::Above(v) => ("≤", v),
            Limit::Max(v) => (">", v),
        };
        format!(
            "{} {} / {} {:.2} {op} {limit}",
            self.mode.name(),
            self.rule.fg,
            self.rule.bg,
            self.ratio
        )
    }
}

fn palette(scheme: &Scheme, mode: Mode) -> &Palette {
    match mode {
        Mode::Paper => &scheme.paper,
        Mode::Ink => &scheme.ink,
    }
}

/// `rules` in both themes, Paper first, skipping a rule where it does not apply.
pub fn measure_with(scheme: &Scheme, rules: &'static [Rule]) -> Vec<Measured> {
    let mut out = Vec::new();
    for mode in [Mode::Paper, Mode::Ink] {
        let palette = palette(scheme, mode);
        for rule in rules.iter().filter(|r| r.modes.contains(&mode)) {
            let fg = palette
                .get(rule.fg)
                .unwrap_or_else(|| panic!("no token {}", rule.fg));
            let bg = palette
                .get(rule.bg)
                .unwrap_or_else(|| panic!("no token {}", rule.bg));
            out.push(Measured {
                rule,
                mode,
                ratio: contrast(fg, bg),
            });
        }
    }
    out
}

/// The shared rules (contrast-rules.json) in both themes.
pub fn measure(scheme: &Scheme) -> Vec<Measured> {
    measure_with(scheme, RULES)
}

/// The failed pairs of the shared rules, as `Measured::line` lines.
pub fn failures(scheme: &Scheme) -> Vec<String> {
    measure(scheme)
        .iter()
        .filter(|m| !m.pass())
        .map(Measured::line)
        .collect()
}

/// A Markdown table of every rule (shared, then proposed) for every scheme and theme. A cell is
/// empty where the rule does not apply in that theme.
pub fn report(schemes: &[Scheme]) -> String {
    let rules: Vec<&'static Rule> = RULES.iter().chain(PROPOSED_RULES).collect();
    let mut out = String::from("| 前 | 地 | 限り | 何 |");
    let mut columns = Vec::new();
    for scheme in schemes {
        for mode in [Mode::Paper, Mode::Ink] {
            out.push_str(&format!(" {} {} |", scheme.name, mode.name()));
            let measured: Vec<Measured> = measure_with(scheme, RULES)
                .into_iter()
                .chain(measure_with(scheme, PROPOSED_RULES))
                .filter(|m| m.mode == mode)
                .collect();
            columns.push(measured);
        }
    }
    out.push_str("\n|---|---|--:|---|");
    out.push_str(&"--:|".repeat(columns.len()));
    for rule in rules {
        let limit = match rule.limit {
            Limit::Min(v) => format!("{v}"),
            Limit::Above(v) => format!(">{v}"),
            Limit::Max(v) => format!("≤{v}"),
        };
        out.push_str(&format!(
            "\n| `{}` | `{}` | {limit} | {} |",
            rule.fg, rule.bg, rule.rule
        ));
        for column in &columns {
            let cell = match column.iter().find(|m| std::ptr::eq(m.rule, rule)) {
                None => String::from(" — |"),
                Some(m) if m.pass() => format!(" {:.2} |", m.ratio),
                Some(m) => format!(" **{:.2} ✗** |", m.ratio),
            };
            out.push_str(&cell);
        }
    }
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::{SCHEMES, contrast_samples};

    #[test]
    fn every_scheme_passes_in_both_themes() {
        let mut failures = Vec::new();
        for scheme in SCHEMES {
            for rules in [RULES, PROPOSED_RULES] {
                for m in measure_with(scheme, rules) {
                    if !m.pass() {
                        failures.push(format!("{} {}（{}）", scheme.name, m.line(), m.rule.rule));
                    }
                }
            }
        }
        assert!(failures.is_empty(), "\n{}", failures.join("\n"));
    }

    #[test]
    fn gives_the_same_answers_as_the_typescript_check() {
        // packages/tokens/fixtures/contrast/expected.json, which test/scheme.test.mjs also reads.
        for scheme in contrast_samples::SCHEMES {
            assert_eq!(
                measure(scheme).len(),
                contrast_samples::PAIRS,
                "{}",
                scheme.name
            );
            let expected = contrast_samples::EXPECTED
                .iter()
                .find(|(name, _)| *name == scheme.name)
                .unwrap_or_else(|| panic!("expected.json に {} がない", scheme.name))
                .1;
            assert_eq!(failures(scheme), expected, "{}", scheme.name);
        }
        for (name, _) in contrast_samples::EXPECTED {
            assert!(
                contrast_samples::SCHEMES.iter().any(|s| s.name == *name),
                "expected.json の {name} の見本がない"
            );
        }
    }

    #[test]
    fn dark_frame_rules_apply_in_ink_only() {
        let frame = RULES
            .iter()
            .find(|r| matches!(r.limit, Limit::Max(_)))
            .expect("暗いテーマの枠の組");
        assert_eq!(frame.modes, &[Mode::Ink]);
    }
}
