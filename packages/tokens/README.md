# @lievre/tokens

lievre のデザイントークンです。設計の考え方は [DESIGN.md](../../DESIGN.md) の「トークン」にあります。

| ファイル              | 内容                                                                                                                                                                                     |
| --------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `tokens.css`          | トークンの正。`@layer lievre.tokens` の中で `.lievre` とテーマ・密度・文字の組ごとに値を持つ                                                                                             |
| `tokens.json`         | `tokens.css` から書き出した交換用のトークン（Design Tokens 形式）。キーに `--lv-` は付かない                                                                                             |
| `contrast-rules.json` | 配色が満たすコントラストの組と限り（[docs/color-scheme.md](../../docs/color-scheme.md) の 2.1 節）。`min` は以上、`above` はより大きい、`max` は以下。`modes` があればそのテーマだけ     |
| `schemes/`            | 同梱の配色（`slate.json`）の正。形は [docs/color-scheme.md](../../docs/color-scheme.md) の 1.3 節。GPUI 版はここから書き出し、`@lievre/react` の試験は全部の配色に規則をかける           |
| `scheme.mjs`          | `@lievre/tokens/scheme`。配色の JSON を読み（`readScheme`：形の検査と、足りない色を既定で補う）、`contrast-rules.json` で検査する（`checkScheme`・`measure`）。断るときの1行は `refusal` |
| `fixtures/shape/`     | 読み込みの見本と、期待する誤りと警告（`expected.json`）。GPUI の `core::schemes` も同じものを読む                                                                                        |
| `fixtures/contrast/`  | 検査の見本と、期待する結果（`expected.json`）。TypeScript（`test/scheme.test.mjs`）と GPUI の Rust（`core::rules`）の試験が同じものを読み、同じ答えになることを確かめる                  |

`tokens.css` を変えたら、リポジトリの直下で `pnpm run tokens` を実行して `tokens.json` を書き出します。同時に、GPUI の部品（[packages/gpui](../gpui/README.md)）が読む Rust の型 `packages/gpui/src/tokens.rs` も書き出します（`scripts/build-rust.mjs`。配色 slate などは `schemes/` から、コントラストの組は `contrast-rules.json` から）。書き出し忘れは `pnpm test`（`test/tokens.test.mjs`）が止めます。

`@lievre/react` の `styles.css` は `tokens.css` を読み込んで1つにまとめて出すので、Web で使うときにこのパッケージを別に入れる必要はありません。端末の部品（`@lievre/tui`）は `tokens.json` を読みます。
