//! Japanese line-break rules (JIS X 4051 / JLREQ), checked against the lines a renderer laid out.
//! GPUI breaks lines with ICU4X's UAX #14 segmenter; this checks the result rather than breaking
//! lines itself.

/// Characters that must not start a line (行頭禁則).
pub const NOT_AT_START: &str = "、。，．,.)）」』】〕〉》］｝〙〗ゝゞヽヾ・：；:;！？!?ーぁぃぅぇぉっゃゅょゎゕゖァィゥェォッャュョヮヵヶ…‥";
/// Characters that must not end a line (行末禁則).
pub const NOT_AT_END: &str = "(（「『【〔〈《［｛〘〖";

#[derive(Debug, PartialEq, Eq)]
pub struct Violation {
    /// Index of the line that breaks the rule.
    pub line: usize,
    pub char: char,
    pub at_start: bool,
}

/// Lines as laid out, in order. Leading spaces on a continuation line are ignored.
pub fn check(lines: &[&str]) -> Vec<Violation> {
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if i > 0 {
            if let Some(c) = line.trim_start().chars().next() {
                if NOT_AT_START.contains(c) {
                    out.push(Violation {
                        line: i,
                        char: c,
                        at_start: true,
                    });
                }
            }
        }
        if i + 1 < lines.len() {
            if let Some(c) = line.trim_end().chars().last() {
                if NOT_AT_END.contains(c) {
                    out.push(Violation {
                        line: i,
                        char: c,
                        at_start: false,
                    });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_both_kinds() {
        let v = check(&["これは「", "、テスト"]);
        assert_eq!(v.len(), 2);
        assert!(!v[0].at_start && v[0].char == '「');
        assert!(v[1].at_start && v[1].char == '、');
    }

    #[test]
    fn last_line_may_end_anywhere() {
        assert!(check(&["文。", "終わり「"]).is_empty());
    }
}

const OPENING: &str = "「『（【〔〈《［｛〘〖";
const CLOSING: &str = "」』）】〕〉》］｝〙〗";
const COMMAS: &str = "、。，．";

fn is_punct(c: char) -> bool {
    OPENING.contains(c) || CLOSING.contains(c) || COMMAS.contains(c)
}

/// Byte ranges of the full-width punctuation to set half-width (with the font's `halt`) where two
/// marks meet, as JLREQ and CSS `text-spacing-trim` do: `」、` `」「` `。」` keep one blank, not
/// two. Lievre Sans has `halt` but not the contextual `chws`, so the pairs are found here.
pub fn trim_pairs(text: &str) -> Vec<std::ops::Range<usize>> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut out = Vec::new();
    for w in chars.windows(2) {
        let ((i, a), (j, b)) = (w[0], w[1]);
        if !is_punct(a) || !is_punct(b) {
            continue;
        }
        if CLOSING.contains(a) || COMMAS.contains(a) {
            // The blank after a closing mark or a comma.
            out.push(i..i + a.len_utf8());
        } else if OPENING.contains(b) {
            // The blank before the second of two opening marks.
            out.push(j..j + b.len_utf8());
        }
    }
    out.dedup();
    out
}

#[cfg(test)]
mod trim_tests {
    use super::*;

    #[test]
    fn halves_the_first_of_closing_and_comma() {
        let t = "「かっこ」、読点";
        let r = trim_pairs(t);
        assert_eq!(r.len(), 1);
        assert_eq!(&t[r[0].clone()], "」");
    }

    #[test]
    fn halves_the_second_of_two_openings() {
        let t = "（「引用」）";
        let r: Vec<&str> = trim_pairs(t).into_iter().map(|r| &t[r]).collect();
        assert_eq!(r, ["「", "」"]);
    }
}
