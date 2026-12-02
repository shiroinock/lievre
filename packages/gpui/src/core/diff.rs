//! The full-file diff model behind both views. Every line of both files is kept: hunks (-U3)
//! are the unit of the "viewed" mark, never a unit of what is shown.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Context,
    Del,
    Add,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub kind: Kind,
    /// 1-based line in base (Context and Del).
    pub old: Option<u32>,
    /// 1-based line in head (Context and Add).
    pub new: Option<u32>,
    pub text: String,
    /// The hunk whose changed lines this row is part of.
    pub hunk: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk {
    /// First and one-past-last row of the changed lines (the gutter band).
    pub rows: std::ops::Range<usize>,
    /// `-U3` ranges as in `@@ -a,b +c,d @@`.
    pub old_start: u32,
    pub old_len: u32,
    pub new_start: u32,
    pub new_len: u32,
}

impl Hunk {
    pub fn header(&self) -> String {
        format!(
            "@@ -{},{} +{},{} @@",
            self.old_start, self.old_len, self.new_start, self.new_len
        )
    }

    /// The accessible name of the gutter checkbox: the changed lines, not the -U3 context.
    pub fn label(&self, rows: &[Row]) -> String {
        let changed = &rows[self.rows.clone()];
        let range = |lines: Vec<u32>| match (lines.first(), lines.last()) {
            (Some(a), Some(b)) if a == b => format!("{a} 行"),
            (Some(a), Some(b)) => format!("{a}〜{b} 行"),
            _ => "なし".to_string(),
        };
        let old = range(
            changed
                .iter()
                .filter(|r| r.kind == Kind::Del)
                .filter_map(|r| r.old)
                .collect(),
        );
        let new = range(
            changed
                .iter()
                .filter(|r| r.kind == Kind::Add)
                .filter_map(|r| r.new)
                .collect(),
        );
        format!("見た: {old} → {new}")
    }
}

#[derive(Clone, Debug, Default)]
pub struct FileDiff {
    pub rows: Vec<Row>,
    pub hunks: Vec<Hunk>,
}

impl FileDiff {
    /// The diff of rows already in order (every line of both files, deleted lines before added
    /// ones in each run of changes, as git shows them), with the hunks grouped as `git diff
    /// -U<context>` does: changes whose context would touch are one hunk. Each row's `hunk` is
    /// set here.
    pub fn from_rows(mut rows: Vec<Row>, context: usize) -> FileDiff {
        for row in &mut rows {
            row.hunk = None;
        }
        // Group changes whose -U3 context would touch into one hunk.
        let mut hunks: Vec<Hunk> = Vec::new();
        let mut k = 0;
        while k < rows.len() {
            if rows[k].kind == Kind::Context {
                k += 1;
                continue;
            }
            let start = k;
            let mut end = k;
            while end < rows.len() {
                if rows[end].kind != Kind::Context {
                    end += 1;
                    continue;
                }
                let gap = rows[end..]
                    .iter()
                    .take_while(|r| r.kind == Kind::Context)
                    .count();
                if end + gap < rows.len() && gap <= 2 * context {
                    end += gap;
                } else {
                    break;
                }
            }
            let lo = start.saturating_sub(context);
            let hi = (end + context).min(rows.len());
            let span = &rows[lo..hi];
            let old: Vec<u32> = span.iter().filter_map(|r| r.old).collect();
            let new: Vec<u32> = span.iter().filter_map(|r| r.new).collect();
            let index = hunks.len();
            for row in &mut rows[start..end] {
                row.hunk = Some(index);
            }
            // A side with no lines in the hunk starts after its last line before it, as git
            // writes `@@ -5,0 +6,2 @@` (0 when there is none).
            let before =
                |side: fn(&Row) -> Option<u32>| rows[..lo].iter().rev().find_map(side).unwrap_or(0);
            hunks.push(Hunk {
                rows: start..end,
                old_start: old.first().copied().unwrap_or_else(|| before(|r| r.old)),
                old_len: old.len() as u32,
                new_start: new.first().copied().unwrap_or_else(|| before(|r| r.new)),
                new_len: new.len() as u32,
            });
            k = end;
        }
        FileDiff { rows, hunks }
    }

    /// The row that shows `line` (1-based) of head, if it is in the diff.
    pub fn row_of_new(&self, line: u32) -> Option<usize> {
        find_line(&self.rows, line, |r| r.new)
    }

    /// The row that shows `line` (1-based) of base, if it is in the diff.
    pub fn row_of_old(&self, line: u32) -> Option<usize> {
        find_line(&self.rows, line, |r| r.old)
    }
}

/// Rows are in line order on each side (the side's lines only grow), so a binary search over
/// the rows that have the side finds the line.
fn find_line(rows: &[Row], line: u32, side: impl Fn(&Row) -> Option<u32>) -> Option<usize> {
    let (mut lo, mut hi) = (0, rows.len());
    while lo < hi {
        let mid = (lo + hi) / 2;
        // The nearest row at or after `mid` that has the side.
        let Some((at, n)) = (mid..hi).find_map(|i| side(&rows[i]).map(|n| (i, n))) else {
            hi = mid;
            continue;
        };
        match n.cmp(&line) {
            std::cmp::Ordering::Equal => return Some(at),
            std::cmp::Ordering::Less => lo = at + 1,
            std::cmp::Ordering::Greater => hi = mid,
        }
    }
    None
}

/// Line diff by longest common subsequence. Fine for the spike's samples; hunk-review takes
/// git's hunks instead.
pub fn diff(base: &str, head: &str, context: usize) -> FileDiff {
    let a: Vec<&str> = base.lines().collect();
    let b: Vec<&str> = head.lines().collect();
    let (n, m) = (a.len(), b.len());
    let mut lcs = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if a[i] == b[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let mut rows = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && a[i] == b[j] {
            rows.push(Row {
                kind: Kind::Context,
                old: Some(i as u32 + 1),
                new: Some(j as u32 + 1),
                text: a[i].into(),
                hunk: None,
            });
            i += 1;
            j += 1;
        } else if i < n && (j == m || lcs[i + 1][j] >= lcs[i][j + 1]) {
            rows.push(Row {
                kind: Kind::Del,
                old: Some(i as u32 + 1),
                new: None,
                text: a[i].into(),
                hunk: None,
            });
            i += 1;
        } else {
            rows.push(Row {
                kind: Kind::Add,
                old: None,
                new: Some(j as u32 + 1),
                text: b[j].into(),
                hunk: None,
            });
            j += 1;
        }
    }
    // Deleted lines first, then added ones, inside each run of changes (as git shows them).
    let mut k = 0;
    while k < rows.len() {
        if rows[k].kind == Kind::Context {
            k += 1;
            continue;
        }
        let end = rows[k..]
            .iter()
            .position(|r| r.kind == Kind::Context)
            .map_or(rows.len(), |p| k + p);
        rows[k..end].sort_by_key(|r| r.kind == Kind::Add);
        k = end;
    }
    FileDiff::from_rows(rows, context)
}

/// A column of the side-by-side view: base on the left, head on the right.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    /// Base: the context and deleted rows.
    Left,
    /// Head: the context and added rows.
    Right,
}

impl Side {
    pub const BOTH: [Side; 2] = [Side::Left, Side::Right];

    /// Whether a row of `kind` is a line of this side's file.
    pub fn has(self, kind: Kind) -> bool {
        match self {
            Side::Left => kind != Kind::Add,
            Side::Right => kind != Kind::Del,
        }
    }
}

/// One row of the side-by-side view: the row of the diff each column shows. `None` is a filler:
/// no line on this side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitRow {
    pub left: Option<usize>,
    pub right: Option<usize>,
    pub hunk: Option<usize>,
}

impl SplitRow {
    /// The diff's row in the column of `side`.
    pub fn row(&self, side: Side) -> Option<usize> {
        match side {
            Side::Left => self.left,
            Side::Right => self.right,
        }
    }
}

/// For each row of the diff, the split row that shows it (`rows` as [`split`] returns them, for a
/// diff of `count` rows).
pub fn split_positions(rows: &[SplitRow], count: usize) -> Vec<usize> {
    let mut out = vec![0; count];
    for (i, row) in rows.iter().enumerate() {
        for d in Side::BOTH.into_iter().filter_map(|side| row.row(side)) {
            out[d] = i;
        }
    }
    out
}

/// Left base, right head. Context rows sit side by side; inside a run of changes the deleted
/// and added lines are paired top to bottom and the shorter side is padded with fillers.
pub fn split(diff: &FileDiff) -> (Vec<SplitRow>, Vec<std::ops::Range<usize>>) {
    let rows = &diff.rows;
    let mut out = Vec::new();
    let mut hunk_rows: Vec<Option<std::ops::Range<usize>>> = vec![None; diff.hunks.len()];
    let mut k = 0;
    while k < rows.len() {
        if rows[k].kind == Kind::Context {
            out.push(SplitRow {
                left: Some(k),
                right: Some(k),
                // A context row is in no hunk's changed lines (the band below adds the ones
                // between two runs of one hunk), whatever the caller put in `Row::hunk`.
                hunk: None,
            });
            k += 1;
            continue;
        }
        // Hunks that touch (a caller may hand them over) stay apart, each with its own band.
        let end = rows[k..]
            .iter()
            .position(|r| r.kind == Kind::Context || r.hunk != rows[k].hunk)
            .map_or(rows.len(), |p| k + p);
        let dels: Vec<usize> = (k..end).filter(|&i| rows[i].kind == Kind::Del).collect();
        let adds: Vec<usize> = (k..end).filter(|&i| rows[i].kind == Kind::Add).collect();
        for t in 0..dels.len().max(adds.len()) {
            out.push(SplitRow {
                left: dels.get(t).copied(),
                right: adds.get(t).copied(),
                hunk: rows[k].hunk,
            });
        }
        k = end;
    }
    // A hunk's band runs from its first to its last changed split row (context between two
    // runs of the same hunk is inside the band, as in the unified view).
    for (i, row) in out.iter().enumerate() {
        let changed = row.left.is_some_and(|l| rows[l].kind != Kind::Context)
            || row.right.is_some_and(|r| rows[r].kind != Kind::Context);
        if let (Some(h), true) = (row.hunk, changed) {
            let range = hunk_rows[h].get_or_insert(i..i + 1);
            range.end = i + 1;
        }
    }
    // Context rows between two runs of one hunk belong to it too.
    for (h, range) in hunk_rows.iter().enumerate() {
        if let Some(range) = range {
            for row in &mut out[range.clone()] {
                row.hunk = Some(h);
            }
        }
    }
    (
        out,
        hunk_rows.into_iter().map(|r| r.unwrap_or(0..0)).collect(),
    )
}

/// Start and end of the differing middle of two lines (common prefix and suffix removed), in
/// bytes, for the word-level emphasis.
pub fn changed_span(old: &str, new: &str) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
    let prefix = old
        .char_indices()
        .zip(new.chars())
        .take_while(|((_, a), b)| a == b)
        .last()
        .map_or(0, |((i, c), _)| i + c.len_utf8());
    let old_rest = &old[prefix..];
    let new_rest = &new[prefix..];
    let suffix: usize = old_rest
        .chars()
        .rev()
        .zip(new_rest.chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(c, _)| c.len_utf8())
        .sum();
    (
        prefix..old.len() - suffix.min(old_rest.len()),
        prefix..new.len() - suffix.min(new_rest.len()),
    )
}

/// The changed middles of two lines, when at least half of the longer line stays the same.
fn similar_span(old: &str, new: &str) -> Option<(std::ops::Range<usize>, std::ops::Range<usize>)> {
    let (x, y) = changed_span(old, new);
    let kept = old.len() - x.len();
    (kept * 2 >= old.len().max(new.len())).then_some((x, y))
}

/// Word-level emphasis for the split view, where rows are paired by position: only the two
/// lines that sit side by side are compared, so a highlight never points at another row.
pub fn split_emphasis(diff: &FileDiff, split: &[SplitRow]) -> Vec<Option<std::ops::Range<usize>>> {
    let rows = &diff.rows;
    let mut out = vec![None; rows.len()];
    for row in split {
        if let (Some(l), Some(r)) = (row.left, row.right) {
            if rows[l].kind == Kind::Del && rows[r].kind == Kind::Add {
                if let Some((x, y)) = similar_span(&rows[l].text, &rows[r].text) {
                    out[l] = Some(x);
                    out[r] = Some(y);
                }
            }
        }
    }
    out
}

/// The most pairs of lines [`emphasis`] compares in one run of changes.
pub const EMPHASIS_PAIRS: usize = 40_000;

/// Word-level emphasis per row (unified view). In each run of changes, a deleted line is paired with the next
/// added line that keeps at least half of it (common prefix + suffix); unpaired lines get none,
/// so a rewritten line is not painted from end to end.
pub fn emphasis(diff: &FileDiff) -> Vec<Option<std::ops::Range<usize>>> {
    let rows = &diff.rows;
    let mut out = vec![None; rows.len()];
    let mut k = 0;
    while k < rows.len() {
        if rows[k].kind == Kind::Context {
            k += 1;
            continue;
        }
        let end = rows[k..]
            .iter()
            .position(|r| r.kind == Kind::Context || r.hunk != rows[k].hunk)
            .map_or(rows.len(), |p| k + p);
        let dels: Vec<usize> = (k..end).filter(|&i| rows[i].kind == Kind::Del).collect();
        let adds: Vec<usize> = (k..end).filter(|&i| rows[i].kind == Kind::Add).collect();
        // Pairing looks at every deleted line against the added ones: a run of thousands of
        // lines each (a regenerated file) is left without emphasis rather than stall the UI.
        if dels.len().saturating_mul(adds.len()) > EMPHASIS_PAIRS {
            k = end;
            continue;
        }
        let mut next = 0;
        for &d in &dels {
            for (t, &a) in adds.iter().enumerate().skip(next) {
                if let Some((x, y)) = similar_span(&rows[d].text, &rows[a].text) {
                    out[d] = Some(x);
                    out[a] = Some(y);
                    next = t + 1;
                    break;
                }
            }
        }
        k = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl\nm\nn\no\np\n";
    const HEAD: &str = "a\nb\nC\nd\ne\nf\ng\nh\ni\nj\nk\nl\nm\nN1\nN2\no\np\n";

    #[test]
    fn keeps_every_line() {
        let d = diff(BASE, HEAD, 3);
        let olds = d.rows.iter().filter(|r| r.old.is_some()).count();
        let news = d.rows.iter().filter(|r| r.new.is_some()).count();
        assert_eq!((olds, news), (BASE.lines().count(), HEAD.lines().count()));
    }

    #[test]
    fn far_changes_are_two_hunks_near_ones_merge() {
        assert_eq!(diff(BASE, HEAD, 3).hunks.len(), 2);
        assert_eq!(diff(BASE, HEAD, 6).hunks.len(), 1);
    }

    #[test]
    fn hunk_header_and_label() {
        let d = diff(BASE, HEAD, 3);
        assert_eq!(d.hunks[0].header(), "@@ -1,6 +1,6 @@");
        assert_eq!(d.hunks[0].label(&d.rows), "見た: 3 行 → 3 行");
        assert_eq!(d.hunks[1].label(&d.rows), "見た: 14 行 → 14〜15 行");
    }

    #[test]
    fn touching_hunks_stay_apart() {
        let row = |kind, old, new, text: &str, hunk| Row {
            kind,
            old,
            new,
            text: text.into(),
            hunk: Some(hunk),
        };
        let hunk = |rows| Hunk {
            rows,
            old_start: 1,
            old_len: 1,
            new_start: 1,
            new_len: 1,
        };
        let d = FileDiff {
            rows: vec![
                row(Kind::Del, Some(1), None, "let x = 1;", 0),
                row(Kind::Add, None, Some(1), "let x = 2;", 1),
            ],
            hunks: vec![hunk(0..1), hunk(1..2)],
        };
        let (rows, bands) = split(&d);
        assert_eq!(bands, [0..1, 1..2]);
        assert_eq!(
            rows.iter().map(|r| r.hunk).collect::<Vec<_>>(),
            [Some(0), Some(1)]
        );
        // Neither view compares the lines of two hunks for the word emphasis.
        assert_eq!(emphasis(&d), [None, None]);
        assert_eq!(split_emphasis(&d, &rows), [None, None]);
    }

    #[test]
    fn split_pads_the_short_side() {
        let d = diff(BASE, HEAD, 3);
        let (rows, bands) = split(&d);
        // Both files in full: every base line on the left, every head line on the right.
        assert_eq!(
            rows.iter().filter(|r| r.left.is_some()).count(),
            BASE.lines().count()
        );
        assert_eq!(
            rows.iter().filter(|r| r.right.is_some()).count(),
            HEAD.lines().count()
        );
        let filler = rows.iter().position(|r| r.left.is_none()).unwrap();
        assert!(bands[1].contains(&filler));
    }

    #[test]
    fn a_context_row_outside_the_band_is_in_no_hunk_even_if_the_caller_marked_it() {
        let mut d = diff("a\nb\nc\nd\ne\n", "a\nb\nC\nd\ne\n", 3);
        for row in &mut d.rows {
            row.hunk = Some(0);
        }
        let (rows, bands) = split(&d);
        assert_eq!(bands, vec![2..3]);
        for (i, row) in rows.iter().enumerate() {
            assert_eq!(row.hunk, bands[0].contains(&i).then_some(0), "row {i}");
        }
    }

    #[test]
    fn each_side_of_the_split_is_its_file_in_order() {
        let d = diff(BASE, HEAD, 3);
        let (rows, _) = split(&d);
        for (side, file) in [(Side::Left, BASE), (Side::Right, HEAD)] {
            let lines: Vec<&str> = rows
                .iter()
                .filter_map(|r| r.row(side))
                .map(|i| {
                    assert!(side.has(d.rows[i].kind));
                    d.rows[i].text.as_str()
                })
                .collect();
            assert_eq!(lines, file.lines().collect::<Vec<_>>());
        }
        let at = split_positions(&rows, d.rows.len());
        for (i, &s) in at.iter().enumerate() {
            assert!(
                rows[s].left == Some(i) || rows[s].right == Some(i),
                "row {i}"
            );
        }
    }

    #[test]
    fn rewritten_lines_get_no_emphasis() {
        let d = diff("a\nlet x = 1;\nb\n", "a\n// note\nlet x = 2;\nb\n", 3);
        let e = emphasis(&d);
        let note = d.rows.iter().position(|r| r.text == "// note").unwrap();
        let x2 = d.rows.iter().position(|r| r.text == "let x = 2;").unwrap();
        assert_eq!(e[note], None);
        assert_eq!(e[x2], Some(8..9));
    }

    #[test]
    fn split_emphasis_only_compares_rows_side_by_side() {
        // The second deleted line resembles the third added one, but sits beside the second.
        let d = diff(
            "a\nlet x = 1;\nlet y = 1;\nb\n",
            "a\nlet x = 2;\n// note\nlet y = 2;\nb\n",
            3,
        );
        let (split, _) = split(&d);
        let e = split_emphasis(&d, &split);
        let y1 = d.rows.iter().position(|r| r.text == "let y = 1;").unwrap();
        let note = d.rows.iter().position(|r| r.text == "// note").unwrap();
        assert_eq!((e[y1].clone(), e[note].clone()), (None, None));
        // The unified view pairs them by likeness instead.
        assert!(emphasis(&d)[y1].is_some());
    }

    #[test]
    fn from_rows_groups_hunks_as_diff_does() {
        let d = diff(BASE, HEAD, 3);
        let again = FileDiff::from_rows(d.rows.clone(), 3);
        assert_eq!(again.hunks, d.hunks);
        assert_eq!(again.rows, d.rows);
    }

    #[test]
    fn an_empty_side_starts_after_its_last_line_as_git_writes() {
        // git diff -U0 of a 2-line addition after line 5: @@ -5,0 +6,2 @@
        let d = diff("1\n2\n3\n4\n5\n6\n", "1\n2\n3\n4\n5\nA\nB\n6\n", 0);
        assert_eq!(d.hunks[0].header(), "@@ -5,0 +6,2 @@");
        let d = diff("1\n2\n3\n4\n5\n6\n", "1\n2\n6\n", 0);
        assert_eq!(d.hunks[0].header(), "@@ -3,3 +2,0 @@");
        let d = diff("", "a\n", 3);
        assert_eq!(d.hunks[0].header(), "@@ -0,0 +1,1 @@");
    }

    #[test]
    fn rows_are_found_by_either_line_number() {
        let d = diff(BASE, HEAD, 3);
        let n1 = d.rows.iter().position(|r| r.text == "N1").unwrap();
        assert_eq!(d.row_of_new(14), Some(n1));
        let n = d.rows.iter().position(|r| r.text == "n").unwrap();
        assert_eq!(d.row_of_old(14), Some(n));
        assert_eq!(d.rows[d.row_of_old(3).unwrap()].text, "c");
        assert_eq!(d.rows[d.row_of_new(3).unwrap()].text, "C");
        for line in 1..=17 {
            assert_eq!(d.rows[d.row_of_new(line).unwrap()].new, Some(line));
        }
        assert_eq!((d.row_of_new(18), d.row_of_old(0)), (None, None));
    }

    #[test]
    fn a_huge_run_of_changes_gets_no_emphasis() {
        let base: String = (0..300).map(|i| format!("let a{i} = 1;\n")).collect();
        let head: String = (0..300).map(|i| format!("let a{i} = 2;\n")).collect();
        let d = diff(&base, &head, 3);
        assert!(emphasis(&d).iter().all(|e| e.is_none()));
        let d = diff("let a = 1;\n", "let a = 2;\n", 3);
        assert!(emphasis(&d).iter().any(|e| e.is_some()));
    }

    #[test]
    fn changed_span_is_the_middle() {
        let (a, b) = changed_span("let x = old_value;", "let x = new_value;");
        assert_eq!(
            (&"let x = old_value;"[a], &"let x = new_value;"[b]),
            ("old", "new")
        );
    }
}
