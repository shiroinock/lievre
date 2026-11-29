//! Syntax colors (hunk-review#1 L3): tree-sitter captures mapped to the code-* tokens (T4).
//!
//! The grammars are chosen by feature (`lang-typescript`, `lang-javascript`, `lang-ruby`), so an
//! app links only the ones it reads. Nothing here imports gpui: the answer is byte ranges per
//! line and a [`Token`], and the renderer looks the color up in the theme's palette, so a theme
//! switch recolors without parsing again.
use std::ops::Range;

use tree_sitter_highlight::{HighlightConfiguration, HighlightEvent, Highlighter};

use crate::core::color::Color;
use crate::tokens::Palette;

/// What a piece of code is, as far as its color goes. One per `--lv-code-*` token.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Token {
    Keyword,
    String,
    Number,
    Comment,
    Function,
    Type,
    Constant,
    Variable,
    Punctuation,
}

impl Token {
    pub const ALL: [Token; 9] = [
        Token::Keyword,
        Token::String,
        Token::Number,
        Token::Comment,
        Token::Function,
        Token::Type,
        Token::Constant,
        Token::Variable,
        Token::Punctuation,
    ];

    pub fn color(self, p: &Palette) -> Color {
        match self {
            Token::Keyword => p.code_keyword,
            Token::String => p.code_string,
            Token::Number => p.code_number,
            Token::Comment => p.code_comment,
            Token::Function => p.code_function,
            Token::Type => p.code_type,
            Token::Constant => p.code_constant,
            Token::Variable => p.code_variable,
            Token::Punctuation => p.code_punctuation,
        }
    }

    /// The token's name without `--lv-` (`code-keyword`).
    pub fn name(self) -> &'static str {
        match self {
            Token::Keyword => "code-keyword",
            Token::String => "code-string",
            Token::Number => "code-number",
            Token::Comment => "code-comment",
            Token::Function => "code-function",
            Token::Type => "code-type",
            Token::Constant => "code-constant",
            Token::Variable => "code-variable",
            Token::Punctuation => "code-punctuation",
        }
    }
}

/// tree-sitter capture names and their token. tree-sitter-highlight matches by prefix, so
/// `function.method.builtin` takes `function`. Captures not listed (`embedded`) take no color of
/// their own; what is inside them keeps its own.
const CAPTURES: &[(&str, Token)] = &[
    ("attribute", Token::Function),
    ("boolean", Token::Constant),
    ("comment", Token::Comment),
    ("constant", Token::Constant),
    ("constructor", Token::Type),
    ("escape", Token::String),
    ("function", Token::Function),
    ("keyword", Token::Keyword),
    ("label", Token::Variable),
    ("number", Token::Number),
    ("operator", Token::Punctuation),
    ("property", Token::Variable),
    ("punctuation", Token::Punctuation),
    ("string", Token::String),
    ("tag", Token::Type),
    ("type", Token::Type),
    ("variable", Token::Variable),
];

/// The languages built in, by feature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Language {
    #[cfg(feature = "lang-typescript")]
    TypeScript,
    #[cfg(feature = "lang-typescript")]
    Tsx,
    #[cfg(feature = "lang-javascript")]
    JavaScript,
    #[cfg(feature = "lang-ruby")]
    Ruby,
}

impl Language {
    /// Every language built in.
    pub fn all() -> Vec<Language> {
        vec![
            #[cfg(feature = "lang-typescript")]
            Language::TypeScript,
            #[cfg(feature = "lang-typescript")]
            Language::Tsx,
            #[cfg(feature = "lang-javascript")]
            Language::JavaScript,
            #[cfg(feature = "lang-ruby")]
            Language::Ruby,
        ]
    }

    /// By the file's extension (`a.ts`, `Gemfile` is not known). `None` when the language is
    /// not built in.
    pub fn from_path(path: &str) -> Option<Language> {
        let ext = path.rsplit_once('.').map(|(_, e)| e)?;
        Language::all()
            .into_iter()
            .find(|l| l.extensions().iter().any(|e| e.eq_ignore_ascii_case(ext)))
    }

    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            #[cfg(feature = "lang-typescript")]
            Language::TypeScript => &["ts", "mts", "cts"],
            #[cfg(feature = "lang-typescript")]
            Language::Tsx => &["tsx"],
            #[cfg(feature = "lang-javascript")]
            Language::JavaScript => &["js", "mjs", "cjs", "jsx"],
            #[cfg(feature = "lang-ruby")]
            Language::Ruby => &["rb", "rake", "gemspec"],
            #[allow(unreachable_patterns)]
            _ => &[],
        }
    }

    // With no grammar built in, the enum is empty and the code after the match is unreachable.
    #[cfg_attr(
        not(any(
            feature = "lang-typescript",
            feature = "lang-javascript",
            feature = "lang-ruby"
        )),
        allow(unreachable_code, unused_variables)
    )]
    fn configuration(self) -> HighlightConfiguration {
        // TypeScript's queries build on JavaScript's (as tree-sitter-typescript's
        // tree-sitter.json lists them): JavaScript's first, then TypeScript's.
        let (language, name, highlights, locals): (tree_sitter::Language, &str, String, String) =
            match self {
                #[cfg(feature = "lang-typescript")]
                Language::TypeScript => (
                    tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
                    "typescript",
                    [
                        tree_sitter_javascript::HIGHLIGHT_QUERY,
                        tree_sitter_typescript::HIGHLIGHTS_QUERY,
                    ]
                    .join("\n"),
                    [
                        tree_sitter_javascript::LOCALS_QUERY,
                        tree_sitter_typescript::LOCALS_QUERY,
                    ]
                    .join("\n"),
                ),
                #[cfg(feature = "lang-typescript")]
                Language::Tsx => (
                    tree_sitter_typescript::LANGUAGE_TSX.into(),
                    "tsx",
                    [
                        tree_sitter_javascript::HIGHLIGHT_QUERY,
                        tree_sitter_javascript::JSX_HIGHLIGHT_QUERY,
                        tree_sitter_typescript::HIGHLIGHTS_QUERY,
                    ]
                    .join("\n"),
                    [
                        tree_sitter_javascript::LOCALS_QUERY,
                        tree_sitter_typescript::LOCALS_QUERY,
                    ]
                    .join("\n"),
                ),
                #[cfg(feature = "lang-javascript")]
                Language::JavaScript => (
                    tree_sitter_javascript::LANGUAGE.into(),
                    "javascript",
                    [
                        tree_sitter_javascript::HIGHLIGHT_QUERY,
                        tree_sitter_javascript::JSX_HIGHLIGHT_QUERY,
                    ]
                    .join("\n"),
                    tree_sitter_javascript::LOCALS_QUERY.to_string(),
                ),
                #[cfg(feature = "lang-ruby")]
                Language::Ruby => (
                    tree_sitter_ruby::LANGUAGE.into(),
                    "ruby",
                    tree_sitter_ruby::HIGHLIGHTS_QUERY.to_string(),
                    tree_sitter_ruby::LOCALS_QUERY.to_string(),
                ),
                #[allow(unreachable_patterns)]
                _ => unreachable!("言語が組み込まれていない"),
            };
        // The queries ship with the grammars, so a failure here is a build mistake.
        let mut config = HighlightConfiguration::new(language, name, &highlights, "", &locals)
            .expect("文法の色分けの問い合わせが読めない");
        let names: Vec<&str> = CAPTURES.iter().map(|(name, _)| *name).collect();
        config.configure(&names);
        config
    }
}

/// A colored piece of one line: a byte range in the line, and its token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub range: Range<usize>,
    pub token: Token,
}

/// A language ready to color code with. Build once and reuse: building compiles the queries.
pub struct Syntax {
    language: Language,
    config: HighlightConfiguration,
}

impl Syntax {
    pub fn new(language: Language) -> Self {
        Self {
            language,
            config: language.configuration(),
        }
    }

    pub fn language(&self) -> Language {
        self.language
    }

    /// Colors `source`, line by line (lines split at `\n`, as [`lines`] does). Code that does
    /// not parse is still colored as far as tree-sitter recovers; nothing is dropped.
    pub fn highlight(&self, source: &str) -> Vec<Vec<Span>> {
        let starts = line_starts(source);
        let mut out: Vec<Vec<Span>> = vec![Vec::new(); starts.len()];
        let mut highlighter = Highlighter::new();
        let Ok(events) =
            highlighter.highlight(&self.config, source.as_bytes(), None, None, |_| None)
        else {
            return out;
        };
        let mut stack: Vec<Token> = Vec::new();
        for event in events {
            match event {
                Ok(HighlightEvent::HighlightStart(h)) => stack.push(CAPTURES[h.0].1),
                Ok(HighlightEvent::HighlightEnd) => {
                    stack.pop();
                }
                Ok(HighlightEvent::Source { start, end }) => {
                    if let Some(&token) = stack.last() {
                        push_split(&mut out, &starts, source, start..end, token);
                    }
                }
                Err(_) => break,
            }
        }
        out
    }
}

/// The lines of `source` as CodeView shows them: split at `\n`, with a `\r` before it dropped.
/// A source ending in `\n` has an empty last line, as editors number it.
pub fn lines(source: &str) -> impl Iterator<Item = &str> {
    source
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
}

fn line_starts(source: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(source.match_indices('\n').map(|(i, _)| i + 1))
        .collect()
}

/// Adds `range` (bytes in `source`) to the lines it covers, in each line's own bytes.
fn push_split(
    out: &mut [Vec<Span>],
    starts: &[usize],
    source: &str,
    range: Range<usize>,
    token: Token,
) {
    let first = starts.partition_point(|&s| s <= range.start) - 1;
    for (line, &start) in starts.iter().enumerate().skip(first) {
        if start >= range.end {
            break;
        }
        let end_of_line = starts
            .get(line + 1)
            .map(|&next| next - 1)
            .unwrap_or(source.len());
        let text_end = if source[start..end_of_line].ends_with('\r') {
            end_of_line - 1
        } else {
            end_of_line
        };
        let a = range.start.max(start);
        let b = range.end.min(text_end);
        if a < b {
            let spans = &mut out[line];
            let piece = (a - start)..(b - start);
            // Neighbours of the same token are joined, so a line has fewer runs to draw.
            match spans.last_mut() {
                Some(last) if last.token == token && last.range.end == piece.start => {
                    last.range.end = piece.end;
                }
                _ => spans.push(Span {
                    range: piece,
                    token,
                }),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::color::contrast;
    use crate::tokens::SCHEMES;

    /// T4 (hunk-review#1 docs/design.md「5. 部品の出どころ」): every code color reaches 4.5:1 on
    /// every row a code line sits on, in both themes and every scheme.
    #[test]
    fn code_colors_reach_aa_on_every_row() {
        for scheme in SCHEMES {
            for (mode, p) in [("paper", &scheme.paper), ("ink", &scheme.ink)] {
                let grounds = [
                    ("surface-raised", p.surface_raised),
                    ("success-soft", p.success_soft),
                    ("danger-soft", p.danger_soft),
                    ("selected", p.selected),
                    ("diff-add-emphasis", p.diff_add_emphasis),
                    ("diff-del-emphasis", p.diff_del_emphasis),
                ];
                for token in Token::ALL {
                    for (ground, bg) in grounds {
                        let ratio = contrast(token.color(p), bg);
                        assert!(
                            ratio > 4.5,
                            "{} {mode}: {} / {ground} が {ratio:.2}:1",
                            scheme.name,
                            token.name()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn lines_split_like_an_editor() {
        assert_eq!(lines("a\r\nb\n").collect::<Vec<_>>(), ["a", "b", ""]);
        assert_eq!(line_starts("a\r\nb\n"), [0, 3, 5]);
    }

    #[test]
    fn a_span_over_lines_is_cut_per_line() {
        let source = "ab\r\ncd\nef";
        let mut out = vec![Vec::new(); 3];
        push_split(&mut out, &line_starts(source), source, 1..8, Token::Comment);
        let ranges: Vec<Vec<Range<usize>>> = out
            .iter()
            .map(|l| l.iter().map(|s| s.range.clone()).collect())
            .collect();
        // The \r and \n are not part of any line.
        assert_eq!(ranges, [vec![1..2], vec![0..2], vec![0..1]]);
    }

    #[cfg(feature = "lang-typescript")]
    #[test]
    fn typescript_is_colored() {
        let syntax = Syntax::new(Language::TypeScript);
        let source = "export function fn0(a: number): string {\n  // note\n  return `${a}`;\n}\n";
        let spans = syntax.highlight(source);
        let at = |line: usize, text: &str| {
            let l = lines(source).nth(line).unwrap();
            let start = l.find(text).unwrap();
            spans[line]
                .iter()
                .find(|s| s.range.start <= start && start < s.range.end)
                .map(|s| s.token)
        };
        assert_eq!(at(0, "export"), Some(Token::Keyword));
        assert_eq!(at(0, "fn0"), Some(Token::Function));
        assert_eq!(at(0, "number"), Some(Token::Type));
        assert_eq!(at(1, "// note"), Some(Token::Comment));
        assert_eq!(at(2, "return"), Some(Token::Keyword));
        assert_eq!(at(2, "`"), Some(Token::String));
        assert_eq!(spans.len(), 5);
        assert_eq!(Language::from_path("src/a.ts"), Some(Language::TypeScript));
        assert_eq!(Language::from_path("README"), None);
        assert_eq!(Language::from_path("App.TSX"), Some(Language::Tsx));
        // TypeScript brings JavaScript with it.
        assert_eq!(Language::from_path("a.mjs"), Some(Language::JavaScript));
    }

    #[cfg(feature = "lang-typescript")]
    #[test]
    fn tsx_and_javascript_build_and_color_tags() {
        for language in [Language::Tsx, Language::JavaScript] {
            let spans = Syntax::new(language).highlight("const a = <App title=\"x\" />;\n");
            assert!(
                spans[0].iter().any(|s| s.token == Token::Keyword),
                "{language:?}: {:?}",
                spans[0]
            );
            assert!(
                spans[0].iter().any(|s| s.token == Token::String),
                "{language:?}: {:?}",
                spans[0]
            );
        }
    }

    #[cfg(feature = "lang-ruby")]
    #[test]
    fn ruby_is_colored() {
        let syntax = Syntax::new(Language::Ruby);
        let spans = syntax.highlight("def foo\n  :sym # c\nend\n");
        assert_eq!(spans[0][0].token, Token::Keyword);
        assert!(spans[1].iter().any(|s| s.token == Token::Comment));
    }
}
