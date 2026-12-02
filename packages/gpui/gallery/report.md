# lievre-gpui の測定

`lievre-gpui-gallery --report` が書き出したもの。手で直さない。

## 書体

- `Lievre Sans`：読めた
- `Lievre Term JP`：読めた

和文と欧文の切り替え（shape した run ごとの書体）：

| 指定 | run |
|---|---|
| Lievre Sans → … | `Lievre Sans`「差分は 9,000 行の TypeScript でも省略せずに描き、hunk は git diff -U3 の単位で数える。」 |
| Lievre Term JP → … | `Lievre Term JP`「hunk 3/11 見た 12:04」 |
| Menlo → Lievre Sans → … | `（cascade）`「差分は」 `Menlo`「9,000」 `（cascade）`「行の」 `Menlo`「TypeScript」 `（cascade）`「でも省略せずに描き、」 `Menlo`「hunk」 `（cascade）`「は」 `Menlo`「git diff -U3」 `（cascade）`「の単位で数える。」 |

## 行の高さと字面の中央

GPUI は行の箱の上下に (行の高さ − ascent − descent) / 2 を置く（CSS の半行送りと同じ）。日本語の字面の枠（-0.12〜0.88em）の中央はベースラインの 0.38em 上。その中央と行の箱の中央の差を測った（DESIGN.md「余白と配置」4 の基準は 0.8px 以内）。

| 書体 | 字の大きさ | 行の高さ | ascent | descent | 中央の差 |
|---|--:|--:|--:|--:|--:|
| Lievre Sans | 16 | 28 | 1.130em | 0.370em | +0.00px |
| Lievre Sans | 14 | 24 | 1.130em | 0.370em | +0.00px |
| Lievre Sans（操作） | 14 | 20 | 1.130em | 0.370em | +0.00px |
| Lievre Sans（見出し） | 22 | 32 | 1.130em | 0.370em | +0.00px |
| Lievre Term JP | 14.4 | 24 | 0.980em | 0.220em | -0.00px |

## 折り返しと禁則

段落を 16px で、幅を 96px から 480px まで 4px ずつ変えて GPUI に折り返させ、行頭禁則（`、。」ー` と小書きの仮名など）と行末禁則（`「（` など）を `src/core/kinsoku.rs` で数えた。

| 文 | 幅の数 | 禁則を破った幅 | 例 |
|---|--:|--:|---|
| 段落 | 97 | 0 | なし |
| 禁則の試し | 97 | 0 | なし |
| 和欧混植 | 97 | 0 | なし |

208px（13字）での折り返し：

```text
「行頭に句読点や閉じ括弧が
来ないこと」を確かめる。
ちょっとしたショートカット
（⌘K）は、キャッシュや
ジャンプのような小書きと長
音も入れる。終わりに「かっ
こ」、読点、句点。
```

## コントラスト

`packages/tokens/contrast-rules.json` の組を、配色とテーマごとに測った（WCAG 2.x）。太字は下限に届かないもの。

| 前 | 地 | 限り | 何 | lievre paper | lievre ink | slate paper | slate ink |
|---|---|--:|---|--:|--:|--:|--:|
| `text` | `bg` | 4.5 | 文字 | 15.73 | 16.57 | 15.46 | 16.55 |
| `text` | `surface` | 4.5 | 文字 | 16.73 | 15.38 | 16.46 | 15.30 |
| `text` | `surface-raised` | 4.5 | 文字 | 17.29 | 13.85 | 17.03 | 13.69 |
| `text` | `surface-sunken` | 4.5 | 文字 | 14.39 | 17.05 | 14.24 | 17.02 |
| `muted` | `bg` | 4.5 | 文字 | 7.15 | 9.92 | 7.08 | 9.89 |
| `muted` | `surface` | 4.5 | 文字 | 7.60 | 9.21 | 7.54 | 9.15 |
| `muted` | `surface-raised` | 4.5 | 文字 | 7.86 | 8.29 | 7.80 | 8.19 |
| `muted` | `surface-sunken` | 4.5 | 文字 | 6.54 | 10.21 | 6.52 | 10.18 |
| `subtle` | `bg` | 4.5 | 文字 | 5.51 | 8.23 | 5.44 | 8.26 |
| `subtle` | `surface` | 4.5 | 文字 | 5.86 | 7.64 | 5.79 | 7.64 |
| `subtle` | `surface-raised` | 4.5 | 文字 | 6.06 | 6.88 | 5.99 | 6.83 |
| `subtle` | `surface-sunken` | 4.5 | 文字 | 5.04 | 8.46 | 5.01 | 8.50 |
| `success` | `success-soft` | 4.5 | 状態の文字 | 5.48 | 7.79 | 5.48 | 7.79 |
| `warning` | `warning-soft` | 4.5 | 状態の文字 | 5.61 | 7.88 | 5.61 | 7.88 |
| `danger` | `danger-soft` | 4.5 | 状態の文字 | 5.42 | 7.05 | 5.42 | 7.05 |
| `info` | `info-soft` | 4.5 | 状態の文字 | 6.70 | 7.08 | 6.70 | 7.08 |
| `success` | `bg` | 4.5 | 状態の文字 | 5.86 | 11.13 | 5.85 | 11.06 |
| `success` | `surface` | 4.5 | 状態の文字 | 6.24 | 10.33 | 6.23 | 10.22 |
| `success` | `surface-raised` | 4.5 | 状態の文字 | 6.45 | 9.30 | 6.45 | 9.15 |
| `success` | `surface-sunken` | 4.5 | 状態の文字 | 5.37 | 11.45 | 5.39 | 11.37 |
| `warning` | `bg` | 4.5 | 状態の文字 | 6.06 | 11.58 | 6.04 | 11.50 |
| `warning` | `surface` | 4.5 | 状態の文字 | 6.44 | 10.75 | 6.44 | 10.64 |
| `warning` | `surface-raised` | 4.5 | 状態の文字 | 6.66 | 9.68 | 6.66 | 9.52 |
| `warning` | `surface-sunken` | 4.5 | 状態の文字 | 5.54 | 11.92 | 5.57 | 11.83 |
| `danger` | `bg` | 4.5 | 状態の文字 | 5.95 | 9.59 | 5.94 | 9.53 |
| `danger` | `surface` | 4.5 | 状態の文字 | 6.32 | 8.90 | 6.32 | 8.81 |
| `danger` | `surface-raised` | 4.5 | 状態の文字 | 6.54 | 8.02 | 6.54 | 7.88 |
| `danger` | `surface-sunken` | 4.5 | 状態の文字 | 5.44 | 9.87 | 5.47 | 9.80 |
| `info` | `bg` | 4.5 | 状態の文字 | 7.27 | 9.89 | 7.25 | 9.82 |
| `info` | `surface` | 4.5 | 状態の文字 | 7.73 | 9.18 | 7.73 | 9.08 |
| `info` | `surface-raised` | 4.5 | 状態の文字 | 7.99 | 8.27 | 7.99 | 8.13 |
| `info` | `surface-sunken` | 4.5 | 状態の文字 | 6.65 | 10.18 | 6.68 | 10.10 |
| `focus` | `surface` | 3 | フォーカス | 8.76 | 8.79 | 7.89 | 8.85 |
| `focus` | `surface-raised` | 3 | フォーカス | 9.06 | 7.92 | 8.16 | 7.92 |
| `focus` | `surface-sunken` | 3 | フォーカス | 7.54 | 9.75 | 6.82 | 9.85 |
| `focus` | `accent-soft` | 3 | フォーカス | 7.49 | 6.55 | 6.75 | 6.48 |
| `focus` | `selected` | 3 | フォーカス | 6.49 | 5.20 | 5.90 | 5.08 |
| `focus` | `bg` | 3 | フォーカス | 8.24 | 9.47 | 7.41 | 9.57 |
| `text` | `selected` | 4.5 | 選択の行の文字 | 12.39 | 9.10 | 12.31 | 8.79 |
| `muted` | `selected` | 4.5 | 選択の行の文字 | 5.63 | 5.45 | 5.64 | 5.25 |
| `accent` | `selected` | 4.5 | 選択の行の文字 | 6.49 | 5.20 | 5.90 | 5.08 |
| `selected` | `surface` | 1.3 | 選択の面の差 | 1.35 | 1.69 | 1.34 | 1.74 |
| `selected` | `bg` | 1.25 | 選択の面の差 | 1.27 | 1.82 | 1.26 | 1.88 |
| `selected` | `surface-sunken` | 1.15 | 選択の面の差 | 1.16 | 1.87 | 1.16 | 1.94 |
| `selected` | `surface-raised` | 1.3 | 選択の面の差 | 1.40 | 1.52 | 1.38 | 1.56 |
| `muted` | `accent-soft` | 4.5 | メニューの説明 | 6.50 | 6.86 | 6.46 | 6.70 |
| `muted` | `danger-soft` | 4.5 | メニューの説明 | 6.51 | 7.29 | 6.47 | 7.32 |
| `surface` | `muted` | 4.5 | 強いバッジ | 7.60 | 9.21 | 7.54 | 9.15 |
| `surface` | `success` | 4.5 | 強いバッジ | 6.24 | 10.33 | 6.23 | 10.22 |
| `surface` | `warning` | 4.5 | 強いバッジ | 6.44 | 10.75 | 6.44 | 10.64 |
| `surface` | `danger` | 4.5 | 強いバッジ | 6.32 | 8.90 | 6.32 | 8.81 |
| `surface` | `info` | 4.5 | 強いバッジ | 7.73 | 9.18 | 7.73 | 9.08 |
| `accent` | `surface-sunken` | 3 | プログレスバー | 7.54 | 9.75 | 6.82 | 9.85 |
| `success` | `surface-sunken` | 3 | プログレスバー | 5.37 | 11.45 | 5.39 | 11.37 |
| `danger` | `surface-sunken` | 3 | プログレスバー | 5.44 | 9.87 | 5.47 | 9.80 |
| `muted` | `success-soft` | 3 | 知らせの中の操作 | 6.68 | 6.94 | 6.63 | 6.97 |
| `border-strong` | `success-soft` | 3 | 知らせの中の操作 | 3.17 | 3.15 | 3.13 | 3.22 |
| `focus` | `success-soft` | 3 | 知らせの中の操作 | 7.70 | 6.63 | 6.94 | 6.74 |
| `muted` | `warning-soft` | 3 | 知らせの中の操作 | 6.62 | 6.75 | 6.58 | 6.78 |
| `border-strong` | `warning-soft` | 3 | 知らせの中の操作 | 3.14 | 3.07 | 3.11 | 3.13 |
| `focus` | `warning-soft` | 3 | 知らせの中の操作 | 7.63 | 6.45 | 6.88 | 6.56 |
| `muted` | `danger-soft` | 3 | 知らせの中の操作 | 6.51 | 7.29 | 6.47 | 7.32 |
| `border-strong` | `danger-soft` | 3 | 知らせの中の操作 | 3.09 | 3.31 | 3.06 | 3.38 |
| `focus` | `danger-soft` | 3 | 知らせの中の操作 | 7.51 | 6.96 | 6.76 | 7.08 |
| `muted` | `info-soft` | 3 | 知らせの中の操作 | 6.59 | 7.11 | 6.54 | 7.13 |
| `border-strong` | `info-soft` | 3 | 知らせの中の操作 | 3.12 | 3.23 | 3.09 | 3.29 |
| `focus` | `info-soft` | 3 | 知らせの中の操作 | 7.59 | 6.78 | 6.84 | 6.90 |
| `border-strong` | `surface` | 3 | 操作の輪郭 | 3.60 | 4.18 | 3.56 | 4.22 |
| `border-strong` | `surface-raised` | 3 | 操作の輪郭 | 3.72 | 3.77 | 3.69 | 3.78 |
| `border-strong` | `surface-sunken` | 3 | 操作の輪郭 | 3.10 | 4.64 | 3.08 | 4.70 |
| `accent` | `bg` | 3 | 選んだタブの線 | 8.24 | 9.47 | 7.41 | 9.57 |
| `text` | `success-soft` | 4.5 | 差分の行の文字 | 14.70 | 11.59 | 14.48 | 11.65 |
| `text` | `danger-soft` | 4.5 | 差分の行の文字 | 14.33 | 12.18 | 14.11 | 12.24 |
| `subtle` | `success-soft` | 4.5 | 差分の行の文字 | 5.15 | 5.75 | 5.09 | 5.82 |
| `subtle` | `danger-soft` | 4.5 | 差分の行の文字 | 5.02 | 6.05 | 4.97 | 6.11 |
| `diff-filler` | `surface-raised` | 1.2 | 差分の空の行の面の差 | 1.46 | 1.26 | 1.47 | 1.27 |
| `diff-filler` | `success-soft` | 1.2 | 差分の空の行の面の差 | 1.24 | 1.50 | 1.25 | 1.50 |
| `diff-filler` | `danger-soft` | 1.2 | 差分の空の行の面の差 | 1.21 | 1.43 | 1.22 | 1.42 |
| `on-accent` | `accent` | 4.5 | 主な操作の文字 | 9.06 | 8.73 | 8.16 | 8.76 |
| `on-accent` | `accent-hover` | 4.5 | 主な操作の文字 | 11.97 | 11.44 | 11.03 | 11.40 |
| `on-danger` | `danger` | 4.5 | 危ない操作の文字 | 6.54 | 9.09 | 6.54 | 9.09 |
| `on-frame` | `frame` | 4.5 | 枠の文字 | 9.06 | 16.09 | 8.11 | 15.69 |
| `frame-muted` | `frame` | 4.5 | 枠の文字 | 6.52 | 10.20 | 5.91 | 10.07 |
| `on-frame` | `frame-hover` | 4.5 | 枠の文字 | 7.55 | 13.25 | 6.75 | 12.72 |
| `frame-muted` | `frame-hover` | 4.5 | 枠の文字 | 5.44 | 8.40 | 4.92 | 8.16 |
| `on-frame` | `frame-inset` | 4.5 | 枠の文字 | 11.97 | 18.01 | 11.02 | 17.72 |
| `frame-muted` | `frame-inset` | 4.5 | 枠の文字 | 8.62 | 11.42 | 8.03 | 11.36 |
| `on-frame-selected` | `frame-selected` | 4.5 | 枠の文字 | 11.97 | 12.37 | 11.02 | 12.14 |
| `frame-selected` | `frame` | 3 | 枠の選択 | 9.06 | 12.37 | 8.11 | 12.14 |
| `on-frame` | `frame` | 3 | 枠のフォーカス | 9.06 | 16.09 | 8.11 | 15.69 |
| `frame-selected` | `frame-hover` | 3 | 枠の選択 | 7.55 | 10.19 | 6.75 | 9.84 |
| `on-frame` | `frame-hover` | 3 | 枠のフォーカス | 7.55 | 13.25 | 6.75 | 12.72 |
| `frame-line` | `frame` | >1.2 | 枠の線 | 1.78 | 1.61 | 1.72 | 1.63 |
| `accent` | `surface` | 4.5 | 端末の強調の文字 | 8.76 | 8.79 | 7.89 | 8.85 |
| `success` | `selected` | 4.5 | 端末の選択の行 | 4.62 | 6.11 | 4.66 | 5.87 |
| `warning` | `selected` | 4.5 | 端末の選択の行 | 4.77 | 6.36 | 4.81 | 6.11 |
| `danger` | `selected` | 4.5 | 端末の選択の行 | 4.68 | 5.27 | 4.73 | 5.06 |
| `frame` | `bg` | ≤1.5 | 暗いテーマの枠 | — | 1.19 | — | 1.21 |
| `frame` | `surface` | ≤1.25 | 暗いテーマの枠 | — | 1.10 | — | 1.12 |
| `code-keyword` | `surface-raised` | >4.5 | コードの色分け | 6.93 | 8.44 | 6.93 | 8.29 |
| `code-keyword` | `success-soft` | >4.5 | コードの色分け | 5.89 | 7.06 | 5.89 | 7.06 |
| `code-keyword` | `danger-soft` | >4.5 | コードの色分け | 5.74 | 7.42 | 5.74 | 7.42 |
| `code-keyword` | `selected` | >4.5 | コードの色分け | 4.96 | 5.54 | 5.01 | 5.32 |
| `code-string` | `surface-raised` | >4.5 | コードの色分け | 6.93 | 8.43 | 6.93 | 8.28 |
| `code-string` | `success-soft` | >4.5 | コードの色分け | 5.89 | 7.05 | 5.89 | 7.05 |
| `code-string` | `danger-soft` | >4.5 | コードの色分け | 5.74 | 7.41 | 5.74 | 7.41 |
| `code-string` | `selected` | >4.5 | コードの色分け | 4.96 | 5.53 | 5.01 | 5.32 |
| `code-number` | `surface-raised` | >4.5 | コードの色分け | 6.96 | 8.46 | 6.96 | 8.32 |
| `code-number` | `success-soft` | >4.5 | コードの色分け | 5.92 | 7.08 | 5.92 | 7.08 |
| `code-number` | `danger-soft` | >4.5 | コードの色分け | 5.77 | 7.44 | 5.77 | 7.44 |
| `code-number` | `selected` | >4.5 | コードの色分け | 4.98 | 5.56 | 5.03 | 5.34 |
| `code-comment` | `surface-raised` | >4.5 | コードの色分け | 6.93 | 8.43 | 6.93 | 8.29 |
| `code-comment` | `success-soft` | >4.5 | コードの色分け | 5.89 | 7.05 | 5.89 | 7.05 |
| `code-comment` | `danger-soft` | >4.5 | コードの色分け | 5.74 | 7.41 | 5.74 | 7.41 |
| `code-comment` | `selected` | >4.5 | コードの色分け | 4.96 | 5.53 | 5.01 | 5.32 |
| `code-function` | `surface-raised` | >4.5 | コードの色分け | 6.93 | 8.45 | 6.93 | 8.31 |
| `code-function` | `success-soft` | >4.5 | コードの色分け | 5.89 | 7.07 | 5.89 | 7.07 |
| `code-function` | `danger-soft` | >4.5 | コードの色分け | 5.74 | 7.43 | 5.74 | 7.43 |
| `code-function` | `selected` | >4.5 | コードの色分け | 4.96 | 5.55 | 5.01 | 5.33 |
| `code-type` | `surface-raised` | >4.5 | コードの色分け | 6.94 | 8.46 | 6.94 | 8.32 |
| `code-type` | `success-soft` | >4.5 | コードの色分け | 5.90 | 7.08 | 5.90 | 7.08 |
| `code-type` | `danger-soft` | >4.5 | コードの色分け | 5.76 | 7.44 | 5.76 | 7.44 |
| `code-type` | `selected` | >4.5 | コードの色分け | 4.97 | 5.55 | 5.02 | 5.34 |
| `code-constant` | `surface-raised` | >4.5 | コードの色分け | 6.94 | 8.44 | 6.94 | 8.29 |
| `code-constant` | `success-soft` | >4.5 | コードの色分け | 5.90 | 7.06 | 5.90 | 7.06 |
| `code-constant` | `danger-soft` | >4.5 | コードの色分け | 5.75 | 7.42 | 5.75 | 7.42 |
| `code-constant` | `selected` | >4.5 | コードの色分け | 4.97 | 5.54 | 5.01 | 5.32 |
| `code-variable` | `surface-raised` | >4.5 | コードの色分け | 17.29 | 13.85 | 17.03 | 13.69 |
| `code-variable` | `success-soft` | >4.5 | コードの色分け | 14.70 | 11.59 | 14.48 | 11.65 |
| `code-variable` | `danger-soft` | >4.5 | コードの色分け | 14.33 | 12.18 | 14.11 | 12.24 |
| `code-variable` | `selected` | >4.5 | コードの色分け | 12.39 | 9.10 | 12.31 | 8.79 |
| `code-punctuation` | `surface-raised` | >4.5 | コードの色分け | 7.86 | 8.29 | 7.80 | 8.19 |
| `code-punctuation` | `success-soft` | >4.5 | コードの色分け | 6.68 | 6.94 | 6.63 | 6.97 |
| `code-punctuation` | `danger-soft` | >4.5 | コードの色分け | 6.51 | 7.29 | 6.47 | 7.32 |
| `code-punctuation` | `selected` | >4.5 | コードの色分け | 5.63 | 5.45 | 5.64 | 5.25 |
| `text` | `diff-add-emphasis` | >4.5 | 差分の語の強調の文字 | 12.46 | 7.57 | 12.27 | 7.61 |
| `text` | `diff-del-emphasis` | >4.5 | 差分の語の強調の文字 | 11.49 | 8.81 | 11.31 | 8.86 |
| `code-keyword` | `diff-add-emphasis` | >4.5 | コードの色分け | 4.99 | 4.61 | 4.99 | 4.61 |
| `code-keyword` | `diff-del-emphasis` | >4.5 | コードの色分け | 4.60 | 5.37 | 4.60 | 5.37 |
| `code-string` | `diff-add-emphasis` | >4.5 | コードの色分け | 4.99 | 4.60 | 4.99 | 4.60 |
| `code-string` | `diff-del-emphasis` | >4.5 | コードの色分け | 4.60 | 5.36 | 4.60 | 5.36 |
| `code-number` | `diff-add-emphasis` | >4.5 | コードの色分け | 5.01 | 4.62 | 5.01 | 4.62 |
| `code-number` | `diff-del-emphasis` | >4.5 | コードの色分け | 4.62 | 5.38 | 4.62 | 5.38 |
| `code-comment` | `diff-add-emphasis` | >4.5 | コードの色分け | 4.99 | 4.60 | 4.99 | 4.60 |
| `code-comment` | `diff-del-emphasis` | >4.5 | コードの色分け | 4.60 | 5.36 | 4.60 | 5.36 |
| `code-function` | `diff-add-emphasis` | >4.5 | コードの色分け | 4.99 | 4.62 | 4.99 | 4.62 |
| `code-function` | `diff-del-emphasis` | >4.5 | コードの色分け | 4.60 | 5.37 | 4.60 | 5.37 |
| `code-type` | `diff-add-emphasis` | >4.5 | コードの色分け | 5.00 | 4.62 | 5.00 | 4.62 |
| `code-type` | `diff-del-emphasis` | >4.5 | コードの色分け | 4.61 | 5.38 | 4.61 | 5.38 |
| `code-constant` | `diff-add-emphasis` | >4.5 | コードの色分け | 5.00 | 4.61 | 5.00 | 4.61 |
| `code-constant` | `diff-del-emphasis` | >4.5 | コードの色分け | 4.61 | 5.37 | 4.61 | 5.37 |
| `code-variable` | `diff-add-emphasis` | >4.5 | コードの色分け | 12.46 | 7.57 | 12.27 | 7.61 |
| `code-variable` | `diff-del-emphasis` | >4.5 | コードの色分け | 11.49 | 8.81 | 11.31 | 8.86 |
| `code-punctuation` | `diff-add-emphasis` | >4.5 | コードの色分け | 5.66 | 4.53 | 5.62 | 4.55 |
| `code-punctuation` | `diff-del-emphasis` | >4.5 | コードの色分け | 5.22 | 5.27 | 5.18 | 5.29 |
