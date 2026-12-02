# lievre を GPUI に広げる道

lievre のデザイン言語を、GPUI（Zed の UI フレームワーク）でも組めるかを確かめた記録です。試作は `spikes/gpui` に置き、そのあと crate `lievre-gpui` として [packages/gpui](../packages/gpui/README.md) に移しました（11節の 1）。下の記録の道筋は、移したあとの場所で書いています。GPUI の版の選び方（`gpui-pre` 0.3.14）、nix でのビルド、Metal のシェーダーの避け方は、hunk-review の設計（shiroinock/hunk-review#1 の `docs/design.md`）で見極め済みのものを使い、ここでは調べ直していません。

- 土台は `gpui-pre` 0.3.14 だけ。gpui-kit・gpui-component は使わず、作り方を読んだだけです。
- 画面の証跡は、アプリ自身が `Window::render_to_image` で書き出しました（画面の外に開いた窓。画面収録の権限は要らない）。
- 測った数はすべて試作が書き出したもの（[packages/gpui/gallery/report.md](../packages/gpui/gallery/report.md)）で、手で写していません。

## 要点

| 問い                                         | 答え                                                                                                                                                                                                                             |
| -------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| React 版・TUI 版と同じデザイン言語で組めるか | **組める。** トークンから書き出した型だけで、ボタン・段落・見出し・タブ・印・差分の部品を描き、React 版と並べてほぼ同じ見た目になった（下の画面）                                                                                |
| 日本語の組版                                 | **行ける。ただし字間と約物の詰めは自前。** 折り返しと禁則・書体の切り替え・行の高さと字面の中央・`palt` は GPUI のままで足りた。字間（`letter-spacing`）の口が無いので字を並べる要素を足し、約物が続くところの詰めも自前で足した |
| 基準を GPUI でも測れるか                     | コントラスト（WCAG の 4.5:1・3:1）は、描画に依らない中核でそのまま測れる。配置の基準（DESIGN.md「余白と配置」の 3〜5）も、GPUI の描いた四角（`painted_quads`）と字の下線（`painted_underlines`）で測れる。`cargo test` に入れた  |
| 差分の部品                                   | 1列と左右、hunk の左の溝、溝の上端に貼りつくチェックと `+` まで描けた。全文を出し、畳む形は作っていない                                                                                                                          |
| ダークモード                                 | 既定は OS の外観に従い、開いたまま切り替わる（アプリの外観だけを替えて確かめた）。Paper・Ink とも、試作で使う組はすべて下限を超えた                                                                                              |
| nix                                          | 直下の flake の `packages.gpui`（試作のあいだは `spikes/gpui/flake.nix`）。aarch64-darwin で `nix build`・`nix flake check` が通った（手元の nix は sandbox が切ってあり、sandbox ありでは確かめていない）                       |

## 1. 作り

```text
packages/tokens/tokens.json ───┐
packages/tokens/schemes/*.json ┼─ packages/tokens/scripts/build-rust.mjs ─→ src/tokens.rs（Palette・Scheme・字・余白…）
packages/gpui/proposed/*.json ─┘                                              │
                                                             ┌────────────────┘
                                                             ▼
                          src/core（gpui に依らない）：色とコントラスト、行の高さ、テーマ、禁則、差分の形
                                                             │
                                                             ▼
                          src/ui（gpui）：テーマの global、書体、部品、見本の窓
```

- **トークンは手で写さない。** `pnpm run tokens` が tokens.json と一緒に書き出します（`packages/tokens/scripts/build-rust.mjs`。試作のあいだは `scripts/gen-tokens.mjs`）。tokens.json を読み、色の 34 個を `Palette` の欄に、字の大きさ・太さ・行の高さの倍率・余白・角・密度（comfortable / compact）・文字の設定（standard / interface）・動きを定数に書き出します。`var(--lv-…)` の別名は同じテーマの中で引き直します。書き出し忘れは `pnpm test`（`packages/tokens/test/tokens.test.mjs`）が止めるので、リポジトリの CI で気付けます。
- **中核は描画に依らない。** @lievre/tui の `src/core` と同じく、色・コントラスト・4px の格子の行の高さ・テーマ・禁則・差分の形を `src/core` に置き、gpui を import しません。`cargo test` は窓を開かずにこの層を確かめます。
- **配色は値で渡す。** `Theme { scheme: Scheme, mode: Mode, density, typography }` を gpui の global に置き、`Scheme` の名前は `Cow<'static, str>` なので、書き出した `LIEVRE`・`SLATE` のほか、実行時に作った配色も同じ型で入ります。部品はそこから色を引きます。部品は既定の配色を決め打ちしないので、JSON から読んだ配色（lievre#74 のあと）もそのまま入ります。
- **Provider の代わり。** React の `LievreProvider` に当たるのは、根で置く `LievreTheme` の global です。入れ子の Provider（一部だけテーマを替える）は、まだ作っていません。

## 2. 日本語の組版

| 確かめたこと     | GPUI にあるもの                                                                                               | 自前で足したもの                                                                                                                                                                                        | 結果                                                                                                                                                                                                 |
| ---------------- | ------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 和文と欧文の書体 | `Font` の `fallbacks`。macOS では CoreText の cascade list に渡り、字ごとに切り替わる                         | 書体の並びの絞り込み。CSS は入っていない書体を飛ばすが、GPUI は先頭の書体が無いと並び全体を捨てて Helvetica に落ちる。起動時に `all_font_names()` で入っている書体だけに絞る（`ui::stack`）             | `Menlo → Lievre Sans` の並びで、英数字は Menlo、日本語は cascade の書体で描けた。絞り込む前は、等幅の並びの先頭の `Lievre Wide Marks`（Web だけの部分集合）が無いため、等幅が Helvetica になっていた |
| 行の高さ         | `line_height` に px を渡せる。行の箱の上下に (行の高さ − ascent − descent) / 2 を置く（CSS の半行送りと同じ） | 4px の格子に丸める `core::line`（`round(1.7em, 4px)` と同じ答え）                                                                                                                                       | Lievre Sans（16/28・14/24・14/20・22/32）も Lievre Term JP（14.4/24）も、日本語の字面の枠の中央と行の箱の中央の差が 0.00px。書体の側で直した中央そろえが、GPUI でもそのまま効く                      |
| 折り返しと禁則   | ICU4X の行分割（UAX #14、`LineSegmenter`）。折り返しの位置は、shape したあとの字の位置で決める                | 検査だけ（`core::kinsoku`）。行頭禁則（`、。」ー`・小書きの仮名など）と行末禁則（`「（` など）                                                                                                          | 3つの文 × 幅 97 通り（96〜480px）で破れ 0。小書きの仮名を行頭に置かない（ICU の strict）ので、Chrome の既定（`line-break: auto`。画面では「キャッシ／ュ」と分けた）より厳しい。ぶら下げは無い        |
| 字詰め（仮名）   | `FontFeatures` で OpenType の機能を渡せる。`palt` が効く                                                      | なし                                                                                                                                                                                                    | 見出しの `palt` は React 版と同じ詰まり方（下の画面の「「見出し」と、約物の詰め」）                                                                                                                  |
| 字間             | **無い**（`letter-spacing` に当たる style が無い）                                                            | `ui::tracked::Tracked`。GPUI で1行に shape し、字ごとに前の字間の分だけ右へずらして描く。折り返しは GPUI と同じ ICU4X の行分割で、字間を足した幅で決める（`core::tracking`）。見出し（`Heading`）で使う | 見出しの字間（`--lv-tracking-heading` 0.04em）が React 版と同じ幅になった（下の画面）。配置の検査が、字の幅が字間を足した幅であることと、折り返したときの行の箱を見る                                |
| 約物が続くところ | 書体の `chws`（文脈で約物を詰める機能）があれば使えるが、Lievre Sans に `chws` は無い                         | `core::kinsoku::trim_pairs` が `」、`・`」「`・`（「` などの組を見つけ、その字の run にだけ `halt`（半角の約物）を当てる。段落の部品（`Text`）で使う                                                    | Chrome の `text-spacing-trim` と同じく「かっこ」、が詰まった。書体に `chws` を入れたときの見極めは下                                                                                                 |
| 本文の中の等幅   | 1つの段落の中で run ごとに書体を替えられる。字の大きさは段落で1つ                                             | `Text::mono(範囲)`（`.lv-mono` と同じく同じ大きさで Lievre Term JP にする）                                                                                                                             | ベースラインも高さもそろった。React 版の `.lv-mono` は `max(1em, 14.4px)` なので、14px の本文の中では大きさが変わる。GPUI では段落の中で大きさを替えられない                                         |
| 字形の無い字     | cascade に任せる                                                                                              | なし                                                                                                                                                                                                    | `✗`・`⌃` は Lievre Sans にも Lievre Term JP にも無く、システムの書体で描かれる（下の帯の `⌃- 戻る`）                                                                                                 |

見立て：**行ける。自前が要るのは字間と約物の詰めで、どちらも作った。無理なものは見当たらない。** 折り返しはブラウザより禁則に厳しいくらいで、字面の中央そろえも書体の側の直しがそのまま効きます。ただし確かめたのは macOS だけです。gpui の Linux の書体の切り替えはソースに「Linux はまだ fallbacks を設定できない」という注記があり（`text_system.rs` の `TODO`）、Linux では和欧の切り替えが効かない見込みです。

### chws の見極め

Lievre Sans（IBM Plex Sans JP の行の箱だけを直したもの）には `halt` はあるが `chws` は無い。Lievre Sans の写しに、書体自身の `halt` の値から `chws` を足して（fontTools で、`trim_pairs` と同じ組：閉じ括弧・読点の後ろに約物が続けば前を半分、開き括弧が続けば後ろを半分にする文脈の GPOS）、GPUI で確かめた（macOS の CoreText）。

- GPUI は `FontFeatures` の `chws` をそのまま効かせた。`「かっこ」、読点`・`（「引用」）と`・`文。」終わり`・`「a」「b」` の4つで、字の位置が今の自前（`halt` を run ごとに当てる）と全く同じになった。
- `chws` は既定で off の機能なので、書体に足しても Web は `font-feature-settings` で on にしない限り変わらない。
- GPUI は run ごとに shape するので、run の境（本文の中の等幅など、書体や色が替わるところ）をまたぐ組は `chws` では詰まらない。今の自前は文字列から組を探すので、境をまたいでも詰まる。
- 決めたこと：書体に `chws` を足すのは lievre-fonts の側で進める。GPUI を切り替えるか（`trim_pairs` をやめるか、run の境の分だけ残すか）は、その版が出てから決める。

## 3. 基準を GPUI でも測れるか

- **コントラスト**：測れる。組と下限は `@lievre/tokens` の `contrast-rules.json`（[color-scheme.md](color-scheme.md) の 2.1 節）で、`pnpm run tokens` が `src/tokens.rs` の `RULES` に書き出し、`core::rules` が測ります。`cargo test` が両方の配色と両方のテーマで確かめ、`@lievre/tokens/scheme` と同じ見本（`packages/tokens/fixtures/contrast/`）で同じ答えになることも確かめます。結果の表は [report.md](../packages/gpui/gallery/report.md) の「コントラスト」。
- **4px の格子**：行の高さは `core::line` の試験で、DESIGN.md の値（12→20、14→24、16→28、22→32、14.4→24）と同じ答えになることを確かめています。
- **配置（上下左右の中央・操作の高さと余白）**：測れる。`packages/gpui/gallery/tests/layout.rs` が、部品を GPUI のテスト用の窓に描き、描いたものから React 版の `measure-alignment.js` と同じ距離（枠の内側から字までの `l` `r` `t` `b`）を測ります（[packages/gpui/README.md](../packages/gpui/README.md) の「配置の検査」）。
  - 箱は `Window::painted_quads()` の四角。字の位置は GPUI に取り出す口が無いので、外側の div に下線を付け、部品の中の字が継いだ下線（`Window::painted_underlines()`）の左端・幅・高さから、送りの範囲とベースラインを出します。上下は日本語の字面の枠で、左右は送りの範囲で測ります（React 版の左右は墨）。
  - 見たもの：Button（主・副・危険・押せない × Md・Sm × comfortable・compact）、Badge、Tabs、切り替え（SegmentedControl。項目の高さと左右の余白、字の中央、押す・キーで選ぶ、Tab のとまり）、差分の溝のチェックと `+`（1列と左右。横に並び、1行の hunk と隣り合う hunk でも自分の hunk の中に収まって重ならないこと、流すと上端に貼りついて下端で押し上がること）、左右の差分（欄の幅と行番号・コードの位置、空の欄、欄の中の選択と写し、押したイベント、行へ送ること）、Checkbox（箱をラベルの1行目の中央に。折り返しても1行目）、GutterCheckbox（16px の箱を 24px の押せる範囲の中央に）、Kbd（高さ 20px、左右の中央）。すべて、上下 0.8px・左右 0.5px の内に入りました（測った表は試験の出力）。
  - 見つかったこと：GPUI は字の箱を整数の px に丸めて組み、字はその左に寄るので、送りが整数の px でない字（英数字を含むもの）は、最大 0.5px 左に寄ります。基準の内ですが、溝の `+` はちょうど上限です。
- **読み上げ**：部品に AccessKit の役割と名前（`Role::Button`・`Role::Tab` と `aria_selected`・`Role::CheckBox` と `aria_toggled`・切り替えの `Role::RadioGroup` と `Role::RadioButton`・見出しの `aria_level`）を付けました。VoiceOver での確認はしていません。GPUI のテスト用の窓（`TestWindow`）は AccessKit の木を作らないので、試験では読めません。GutterCheckbox は名前を引数で必ず取り、空なら止まります。gpui の要素には AccessKit の「押せない」の状態を付ける口が無いので、押せないチェックは説明（`aria_description`）に「押せない」と書きます。

## 4. 部品と画面の比べ

左が GPUI、右が React 版（`@lievre/react` をソースから描いたもの。[packages/gpui/gallery/compare](../packages/gpui/gallery/compare)）。同じ文、同じ並びです。React 版にファイルのタブ・下の帯・溝のチェックボックスは無いので、右にはありません。フォーカスの輪郭は、React 版ではボタンにだけ出しています（ページで1つしかフォーカスできないため）。

| テーマ | lievre                                           | slate（lievre#74 の配色）                       |
| ------ | ------------------------------------------------ | ----------------------------------------------- |
| Paper  | ![](gpui-foundation/components-lievre-paper.png) | ![](gpui-foundation/components-slate-paper.png) |
| Ink    | ![](gpui-foundation/components-lievre-ink.png)   | ![](gpui-foundation/components-slate-ink.png)   |

| 部品                          | 中身                                                                                                                                                                                                                                                              | hunk-review で使うところ               |
| ----------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------- |
| Button                        | 主・副・控えめ・危険、`Sm`、押せない、フォーカスの輪郭（GPUI に outline が無いので、4px 大きい枠に 2px の線を引いて 2px の間を空ける）                                                                                                                            | `送る`・`コメント`・`取消`             |
| Badge                         | 中立・成功などの印                                                                                                                                                                                                                                                | `下書き 1`・`PR 外`・`ruby-lsp ✓`      |
| Text・Heading                 | 段落（約物の詰め・本文の中の等幅つき）、見出しの4段                                                                                                                                                                                                               | 説明・PR の題                          |
| Tabs                          | タブの並び。進み（`1/3`・`済`、等幅）と印（`PR 外`）、グループの区切りも持てる                                                                                                                                                                                    | 開いたファイルのタブ（L4）             |
| Checkbox・GutterCheckbox      | ラベル付きのチェック（入・切・押せない）と、ラベルを見せない溝のチェック（名前は読み上げとツールチップだけ）。押せないときは、React 版と同じく箱の色は変えずにラベルを `muted` に（溝のチェックには見えるラベルが無く見分けられないので、押せない状態を持たない） | 設定、hunk の見た印（L10）             |
| Kbd                           | キーの印（等幅、高さ 20px）                                                                                                                                                                                                                                       | キーの手引き                           |
| 下の帯                        | 名前と記号（`ruby-lsp ✓ · ts-ls off · 3f9c2e1 · ⌃- 戻る`）                                                                                                                                                                                                        | StatusBar（L6）                        |
| 差分の行・hunk の溝・切り替え | 次の節                                                                                                                                                                                                                                                            | DiffLine・DiffHunk・DiffSplit・L9・L10 |

見た目のずれは、ブラウザが小書きの仮名の前でも折り返すことによる行の分かれ目だけでした（見出しの字間は `Tracked` で合わせた）。

## 5. 差分の部品

| テーマ | lievre                                     | slate                                     |
| ------ | ------------------------------------------ | ----------------------------------------- |
| Paper  | ![](gpui-foundation/diff-lievre-paper.png) | ![](gpui-foundation/diff-slate-paper.png) |
| Ink    | ![](gpui-foundation/diff-lievre-ink.png)   | ![](gpui-foundation/diff-slate-ink.png)   |

上の段は、同じ差分を左は1列（UnifiedDiff）、右は左右（SplitDiff。5.4 節）で、2つ目の hunk（見た印つき）の上端を画面の外まで流した状態です。チェックと `+` は画面の上端に貼りついています。下の段は、1行の hunk と隣り合う hunk（`gallery/src/samples.rs` の `short_hunks`。3つ目は見た印つき）を、左は UnifiedDiff、右は SplitDiff で描いたものです。

- **全文**：`core::diff` は両方のファイルの全部の行を持ち、hunk（`-U3`）は見た印の単位にだけ使います。1列は全行を流し、左右は文脈の行を同じ高さに並べ、hunk の中は消した行と足した行を上から組にして、短い側を空の行で埋めます。試験で「base の全行が左に、head の全行が右にある」ことを確かめています。描くのは `uniform_list` で、見えている行だけです。
- **hunk の溝**：行番号のさらに左の 48px の帯。各行が自分の分の帯を描くので、積み重なって hunk の高さいっぱいになります。見ていない hunk は `surface-sunken`、見た hunk は `selected` の地と左端の `accent` の線。`@@` の行は無く、範囲はチェックの読み上げの名前（変えた行だけ。例：`見た: 14 行 → 14〜15 行`）とツールチップ（`-U3` の範囲。例：`@@ -11,7 +11,8 @@`）だけです。
- **溝の操作**：hunk の1行目に、チェックと `+` を横に並べます（押せる範囲はどちらも 24px 四方で、左がチェック）。高さは行と同じ 24px なので、1行の hunk でも hunk の外に出ず、すぐ下の hunk の操作とも重なりません（hunk-review の設計の「hunk の溝」）。`-U3` の hunk どうしは隣り合いませんが、呼び出し側が隙間を空けずに分けて渡した hunk も、帯と操作を別々に持ちます（左右の行の組も、語の強調の組も、hunk をまたぎません）。

```text
←    48px    →
┌─────┬─────┬────────────────────────
│  ☐  │  +  │       3 +  1行の hunk
└─────┴─────┘   3   4
┌─────┬─────┬────────────────────────
│  ☐  │  +  │   5     −  1行の hunk
├─────┼─────┤
│  ☑  │  +  │       6 +  すぐ下の hunk（見た）
└─────┴─────┘   6   7
```

- **sticky**：チェックと `+` は行の中に描かず、`uniform_list` の `UniformListDecoration` で、リストの上に重ねる層として描きます。上端の位置は `max(hunk の上端, 画面の上端)` を `hunk の下端 − 操作の高さ`（24px）で頭打ちにしたものです。注意：GPUI がこの層に渡す `bounds` は、スクロールの分だけもうずらしてあります（内容の座標）。画面の座標のつもりで計算すると、操作が見えなくなります。
- **チェックボックス（L10）**：見せるのは 16px の箱で、押せる範囲は 24px 四方（WCAG 2.5.8）。名前は必ず付けます。
- **語の強調**：変わった行の組の、間の違うところにトークン `diff-add-emphasis`・`diff-del-emphasis`（9節）の地を付けます。組にするのは、半分以上が同じままの行どうしだけです（上から順に組にすると、書き直した行が端から端まで塗られたため）。1列では、一続きの変更の中で似た行を探して組にし、左右では、隣に並んだ行どうしだけを比べます（離れた行の強調が隣に出ないように）。
- **作っていないもの**：横に長い行の横スクロール（今は切っている）、キー操作（Space・j/k）、範囲を選んでコメントする操作。

## 5.1 コードの表示（CodeView）と色分け

| テーマ | lievre                                     | slate                                     |
| ------ | ------------------------------------------ | ----------------------------------------- |
| Paper  | ![](gpui-foundation/code-lievre-paper.png) | ![](gpui-foundation/code-slate-paper.png) |
| Ink    | ![](gpui-foundation/code-lievre-ink.png)   | ![](gpui-foundation/code-slate-ink.png)   |

hunk-review の試しと同じ 9000 行の `.ts`（`gallery/src/samples.rs` の `long_ts`）を、4500 行目あたりまで流し、3行ほどを選んだ状態です。

- **CodeView（L0）**：読むだけの全文の表示。全部の行を持ち、`uniform_list` で見えている行だけを描きます。行番号の溝、等幅の 24px の行、押した位置（行と行の中のバイト）のイベント（`CodeViewEvent::Pressed`。⌘ / Ctrl を押しながらのクリックで定義へ飛ぶ口）、行へ送る（`scroll_to_line`）、ドラッグとシフトのクリックで選ぶ、⌘C / Ctrl+C で写す、⌘A / Ctrl+A で全部を選ぶ。選んだ行の行番号は `muted` にします（`subtle` は Paper の `selected` の上で 4.5:1 に届かない）。
- **色分け（L3）**：`core::syntax` が tree-sitter（`tree-sitter-highlight`）の capture を `code-*` のトークンに写し、行ごとのバイトの範囲で返します。gpui に依らず、色はテーマから引くので、外観が替わってもパースし直しません。文法は feature で選びます（`lang-typescript`（TSX も）・`lang-javascript`・`lang-ruby`）。
- **トークン（T4）**：`--lv-code-keyword`・`-string`・`-number`・`-comment`・`-function`・`-type`・`-constant`・`-variable`（`text` と同じ）・`-punctuation`（`muted` と同じ）を tokens.css に足しました。`surface-raised`・`success-soft`・`danger-soft`・`selected` と、語の強調の地（9節）の上で 4.5:1 を超える組は contrast-rules.json にあります。
- **測った値**（aarch64-darwin、`nix build .#gpui` の `lievre-gpui-gallery --page code --measure`）：起動から最初の絵まで 0.24〜0.38 秒（手元の release で、その起動の1回目だけ 0.97 秒）。そのうち 9001 行（最後の改行のあとの空の行を含む）の色分けは 78〜118 ms。最初の絵の 0.5 秒あとの RSS は 130〜131 MB（`/usr/bin/time -l` の最大は 136 MB）。うち約 43 MB は lievre の書体で（書体を読まないと 87 MB）、ほかのページ（components 123 MB・diff 112 MB）より 7〜19 MB 多いだけです。試し（gpui-kit、書体はシステムのもの）は 0.1〜1 秒・約 70 MB でした。
- **タブ**：GPUI の字はタブを広げないので、4桁ごとの位置（日本語の字は2桁）まで空白にして描き、押した位置と写す文字はもとのバイトで返します（`core::code::Tabs`）。
- **作っていないもの**：検索、横に長い行の横スクロール（今は切っている）、ドラッグで画面の外へ出たときの送り、選んだ空の行の印、色分けを UI の外で回すこと（`set_spans` の口だけ用意した）。

## 5.2 1列の差分の全文（UnifiedDiff）

| テーマ | lievre                                        | slate                                        |
| ------ | --------------------------------------------- | -------------------------------------------- |
| Paper  | ![](gpui-foundation/unified-lievre-paper.png) | ![](gpui-foundation/unified-slate-paper.png) |
| Ink    | ![](gpui-foundation/unified-lievre-ink.png)   | ![](gpui-foundation/unified-slate-ink.png)   |

9000 行の `.ts`（`long_ts`）の 50 関数ごとに、戻り値の行を1つ書き直し、注釈を1行足し、関数を1つ消した差分（9120 行・180 hunk、`gallery/src/samples.rs` の `long_diff`）を、書き直した行のあたりまで流し、2行ほどを選んだ状態です。

- **UnifiedDiff（L1 の最初の形）**：`ui::unified`。呼び出し側が `core::diff::FileDiff`（行と hunk）を渡して作り、差分は自分で取りません（行を総当たりで比べる LCS は n×m の表で、9000×9000 行だと 300 MB を超えるため）。`FileDiff::from_rows` は、並べた行から `git diff -U3` と同じまとめ方で hunk を組みます。
- **行**：CodeView と同じ 24px の行（行の描き方・選択・押した位置は CodeView と分け合い、差分の行の中身・色分け・溝は SplitDiff と分け合う `ui::diff`）。行番号の溝は古い・新しいの2列で、印の欄（`−` は `danger`、`+` は `success`）、消した行は `danger-soft`、足した行は `success-soft` の地。語の強調（`diff-del-emphasis`・`diff-add-emphasis`）は 5節の1列と同じ組み方で、一続きの変更の中の行の組が 40000 を超えると付けません（組を探すのが行の数の積になるため）。選んだ字の地は、足した行・消した行でも `selected` です（9節の T3）。
- **色分け**：`highlight(base, head, syntax)` で base と head の全文を色分けし、消した行は base の、ほかの行は head の、その行の番号の色を引きます（行だけを色分けすると、複数行の文字列や注釈の途中で色が崩れるため）。UI の外で回すなら、`Syntax::highlight` の結果を `set_spans` に渡します。1000 バイトを超える行（minify したものなど）は1色で描きます（`set_color_limit` で変える。`None` で全部の行を色分け）。
- **選ぶ・写す・送る**：CodeView と同じ（ドラッグとシフトのクリック、⌘C / Ctrl+C、⌘A / Ctrl+A、`scroll_to_line`）。位置の行は差分の行の番号で、写すのは行の中身だけ（印と番号は入れない）。押したときの `UnifiedDiffEvent::Pressed` には、その行の base と head の行番号も入れます（定義へ飛ぶとき、どちらのファイルを引くかを決めるため）。行番号から行を引くのは `FileDiff::row_of_new`・`row_of_old`。
- **hunk の溝**：`show_hunks(true)` で、5節の溝（幅 48px。チェックと `+` を横に並べた sticky）を行番号の左に出します（既定は出さない。hunk-review の段1では使わず、段2で足す）。チェックを替えると `UnifiedDiffEvent::Viewed` が出ます。見た印は `set_viewed`（hunk の数に長さをそろえる）と `viewed` で読み書きします。溝の層は下の行に重なるので、チェックと `+` の箱は押したことを下に通しません（通すと、下の行の選択が消えて `Pressed` が出る）。ホイールは通すので、箱の上でも差分は流れます（`occlude` はホイールも止めるので使わず、`block_mouse_except_scroll` にした）。
  - **測った値**（aarch64-darwin、`nix build .#gpui` の `lievre-gpui-gallery --page unified --measure`、4回）：起動から最初の絵まで 0.32〜0.36 秒。そのうち差分の行を作るのが 2 ms、base と head の色分けが 123〜136 ms。最初の絵の 0.5 秒あとの RSS は 146 MB（1回目だけ 154 MB。`/usr/bin/time -l` の最大も同じ）。溝（`show_hunks`）と切り替えを足す前（同じ機械で 4回測り直した）は 0.32〜0.38 秒・146〜147 MB で、変わりません。
- **作っていないもの**：横に長い行の横スクロール、キー操作（j/k・Space）、範囲を選んでコメントする操作。

## 5.3 左の帯のファイルの行（FileListItem）とタブを選ぶ口

5.2 節の画像の左の帯と、3節の components のページの「タブ」です。

- **FileList（L5）**：`ui::file_list`。ファイルの一覧（`ListBox`）で、行は FileListItem、間にグループの見出し FileListGroup（`PR (4)`）を置きます。見出しと、その下の次の見出しまでのファイルは、一覧の中の1つの `Group`（名前は見出しの字）にまとめます（listbox の子にできるのは option と group だけなので、見出しの役は付けない）。開いているファイルは呼び出し側が持ち（Tabs と同じ）、`on_select(index)` が押した・選んだファイルの番号（見出しは数えない）を渡します。押す、フォーカスのある行で Enter / Space、↑ ↓ Home End（フォーカスも移して選ぶ。端では回らない）。Tab のとまりは開いている行だけで、Tab で一覧の外へ出ます。
- **FileListItem**：ファイル名、ディレクトリ（小さく `muted`、長いものは頭から切って深いフォルダを残す）、進み（`1/3`・`済`、等幅）、選んでいる状態（`selected` の地、左端の 2px の `accent` の線、太字の名前。地だけに頼らない）。進みは切らず、長い名前は進みの手前で `…` にします（ディレクトリが先に 0 まで縮む）。高さと左右の余白は密度の操作の高さ（comfortable 40px・compact 32px、余白はその 0.4 倍）。見出しも同じ高さで、字は行の名前と同じ左に並びます。読み上げの名前は名前・ディレクトリ・進みをつなげたもの。
- 行は全部描きます（PR のファイルは多くて数百）。親より長いと一覧が流れ、開いたファイルが替わるたびに（押したとき・キーで選んだとき・呼び出し側が替えたとき）見える位置へ送ります。グループで包むと `ScrollHandle::scroll_to_item` は行に届かないので、行の高さがそろっていることを使って、送る先を自分で出します（一覧の高さは前の絵から読むので、最初の絵ではもう1度描いて送る）。後で仮想のリストにしても行は変えずに済みます。全体の進みの棒（設計の L5 にある）は、まだ作っていません。
- **タブを選ぶ口**：`Tabs::on_select(index)`。押す、フォーカスのあるタブで Enter / Space、← → Home End（WAI-ARIA のタブの形で、動かすと選ぶ）。キーで動かしたときはフォーカスも移し、Tab のとまりは選んだタブだけです（Tab で並びの外へ出る）。閉じる口（× や中クリック）はまだ作っていません。
- **多いタブ**：並びの幅に入らないタブは横に流れ（トラックパッド、Shift とホイール）、選んだタブが替わるたびに見える位置へ送ります（押したとき・キーで選んだとき・呼び出し側が替えたとき）。下の 1px の線は並びの幅のままです。注意：GPUI の flex の子は既定で中身の幅より狭くならないので、Tabs を置く列には `min_w_0()` が要ります（無いと、列ごと広がって流れない）。
- 配置の検査：FileListItem の高さと左右の余白・名前の字面の中央・見出しの高さと字の左・長い名前でも進みが行の中にあること・押す・キーで選ぶ・15 行を 3 行の高さに入れて、呼び出し側が選んだときと Home・End のときに選んだ行が見えること、タブの押す・キーで選ぶ、18 個のタブで 1・10・18 番目を選んだときに選んだタブの線が並びの幅の中にあること。

## 5.4 左右の差分（SplitDiff）と切り替え（SegmentedControl）

| テーマ | lievre                                      | slate                                      |
| ------ | ------------------------------------------- | ------------------------------------------ |
| Paper  | ![](gpui-foundation/split-lievre-paper.png) | ![](gpui-foundation/split-slate-paper.png) |
| Ink    | ![](gpui-foundation/split-lievre-ink.png)   | ![](gpui-foundation/split-slate-ink.png)   |

5.2 節と同じ 9120 行の差分を左右で開き、同じ書き直した行のあたりまで流して、右の欄の3行ほどを選んだ状態です。

- **SplitDiff（L8）**：`ui::split`。UnifiedDiff と同じ `FileDiff` を渡して作り、行の中身・色分け・選択・押した位置・hunk の溝を分け合います。左の欄が base の全文、右の欄が head の全文で、`uniform_list` の1行が左右の2欄を持つので、流しても左右はずれません。消した行と足した行は上から組にして並べ、片側に行が無いところは `diff-filler`（9節）の地の空の欄にします（番号も字もありません）。欄の幅は半分ずつで、間に 1px の `border` の線を引き、行番号は欄ごとに1列です。語の強調は、隣に並んだ行どうしだけを比べます。
- **選ぶ・写す**：選択は始めた欄に留まり、その欄のファイルの行だけを選んで写します（空の欄は飛ばす）。もう片方の欄の上へドラッグすると、選んでいる欄の同じ高さの行の端まで伸びます。空の欄を押しただけでは何も選ばず、イベントも出ません（そこから行へドラッグすると選べます）。シフトのクリックは同じ欄の選択を伸ばし、⌘A / Ctrl+A は選んでいる欄（無ければ右）のファイル全体を選びます。
- **口**：押すと `SplitDiffEvent::Pressed { side, position, old, new, modifiers }`、チェックを替えると `SplitDiffEvent::Viewed { hunk, viewed }`。位置の行は UnifiedDiff と同じ差分の行の番号で、`scroll_to_line` もその番号を取り、その行を描く行へ送ります。
- **hunk の溝**：`show_hunks(true)` で、左の欄の左に1本出します。帯の高さは、その hunk を描く行（左右の組）の分です。見た印は `viewed`・`set_viewed` が UnifiedDiff と同じ形なので、1列と左右を切り替えても引き継げます。選択と流した位置は引き継ぎません（呼び出し側が `scroll_to_line` で合わせます）。
- **SegmentedControl（L9）**：`ui::segmented`。2つか3つの短い選択肢から1つを選ぶ切り替え（1列｜左右）で、形は React 版の `.lv-segmented` と同じです。選ぶのは呼び出し側で、`on_select(index)` が押した・キーで選んだ番号を渡します。選んだ項目は `accent` の線・`selected` の地・太字（色だけに頼らない）。大きさは密度の操作の高さ（`Md`）と 32px（`Sm`）。React 版と同じく、← → ↑ ↓ Home End はフォーカスだけを移し、Enter / Space で選びます。Tab のとまりは選んだ項目だけで、読み上げは `RadioGroup` と `RadioButton` です。
- **試作の DiffView**：SplitDiff と SegmentedControl に置き換えて消しました（`DiffView`・`Layout`・`layout_switch`）。自分で行を比べる作りで大きいファイルに使えず、見本の窓と配置の検査は新しい部品で足りるためです。hunk-review が固定している版は UnifiedDiff と `FileDiff` の側だけを使っています。
  - **測った値**（同じ 9120 行・180 hunk の差分を `--page split --measure`、4回）：起動から最初の絵まで 0.34〜0.37 秒（1回目だけ 0.71 秒）。そのうち左右の行の組み立てが 17〜19 ms、base と head の色分けが 128〜140 ms。最初の絵の 0.5 秒あとの RSS は 148 MB（`/usr/bin/time -l` の最大も 148 MB）で、1列（146 MB）より 2 MB 多いだけです。1列と左右はどちらも差分の全行を持ち、描くのは見えている行だけです。
- **作っていないもの**：欄ごとの横スクロール（設計の L8 にある。UnifiedDiff にも横スクロールは無く、長い行は欄の端で切れる）、行の折り返し、キー操作（j/k・Space）、範囲を選んでコメントする操作。

## 6. テーマと外観

- 既定は OS の外観に従います（`--theme system`）。起動したときは `App::window_appearance()` を読み、開いたままの切り替えは `Window::observe_window_appearance` で受けて、テーマの global を替えて `refresh_windows()` で描き直します。色はテーマから引くので、部品を作り直す必要はありません。`--theme paper|ink` で固定できます。
- 確かめ方：`--capture` の最後に、このアプリの外観（`NSApp.appearance`）だけを反対に替え、開いたままの窓のテーマが替わることを確かめました（OS の設定は触らない）。手元では `ink → paper（開いたまま）` と出ました。
- 差分の色は両方のテーマ・両方の配色で下限を超えます（[report.md](../spikes/gpui/report.md)）。足した行の字 14.48〜14.70（Paper）・11.59〜11.65（Ink）、消した行の字 14.11〜14.33・12.18〜12.24、行番号（`subtle`）は最も低い slate の Paper の消した行で 4.97。
- 見つかったこと：見た hunk の地（`selected`）の上に、空のチェックの輪郭（`border-strong`）を置くと 2.67（Paper）・2.47（Ink）で 3:1 に届きません。見た hunk のチェックは `accent` で塗るので、輪郭は `accent / selected`（5.08 以上）になり、問題は起きません。チェックを外したまま見た地に置く形（たとえば「一部だけ見た」）を作るなら、輪郭の色を別に決める必要があります。

## 7. DESIGN.md とのずれ

| DESIGN.md の約束                                                  | GPUI の試作                                                                                                                                                                                                                                       |
| ----------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 本文16px・操作14px・補助12px、等幅は 14.4px より小さくしない      | 同じ（トークンから書き出した値）                                                                                                                                                                                                                  |
| 行の高さは4pxの格子（`round(1.7em, 4px)`）                        | 同じ（`core::line`）                                                                                                                                                                                                                              |
| 色は役割で使う                                                    | 同じ。差分の足した・消したは状態の色の面（`success-soft`・`danger-soft`）、選択と見た印はウルトラマリンの系統                                                                                                                                     |
| 面と線で階層。影を使わない。フォーカスの輪郭は残す                | 影は使っていない。輪郭は GPUI に outline が無いので枠で描いた。ボタン・タブ・溝の操作・切り替えに `focus_visible`（キーボードで動かしたときだけ）で付けた。**キーボードで動かしての確かめはしていない**（見本の画像の輪郭は、印として描いたもの） |
| 片側だけの色の帯を飾りに使わない                                  | hunk の溝の左端の線は「見た」という状態の印（選択中の行の線と同じ扱い）                                                                                                                                                                           |
| 見出しの字間 0.04em と `palt`                                     | 同じ（字間は `Tracked`）                                                                                                                                                                                                                          |
| 等幅の中の約物を全角にする（`Lievre Wide Marks`）                 | **できていない。** `Lievre Wide Marks` は Web の部分集合で、デスクトップの書体として配っていない。等幅の中の `…` `※` などは端末と同じく半角                                                                                                       |
| 本文の書体の並び（`Lievre Sans` → `IBM Plex Sans JP` → システム） | 同じ並びを使う。入っていない書体は飛ばす（自前の絞り込み）                                                                                                                                                                                        |
| 上下左右の中央を測る（`pnpm run test:layout`）                    | 同じ基準で `cargo test` が測る（3節）。見出しは字間と行の箱も見る。フォーカスの輪郭と、本文の段落は見ていない                                                                                                                                     |
| タッチの画面で 44px                                               | 対象外（デスクトップだけ）                                                                                                                                                                                                                        |

## 8. nix

試作のあいだは、試作だけの flake にしていました（`spikes/gpui/flake.nix`）。正式にしたときに、直下の flake の `packages.gpui`・`apps.gpui`・`devShells.gpui`・`checks.gpui`・`checks.gpui-tokens` に移しました（作り方は `packages/gpui/package.nix`）。

- 直下の `nix flake check` は、Node のライブラリと一緒に Rust の gpui（依存がおよそ 700 個）までビルドします。リポジトリの CI は `nix flake check` を流していない（「Nix のハッシュ」は pnpm の依存だけを取る）ので、ほかの PR の検査は重くなりません。
- Node のビルドの入力（`src`）からは `packages/gpui` を外しているので、Rust を変えても Node のライブラリは作り直しになりません。

確かめたこと（aarch64-darwin）：

- `nix build .#gpui` が通った（ビルドの中で `cargo test --workspace` の 20 件も流れる）。ビルドのログに `xcrun`・`metal` は無い（`gpui-pre-platform` の `runtime_shaders`）。
- `nix flake check` が通った。x86_64-linux・aarch64-linux は `nix flake check --all-systems --no-build` で評価まで通した。
- **sandbox ありでは確かめていない。** 手元の nix は `sandbox = false` で、`--option sandbox true` は信頼されたユーザーでないため無視された（`ignoring the client-specified setting 'sandbox'`）。hunk-review の試しでは sandbox ありで通ったと引き継いでいるが、この flake では見ていない。正式にするときに CI（macOS のランナー）で確かめる。
- 書体は lievre-fonts の公開のリリースから `fetchurl` で取り（`fonts.json` のハッシュで固定）、`wrapProgram --set-default LIEVRE_FONT_DIR` で渡す。ビルドの中でネットワークに出ない。
- 実行ファイルは 9.4MB（リリースビルド）。`/usr/local`・`/opt/homebrew` を指さない。

確かめていないこと：Linux のビルドと起動（手元にビルダーが無い。`buildInputs` と `LD_LIBRARY_PATH` は nixpkgs の zed-editor と同じ形にした）。

## 9. 差分の地のトークン

語の強調の地は、tokens.css にあります（hunk-review#1 の T1）。配色（schemes/）が省くと、既定の値で補います（lievre#74 の「既定で補う」）。

| トークン                  | 使い道                 | Paper（lievre・slate） | Ink（lievre・slate） | `text` との比（Paper / Ink） | いちばん低い `code-*` |
| ------------------------- | ---------------------- | ---------------------- | -------------------- | ---------------------------- | --------------------- |
| `diff-add-emphasis`（T1） | 足した行の、変わった語 | `#b9e4d6`              | `#1d5446`            | 12.27〜12.46 / 7.57〜7.61    | 4.53                  |
| `diff-del-emphasis`（T1） | 消した行の、変わった語 | `#f6c8c1`              | `#6a302a`            | 11.31〜11.49 / 8.81〜8.86    | 4.60                  |

`text` と色分けの字（`code-*`。T4）はどちらの上でも 4.5:1 を超えます。組は contrast-rules.json にあり、TypeScript と Rust の試験が全部の配色と両方のテーマで確かめます。

選択が足した行・消した行に重なったときの地（hunk-review#1 の T3）はトークンを足さず、選んだ行は `selected` のままにします（ユーザーの決め、2026-11-30。行の地との色の差がいちばん見やすいため）。`selected` の上の `text`・`muted`・`code-*` が 4.5:1 に届くことは、contrast-rules.json の組が確かめています。

左右の差分の空の欄の地 `diff-filler`（T2）も tokens.css にあります。字は載らないので、条件は隣り合う行の地と明るさで見分けられること（1.2:1 以上。組は contrast-rules.json）です。案のとき当てていた `surface-sunken` は、Paper の足した行・消した行の地との比が 1.02・1.00 しかないので使いません。

| 配色・テーマ  | `diff-filler` | 文脈の行（`surface-raised`） | 足した行（`success-soft`） | 消した行（`danger-soft`） |
| ------------- | ------------- | ---------------------------- | -------------------------- | ------------------------- |
| lievre・Paper | `#d2d5e3`     | 1.46                         | 1.24                       | 1.21                      |
| lievre・Ink   | `#05061a`     | 1.26                         | 1.50                       | 1.43                      |
| slate・Paper  | `#d2d5d8`     | 1.47                         | 1.25                       | 1.22                      |
| slate・Ink    | `#05090d`     | 1.27                         | 1.50                       | 1.42                      |

Ink の `diff-filler` は、見ていない hunk の溝の帯（`surface-sunken`）とほとんど同じ明るさなので、左の欄の空のところは帯とつながって見えます（文脈の行より 1.2:1 以上暗くすると避けられません）。

## 10. lievre#74（配色の差し込み）との関係

- 配色 slate の正は `packages/tokens/schemes/slate.json`（#74 の 3.3 節。読み込む側は `seed` を見ない）。書き出した `Scheme` の型は、テーマ（Paper / Ink）の両方を持つ配色で、名前も #74 に合わせています。
- 実行時に JSON から読むのは `core::schemes`：`LIEVRE_SCHEME` → `[lievre] scheme` → 既定の順で決め、足りないトークンは既定で埋め、形とコントラストの規則で検査し、落ちれば既定に戻して標準エラーに1行。
- 触るファイルは #74 と重なりません（`pnpm run check:overlap`）。

## 11. 正式にするなら

1. **置き場所**（済み）：`packages/gpui`（crate の名前は `lievre-gpui`）。直下に Cargo のワークスペースを置き、直下の flake の出力に足す。見本の窓と測りの道具は、別の crate `lievre-gpui-gallery`（`packages/gpui/gallery`）にした。`gpui-pre` は `=` で固定し、hunk-review と同じ版にそろえる（上げるのは月に1度ほど、手で）。
2. **トークン**（済み）：`@lievre/tokens` の `pnpm run tokens` が、tokens.json と一緒に Rust の `tokens.rs` も書き出す（今の `gen-tokens.mjs` を移す）。書き出し忘れは `pnpm test` で止める。
3. **確かめの決まり**：#74 の `contrast-rules.json` を Rust からも読み、React・TUI・GPUI が同じ組と下限で検査する。差分の地のトークン（9節）は tokens.css に移す（T1・T2 とも済み）。
4. **配置の検査**（済み）：`painted_quads()` と字の下線から、上下左右の中央・操作の高さと左右の余白を測る試験を作った（`packages/gpui/gallery/tests/layout.rs`。React 版の `test:layout` に当たるもの）。部品を足したら、ここにも足す。
5. **組版の自前**：字間を出す要素は作った（`Tracked`）。約物の詰めの `chws` は見極めた（2節の「chws の見極め」）。Lievre Sans に `chws` を足すのは lievre-fonts の側で進め、GPUI を切り替えるか（`trim_pairs` をやめるか、run の境の分だけ残すか）は、その版が出てから決める。`Lievre Wide Marks` をデスクトップでも配るかは、まだ決めていない。
6. **部品**：hunk-review の段 0（hunk-review#1 の「作る順番」）に合わせ、CodeView（L0）と色分け（L3・T4）、差分（L1・L2・L8・L9・L10）、FileTab（L4）、FileListItem（L5）、StatusBar（L6）、Banner（L7）、Textarea（IME）を足す。フォーカスの輪郭をキーボードで動かして確かめ、配置の検査にも入れる。
7. **Linux**：CI で `nix build` を流し、書体の切り替えが効かない件（2節）を確かめる。
8. **配色**：#74 のマージのあと、JSON から読む・既定で埋める・`[lievre] scheme` → `LIEVRE_SCHEME` の順を作る。
