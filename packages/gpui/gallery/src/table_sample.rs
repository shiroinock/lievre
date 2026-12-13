//! 検査ルールと例を並べた表の見本。

use gpui::{IntoElement, ParentElement, Styled, div, px};
use lievre_gpui::tokens::{COMPACT, space};
use lievre_gpui::ui::Table;
use lievre_gpui::ui::button::Tone;
use lievre_gpui::ui::table::{Align, Cell, Column, Row, Width};
use lievre_gpui::ui::text::{Heading, HeadingSize};

pub fn page() -> impl IntoElement {
    let wide = (0..36).fold(
        example_table("wide", 320.0, 254.0).selectable(true),
        |table, index| table.row(example_row(index)),
    );
    let compact = (0..3).fold(
        example_table("compact", 236.0, 150.0).density(COMPACT),
        |table, index| table.row(example_row(index)),
    );
    let empty = Table::new("empty")
        .column(Column::new("rule").label("ルール"))
        .column(Column::new("result").label("判定"))
        .empty_message("表示できる検査結果がありません");
    let narrow = Table::new("narrow")
        .height(px(120.0))
        .column(
            Column::new("rule")
                .label("ルール")
                .width(Width::Fixed(100.0))
                .sticky(),
        )
        .column(
            Column::new("id")
                .label("例の番号")
                .width(Width::Fixed(140.0)),
        )
        .row(
            Row::new("example")
                .cell(Cell::text("名前"))
                .cell(Cell::mono("123456789012345")),
        );
    div()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(px(space::S3))
        .child(heading("検査の結果（36件）"))
        .child(wide)
        .child(heading("コンパクト"))
        .child(compact)
        .child(
            div()
                .flex()
                .gap(px(space::S6))
                .child(
                    div()
                        .w(px(200.0))
                        .flex_none()
                        .flex()
                        .flex_col()
                        .gap(px(space::S3))
                        .child(heading("狭い表"))
                        .child(narrow),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(space::S3))
                        .child(heading("結果が空のとき"))
                        .child(empty),
                ),
        )
}

fn heading(label: &'static str) -> Heading {
    Heading::new(label).level(2).size(HeadingSize::Minor)
}

fn example_table(id: &'static str, height: f32, example_width: f32) -> Table {
    Table::new(id)
        .height(px(height))
        .column(
            Column::new("rule")
                .label("ルール")
                .width(Width::Fixed(170.0))
                .sticky(),
        )
        .column(
            Column::new("result")
                .label("判定")
                .width(Width::Fixed(96.0))
                .align(Align::Center),
        )
        .column(
            Column::new("bad")
                .label("自分の悪い例")
                .min_width(example_width),
        )
        .column(
            Column::new("good")
                .label("自分の良い例")
                .min_width(example_width),
        )
        .column(
            Column::new("feedback")
                .label("指摘の例")
                .width(Width::Flex(2.0))
                .min_width(example_width),
        )
        .column(
            Column::new("accuracy")
                .label("精度")
                .width(Width::Fixed(90.0))
                .align(Align::Right),
        )
}

fn example_row(index: usize) -> Row {
    let row = Row::new(format!("rule-{index}"));
    match index % 3 {
        0 => row
            .cell(Cell::text(format!("対象を明記する {}", index + 1)))
            .cell(Cell::badge("×", Tone::Danger))
            .cell(Cell::text("これを調べる。"))
            .cell(Cell::text("example-app の設定を調べる。"))
            .cell(Cell::text("対象の名前を書いてください。"))
            .cell(Cell::mono("76%")),
        1 => row
            .cell(Cell::text(format!("値の意味を書く {}", index + 1)))
            .cell(Cell::badge("○", Tone::Success))
            .cell(Cell::text("parseDate に2を渡す。"))
            .cell(Cell::text("parseDate に月の値を渡す。\n2 は2月を表す。"))
            .cell(Cell::text("数値が何を表すか明記します。"))
            .cell(Cell::mono("94%")),
        _ => row
            .cell(Cell::text(format!("操作を順に書く {}", index + 1)))
            .cell(Cell::badge("未対応", Tone::Neutral))
            .cell(Cell::text("保存して設定を開く。"))
            .cell(Cell::text("設定を開き、変更を保存する。"))
            .cell(Cell::empty())
            .cell(Cell::empty()),
    }
}
