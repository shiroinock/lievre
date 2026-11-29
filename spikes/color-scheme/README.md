# 配色の試作

[docs/color-scheme.md](../../docs/color-scheme.md) の設計を確かめるための試作です。ワークスペースには入れず、パッケージからも使いません。依存はなく、Node 22 以降でそのまま流れます。

| ファイル                    | 中身                                                                                            |
| --------------------------- | ----------------------------------------------------------------------------------------------- |
| `scheme.mjs`                | ツールの試作（`check`・`suggest`・`generate`・`table`・`css`）                                    |
| `rules.mjs`                 | 配色が満たす組と下限。`contrast.test.tsx`（経年を除く）・TUI の `PAIRS`・GPUI の `rules.rs` から写し、暗いテーマの枠の2組を足した |
| `color.mjs`                 | OKLCH と sRGB の変換、WCAG 2.x のコントラスト                                                   |
| `make-schema.mjs`           | `tokens.json` の色のトークンから `color-scheme.schema.json` を書き出す                          |
| `schemes/slate.seed.json`   | 試しの配色 slate のシード                                                                           |
| `schemes/slate.json`        | シードから書き出した slate（`node scheme.mjs generate schemes/slate.seed.json`）                    |
| `schemes/too-light.json`    | slate の Paper の `accent` だけを明るすぎる色にした、わざと落とす例                             |

```sh
cd spikes/color-scheme
node scheme.mjs check lievre schemes/slate.json   # lievre ✓ 190 / slate ✓ 190
node scheme.mjs check schemes/too-light.json      # slate-too-light ✗ 4/190 と理由
node scheme.mjs suggest schemes/too-light.json    # paper accent #4f7fc8 → #39619c
node scheme.mjs table lievre schemes/slate.json   # 組ごとのコントラストの表
node scheme.mjs css schemes/slate.json            # @layer lievre.tokens の CSS
node make-schema.mjs                              # スキーマを書き出し直す
```

`lievre` は、`packages/tokens/tokens.json` から読んだ既定の配色です。
