### @lievre/tokens

#### 振る舞いが変わる

- `@lievre/tokens/scheme`（`readScheme`・`checkScheme`）と GPUI 版は、独自の配色が `diff-filler` を省くと、既定の値で補ったことを知らせる。検査の組が増えたので、`diff-filler` と `surface-raised`・`success-soft`・`danger-soft` の比がどれかで 1.2:1 に届かない配色は、これまで通っていても落ちる。（#95）

#### 足したもの

- 左右の差分で、片側に行が無いところの地 `--lv-diff-filler`（Paper と Ink）。文脈の行・足した行・消した行の地と、明るさで見分けられる（1.2:1 以上）。（#95）

### @lievre/react

#### 足したもの

- 経年（`age`）で、`diff-filler` の色も色あせる。ほかの色の色あせの量は変わらない。（#95）
