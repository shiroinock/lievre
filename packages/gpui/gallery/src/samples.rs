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

/// The 9000-line TypeScript file hunk-review's trial drew (hunk-review#1 docs/design.md「試しで
/// 確かめたこと」): 3000 small functions, the same bytes as its old.ts.
pub fn long_ts() -> String {
    (0..3000)
        .map(|i| {
            format!("export function fn{i}(a: number, b: string): string {{\n  return `${{b}}-${{a + {i}}}`;\n}}\n")
        })
        .collect()
}
