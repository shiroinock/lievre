//! The renderer-free part of CodeView (hunk-review#1 L0): positions, the selection, the text it
//! copies, and the runs a line is drawn in (syntax colors cut by the selection).
use std::ops::Range;

use crate::core::syntax::{Span, Token};

/// A place in the text: a line (from 0) and a byte offset in that line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

impl Position {
    pub fn new(line: usize, column: usize) -> Self {
        Self { line, column }
    }
}

/// What the pointer pressed, from `anchor` to `head` (either way round).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    pub anchor: Position,
    pub head: Position,
}

impl Selection {
    pub fn caret(at: Position) -> Self {
        Self {
            anchor: at,
            head: at,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }

    /// Start and end, in text order.
    pub fn ordered(&self) -> (Position, Position) {
        if self.anchor <= self.head {
            (self.anchor, self.head)
        } else {
            (self.head, self.anchor)
        }
    }

    /// The bytes of `line` that are selected, for a line `len` bytes long. A line the selection
    /// runs through (not its last) is selected to its end.
    pub fn range_in(&self, line: usize, len: usize) -> Option<Range<usize>> {
        let (start, end) = self.ordered();
        if self.is_empty() || line < start.line || line > end.line {
            return None;
        }
        let a = if line == start.line {
            start.column.min(len)
        } else {
            0
        };
        let b = if line == end.line {
            end.column.min(len)
        } else {
            len
        };
        (a < b || line < end.line).then_some(a..b.max(a))
    }

    /// The selected text, lines joined with `\n`.
    pub fn text<S: AsRef<str>>(&self, lines: &[S]) -> String {
        self.text_where(lines, |_| true)
    }

    /// The selected text of only the lines `keep` allows (one side of a side-by-side diff), joined
    /// with `\n`; the others are passed over as if they were not there.
    pub fn text_where<S: AsRef<str>>(&self, lines: &[S], keep: impl Fn(usize) -> bool) -> String {
        let (start, end) = self.ordered();
        let mut out = String::new();
        let Some(last) = lines.len().checked_sub(1) else {
            return out;
        };
        // A selection past the last line ends at the end of the last line.
        let end_line = end.line.min(last);
        let mut first = true;
        for line in (start.line..=end_line).filter(|&line| keep(line)) {
            if !std::mem::take(&mut first) {
                out.push('\n');
            }
            let text = lines[line].as_ref();
            if let Some(range) = self.range_in(line, text.len()) {
                out.push_str(&text[clamp(text, range.start)..clamp(text, range.end)]);
            }
        }
        out
    }
}

/// How many columns a tab stands for.
pub const TAB: usize = 4;

/// Where a line's bytes are once its tabs are drawn as spaces (GPUI's text does not expand
/// tabs). Positions the user sees are in the drawn text; positions the owner gets are in the
/// source, so a press or a copy is never off by the expansion.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tabs {
    /// For each source byte (and the end), its byte in the drawn text. Empty for a line with no
    /// tab, where both are the same.
    map: Vec<usize>,
}

impl Tabs {
    /// The drawn text of `source` (each tab up to the next multiple of [`TAB`] cells, counting a
    /// wide character such as 日 as two, as the mono face draws it) and the map back.
    pub fn expand(source: &str) -> (String, Tabs) {
        if !source.contains('\t') {
            return (source.to_string(), Tabs::default());
        }
        let mut out = String::with_capacity(source.len() + 8);
        let mut map = Vec::with_capacity(source.len() + 1);
        let mut column = 0;
        for c in source.chars() {
            let at = out.len();
            map.extend(std::iter::repeat_n(at, c.len_utf8()));
            if c == '\t' {
                let n = TAB - column % TAB;
                out.extend(std::iter::repeat_n(' ', n));
                column += n;
            } else {
                out.push(c);
                column += unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
            }
        }
        map.push(out.len());
        (out, Tabs { map })
    }

    /// A source byte's place in the drawn text.
    pub fn shown(&self, source: usize) -> usize {
        if self.map.is_empty() {
            source
        } else {
            self.map[source.min(self.map.len() - 1)]
        }
    }

    /// The source byte drawn at or just before `shown` (inside a tab: the tab itself).
    pub fn source(&self, shown: usize) -> usize {
        if self.map.is_empty() {
            shown
        } else {
            // Every byte of a character maps to the same place: go back to its first byte.
            let i = self.map.partition_point(|&s| s <= shown).saturating_sub(1);
            self.map.partition_point(|&s| s < self.map[i])
        }
    }
}

/// The nearest char boundary at or before `i`.
fn clamp(text: &str, i: usize) -> usize {
    let mut i = i.min(text.len());
    while !text.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// One run of a line to draw: its bytes, its syntax token (none: the default color), whether
/// it is selected, and whether it is the changed middle of a diff line (the word emphasis).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub range: Range<usize>,
    pub token: Option<Token>,
    pub selected: bool,
    pub emphasized: bool,
}

/// The runs of a line `text`: the syntax spans, cut where the selection and the emphasis start
/// and end. Only runs with a color, the selection or the emphasis are returned; the rest is
/// drawn in the default color.
pub fn runs(
    text: &str,
    spans: &[Span],
    selected: Option<Range<usize>>,
    emphasis: Option<Range<usize>>,
) -> Vec<Run> {
    let selected = selected.map(|r| clamp(text, r.start)..clamp(text, r.end));
    let emphasis = emphasis.map(|r| clamp(text, r.start)..clamp(text, r.end));
    let mut cuts: Vec<usize> = vec![0, text.len()];
    for span in spans {
        cuts.push(clamp(text, span.range.start));
        cuts.push(clamp(text, span.range.end));
    }
    for r in selected.iter().chain(&emphasis) {
        cuts.push(r.start);
        cuts.push(r.end);
    }
    cuts.sort_unstable();
    cuts.dedup();
    let mut out: Vec<Run> = Vec::new();
    for pair in cuts.windows(2) {
        let range = pair[0]..pair[1];
        if range.is_empty() {
            continue;
        }
        let token = spans
            .iter()
            .find(|s| s.range.start <= range.start && range.end <= s.range.end)
            .map(|s| s.token);
        let inside = |r: &Option<Range<usize>>| {
            r.as_ref()
                .is_some_and(|r| r.start <= range.start && range.end <= r.end)
        };
        let (is_selected, is_emphasized) = (inside(&selected), inside(&emphasis));
        if token.is_none() && !is_selected && !is_emphasized {
            continue;
        }
        match out.last_mut() {
            Some(last)
                if last.range.end == range.start
                    && last.token == token
                    && last.selected == is_selected
                    && last.emphasized == is_emphasized =>
            {
                last.range.end = range.end
            }
            _ => out.push(Run {
                range,
                token,
                selected: is_selected,
                emphasized: is_emphasized,
            }),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sel(a: (usize, usize), b: (usize, usize)) -> Selection {
        Selection {
            anchor: Position::new(a.0, a.1),
            head: Position::new(b.0, b.1),
        }
    }

    #[test]
    fn a_selection_covers_whole_middle_lines() {
        let s = sel((2, 3), (0, 1)); // dragged upwards
        assert_eq!(s.range_in(0, 5), Some(1..5));
        assert_eq!(s.range_in(1, 0), Some(0..0)); // an empty line in the middle
        assert_eq!(s.range_in(2, 5), Some(0..3));
        assert_eq!(s.range_in(3, 5), None);
        assert_eq!(Selection::caret(Position::new(1, 1)).range_in(1, 5), None);
    }

    #[test]
    fn the_selected_text_keeps_the_line_breaks() {
        let lines = ["const a = 1;", "", "日本語の行"];
        assert_eq!(sel((0, 6), (2, 6)).text(&lines), "a = 1;\n\n日本");
        // A column inside a character is taken back to its start.
        assert_eq!(sel((2, 0), (2, 4)).text(&lines), "日");
    }

    #[test]
    fn a_selection_past_the_end_stops_at_the_last_line() {
        assert_eq!(sel((0, 0), (5, 0)).text::<&str>(&[]), "");
        assert_eq!(sel((0, 1), (9, 0)).text(&["ab", "cd"]), "b\ncd");
    }

    #[test]
    fn the_text_of_some_lines_passes_over_the_others() {
        let lines = ["ab", "XX", "cd", "YY"];
        let kept = |line: usize| line.is_multiple_of(2);
        assert_eq!(sel((0, 1), (2, 1)).text_where(&lines, kept), "b\nc");
        // The last line of the selection is one that is passed over: no break after the one before.
        assert_eq!(sel((0, 0), (3, 1)).text_where(&lines, kept), "ab\ncd");
        assert_eq!(sel((2, 0), (0, 2)).text_where(&lines, kept), "\n");
    }

    #[test]
    fn tabs_are_drawn_as_spaces_and_mapped_back() {
        let (shown, tabs) = Tabs::expand("\tif x {\n");
        assert_eq!(shown, "    if x {\n");
        assert_eq!(tabs.shown(1), 4);
        assert_eq!(tabs.source(4), 1);
        // Inside the spaces of a tab is the tab.
        assert_eq!(tabs.source(2), 0);
        let (shown, tabs) = Tabs::expand("ab\tc");
        assert_eq!(shown, "ab  c");
        assert_eq!((tabs.shown(3), tabs.source(4)), (4, 3));
        // A press on a wide character after a tab is its first byte, not its last.
        let (shown, tabs) = Tabs::expand("\t// 日本");
        assert_eq!(shown, "    // 日本");
        assert_eq!((tabs.source(7), tabs.source(10), tabs.source(8)), (4, 7, 4));
        // A wide character takes two cells, so the tab after it reaches the next stop.
        let (shown, tabs) = Tabs::expand("日本\tx");
        assert_eq!(shown, "日本    x");
        assert_eq!(tabs.source(10), 7);
        let (shown, tabs) = Tabs::expand("plain");
        assert_eq!(
            (shown.as_str(), tabs.shown(3), tabs.source(3)),
            ("plain", 3, 3)
        );
    }

    #[test]
    fn runs_cut_at_the_emphasis_too() {
        let text = "let x = 1;";
        let spans = [Span {
            range: 0..3,
            token: Token::Keyword,
        }];
        let runs = runs(text, &spans, Some(0..2), Some(8..9));
        assert_eq!(
            runs.iter()
                .map(|r| (r.range.clone(), r.selected, r.emphasized))
                .collect::<Vec<_>>(),
            [
                (0..2, true, false),
                (2..3, false, false),
                (8..9, false, true)
            ]
        );
    }

    #[test]
    fn runs_cut_colors_at_the_selection() {
        let text = "let ab = 1;";
        let spans = [
            Span {
                range: 0..3,
                token: Token::Keyword,
            },
            Span {
                range: 9..10,
                token: Token::Number,
            },
        ];
        let runs = runs(text, &spans, Some(2..6), None);
        assert_eq!(
            runs,
            [
                Run {
                    range: 0..2,
                    token: Some(Token::Keyword),
                    selected: false,
                    emphasized: false
                },
                Run {
                    range: 2..3,
                    token: Some(Token::Keyword),
                    selected: true,
                    emphasized: false
                },
                Run {
                    range: 3..6,
                    token: None,
                    selected: true,
                    emphasized: false
                },
                Run {
                    range: 9..10,
                    token: Some(Token::Number),
                    selected: false,
                    emphasized: false
                },
            ]
        );
    }
}
