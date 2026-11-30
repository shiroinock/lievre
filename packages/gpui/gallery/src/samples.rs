//! Sample texts, shared by the gallery, the line-break report and the React comparison page
//! (gallery/compare reads the same strings from samples.json).

pub const PARAGRAPH: &str = "lievre は、日本語の画面を読みやすく組み立てるための、作者個人の実験的なデザインシステムです。GPUI 0.3.14 の上で、Paper と Ink の2つのテーマを同じトークンから描きます。";

/// Stresses the line-break rules: brackets, small kana, the long vowel mark, punctuation.
pub const KINSOKU: &str = "「行頭に句読点や閉じ括弧が来ないこと」を確かめる。ちょっとしたショートカット（⌘K）は、キャッシュやジャンプのような小書きと長音も入れる。終わりに「かっこ」、読点、句点。";

/// Latin words, numbers and a mono run inside Japanese.
pub const MIXED: &str =
    "差分は 9,000 行の TypeScript でも省略せずに描き、hunk は git diff -U3 の単位で数える。";

pub const HEADING_PALT: &str = "「見出し」と、約物の詰め";

pub const BASE: &str = r#"import { Hunk } from "./hunk";

// 見た印を読み書きする
export function load(path: string): Mark[] {
  const text = readFileSync(path, "utf8");
  return JSON.parse(text).marks;
}

export function save(path: string, marks: Mark[]) {
  const body = JSON.stringify({ version: 1, marks });
  writeFileSync(path, body);
}

export function key(hunk: Hunk): string {
  return sha256(hunk.path + hunk.removed + hunk.added);
}

export function same(a: Mark, b: Mark): boolean {
  return a.key === b.key;
}

export function count(marks: Mark[]): number {
  return marks.length;
}
"#;

pub const HEAD: &str = r#"import { Hunk } from "./hunk";
import { rename } from "node:fs/promises";

// 見た印を読み書きする
export function load(path: string): Mark[] {
  const text = readFileSync(path, "utf8");
  return JSON.parse(text).marks;
}

export async function save(path: string, marks: Mark[]) {
  // 一時ファイルに書いてから名前を替える
  const body = JSON.stringify({ version: 1, marks }, null, 2);
  const tmp = `${path}.tmp`;
  writeFileSync(tmp, body);
  await rename(tmp, path);
}

export function key(hunk: Hunk): string {
  return sha256(hunk.path + hunk.removed + hunk.added);
}

export function same(a: Mark, b: Mark): boolean {
  return a.key === b.key && a.occurrence === b.occurrence;
}

export function count(marks: Mark[]): number {
  return marks.length;
}
"#;

#[cfg(test)]
mod tests {
    /// compare/samples.json (the React side) must show the same texts.
    #[test]
    fn same_as_the_react_page() {
        let json = include_str!("../compare/samples.json");
        for text in [
            super::PARAGRAPH,
            super::KINSOKU,
            super::MIXED,
            super::HEADING_PALT,
        ] {
            assert!(
                json.contains(&format!("\"{text}\"")),
                "compare/samples.json に無い：{text}"
            );
        }
    }
}

/// Hunks of one line, two of them touching (`git diff -U3` would join those, but a caller may
/// hand them over apart), and a hunk of three lines: the gutter's checkbox and "+" must stay
/// inside their own hunk.
pub fn short_hunks() -> lievre_gpui::core::diff::FileDiff {
    use Kind::{Add, Context, Del};
    use lievre_gpui::core::diff::{FileDiff, Hunk, Kind, Row};
    // (kind, hunk, text)
    let lines = [
        (Context, None, r#"import { Hunk } from "./hunk";"#),
        (Context, None, ""),
        (
            Add,
            Some(0),
            r#"import { rename } from "node:fs/promises";"#,
        ),
        (Context, None, ""),
        (Context, None, "export function key(hunk: Hunk) {"),
        (Del, Some(1), "  const text = hunk.path + hunk.added;"),
        (Add, Some(2), "  const text = join(hunk);"),
        (Context, None, "  return sha256(text);"),
        (Context, None, "}"),
        (Context, None, ""),
        (Context, None, "export function count(marks: Mark[]) {"),
        (Del, Some(3), "  return marks.length;"),
        (Add, Some(3), "  // 空の印は数えない"),
        (Add, Some(3), "  return marks.filter(Boolean).length;"),
        (Context, None, "}"),
    ];
    let (mut old, mut new) = (0, 0);
    let rows = lines
        .into_iter()
        .map(|(kind, hunk, text)| {
            old += u32::from(kind != Add);
            new += u32::from(kind != Del);
            Row {
                kind,
                old: (kind != Add).then_some(old),
                new: (kind != Del).then_some(new),
                text: text.into(),
                hunk,
            }
        })
        .collect();
    let hunk = |rows, (old_start, old_len), (new_start, new_len)| Hunk {
        rows,
        old_start,
        old_len,
        new_start,
        new_len,
    };
    FileDiff {
        rows,
        hunks: vec![
            hunk(2..3, (2, 0), (3, 1)),
            hunk(5..6, (5, 1), (5, 0)),
            hunk(6..7, (5, 0), (6, 1)),
            hunk(11..14, (10, 1), (11, 2)),
        ],
    }
}

/// The 9000-line TypeScript file hunk-review's trial drew (hunk-review#1 docs/design.md「試しで
/// 確かめたこと」): 3000 small functions, the same bytes as its old.ts.
pub fn long_ts() -> String {
    (0..3000)
        .map(|i| {
            format!("export function fn{i}(a: number, b: string): string {{\n  return `${{b}}-${{a + {i}}}`;\n}}\n")
        })
        .collect()
}

/// A diff of [`long_ts`] (9000 lines) as hunk-review gets it from git: in every 50 functions one
/// return line is rewritten, a comment is added before another, and a third function is deleted.
/// Returns base, head and the diff, built row by row (no diffing: the rows are known).
pub fn long_diff() -> (String, String, lievre_gpui::core::diff::FileDiff) {
    use lievre_gpui::core::diff::{FileDiff, Kind, Row};
    let mut rows = Vec::new();
    let (mut old, mut new) = (0u32, 0u32);
    let mut push = |rows: &mut Vec<Row>, kind: Kind, text: String| {
        let o = (kind != Kind::Add).then(|| {
            old += 1;
            old
        });
        let n = (kind != Kind::Del).then(|| {
            new += 1;
            new
        });
        rows.push(Row {
            kind,
            old: o,
            new: n,
            text,
            hunk: None,
        });
    };
    for i in 0..3000 {
        let head = format!("export function fn{i}(a: number, b: string): string {{");
        let body = format!("  return `${{b}}-${{a + {i}}}`;");
        match i % 50 {
            7 => {
                push(&mut rows, Kind::Context, head);
                push(&mut rows, Kind::Del, body);
                push(
                    &mut rows,
                    Kind::Add,
                    format!("  return `${{b}}:${{a * {i}}}`;"),
                );
                push(&mut rows, Kind::Context, "}".into());
            }
            23 => {
                push(&mut rows, Kind::Add, format!("// fn{i} は見た印の鍵を作る"));
                push(&mut rows, Kind::Context, head);
                push(&mut rows, Kind::Context, body);
                push(&mut rows, Kind::Context, "}".into());
            }
            41 => {
                push(&mut rows, Kind::Del, head);
                push(&mut rows, Kind::Del, body);
                push(&mut rows, Kind::Del, "}".into());
            }
            _ => {
                push(&mut rows, Kind::Context, head);
                push(&mut rows, Kind::Context, body);
                push(&mut rows, Kind::Context, "}".into());
            }
        }
    }
    let side = |keep: Kind| -> String {
        rows.iter()
            .filter(|r| r.kind != keep)
            .map(|r| format!("{}\n", r.text))
            .collect()
    };
    let (base, head) = (side(Kind::Add), side(Kind::Del));
    (base, head, FileDiff::from_rows(rows, 3))
}

#[cfg(test)]
mod long_diff_tests {
    #[test]
    fn the_long_diff_keeps_both_files() {
        let (base, head, diff) = super::long_diff();
        assert_eq!(base, super::long_ts());
        assert_eq!(
            diff.rows.iter().filter(|r| r.old.is_some()).count(),
            base.lines().count()
        );
        assert_eq!(
            diff.rows.iter().filter(|r| r.new.is_some()).count(),
            head.lines().count()
        );
        assert_eq!(diff.hunks.len(), 180);
    }
}
