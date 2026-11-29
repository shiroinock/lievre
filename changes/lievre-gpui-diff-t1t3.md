### @lievre/tokens

#### 振る舞いが変わる

- `@lievre/tokens/scheme`（`readScheme`・`checkScheme`）と GPUI 版は、独自の配色が `diff-add-emphasis`・`diff-del-emphasis` を省くと、既定の値で補ったことを知らせる。検査の組が増えたので、どちらかの地の上で `text` か `code-*` が 4.5:1 を超えない配色は、これまで通っていても落ちる。（#93）

#### 足したもの

- 差分の語の強調の地 `--lv-diff-add-emphasis`・`--lv-diff-del-emphasis`（Paper と Ink）。`text` と `code-*` はどちらの上でも 4.5:1 を超える。（#93）

### @lievre/react

#### 足したもの

- 経年（`age`）で、差分の語の強調の地の2色も色あせる。コードの色が 4.5:1 を超えるところまで作業の面の色に寄せる。ほかの色の色あせの量は変わらない。（#93）
