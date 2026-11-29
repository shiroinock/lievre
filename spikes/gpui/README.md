# GPUI の試作

lievre のデザイン言語を GPUI（Zed の UI フレームワーク）で組めるかを確かめる試作です。結論と記録は [docs/gpui-foundation.md](../../docs/gpui-foundation.md) にあります。**本体（`packages/`）にもワークスペースにも入れません。** Rust の crate と、このフォルダだけの flake です。

土台は `gpui-pre` 0.3.14（Zed の main の写し）だけで、gpui-kit・gpui-component は使いません。

## 中身

| ファイル                 | 内容                                                                                                                                                               |
| ------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `scripts/gen-tokens.mjs` | `packages/tokens/tokens.json` と `schemes/*.json`・`proposed/tokens.json` から `src/tokens.rs` を書き出す（`--check` で古いかを見る）                              |
| `src/tokens.rs`          | 書き出したもの。色の `Palette`（Paper / Ink の 34 個と案の 3 個）、配色の `Scheme`（`LIEVRE`・`SLATE`）、字・太さ・行の高さ・余白・角・密度・動き。gpui に依らない |
| `src/core/`              | 描画に依らない中核（@lievre/tui の `src/core` と同じ考え方）。色とコントラスト、4px の格子の行の高さ、テーマと外観、禁則の検査と約物の詰め、全文の差分の形         |
| `src/ui/`                | gpui の側。テーマの global、書体、部品（Button・Badge・Text・Heading・Tabs と、差分の行・hunk の溝・1列｜左右の切り替え）、見本の窓                                |
| `src/report.rs`          | `--report`：GPUI の文字の組み方で測った書体・行の中央・禁則・コントラストを Markdown で出す（[report.md](report.md)）                                              |
| `schemes/slate.json`     | lievre#74 のブランチの配色 slate（`spikes/color-scheme/schemes/slate.json`）を写したもの                                                                           |
| `proposed/tokens.json`   | tokens.json に足す案（差分の語の強調・左右の空の行の地）                                                                                                           |
| `fonts.json`             | lievre-fonts の公開のリリースから取る書体とハッシュ（nix と `scripts/fetch-fonts.sh` が同じものを取る）                                                            |
| `compare/`               | React 版の同じ部品のページ（`@lievre/react` をソースから描く）と、その画面を撮る `shot.mjs`                                                                        |
| `scripts/compose.py`     | GPUI と React の画面を左右に並べて `docs/gpui-foundation/` に書く                                                                                                  |

## 動かし方

```sh
nix run ./spikes/gpui                       # 見本の窓（OS の外観に従う）
nix run ./spikes/gpui -- --theme ink --scheme slate --page diff
nix run github:shiroinock/lievre?dir=spikes/gpui
```

手元で cargo を使うとき（このフォルダで）：

```sh
nix develop                                  # cargo・rustc・node と、書体の場所（LIEVRE_FONT_DIR）
cargo test                                   # 中核の試験（コントラスト・行の高さ・禁則・差分）
cargo run -- --report > report.md            # 測った結果
cargo run --features capture -- --capture out # 画面の書き出し（out/*.png）
node scripts/gen-tokens.mjs                  # tokens.json を変えたら
```

`nix develop` を使わないときは、`scripts/fetch-fonts.sh` で `fonts/` に書体を取ります（書体が無くても、システムの書体で描きます）。

React 版の画面と、比べの画像（リポジトリの直下で）：

```sh
nix develop -c pnpm install --frozen-lockfile
nix develop -c node spikes/gpui/compare/shot.mjs spikes/gpui/out
nix shell --impure --expr 'with import (builtins.getFlake "nixpkgs") {}; python3.withPackages (p: [p.pillow])' \
  -c python3 spikes/gpui/scripts/compose.py spikes/gpui/out docs/gpui-foundation
```

## 画面の書き出し

`--capture` は、画面の外（-10000, -10000）にフォーカスを取らない窓を開き、GPUI の `Window::render_to_image`（`test-support` の feature）でアプリ自身が窓の中身を PNG に書きます。画面収録の権限は要りません。最後に、このアプリの外観（`NSApp.appearance`）だけを替えて、開いたままテーマが替わるかを確かめます（OS の設定は触りません）。

## 引数

- `--theme system|paper|ink`：既定は `system`（OS の外観に従い、開いたまま切り替わる）。
- `--scheme lievre|slate`：配色。`LIEVRE_SCHEME` でも選べる。設定ファイルの `[lievre] scheme` と JSON から読むのは、lievre#74 のあとに作る。
- `--page components|diff`：見本のページ。
