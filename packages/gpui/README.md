# lievre-gpui

lievre の部品を GPUI（Zed の UI フレームワーク）で描く Rust の crate です。React 版（`@lievre/react`）・端末版（`@lievre/tui`）と同じトークンから色・字・余白を取ります。調べた経緯と測った結果は [docs/gpui-foundation.md](../../docs/gpui-foundation.md) にあります。

- 土台は `gpui-pre` 0.3.14（Zed の main の写し）だけです。gpui-kit・gpui-component は使いません。版は `=` で固定し、hunk-review と同じ版にそろえます（上げるのは月に1度ほど、手で）。
- pnpm のワークスペースには入れません。ビルドはリポジトリの直下の flake（`packages.gpui`）と cargo で行います。
- まだ crates.io には出していません（`publish = false`）。

## 中身

このフォルダが Cargo のワークスペースで、crate が2つあります。

| 場所                   | 内容                                                                                                                                                                                                                                                                                                                                                                                                                            |
| ---------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `src/tokens.rs`        | `pnpm run tokens` が書き出したもの（手で直さない）。色の `Palette`（Paper / Ink の 46 個）、配色の `Scheme`（`LIEVRE`・`SLATE`）、字・太さ・行の高さ・余白・角・密度・動き                                                                                                                                                                                                                                                      |
| `src/core/`            | 描画に依らない中核（@lievre/tui の `src/core` と同じ考え方）。色とコントラスト、配色の JSON の読み込み（`schemes`）、4px の格子の行の高さ、テーマと外観、禁則の検査と約物の詰め、全文の差分の形、tree-sitter の色分け（`syntax`）と選択（`code`）、本文と IME の編集状態（`textarea`）、表示と元の Markdown の範囲の対応（`prose`） |
| `src/ui/`              | gpui の側。テーマの global（`LievreTheme`）、書体、部品（Button・Badge・Checkbox・GutterCheckbox・Kbd・Text・Heading・Tabs（選ぶ口と横に流れる並び）、知らせの帯 `Banner`、左の帯のファイルの一覧 `FileList`（行 `FileListItem`・見出し `FileListGroup`）、コードの表示 `CodeView`、1列の差分の全文 `UnifiedDiff` と左右の差分 `SplitDiff`（どちらも hunk の溝つき）、切り替え `SegmentedControl`、複数行の入力欄 `Textarea`、Markdown の本文の表示と範囲選択 `ProseView`、コメントのスレッド `ThreadCard`、コメントを書く欄 `Composer`、字間を付けた字の `Tracked`） |
| `proposed/tokens.json` | tokens.json に足す案（いまは無い）                                                                                                                                                                                                                                                                                                                                                                                              |
| `fonts.json`           | lievre-fonts の公開のリリースから取る書体とハッシュ（nix と `scripts/fetch-fonts.sh` が同じものを取る）                                                                                                                                                                                                                                                                                                                         |
| `gallery/`             | crate `lievre-gpui-gallery`（配らない）。見本の窓、測った結果の書き出し（`--report`、[gallery/report.md](gallery/report.md)）、画面の書き出し（`--capture`）                                                                                                                                                                                                                                                                    |
| `gallery/compare/`     | React 版の同じ部品のページ（`@lievre/react` をソースから描く）と、その画面を撮る `shot.mjs`                                                                                                                                                                                                                                                                                                                                     |
| `gallery/scripts/`     | GPUI と React の画面を左右に並べて `docs/gpui-foundation/` に書く `compose.py`                                                                                                                                                                                                                                                                                                                                                  |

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

配色の正は `@lievre/tokens` の `schemes/*.json`（同梱の `slate`）。アプリが選んだ配色は `core::schemes` で読みます（[docs/color-scheme.md](../../docs/color-scheme.md) の 1.3・2.2・3.4 節）。

```rust
use lievre_gpui::core::schemes;

// LIEVRE_SCHEME → アプリの設定（[lievre] scheme。名前か .json のパス）→ lievre の順で決める。
// 名前は $XDG_CONFIG_HOME/lievre/schemes/<名前>.json → $XDG_DATA_DIRS の lievre/schemes/ → 同梱の順に探す。
// 読めない・形が違う・コントラストの規則（contrast-rules.json）に合わない配色は使わず、
// 標準エラーに「配色 slate を使わない：paper on-accent / accent 4.04 < 4.5 ほか 3 件」と出して既定に戻す。
let scheme = schemes::choose(settings.lievre_scheme.as_deref());
cx.set_global(LievreTheme(Theme::new(scheme, Mode::Paper)));
```

足りない色は既定の配色で補い、知らない名前は使わずに、どちらも標準エラーに1行で知らせます。読み方と文言は `@lievre/tokens/scheme` の `readScheme` と同じで、`packages/tokens/fixtures/shape/` の見本で両方の試験が確かめます。

書体は `$LIEVRE_FONT_DIR`（無ければこのフォルダの `fonts/`）の TTF を読みます。無ければシステムの書体で描きます。

## 動かす

```sh
nix run github:shiroinock/lievre#gpui                       # 見本の窓（OS の外観に従う）
nix run .#gpui -- --theme ink --scheme slate --page diff     # リポジトリの直下で
nix build .#gpui                                             # 中で cargo test --workspace も流れる
pnpm run tokens                                              # tokens.css・packages/tokens/schemes/・proposed/ を変えたら（tokens.json と src/tokens.rs）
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

`--page prose --capture <dir>` では、本文のページだけを各配色の Paper と Ink で書き出します。

## 見本の窓の引数

- `--theme system|paper|ink`：既定は `system`（OS の外観に従い、開いたまま切り替わる）。
- `--scheme <名前か .json のパス>`：配色（アプリの設定の `[lievre] scheme` に当たる）。`LIEVRE_SCHEME` があればそちらが効く。読めない・規則に合わない配色は、標準エラーに1行出して既定の配色で描く（上の「使う」の `core::schemes`）。
- `--page components|popover|diff|code|unified|split|prose|prose-long|thread|composer`：見本のページ。`components` には下の帯、`popover` には Markdown を表示する浮き出しがある。`diff` は短い差分を1列と左右で並べる。`code` は CodeView で、9000 行の `.ts` を描く。`unified` と `split` は左の帯のファイルの行と、その `.ts` の 9120 行の差分を色分けしたもので、`unified` は UnifiedDiff、`split` は SplitDiff で開く（どちらのページも 1列｜左右で切り替えられる）。`prose` は Markdown の本文と範囲の印、`prose-long` は数千段落の長い本文を表示する。`thread` はコメントのスレッドを状態ごとに並べ、返事の欄を付けた見本も表示する。`composer` はコメントを書く欄を状態ごとに表示する。`--capture <dir> --page composer` でこのページだけを書き出せる。
- `--file <path>`：`code` のページで描くファイル。色分けは拡張子で決める（`.ts`・`.tsx`・`.js`・`.rb` など）。
- `--measure`：最初の絵までの時間とメモリ（RSS）を出して閉じる。
- `--page table`：見出しと先頭列を固定した検査結果の表、コンパクトな表、空の表を表示する。`--theme ink` で Ink、`--capture <dir> --page table` で Paper と Ink の画像を確認できる。

## 色分けの文法

文法は feature で選びます（既定はどれも入れない）。見本の窓は全部を入れています。

```toml
lievre-gpui = { path = "…", features = ["lang-typescript", "lang-ruby"] }   # lang-javascript もある
```

CodeView・UnifiedDiff・SplitDiff のどれかを使うときは、根で一度 `lievre_gpui::ui::code_view::init(cx)` を呼びます（⌘C・⌘A のキーを割り当てる。差分の2つも同じ割り当てを使う）。

## 複数行の入力欄

起動時に `lievre_gpui::ui::textarea::init(cx)` を一度呼んで、キーを割り当てます。入力欄は Entity にし、読み上げに使う名前を渡します。

```rust
use lievre_gpui::ui::textarea::Textarea;

let input = cx.new(|cx| {
    Textarea::new("レビューコメント", cx)
        .placeholder("コメントを書く")
        .min_lines(2)
        .max_lines(6)
});
```

`text()` で確定済みの本文を読み、`set_text(text, window, cx)` で入れ替えます。`selected_range()` はその本文に対する UTF-8 のバイト範囲です。変換中は変換開始前の本文と選択範囲を返し、IME には変換中文字を含む本文の UTF-16 位置を渡します。本文が確定して変わると `TextareaEvent::Changed` を、⌘Enter（Linux・Windows は Ctrl+Enter）と Esc はそれぞれ `Submit` と `Cancel` を出します。送信や取り消しに使う処理は持ち主が決めます。IME 変換中は変換の操作が優先されます。

表示行数は既定で4〜12行です。上限を超えた分は欄の中でスクロールします。日本語の折り返しは GPUI の ICU に従い、約物が続くところは Lievre Sans の `halt` で詰めます。GPUI の折り返し規則によっては、小書きの仮名や長音記号が行頭に来ます。右から左に書く文字が混ざると、字の見た目とキャレットの移動順がずれることがあります。

ダブルクリックで単語を、3回以上のクリックで改行を含む論理行を選びます。無効な欄もスクロールできます。変換中に欄をクリックすると変換中文字を確定してから選択します。変換中に `set_text` を呼ぶと、OS の入力側の変換は残ります。呼ぶ側は変換が終わってから呼びます。

## Markdown の本文と範囲の印

起動時に `lievre_gpui::ui::prose_view::init(cx)` を一度呼び、キーを割り当てます。本文は Entity にし、元の Markdown と範囲の印を渡します。

```rust
use lievre_gpui::ui::prose_view::{ProseMark, ProseView};

let view = cx.new(|cx| {
    ProseView::new("report", "**日付**を確認しました。".into(), cx)
        .marks(vec![ProseMark { id: 9, range: 2..8, number: 1 }])
        .active_mark(Some(9))
});
```

本文をドラッグすると範囲を、ダブルクリックで語を、トリプルクリックで段落を選びます。選択を確定すると `ProseViewEvent::Selected { range }` を出します。選択を解除すると `ProseViewEvent::Cleared` を出します。`selected_range()` でも選択中の範囲を読めます。範囲は元の Markdown の UTF-8 バイトです。表示した字が選択の両端を決めます。間に挟まった Markdown の記号や改行は範囲に含まれます。⌘A と ⌘C（Linux・Windows は Ctrl+A と Ctrl+C）は、画面外も含めて元の Markdown を選び、そのままコピーします。

印が重なった場所は地色が濃くなります。本文の印か余白の番号を押すと `ProseViewEvent::MarkClicked { id }` を出します。重なった本文を押したときは、強調中の印を優先します。呼び出し側で `set_marks` と `set_active_mark` を使って印と強調を更新できます。

番号の余白は一定幅で、番号は1行に小さい順で最大3枠まで並びます。収まらない番号は `+n` にまとめます。`+n` を押すと、その中の最初の印を知らせます。すでに強調している印がその中にあれば、次の印を知らせます。

見出し、段落、箇条書き、引用、フェンス付きコード、水平線（`---`）を表示します。行内の `**強調**`・`__強調__`・インラインコード・リンクを解釈します。画像は代替テキストだけを描きます。表と入れ子のブロックは未対応です。本文は GPUI の ICU で折り返し、続く約物は Lievre Sans の `halt` で詰めます。高さを測って控え、見えるブロックだけを描きます。

## コメントのスレッド

`ThreadCard::new(id, data)` に `core::thread::ThreadData` を渡します。範囲の引用は平文で、長い場合は最大 160 字、幅に合わせて最大 3 行で省略します。コメントの本文は `MarkdownText` の組み方で折り返します。`selected(bool)` は枠の強調を切り替え、`on_click` は `ThreadCardEvent::Clicked { id }` を渡します。

`footer` には入力欄などの任意の要素を渡せます。段の高さが要る一覧では `ui::thread_card::thread_height` にカードの外幅と、フッターを渡した場合はその要素の実高を渡します。`ThreadHeightCache` を使うと、同じスレッドと幅の測定を再利用できます。一覧から外れたスレッドは `retain_threads` で控えから外せます。

## コメントを書く欄

起動時に `lievre_gpui::ui::composer::init(cx)` を呼びます。Textarea のキーもここで割り当てます。`ComposerOptions` に入力欄の読み上げ名、プレースホルダ、復元する下書き、送信とキャンセルのラベルを渡せます。Entity はそのまま `ThreadCard::footer` に渡せます。Composer は一度閉じる（送信の完了か破棄）と開き直せません。次に書くときは Entity を作り直してください。下書きの通知は 300 ms・最大 2 秒で間引くので、通知の前に Composer を捨てるときは `flush_draft` を呼びます。送信に失敗したとき（`fail_submit`）は、そのときの本文で `Changed` を出します。

```rust
use lievre_gpui::ui::composer::{Composer, ComposerOptions};

let reply = cx.new(|cx| {
    Composer::new(
        ComposerOptions {
            aria_label: "返事の本文".into(),
            placeholder: "返事を書く".into(),
            initial_text: "parseDate の試験を足しました。".into(),
            submit_label: "返信する".into(),
            ..ComposerOptions::default()
        },
        window,
        cx,
    )
});
```

送信ボタンか ⌘Enter（Linux・Windows は Ctrl+Enter）で `Submit { text }` が出ます。送信を始めると保留中の下書きの通知を取り消し、送信中は入力と操作が止まります。成功時は `finish_submit(window, cx)` で本文を空にして閉じます。失敗時は `set_error(message, cx)` で本文の上に理由を出し、`fail_submit(window, cx)` で本文を保ったまま本文欄にフォーカスを戻します。

エラーがないときも、本文欄の上にエラーの帯の高さ（41 px）と下の間隔（8 px）を確保します。これでエラーが出たり消えたりしても、本文欄と操作の位置が揃います。

「やめる」と Escape は `request_cancel(window, cx)` と同じ操作です。本文があれば `DiscardRequested` を出し、操作の行を「書き続ける」と「破棄する」に切り替えます。書き足すか、もう一度 Escape を押すと確認が閉じます。空の欄を閉じたときと「破棄する」を押したときに `Cancel` を出します。

確定済みの本文を編集すると、300 ms 入力が止まったときか、通知前の最初の編集から 2 秒たったときに `Changed { text }` を出します。復元時には出しません。呼び出し側でこれを保存し、送信の成功や `Cancel` に合わせて保存済みの下書きを消せます。

## 表

`Table` は、列に渡した順でセルを並べます。見出しは縦にスクロールしても残り、先頭列に `sticky()` を付けると横にスクロールしても左に残ります。先頭列が表示領域を覆う狭さでは、固定を外して全列をスクロールできるようにします。
右端の列が固定列の隣に収まらないときは、右端までスクロールすると固定列が必要な幅だけ左へ退きます。
`height` を省略した表は固定高で、行と列があれば320px、空なら120pxです。

```rust
use gpui::px;
use lievre_gpui::ui::Table;
use lievre_gpui::ui::button::Tone;
use lievre_gpui::ui::table::{Align, Cell, Column, Row, Width};

let table = Table::new("checks")
    .height(px(240.0))
    .column(Column::new("rule").label("ルール").min_width(160.0).sticky())
    .column(Column::new("result").label("判定").width(Width::Fixed(100.0)))
    .column(Column::new("count").label("件数").align(Align::Right))
    .row(
        Row::new("name")
            .cell(Cell::text("対象を明記する"))
            .cell(Cell::badge("○", Tone::Success))
            .cell(Cell::number(4)),
    )
    .selectable(true)
    .on_select(|key, _, _| println!("{key}"))
    .empty_message("検査結果がありません");
```

`Width::Fixed` は余白を含めた幅を指定します。`Width::Auto` と `Width::Flex` は `min_width` を確保してから、空いた幅を重みに応じて分けます。最小幅の合計が表示幅を超えたときは横にスクロールします。文字は列の幅で折り返し、`Cell::mono` は等幅、`Cell::empty` は「—」を表示します。`Cell::element` には任意の要素を置けます。

選択を有効にすると、クリックと上下キーで選んだ行のキーを `on_select` に渡します。選択した行を Enter で開く処理は `Row::on_click` に渡します。クリックでも同じ処理が動きます。行と列にはそれぞれ一意なキーを渡します。表の密度はテーマから読み、`density(tokens::COMPACT)` で表だけ変えられます。
`selected(Some(key))` か `selected(None)` を渡すと、呼び出し側で選択を持ち、`on_select` で受け取ったキーを次の描画に渡します。上下キーを続けて押したときは、最後に通知した行を基準に移動します。表に表示されていた選択行が消えたら、`on_selection_lost` で持っている選択を消します。
ほかの選択部品と同じく `on_select` は選んだ項目だけを渡すため、選択行が消えた通知には `on_selection_lost` を使います。
`Cell::element` の中をクリックすると、その要素を操作できます。`Cell::element` の中の操作要素は、スクロールで隠れていても Tab が止まりうることに注意してください。

## 下の帯と hover

`StatusBar::start` と `StatusBar::end` で、追加した順に帯の左右へ部品を並べます。`StatusItem` で文字・印・ボタンを置き、`KeyHint` でキーキャップと操作名を置けます。

コードと差分の `Hovered` は、ポインタの下の文字が変わったときに、`Pressed` と同じ行・バイト位置と窓の座標 `point` を返します。差分では新旧の行番号、左右の差分では欄も返します。持ち主が表示する本文を用意し、描画時に `Popover::new("hover").at(point).child(MarkdownText::new(source))` を置きます。平文には `MarkdownText::plain(source)` を使います。`HoverEnded` で浮き出しを閉じられます。

## 差分と切り替え

差分は呼び出し側が取り、`core::diff::FileDiff`（行と hunk）にして渡します。1列（`UnifiedDiff`）と左右（`SplitDiff`）は同じ `FileDiff` を描き、見た印（`viewed`・`set_viewed`）の形も同じなので、切り替えるときに引き継げます。切り替えの口は `SegmentedControl` で、選ぶのは呼び出し側です。

```rust
use lievre_gpui::ui::segmented::SegmentedControl;
use lievre_gpui::ui::split::SplitDiff;

let marks = unified.read(cx).viewed().to_vec();
let split = cx.new(|cx| {
    let mut view = SplitDiff::new(diff, cx);
    view.show_hunks(true, cx); // hunk の溝。既定は出さない
    view.set_comment_label("この hunk にコメントを書く", cx);
    view.set_viewed(marks, cx);
    view
});

SegmentedControl::new("layout", "見せ方", ["1列", "左右"], selected)
    .on_select(move |index, window, cx| { /* 選んだ見せ方に替える */ });
```

`SegmentedControl::disabled_items([1])` は、0 始まりの番号で選べない項目を指定します。矢印キーはその項目を飛ばし、選択中の項目が無効なら Tab は最初の有効な項目に止まります。

`SplitDiff::set_headers(Some((left, right)), cx)` で、左右の欄にそろう見出しを差分の上に表示します。既定の `None` では見出しを表示しません。

`set_comment_label` は、溝の `+` の読み上げ名とツールチップを設定します。未設定か空白なら `+` は出ません。クリック、Space、Enter で、対応する `UnifiedDiffEvent::Comment { hunk }` または `SplitDiffEvent::Comment { hunk }` が出ます。

スレッドや入力欄は `set_blocks(Vec<Block>, cx)` で行の下に差し込みます。段の表示や入力に使う状態は呼び出し側に持たせます。

```rust
use std::rc::Rc;
use gpui::{IntoElement, ParentElement, div};
use lievre_gpui::ui::diff::{Block, BlockSide};

view.set_blocks(vec![Block {
    after: row,                       // FileDiff::rows の添字（0 始まり）
    id: "review-thread".into(),       // 同じ段には同じ一意の ID を渡す
    height: 56.0,                     // 呼び出し側が測った高さ（px）
    side: BlockSide::Right,           // 左右表示のときに使う
    render: Rc::new(|_, _| div().child("この行へのコメント").into_any_element()),
}], cx);
```

高さが変わったら測り直し、段を渡し直します。段は `ROW` の倍数に切り上げた領域を取り、その中に指定の高さで描きます。表示範囲の段とフォーカスを含む段を描きます。範囲外の行を指す段と正の有限値でない高さは使いません。同じ行（左右では同じ組）の後ろに複数の段を渡すと、渡した順に並びます。左右の段は `Left`・`Right` で片側に置け、`Both` は両欄をまたぎます。片側の段では区切り線を差分の行にそろえ、`Both` の段では区切り線を省きます。1列では溝を除く幅を使います。

差分にフォーカスがあるとき、Tab は溝のチェックと `+`、段の操作を行の順に回り、Shift+Tab は逆に回ります。溝の操作にフォーカスがあるときも、コピーと全選択は差分に対して働きます。段の入力にフォーカスがあるときは、その入力自身のキー割り当てを使います。入力中の段を画面外へ流してもフォーカスと入力を保ちます。

`row_count()` は1列では差分の行数、左右では行の組の数を返します。`display_row_count()` は段の分も含む仮想リストの行数です。選択や押下・hover の行番号と `scroll_to_line` は、引き続き `FileDiff::rows` の添字を使います。`set_diff` で差分を替えると段は空になります。
