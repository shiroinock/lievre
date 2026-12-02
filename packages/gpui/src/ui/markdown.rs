//! hover の Markdown と平文を描く。
use std::hash::{DefaultHasher, Hash, Hasher};

use gpui::{
    App, InteractiveElement, IntoElement, ParentElement, RenderOnce, StatefulInteractiveElement,
    Styled, Window, div, px,
};

use super::text::Text;
use super::{ActiveTheme, hsla, mono};
use crate::core::{
    code::Tabs,
    line,
    markdown::{Block, Inline, parse},
};
use crate::tokens::{Palette, radius, space, text, weight};

/** 段落、見出し、箇条書き、水平線、コードを表示する。リンクはラベルだけを表示する。
 * 番号付きの箇条書きが直前の段落を区切るのは「1.」か「1)」から始まるとき。
 * 引用は先頭の「>」を除いた段落として表示し、空の引用行は空行として扱う。
 * コードの外では ASCII の記号をバックスラッシュでエスケープできる。
 */
#[derive(IntoElement)]
pub struct MarkdownText {
    blocks: Vec<Block>,
}

impl MarkdownText {
    /** Markdown の本文を読み取る。 */
    pub fn new(source: &str) -> Self {
        Self {
            blocks: parse(source),
        }
    }

    /** 記号や改行をそのまま平文の段落にする。 */
    pub fn plain(source: &str) -> Self {
        Self {
            blocks: vec![Block::Paragraph(Inline::plain(source.into()))],
        }
    }
}

impl RenderOnce for MarkdownText {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = cx.palette();
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .gap(px(space::S2))
            .whitespace_normal()
            .children(
                self.blocks
                    .into_iter()
                    .enumerate()
                    .map(|(index, block)| render_block(index, block, palette)),
            )
    }
}

fn paragraph(inline: Inline) -> Text {
    inline
        .mono
        .into_iter()
        .fold(Text::new(inline.text), Text::mono)
}

fn list_item(marker: impl Into<gpui::SharedString>, content: Inline) -> gpui::Div {
    div()
        .flex()
        .gap(px(space::S2))
        .child(div().flex_none().child(Text::new(marker).muted()))
        .child(div().min_w_0().child(paragraph(content)))
}

fn render_block(index: usize, block: Block, p: &Palette) -> gpui::AnyElement {
    match block {
        Block::Paragraph(inline) => paragraph(inline).into_any_element(),
        Block::Heading(inline) => paragraph(inline).bold().into_any_element(),
        Block::Bullet(inline) => list_item("•", inline).into_any_element(),
        Block::Ordered(marker, inline) => list_item(marker, inline).into_any_element(),
        Block::Code(code) => {
            let mut hasher = DefaultHasher::new();
            code.hash(&mut hasher);
            div()
                .id(gpui::SharedString::from(format!(
                    "markdown-code-{index}-{:x}",
                    hasher.finish()
                )))
                .flex()
                .min_w_0()
                .overflow_x_scroll()
                .restrict_scroll_to_axis()
                .whitespace_nowrap()
                .rounded(px(radius::SM))
                .bg(hsla(p.surface_sunken))
                .text_color(hsla(p.text))
                .font(mono(weight::REGULAR))
                .text_size(px(text::MONO_MIN))
                .line_height(px(line::body(text::MONO_MIN)))
                .child(
                    div().flex_none().px(px(space::S2)).py(px(space::S1)).child(
                        code.split('\n')
                            .map(|line| Tabs::expand(line).0)
                            .collect::<Vec<_>>()
                            .join("\n"),
                    ),
                )
                .into_any_element()
        }
        Block::Rule => div().h(px(1.0)).bg(hsla(p.border)).into_any_element(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_keeps_markup_and_line_breaks() {
        let source = "# 見出し\n`字`\n- [名前](url)";
        assert_eq!(
            MarkdownText::plain(source).blocks,
            [Block::Paragraph(Inline::plain(source.into()))],
        );
    }
}
