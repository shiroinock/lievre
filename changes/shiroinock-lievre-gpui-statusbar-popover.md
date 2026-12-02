### @lievre/tokens

#### 振る舞いが変わる

- `CodeViewEvent`・`UnifiedDiffEvent`・`SplitDiffEvent` に `Hovered`・`HoverEnded` を足した。イベントを `match` で網羅している持ち主は、分岐を足す必要がある。（#98）

#### 足したもの

- 窓の下で状態やキー操作を並べる `StatusBar`・`StatusItem`・`KeyHint`。（#98）
- 窓の座標に重ねる `Popover` と、Markdown や平文を表示する `MarkdownText`。（#98）
- `CodeView`・`UnifiedDiff`・`SplitDiff` に、文字への hover と終了を知らせるイベント。（#98）
