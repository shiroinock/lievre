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

`src/core/rules.rs` の組を、配色とテーマごとに測った（WCAG 2.x）。太字は下限に届かないもの。

| 前 | 地 | 下限 | 何 | lievre paper | lievre ink | slate paper | slate ink |
|---|---|--:|---|--:|--:|--:|--:|
| `text` | `bg` | 4.5 | 本文 | 15.73 | 16.57 | 15.46 | 16.55 |
| `text` | `surface` | 4.5 | 本文 | 16.73 | 15.38 | 16.46 | 15.30 |
| `text` | `surface-raised` | 4.5 | 本文 | 17.29 | 13.85 | 17.03 | 13.69 |
| `muted` | `surface` | 4.5 | 補助の文 | 7.60 | 9.21 | 7.54 | 9.15 |
| `muted` | `bg` | 4.5 | 補助の文 | 7.15 | 9.92 | 7.08 | 9.89 |
| `on-accent` | `accent` | 4.5 | 主なボタンの字 | 9.06 | 8.73 | 8.16 | 8.76 |
| `on-accent` | `accent-hover` | 4.5 | 主なボタンの字（ホバー） | 11.97 | 11.44 | 11.03 | 11.40 |
| `text` | `surface-raised` | 4.5 | 副のボタンの字 | 17.29 | 13.85 | 17.03 | 13.69 |
| `border-strong` | `surface-raised` | 3 | 副のボタンの輪郭 | 3.72 | 3.77 | 3.69 | 3.78 |
| `muted` | `surface` | 4.5 | 控えめなボタンの字 | 7.60 | 9.21 | 7.54 | 9.15 |
| `on-danger` | `danger` | 4.5 | 危ないボタンの字 | 6.54 | 9.09 | 6.54 | 9.09 |
| `muted` | `surface-sunken` | 4.5 | 押せないボタンの字 | 6.54 | 10.21 | 6.52 | 10.18 |
| `success` | `success-soft` | 4.5 | 印（Badge の成功） | 5.48 | 7.79 | 5.48 | 7.79 |
| `focus` | `surface` | 3 | フォーカスの輪郭 | 8.76 | 8.79 | 7.89 | 8.85 |
| `focus` | `bg` | 3 | フォーカスの輪郭 | 8.24 | 9.47 | 7.41 | 9.57 |
| `muted` | `bg` | 4.5 | 選んでいないタブ | 7.15 | 9.92 | 7.08 | 9.89 |
| `accent` | `bg` | 3 | 選んだタブの線 | 8.24 | 9.47 | 7.41 | 9.57 |
| `muted` | `surface-sunken` | 4.5 | 印（Badge の中立） | 6.54 | 10.21 | 6.52 | 10.18 |
| `text` | `success-soft` | 4.5 | 足した行 | 14.70 | 11.59 | 14.48 | 11.65 |
| `text` | `danger-soft` | 4.5 | 消した行 | 14.33 | 12.18 | 14.11 | 12.24 |
| `success` | `success-soft` | 4.5 | + の印 | 5.48 | 7.79 | 5.48 | 7.79 |
| `danger` | `danger-soft` | 4.5 | − の印 | 5.42 | 7.05 | 5.42 | 7.05 |
| `subtle` | `success-soft` | 4.5 | 足した行の行番号 | 5.15 | 5.75 | 5.09 | 5.82 |
| `subtle` | `danger-soft` | 4.5 | 消した行の行番号 | 5.02 | 6.05 | 4.97 | 6.11 |
| `subtle` | `surface-raised` | 4.5 | 文脈の行の行番号 | 6.06 | 6.88 | 5.99 | 6.83 |
| `text` | `diff-add-emphasis` | 4.5 | 足した語（案） | 12.46 | 7.57 | 12.27 | 7.61 |
| `text` | `diff-del-emphasis` | 4.5 | 消した語（案） | 11.49 | 8.81 | 11.31 | 8.86 |
| `border-strong` | `surface-sunken` | 3 | 見ていない hunk の溝のチェック | 3.10 | 4.64 | 3.08 | 4.70 |
| `accent` | `selected` | 3 | 見た hunk のチェックの塗り | 6.49 | 5.20 | 5.90 | 5.08 |
| `on-accent` | `accent` | 4.5 | チェックの印 | 9.06 | 8.73 | 8.16 | 8.76 |
| `accent` | `selected` | 3 | 見た hunk の溝の線 | 6.49 | 5.20 | 5.90 | 5.08 |
| `muted` | `surface-sunken` | 4.5 | 溝の + のボタン | 6.54 | 10.21 | 6.52 | 10.18 |
| `muted` | `selected` | 4.5 | 見た hunk の + のボタン | 5.63 | 5.45 | 5.64 | 5.25 |
| `focus` | `surface-sunken` | 3 | 溝の操作のフォーカス | 7.54 | 9.75 | 6.82 | 9.85 |
| `focus` | `selected` | 3 | 見た hunk の溝の操作のフォーカス | 6.49 | 5.20 | 5.90 | 5.08 |
| `selected` | `surface-raised` | 1.3 | 見た hunk の溝と文脈の行 | 1.40 | 1.52 | 1.38 | 1.56 |
