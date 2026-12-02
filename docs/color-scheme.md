# 配色を外から差し込む作りの設計

lievre 全体（`tokens.json`、`@lievre/react`、`@lievre/tui`、GPUI 版の `lievre-gpui`）を、配色を外から差し込める作りにするための設計です。既定の見た目は今のままにし、自分で作った配色を作って当てるのを楽にします。

まだ何も実装していません。確かめのための試作を [spikes/color-scheme](../spikes/color-scheme/README.md) に置き、その結果をこの文書に書いています。

## 要点

10 個の問いは、すべてユーザーが決めました（最後の「決めたこと」）。

| 決めること     | 決めたこと                                                                                                                                         | 節    |
| -------------- | -------------------------------------------------------------------------------------------------------------------------------------------------- | ----- |
| 配色の形       | 34 個の色のトークンを、Paper と Ink の両方とも全部書いた JSON を1つの正にする。読み込む側は全部書いた形だけを読む                                  | 1.2   |
| シードから作る | 全部書いた形を書き出すツールの入力にする。読み込む側はシードを知らない                                                                             | 1.2   |
| 生成の色空間   | OKLCH。トークンごとに既定の明るさ（L）を保ち、色相と彩度だけをシードから決め、足りない組だけ明るさを動かして直す                                   | 1.4   |
| 満たさない配色 | 読み込むときは断って既定に戻し、理由を1行で出す。ツールでは理由と、直した値の案を出す（書き戻すのは頼まれたときだけ）                              | 2.2   |
| 確かめの決まり | 今は React のテストと TUI に分かれている組と下限を、1つのデータ（`@lievre/tokens`）にまとめ、React・TUI・ツール・GPUI が同じものを読む             | 2.1   |
| 手元のツール   | `@lievre/tokens` に `lievre-scheme`（`check`・`suggest`・`new`・`css`）。`nix run github:shiroinock/lievre#scheme -- check slate.json` で流せる    | 2.3   |
| React          | `LievreProvider` の `scheme`。名前なら書き出した CSS（`data-scheme`）、JSON なら検査してから CSS 変数を当てる                                      | 3.1   |
| TUI と GPUI    | `$XDG_CONFIG_HOME/lievre/schemes/<名前>.json` から読む。アプリの設定は `[lievre] scheme = "slate"`（名前かパス）、その場の上書きは `LIEVRE_SCHEME` | 3.2〜 |
| 試しの配色     | `slate`（青を抑えたもの）。190 組すべてを満たす（5 節）                                                                                            | 5     |

## 今の作り

- 色の正は `packages/tokens/tokens.css`。`.lievre` が Paper、`.lievre[data-theme='ink']` が Ink の値を持ち、`pnpm run tokens` で `tokens.json` に書き出す。色のトークンは1モードに 34 個（`overlay` の透明度つきと、`focus` の別名 `var(--lv-accent)` を含む）。
- `@lievre/react` の部品は、色を必ずトークンから引く（stylelint の `lievre/colour-tokens`）。だから CSS 変数の値を替えれば、部品の色は全部替わる。デモに試しの配色を CSS 変数で当てると、手を入れずに全部が替わった（5 節の画面）。
- ただし、トークンを通らない色が3つある。
  - 経年の試作（`age="light" | "heavy"`）の焼いた CSS（`packages/react/src/styles/wear/age.css`）は、既定の配色から計算した値を直に持つ。質感の試作の `wear.config.json` の `tones` も、テーマごとの色を直に持つ。
  - ロゴ（`logo/`）は窓の塗りが既定の `--lv-accent` と同じ色で固定されている。
  - 見本集（Claude の Design System の Artifact）は既定の配色だけで書き出している。
- 面のトークン（`--lv-bg`・`--lv-surface*`・`--lv-frame*`・`--lv-on-frame*`）を `@layer lievre.tokens` の外で定義すると、stylelint の `lievre/surface-tokens` が止める。
- コントラストの検査は3か所に分かれている。Web は `packages/react/src/test/contrast.test.tsx`（`tokens.json` の値で測る）、端末は `packages/tui/src/core/palette.ts` の `PAIRS`（256 色に落とすときにも使う）、GPUI は `packages/gpui/src/core/rules.rs` の `RULES`（タブの線と差分の行の組を持つ）。（あとの作業で、Web と GPUI は 2.1 節の `contrast-rules.json` を読むように替えた。端末の `PAIRS` はまだ別。）
- `@lievre/tui` は `tokens.json` を import して、`hex(theme, name)` で色を引く。
- GPUI 版は `packages/gpui`（crate `lievre-gpui`）にある。`pnpm run tokens` が `src/tokens.rs` に色の `Palette` と配色の `Scheme`（`LIEVRE`・`SLATE`）を書き出す。`SLATE` の元は `packages/gpui/schemes/slate.json`（この設計の試作の `slate.json` を写したもの。足りない色は 1.3 節の b のとおり既定で補う）。見本の窓は `--scheme` と `LIEVRE_SCHEME` で配色を選べる。設定ファイルの `[lievre] scheme` と、JSON を実行時に読むのはまだ無い。（あとの作業で、slate は `@lievre/tokens` の `schemes/` に移し、JSON を実行時に読む `core::schemes` を足した。）差分の語の強調などの案のトークンは `packages/gpui/proposed/tokens.json` に置いている。（あとの作業で、語の強調の地と `diff-filler` は tokens.css に移した。いま案は無い。）配色の差し込みは、この作りを `@lievre/tokens` の正に寄せる形で進める（3.3 節）。

言葉の決まり：この文書では、Paper と Ink を **テーマ**、両方のテーマの色の値をひとまとめにしたものを **配色** と呼びます。今のリポジトリでは Storybook のツールバーやデモの切り替えで、Paper / Ink を「配色」と呼んでいる所があります（`packages/react/.storybook/preview.tsx`、`App.tsx` の `aria-label`、`docs/quality-gate.md`）。そちらは「テーマ」に言い換えます（決めたこと 1）。

## 1. 配色の形

### 1.1 何を差し替えるか

- 差し替えるのは **色のトークン 34 個だけ**。名前（`bg`・`accent`・`frame` など）は変えない。字・余白・角・密度・動きは配色に入れない。配色を替えても配置の基準（`pnpm run test:layout`）は変わらない。
- 1つの配色は、Paper と Ink の **両方** の値を持つ。片方だけの配色は作らない。OS の外観に従う画面（hunk-review の `theme = "system"`）で、外観を替えたら別の配色の色が混ざる、ということを起こさないため。
- 状態の色（`success`・`warning`・`danger`・`info` と `*-soft`・`on-danger`）も差し替えられる。ただし DESIGN.md の約束（緑・黄・赤は状態だけ、選択に緑を使わない）は配色を替えても変わらない。色相が約束を守っているかは、コントラストと違って数で決めにくいので、ツールは警告にとどめる（2.1 節の最後）。

### 1.2 全部を書く形と、シードから作る形

| 案                              | 中身                                                            | よいところ                                                                                   | 困るところ                                                                                         |
| ------------------------------- | --------------------------------------------------------------- | -------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------- |
| A. 全部を書く                   | 34 個 × 2 モードの値を全部書く                                  | 読み込む側が簡単（引くだけ）。検査は書いた値そのものにかかる。どの言語でも同じ答え           | 手で 68 個を書くのは重い                                                                           |
| B. シードだけ                   | 地の色相、強調の色など数個だけを書き、読み込む側が全部を作る    | 作るのが楽。トークンが増えても配色を直さずに済む                                             | 生成の手順を TypeScript と Rust の両方に持ち、同じ答えを出し続けないといけない。検査が実行時に回る |
| C. シード＋上書き               | シードから作り、気に入らないトークンだけ値を書く                | 楽さと細かさの両方                                                                           | B の困るところをそのまま持つ。上書きがシードの変更でどう効くかが読みにくい                         |
| **D. 正は A、シードはツールへ** | 読み込む側は A だけを読む。シードはツールの入力で、A を書き出す | 読み込む側は A の簡単さのまま。作る人はシードから始めて、出た A の気に入らない所だけを直せる | シードを変えたら書き出し直す手間がある                                                             |

**D に決めました**（決めたこと 3）。生成は色の計算と直しの繰り返しを含み、React・TUI・GPUI（Rust）の3か所で同じ答えを出させるのは割に合いません。生成はツール（Node）の中に1つだけ置き、読み込む側は書いた値を引いて検査するだけにします。シードは、書き出した配色の `seed` に記録として残し、`lievre-scheme new` で同じシードから作り直せるようにします（読み込む側は `seed` を見ない）。

### 1.3 JSON の形とスキーマ

```json
{
  "$schema": "https://raw.githubusercontent.com/shiroinock/lievre/main/packages/tokens/color-scheme.schema.json",
  "name": "slate",
  "title": "スレート",
  "lievre": 1,
  "seed": { "neutral": { "hue": 250, "chroma": 0.022 }, "…": "…" },
  "paper": { "bg": "#f3f4f5", "surface": "#fbfbfc", "…": "…", "focus": "var(--lv-accent)" },
  "ink": { "bg": "#0c1116", "surface": "#121a23", "…": "…", "focus": "var(--lv-accent)" }
}
```

- キーは `tokens.json` と同じで、`--lv-` を付けない。
- 値は `#rrggbb`、同じモードの別のトークンを指す `var(--lv-名前)` のどちらか。透明度つきの `#rrggbbaa` は `overlay` にだけ許す。コントラストは不透明な6桁で測るので、文字の色が透けると、測った比と画面が食い違うため。透明度つきの値をじかに書いたものはスキーマと `check` で、別名で透明度つきの色を指したもの（`"text": "var(--lv-overlay)"`）は `check` で止める（JSON Schema では別名の行き先までは見られない）。読み込む側（TypeScript と Rust）も `check` と同じく別名をたどって見る。別名の書き方は `tokens.json` と同じにし、新しい書き方を増やさない。
- `name` は設定やファイル名で選ぶ名前（英小文字と `-`）。`title` は画面に出す名前。
- `lievre` は配色の形の版。形を変えるときに上げる。
- Design Tokens の形（`{"$type": "color", "$value": "…"}`）にはしない。`tokens.json` は交換用なのでその形ですが、配色は人が手で直すものなので、平らな形のほうが書きやすく、差分も読みやすいためです。

スキーマは JSON Schema（2020-12）にし、`tokens.json` の色のトークンから書き出します（試作は `spikes/color-scheme/make-schema.mjs`、書き出したものは `spikes/color-scheme/color-scheme.schema.json`）。手で書かないので、トークンを足したのにスキーマが古い、ということが起きません。`tokens.json` と同じく、書き出し忘れは `pnpm test` で止めます。

**足りないトークン・知らないトークン**：スキーマは 34 個を全部必須にし、知らない名前を許しません。トークンを足すとき（hunk-review の計画にある差分の地 `diff-*` や色分けの `code-*` など）に、今ある配色が全部断られては困るので、読み込む側は次のようにします。

| 案                                  | 動き                                                                                     |
| ----------------------------------- | ---------------------------------------------------------------------------------------- |
| a. 断る                             | 足りなければ使わない                                                                     |
| **b. 既定で補って、補ったあと検査** | 足りないトークンは既定の配色の値で補い、補ったあとの全体を検査する。通れば警告つきで使う |
| c. 生成で補う                       | `seed` があれば、足りない分だけシードから作る                                            |

**b に決めました**（決めたこと 4）。補ったトークンの名前は、読み込む側が知らせます（React は `console.warn`、TUI と GPUI は標準エラーに `配色 slate：diff-filler・code-keyword を既定で補った` の1行。ツールの `check` も同じ行を出す）。新しいトークンは、たいてい既存の地に重ねる色（差分の地、色分けの字）なので、既定の値を補うと配色の地の上で足りないことがあります。そのときは検査が落ちて断るので、黙って読めない色が出ることはありません。c は 1.2 節の理由で読み込む側に生成を持たせないため採りません（ツールの `lievre-scheme upgrade` でシードから補うのはよい）。知らない名前（古いトークン、書き間違い）は、読み込む側では無視して警告、ツールとスキーマでは誤りにします。

### 1.4 生成の決め方

シードは、地と強調の色と、枠の扱い、それに省ける状態の色だけにします。

```json
{
  "name": "slate",
  "neutral": { "hue": 250, "chroma": 0.022 },
  "accent": { "paper": { "hue": 258, "chroma": 0.11 }, "ink": { "hue": 258, "chroma": 0.07 } },
  "frame": "neutral"
}
```

- `neutral`：地・文字・線（`bg`・`surface*`・`text`・`muted`・`subtle`・`border*`・`skeleton`・`overlay`）の色相と彩度。彩度は Paper の `text` の彩度で、ほかのトークンは既定の配色での比を保つ。
- `accent`：強調（`accent`・`accent-hover`・`accent-soft`・`on-accent`・`selected`）の色相と彩度。Ink は暗い地の上で同じ彩度だと強く見えるので、モードごとに持つ。
- `frame`：アプリの枠を強調の色で塗る（`"accent"`、既定の配色と同じ）か、地の色で塗る（`"neutral"`）か。
- `status`：状態の色（`success`・`warning`・`danger`・`info` と `*-soft`）の色相と彩度。**省ける**（決めたこと 5）。省いたときは強調の色から作る：`success`・`warning`・`danger` は緑・黄・赤の色相を既定のまま保ち、彩度だけを強調と同じ比（シードの強調の彩度 ÷ 既定の強調の彩度）で下げる。`info` は色相も強調に合わせる。明るさは、ほかのトークンと同じく既定のものを使う。強調を抑えた配色で、状態の色だけが目立つ（試しの `slate` の `info` のような）ことを防ぐため。`on-danger` は `danger` に合わせる。

色空間の比べ方：

| 色空間          | 明るさとコントラストの関係                                                      | 色相を保てるか                                               | 実装                                                                                 |
| --------------- | ------------------------------------------------------------------------------- | ------------------------------------------------------------ | ------------------------------------------------------------------------------------ |
| HSL             | 弱い。同じ L でも、黄と青で輝度が大きく違う                                     | 彩度を下げると見た目の明るさが変わる                         | どこにでもある                                                                       |
| CIELCh（Lab）   | L* は輝度の立方根で、コントラストとよく対応する                                 | 青の彩度を下げると紫に寄る（青は lievre の既定の色相の中心） | 簡単                                                                                 |
| **OKLCH**       | L は輝度に近い。同じ L なら、色相を替えてもコントラストはほぼ保てる（下の結果） | 青でも色相がずれにくい                                       | 変換は行列と立方根だけ。CSS の `oklch()` と同じ。TUI は 256 色の近さに既に使っている |
| HCT（Material） | トーンは L* そのものなので、トーンの差でコントラストを決められる                | よい                                                         | 色相と彩度の計算（CAM16）が重い。TypeScript と Rust の両方に移すのは割に合わない     |

**推しは OKLCH**。生成は次の3段です（試作の `generate`）。

1. トークンごとに、既定の配色の OKLCH の明るさ（L）をそのまま使う。既定の配色は 2.1 節の組をすべて満たすように明るさを詰めてあるので、その明るさの並びを型として借りる。
2. 色相をシードの `hue` に、彩度をシードの `chroma` ×（既定での比）にする。sRGB に入らなければ、彩度だけを下げて入れる。
3. 検査して、落ちた組があれば、動かしてよい側（文字や印。地や、白に固定した `on-accent` などは動かさない）の明るさを 0.005 ずつ地から離す。全部通るまで繰り返す。

`slate` では、手順 3 で直したトークンは 0 個でした。明るさを保つだけで、色相を 250〜258 に替え、彩度を既定の 3〜6 割に下げても、すべての組が下限を超えました。手順 3 は、彩度を上げたシードや、既定から色相を大きく離したシードのためのセーフティネットです。

既定の配色（`lievre`）はシードから作らず、今の `tokens.css` の値を正のまま置きます。既定の色相はトークンごとに 269〜286 と少しずつ違い、1つの色相のシードでは同じ値に戻らないためです。

## 2. 確かめ

### 2.1 決まりを1つのデータにする

DESIGN.md の約束（文字は 4.5:1、操作の輪郭とフォーカスは 3:1、選択の面は面と 1.3:1・ホバーの面と 1.15:1 など）を、組と下限のデータにします。

- 置き場所は `@lievre/tokens` の `contrast-rules.json`（試作は `spikes/color-scheme/rules.mjs`）。`{ "fg": "on-accent", "bg": "accent", "min": 4.5, "rule": "主な操作の文字" }` を並べる。
- 今の `contrast.test.tsx`（経年を除く部分）と、TUI の `PAIRS`、GPUI の `rules.rs` を合わせると、重なりを除いて1モードに 94 組（`rules.rs` にしかないのは、タブの線 `accent / bg`、差分の行の `text`・`subtle` / `success-soft`・`danger-soft`、`selected / surface-raised` の 6 組）。これに、決めたこと 9 で足す暗いテーマの枠の 2 組（4.1 節）を Ink にだけ足し、両方で 190 組。`rules.rs` の `diff-*-emphasis` の組は、案のトークンを配色に足すとき（3.3 節）に一緒に足す（あとの作業で足した）。
- React のテスト、TUI、ツール、GPUI（Rust）が同じデータを読む。今の `contrast.test.tsx` は、このデータを全部の配色（`schemes/*.json`）にかけるテストに置き換える。組を足すのは1か所で済み、Web と端末で答えが食い違わない。
- 経年の試作の組（汚れた地の上の文字など）は `contrast.test.tsx` に残し、既定の配色だけにかける（決めたこと 6）。
- 色相の約束（選択に緑を使わない、`accent` と `success` を見分けられる）は、コントラストでは決められない。ツールでは、`accent` と `success` の OKLCH の色相が 40° 以内なら警告だけを出す。

### 2.2 満たさない配色を断るか、直すか

| 案                         | 動き                                   | よいところ                     | 困るところ                                                         |
| -------------------------- | -------------------------------------- | ------------------------------ | ------------------------------------------------------------------ |
| 断る                       | 理由を出して、使わない                 | 作った人の色が黙って変わらない | 直し方が分からない                                                 |
| 黙って直す                 | 直した値で使う                         | 何もしなくても画面は読める     | 作った人の意図と違う色が出る。同じファイルでも版によって色が変わる |
| **断って、直した値を示す** | 理由と、通る値の案を出す。書き戻さない | 色を決めるのは作った人のまま   | ツールが要る                                                       |

**推しは「断って、直した値を示す」**。ただし場所で分けます。

- **読み込むとき（アプリの中）**：断って既定の配色に戻し、理由を1行だけ出す。React は `console.error`、TUI と GPUI は標準エラー。例：`配色 slate を使わない：paper on-accent / accent 4.04 < 4.5 ほか 3 件`。画面を止めない（throw しない）。
- **ツール**：理由を全部出し、`suggest` で直した値の案を出す。`--write` を付けたときだけ別のファイルに書く（元のファイルは書き換えない）。

直した値は、組ごとにばらばらに出すと食い違います。試作で、Paper の `accent` だけを明るすぎる `#4f7fc8` にした配色（`spikes/color-scheme/schemes/too-light.json`）を検査すると、4 組が落ちました。

```text
slate-too-light ✗ 4/190
  paper focus / selected 2.92 < 3（フォーカス）
  paper accent / selected 2.92 < 4.5（選択の行の文字）
  paper on-accent / accent 4.04 < 4.5（主な操作の文字）
  paper accent / surface 3.90 < 4.5（端末の強調の文字）
```

組ごとに直すと、`focus / selected` は `accent` を `#4c7cc5` に、`on-accent / accent` は `#4676be` に、`accent / selected` は `#3160a6` に、と答えが分かれます（`focus` は `accent` の別名）。`suggest` は全部の組を同時に満たすまで繰り返すので、答えは1つになります。繰り返しの回数を使い切っても落ちる組が残れば、案を出さずに「直せない」とその組を出します。

```text
paper accent #4f7fc8 → #39619c
```

### 2.3 手元で確かめるツール

`@lievre/tokens` に、依存のない Node のツール `lievre-scheme` を置きます（試作は `spikes/color-scheme/scheme.mjs`）。

```sh
lievre-scheme check slate.json          # slate ✓ 190 ／ 落ちれば理由を並べて 1 で終わる
lievre-scheme suggest slate.json        # 直した値の案（--write で slate.fixed.json に書く）
lievre-scheme new slate.seed.json       # シードから全部を書き出す
lievre-scheme css slate.json            # React 向けの CSS（3.1 節）
lievre-scheme table lievre slate.json   # 組ごとのコントラストの表（Markdown）
```

- 関数としても出す：`import { checkScheme, suggestScheme } from '@lievre/tokens/scheme'`。React の Provider と TUI はこの関数を使う。
- Nix：`flake.nix` に `apps.scheme` を足し、`nix run github:shiroinock/lievre#scheme -- check ~/.config/lievre/schemes/slate.json` で、clone しなくても確かめられるようにする。`apps.default` は今の `lievre-migrate` のまま。
- 出力は短くする：通れば `slate ✓ 190`、落ちれば `slate ✗ 4/190` と、1組1行の理由。

## 3. 差し込み方

### 3.1 React

| 案                          | 書き方                                                                                   | よいところ                                                                                                     | 困るところ                                                                                                                |
| --------------------------- | ---------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------- |
| a. CSS 変数を利用者が上書き | アプリの CSS に `.lievre { --lv-accent: …; }`                                            | lievre に何も足さなくてよい                                                                                    | 検査がどこにもかからない。面のトークンを外で書くことになり、lievre の `surface-tokens` の考え方と食い違う。Ink の書き忘れ |
| b. 書き出した CSS と名前    | `lievre-scheme css slate.json > slate.css` を読み込み、`<LievreProvider scheme="slate">` | 書き出すときに検査が済む。実行時の計算がない。サーバーで描いても同じ。CSS は `@layer lievre.tokens` の中に出る | 配色を実行時に選ばせる（設定の画面で選ぶ）には、全部の CSS を先に読み込んでおく必要がある                                 |
| c. JSON をそのまま          | `<LievreProvider scheme={slateJson}>`                                                    | 実行時に読んだ配色（利用者が選んだもの）をそのまま当てられる                                                   | 実行時に検査が回る（190 組の比の計算なので軽い）。値を `style` の CSS 変数で渡す                                          |

**推しは b を主にし、c も受ける**（`scheme` は名前か JSON のどちらも取る）。

- `scheme` が名前なら、`data-scheme="slate"` を付けるだけ。CSS は `.lievre[data-scheme='slate']` と `.lievre[data-scheme='slate'][data-theme='ink']` に値を持つ。Ink の側も 34 個を全部書く。差分だけにすると、書いていないトークンで `.lievre[data-scheme='slate']` と既定の `.lievre[data-theme='ink']` が同じ詳細度・同じ層で並び、CSS を読み込む順で既定の Ink の値が混ざるため。
- `scheme` が JSON なら、Provider が `checkScheme` で検査し、通れば今のテーマの側の値を `style` の CSS 変数（`--lv-accent: …`）で当てる。落ちれば既定に戻して `console.error`。
- 入れ子の Provider は、テーマを替えるかどうかにかかわらず、文脈から引き継いだ配色の今のテーマの側の値を、毎回自分の `style` に当てる。ポータル（`PortalSurface`）も、今の `data-theme` と同じく、文脈から `data-scheme` と `style` を引き継いで当てる。`tokens.css` は全部の `--lv-*` を `.lievre` の上で宣言し、入れ子の Provider もそれぞれ自分の `.lievre` を描くので、`density` や `family` だけを替える入れ子でも、当て直さないと既定の色に戻るため。名前で渡す道（`data-scheme`）も、ほかの props と同じく入れ子の Provider とポータルが引き継ぐ。
- `scheme` を渡さなければ、DOM も CSS も今と1文字も変わらない（6 節）。
- props の名前は `scheme` にする（決めたこと 2）。lievre の文書では「`scheme` は配色。明るい・暗いは `theme`」と決め、`LievreProvider` の説明（`/** */`、`llms.txt` に出る）にもそう書く。CSS の `color-scheme` は明暗の意味なので、`scheme` の説明には「CSS の `color-scheme` とは別のもの」と1行添える。
- 経年と質感の試作：当面は既定の配色だけで効かせる（決めたこと 6）。既定でない配色を渡したときは、`wear` と `age` を `off`・`none` にし、開発中は `console.warn` で1度だけ知らせる。焼いた `age.css` と `wear.config.json` の `tones` が既定の配色の値を持つためで、配色に合わせて計算し直すのは試作の採否が決まってからにする。DESIGN.md と llms.txt の `wear`・`age` の説明に「既定の配色でだけ効く」と書く。

### 3.2 TUI

- `palette(level, theme)` を `palette(level, theme, scheme = lievre)` にし、`hex(theme, name)` は配色から引く。256 色に落とすとき（`quantize`）も、配色の値と同じ組（2.1 節のデータ）で落とす。
- 16 色と色なし（`NO_COLOR`）は端末のテーマが色を決めるので、配色を差し込んでも変わらない。
- 読み込みは `@lievre/tui` の `loadScheme(名前かパス)`。探す順は 3.4 節。落ちたら既定に戻し、標準エラーに1行。
- 256 色に落としたあとで、ある組を満たす色が xterm の 240 色に無いことがある（今は一番近い色を黙って使う）。配色を差し込めるようにしたら、落としたあとにも検査し、満たせなければ 1 行の警告を出す。

### 3.3 GPUI

`lievre-gpui` にはもう配色の `Scheme` があります（今の作り）。作り直さず、正を `@lievre/tokens` に寄せます。

- 配色の JSON は `@lievre/tokens` の `schemes/*.json` を1つの正にする。`packages/gpui/schemes/slate.json` は消し、`pnpm run tokens` が `@lievre/tokens` の `schemes/` から `src/tokens.rs` の `Scheme` を書き出す。既定の配色は今と同じく `tokens.json` から。
- 組と下限は `rules.rs` の `RULES` をやめ、`contrast-rules.json` から `src/tokens.rs` に書き出す（2.1 節の 94 組には `rules.rs` の組を入れてある）。比の計算（`core::color::contrast`）は Rust のまま。
- 案のトークン（`proposed/tokens.json` の `diff-*` など）は、`tokens.css` に足すときに配色のトークンにする。足すときは既定の配色と `slate` の両方の値を決め、`rules.rs` の `diff-*-emphasis` の組を 2.1 節のデータに移す。それまでは今と同じく `lievre-gpui` の中の案のまま。（あとの作業で、語の強調の地の2色と組、`diff-filler` を移した。いま案は無い。）
- 設定の `[lievre] scheme` と、JSON を実行時に読む口（3.4 節の探す順）を足す。読んだ JSON は serde で `Scheme` にし、Rust の検査にかける。落ちれば既定に戻し、標準エラーに1行。
- TypeScript と Rust で答えが食い違わないよう、`@lievre/tokens` に、通る配色と落ちる配色の見本と、期待する結果（落ちる組と比を小数2桁で）を置き、両方のテストが同じ見本を読む。
- 配色は外観の切り替え（`observe_window_appearance`）と同じ口で差し替える。配色を替えたら、テーマの global を差し替えて `cx.refresh_windows()`。設定のファイルを見張って、開いたまま替えるのは後でよい。

### 3.4 アプリの設定と探す順

アプリ（hunk-review など）は、配色を名前かパスで選べるようにします。

```toml
# $XDG_CONFIG_HOME/hunk-review/config.toml
[ui]
theme = "system"   # "system"（既定）・"paper"・"ink"

[lievre]
scheme = "slate"   # 配色。名前か .json のパス。省くと lievre
```

- アプリの設定ファイルと環境変数では、配色を必ず lievre の名前を付けて書く（`[lievre]` の表の `scheme`、環境変数 `LIEVRE_SCHEME`）。裸の `scheme` は設定に書かない（決めたこと 2）。アプリの設定には URL の scheme や色の明暗など、別の意味の `scheme` が出てくることがあるため。
- 効く順は、環境変数 `LIEVRE_SCHEME` → アプリの設定（`[lievre] scheme`）→ 既定（`lievre`）（決めたこと 7）。
- `LIEVRE_SCHEME` は上書きのためのもの：設定を書き換えずにその場で配色を試す、配色ごとに画面を撮る（`LIEVRE_SCHEME=slate hunk-review …`）。値は設定と同じく名前かパス。

名前のときに探す順：

1. `$XDG_CONFIG_HOME/lievre/schemes/<名前>.json`（既定は `~/.config/lievre/schemes/`。macOS でも `~/Library` ではなく XDG に置く）
2. `$XDG_DATA_DIRS` の各 `lievre/schemes/<名前>.json`（Nix のプロファイルの `share/lievre/schemes` に、パッケージとして配色を入れられる）
3. 同梱の配色（`lievre`・`slate`）

- `/` を含むか `.json` で終われば、パスとして読む。
- 置き場所の名前は、Paper / Ink の「テーマ」と紛れないよう `themes/` ではなく `schemes/` にする（決めたこと 1）。
- 配色は読むだけ。lievre もアプリも、配色の置き場所に書き込まない。

## 4. ウルトラマリンに結びついた文言

配色を替えられるようにすると、「ウルトラマリン」「青」「紺」は既定の配色の説明になり、約束の言葉としては使えなくなります。約束は役割の言葉（強調・枠・地）に言い換え、色の名前は既定の配色の説明として残します。

| 場所                                                                                       | 今の文言                                                                                               | 扱い                                                                                                                                  |
| ------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------- |
| `DESIGN.md` 4つの約束の2                                                                   | ウルトラマリンは「押せる・選んでいる」                                                                 | 言い換える：強調の色（`lv-accent`）は、押せるもの・選んでいるものだけに使う。色の名前は約束に書かず、既定の配色の説明の節へ（4.1 節） |
| `DESIGN.md` トークンの表                                                                   | 面・文字・操作の値（Paper `#F3F4F8` など）                                                             | 残す。表の上に「値は既定の配色（lievre）のもの」と書く                                                                                |
| `DESIGN.md` トークンの表の下                                                               | 左端にウルトラマリンの線も引きます                                                                     | 言い換える：左端に強調の色の線も引きます                                                                                              |
| `DESIGN.md` テーマ                                                                         | Paper：青みのある明るい作業面。Ink：深い紺の面。アクセントは明るいウルトラマリン                       | 言い換える：Paper は明るい作業面、Ink は暗い作業面。色味は配色が決める。既定の配色の色味は新しい「配色」の節へ                        |
| `DESIGN.md` テーマ（枠）                                                                   | Paper ではウルトラマリン、Ink では `#191953` まで落とし…ウルトラマリンを面に使ってよいのは、この枠だけ | 言い換える：4.1 節の形。値（`#191953` など）は既定の配色の説明の節へ                                                                  |
| `DESIGN.md` 参考との関係                                                                   | ウルトラマリンを軸にした配色                                                                           | 残す（既定の配色の由来の記録）                                                                                                        |
| `docs/component-roadmap.md`（Chip・サイドバー・切り替え）                                  | 選択中に緑を使わない（ウルトラマリン）／Paper ではウルトラマリン／ウルトラマリンの線                   | 言い換える：強調の色                                                                                                                  |
| `docs/gpui-foundation.md` 色の表                                                           | 選択と見た印はウルトラマリンの系統                                                                     | 言い換える：強調の色の系統                                                                                                            |
| `docs/tui-foundation.md` 約束の表                                                          | ウルトラマリン（`accent`）は「押せる・選んでいる」だけ                                                 | 言い換える：強調の色（`accent`）                                                                                                      |
| `packages/react/scripts/stylelint-lievre.mjs`                                              | `surface-tokens` の説明とメッセージの「Paper ではウルトラマリン」                                      | 言い換える：（Paper ではウルトラマリン）を消す。メッセージのテストも合わせる                                                          |
| `packages/react/src/App.tsx`                                                               | 操作の色はウルトラマリン一色／コメントの ultramarine panel                                             | 言い換える：操作の色は強調の1色                                                                                                       |
| `packages/react/src/docs/Foundations.tsx`                                                  | 色見本の名前「ウルトラマリン」、配色の説明、「青は操作と選択」                                         | 言い換える：見本の名前は役割（強調）にし、色の名前は配色の `title` から出す。参考の翻訳の行は残す                                     |
| `packages/react/src/docs/Introduction.mdx`                                                 | ウルトラマリンを操作の色にして／Ink（深い紺の面）                                                      | 言い換える                                                                                                                            |
| `packages/react/.storybook/preview.tsx`                                                    | ツールバーの「配色」が Paper / Ink、`Ink（深い紺の面）`                                                | 言い換える：「テーマ」（Paper / Ink）。配色の切り替えは別のツールバーにする                                                           |
| `packages/react/src/stories/FoundationComponents.stories.tsx`・`Weathered.stories.tsx`     | 青い輪郭／青みのある明るい紙・深い紺                                                                   | 言い換える（前者）。後者は試作の記録なので残す                                                                                        |
| CSS とコードのコメント（`tokens.css`・`lievre.css`・`demo.css`・`tui/src/core/glyphs.ts`） | ultramarine line など                                                                                  | 言い換える：accent・frame                                                                                                             |
| `scripts/design-system/README.md`・`token-usage.mjs`・`cover.html`                         | ウルトラマリンの `lv-accent`／ウルトラマリンを面に使ってよいのは…／表紙のコメントの the ultramarine    | 言い換える（見本集の README の元。AGENTS.md の手順どおり、DESIGN.md より先に PR を出す）                                              |
| `README.md` ロゴ                                                                           | 窓の塗りは強調色の `--lv-accent` と同じ色                                                              | 残し、「既定の配色の値で固定。配色を替えてもロゴは替わらない」と足す                                                                  |
| `references/`・`CHANGELOG.md`                                                              | 色の名前                                                                                               | 残す（記録）                                                                                                                          |

### 4.1 枠と強調の約束の言い換え（決めたこと 9）

DESIGN.md の「4つの約束」の2と「テーマ」の枠の段落を、役割の言葉で次のように書き直します。色の名前（ウルトラマリン）は約束から外し、既定の配色の色味は、DESIGN.md に新しく置く「配色」の節（既定の配色 `lievre` と同梱の `slate` の説明）に移します。

1. 強調の色（`lv-accent`）は、押せるもの・選んでいるものだけに使う。
2. 面に塗ってよい特別な色は、アプリの枠の `lv-frame` だけ。枠を強調の系統で塗るか、地の系統で塗るかは、配色が決める（既定の配色は Paper で強調の系統、`slate` は地の系統）。
3. 枠の上の字・線・選択中の項目は、枠のトークン（`lv-on-frame`・`lv-frame-muted`・`lv-frame-line`・`lv-frame-selected`・`lv-on-frame-selected`）で描く。どちらの塗り方でも、枠の上の字は 4.5:1、選択中の項目とフォーカスの輪郭は 3:1 を検査する。
4. 暗いテーマ（Ink）では、枠を中身より目立たせない。枠と地の明るさの差を検査する。
5. 読む中身の地（メーター・カード・コード例など）は、`lv-surface` の系統（`lv-bg`・`lv-surface`・`lv-surface-raised`・`lv-surface-sunken`）だけにする。中身の地を強調の色や枠の色にしない。

トークン：今ある枠のトークン（`lv-frame`・`lv-frame-hover`・`lv-frame-inset`・`lv-frame-line`・`lv-on-frame`・`lv-frame-muted`・`lv-frame-selected`・`lv-on-frame-selected`）で、どちらの塗り方も描けます。新しいトークンは要りません。地の系統で塗る `slate` も、この 8 個だけで描けて、検査を通りました。

検査の組：3 は今の組（`contrast.test.tsx` の枠の組）のままです。4 のために、Ink にだけ次の 2 組を足します（2.1 節のデータに入れる）。比が上限を超えたら落とす、という向きの組です。

| 組                  | 上限  | 理由                                                                                                          | 既定 Ink | slate Ink |
| ------------------- | ----- | ------------------------------------------------------------------------------------------------------------- | -------: | --------: |
| `frame` / `bg`      | ≤1.5  | 作業の地との差を小さく保つ。中身の浮いた面（`surface-raised` / `bg` は既定で 1.20）と同じくらいの差にとどめる |     1.19 |      1.21 |
| `frame` / `surface` | ≤1.25 | 読む中身の面（カード）より目立たない                                                                          |     1.10 |      1.12 |

- 上限の 1.5 と 1.25 は、既定の配色に余裕を持たせた初めの値です。配色を作ってみて窮屈なら見直します。
- Paper には上限を置きません。Paper の枠はどちらの塗り方でも濃い面で、地との差が大きいのは塗り方の一部です（既定 8.24、`slate` 7.36）。
- 試しに `slate` の Ink の `frame` を明るい `#3a4a5c` にすると、`frame / bg 2.09 > 1.5`・`frame / surface 1.93 > 1.25`・`frame-line / frame 1.06 < 1.2` の 3 組が落ち、`suggest` は `ink frame #3a4a5c → #1c2c3e` を出しました。
- 5 は stylelint の `lievre/surface-tokens` が今も止めています（面のトークンを `lievre.tokens` の外で付け替えると落ちる）。部品の中で `--lv-accent` や `--lv-frame` を中身の地に使っていないかは、段 0 で lint にできるかを調べる。

## 5. 試しの配色：slate

既定のほかに、青を抑えた配色 `slate`（スレート）を1つ作りました。シードは 1.4 節のもので、地の色相を 250、彩度を既定の約 1/4 にし、強調の彩度を Paper で 0.255 → 0.11、Ink で 0.111 → 0.07 に下げ、枠を地の色（`"frame": "neutral"`）で塗ります。ファイルは `spikes/color-scheme/schemes/slate.json`（シードは `slate.seed.json`）。

デモ（`pnpm run dev`）に、CSS 変数で当てた画面です。部品にもデモにも手を入れていません。

| 既定 Paper                                           | slate Paper                                     |
| ---------------------------------------------------- | ----------------------------------------------- |
| ![既定の配色の Paper](color-scheme/lievre-paper.png) | ![slate の Paper](color-scheme/slate-paper.png) |
| 既定 Ink                                             | slate Ink                                       |
| ![既定の配色の Ink](color-scheme/lievre-ink.png)     | ![slate の Ink](color-scheme/slate-ink.png)     |

### 値

| トークン            | 既定 Paper       | slate Paper（OKLCH の L C H） | 既定 Ink         | slate Ink（OKLCH の L C H）   |
| ------------------- | ---------------- | ----------------------------- | ---------------- | ----------------------------- |
| `bg`                | `#f3f4f8`        | `#f3f4f5`（0.97 0.002 248）   | `#0b0d26`        | `#0c1116`（0.17 0.013 249）   |
| `surface`           | `#fbfbfd`        | `#fbfbfc`（0.99 0.001 286）   | `#11143a`        | `#121a23`（0.21 0.021 252）   |
| `surface-raised`    | `#ffffff`        | `#ffffff`（1.00 0.000 90）    | `#191d4a`        | `#1b242e`（0.26 0.023 251）   |
| `surface-sunken`    | `#e8eaf2`        | `#e9ebec`（0.94 0.003 229）   | `#070920`        | `#080d12`（0.16 0.014 248）   |
| `text`              | `#121640`        | `#141d26`（0.23 0.022 249）   | `#eceefe`        | `#ecf0f3`（0.95 0.006 240）   |
| `muted`             | `#4a5070`        | `#4c535a`（0.44 0.015 248）   | `#b4b9dc`        | `#b5bcc4`（0.79 0.014 252）   |
| `subtle`            | `#5a6182`        | `#5d646c`（0.50 0.015 252）   | `#a2a8d0`        | `#a4acb5`（0.74 0.016 251）   |
| `border`            | `#d5d8e4`        | `#d6d9dc`（0.88 0.005 248）   | `#2b3068`        | `#2d3845`（0.34 0.027 253）   |
| `border-strong`     | `#7c83a4`        | `#7f868d`（0.62 0.013 248）   | `#6f77b2`        | `#717e8b`（0.59 0.025 248）   |
| `accent`            | `#2424d8`        | `#264f8b`（0.43 0.110 258）   | `#a9b1ff`        | `#9dbae6`（0.78 0.071 259）   |
| `accent-hover`      | `#1b1ba6`        | `#1c3c6a`（0.36 0.089 258）   | `#c9cdff`        | `#c0d3ef`（0.86 0.044 258）   |
| `accent-soft`       | `#e7e8fd`        | `#e5eaf2`（0.94 0.012 260）   | `#23286c`        | `#193257`（0.32 0.073 258）   |
| `on-accent`         | `#ffffff`        | `#ffffff`（1.00 0.000 90）    | `#0f1148`        | `#061a37`（0.22 0.062 258）   |
| `selected`          | `#d5d8fb`        | `#d3dce9`（0.89 0.020 257）   | `#2e358c`        | `#224271`（0.38 0.089 258）   |
| `frame`             | `#2424d8`        | `#305275`（0.43 0.071 250）   | `#191953`        | `#192431`（0.26 0.029 253）   |
| `frame-hover`       | `#3535e4`        | `#3c5e81`（0.47 0.070 250）   | `#26266e`        | `#253443`（0.32 0.034 249）   |
| `frame-inset`       | `#1b1ba6`        | `#233e59`（0.36 0.058 250）   | `#10103e`        | `#101923`（0.21 0.024 252）   |
| `frame-line`        | `#5b5bea`        | `#597695`（0.56 0.059 251）   | `#3a3a80`        | `#384655`（0.39 0.031 250）   |
| `on-frame`          | `#ffffff`        | `#ffffff`（1.00 0.000 90）    | `#ffffff`        | `#ffffff`（1.00 0.000 90）    |
| `frame-muted`       | `#d6d8ff`        | `#d5dde5`（0.89 0.014 248）   | `#c9cbf2`        | `#c8d0d8`（0.85 0.014 248）   |
| `frame-selected`    | `#ffffff`        | `#ffffff`（1.00 0.000 90）    | `#dce0ff`        | `#dde3ea`（0.91 0.012 252）   |
| `on-frame-selected` | `#1b1ba6`        | `#233e59`（0.36 0.058 250）   | `#191953`        | `#192431`（0.26 0.029 253）   |
| `success`           | `#0b6b58`        | `#0b6b58`（0.47 0.087 174）   | `#7dd6bf`        | `#7dd6bf`（0.81 0.093 175）   |
| `success-soft`      | `#ddf1eb`        | `#ddf1eb`（0.94 0.023 176）   | `#11352e`        | `#11352e`（0.30 0.043 178）   |
| `warning`           | `#7e5400`        | `#7e5400`（0.48 0.101 76）    | `#eec46a`        | `#eec46a`（0.84 0.119 85）    |
| `warning-soft`      | `#f6ebcf`        | `#f6ebcf`（0.94 0.039 89）    | `#3a3018`        | `#3a3018`（0.31 0.041 87）    |
| `danger`            | `#b3261e`        | `#b3261e`（0.50 0.178 29）    | `#ff9e91`        | `#ff9e91`（0.79 0.118 28）    |
| `danger-soft`       | `#fbe5e2`        | `#fbe5e2`（0.94 0.025 27）    | `#46211e`        | `#46211e`（0.30 0.057 26）    |
| `on-danger`         | `#ffffff`        | `#ffffff`（1.00 0.000 90）    | `#2a0d0a`        | `#2a0d0a`（0.21 0.049 28）    |
| `info`              | `#2a4aa6`        | `#2a4aa6`（0.44 0.153 266）   | `#a0b9ff`        | `#a0b9ff`（0.79 0.104 269）   |
| `info-soft`         | `#e5ebfb`        | `#e5ebfb`（0.94 0.023 269）   | `#1b2a5d`        | `#1b2a5d`（0.30 0.093 268）   |
| `skeleton`          | `#dcdfe9`        | `#dde0e2`（0.90 0.004 237）   | `#262b5e`        | `#28333e`（0.32 0.025 249）   |
| `overlay`           | `#0b0d2666`      | `#0c111666`（0.17 0.013 249） | `#03041399`      | `#03060999`（0.12 0.012 241） |
| `focus`             | 別名（`accent`） | 別名（`accent`）              | 別名（`accent`） | 別名（`accent`）              |

### 検査の結果

190 組（Paper 94 組、Ink 96 組）すべてを満たしました。既定の配色も同じく 190 組を満たします。表は、組ごとに、並べた地のうちいちばん下限に近い比です。下限の組はいちばん低い比、上限の組（暗いテーマの枠）はいちばん高い比を出します（`node spikes/color-scheme/scheme.mjs table lievre spikes/color-scheme/schemes/slate.json` で出る）。

| 決まり           | 文字・印            | 地                                                                             |  限り | lievre Paper | lievre Ink | slate Paper | slate Ink |
| ---------------- | ------------------- | ------------------------------------------------------------------------------ | ----: | -----------: | ---------: | ----------: | --------: |
| 文字             | `text`              | `bg`・`surface`・`surface-raised`・`surface-sunken`                            |   4.5 |        14.39 |      13.85 |       14.24 |     13.69 |
| 文字             | `muted`             | `bg`・`surface`・`surface-raised`・`surface-sunken`                            |   4.5 |         6.54 |       8.29 |        6.52 |      8.19 |
| 文字             | `subtle`            | `bg`・`surface`・`surface-raised`・`surface-sunken`                            |   4.5 |         5.04 |       6.88 |        5.01 |      6.83 |
| 状態の文字       | `success`           | `success-soft`・`bg`・`surface`・`surface-raised`・`surface-sunken`            |   4.5 |         5.37 |       7.79 |        5.39 |      7.79 |
| 状態の文字       | `warning`           | `warning-soft`・`bg`・`surface`・`surface-raised`・`surface-sunken`            |   4.5 |         5.54 |       7.88 |        5.57 |      7.88 |
| 状態の文字       | `danger`            | `danger-soft`・`bg`・`surface`・`surface-raised`・`surface-sunken`             |   4.5 |         5.42 |       7.05 |        5.42 |      7.05 |
| 状態の文字       | `info`              | `info-soft`・`bg`・`surface`・`surface-raised`・`surface-sunken`               |   4.5 |         6.65 |       7.08 |        6.68 |      7.08 |
| フォーカス       | `focus`             | `surface`・`surface-raised`・`surface-sunken`・`accent-soft`・`selected`・`bg` |     3 |         6.49 |       5.20 |        5.90 |      5.08 |
| 選択の行の文字   | `text`              | `selected`                                                                     |   4.5 |        12.39 |       9.10 |       12.31 |      8.79 |
| 選択の行の文字   | `muted`             | `selected`                                                                     |   4.5 |         5.63 |       5.45 |        5.64 |      5.25 |
| 選択の行の文字   | `accent`            | `selected`                                                                     |   4.5 |         6.49 |       5.20 |        5.90 |      5.08 |
| 選択の面の差     | `selected`          | `surface`・`surface-raised`                                                    |   1.3 |         1.35 |       1.52 |        1.34 |      1.56 |
| 選択の面の差     | `selected`          | `bg`                                                                           |  1.25 |         1.27 |       1.82 |        1.26 |      1.88 |
| 選択の面の差     | `selected`          | `surface-sunken`                                                               |  1.15 |         1.16 |       1.87 |        1.16 |      1.94 |
| メニューの説明   | `muted`             | `accent-soft`・`danger-soft`                                                   |   4.5 |         6.50 |       6.86 |        6.46 |      6.70 |
| 強いバッジ       | `surface`           | `muted`・`success`・`warning`・`danger`・`info`                                |   4.5 |         6.24 |       8.90 |        6.23 |      8.81 |
| プログレスバー   | `accent`            | `surface-sunken`                                                               |     3 |         7.54 |       9.75 |        6.82 |      9.85 |
| プログレスバー   | `success`           | `surface-sunken`                                                               |     3 |         5.37 |      11.45 |        5.39 |     11.37 |
| プログレスバー   | `danger`            | `surface-sunken`                                                               |     3 |         5.44 |       9.87 |        5.47 |      9.80 |
| 知らせの中の操作 | `muted`             | `success-soft`・`warning-soft`・`danger-soft`・`info-soft`                     |     3 |         6.51 |       6.75 |        6.47 |      6.78 |
| 知らせの中の操作 | `border-strong`     | `success-soft`・`warning-soft`・`danger-soft`・`info-soft`                     |     3 |         3.09 |       3.07 |        3.06 |      3.13 |
| 知らせの中の操作 | `focus`             | `success-soft`・`warning-soft`・`danger-soft`・`info-soft`                     |     3 |         7.51 |       6.45 |        6.76 |      6.56 |
| 操作の輪郭       | `border-strong`     | `surface`・`surface-raised`・`surface-sunken`                                  |     3 |         3.10 |       3.77 |        3.08 |      3.78 |
| 選んだタブの線   | `accent`            | `bg`                                                                           |     3 |         8.24 |       9.47 |        7.41 |      9.57 |
| 差分の行の文字   | `text`              | `success-soft`・`danger-soft`                                                  |   4.5 |        14.33 |      11.59 |       14.11 |     11.65 |
| 差分の行の文字   | `subtle`            | `success-soft`・`danger-soft`                                                  |   4.5 |         5.02 |       5.75 |        4.97 |      5.82 |
| 主な操作の文字   | `on-accent`         | `accent`・`accent-hover`                                                       |   4.5 |         9.06 |       8.73 |        8.16 |      8.76 |
| 危ない操作の文字 | `on-danger`         | `danger`                                                                       |   4.5 |         6.54 |       9.09 |        6.54 |      9.09 |
| 枠の文字         | `on-frame`          | `frame`・`frame-hover`・`frame-inset`                                          |   4.5 |         7.55 |      13.25 |        6.75 |     12.72 |
| 枠の文字         | `frame-muted`       | `frame`・`frame-hover`・`frame-inset`                                          |   4.5 |         5.44 |       8.40 |        4.92 |      8.16 |
| 枠の文字         | `on-frame-selected` | `frame-selected`                                                               |   4.5 |        11.97 |      12.37 |       11.02 |     12.14 |
| 枠の選択         | `frame-selected`    | `frame`・`frame-hover`                                                         |     3 |         7.55 |      10.19 |        6.75 |      9.84 |
| 枠のフォーカス   | `on-frame`          | `frame`・`frame-hover`                                                         |     3 |         7.55 |      13.25 |        6.75 |     12.72 |
| 枠の線           | `frame-line`        | `frame`                                                                        |  >1.2 |         1.78 |       1.61 |        1.72 |      1.63 |
| 端末の強調の文字 | `accent`            | `surface`                                                                      |   4.5 |         8.76 |       8.79 |        7.89 |      8.85 |
| 端末の選択の行   | `success`           | `selected`                                                                     |   4.5 |         4.62 |       6.11 |        4.66 |      5.87 |
| 端末の選択の行   | `warning`           | `selected`                                                                     |   4.5 |         4.77 |       6.36 |        4.81 |      6.11 |
| 端末の選択の行   | `danger`            | `selected`                                                                     |   4.5 |         4.68 |       5.27 |        4.73 |      5.06 |
| 暗いテーマの枠   | `frame`             | `bg`                                                                           |  ≤1.5 |            — |       1.19 |           — |      1.21 |
| 暗いテーマの枠   | `frame`             | `surface`                                                                      | ≤1.25 |            — |       1.10 |           — |      1.12 |

### 計算の手順

試作のツールで、次のとおりに計算しました。どれも依存のない Node で流れます。

1. 既定の配色を `packages/tokens/tokens.json` から読む（Ink は書いていないトークンを Paper から引き継ぐ）。
2. `slate.seed.json` から `scheme.mjs generate` で全部を作る（1.4 節の3段）。手順 3 で直したトークンは 0 個。
3. sRGB の `#rrggbb` を WCAG 2.x の相対輝度にする（各成分を 255 で割り、0.04045 以下は 12.92 で割る、それより上は ((c + 0.055) / 1.055)^2.4。輝度は 0.2126 R + 0.7152 G + 0.0722 B）。
4. 比は（明るい方の輝度 + 0.05）／（暗い方の輝度 + 0.05）。`var(--lv-…)` の別名は、同じモードの中で値までたどる。
5. 2.1 節の組（`spikes/color-scheme/rules.mjs`）を両方のモードにかけ、下限以上（`frame-line / frame` だけは 1.2 を超える）なら通す。

計算は `contrast.test.tsx`（`packages/react/src/wear/contrast.mjs` の `ratio`）と同じ式です。既定の配色を同じツールにかけて、テストと同じく全部が通ることを確かめています。

### slate で気になったところ

- `info`（`#2a4aa6`）は既定のままなので、強調（`#264f8b`）より鮮やかな青になった。状態の色をシードに入れ、省いたら強調から作ると決めたので（決めたこと 5）、段 1 で作り直すと `info` は強調の色相と彩度に寄る。この節の値と画面は、決める前の作り方（状態の色は既定のまま）のもの。
- Paper の枠の上の補助の字（`frame-muted / frame`）は 4.92 で、既定の 5.44 より下限に近い。
- 選択の面と面の差（`selected / surface` 1.34、`selected / bg` 1.26、`selected / surface-sunken` 1.16）は、既定と同じく下限のすぐ上。明るさの型を既定から借りているので、余裕も既定と同じ。

## 6. 段の分け方と、壊さない移り方

| 段  | パッケージ                 | 中身                                                                                                                                                                                                                                                                      | 既定の見た目                                           |
| --- | -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------ |
| 0   | 文書だけ（先に出す）       | 4 節の言い換えと、4.1 節の枠と強調の約束。DESIGN.md に「配色」の節を足し、「`scheme` は配色、明るい・暗いは `theme`」を書く。見本集の README の元（`scripts/design-system/README.md`）を先に、DESIGN.md をあとに。Storybook とデモの「配色」（Paper / Ink）を「テーマ」に | 変わらない                                             |
| 1   | `@lievre/tokens`           | `schemes/lievre.json`（`tokens.css` から書き出す）、`color-scheme.schema.json`（同じく書き出す）、`contrast-rules.json`（暗いテーマの枠の 2 組を含む）、`scheme` の関数と `lievre-scheme`、`schemes/slate.json`。`flake.nix` の `apps.scheme`                             | 変わらない（`tokens.css` と `tokens.json` はそのまま） |
| 2   | `@lievre/react`            | `contrast.test.tsx` を `contrast-rules.json` × 全部の配色に置き換え。`LievreProvider` の `scheme`。Storybook に配色の切り替え                                                                                                                                             | 変わらない                                             |
| 3   | `@lievre/tui`              | `palette` に配色、`loadScheme` と XDG、`LIEVRE_SCHEME`。`PAIRS` を `contrast-rules.json` に置き換え                                                                                                                                                                       | 変わらない                                             |
| 4   | `lievre-gpui`              | 今ある `Scheme` と `schemes/slate.json`・`rules.rs` を `@lievre/tokens` の `schemes/` と `contrast-rules.json` に寄せる（3.3 節）。設定の `[lievre] scheme` と JSON の読み込み、Rust の検査と、TypeScript と同じ見本のテスト                                              | 変わらない                                             |
| 5   | アプリ（hunk-review など） | 設定の `[lievre] scheme`                                                                                                                                                                                                                                                  | 省けば既定                                             |

壊さないための約束：

- `tokens.css` は既定の配色の正のまま。`schemes/lievre.json` は `pnpm run tokens` で `tokens.css` から書き出し、`tokens.json` と同じく、書き出し忘れを `pnpm test` で止める。既定の値は手で2か所に書かない。
- `scheme` を渡さない `LievreProvider` は、DOM（`data-scheme` も `style` も付けない）も CSS も今と同じ。今あるテストと配置の検査がそのまま通ることを、段 2 の確かめにする。
- 段 1 で書き出す `lievre-scheme css lievre.json` の値が `tokens.css` の色と同じことをテストにする（CSS から JSON、JSON から CSS が往復で同じ）。
- TUI は、配色を渡さないときの描画の文字列（今のテストのもの）が変わらないことを確かめる。
- 段 1〜3 はどれも利用する側に見える足し算なので、`changes/` に断片を足す。名前を変えるもの（Storybook の「配色」の言い換えなど）は見た目の言葉だけで、API は変えない。
- 見本集の Artifact は、段 2 のあとに配色ごとの見本を足すかを決める（今は既定だけ）。

## 決めたこと

ユーザーが決めたものです。10 個とも決まりました。

- **1. 言葉**：Paper / Ink は「テーマ」、両方のテーマの色の値の組は「配色」と呼ぶ。Storybook とデモで Paper / Ink を「配色」と呼んでいる所は「テーマ」に言い換える。配色の置き場所は `schemes/`（`~/.config/lievre/schemes/`）。
- **2. React の props の名前**：`scheme` のまま。文書で「`scheme` は配色。明るい・暗いは `theme`」と決める。アプリの設定ファイルと環境変数では、必ず lievre の名前を付けて書く（`[lievre] scheme = "slate"`、`LIEVRE_SCHEME`）。裸の `scheme` は設定に書かない（3.1・3.4 節）。
- **3. 配色の形**：全部を書いた JSON を正本にする。シードはツールの入力だけ（1.2 節の D）。
- **4. 足りないトークン**：既定の配色の値で補ってから検査し、補った名前を知らせる（1.3 節の b）。
- **5. 状態の色**：シードに入れるが、省ける。省いたら強調の色から作る（1.4 節）。
- **6. 経年と質感の試作**：当面は既定の配色だけで効く。ほかの配色では効かないと書く（3.1 節）。
- **7. `LIEVRE_SCHEME`**：置く。用途は上書き（設定を書き換えずにその場で試す、配色ごとに画面を撮る）。効く順は環境変数 → アプリの設定 → 既定（3.4 節）。
- **8. 同梱の配色**：`slate`（スレート）を同梱する。
- **9. 枠の約束**：役割の言葉に言い換える。色の名前は約束から外す。Ink で枠の明るさの差を検査する組を足す。新しいトークンは要らない（4.1 節）。
- **10. 段の順**：段 0（文言の言い換え）を先に出す（6 節）。

### 2 を決めるときに比べた、props の名前の被り

記録として残します。候補の名前が、lievre が乗っている場所（CSS・HTML・React・lievre の中・端末・GPUI と Rust・よく使われる部品集）で何を指すかを比べました。

| 名前          | CSS・HTML                                                                                                                                                                                                            | React                                                      | lievre の中                                                                               | ほかの部品集・ツール                                                                            | 被りの重さ                                                     |
| ------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------- | ----------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------- | -------------------------------------------------------------- |
| `scheme`      | 単独の語は無い。ただし `color-scheme` プロパティ・`prefers-color-scheme`・`<meta name="color-scheme">` が「明暗」の意味で、`scheme` と縮めると明暗と読まれうる。URL の scheme（`https:`）も Web のコードではよく出る | 無い                                                       | 無い                                                                                      | VS Code・ターミナルの「color scheme」は配色の意味で合う。macOS などの「外観」は明暗             | 中：語としては空いているが、CSS の明暗と結び付けて読まれうる   |
| `colorScheme` | `color-scheme` そのもの（明暗）                                                                                                                                                                                      | `style={{ colorScheme: 'dark' }}`（`CSSProperties`）で明暗 | 無い                                                                                      | Chakra UI の `colorScheme` は強調の色の組（配色に近い）。明暗とどちらの意味かが部品集ごとに違う | 重い：同じ綴りが React の中で明暗を指す                        |
| `palette`     | 無い                                                                                                                                                                                                                 | 無い                                                       | `@lievre/tui` の `palette(level, theme)` と型 `Palette`（端末の色の段階に落とした色の組） | MUI の `theme.palette` は色の組全体（配色に近い）                                               | 中：意味は合うが、lievre の TUI の中で別のものを指す           |
| `colors`      | 無い                                                                                                                                                                                                                 | 無い                                                       | 無い                                                                                      | Tailwind の `theme.colors` は色の名前と値の表。複数形で、値の表と読まれやすい                   | 軽い：ただし「選んだ1つの配色の名前」を渡す props としては曖昧 |
| `tone`        | 無い                                                                                                                                                                                                                 | 無い                                                       | Dialog・Text・Popover の props `tone`（`'danger'`・`'muted'` など、部品の調子）           | —                                                                                               | 重い：lievre の中で既に別の意味                                |
| `colorway`    | 無い                                                                                                                                                                                                                 | 無い                                                       | 無い                                                                                      | 服や靴の「同じ形の色違い」の語。部品集では見かけない                                            | 軽い：被りは無いが、なじみが薄い                               |

- `theme` は Paper / Ink に使っているので候補から外した。
- 被りが軽いのは `colorway` と `colors`。`scheme` は lievre と React の中では空いているが、CSS の `color-scheme` と縮めた形で読まれうる。`colorScheme` と `tone` は同じ綴りが別の意味で既にあるので外すのがよい。
- `scheme` に決めたので、設定（`[lievre] scheme`）・属性（`data-scheme`）・ツール（`lievre-scheme`）・置き場所（`schemes/`）・環境変数（`LIEVRE_SCHEME`）が同じ語でそろう。CSS の明暗と読まれる心配は、説明に「明るい・暗いは `theme`」と書くことと、設定や環境変数では必ず lievre の名前を付けることで避ける。
