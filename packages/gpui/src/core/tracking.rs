//! Letter spacing (CSS `letter-spacing`), which GPUI has no style for. The text is shaped once as
//! a single line; each cluster then moves right by the spacing of the clusters before it, and
//! lines are broken where ICU4X's line segmenter allows (the same breaker GPUI's own wrapper
//! uses, UAX #14 with the strict rules for Japanese), measuring the spaced widths.
use std::ops::Range;

/// A cluster of the shaped line: where it starts in the text, and its advance without spacing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cluster {
    pub index: usize,
    pub advance: f32,
}

/// The byte offsets in `text` where a line may break (never 0).
pub fn break_indices(text: &str) -> Vec<usize> {
    icu_segmenter::LineSegmenter::new_for_non_complex_scripts(Default::default())
        .segment_str(text)
        .filter(|&i| i > 0)
        .collect()
}

/// The width of `clusters` with `spacing` after each one, as CSS adds it (after the last too).
pub fn width(clusters: &[Cluster], spacing: f32) -> f32 {
    clusters.iter().map(|c| c.advance + spacing).sum()
}

/// Lines as ranges of `clusters`. Breaks at the last allowed break that fits in `wrap`; a run
/// with no allowed break that is wider than the line breaks between clusters (as GPUI does with
/// an oversized word). `None` keeps everything on one line.
pub fn lines(
    clusters: &[Cluster],
    breaks: &[usize],
    spacing: f32,
    wrap: Option<f32>,
) -> Vec<Range<usize>> {
    // A little slack, so a line that fits exactly is not broken by rounding.
    const EPSILON: f32 = 0.01;
    let mut out = Vec::new();
    let mut start = 0;
    let mut line_width = 0.0;
    // (cluster where the next line would start, width before it)
    let mut candidate: Option<(usize, f32)> = None;
    for (k, cluster) in clusters.iter().enumerate() {
        if k > start && breaks.binary_search(&cluster.index).is_ok() {
            candidate = Some((k, line_width));
        }
        let w = cluster.advance + spacing;
        if let Some(wrap) = wrap
            && k > start
            && line_width + w > wrap + EPSILON
        {
            if let Some((at, before)) = candidate.take() {
                out.push(start..at);
                start = at;
                line_width -= before;
            }
            // What is carried over from the last break may still not fit with this cluster
            // (a long word with no break in it): break before this cluster as well.
            if k > start && line_width + w > wrap + EPSILON {
                out.push(start..k);
                start = k;
                line_width = 0.0;
            }
        }
        line_width += w;
    }
    if start < clusters.len() || out.is_empty() {
        out.push(start..clusters.len());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clusters(text: &str, advance: f32) -> Vec<Cluster> {
        text.char_indices()
            .map(|(index, _)| Cluster { index, advance })
            .collect()
    }

    fn split<'a>(text: &'a str, cs: &[Cluster], lines: &[Range<usize>]) -> Vec<&'a str> {
        lines
            .iter()
            .map(|r| {
                let start = cs[r.start].index;
                let end = cs.get(r.end).map_or(text.len(), |c| c.index);
                &text[start..end]
            })
            .collect()
    }

    #[test]
    fn spacing_is_added_after_every_cluster() {
        let cs = clusters("見出し", 22.0);
        // 0.04em at 22px: 0.88px after each of the three, as CSS letter-spacing.
        assert!((width(&cs, 0.88) - (66.0 + 3.0 * 0.88)).abs() < 1e-4);
    }

    #[test]
    fn breaks_by_the_spaced_width() {
        let text = "差分を全文で読む";
        let cs = clusters(text, 20.0);
        let breaks = break_indices(text);
        // 4 clusters fit in 80px without spacing; with 1px each only 3 do.
        assert_eq!(
            split(text, &cs, &lines(&cs, &breaks, 0.0, Some(80.0))),
            ["差分を全", "文で読む"]
        );
        assert_eq!(
            split(text, &cs, &lines(&cs, &breaks, 1.0, Some(80.0))),
            ["差分を", "全文で", "読む"]
        );
    }

    #[test]
    fn keeps_the_strict_kinsoku_rules() {
        // Small kana and the long vowel mark never start a line (ICU's strict rules).
        let text = "キャッシュの「設定」を見る";
        let cs = clusters(text, 10.0);
        let breaks = break_indices(text);
        // From the width the longest unbreakable piece (キャッ) fits in.
        for wrap in 32..=130 {
            let lines = lines(&cs, &breaks, 0.4, Some(wrap as f32));
            let parts = split(text, &cs, &lines);
            assert_eq!(parts.concat(), text);
            let bad = crate::core::kinsoku::check(&parts);
            assert!(bad.is_empty(), "幅 {wrap}: {parts:?} {bad:?}");
        }
    }

    #[test]
    fn a_long_word_after_a_break_is_cut_to_the_width() {
        // 「見出し」 then a Latin word with no break inside it, wider than the line.
        let text = "見出し internationalization";
        let cs = clusters(text, 10.0);
        let breaks = break_indices(text);
        let lines = lines(&cs, &breaks, 1.0, Some(60.0));
        assert_eq!(split(text, &cs, &lines).concat(), text);
        for line in &lines {
            assert!(width(&cs[line.clone()], 1.0) <= 60.0 + 0.01, "{lines:?}");
        }
    }

    #[test]
    fn one_line_without_a_width() {
        let cs = clusters("見出し", 22.0);
        assert_eq!(lines(&cs, &break_indices("見出し"), 0.88, None), [0..3]);
        assert_eq!(lines(&[], &[], 0.88, Some(10.0)), [0..0]);
    }
}
