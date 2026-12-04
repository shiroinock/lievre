### @lievre/tokens

#### 振る舞いが変わる

- GPUI の差分の溝の `+` は、`set_comment_label` で名前を渡すと出る。（#100）
- `UnifiedDiffEvent` と `SplitDiffEvent` に `Comment` を足した。イベントを `match` で網羅している持ち主は分岐を足す。（#100）

#### 足したもの

- GPUI の1列・左右の差分に、スレッドや入力欄を行の下に置く `set_blocks`。段も差分の行と一緒に流れる。（#100）
- 差分の溝の `+` を、クリック、Space、Enter で押せる。押した hunk を `Comment` イベントで知らせる。（#100）
