# lievre-gpui

lievre の部品を GPUI（Zed の UI フレームワーク）で描く Rust の crate です。React 版（`@lievre/react`）・端末版（`@lievre/tui`）と同じトークンから色・字・余白を取ります。調べた経緯と測った結果は [docs/gpui-foundation.md](../../docs/gpui-foundation.md) にあります。

- 土台は `gpui-pre` 0.3.14（Zed の main の写し）だけです。gpui-kit・gpui-component は使いません。版は `=` で固定し、hunk-review と同じ版にそろえます（上げるのは月に1度ほど、手で）。
- pnpm のワークスペースには入れません。ビルドはリポジトリの直下の flake（`packages.gpui`）と cargo で行います。
- まだ crates.io には出していません（`publish = false`）。

## 中身

このフォルダが Cargo のワークスペースで、crate が2つあります。

| 場所                   | 内容                                                                                                                                                                                                                                                                                                                                                    |
| ---------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `src/tokens.rs`        | `pnpm run tokens` が書き出したもの（手で直さない）。色の `Palette`（Paper / Ink の 34 個と案の 3 個）、配色の `Scheme`（`LIEVRE`・`SLATE`）、字・太さ・行の高さ・余白・角・密度・動き                                                                                                                                                                   |
| `src/core/`            | 描画に依らない中核（@lievre/tui の `src/core` と同じ考え方）。色とコントラスト、4px の格子の行の高さ、テーマと外観、禁則の検査と約物の詰め、全文の差分の形、tree-sitter の色分け（`syntax`）と選択（`code`）                                                                                                                                            |
| `src/ui/`              | gpui の側。テーマの global（`LievreTheme`）、書体、部品（Button・Badge・Checkbox・GutterCheckbox・Kbd・Text・Heading・Tabs（選ぶ口と横に流れる並び）、左の帯のファイルの行 `FileListItem`・`FileListGroup`、コードの表示 `CodeView`、1列の差分の全文 `UnifiedDiff`、字間を付けた字の `Tracked` と、試作の差分（左右・hunk の溝・1列｜左右の切り替え）） |
| `schemes/slate.json`   | lievre#74 のブランチの配色 slate を写したもの。足りない色は既定から補う                                                                                                                                                                                                                                                                                 |
| `proposed/tokens.json` | tokens.json に足す案（差分の語の強調・左右の空の行の地）                                                                                                                                                                                                                                                                                                |
| `fonts.json`           | lievre-fonts の公開のリリースから取る書体とハッシュ（nix と `scripts/fetch-fonts.sh` が同じものを取る）                                                                                                                                                                                                                                                 |
| `gallery/`             | crate `lievre-gpui-gallery`（配らない）。見本の窓、測った結果の書き出し（`--report`、[gallery/report.md](gallery/report.md)）、画面の書き出し（`--capture`）                                                                                                                                                                                            |
| `gallery/compare/`     | React 版の同じ部品のページ（`@lievre/react` をソースから描く）と、その画面を撮る `shot.mjs`                                                                                                                                                                                                                                                             |
| `gallery/scripts/`     | GPUI と React の画面を左右に並べて `docs/gpui-foundation/` に書く `compose.py`                                                                                                                                                                                                                                                                          |

見本の窓と測りの道具は、部品を見て確かめるためのもので、crate の利用者には要りません。部品の crate に混ぜず、`gallery/` の別の crate にしました。

## 使う

```rust
use lievre_gpui::core::theme::{Mode, Theme};
use lievre_gpui::tokens::SCHEMES;
use lievre_gpui::ui::{LievreTheme, button::Button, text::{Heading, HeadingSize}};

// 根で一度だけ（React の LievreProvider に当たる）。配色は値で渡す。
lievre_gpui::ui::load_fonts(cx);
cx.set_global(LievreTheme(Theme::new(SCHEMES[0].clone(), Mode::Paper)));

// 部品はテーマから色を引く。見出しの段（level）と大きさ（size）は別に選ぶ。
Heading::new("差分を全文で読む").level(1).size(HeadingSize::Title);
Button::new("send", "送る");
```

書体は `$LIEVRE_FONT_DIR`（無ければこのフォルダの `fonts/`）の TTF を読みます。無ければシステムの書体で描きます。

## 動かす

```sh
nix run github:shiroinock/lievre#gpui                       # 見本の窓（OS の外観に従う）
nix run .#gpui -- --theme ink --scheme slate --page diff     # リポジトリの直下で
nix build .#gpui                                             # 中で cargo test --workspace も流れる
pnpm run tokens                                              # tokens.css・schemes/・proposed/ を変えたら（tokens.json と src/tokens.rs）
```

手元で cargo を使うとき（このフォルダで）：

```sh
nix develop ../..#gpui                                        # cargo・rustc・node と、書体の場所（LIEVRE_FONT_DIR）
cargo test --workspace                                        # 中核と部品の試験、配置の検査
cargo run -p lievre-gpui-gallery -- --report > gallery/report.md
cargo run -p lievre-gpui-gallery --features capture -- --capture gallery/out
```

`nix develop ../..#gpui` を使わないときは、`scripts/fetch-fonts.sh` で `fonts/` に書体を取ります。

React 版の画面と、比べの画像（リポジトリの直下で）：

```sh
nix develop -c pnpm install --frozen-lockfile
nix develop -c node packages/gpui/gallery/compare/shot.mjs packages/gpui/gallery/out
nix shell --impure --expr 'with import (builtins.getFlake "nixpkgs") {}; python3.withPackages (p: [p.pillow])' \
  -c python3 packages/gpui/gallery/scripts/compose.py packages/gpui/gallery/out docs/gpui-foundation
```

## 配置の検査

`gallery/tests/layout.rs` は、DESIGN.md「余白と配置」の 3〜5（操作の高さと左右の余白、上下左右の中央、チェックを1行目の中央に）を、GPUI が描いたものから測ります。`cargo test --workspace`（`nix build .#gpui` の中でも）で流れ、ずれた部品があれば止まります。測った表も出ます（`cargo test -p lievre-gpui-gallery --test layout`）。

- 箱は `Window::painted_quads()` の四角を、線の幅を引いた内側で測ります。
- 字は、外側の div に付けた下線を部品の中の字が継ぐので、`Window::painted_underlines()` から送りの範囲とベースラインを出します。上下は日本語の字面の枠（ベースラインの 0.88em 上から 0.12em 下）、左右は送りの範囲で測ります。
- 書体は `$LIEVRE_FONT_DIR` から読みます。無ければ止まります（`nix develop ../..#gpui` が指します）。
- macOS の字の系を主スレッドで動かすので、試験の枠（harness）を使わずに `main` で流します。
- 見出しは、字の幅が字間（`--lv-tracking-heading`）を足した幅であることと、折り返したときの行の箱も見ます。
- 部品を足したら、この検査にも足します。

## 画面の書き出し

`--capture` は、画面の外（-10000, -10000）にフォーカスを取らない窓を開き、GPUI の `Window::render_to_image`（`test-support` の feature）でアプリ自身が窓の中身を PNG に書きます。画面収録の権限は要りません。最後に、このアプリの外観（`NSApp.appearance`）だけを替えて、開いたままテーマが替わるかを確かめます（OS の設定は触りません）。

## 見本の窓の引数

- `--theme system|paper|ink`：既定は `system`（OS の外観に従い、開いたまま切り替わる）。
- `--scheme lievre|slate`：配色。`LIEVRE_SCHEME` でも選べる。設定ファイルの `[lievre] scheme` と JSON から読むのは、lievre#74 のあとに作る。
- `--page components|diff|code|unified`：見本のページ。`code` は CodeView で、9000 行の `.ts` を描く。`unified` は左の帯のファイルの行と UnifiedDiff で、その `.ts` の 9120 行の差分を色分けして描く。
- `--file <path>`：`code` のページで描くファイル。色分けは拡張子で決める（`.ts`・`.tsx`・`.js`・`.rb` など）。
- `--measure`：最初の絵までの時間とメモリ（RSS）を出して閉じる。

## 色分けの文法

文法は feature で選びます（既定はどれも入れない）。見本の窓は全部を入れています。

```toml
lievre-gpui = { path = "…", features = ["lang-typescript", "lang-ruby"] }   # lang-javascript もある
```

CodeView を使うときは、根で一度 `lievre_gpui::ui::code_view::init(cx)` を呼びます（⌘C・⌘A のキーを割り当てる）。
