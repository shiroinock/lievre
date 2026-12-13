//! 配置の検査（DESIGN.md「余白と配置」の 2〜5 と、見出しの字間）。React 版の `pnpm run test:layout` に当たるもの。
//!
//! 部品を GPUI のテスト用の窓に描き、描いたものから測る。
//! - 箱：`Window::painted_quads()` の四角（地か線のあるもの）。枠の内側（線の幅を引いたところ）で測る。
//! - 字：外側の div に下線を付けると、部品の中の字が下線を継ぐ。`Window::painted_underlines()` の
//!   左端と幅が字の送りの範囲、上端からベースラインが分かる（GPUI は下線を
//!   ベースライン + descent × 0.618 に引く）。上下は日本語の字面の枠（ベースラインの 0.88em 上から
//!   0.12em 下）で測る（React 版の `inset(el, { face: true })` と同じ）。左右は送りの範囲で測る。
//!
//! 字の系は OS のもの（macOS は CoreText）を使う。書体は `$LIEVRE_FONT_DIR` から読み、
//! 無ければ止まる（システムの書体で測っても、書体の側で直した中央そろえを確かめられないため）。
//! macOS の platform（AppKit）は主スレッドで作るので、試験の枠（harness）を使わずに main で流す。
/// 見本の窓と同じ見本で測る。
#[allow(dead_code)]
#[path = "../src/samples.rs"]
mod samples;

use std::cell::{Cell, RefCell};
use std::process::ExitCode;
use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext, Bounds, Context, Entity, EntityInputHandler, Focusable, Font,
    InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, TestAppContext, TestDispatcher, TextRun, VisualTestContext,
    Window, div, prelude::FluentBuilder, px, size,
};
use lievre_gpui::core::code::Position;
use lievre_gpui::core::line;
use lievre_gpui::core::theme::{Mode, Theme};
use lievre_gpui::tokens::{self, Density, SCHEMES, text, weight};
use lievre_gpui::ui::banner::Banner;
use lievre_gpui::ui::button::{Badge, Button, Size as ButtonSize, Tone, Variant};
use lievre_gpui::ui::checkbox::{self, Checkbox, GUTTER_TARGET, GutterCheckbox};
use lievre_gpui::ui::code_view::{self, CodeView};
use lievre_gpui::ui::composer::{self, Composer, ComposerEvent, ComposerOptions};
use lievre_gpui::ui::diff::{Block, BlockSide, GUTTER, ROW};
use lievre_gpui::ui::file_list::{FileList, FileListGroup, FileListItem, FileListRow};
use lievre_gpui::ui::kbd::{self, Kbd};
use lievre_gpui::ui::prose_view::{self, ProseMark, ProseView, ProseViewEvent};
use lievre_gpui::ui::segmented::SegmentedControl;
use lievre_gpui::ui::split::{self, Side, SplitDiff, SplitDiffEvent};
use lievre_gpui::ui::status_bar::{self, KeyHint, StatusBar, StatusItem};
use lievre_gpui::ui::table::{Cell as TableCell, Column, Row as TableRow, Table, Width};
use lievre_gpui::ui::tabs::{Tab, Tabs};
use lievre_gpui::ui::text::{Heading, HeadingSize};
use lievre_gpui::ui::textarea::{self, Textarea, TextareaEvent};
use lievre_gpui::ui::thread_card::{
    AnswerMark, ThreadCard, ThreadCardEvent, ThreadData, ThreadEntry, ThreadHeightCache,
    ThreadRole, ThreadState, thread_height,
};
use lievre_gpui::ui::unified::{self, UnifiedDiff, UnifiedDiffEvent};
use lievre_gpui::ui::{LievreTheme, hsla, mono, sans, sans_palt};

/// 測る細かさ。GPUI は四角と下線を装置の画素に丸めるので、4 倍で 0.25px ごとに読む。
const SCALE: f32 = 4.0;
/// DESIGN.md「余白と配置」4：上下は差の半分を 0.8px、左右は 0.5px 以内。
const TOL_Y: f32 = 0.8;
const TOL_X: f32 = 0.5;
/// GPUI の下線の位置（text_system.rs の UNDERLINE_DESCENT_OFFSET_FACTOR）。
const UNDERLINE_DESCENT: f32 = 0.618;
/// 日本語の字面の枠の中央は、ベースラインの 0.38em 上（report.rs の「行の高さと字面の中央」）。
const FACE_CENTER: f32 = 0.38;

type Draw = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;

struct Stage {
    draw: Rc<RefCell<Draw>>,
}

impl Render for Stage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 下線は部品の中の字に継がれる。左上に寄せ、部品を縦横に伸ばさない。
        div()
            .flex()
            .items_start()
            .p(px(16.0))
            .underline()
            .child((self.draw.borrow())(window, cx))
    }
}

/// 描いた四角（px）。同じ範囲の四角がいくつも出る（地と線、角の分）ので、まとめてから使う。
#[derive(Clone, Copy, Debug, PartialEq)]
struct Quad {
    bounds: Bounds<f32>,
    border: f32,
    /// 地の色（単色の地を塗った四角だけ）。
    color: Option<gpui::Hsla>,
}

/// 描いた字の1行（px）：送りの範囲と、下線の上端。
#[derive(Clone, Copy, Debug)]
struct Line {
    left: f32,
    right: f32,
    underline: f32,
}

struct Shot {
    quads: Vec<Quad>,
    lines: Vec<Line>,
}

struct Bench {
    cx: VisualTestContext,
    stage: Entity<Stage>,
    draw: Rc<RefCell<Draw>>,
}

impl Bench {
    fn new() -> Self {
        let text_system = gpui_platform::current_platform(true).text_system();
        let mut cx =
            TestAppContext::build_with_text_system(TestDispatcher::new(0), None, text_system);
        let loaded = cx.update(lievre_gpui::ui::load_fonts);
        let names = cx.update(|cx| cx.text_system().all_font_names());
        for family in ["Lievre Sans", "Lievre Term JP"] {
            assert!(
                names.iter().any(|n| n == family),
                "書体 {family} が無い（読めたもの：{loaded:?}）。LIEVRE_FONT_DIR に lievre-fonts の TTF を置く（nix develop .#gpui が指す）"
            );
        }
        cx.update(|cx| cx.set_global(LievreTheme(Theme::new(SCHEMES[0].clone(), Mode::Paper))));
        let draw: Rc<RefCell<Draw>> =
            Rc::new(RefCell::new(Box::new(|_, _| div().into_any_element())));
        let (stage, vcx) = cx.add_window_view({
            let draw = draw.clone();
            |_, _| Stage { draw }
        });
        vcx.simulate_scale_factor_change(SCALE);
        let cx = vcx.clone();
        Bench { cx, stage, draw }
    }

    fn set_theme(&mut self, density: Density) {
        let mut theme = Theme::new(SCHEMES[0].clone(), Mode::Paper);
        theme.density = density;
        self.cx.update(|_, cx| cx.set_global(LievreTheme(theme)));
    }

    fn shoot(&mut self, draw: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Shot {
        *self.draw.borrow_mut() = Box::new(draw);
        let stage = self.stage.clone();
        self.cx
            .update(|_, cx| stage.update(cx, |_, cx| cx.notify()));
        self.cx.run_until_parked();
        self.cx.update(|window, _| {
            let k = window.scale_factor();
            let mut quads: Vec<Quad> = Vec::new();
            for q in window.painted_quads() {
                let bounds = Bounds {
                    origin: gpui::point(q.bounds.origin.x.0 / k, q.bounds.origin.y.0 / k),
                    size: size(q.bounds.size.width.0 / k, q.bounds.size.height.0 / k),
                };
                let border = q.border_widths.top.0 / k;
                let color = q.background.as_solid().filter(|c| c.a > 0.0);
                // 地と線は別の四角で描かれるので、同じ範囲のものは1つにまとめる。
                match quads.iter_mut().find(|q| q.bounds == bounds) {
                    Some(q) => {
                        q.border = q.border.max(border);
                        q.color = q.color.or(color);
                    }
                    None => quads.push(Quad {
                        bounds,
                        border,
                        color,
                    }),
                }
            }
            let lines = window
                .painted_underlines()
                .into_iter()
                .map(|u| Line {
                    left: u.bounds.origin.x.0 / k,
                    right: (u.bounds.origin.x.0 + u.bounds.size.width.0) / k,
                    underline: u.bounds.origin.y.0 / k,
                })
                .collect();
            Shot { quads, lines }
        })
    }

    /// 字の descent と送りの幅（GPUI が描くときと同じ shape で組む）。
    fn shape(&mut self, content: &str, font: &Font, size: f32) -> (f32, f32) {
        let content = SharedString::from(content.to_string());
        let run = TextRun {
            len: content.len(),
            font: font.clone(),
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        self.cx.update(|window, _| {
            let line = window
                .text_system()
                .shape_line(content, px(size), &[run], None);
            (f32::from(line.descent), f32::from(line.width))
        })
    }
}

/// 測った1件。
struct Row {
    name: String,
    height: f32,
    /// 枠の内側から、字（左右は送り、上下は字面の枠）までの距離。
    l: f32,
    r: f32,
    t: f32,
    b: f32,
    problems: Vec<String>,
}

impl Row {
    fn dx(&self) -> f32 {
        (self.l - self.r) / 2.0
    }
    fn dy(&self) -> f32 {
        (self.t - self.b) / 2.0
    }
}

/// 字が `size` px のとき、下線から字面の枠の上下を出す。
fn face(line: &Line, descent: f32, size: f32) -> (f32, f32) {
    let baseline = line.underline - descent * UNDERLINE_DESCENT;
    let center = baseline - FACE_CENTER * size;
    (center - size / 2.0, center + size / 2.0)
}

fn inner(q: &Quad) -> Bounds<f32> {
    Bounds {
        origin: gpui::point(q.bounds.origin.x + q.border, q.bounds.origin.y + q.border),
        size: size(
            q.bounds.size.width - 2.0 * q.border,
            q.bounds.size.height - 2.0 * q.border,
        ),
    }
}

/// 箱の中に字が1行だけある部品（ボタン・印など）を測る。
fn measure_label(
    bench: &mut Bench,
    name: String,
    label: &'static str,
    font: Font,
    font_size: f32,
    pick_box: impl Fn(&[Quad]) -> Option<Quad>,
    draw: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
) -> Row {
    let shot = bench.shoot(draw);
    let (descent, width) = bench.shape(label, &font, font_size);
    let mut problems = Vec::new();
    let Some(quad) = pick_box(&shot.quads) else {
        panic!("{name}：箱の四角が見つからない（{:?}）", shot.quads);
    };
    let inside: Vec<Line> = shot
        .lines
        .iter()
        .copied()
        .filter(|l| {
            let b = quad.bounds;
            l.left >= b.origin.x
                && l.right <= b.origin.x + b.size.width
                && l.underline >= b.origin.y
                && l.underline <= b.origin.y + b.size.height
        })
        .collect();
    let [line] = inside[..] else {
        panic!("{name}：箱の中の字の行が1つでない（{inside:?}）");
    };
    if (line.right - line.left - width).abs() > 0.5 {
        problems.push(format!(
            "字の幅 {:.2}px が、指定の書体で組んだ幅 {width:.2}px と違う（書体か大きさが部品と違う）",
            line.right - line.left
        ));
    }
    let b = inner(&quad);
    let (top, bottom) = face(&line, descent, font_size);
    Row {
        name,
        height: quad.bounds.size.height,
        l: line.left - b.origin.x,
        r: b.origin.x + b.size.width - line.right,
        t: top - b.origin.y,
        b: b.origin.y + b.size.height - bottom,
        problems,
    }
}

/// DESIGN.md「余白と配置」3：操作の高さと、中央に字を置くボタンの左右の余白（高さの 0.4 倍）。
fn control_rules(row: &mut Row, pad_check: bool) {
    let pad = match row.height as i32 {
        48 => 20.0,
        40 => 16.0,
        32 => 12.0,
        24 => 8.0,
        _ => {
            row.problems.push(format!(
                "操作の高さ {}px が 48 / 40 / 32 / 24 でない",
                row.height
            ));
            return;
        }
    };
    // 枠の内側から測るので、左右の余白は padding そのもの。字の箱は整数の px に丸めて
    // 組まれ、字はその左に寄るので、右は最大 1px 広くなる（左で比べる）。
    if pad_check {
        let measured = row.l;
        if (measured - pad).abs() > TOL_X {
            row.problems.push(format!(
                "左右の余白 {measured:.2}px が高さ {}px の 0.4 倍（{pad}px）でない",
                row.height
            ));
        }
    }
}

fn center_rules(row: &mut Row, x: bool, y: bool) {
    if x && row.dx().abs() > TOL_X {
        row.problems.push(format!(
            "左右に {:+.2}px 寄っている（{TOL_X}px まで）",
            row.dx()
        ));
    }
    if y && row.dy().abs() > TOL_Y {
        row.problems.push(format!(
            "上下に {:+.2}px 寄っている（{TOL_Y}px まで）",
            row.dy()
        ));
    }
}

fn largest(quads: &[Quad]) -> Option<Quad> {
    quads.iter().copied().max_by(|a, b| {
        (a.bounds.size.width * a.bounds.size.height)
            .total_cmp(&(b.bounds.size.width * b.bounds.size.height))
    })
}

fn buttons(bench: &mut Bench, rows: &mut Vec<Row>) {
    let variants = [
        ("主", Variant::Primary),
        ("副", Variant::Secondary),
        ("危険", Variant::Danger),
    ];
    for (density_name, density) in [
        ("comfortable", tokens::COMFORTABLE),
        ("compact", tokens::COMPACT),
    ] {
        bench.set_theme(density);
        for (variant_name, variant) in variants {
            for (size_name, button_size) in [("Md", ButtonSize::Md), ("Sm", ButtonSize::Sm)] {
                for label in ["送る", "コメントを送る"] {
                    let mut row = measure_label(
                        bench,
                        format!("Button {variant_name} {size_name} {density_name}「{label}」"),
                        label,
                        sans(weight::BOLD),
                        button_size.font_size(),
                        largest,
                        move |_, _| {
                            Button::new("b", label)
                                .variant(variant)
                                .size(button_size)
                                .into_any_element()
                        },
                    );
                    control_rules(&mut row, true);
                    center_rules(&mut row, true, true);
                    rows.push(row);
                }
            }
        }
        // 押せないボタンは地と線の色が替わるだけ。
        let mut row = measure_label(
            bench,
            format!("Button 押せない {density_name}"),
            "送る",
            sans(weight::BOLD),
            ButtonSize::Md.font_size(),
            largest,
            |_, _| Button::new("b", "送る").disabled(true).into_any_element(),
        );
        control_rules(&mut row, true);
        center_rules(&mut row, true, true);
        rows.push(row);
    }
    bench.set_theme(tokens::COMFORTABLE);
}

fn badges(bench: &mut Bench, rows: &mut Vec<Row>) {
    for (tone_name, tone) in [
        ("中立", Tone::Neutral),
        ("成功", Tone::Success),
        ("危険", Tone::Danger),
        ("情報", Tone::Info),
    ] {
        for label in ["PR 外", "下書き 1"] {
            let mut row = measure_label(
                bench,
                format!("Badge {tone_name}「{label}」"),
                label,
                sans(weight::BOLD),
                text::XS,
                largest,
                move |_, _| Badge::new(label).tone(tone).into_any_element(),
            );
            // .lv-badge：padding 0 8px、行の高さ 20px。
            if row.height != 20.0 {
                row.problems
                    .push(format!("高さ {}px が 20px でない", row.height));
            }
            if (row.l - tokens::space::S2).abs() > TOL_X {
                row.problems.push(format!(
                    "左の余白 {:.2}px が {}px でない",
                    row.l,
                    tokens::space::S2
                ));
            }
            center_rules(&mut row, true, true);
            rows.push(row);
        }
    }
}

fn banner(bench: &mut Bench, rows: &mut Vec<Row>) {
    let clicked = Rc::new(Cell::new(false));
    let shot = bench.shoot({
        let clicked = clicked.clone();
        move |_, _| {
            let clicked = clicked.clone();
            div()
                .w(px(200.0))
                .child(
                    Banner::new("outside", "PR 外")
                        .text("verify! から開いたファイルの知らせ")
                        .action("戻る", move |_, _, _| clicked.set(true)),
                )
                .into_any_element()
        }
    });
    let height = largest(&shot.quads).map_or(0.0, |quad| quad.bounds.size.height);
    let mut problems = Vec::new();
    if height != 41.0 {
        problems.push(format!("高さ {height}px が 41px でない"));
    }
    let band = largest(&shot.quads).map(|quad| quad.bounds);
    let button_bg = hsla(SCHEMES[0].paper.surface_raised);
    // 帯より小さい箱から押す口を探す。
    if let Some(button) = shot
        .quads
        .iter()
        .find(|q| q.color == Some(button_bg) && q.bounds.size.height < height)
    {
        if let Some(band) = band {
            let (top, bottom) = (
                button.bounds.origin.y,
                button.bounds.origin.y + button.bounds.size.height,
            );
            if top < band.origin.y || bottom > band.origin.y + band.size.height - 1.0 {
                problems.push(format!("戻るの上下 {top}..{bottom}px が帯に収まらない"));
            }
        }
        let right = button.bounds.origin.x + button.bounds.size.width;
        let expected = 16.0 + 200.0 - tokens::space::S2;
        if (right - expected).abs() > TOL_X {
            problems.push(format!("戻るの右端 {right}px が {expected}px でない"));
        }
        bench.cx.simulate_click(
            gpui::point(
                px(button.bounds.origin.x + button.bounds.size.width / 2.0),
                px(button.bounds.origin.y + button.bounds.size.height / 2.0),
            ),
            gpui::Modifiers::default(),
        );
        if !clicked.get() {
            problems.push("戻るを押しても処理が呼ばれない".into());
        }
    } else {
        problems.push("戻るのボタンが見つからない".into());
    }
    rows.push(Row {
        name: "Banner 狭い帯の右端に操作を置く".into(),
        height,
        l: 0.0,
        r: 0.0,
        t: 0.0,
        b: 0.0,
        problems,
    });
}

fn status_bar(bench: &mut Bench, rows: &mut Vec<Row>) {
    let draw = |width| {
        move |_: &mut Window, _: &mut App| {
            div()
                .w(px(width))
                .child(
                    StatusBar::new("status")
                        .start(StatusItem::text("0123456789abcdef0123456789"))
                        .end(KeyHint::new("Esc", "戻る")),
                )
                .into_any_element()
        }
    };
    let wide = bench.shoot(draw(320.0));
    let narrow = bench.shoot(draw(144.0));
    let mut problems = Vec::new();
    for shot in [&wide, &narrow] {
        let height = largest(&shot.quads).map_or(0.0, |q| q.bounds.size.height);
        if height != status_bar::HEIGHT {
            problems.push(format!(
                "帯の高さが {height}px（{}px のはず）",
                status_bar::HEIGHT
            ));
        }
    }
    let start = |shot: &Shot| {
        shot.lines
            .iter()
            .min_by(|a, b| a.left.total_cmp(&b.left))
            .copied()
    };
    if !matches!((start(&wide), start(&narrow)), (Some(wide), Some(narrow))
        if (wide.left - narrow.left).abs() <= TOL_X
            && narrow.right > narrow.left
            && narrow.right + TOL_X < wide.right)
    {
        problems.push("狭い帯で左の文字が短く描かれない".into());
    }
    if let Some(band) = largest(&narrow.quads) {
        let right = band.bounds.origin.x + band.bounds.size.width;
        let bottom = band.bounds.origin.y + band.bounds.size.height;
        if narrow
            .lines
            .iter()
            .any(|line| line.right > right + TOL_X || line.underline >= bottom)
        {
            problems.push("狭い帯の文字が右か下にはみ出した".into());
        }
    }
    let key = narrow
        .quads
        .iter()
        .find(|q| q.color == Some(hsla(SCHEMES[0].paper.surface_raised)));
    if !matches!((start(&narrow), key), (Some(text), Some(key))
        if text.right <= key.bounds.origin.x + TOL_X)
    {
        problems.push("狭い帯で左の文字と右のキーキャップが重なる、または描かれない".into());
    }
    rows.push(Row {
        name: "StatusBar 狭い帯で末尾を切り、一行に収める".into(),
        height: status_bar::HEIGHT,
        l: 0.0,
        r: 0.0,
        t: 0.0,
        b: 0.0,
        problems,
    });
}

/// タブ：選んだタブの下の線（2px）が、そのタブの左右と下の端になる。上下は並び全体の箱で測る。
fn tabs(bench: &mut Bench, rows: &mut Vec<Row>) {
    for (i, label) in ["概要", "差分を全文で読む"].into_iter().enumerate() {
        let shot = bench.shoot(move |_, _| {
            // 並びの箱が見えるように、試験の側で地を敷く。
            div()
                .flex()
                .bg(gpui::white())
                .child(Tabs::new(
                    "t",
                    vec![Tab::new("概要"), Tab::new("差分を全文で読む")],
                    i,
                ))
                .into_any_element()
        });
        let font = sans(weight::BOLD);
        let (descent, width) = bench.shape(label, &font, text::MD);
        let list = largest(&shot.quads).expect("並びの箱");
        let bar = shot
            .quads
            .iter()
            .find(|q| q.bounds.size.height == 2.0)
            .copied()
            .expect("選んだタブの線");
        let line = shot
            .lines
            .iter()
            .find(|l| (l.right - l.left - width).abs() <= 0.5)
            .copied()
            .unwrap_or_else(|| panic!("タブ「{label}」の字（{:?}）", shot.lines));
        let (top, bottom) = face(&line, descent, text::MD);
        // 選んだタブの線は、2px の透明な線（フォーカスの輪郭）の内側に引かれている。
        // 上下は並びの箱から、その 2px を引いて測る。
        let left = bar.bounds.origin.x;
        let right = bar.bounds.origin.x + bar.bounds.size.width;
        let box_top = list.bounds.origin.y + 2.0;
        let box_bottom = list.bounds.origin.y + list.bounds.size.height - 2.0;
        let mut row = Row {
            name: format!("Tabs 選んだ「{label}」"),
            height: list.bounds.size.height,
            l: line.left - left,
            r: right - line.right,
            t: top - box_top,
            b: box_bottom - bottom,
            problems: Vec::new(),
        };
        control_rules(&mut row, false);
        center_rules(&mut row, true, true);
        rows.push(row);
    }
}

/// SegmentedControl（1列｜左右）：項目は密度の操作の高さ（Sm は 32px）で、左右の余白は同じ、
/// 字は上下左右の中央。選んだ項目も選んでいない項目も同じ。押すと選び、矢印はフォーカスだけを
/// 移して、Enter と Space で選ぶ。Tab のとまりは選んだ項目だけ。
fn segmented_controls(bench: &mut Bench, rows: &mut Vec<Row>) {
    for (density, size, height, pad) in [
        (tokens::COMFORTABLE, ButtonSize::Md, 40.0, 16.0),
        (tokens::COMPACT, ButtonSize::Md, 32.0, 12.0),
        (tokens::COMFORTABLE, ButtonSize::Sm, 32.0, 12.0),
    ] {
        bench.set_theme(density);
        for (selected, label) in [(0, "1列"), (1, "1列"), (1, "左右")] {
            let chosen = ["1列", "左右"][selected] == label;
            let font = sans(if chosen {
                weight::BOLD
            } else {
                weight::REGULAR
            });
            let first = label == "1列";
            let mut row = measure_label(
                bench,
                format!(
                    "切り替え {height}px {}「{label}」",
                    if chosen { "選んだ" } else { "ほかの" }
                ),
                label,
                font,
                size.font_size(),
                // 項目は線のある四角。左から順に並ぶ。
                move |quads| {
                    let mut items: Vec<Quad> =
                        quads.iter().copied().filter(|q| q.border == 1.0).collect();
                    items.sort_by(|a, b| a.bounds.origin.x.total_cmp(&b.bounds.origin.x));
                    items.get(usize::from(!first)).copied()
                },
                move |_, _| {
                    SegmentedControl::new("layout", "見せ方", ["1列", "左右"], selected)
                        .size(size)
                        .into_any_element()
                },
            );
            if row.height != height {
                row.problems
                    .push(format!("項目の高さ {}px が {height}px でない", row.height));
            }
            if (row.l - pad).abs() > TOL_X {
                row.problems
                    .push(format!("左の余白 {:.2}px が {pad}px でない", row.l));
            }
            center_rules(&mut row, true, true);
            rows.push(row);
        }
    }
    bench.set_theme(tokens::COMFORTABLE);

    // 操作
    let selected = Rc::new(Cell::new(0usize));
    let draw = {
        let selected = selected.clone();
        move |_: &mut Window, _: &mut App| {
            let set = selected.clone();
            SegmentedControl::new("layout-keys", "見せ方", ["1列", "左右"], selected.get())
                .on_select(move |i, _, _| set.set(i))
                .into_any_element()
        }
    };
    let mut problems = Vec::new();
    let shot = bench.shoot(draw.clone());
    let mut items: Vec<Quad> = shot
        .quads
        .iter()
        .copied()
        .filter(|q| q.border == 1.0)
        .collect();
    items.sort_by(|a, b| a.bounds.origin.x.total_cmp(&b.bounds.origin.x));
    assert_eq!(items.len(), 2, "切り替えの項目（{items:?}）");
    let center = |q: &Quad| {
        gpui::point(
            px(q.bounds.origin.x + q.bounds.size.width / 2.0),
            px(q.bounds.origin.y + q.bounds.size.height / 2.0),
        )
    };
    let none = gpui::Modifiers::default();
    bench.cx.simulate_click(center(&items[1]), none);
    if selected.get() != 1 {
        problems.push("「左右」を押しても選ばれない".to_string());
    }
    // 押したフォーカスから ← で「1列」へ：移すだけでは選ばない。
    let key = |bench: &mut Bench, key: &'static str| {
        bench.shoot(draw.clone());
        bench.cx.simulate_keystrokes(key);
        // Enter と Space は、離したときに押したことになる。
        bench.cx.simulate_event(gpui::KeyUpEvent {
            keystroke: gpui::Keystroke::parse(key).unwrap(),
        });
        bench.cx.run_until_parked();
    };
    key(bench, "left");
    if selected.get() != 1 {
        problems.push("矢印を押しただけで選びが替わった".to_string());
    }
    key(bench, "enter");
    if selected.get() != 0 {
        problems.push("← のあと Enter で「1列」が選ばれない".to_string());
    }
    key(bench, "down");
    key(bench, "space");
    if selected.get() != 1 {
        problems.push("↓ のあと Space で「左右」が選ばれない".to_string());
    }
    // Tab のとまりは選んだ項目だけ：並びの外からの Tab で、選んだ項目に入る。
    bench.shoot(draw.clone());
    bench.cx.update(|window, cx| window.blur(cx));
    bench.shoot(draw.clone());
    bench.cx.update(|window, cx| window.focus_next(cx));
    key(bench, "enter");
    if selected.get() != 1 {
        problems.push("Tab のとまりが選んだ項目でない".to_string());
    }
    // 選んだ項目をもう一度押しても、選んだままになる。
    bench.shoot(draw.clone());
    bench.cx.simulate_click(center(&items[1]), none);
    if selected.get() != 1 {
        problems.push("選んだ項目を押すと外れる".to_string());
    }
    rows.push(Row {
        name: "切り替え 押す・キーで選ぶ".into(),
        height: 0.0,
        l: 0.0,
        r: 0.0,
        t: 0.0,
        b: 0.0,
        problems,
    });
}

/// 差分の溝（DESIGN.md「余白と配置」5）：hunk の1行目にチェックと「+」を横に並べる。チェックの
/// 16px の箱は左の 24px の左右の中央と1行目の上下の中央に、「+」は右の 24px の左右の中央に置く。
fn diff_gutter(bench: &mut Bench, rows: &mut Vec<Row>) {
    let base: String = (1..=30).map(|i| format!("行 {i}\n")).collect();
    let head = base
        .replace("行 12\n", "行 12 を直した\n")
        .replace("行 25\n", "");
    let diff = lievre_gpui::core::diff::diff(&base, &head, 3);
    for side_by_side in [false, true] {
        let what = if side_by_side { "左右" } else { "1列" };
        // 見た hunk（地を塗ったチェック）と、見ていない hunk の両方を測る。
        let (view, bands) = bench.cx.update(|_, cx| {
            if side_by_side {
                let view = cx.new(|cx| {
                    let mut v = SplitDiff::new(diff.clone(), cx);
                    v.show_hunks(true, cx);
                    v.set_comment_label("コメントを書く", cx);
                    v.set_viewed(vec![false, true], cx);
                    v
                });
                let bands: Vec<_> = (0..diff.hunks.len())
                    .map(|h| view.read(cx).band(h))
                    .collect();
                (gpui::AnyView::from(view), bands)
            } else {
                let view = cx.new(|cx| {
                    let mut v = UnifiedDiff::new(diff.clone(), cx);
                    v.show_hunks(true, cx);
                    v.set_comment_label("コメントを書く", cx);
                    v.set_viewed(vec![false, true], cx);
                    v
                });
                let bands: Vec<_> = diff.hunks.iter().map(|h| h.rows.clone()).collect();
                (gpui::AnyView::from(view), bands)
            }
        });
        diff_gutter_of(bench, rows, what, view, &bands);
    }
}

/// 段を挟んでも差分の行と hunk の番号で操作する。クリックとキーは画面に描いた要素へ送る。
fn diff_blocks(bench: &mut Bench, rows: &mut Vec<Row>) {
    let diff = samples::short_hunks();
    let p = &SCHEMES[0].paper;
    let colors = [
        gpui::rgb(0x147ccc),
        gpui::rgb(0xc95b2b),
        gpui::rgb(0x248a52),
        gpui::rgb(0x76539f),
    ];
    let copy = if cfg!(target_os = "macos") {
        "cmd-c"
    } else {
        "ctrl-c"
    };
    let all = if cfg!(target_os = "macos") {
        "cmd-a"
    } else {
        "ctrl-a"
    };
    bench.cx.update(|_, cx| code_view::init(cx));
    for (what, side_by_side) in [("1列", false), ("左右", true)] {
        let painted = Rc::new(RefCell::new(Vec::new()));
        let activated = Rc::new(Cell::new(0));
        let input_keys = Rc::new(RefCell::new(Vec::new()));
        let comments = Rc::new(RefCell::new(Vec::new()));
        let pressed = Rc::new(RefCell::new(Vec::new()));
        let hovered = Rc::new(RefCell::new(Vec::new()));
        let focus = bench.cx.update(|_, cx| cx.focus_handle().tab_stop(true));
        let heights = [16.0, 49.0, 24.0, 30.0];
        let anchors = [0, 2, 2, diff.rows.len() - 1];
        let sides = [
            BlockSide::Left,
            BlockSide::Right,
            BlockSide::Both,
            BlockSide::Left,
        ];
        let blocks = (0..heights.len())
            .map(|i| {
                let (painted, activated, input_keys, focus) = (
                    painted.clone(),
                    activated.clone(),
                    input_keys.clone(),
                    focus.clone(),
                );
                Block {
                    after: anchors[i],
                    id: ("test-block", i).into(),
                    height: heights[i],
                    side: sides[i],
                    render: Rc::new(move |_, _| {
                        painted.borrow_mut().push(i);
                        let element = div().size_full().bg(colors[i]);
                        if i == 1 {
                            let (activated, input_keys) = (activated.clone(), input_keys.clone());
                            element
                                .id("block-input")
                                .track_focus(&focus)
                                .on_click(move |_, _, _| activated.set(activated.get() + 1))
                                .on_key_down(move |event, _, _| {
                                    input_keys.borrow_mut().push(event.keystroke.key.clone());
                                })
                                .into_any_element()
                        } else {
                            element.into_any_element()
                        }
                    }),
                }
            })
            .collect();

        // 2種類のイベントを同じ測り方で比べる。
        macro_rules! view {
            ($ty:ident, $event:ident, $cx:ident) => {{
                let view = $cx.new(|cx| {
                    let mut view = $ty::new(diff.clone(), cx);
                    view.show_hunks(true, cx);
                    view.set_blocks(blocks, cx);
                    view
                });
                let (comments, pressed, hovered) =
                    (comments.clone(), pressed.clone(), hovered.clone());
                $cx.subscribe(&view, move |_, event, _| match event {
                    $event::Comment { hunk } => comments.borrow_mut().push(*hunk),
                    $event::Pressed {
                        position, old, new, ..
                    } => pressed.borrow_mut().push((position.line, *old, *new)),
                    $event::Hovered {
                        position, old, new, ..
                    } => hovered.borrow_mut().push((position.line, *old, *new)),
                    _ => {}
                })
                .detach();
                let diff_view = view.read($cx);
                let scroll = diff_view.scroll.clone();
                let (count, display) = (diff_view.row_count(), diff_view.display_row_count());
                let row = view.clone();
                let scroll_to: Box<dyn Fn(&mut App, usize)> =
                    Box::new(move |cx, i| row.update(cx, |v, cx| v.scroll_to_line(i, cx)));
                let label = view.clone();
                let set_label: Box<dyn Fn(&mut App, &'static str)> = Box::new(move |cx, name| {
                    label.update(cx, |v, cx| v.set_comment_label(name, cx))
                });
                let selection = view.clone();
                let selected: Box<dyn Fn(&App) -> Option<String>> =
                    Box::new(move |cx| selection.read(cx).selected_text());
                (
                    view.into(),
                    scroll,
                    count,
                    display,
                    scroll_to,
                    set_label,
                    selected,
                )
            }};
        }
        let (view, scroll, count, display, scroll_to, set_label, selected): (
            gpui::AnyView,
            _,
            _,
            _,
            Box<dyn Fn(&mut App, usize)>,
            Box<dyn Fn(&mut App, &'static str)>,
            Box<dyn Fn(&App) -> Option<String>>,
        ) = bench.cx.update(|_, cx| {
            if side_by_side {
                view!(SplitDiff, SplitDiffEvent, cx)
            } else {
                view!(UnifiedDiff, UnifiedDiffEvent, cx)
            }
        });
        assert_eq!(display, count + 7);
        let draw = |height: f32| {
            let view = view.clone();
            move |_: &mut Window, _: &mut App| {
                div()
                    .w(px(640.))
                    .h(px(height + 2.))
                    .child(view.clone())
                    .into_any_element()
            }
        };
        let height = display as f32 * ROW;
        let shot = bench.shoot(draw(height));
        let list = inner(&largest(&shot.quads).expect("差分の枠"));
        let y = |row: usize| list.origin.y + row as f32 * ROW;
        let left = list.origin.x + GUTTER;
        let right = list.origin.x + split::column_left(list.size.width, true, Side::Right);
        let divider = right - split::DIVIDER;
        let end = list.origin.x + list.size.width;
        let block_rows = [1, 4, 7, display - 2];
        let block_bounds = |i| Bounds {
            origin: gpui::point(
                if side_by_side && i == 1 { right } else { left },
                y(block_rows[i]),
            ),
            size: size(
                if !side_by_side || i == 2 {
                    end - left
                } else if i == 1 {
                    end - right
                } else {
                    divider - left
                },
                heights[i],
            ),
        };
        for (i, color) in colors.iter().enumerate() {
            let expected = block_bounds(i);
            assert!(
                shot.quads
                    .iter()
                    .any(|q| q.color == Some((*color).into()) && q.bounds == expected),
                "{what} 段 {i} の範囲 {expected:?} を描いていない"
            );
        }
        let has_ground = |x, top, width, height, color| {
            shot.quads.iter().any(|q| {
                q.color == Some(color)
                    && q.bounds == Bounds::new(gpui::point(x, top), size(width, height))
            })
        };
        for i in 4..8 {
            assert!(has_ground(
                list.origin.x,
                y(i),
                GUTTER,
                ROW,
                hsla(p.surface_sunken)
            ));
        }
        assert!(!has_ground(
            list.origin.x,
            y(1),
            GUTTER,
            ROW,
            hsla(p.surface_sunken)
        ));
        if side_by_side {
            for (row, height) in [(0, ROW), (1, ROW), (4, 3.0 * ROW), (display - 2, 2.0 * ROW)] {
                assert!(
                    has_ground(divider, y(row), split::DIVIDER, height, hsla(p.border)),
                    "左右の行 {row} の区切り線がそろわない"
                );
            }
            assert!(!has_ground(
                divider,
                y(7),
                split::DIVIDER,
                ROW,
                hsla(p.border)
            ));
            assert!(has_ground(
                left,
                y(4),
                divider - left,
                3.0 * ROW,
                hsla(p.diff_filler)
            ));
            assert!(has_ground(
                right,
                y(1),
                end - right,
                ROW,
                hsla(p.diff_filler)
            ));
        }

        let has_plus = |shot: &Shot| {
            shot.lines.iter().any(|line| {
                line.left >= list.origin.x + GUTTER_TARGET
                    && line.right <= left
                    && line.underline > y(3)
                    && line.underline < y(4)
            })
        };
        assert!(!has_plus(&shot), "{what} 名前を設定していない + が出た");
        bench.cx.update(|_, cx| set_label(cx, "   "));
        assert!(
            !has_plus(&bench.shoot(draw(height))),
            "{what} 空白の名前で + が出た"
        );
        bench.cx.update(|_, cx| set_label(cx, "スレッドを書く"));
        assert!(has_plus(&bench.shoot(draw(height))));

        let none = gpui::Modifiers::default();
        let at = |x, top| gpui::point(px(x), px(top + ROW / 2.0));
        let code = at(if side_by_side { right } else { left } + 110.0, y(9));
        bench.cx.simulate_mouse_move(code, None, none);
        assert_eq!(
            &*hovered.borrow(),
            &[(4, diff.rows[4].old, diff.rows[4].new)]
        );
        bench.cx.simulate_click(code, none);
        assert_eq!(
            &*pressed.borrow(),
            &[(4, diff.rows[4].old, diff.rows[4].new)]
        );

        // Tab はチェック、+、段の入力、次のチェックの順。Shift+Tab では逆に戻る。
        for (key, gutter_target) in [
            ("tab", Some((3, 0.0))),
            ("tab", Some((3, GUTTER_TARGET))),
            ("tab", None),
            ("tab", Some((10, 0.0))),
            ("shift-tab", None),
            ("shift-tab", Some((3, GUTTER_TARGET))),
        ] {
            bench.cx.simulate_keystrokes(key);
            let shot = bench.shoot(draw(height));
            let Some((row, x)) = gutter_target else {
                assert!(
                    bench.cx.update(|window, _| focus.is_focused(window)),
                    "{what} {key} で段に移らない"
                );
                continue;
            };
            let focus_box = Bounds::new(
                gpui::point(list.origin.x + x, y(row)),
                size(GUTTER_TARGET, GUTTER_TARGET),
            );
            assert!(
                shot.quads
                    .iter()
                    .any(|q| q.border == 2.0 && q.bounds == focus_box),
                "{what} {key} の輪郭が {focus_box:?} に無い"
            );
        }
        let activate = |bench: &mut Bench, key| {
            bench.cx.simulate_keystrokes(key);
            bench.cx.simulate_event(gpui::KeyUpEvent {
                keystroke: gpui::Keystroke::parse(key).unwrap(),
            });
        };
        activate(bench, "space");
        bench.cx.simulate_keystrokes("tab tab tab");
        activate(bench, "enter");
        bench
            .cx
            .simulate_click(at(list.origin.x + 1.5 * GUTTER_TARGET, y(11)), none);
        assert_eq!(&*comments.borrow(), &[0, 1, 2]);
        assert_eq!(pressed.borrow().len(), 1, "{what} 溝の + が行を押した");

        // + にフォーカスしたままでも差分を全選択して写せる。
        bench.cx.simulate_keystrokes(all);
        bench.cx.simulate_keystrokes(copy);
        let want = diff
            .rows
            .iter()
            .filter(|r| !side_by_side || r.new.is_some())
            .map(|r| r.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(bench.cx.update(|_, cx| selected(cx)), Some(want.clone()));
        let clipboard = |bench: &mut Bench| {
            bench
                .cx
                .update(|_, cx| cx.read_from_clipboard())
                .and_then(|item| item.text())
        };
        assert_eq!(clipboard(bench), Some(want.clone()));
        let input = block_bounds(1).origin;
        bench.cx.simulate_click(at(input.x + 16.0, input.y), none);
        assert!(bench.cx.update(|window, _| focus.is_focused(window)));
        assert_eq!(activated.get(), 1);
        assert_eq!(pressed.borrow().len(), 1, "{what} 段が行を押した");
        input_keys.borrow_mut().clear();
        bench.cx.update(|_, cx| {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string("段の選択".to_string()))
        });
        bench.cx.simulate_keystrokes(all);
        bench.cx.simulate_keystrokes(copy);
        assert_eq!(&*input_keys.borrow(), &["a", "c"]);
        assert_eq!(clipboard(bench).as_deref(), Some("段の選択"));
        assert_eq!(bench.cx.update(|_, cx| selected(cx)), Some(want.clone()));

        if side_by_side {
            bench
                .cx
                .simulate_click(at(list.origin.x + 12.0, y(5)), none);
            assert!(!bench.cx.update(|window, _| focus.is_focused(window)));
            bench.cx.simulate_keystrokes(copy);
            assert_eq!(clipboard(bench), Some(want.clone()));
            bench.cx.simulate_click(at(input.x + 16.0, input.y), none);
        }
        // 末尾の空きは段のフォーカスを差分へ戻す。空きを押すだけでは選択を変えない。
        bench.shoot(draw(height + ROW));
        bench.cx.simulate_click(at(left + 16.0, y(display)), none);
        assert!(!bench.cx.update(|window, _| focus.is_focused(window)));
        bench.cx.simulate_keystrokes(copy);
        assert_eq!(clipboard(bench), Some(want.clone()));
        assert_eq!(pressed.borrow().len(), 1);
        bench.cx.simulate_click(at(input.x + 16.0, input.y), none);
        assert!(bench.cx.update(|window, _| focus.is_focused(window)));
        bench.cx.simulate_click(at(list.origin.x - 0.5, y(9)), none);
        assert!(!bench.cx.update(|window, _| focus.is_focused(window)));
        bench.cx.simulate_keystrokes(copy);
        assert_eq!(clipboard(bench), Some(want));
        assert_eq!(pressed.borrow().len(), 1);

        let edge = if side_by_side { right } else { left };
        bench
            .cx
            .simulate_mouse_down(at(edge + 3.0, y(3)), gpui::MouseButton::Left, none);
        bench
            .cx
            .simulate_mouse_move(at(input.x + 16.0, input.y), gpui::MouseButton::Left, none);
        assert_eq!(bench.cx.update(|_, cx| selected(cx)), None);
        bench
            .cx
            .simulate_mouse_move(at(end - 10.0, y(8)), gpui::MouseButton::Left, none);
        bench
            .cx
            .simulate_mouse_up(at(end - 10.0, y(8)), gpui::MouseButton::Left, none);
        let want = diff.rows[2..=3]
            .iter()
            .map(|r| r.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(bench.cx.update(|_, cx| selected(cx)), Some(want));

        // 段の途中まで流しても中身の位置は内容座標で決まり、hunk の操作は上端に貼りつく。
        let handle = scroll.0.borrow().base_handle.clone();
        handle.set_offset(gpui::point(px(0.0), px(-5.0 * ROW)));
        painted.borrow_mut().clear();
        let scrolled = bench.shoot(draw(2.0 * ROW));
        assert_eq!(&*painted.borrow(), &[1], "{what} 画面の外の段を描いた");
        assert!(
            scrolled
                .quads
                .iter()
                .any(|q| q.bounds.size == size(16.0, 16.0)
                    && q.bounds.origin == gpui::point(list.origin.x + 4.0, list.origin.y + 4.0)),
            "{what} 段の上でチェックが上端に貼りつかない"
        );
        bench.cx.simulate_event(gpui::ScrollEvent {
            position: at(input.x + 16.0, y(0)),
            delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.0), px(-ROW))),
            ..Default::default()
        });
        bench.shoot(draw(2.0 * ROW));
        assert_eq!(
            f32::from(handle.offset().y),
            -6.0 * ROW,
            "{what} 段の上で流れない"
        );
        handle.set_offset(gpui::point(px(0.0), px(-7.0 * ROW - 3.0)));
        let scrolled = bench.shoot(draw(2.0 * ROW));
        assert!(
            scrolled
                .quads
                .iter()
                .any(|q| q.bounds.size == size(16.0, 16.0)
                    && q.bounds.origin == gpui::point(list.origin.x + 4.0, list.origin.y + 1.0)),
            "{what} 段を含む hunk の下端でチェックが押し上がらない"
        );
        bench.cx.update(|_, cx| scroll_to(cx, 3));
        bench.shoot(draw(2.0 * ROW));
        assert_eq!(
            f32::from(handle.offset().y),
            -8.0 * ROW,
            "{what} 段を挟んだ行へ送れない"
        );

        rows.push(Row {
            name: format!("差分の段 {what} 配置・スクロール・操作"),
            height: ROW,
            l: 0.0,
            r: 0.0,
            t: 0.0,
            b: 0.0,
            problems: Vec::new(),
        });
    }
}

fn diff_block_textarea(bench: &mut Bench) {
    let (view, block, input, next) = bench.cx.update(|_, cx| {
        textarea::init(cx);
        let input = cx.new(|cx| Textarea::new("コメント", cx).min_lines(1).max_lines(1));
        let block = {
            let input = input.clone();
            move |height| Block {
                after: 0,
                id: "textarea".into(),
                height,
                side: BlockSide::Both,
                render: Rc::new({
                    let input = input.clone();
                    move |_, _| input.clone().into_any_element()
                }),
            }
        };
        let view = cx.new(|cx| {
            let mut view = UnifiedDiff::new(samples::short_hunks(), cx);
            view.set_blocks(vec![block(2.0 * ROW)], cx);
            view
        });
        (view, block, input, cx.focus_handle().tab_stop(true))
    });
    let draw = {
        let (view, next) = (view.clone(), next.clone());
        move |_: &mut Window, _: &mut App| {
            div()
                .child(div().w(px(640.0)).h(px(6.0 * ROW)).child(view.clone()))
                .child(
                    div()
                        .id("after-diff")
                        .track_focus(&next)
                        .font(sans(weight::REGULAR))
                        .child("次の操作"),
                )
                .into_any_element()
        }
    };
    let focus = bench.cx.update(|_, cx| input.focus_handle(cx));
    bench.shoot(draw.clone());
    bench
        .cx
        .update(|window, cx| view.focus_handle(cx).focus(window, cx));
    bench.cx.simulate_keystrokes("tab");
    assert!(bench.cx.update(|window, _| focus.is_focused(window)));
    bench.cx.simulate_keystrokes("a");
    assert_eq!(
        bench.cx.update(|_, cx| input.read(cx).text().to_string()),
        "a"
    );

    bench
        .cx
        .update(|_, cx| view.update(cx, |v, cx| v.scroll_to_line(7, cx)));
    bench.shoot(draw.clone());
    bench
        .cx
        .update(|_, cx| view.update(cx, |v, cx| v.set_blocks(vec![block(3.0 * ROW)], cx)));
    let shot = bench.shoot(draw.clone());
    assert!(
        bench
            .cx
            .update(|window, _| focus.is_focused(window) && focus.is_rendered(window))
    );
    assert_eq!(
        shot.quads.iter().filter(|q| q.border == 1.0).count(),
        1,
        "画面の外の入力欄を描いた"
    );
    bench.cx.simulate_keystrokes("b");
    assert_eq!(
        bench.cx.update(|_, cx| input.read(cx).text().to_string()),
        "ab"
    );
    let keys = if cfg!(target_os = "macos") {
        "cmd-a cmd-c"
    } else {
        "ctrl-a ctrl-c"
    };
    bench.cx.simulate_keystrokes(keys);
    assert_eq!(
        bench.cx.update(|_, cx| input.read(cx).selected_range()),
        0..2
    );
    assert_eq!(
        bench
            .cx
            .update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()))
            .as_deref(),
        Some("ab")
    );
    bench.cx.simulate_keystrokes("tab");
    bench.shoot(draw.clone());
    assert!(
        bench.cx.update(|window, _| next.is_focused(window)),
        "溝のない差分の段から Tab で出られない"
    );
    assert!(!bench.cx.update(|window, _| focus.is_rendered(window)));

    bench
        .cx
        .update(|_, cx| view.update(cx, |v, cx| v.scroll_to_line(0, cx)));
    bench.shoot(draw);
    assert_eq!(
        bench.cx.update(|_, cx| input.read(cx).text().to_string()),
        "ab"
    );
}

fn diff_gutter_of(
    bench: &mut Bench,
    rows: &mut Vec<Row>,
    what: &str,
    view: gpui::AnyView,
    bands: &[std::ops::Range<usize>],
) {
    let shot = bench.shoot({
        let view = view.clone();
        move |_, _| {
            div()
                .w(px(640.0))
                .h(px(960.0))
                .child(view.clone())
                .into_any_element()
        }
    });
    let frame = largest(&shot.quads).expect("差分の枠");
    let list = inner(&frame);
    let gutter_left = list.origin.x;
    let checks: Vec<Quad> = shot
        .quads
        .iter()
        .copied()
        .filter(|q| q.bounds.size.width == 16.0 && q.bounds.size.height == 16.0)
        .collect();
    assert_eq!(checks.len(), bands.len(), "チェックの箱の数（{checks:?}）");
    for (h, band) in bands.iter().enumerate() {
        let row_top = list.origin.y + band.start as f32 * ROW;
        let check = checks
            .iter()
            .find(|q| q.bounds.origin.y >= row_top && q.bounds.origin.y < row_top + ROW)
            .unwrap_or_else(|| panic!("hunk {h} のチェックが1行目に無い（{checks:?}）"));
        let b = check.bounds;
        let mut row = Row {
            name: format!("差分の溝 {what} hunk {h} のチェック"),
            height: b.size.height,
            l: b.origin.x - gutter_left,
            r: gutter_left + GUTTER_TARGET - (b.origin.x + b.size.width),
            t: b.origin.y - row_top,
            b: row_top + ROW - (b.origin.y + b.size.height),
            problems: Vec::new(),
        };
        center_rules(&mut row, true, true);
        rows.push(row);

        // 「+」は英字なので、上下は日本語の字面の枠では測らない（左右だけ）。
        let cell_left = gutter_left + GUTTER_TARGET;
        let plus = shot
            .lines
            .iter()
            .find(|l| {
                l.left >= cell_left
                    && l.right <= gutter_left + GUTTER
                    && l.underline > row_top
                    && l.underline < row_top + ROW
            })
            .copied()
            .unwrap_or_else(|| panic!("hunk {h} の「+」がチェックの右に無い（{:?}）", shot.lines));
        let mut row = Row {
            name: format!("差分の溝 {what} hunk {h} の「+」（左右だけ）"),
            height: ROW,
            l: plus.left - cell_left,
            r: gutter_left + GUTTER - plus.right,
            t: 0.0,
            b: 0.0,
            problems: Vec::new(),
        };
        center_rules(&mut row, true, false);
        rows.push(row);
    }
}

/// 1行の hunk と隣り合う hunk（samples::short_hunks）：チェックと「+」の押せる範囲（フォーカスの
/// 輪郭の 24px 四方）は横に並び、自分の hunk の中に収まって、互いに重ならない。流したときも、
/// hunk の中で画面の上端に貼りつき、hunk の下端で押し上がる。
fn gutter_short_hunks(bench: &mut Bench, rows: &mut Vec<Row>) {
    for (what, side_by_side) in [("UnifiedDiff", false), ("SplitDiff", true)] {
        let diff = samples::short_hunks();
        // 流せる行の数（左右は消した行と足した行が並ぶので、1列より少ないことがある）。
        let (view, scroll, bands, count) = bench.cx.update(|_, cx| {
            if side_by_side {
                let view = cx.new(|cx| {
                    let mut v = SplitDiff::new(diff.clone(), cx);
                    v.show_hunks(true, cx);
                    v.set_comment_label("コメントを書く", cx);
                    v
                });
                let v = view.read(cx);
                let scroll = v.scroll.clone();
                let bands: Vec<_> = (0..v.diff().hunks.len()).map(|h| v.band(h)).collect();
                let count = v.row_count();
                (gpui::AnyView::from(view), scroll, bands, count)
            } else {
                let view = cx.new(|cx| {
                    let mut v = UnifiedDiff::new(diff.clone(), cx);
                    v.show_hunks(true, cx);
                    v.set_comment_label("コメントを書く", cx);
                    v
                });
                let scroll = view.read(cx).scroll.clone();
                let bands: Vec<_> = diff.hunks.iter().map(|h| h.rows.clone()).collect();
                (gpui::AnyView::from(view), scroll, bands, diff.rows.len())
            }
        });
        let draw = |height: f32| {
            let view = view.clone();
            move |_: &mut Window, _: &mut App| {
                div()
                    .w(px(640.0))
                    .h(px(height + 2.0))
                    .child(view.clone())
                    .into_any_element()
            }
        };

        // 全部の行が見える高さで、Tab の順にフォーカスを回し、輪郭の四角を集める。
        let all = diff.rows.len() as f32 * ROW;
        bench.shoot(draw(all));
        bench.cx.simulate_keystrokes("tab");
        let mut targets: Vec<Bounds<f32>> = Vec::new();
        let mut list = Bounds::default();
        for _ in 0..2 * bands.len() + 1 {
            bench.cx.update(|window, cx| window.focus_next(cx));
            let shot = bench.shoot(draw(all));
            list = inner(&largest(&shot.quads).expect("差分の枠"));
            for q in &shot.quads {
                if q.border == 2.0
                    && q.bounds.size == size(GUTTER_TARGET, GUTTER_TARGET)
                    && !targets.contains(&q.bounds)
                {
                    targets.push(q.bounds);
                }
            }
        }
        let mut problems = Vec::new();
        if targets.len() != 2 * bands.len() {
            problems.push(format!(
                "フォーカスの回る操作が {} 個（{} 個のはず）：{targets:?}",
                targets.len(),
                2 * bands.len()
            ));
        }
        for (i, target) in targets.iter().enumerate() {
            // Tab の順は、hunk ごとにチェック、「+」。
            let (h, side) = (i / 2, i % 2);
            let Some(band) = bands.get(h) else { break };
            let top = list.origin.y + band.start as f32 * ROW;
            let bottom = list.origin.y + band.end as f32 * ROW;
            if target.origin.y < top || target.origin.y + target.size.height > bottom {
                problems.push(format!(
                    "hunk {h} の操作 {target:?} が hunk（{top}〜{bottom}px）の外に出る"
                ));
            }
            let want = gpui::point(list.origin.x + side as f32 * GUTTER_TARGET, top);
            if target.origin != want {
                problems.push(format!(
                    "hunk {h} の{}が {:?}（1行目に横に並べると {want:?}）",
                    ["チェック", "「+」"][side],
                    target.origin
                ));
            }
            for other in &targets[..i] {
                if target.intersects(other) {
                    problems.push(format!("操作が重なる：{other:?} と {target:?}"));
                }
            }
        }
        rows.push(Row {
            name: format!("溝 {what} 1行・隣り合う hunk の操作"),
            height: GUTTER_TARGET,
            l: 0.0,
            r: 0.0,
            t: 0.0,
            b: 0.0,
            problems,
        });

        // 2 行の高さで 6px ずつ末尾まで流し（3行の hunk も下端で押し上がって出ていく）、
        // チェックの箱（まわり 4px までが押せる範囲）の位置を見る。
        let viewport = 2.0 * ROW;
        let max = count as f32 * ROW - viewport;
        let mut problems = Vec::new();
        let mut offset = 0.0;
        while offset <= max {
            bench.shoot(draw(viewport));
            let handle = scroll.0.borrow().base_handle.clone();
            handle.set_offset(gpui::point(px(0.0), px(-offset)));
            let shot = bench.shoot(draw(viewport));
            assert_eq!(f32::from(handle.offset().y), -offset, "{what} が流れない");
            let list = inner(&largest(&shot.quads).expect("差分の枠"));
            let boxes: Vec<Bounds<f32>> = shot
                .quads
                .iter()
                .filter(|q| q.bounds.size == size(16.0, 16.0))
                .map(|q| q.bounds)
                .collect();
            let mut seen = 0;
            for (h, band) in bands.iter().enumerate() {
                let top = band.start as f32 * ROW;
                let bottom = band.end as f32 * ROW;
                // 上端に貼りつき、下端から1行より下へは行かない。
                let y = top.max(offset).min(bottom - GUTTER_TARGET);
                let screen = list.origin.y + y - offset;
                // 画面に少しも出ない箱は描かれない。
                if screen + 20.0 <= list.origin.y || screen + 4.0 >= list.origin.y + viewport {
                    continue;
                }
                seen += 1;
                let want = gpui::point(list.origin.x + 4.0, screen + 4.0);
                if !boxes.iter().any(|b| b.origin == want) {
                    problems.push(format!(
                        "{offset}px 流すと hunk {h} のチェックが {want:?} に無い（{boxes:?}）"
                    ));
                }
            }
            if boxes.len() != seen {
                problems.push(format!(
                    "{offset}px 流すとチェックの箱が {} 個（見えるのは {seen} 個）：{boxes:?}",
                    boxes.len()
                ));
            }
            offset += 6.0;
        }
        problems.truncate(3);
        rows.push(Row {
            name: format!("溝 {what} 流して貼りつく"),
            height: GUTTER_TARGET,
            l: 0.0,
            r: 0.0,
            t: 0.0,
            b: 0.0,
            problems,
        });
    }
}

/// 見出し（DESIGN.md「余白と配置」2・4 と、字間 `--lv-tracking-heading`）：字は字間の分だけ広く、
/// 行の箱は 4px の格子で、字面の枠は行の箱の中央。狭い幅では字間を足した幅で折り返す。
fn headings(bench: &mut Bench, rows: &mut Vec<Row>) {
    const LABEL: &str = "差分を全文で読む";
    let chars = LABEL.chars().count() as f32;
    for size in [
        HeadingSize::Minor,
        HeadingSize::Subsection,
        HeadingSize::Section,
        HeadingSize::Title,
    ] {
        let px_size = size.px();
        let lh = line::tight(px_size);
        let spacing = tokens::line::TRACKING_HEADING * px_size;
        let (descent, plain) = bench.shape(LABEL, &sans_palt(weight::BOLD), px_size);
        for (wrap, name) in [(None, "1行"), (Some(5.5 * px_size), "折り返し")] {
            let shot = bench.shoot(move |_, _| {
                // 行の箱が見えるように、試験の側で地を敷く（幅を決めるときはその幅で）。
                div()
                    .bg(gpui::white())
                    .when_some(wrap, |el, w| el.w(px(w)))
                    .child(Heading::new(LABEL).size(size))
                    .into_any_element()
            });
            let frame = largest(&shot.quads).expect("見出しの箱");
            let b = frame.bounds;
            let mut problems = Vec::new();
            let lines = &shot.lines;
            if b.size.height != lh * lines.len() as f32 {
                problems.push(format!(
                    "高さ {}px が行の高さ {lh}px × {} 行でない",
                    b.size.height,
                    lines.len()
                ));
            }
            let drawn: f32 = lines.iter().map(|l| l.right - l.left).sum();
            let expected = plain + chars * spacing;
            if (drawn - expected).abs() > 0.5 {
                problems.push(format!(
                    "字の幅 {drawn:.2}px が、字間 {spacing:.2}px を足した幅 {expected:.2}px でない"
                ));
            }
            if wrap.is_some() && lines.len() < 2 {
                problems.push("折り返していない".into());
            }
            for l in lines {
                if l.right > b.origin.x + b.size.width + TOL_X {
                    problems.push(format!(
                        "行が箱の右を {:.2}px 越える",
                        l.right - b.origin.x - b.size.width
                    ));
                }
            }
            // 1行目の字面の枠と、1行目の行の箱。
            let first = lines.first().copied().expect("見出しの字");
            let (top, bottom) = face(&first, descent, px_size);
            let mut row = Row {
                name: format!("Heading {size:?} {name}"),
                height: b.size.height,
                l: first.left - b.origin.x,
                r: 0.0,
                t: top - b.origin.y,
                b: b.origin.y + lh - bottom,
                problems,
            };
            center_rules(&mut row, false, true);
            rows.push(row);
        }
    }
}

/// Checkbox（DESIGN.md「余白と配置」5）：20px の箱は、ラベルの1行目の字面の枠の上下の中央に置く。
/// 箱とラベルの間は 8px。ラベルが2行に折り返しても、箱は1行目に付く。
fn checkboxes(bench: &mut Bench, rows: &mut Vec<Row>) {
    const LONG: &str = "見た hunk を隠して、まだ見ていない hunk だけを並べる";
    for (name, label, checked, disabled, wrap) in [
        ("切", "見た hunk を隠す", false, false, None),
        ("入", "PR 外も開く", true, false, None),
        ("押せない", "下書きを残す", false, true, None),
        ("折り返し", LONG, false, false, Some(160.0)),
    ] {
        let shot = bench.shoot(move |_, _| {
            div()
                .when_some(wrap, |el, w| el.w(px(w)))
                .child(
                    Checkbox::new("c", label)
                        .checked(checked)
                        .disabled(disabled),
                )
                .into_any_element()
        });
        let font = sans(weight::REGULAR);
        let (descent, _) = bench.shape("見", &font, text::MD);
        let b = shot
            .quads
            .iter()
            .copied()
            .find(|q| q.bounds.size.width == checkbox::BOX && q.bounds.size.height == checkbox::BOX)
            .unwrap_or_else(|| panic!("Checkbox {name}：20px の箱が無い（{:?}）", shot.quads))
            .bounds;
        let first = shot
            .lines
            .iter()
            .copied()
            .min_by(|a, b| a.underline.total_cmp(&b.underline))
            .expect("ラベルの字");
        let (top, bottom) = face(&first, descent, text::MD);
        let mut problems = Vec::new();
        let gap = first.left - (b.origin.x + b.size.width);
        if (gap - tokens::space::S2).abs() > TOL_X {
            problems.push(format!("箱とラベルの間 {gap:.2}px が 8px でない"));
        }
        // 英字と和字は別の下線になるので、行の数はベースラインの数で数える。
        let mut baselines: Vec<f32> = shot.lines.iter().map(|l| l.underline).collect();
        baselines.sort_by(f32::total_cmp);
        baselines.dedup_by(|a, b| (*a - *b).abs() < 0.5);
        if wrap.is_some() && baselines.len() < 2 {
            problems.push("ラベルが折り返していない".into());
        }
        let mut row = Row {
            name: format!("Checkbox {name}"),
            height: b.size.height,
            l: 0.0,
            r: 0.0,
            t: top - b.origin.y,
            b: b.origin.y + b.size.height - bottom,
            problems,
        };
        center_rules(&mut row, false, true);
        rows.push(row);
    }
}

/// GutterCheckbox（L10）：16px の箱は、24×24 の押せる範囲の上下左右の中央。
fn gutter_checkboxes(bench: &mut Bench, rows: &mut Vec<Row>) {
    for (name, checked) in [("切", false), ("入", true)] {
        let shot = bench.shoot(move |_, _| {
            // 押せる範囲が見えるように、試験の側で地を敷く。
            div()
                .bg(gpui::white())
                .child(GutterCheckbox::new("g", "12〜14 行の hunk").checked(checked))
                .into_any_element()
        });
        let target = shot
            .quads
            .iter()
            .copied()
            .find(|q| {
                q.bounds.size.width == checkbox::GUTTER_TARGET
                    && q.bounds.size.height == checkbox::GUTTER_TARGET
            })
            .unwrap_or_else(|| {
                panic!(
                    "GutterCheckbox {name}：24px の押せる範囲が無い（{:?}）",
                    shot.quads
                )
            })
            .bounds;
        let b = shot
            .quads
            .iter()
            .copied()
            .find(|q| {
                q.bounds.size.width == checkbox::GUTTER_BOX
                    && q.bounds.size.height == checkbox::GUTTER_BOX
            })
            .unwrap_or_else(|| panic!("GutterCheckbox {name}：16px の箱が無い（{:?}）", shot.quads))
            .bounds;
        let problems = Vec::new();
        let mut row = Row {
            name: format!("GutterCheckbox {name}"),
            height: target.size.height,
            l: b.origin.x - target.origin.x,
            r: target.origin.x + target.size.width - (b.origin.x + b.size.width),
            t: b.origin.y - target.origin.y,
            b: target.origin.y + target.size.height - (b.origin.y + b.size.height),
            problems,
        };
        center_rules(&mut row, true, true);
        rows.push(row);
    }
}

/// Kbd：高さ 20px、幅は 20px 以上、左右は 4px。字は英字なので左右の中央だけを見る。
fn kbds(bench: &mut Bench, rows: &mut Vec<Row>) {
    for key in ["j", "Esc", "Space"] {
        let mut row = measure_label(
            bench,
            format!("Kbd「{key}」（左右だけ）"),
            key,
            mono(weight::REGULAR),
            text::MONO_MIN,
            largest,
            move |_, _| Kbd::new(key).into_any_element(),
        );
        if row.height != kbd::HEIGHT {
            row.problems
                .push(format!("高さ {}px が 20px でない", row.height));
        }
        // 1文字は min-width で 20px の中央、長い語は左右 4px（枠の内側から）。
        if key.len() > 1 && (row.l - tokens::space::S1).abs() > TOL_X {
            row.problems
                .push(format!("左の余白 {:.2}px が 4px でない", row.l));
        }
        center_rules(&mut row, true, false);
        rows.push(row);
    }
}

/// CodeView：行は 24px、行番号は溝の右から 12px 手前で右に寄せ、コードは溝のすぐ右から。
/// 字面の枠（日本語の行で測る）は行の上下の中央。
fn code_view(bench: &mut Bench, rows: &mut Vec<Row>) {
    const SOURCE: &str = "const a = 1;\n// 日本語の注釈\nreturn a;\n\tb;\n";
    let view = bench.cx.new(|cx| CodeView::new(SOURCE, None, cx));
    let shot = bench.shoot({
        let view = view.clone();
        move |_, _| {
            div()
                .w(px(480.0))
                .h(px(200.0))
                .child(view.clone())
                .into_any_element()
        }
    });
    let frame = largest(&shot.quads).expect("CodeView の枠");
    let list = inner(&frame);
    let gutter = code_view::gutter_width(5);
    let font = mono(weight::REGULAR);
    let (descent, _) = bench.shape("日本語", &font, text::MONO_MIN);
    for (i, label) in ["1", "2", "3"].into_iter().enumerate() {
        let top = list.origin.y + i as f32 * code_view::ROW;
        let in_row: Vec<Line> = shot
            .lines
            .iter()
            .copied()
            .filter(|l| l.underline > top && l.underline < top + code_view::ROW)
            .collect();
        let number = in_row
            .iter()
            .copied()
            .filter(|l| l.right <= list.origin.x + gutter)
            .max_by(|a, b| a.right.total_cmp(&b.right))
            .unwrap_or_else(|| panic!("{label} 行目の行番号（{in_row:?}）"));
        let code = in_row
            .iter()
            .copied()
            .filter(|l| l.left >= list.origin.x + gutter - 0.5)
            .min_by(|a, b| a.left.total_cmp(&b.left))
            .unwrap_or_else(|| panic!("{label} 行目のコード（{in_row:?}）"));
        let mut problems = Vec::new();
        let gap = list.origin.x + gutter - number.right;
        // GPUI は字の箱を整数の px に切り上げ、字はその左に寄るので、右に寄せた数字の右は
        // 最大 1px 広くなる（docs/gpui-foundation.md 3節の「見つかったこと」）。
        if !(-TOL_X..=1.0).contains(&(gap - 12.0)) {
            problems.push(format!("行番号の右の余白 {gap:.2}px が 12px でない"));
        }
        if (code.left - (list.origin.x + gutter)).abs() > TOL_X {
            problems.push(format!(
                "コードの左端 {:.2}px が溝の右端からずれている",
                code.left - list.origin.x - gutter
            ));
        }
        let (t, b) = face(&code, descent, text::MONO_MIN);
        let mut row = Row {
            name: format!("CodeView {label} 行目（行番号の右 {gap:.2}px）"),
            height: code_view::ROW,
            l: 0.0,
            r: 0.0,
            t: t - top,
            b: top + code_view::ROW - b,
            problems,
        };
        // 字面の枠で上下を測るのは、日本語のある2行目だけ。
        center_rules(&mut row, false, i == 1);
        rows.push(row);
    }

    // 操作：1行目の「a」を押して3行目の「return」の後ろまで引き、⌘C（Ctrl+C）で写す。
    let pressed: Rc<RefCell<Vec<code_view::CodeViewEvent>>> = Rc::default();
    bench.cx.update(|_, cx| {
        let pressed = pressed.clone();
        cx.subscribe(&view, move |_, event, _| {
            pressed.borrow_mut().push(event.clone())
        })
        .detach();
    });
    let cell = text::MONO_MIN / 2.0;
    let at = |line: usize, column: usize| {
        gpui::point(
            px(list.origin.x + gutter + column as f32 * cell + 1.0),
            px(list.origin.y + (line as f32 + 0.5) * code_view::ROW),
        )
    };
    let none = gpui::Modifiers::default();
    bench
        .cx
        .simulate_mouse_down(at(0, 6), gpui::MouseButton::Left, none);
    bench
        .cx
        .simulate_mouse_move(at(1, 2), gpui::MouseButton::Left, none);
    bench
        .cx
        .simulate_mouse_move(at(2, 6), gpui::MouseButton::Left, none);
    bench
        .cx
        .simulate_mouse_up(at(2, 6), gpui::MouseButton::Left, none);
    bench.cx.update(|_, cx| code_view::init(cx));
    bench.cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-c"
    } else {
        "ctrl-c"
    });
    let copied = bench
        .cx
        .update(|_, cx| cx.read_from_clipboard())
        .and_then(|item| item.text());
    let mut problems = Vec::new();
    let expected = "a = 1;\n// 日本語の注釈\nreturn";
    if copied.as_deref() != Some(expected) {
        problems.push(format!("写した文字が {copied:?}（{expected:?} のはず）"));
    }
    let first = pressed.borrow().first().cloned();
    if !matches!(
        first,
        Some(code_view::CodeViewEvent::Pressed { position, .. })
            if position == lievre_gpui::core::code::Position::new(0, 6)
    ) {
        problems.push(format!(
            "押した位置のイベントが {first:?}（1行目の 6 バイト目のはず）"
        ));
    }
    // タブは4字の空白に描き、押した位置はもとのバイトで返す（4行目の「b」は 1 バイト目）。
    bench
        .cx
        .simulate_mouse_down(at(3, 4), gpui::MouseButton::Left, none);
    bench
        .cx
        .simulate_mouse_up(at(3, 4), gpui::MouseButton::Left, none);
    let last = pressed.borrow().last().cloned();
    if !matches!(
        last,
        Some(code_view::CodeViewEvent::Pressed { position, .. })
            if position == lievre_gpui::core::code::Position::new(3, 1)
    ) {
        problems.push(format!(
            "タブの後ろを押した位置が {last:?}（4行目の 1 バイト目のはず）"
        ));
    }
    rows.push(Row {
        name: "CodeView 押して選んで写す".into(),
        height: 0.0,
        l: 0.0,
        r: 0.0,
        t: 0.0,
        b: 0.0,
        problems,
    });

    use code_view::CodeViewEvent::{HoverEnded, Hovered};
    pressed.borrow_mut().clear();
    let p = at(3, 4);
    let same = gpui::point(p.x + px(1.0), p.y);
    let gutter_point = gpui::point(px(list.origin.x + 2.0), p.y);
    bench.cx.simulate_mouse_move(p, None, none);
    bench.cx.simulate_mouse_move(same, None, none);
    bench.cx.simulate_mouse_move(gutter_point, None, none);
    bench.cx.simulate_mouse_move(p, None, none);
    bench.cx.simulate_event(gpui::ScrollEvent {
        position: p,
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.0), px(-24.0))),
        ..Default::default()
    });
    bench
        .cx
        .simulate_mouse_move(p, gpui::MouseButton::Left, none);
    bench.cx.simulate_mouse_move(p, None, none);
    bench.cx.simulate_event(gpui::MouseExitEvent {
        position: p,
        pressed_button: None,
        modifiers: none,
    });
    let over_b = Hovered {
        position: Position::new(3, 1),
        point: p,
    };
    let expected = [
        over_b.clone(),
        HoverEnded,
        over_b.clone(),
        HoverEnded,
        over_b,
        HoverEnded,
    ];
    let got = pressed.borrow();
    rows.push(Row {
        name: "CodeView 文字・欄・スクロール・窓の外の hover".into(),
        height: code_view::ROW,
        l: 0.0,
        r: 0.0,
        t: 0.0,
        b: 0.0,
        problems: if got.as_slice() == expected {
            Vec::new()
        } else {
            vec![format!("hover の知らせが {got:?}（{expected:?} のはず）")]
        },
    });
}

/// UnifiedDiff：行は 24px、古い・新しいの行番号はどちらも欄の右から 12px 手前で右に寄せ、
/// コードは印の欄のすぐ右から。日本語の行の字面の枠は行の上下の中央。hunk の溝を出すと、
/// チェックは溝の左右と hunk の1行目の上下の中央で、コードは溝の分だけ右へ。
fn unified_diff(bench: &mut Bench, rows: &mut Vec<Row>) {
    let base = "const a = 1;\n// 日本語の注釈\nreturn a;\nend;\n";
    let head = "const a = 2;\n// 日本語の注釈\nreturn a;\n\tb;\nend;\n";
    let diff = lievre_gpui::core::diff::diff(base, head, 3);
    for hunks in [false, true] {
        let view = bench.cx.new(|cx| {
            let mut v = UnifiedDiff::new(diff.clone(), cx);
            v.show_hunks(hunks, cx);
            v
        });
        let shot = bench.shoot({
            let view = view.clone();
            move |_, _| {
                div()
                    .w(px(520.0))
                    .h(px(240.0))
                    .child(view.clone())
                    .into_any_element()
            }
        });
        let frame = largest(&shot.quads).expect("UnifiedDiff の枠");
        let list = inner(&frame);
        let lead = if hunks { GUTTER } else { 0.0 };
        let number = unified::number_width(3);
        let old_right = list.origin.x + lead + code_view::NUMBER_GAP + number;
        let new_right = old_right + number;
        let code_left = list.origin.x + unified::code_left(3, hunks);
        let font = mono(weight::REGULAR);
        let (descent, _) = bench.shape("日本語", &font, text::MONO_MIN);
        // 行：消した 1、足した 1、文脈 2（日本語）、文脈 3、足した 4（タブ）、文脈 5。
        let what = if hunks { "溝あり" } else { "溝なし" };
        for (i, (label, old, new)) in [
            ("消した行", true, false),
            ("足した行", false, true),
            ("文脈の行", true, true),
        ]
        .into_iter()
        .enumerate()
        {
            let top = list.origin.y + i as f32 * ROW;
            let in_row: Vec<Line> = shot
                .lines
                .iter()
                .copied()
                .filter(|l| l.underline > top && l.underline < top + ROW)
                .collect();
            let mut problems = Vec::new();
            for (right, present, side) in [(old_right, old, "古い"), (new_right, new, "新しい")]
            {
                let found = in_row
                    .iter()
                    .copied()
                    .filter(|l| l.right <= right + 1.0 && l.left >= right - number)
                    .max_by(|a, b| a.right.total_cmp(&b.right));
                match (found, present) {
                    (Some(n), true) => {
                        let gap = right - n.right;
                        // 右に寄せた数字の右は、字の箱の切り上げで最大 1px 広くなる（CodeView と同じ）。
                        if !(-TOL_X..=1.0).contains(&(gap - code_view::NUMBER_GAP)) {
                            problems
                                .push(format!("{side}行番号の右の余白 {gap:.2}px が 12px でない"));
                        }
                    }
                    (None, true) => problems.push(format!("{side}行番号が無い（{in_row:?}）")),
                    (Some(n), false) => {
                        problems.push(format!("{side}行番号があるはずのない行にある（{n:?}）"))
                    }
                    (None, false) => {}
                }
            }
            let code = in_row
                .iter()
                .copied()
                .filter(|l| l.left >= code_left - 0.5)
                .min_by(|a, b| a.left.total_cmp(&b.left))
                .unwrap_or_else(|| panic!("{label} のコード（{in_row:?}）"));
            if (code.left - code_left).abs() > TOL_X {
                problems.push(format!(
                    "コードの左端が印の欄の右端から {:.2}px ずれている",
                    code.left - code_left
                ));
            }
            let (t, b) = face(&code, descent, text::MONO_MIN);
            let mut row = Row {
                name: format!("UnifiedDiff {what} {label}"),
                height: ROW,
                l: 0.0,
                r: 0.0,
                t: t - top,
                b: top + ROW - b,
                problems,
            };
            center_rules(&mut row, false, i == 2);
            rows.push(row);
        }
        if hunks {
            let check = shot
                .quads
                .iter()
                .copied()
                .find(|q| q.bounds.size.width == 16.0 && q.bounds.size.height == 16.0)
                .expect("hunk のチェックの箱");
            let b = check.bounds;
            let row_top = list.origin.y;
            let mut row = Row {
                name: "UnifiedDiff 溝あり hunk のチェック".into(),
                height: b.size.height,
                l: b.origin.x - list.origin.x,
                r: list.origin.x + GUTTER_TARGET - (b.origin.x + b.size.width),
                t: b.origin.y - row_top,
                b: row_top + ROW - (b.origin.y + b.size.height),
                problems: Vec::new(),
            };
            center_rules(&mut row, true, true);
            rows.push(row);

            // チェックを押すと Viewed だけが出て、下の行には届かない（選択も残る）。
            let events: Rc<RefCell<Vec<UnifiedDiffEvent>>> = Rc::default();
            bench.cx.update(|_, cx| {
                let events = events.clone();
                cx.subscribe(&view, move |_, event, _| {
                    events.borrow_mut().push(event.clone())
                })
                .detach();
                view.update(cx, |v, cx| {
                    v.select(
                        Some(lievre_gpui::core::code::Selection {
                            anchor: lievre_gpui::core::code::Position::new(2, 0),
                            head: lievre_gpui::core::code::Position::new(3, 2),
                        }),
                        cx,
                    )
                });
            });
            let center = gpui::point(
                px(b.origin.x + b.size.width / 2.0),
                px(b.origin.y + b.size.height / 2.0),
            );
            bench.cx.simulate_click(center, gpui::Modifiers::default());
            let got = events.borrow().clone();
            let selection = bench.cx.update(|_, cx| view.read(cx).selection());
            let mut problems = Vec::new();
            if got
                != [UnifiedDiffEvent::Viewed {
                    hunk: 0,
                    viewed: true,
                }]
            {
                problems.push(format!(
                    "チェックを押して出たイベントが {got:?}（Viewed だけのはず）"
                ));
            }
            if selection.is_none_or(|s| s.is_empty()) {
                problems.push(format!("チェックを押したら選択が消えた（{selection:?}）"));
            }
            // 行から引いて箱の上で離し、そのあと箱の上で押して行へ動かしても、選択は動かない。
            let none = gpui::Modifiers::default();
            let row_at = gpui::point(px(b.origin.x + 200.0), px(b.origin.y + 3.5 * ROW));
            bench
                .cx
                .simulate_mouse_down(row_at, gpui::MouseButton::Left, none);
            bench
                .cx
                .simulate_mouse_move(center, gpui::MouseButton::Left, none);
            bench
                .cx
                .simulate_mouse_up(center, gpui::MouseButton::Left, none);
            let selection = bench.cx.update(|_, cx| view.read(cx).selection());
            bench.cx.simulate_mouse_down(
                center,
                gpui::MouseButton::Left,
                gpui::Modifiers::default(),
            );
            bench.cx.simulate_mouse_move(
                gpui::point(px(b.origin.x + 200.0), px(b.origin.y + 2.5 * ROW)),
                gpui::MouseButton::Left,
                gpui::Modifiers::default(),
            );
            bench.cx.simulate_mouse_up(
                gpui::point(px(b.origin.x + 200.0), px(b.origin.y + 2.5 * ROW)),
                gpui::MouseButton::Left,
                gpui::Modifiers::default(),
            );
            let after = bench.cx.update(|_, cx| view.read(cx).selection());
            if after != selection {
                problems.push(format!(
                    "箱の上で押して行へ引いたら選択が {selection:?} から {after:?} に動いた"
                ));
            }
            rows.push(Row {
                name: "UnifiedDiff 溝あり チェックを押す".into(),
                height: 0.0,
                l: 0.0,
                r: 0.0,
                t: 0.0,
                b: 0.0,
                problems,
            });
            continue;
        }

        // 操作：足した行の「2」を押して、日本語の行の「注」の後ろまで引き、写す。
        let pressed: Rc<RefCell<Vec<UnifiedDiffEvent>>> = Rc::default();
        bench.cx.update(|_, cx| {
            let pressed = pressed.clone();
            cx.subscribe(&view, move |_, event, _| {
                pressed.borrow_mut().push(event.clone())
            })
            .detach();
        });
        let cell = code_view::CELL;
        let at = |row: usize, cells: usize| {
            gpui::point(
                px(code_left + cells as f32 * cell + 1.0),
                px(list.origin.y + (row as f32 + 0.5) * ROW),
            )
        };
        let none = gpui::Modifiers::default();
        bench
            .cx
            .simulate_mouse_down(at(1, 10), gpui::MouseButton::Left, none);
        bench
            .cx
            .simulate_mouse_move(at(2, 13), gpui::MouseButton::Left, none);
        bench
            .cx
            .simulate_mouse_up(at(2, 13), gpui::MouseButton::Left, none);
        bench.cx.update(|_, cx| code_view::init(cx));
        bench.cx.simulate_keystrokes(if cfg!(target_os = "macos") {
            "cmd-c"
        } else {
            "ctrl-c"
        });
        let copied = bench
            .cx
            .update(|_, cx| cx.read_from_clipboard())
            .and_then(|item| item.text());
        let mut problems = Vec::new();
        let expected = "2;\n// 日本語の注";
        if copied.as_deref() != Some(expected) {
            problems.push(format!("写した文字が {copied:?}（{expected:?} のはず）"));
        }
        let first = pressed.borrow().first().cloned();
        if !matches!(
            first,
            Some(UnifiedDiffEvent::Pressed { position, old: None, new: Some(1), .. })
                if position == lievre_gpui::core::code::Position::new(1, 10)
        ) {
            problems.push(format!(
                "押した位置のイベントが {first:?}（2行目・10 バイト目・head の 1 行のはず）"
            ));
        }
        // タブは4字の空白に描き、押した位置はもとのバイトで返す（「\tb;」の「b」は 1 バイト目）。
        bench
            .cx
            .simulate_mouse_down(at(4, 4), gpui::MouseButton::Left, none);
        bench
            .cx
            .simulate_mouse_up(at(4, 4), gpui::MouseButton::Left, none);
        let last = pressed.borrow().last().cloned();
        if !matches!(
            last,
            Some(UnifiedDiffEvent::Pressed { position, old: None, new: Some(4), .. })
                if position == lievre_gpui::core::code::Position::new(4, 1)
        ) {
            problems.push(format!(
                "タブの後ろを押した位置が {last:?}（5行目の 1 バイト目・head の 4 行のはず）"
            ));
        }
        rows.push(Row {
            name: "UnifiedDiff 押して選んで写す".into(),
            height: 0.0,
            l: 0.0,
            r: 0.0,
            t: 0.0,
            b: 0.0,
            problems,
        });
    }
}

/// SplitDiff：1行に左（base）と右（head）の欄が半分ずつ並び、どちらも行番号は欄の右から 12px
/// 手前で右に寄せ、コードは印の欄のすぐ右から。片側に無い行は、番号も字も無い空の欄
/// （`diff-filler`）。溝は左の欄の左に1本。押すとその欄と行を知らせ、選んで写すと、その欄の
/// ファイルの行だけになる（空の欄は飛ばす）。
fn split_diff(bench: &mut Bench, rows: &mut Vec<Row>) {
    // 描く行：0 = 直した行（消した | 足した）、1 = 左は空 | 足した 2 行目、2 = 左は空 | 足した
    // タブの行、3 = 文脈、4 = 消した | 空、5 = 文脈。
    let base = "const a = 1;\n// 日本語の注釈\ngone();\nend;\n";
    let head = "const a = 2;\nadded();\n\tmore();\n// 日本語の注釈\nend;\n";
    let diff = lievre_gpui::core::diff::diff(base, head, 3);
    let filler = hsla(SCHEMES[0].paper.diff_filler);
    for hunks in [false, true] {
        let what = if hunks { "溝あり" } else { "溝なし" };
        let view = bench.cx.new(|cx| {
            let mut v = SplitDiff::new(diff.clone(), cx);
            v.show_hunks(hunks, cx);
            v
        });
        let draw = {
            let view = view.clone();
            move |_: &mut Window, _: &mut App| {
                div()
                    .w(px(721.0))
                    .h(px(240.0))
                    .child(view.clone())
                    .into_any_element()
            }
        };
        let shot = bench.shoot(draw.clone());
        let frame = largest(&shot.quads).expect("SplitDiff の枠");
        let list = inner(&frame);
        let x = |side| list.origin.x + split::column_left(list.size.width, hunks, side);
        let width = (list.size.width - if hunks { GUTTER } else { 0.0 } - split::DIVIDER) / 2.0;
        let number = unified::number_width(3);
        let code_x = |side| x(side) + split::code_left(3);
        let font = mono(weight::REGULAR);
        let (descent, _) = bench.shape("日本語", &font, text::MONO_MIN);
        let count = bench.cx.update(|_, cx| view.read(cx).row_count());
        assert_eq!(count, 6, "左右の行の数");
        for (i, label, numbers) in [
            (0, "直した行", [true, true]),
            (1, "足した行と空の欄", [false, true]),
            (3, "文脈の行", [true, true]),
            (4, "消した行と空の欄", [true, false]),
        ] {
            let top = list.origin.y + i as f32 * ROW;
            let in_row: Vec<Line> = shot
                .lines
                .iter()
                .copied()
                .filter(|l| l.underline > top && l.underline < top + ROW)
                .collect();
            for (side, present) in Side::BOTH.into_iter().zip(numbers) {
                let name = match side {
                    Side::Left => "左",
                    Side::Right => "右",
                };
                let in_cell: Vec<Line> = in_row
                    .iter()
                    .copied()
                    .filter(|l| l.left >= x(side) - 0.5 && l.left < x(side) + width)
                    .collect();
                let mut problems = Vec::new();
                let empty_ground = shot.quads.iter().any(|q| {
                    (q.bounds.origin.x - x(side)).abs() <= 1.0
                        && q.bounds.origin.y == top
                        && (q.bounds.size.width - width).abs() <= 1.0
                        && q.bounds.size.height == ROW
                        && q.color == Some(filler)
                });
                if empty_ground == present {
                    problems.push(format!(
                        "空の欄の地が{}",
                        if present { "ある" } else { "無い" }
                    ));
                }
                if !present {
                    if !in_cell.is_empty() {
                        problems.push(format!("空の欄に字がある（{in_cell:?}）"));
                    }
                    rows.push(Row {
                        name: format!("SplitDiff {what} {label} {name}"),
                        height: ROW,
                        l: 0.0,
                        r: 0.0,
                        t: 0.0,
                        b: 0.0,
                        problems,
                    });
                    continue;
                }
                let right = x(side) + code_view::NUMBER_GAP + number;
                match in_cell
                    .iter()
                    .copied()
                    .filter(|l| l.right <= right + 1.0)
                    .max_by(|a, b| a.right.total_cmp(&b.right))
                {
                    Some(n) => {
                        let gap = right - n.right;
                        if !(-TOL_X..=1.0).contains(&(gap - code_view::NUMBER_GAP)) {
                            problems.push(format!("行番号の右の余白 {gap:.2}px が 12px でない"));
                        }
                    }
                    None => problems.push(format!("行番号が無い（{in_cell:?}）")),
                }
                let code = in_cell
                    .iter()
                    .copied()
                    .filter(|l| l.left >= code_x(side) - 1.0)
                    .min_by(|a, b| a.left.total_cmp(&b.left))
                    .unwrap_or_else(|| panic!("{label} {name} のコード（{in_cell:?}）"));
                // 欄の幅は半端な px になるので、左の端は 1px まで寄る。
                if (code.left - code_x(side)).abs() > 1.0 {
                    problems.push(format!(
                        "コードの左端が印の欄の右端から {:.2}px ずれている",
                        code.left - code_x(side)
                    ));
                }
                let (t, b) = face(&code, descent, text::MONO_MIN);
                let mut row = Row {
                    name: format!("SplitDiff {what} {label} {name}"),
                    height: ROW,
                    l: 0.0,
                    r: 0.0,
                    t: t - top,
                    b: top + ROW - b,
                    problems,
                };
                center_rules(&mut row, false, i == 3);
                rows.push(row);
            }
        }

        // 操作
        let events: Rc<RefCell<Vec<SplitDiffEvent>>> = Rc::default();
        bench.cx.update(|_, cx| {
            let events = events.clone();
            cx.subscribe(&view, move |_, event, _| {
                events.borrow_mut().push(event.clone())
            })
            .detach();
            code_view::init(cx);
        });
        let cell = code_view::CELL;
        let at = |side, row: usize, cells: usize| {
            gpui::point(
                px(code_x(side) + cells as f32 * cell + 1.0),
                px(list.origin.y + (row as f32 + 0.5) * ROW),
            )
        };
        let none = gpui::Modifiers::default();
        let copy = if cfg!(target_os = "macos") {
            "cmd-c"
        } else {
            "ctrl-c"
        };
        let all = if cfg!(target_os = "macos") {
            "cmd-a"
        } else {
            "ctrl-a"
        };
        let mut problems = Vec::new();
        // 引いて写す：(始め, 通る所, 写るはずの字)。行は描く行。
        for (name, path, expected) in [
            (
                "右の欄を下へ",
                vec![(Side::Right, 0, 10), (Side::Right, 2, 6)],
                "2;\nadded();\n\tmo",
            ),
            (
                "左の欄を空の欄をまたいで",
                vec![(Side::Left, 0, 6), (Side::Left, 1, 0), (Side::Left, 3, 2)],
                "a = 1;\n//",
            ),
            (
                "左の欄を引いて空の欄で止める",
                vec![(Side::Left, 0, 6), (Side::Left, 2, 3)],
                "a = 1;",
            ),
            (
                "左の欄から右の欄へはみ出す",
                vec![(Side::Left, 0, 6), (Side::Right, 0, 2)],
                "a = 1;",
            ),
            (
                "右の欄を左の欄へはみ出して上へ",
                vec![(Side::Right, 1, 5), (Side::Left, 0, 3)],
                "const a = 2;\nadded",
            ),
            (
                "空の欄から引き始める",
                vec![(Side::Left, 2, 0), (Side::Left, 3, 2)],
                "\n//",
            ),
        ] {
            bench.shoot(draw.clone());
            bench.cx.update(|_, cx| {
                view.update(cx, |v, cx| v.select(None, cx));
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(String::new()));
            });
            bench.shoot(draw.clone());
            let (side, row, cells) = path[0];
            bench
                .cx
                .simulate_mouse_down(at(side, row, cells), gpui::MouseButton::Left, none);
            for &(side, row, cells) in &path[1..] {
                bench.shoot(draw.clone());
                bench.cx.simulate_mouse_move(
                    // 左の欄から右の欄へはみ出すときは、右の欄の中を指す。
                    at(side, row, cells),
                    gpui::MouseButton::Left,
                    none,
                );
            }
            let &(side, row, cells) = path.last().unwrap();
            bench
                .cx
                .simulate_mouse_up(at(side, row, cells), gpui::MouseButton::Left, none);
            bench.shoot(draw.clone());
            bench.cx.simulate_keystrokes(copy);
            let copied = bench
                .cx
                .update(|_, cx| cx.read_from_clipboard())
                .and_then(|item| item.text());
            if copied.as_deref() != Some(expected) {
                problems.push(format!(
                    "{name}：写した字が {copied:?}（{expected:?} のはず）"
                ));
            }
        }
        // 押した知らせ：欄と、差分の行と、両方の行番号。タブはもとのバイトで返す。
        events.borrow_mut().clear();
        let tab_row = diff.row_of_new(3).unwrap();
        let context = diff.row_of_new(4).unwrap();
        for (point, want) in [
            (
                at(Side::Right, 2, 4),
                Some((Side::Right, Position::new(tab_row, 1), None, Some(3))),
            ),
            (
                at(Side::Left, 3, 0),
                Some((Side::Left, Position::new(context, 0), Some(2), Some(4))),
            ),
            // 空の欄を押しても知らせない。
            (at(Side::Left, 1, 0), None),
        ] {
            bench.shoot(draw.clone());
            bench
                .cx
                .simulate_mouse_down(point, gpui::MouseButton::Left, none);
            bench
                .cx
                .simulate_mouse_up(point, gpui::MouseButton::Left, none);
            let got = events.borrow_mut().pop().and_then(|e| match e {
                SplitDiffEvent::Pressed {
                    side,
                    position,
                    old,
                    new,
                    ..
                } => Some((side, position, old, new)),
                _ => None,
            });
            if got != want {
                problems.push(format!("押した知らせが {got:?}（{want:?} のはず）"));
            }
        }
        // 全部を選ぶ：押した欄（左）のファイルの全部。
        bench.shoot(draw.clone());
        bench
            .cx
            .simulate_click(at(Side::Left, 0, 0), gpui::Modifiers::default());
        bench.shoot(draw.clone());
        bench.cx.simulate_keystrokes(all);
        bench.cx.simulate_keystrokes(copy);
        let copied = bench
            .cx
            .update(|_, cx| cx.read_from_clipboard())
            .and_then(|item| item.text());
        if copied.as_deref() != Some(base.trim_end()) {
            problems.push(format!(
                "全部を選んで写した字が {copied:?}（base の全文のはず）"
            ));
        }
        // 送る：差分の行の番号で、その行を描く行が一番上に。
        if hunks {
            let check = shot
                .quads
                .iter()
                .copied()
                .find(|q| q.bounds.size == size(16.0, 16.0))
                .expect("hunk のチェックの箱");
            let b = check.bounds;
            if b.origin.x + b.size.width > x(Side::Left) {
                problems.push(format!("チェック {b:?} が左の欄の左に無い"));
            }
            bench.shoot(draw.clone());
            events.borrow_mut().clear();
            let selection = bench.cx.update(|_, cx| view.read(cx).selection());
            bench.cx.simulate_click(
                gpui::point(px(b.origin.x + 8.0), px(b.origin.y + 8.0)),
                gpui::Modifiers::default(),
            );
            let got = events.borrow().clone();
            if got
                != [SplitDiffEvent::Viewed {
                    hunk: 0,
                    viewed: true,
                }]
            {
                problems.push(format!(
                    "チェックを押して出たイベントが {got:?}（Viewed だけのはず）"
                ));
            }
            let (after, viewed) = bench.cx.update(|_, cx| {
                let v = view.read(cx);
                (v.selection(), v.viewed().to_vec())
            });
            if after != selection || viewed != [true] {
                problems.push(format!(
                    "チェックを押したあと：選択 {after:?}・見た印 {viewed:?}"
                ));
            }
        }
        rows.push(Row {
            name: format!("SplitDiff {what} 押して選んで写す"),
            height: 0.0,
            l: 0.0,
            r: 0.0,
            t: 0.0,
            b: 0.0,
            problems,
        });
    }
}

/// 見出しは溝の有無にかかわらず差分行の欄とそろい、一覧の高さから1行ぶんだけ使う。
fn split_headers(bench: &mut Bench, rows: &mut Vec<Row>) {
    let diff = lievre_gpui::core::diff::diff("base\n", "head\n", 3);
    let border = hsla(SCHEMES[0].paper.border);
    for hunks in [false, true] {
        let view = bench.cx.new(|cx| {
            let mut view = SplitDiff::new(diff.clone(), cx);
            view.show_hunks(hunks, cx);
            view.set_headers(Some(("base".into(), "head".into())), cx);
            view
        });
        let draw = {
            let view = view.clone();
            move |_: &mut Window, _: &mut App| {
                div()
                    .w(px(721.0))
                    .h(px(240.0))
                    .child(view.clone())
                    .into_any_element()
            }
        };
        let shot = bench.shoot(draw.clone());
        let frame = inner(&largest(&shot.quads).expect("SplitDiff の枠"));
        let list_height = |bench: &mut Bench| {
            bench.cx.update(|_, cx| {
                let scroll = view.read(cx).scroll.0.borrow();
                f32::from(scroll.last_item_size.expect("一覧の寸法").item.height)
            })
        };
        let mut problems = Vec::new();
        let header_top = frame.origin.y;
        let first_row_top = header_top + ROW;
        let left = |side| frame.origin.x + split::column_left(frame.size.width, hunks, side);
        let divider_x = left(Side::Right) - split::DIVIDER;
        for (name, top, height) in [
            ("見出し", header_top, ROW - 1.0),
            ("差分行", first_row_top, ROW),
        ] {
            let aligned = shot.quads.iter().any(|q| {
                q.color == Some(border)
                    && (q.bounds.origin.x - divider_x).abs() <= 0.5
                    && (q.bounds.origin.y - top).abs() <= 0.5
                    && q.bounds.size.width == split::DIVIDER
                    && q.bounds.size.height == height
            });
            if !aligned {
                problems.push(format!("{name}の仕切りが x={divider_x}px に無い"));
            }
        }
        for side in Side::BOTH {
            let label_x = left(side) + tokens::space::S2;
            if !shot.lines.iter().any(|line| {
                (line.left - label_x).abs() <= 0.5
                    && line.underline > header_top
                    && line.underline < first_row_top
            }) {
                problems.push(format!("{side:?} の見出しが x={label_x}px に無い"));
            }
        }
        if (list_height(bench) - (frame.size.height - ROW)).abs() > 0.5 {
            problems.push("見出しの下に一覧が収まっていない".into());
        }
        bench
            .cx
            .update(|_, cx| view.update(cx, |view, cx| view.set_headers(None, cx)));
        bench.shoot(draw);
        if (list_height(bench) - frame.size.height).abs() > 0.5 {
            problems.push("見出しを消したあと一覧が枠いっぱいに戻らない".into());
        }
        let gutter = if hunks { "溝あり" } else { "溝なし" };
        rows.push(Row {
            name: format!("SplitDiff 見出し {gutter}"),
            height: ROW,
            l: 0.0,
            r: 0.0,
            t: 0.0,
            b: 0.0,
            problems,
        });
    }
}

/// 長い差分を左右で流す：溝の箱の上でも流れ、差分の行へ送ると、その行を描く行が一番上に来る。
/// 見た印は、1列で付けたものを渡すと同じになる。
fn split_scroll(bench: &mut Bench, rows: &mut Vec<Row>) {
    let (_, _, diff) = samples::long_diff();
    let target = diff.row_of_old(307 * 3 + 2).unwrap();
    let hunks = diff.hunks.len();
    let (unified, view) = bench.cx.update(|_, cx| {
        let unified = cx.new(|cx| {
            let mut v = UnifiedDiff::new(diff.clone(), cx);
            v.set_viewed(vec![false, true], cx);
            v
        });
        let viewed = unified.read(cx).viewed().to_vec();
        let view = cx.new(|cx| {
            let mut v = SplitDiff::new(diff.clone(), cx);
            v.show_hunks(true, cx);
            v.set_viewed(viewed, cx);
            v
        });
        (unified, view)
    });
    let draw = {
        let view = view.clone();
        move |_: &mut Window, _: &mut App| {
            div()
                .w(px(720.0))
                .h(px(240.0))
                .child(view.clone())
                .into_any_element()
        }
    };
    let mut problems = Vec::new();
    bench.cx.update(|_, cx| {
        let (a, b) = (unified.read(cx).viewed(), view.read(cx).viewed());
        if a != b || a.len() != hunks {
            problems.push("見た印が1列と左右で違う".to_string());
        }
        view.update(cx, |v, cx| v.scroll_to_line(target, cx));
    });
    bench.shoot(draw.clone());
    bench.shoot(draw.clone());
    let (offset, at) = bench.cx.update(|_, cx| {
        let v = view.read(cx);
        let at = v
            .rows()
            .iter()
            .position(|r| r.left == Some(target))
            .unwrap();
        (f32::from(v.scroll.0.borrow().base_handle.offset().y), at)
    });
    if offset != -(at as f32 * ROW) || at >= target {
        problems.push(format!(
            "差分の {target} 行へ送ると {offset}px（描く行 {at} は {}px）",
            -(at as f32 * ROW)
        ));
    }
    rows.push(Row {
        name: "SplitDiff 行へ送る・見た印を渡す".into(),
        height: 0.0,
        l: 0.0,
        r: 0.0,
        t: 0.0,
        b: 0.0,
        problems,
    });
}

/// 多いタブ：並びの幅に入らないタブは横に流れ、選んだタブ（の下の線）は並びの幅の中に見える。
fn tabs_overflow(bench: &mut Bench, rows: &mut Vec<Row>) {
    const WIDTH: f32 = 320.0;
    for selected in [17, 0, 9] {
        let shot = bench.shoot(move |_, _| {
            div()
                .w(px(WIDTH))
                .child(Tabs::new(
                    "many",
                    (1..=18)
                        .map(|i| Tab::new(format!("file{i}.rb")).progress("0/2"))
                        .collect(),
                    selected,
                ))
                .into_any_element()
        });
        // 描くのは並びの中だけ（はみ出したタブは切る）なので、選んだタブの線は1本。
        let bars: Vec<Quad> = shot
            .quads
            .iter()
            .copied()
            .filter(|q| q.bounds.size.height == 2.0)
            .collect();
        let line = shot
            .quads
            .iter()
            .copied()
            .find(|q| q.bounds.size.height == 1.0)
            .expect("並びの下の線");
        let left = line.bounds.origin.x;
        let right = left + line.bounds.size.width;
        let mut problems = Vec::new();
        if (line.bounds.size.width - WIDTH).abs() > 0.5 {
            problems.push(format!(
                "並びの幅 {}px が {WIDTH}px でない（はみ出している）",
                line.bounds.size.width
            ));
        }
        match bars[..] {
            [bar] => {
                let (a, b) = (
                    bar.bounds.origin.x,
                    bar.bounds.origin.x + bar.bounds.size.width,
                );
                if a < left - 0.5 || b > right + 0.5 {
                    problems.push(format!(
                        "選んだタブの線 {a:.1}〜{b:.1}px が並び {left:.1}〜{right:.1}px の外"
                    ));
                }
            }
            _ => problems.push(format!("選んだタブの線が1本でない（{bars:?}）")),
        }
        rows.push(Row {
            name: format!("Tabs 18 個の {} 番目を選ぶ", selected + 1),
            height: 0.0,
            l: 0.0,
            r: 0.0,
            t: 0.0,
            b: 0.0,
            problems,
        });
    }
}

/// ファイルの一覧（L5）：行の高さは操作の高さ（comfortable 40px・compact 32px）、名前は左から
/// 高さの 0.4 倍、進みは右から同じだけ。名前の字面の枠は行の上下の中央。グループの見出しは行と
/// 同じ高さで、字は行の名前と同じ左。長い名前でも進みは行の中に残る。押す・↑↓ Home End で選ぶ。
fn file_list_items(bench: &mut Bench, rows: &mut Vec<Row>) {
    const WIDTH: f32 = 320.0;
    const LONG: &str = "use_keyboard_navigation_for_the_file_list.test.tsx";
    for (density_name, density) in [
        ("comfortable", tokens::COMFORTABLE),
        ("compact", tokens::COMPACT),
    ] {
        bench.set_theme(density);
        let chosen: Rc<RefCell<Vec<usize>>> = Rc::default();
        let shot = bench.shoot({
            let chosen = chosen.clone();
            move |_, _| {
                let chosen = chosen.clone();
                div()
                    .w(px(WIDTH))
                    .bg(gpui::white())
                    .child(
                        FileList::new(
                            "fl",
                            vec![
                                FileListGroup::new("差分").count(2).into(),
                                FileListItem::new("見た印.rb")
                                    .directory("app/models")
                                    .progress("1/3")
                                    .into(),
                                FileListItem::new(LONG)
                                    .directory("src/hooks")
                                    .progress("0/4")
                                    .into(),
                            ],
                            Some(0),
                        )
                        .on_select(move |i, _, _| chosen.borrow_mut().push(i)),
                    )
                    .into_any_element()
            }
        });
        let pad = density.control_padding[1];
        let height = density.control_height;
        let list = shot
            .quads
            .iter()
            .copied()
            .find(|q| q.bounds.size.width == WIDTH && q.bounds.size.height == 3.0 * height)
            .unwrap_or_else(|| panic!("{density_name}：一覧の地（{:?}）", shot.quads));
        // 選んだ行の地の四角（幅いっぱい、高さが操作の高さ）。
        let item = shot
            .quads
            .iter()
            .copied()
            .find(|q| q.bounds.size.width == WIDTH && q.bounds.size.height == height)
            .unwrap_or_else(|| panic!("{density_name}：選んだ行の地（{:?}）", shot.quads));
        let b = item.bounds;
        let in_band = |top: f32| -> Vec<Line> {
            shot.lines
                .iter()
                .copied()
                .filter(|l| l.underline > top && l.underline < top + height)
                .collect()
        };
        let in_item = in_band(b.origin.y);
        let name = in_item
            .iter()
            .copied()
            .min_by(|a, c| a.left.total_cmp(&c.left))
            .expect("名前の字");
        let progress = in_item
            .iter()
            .copied()
            .max_by(|a, c| a.right.total_cmp(&c.right))
            .expect("進みの字");
        let (descent, _) = bench.shape("見た印.rb", &sans(weight::BOLD), text::MD);
        let (top, bottom) = face(&name, descent, text::MD);
        let mut row = Row {
            name: format!("FileListItem {density_name}"),
            height: b.size.height,
            l: name.left - b.origin.x,
            r: b.origin.x + b.size.width - progress.right,
            t: top - b.origin.y,
            b: b.origin.y + b.size.height - bottom,
            problems: Vec::new(),
        };
        control_rules(&mut row, true);
        // 進みの右は、字の箱の切り上げで最大 1px 広くなる（右に寄せた字。CodeView と同じ）。
        if !(-TOL_X..=1.0).contains(&(row.r - pad)) {
            row.problems
                .push(format!("進みの右の余白 {:.2}px が {pad}px でない", row.r));
        }
        center_rules(&mut row, false, true);
        rows.push(row);

        let mut problems = Vec::new();
        // グループの見出し：行と同じ高さ（選んだ行はその下から）、字は行の名前と同じ左。
        if (b.origin.y - list.bounds.origin.y - height).abs() > 0.25 {
            problems.push(format!(
                "見出しの高さ {:.2}px が行の {height}px でない",
                b.origin.y - list.bounds.origin.y
            ));
        }
        match in_band(list.bounds.origin.y).first() {
            Some(heading) if (heading.left - name.left).abs() > TOL_X => problems.push(format!(
                "見出しの字の左が行の名前から {:+.2}px ずれている",
                heading.left - name.left
            )),
            Some(_) => {}
            None => problems.push("見出しの字が無い".into()),
        }
        // 長い名前の行：進みは行の右から余白の分だけ内側にあり、名前は進みの手前で切れる。
        let long = in_band(b.origin.y + height);
        let long_progress = long
            .iter()
            .copied()
            .max_by(|a, c| a.right.total_cmp(&c.right))
            .expect("長い名前の行の字");
        let right = list.bounds.origin.x + WIDTH;
        if !(-TOL_X..=1.0).contains(&(right - long_progress.right - pad)) {
            problems.push(format!(
                "長い名前の行の進みの右の余白が {:.2}px（{pad}px のはず。押し出されている）",
                right - long_progress.right
            ));
        }
        if long
            .iter()
            .any(|l| l.right > long_progress.left - 0.5 && l.left < long_progress.left - 0.5)
        {
            problems.push("長い名前が進みに重なっている".into());
        }
        // 押す・キー：2つ目を押して 1、↓ で 1 → 1（端で止まる）、Home で 0、↑ で 0。
        let none = gpui::Modifiers::default();
        bench.cx.simulate_click(
            gpui::point(px(b.origin.x + 100.0), px(b.origin.y + 1.5 * height)),
            none,
        );
        for key in ["down", "home", "up"] {
            bench.cx.simulate_keystrokes(key);
        }
        let got = chosen.borrow().clone();
        if got != [1, 1, 0, 0] {
            problems.push(format!(
                "選んだ番号が {got:?}（押して 1、↓ で 1、Home で 0、↑ で 0 のはず）"
            ));
        }
        rows.push(Row {
            name: format!("FileList {density_name} 見出し・長い名前・選ぶ"),
            height: 0.0,
            l: 0.0,
            r: 0.0,
            t: 0.0,
            b: 0.0,
            problems,
        });
    }
    bench.set_theme(tokens::COMFORTABLE);
}

/// タブを選ぶ口：押すと、その番号で口が呼ばれる。フォーカスのあるタブで → を押すと、
/// 次のタブにフォーカスが移って口が呼ばれる。End は最後、← は端で回る。
fn tabs_select(bench: &mut Bench, rows: &mut Vec<Row>) {
    let chosen: Rc<RefCell<Vec<usize>>> = Rc::default();
    let selected: Rc<RefCell<usize>> = Rc::default();
    let shot = bench.shoot({
        let chosen = chosen.clone();
        let selected = selected.clone();
        move |_, _| {
            let chosen = chosen.clone();
            let set = selected.clone();
            div()
                .flex()
                .bg(gpui::white())
                .child(
                    Tabs::new(
                        "ts",
                        vec![Tab::new("概要"), Tab::new("差分"), Tab::new("コメント")],
                        *selected.borrow(),
                    )
                    .on_select(move |i, _, _| {
                        chosen.borrow_mut().push(i);
                        *set.borrow_mut() = i;
                    }),
                )
                .into_any_element()
        }
    });
    let font = sans(weight::REGULAR);
    // 「コメント」を押す（「概要」と「差分」は字の幅が同じなので、幅で見分けられるものを選ぶ）。
    let (_, width) = bench.shape("コメント", &font, text::MD);
    let tab = shot
        .lines
        .iter()
        .find(|l| (l.right - l.left - width).abs() <= 0.5)
        .copied()
        .unwrap_or_else(|| panic!("タブ「コメント」の字（{:?}）", shot.lines));
    let none = gpui::Modifiers::default();
    bench.cx.simulate_click(
        gpui::point(px((tab.left + tab.right) / 2.0), px(tab.underline - 8.0)),
        none,
    );
    let stage = bench.stage.clone();
    bench
        .cx
        .update(|_, cx| stage.update(cx, |_, cx| cx.notify()));
    bench.cx.run_until_parked();
    bench.cx.simulate_keystrokes("right");
    bench.cx.simulate_keystrokes("end");
    bench.cx.simulate_keystrokes("right");
    bench.cx.simulate_keystrokes("left");
    let mut problems = Vec::new();
    let got = chosen.borrow().clone();
    if got != [2, 0, 2, 0, 2] {
        problems.push(format!(
            "選んだ番号が {got:?}（押して 2、→ で 0、End で 2、→ で 0、← で 2 のはず）"
        ));
    }
    rows.push(Row {
        name: "Tabs 押して・キーで選ぶ".into(),
        height: 0.0,
        l: 0.0,
        r: 0.0,
        t: 0.0,
        b: 0.0,
        problems,
    });
}

/// 溝の箱の上でホイールを回しても、差分は流れる（押したことだけを下の行に通さない）。
fn unified_scroll_over_gutter(bench: &mut Bench, rows: &mut Vec<Row>) {
    let base: String = (1..=60).map(|i| format!("行 {i}\n")).collect();
    let head = base.replace("行 2\n", "行 2 を直した\n");
    let diff = lievre_gpui::core::diff::diff(&base, &head, 3);
    let view = bench.cx.new(|cx| {
        let mut v = UnifiedDiff::new(diff, cx);
        v.show_hunks(true, cx);
        v
    });
    let shot = bench.shoot({
        let view = view.clone();
        move |_, _| {
            div()
                .w(px(520.0))
                .h(px(240.0))
                .child(view.clone())
                .into_any_element()
        }
    });
    let check = shot
        .quads
        .iter()
        .copied()
        .find(|q| q.bounds.size.width == 16.0 && q.bounds.size.height == 16.0)
        .expect("hunk のチェックの箱");
    let center = gpui::point(
        px(check.bounds.origin.x + 8.0),
        px(check.bounds.origin.y + 8.0),
    );
    let offset = |cx: &mut gpui::VisualTestContext| {
        cx.update(|_, cx| view.read(cx).scroll.0.borrow().base_handle.offset().y)
    };
    let before = offset(&mut bench.cx);
    bench.cx.simulate_event(gpui::ScrollEvent {
        position: center,
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.0), px(-48.0))),
        ..Default::default()
    });
    bench.cx.run_until_parked();
    let after = offset(&mut bench.cx);
    let mut problems = Vec::new();
    if after == before {
        problems.push(format!("箱の上でホイールを回しても流れない（{before:?}）"));
    }
    rows.push(Row {
        name: "UnifiedDiff 溝の箱の上で流す".into(),
        height: 0.0,
        l: 0.0,
        r: 0.0,
        t: 0.0,
        b: 0.0,
        problems,
    });
}

/// 多いファイル：一覧が親より長いと流れ、開いたファイル（選んだ行の地）は一覧の中に見える。
/// 呼び出し側が替えたときも、↑ ↓ Home End で選んだときも。
fn file_list_scroll(bench: &mut Bench, rows: &mut Vec<Row>) {
    let height = tokens::COMFORTABLE.control_height;
    let viewport = 3.0 * height;
    let selected: Rc<RefCell<usize>> = Rc::new(RefCell::new(13));
    let draw = {
        let selected = selected.clone();
        move |_: &mut Window, _: &mut App| {
            let set = selected.clone();
            let mut files: Vec<FileListRow> = vec![FileListGroup::new("PR").count(14).into()];
            files.extend((1..=14).map(|i| FileListItem::new(format!("file{i}.rb")).into()));
            div()
                .w(px(320.0))
                .h(px(viewport))
                .child(
                    FileList::new("many-files", files, Some(*selected.borrow()))
                        .on_select(move |i, _, _| *set.borrow_mut() = i),
                )
                .into_any_element()
        }
    };
    let mut problems = Vec::new();
    let check = |bench: &mut Bench, what: &str, problems: &mut Vec<String>| {
        // 1度目の絵で一覧の高さが分かり、2度目で送る。
        bench.shoot(draw.clone());
        let shot = bench.shoot(draw.clone());
        let frame = shot
            .quads
            .iter()
            .copied()
            .find(|q| q.bounds.size.width == 320.0 && q.bounds.size.height == height);
        let top = 16.0;
        match frame {
            Some(q)
                if q.bounds.origin.y >= top - 0.5
                    && q.bounds.origin.y + height <= top + viewport + 0.5 => {}
            other => problems.push(format!(
                "{what}：選んだ行の地 {other:?} が一覧 {top}〜{}px の中に無い",
                top + viewport
            )),
        }
    };
    check(bench, "呼び出し側が 14 番目を選ぶ", &mut problems);
    // 行を押してフォーカスを置き、Home で一番上へ。
    bench.cx.simulate_click(
        gpui::point(px(100.0), px(16.0 + 2.5 * height)),
        gpui::Modifiers::default(),
    );
    bench.cx.simulate_keystrokes("home");
    check(bench, "Home", &mut problems);
    if *selected.borrow() != 0 {
        problems.push(format!(
            "Home で選んだ番号が {}（0 のはず）",
            selected.borrow()
        ));
    }
    bench.cx.simulate_keystrokes("end");
    check(bench, "End", &mut problems);
    rows.push(Row {
        name: "FileList 15 行を 3 行の高さで流す".into(),
        height: 0.0,
        l: 0.0,
        r: 0.0,
        t: 0.0,
        b: 0.0,
        problems,
    });
}

/// 高さ 0 で描いたあとに高さが付いたら、選んだ行を見せる（見出しの無い行も縮まない）。
/// 高さ 0 の間にフレームを頼まないことは、file_list.rs の `reveal` の試験で見る。
fn file_list_zero_height(bench: &mut Bench, rows: &mut Vec<Row>) {
    bench.set_theme(tokens::COMFORTABLE);
    let height = tokens::COMFORTABLE.control_height;
    let tall = Rc::new(Cell::new(0.0f32));
    let draw = {
        let tall = tall.clone();
        move |_: &mut Window, _: &mut App| {
            // 見出しなし：見出しのグループに入らない行も、縮まずに流れる。
            let files: Vec<FileListRow> = (1..=14)
                .map(|i| FileListItem::new(format!("file{i}.rb")).into())
                .collect();
            div()
                .w(px(320.0))
                .h(px(tall.get()))
                .child(FileList::new("zero-files", files, Some(13)))
                .into_any_element()
        }
    };
    let mut problems = Vec::new();
    // 高さ 0 の絵を2度続ける（試し直しを使い切っても送れることを見る）。
    bench.shoot(draw.clone());
    bench.shoot(draw.clone());
    tall.set(3.0 * height);
    // 高さの付いた1度目の絵で、配置のあとに測って送る。試験の場は頼んだフレームを流さないので、
    // その代わりにもう1度描く。
    bench.shoot(draw.clone());
    let shot = bench.shoot(draw.clone());
    let top = 16.0;
    let shown = shot.quads.iter().any(|q| {
        q.bounds.size.width == 320.0
            && q.bounds.size.height == height
            && q.bounds.origin.y >= top - 0.5
            && q.bounds.origin.y + height <= top + 3.0 * height + 0.5
    });
    if !shown {
        problems.push("高さが付いたあと、選んだ 14 番目が見えない".into());
    }
    rows.push(Row {
        name: "FileList 高さ 0 のあとに高さが付く".into(),
        height: 0.0,
        l: 0.0,
        r: 0.0,
        t: 0.0,
        b: 0.0,
        problems,
    });
}

fn table(bench: &mut Bench) {
    let scroll = gpui::ScrollHandle::new();
    let selected = Rc::new(RefCell::new(Vec::new()));
    let clicked = Rc::new(RefCell::new(Vec::new()));
    let row_count = Rc::new(std::cell::Cell::new(12));
    let lost = Rc::new(std::cell::Cell::new(0));
    let draw = {
        let (scroll, selected, clicked) = (scroll.clone(), selected.clone(), clicked.clone());
        let (row_count, lost) = (row_count.clone(), lost.clone());
        move |_: &mut Window, _: &mut App| {
            let selected = selected.clone();
            let lost = lost.clone();
            let table = Table::new("table")
                .height(px(140.0))
                .track_scroll(&scroll)
                .selectable(true)
                .on_select(move |key, _, _| selected.borrow_mut().push(key.to_string()))
                .on_selection_lost(move |_, _| lost.set(lost.get() + 1))
                .column(
                    Column::new("rule")
                        .label("ルール")
                        .width(Width::Fixed(100.0))
                        .sticky(),
                )
                .column(
                    Column::new("example")
                        .label("例")
                        .width(Width::Fixed(240.0)),
                );
            let table = (0..row_count.get()).fold(table, |table, index| {
                let clicked = clicked.clone();
                table.row(
                    TableRow::new(index.to_string())
                        .cell(TableCell::badge("確認", Tone::Success))
                        .cell(TableCell::text("example-app の設定を開く。"))
                        .on_click(move |key, _, _| clicked.borrow_mut().push(key.to_string())),
                )
            });
            div().w(px(200.0)).child(table).into_any_element()
        }
    };
    let header_and_badges = |shot: &Shot| {
        let palette = &SCHEMES[0].paper;
        let header = shot
            .quads
            .iter()
            .find(|quad| {
                quad.bounds.size.width == 340.0 && quad.color == Some(hsla(palette.surface))
            })
            .expect("見出しの背景");
        let badges: Vec<_> = shot
            .quads
            .iter()
            .filter(|quad| quad.color == Some(hsla(palette.success_soft)))
            .map(|quad| quad.bounds)
            .collect();
        (header.bounds, badges)
    };
    let initial = bench.shoot(draw.clone());
    let (header, badges) = header_and_badges(&initial);
    let viewport = scroll.bounds();
    let comfortable_height = scroll.bounds_for_item(1).unwrap().size.height;
    let start = badges[0].origin.x;
    let at = |x, y| viewport.origin + gpui::point(px(x), px(y));
    let none = gpui::Modifiers::default();
    let wheel = |x, y| gpui::ScrollEvent {
        position: at(50.0, 8.0),
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(x), px(y))),
        touch_phase: gpui::TouchPhase::Started,
        ..Default::default()
    };
    bench.cx.simulate_event(wheel(0.0, -60.0));
    let (vertical, _) = header_and_badges(&bench.shoot(draw.clone()));
    assert_eq!(
        scroll.offset().y,
        px(-60.0),
        "見出しの上で縦にスクロールできる"
    );
    assert_eq!(vertical.origin.y, header.origin.y, "見出しが上に残る");
    bench.cx.simulate_click(at(20.0, 8.0), none);
    assert!(clicked.borrow().is_empty(), "見出しの裏の行は押せない");

    bench.cx.simulate_event(wheel(-90.0, 0.0));
    let (both, badges) = header_and_badges(&bench.shoot(draw.clone()));
    assert_eq!(
        scroll.offset().x,
        px(-90.0),
        "見出しの上で横にスクロールできる"
    );
    assert_eq!(
        both.origin.y, header.origin.y,
        "見出しは縦横に流しても上に残る"
    );
    assert_eq!(
        both.origin.x,
        header.origin.x - 90.0,
        "見出しの2列目以降は横に流れる"
    );
    assert!(!badges.is_empty());
    assert!(
        badges.iter().all(|badge| badge.origin.x == start),
        "先頭列の印が左に残る"
    );
    let masked = bench.cx.update(|window, _| {
        window
            .painted_quads()
            .into_iter()
            .filter(|quad| quad.background.as_solid() == Some(hsla(SCHEMES[0].paper.success_soft)))
            .all(|quad| quad.content_mask.bounds.top().0 / SCALE >= header.bottom())
    });
    assert!(masked, "固定した先頭列は見出しの上に描かれない");

    scroll.set_offset(gpui::point(px(-90.0), px(0.0)));
    bench.shoot(draw.clone());
    bench
        .cx
        .simulate_click(at(20.0, header.size.height + 12.0), none);
    assert_eq!(&*selected.borrow(), &["0"]);
    assert_eq!(&*clicked.borrow(), &["0"]);
    bench.cx.simulate_keystrokes("down");
    let chosen = bench.shoot(draw.clone());
    assert_eq!(&*selected.borrow(), &["0", "1"]);
    assert!(
        chosen
            .quads
            .iter()
            .any(|quad| { quad.color == Some(hsla(SCHEMES[0].paper.selected)) }),
        "選んだ行に選択色を描く"
    );
    bench.cx.simulate_keystrokes("enter");
    assert_eq!(&*clicked.borrow(), &["0", "1"]);
    bench.cx.simulate_keystrokes("down");
    bench.shoot(draw.clone());
    assert_eq!(&*selected.borrow(), &["0", "1", "2"]);
    assert!(scroll.offset().y < px(0.0), "上下キーで選んだ行まで流す");
    assert_eq!(scroll.offset().x, px(-90.0), "横の位置を保つ");

    bench.set_theme(tokens::COMPACT);
    bench.shoot(draw.clone());
    assert_eq!(
        comfortable_height - scroll.bounds_for_item(1).unwrap().size.height,
        px(8.0),
        "コンパクトはセルの上下それぞれ4pxを詰める"
    );
    row_count.set(2);
    let removed = bench.shoot(draw);
    assert_eq!(lost.get(), 1, "表の内部で選んだ行が消えたことを知らせる");
    assert!(
        !removed
            .quads
            .iter()
            .any(|quad| quad.color == Some(hsla(SCHEMES[0].paper.selected)))
    );
    bench.set_theme(tokens::COMFORTABLE);
    let empty = bench.shoot(|_, _| {
        div()
            .w(px(250.0))
            .child(
                Table::new("empty-table")
                    .column(Column::new("rule").label("ルール"))
                    .empty_message("検査結果がありません"),
            )
            .into_any_element()
    });
    let (_, width) = bench.shape("検査結果がありません", &sans(weight::BOLD), text::MD);
    assert!(
        empty
            .lines
            .iter()
            .any(|line| (line.right - line.left - width).abs() < TOL_X)
    );
}

fn table_narrow_end(bench: &mut Bench) {
    table_scroll_end(bench, None, 140.0, "123456789012345", 80.0);
    table_scroll_end(bench, Some(200.0), 50.0, "42", 150.0);
}

fn table_scroll_end(
    bench: &mut Bench,
    middle_width: Option<f32>,
    last_width: f32,
    digits: &'static str,
    max_scroll: f32,
) {
    let scroll = gpui::ScrollHandle::new();
    let draw = {
        let scroll = scroll.clone();
        move |_: &mut Window, _: &mut App| {
            let mut table = Table::new("table-narrow-end")
                .height(px(120.0))
                .track_scroll(&scroll)
                .column(
                    Column::new("rule")
                        .label("ルール")
                        .width(Width::Fixed(100.0))
                        .sticky(),
                );
            let mut row = TableRow::new("example").cell(TableCell::text("名前"));
            if let Some(width) = middle_width {
                table = table.column(
                    Column::new("example")
                        .label("例")
                        .width(Width::Fixed(width)),
                );
                row = row.cell(TableCell::text("架空の例"));
            }
            div()
                .w(px(200.0))
                .child(
                    table
                        .column(
                            Column::new("id")
                                .label("例の番号")
                                .width(Width::Fixed(last_width)),
                        )
                        .row(row.cell(TableCell::mono(digits))),
                )
                .into_any_element()
        }
    };
    bench.shoot(draw.clone());
    let visible_digits = |bench: &mut Bench, width: f32| {
        bench.cx.update(|window, _| {
            window.painted_underlines().into_iter().any(|line| {
                (line.bounds.size.width.0 / SCALE - width).abs() < TOL_X
                    && line.content_mask.bounds.left() <= line.bounds.left()
                    && line.content_mask.bounds.right() >= line.bounds.right()
            })
        })
    };
    let (_, width) = bench.shape(digits, &mono(weight::REGULAR), text::MD);
    assert!(
        !visible_digits(bench, width),
        "スクロール前は右端の数字が隠れる"
    );
    assert!(
        bench.cx.update(|window, _| {
            window.painted_quads().iter().any(|quad| {
                quad.bounds.size.width.0 == SCALE
                    && quad.bounds.right().0 / SCALE == f32::from(scroll.bounds().left()) + 100.0
                    && quad.background.as_solid() == Some(hsla(SCHEMES[0].paper.border))
            })
        }),
        "固定した先頭列の右に罫線がある"
    );
    assert_eq!(
        scroll.max_offset().x,
        px(max_scroll),
        "末尾の余白は固定列を退かせるのに必要な幅だけ"
    );
    scroll.set_offset(gpui::point(-scroll.max_offset().x, px(0.0)));
    bench.shoot(draw);
    assert!(visible_digits(bench, width), "右端では最終列の全桁が見える");
}

fn table_controlled_and_nested_click(bench: &mut Bench) {
    let scroll = gpui::ScrollHandle::new();
    let key = Rc::new(RefCell::new(Some(SharedString::from("first"))));
    let show_second = Rc::new(std::cell::Cell::new(true));
    let button_clicks = Rc::new(std::cell::Cell::new(0));
    let row_clicks = Rc::new(std::cell::Cell::new(0));
    let lost = Rc::new(std::cell::Cell::new(0));
    let picks = Rc::new(RefCell::new(Vec::new()));
    let draw = {
        let scroll = scroll.clone();
        let key = key.clone();
        let show_second = show_second.clone();
        let button_clicks = button_clicks.clone();
        let row_clicks = row_clicks.clone();
        let lost = lost.clone();
        let picks = picks.clone();
        move |_: &mut Window, _: &mut App| {
            let table = Table::new("table-controlled")
                .height(px(180.0))
                .track_scroll(&scroll)
                .selectable(true)
                .selected(key.borrow().clone())
                .on_select({
                    let picks = picks.clone();
                    move |key, _, _| picks.borrow_mut().push(key.clone())
                })
                .on_selection_lost({
                    let lost = lost.clone();
                    move |_, _| lost.set(lost.get() + 1)
                })
                .column(
                    Column::new("rule")
                        .label("ルール")
                        .width(Width::Fixed(80.0)),
                )
                .column(
                    Column::new("operation")
                        .label("操作")
                        .width(Width::Fixed(84.0)),
                )
                .row(TableRow::new("first").cell(TableCell::text("名前")));
            let table = if show_second.get() {
                table.row(
                    TableRow::new("second")
                        .cell(TableCell::text("値"))
                        .cell(TableCell::element(
                            Button::new("open-example", "開く").on_click({
                                let button_clicks = button_clicks.clone();
                                move |_, _, _| button_clicks.set(button_clicks.get() + 1)
                            }),
                        ))
                        .on_click({
                            let row_clicks = row_clicks.clone();
                            move |_, _, _| row_clicks.set(row_clicks.get() + 1)
                        }),
                )
            } else {
                table
            };
            div()
                .w(px(200.0))
                .child(
                    table
                        .row(TableRow::new("third").cell(TableCell::text("設定")))
                        .row(TableRow::new("fourth").cell(TableCell::text("保存"))),
                )
                .into_any_element()
        }
    };
    let initial = bench.shoot(draw.clone());
    let palette = &SCHEMES[0].paper;
    let selected_y = |shot: &Shot| {
        let quad = shot
            .quads
            .iter()
            .find(|quad| quad.color == Some(hsla(palette.selected)))
            .expect("選択色");
        assert_eq!(quad.bounds.size.width, 200.0, "選択の面が右端まで届く");
        quad.bounds.origin.y
    };
    let first_y = selected_y(&initial);
    assert!(
        bench.cx.update(|window, _| {
            window.painted_quads().iter().any(|quad| {
                quad.content_mask.bounds.size.height.0 == SCALE
                    && quad.content_mask.bounds.size.width.0 == 200.0 * SCALE
                    && quad.background.as_solid() == Some(hsla(palette.border_strong))
            })
        }),
        "見出しの罫線が右端まで届く"
    );
    assert!(
        bench.cx.update(|window, _| {
            window.painted_quads().iter().any(|quad| {
                quad.content_mask.bounds.size.height.0 == SCALE
                    && quad.content_mask.bounds.size.width.0 == 200.0 * SCALE
                    && quad.background.as_solid() == Some(hsla(palette.border))
            })
        }),
        "行の罫線が右端まで届く"
    );
    let viewport = scroll.bounds();
    let second = scroll.bounds_for_item(2).unwrap();
    let y = second.center().y - scroll.bounds_for_item(0).unwrap().top();
    let at = |x| viewport.origin + gpui::point(px(x), y);
    let none = gpui::Modifiers::default();
    bench.cx.simulate_click(at(111.0), none);
    bench.cx.simulate_keystrokes("down");
    assert_eq!(button_clicks.get(), 1);
    assert_eq!(row_clicks.get(), 0);
    assert!(
        picks.borrow().is_empty(),
        "セルのボタン操作で行の選択やフォーカスは変わらない"
    );

    bench.cx.simulate_mouse_move(at(185.0), None, none);
    let hovering = bench.shoot(draw.clone());
    let mut hover_color = hsla(palette.surface_sunken);
    hover_color.a *= 0.6;
    assert!(
        hovering
            .quads
            .iter()
            .any(|quad| { quad.bounds.size.width == 200.0 && quad.color == Some(hover_color) }),
        "列の外側を指しても行の hover が右端に届く"
    );
    bench.cx.simulate_click(at(185.0), none);
    assert_eq!(row_clicks.get(), 1);
    assert_eq!(&*picks.borrow(), &[SharedString::from("second")]);
    assert_eq!(selected_y(&bench.shoot(draw.clone())), first_y);
    *key.borrow_mut() = Some("second".into());
    assert!(selected_y(&bench.shoot(draw.clone())) > first_y);
    bench.cx.update(|window, cx| {
        let down = gpui::Keystroke::parse("down").unwrap();
        window.dispatch_keystroke(down.clone(), cx);
        window.dispatch_keystroke(down, cx);
    });
    assert_eq!(
        picks
            .borrow()
            .iter()
            .map(|key| key.as_str())
            .collect::<Vec<_>>(),
        ["second", "third", "fourth"],
        "呼び出し側がまだ選択を反映していなくても、下キー2回で2行進む"
    );
    show_second.set(false);
    let removed = bench.shoot(draw.clone());
    assert!(
        !removed
            .quads
            .iter()
            .any(|quad| quad.color == Some(hsla(palette.selected)))
    );
    bench.shoot(draw);
    assert_eq!(lost.get(), 1, "選択行が消えたことは一度だけ知らせる");
}

fn table_selection_visibility(bench: &mut Bench) {
    let lost = Rc::new(std::cell::Cell::new(0));
    let draw = |id: &'static str, selectable: bool, column: bool, row: bool| {
        let lost = lost.clone();
        move |_: &mut Window, _: &mut App| {
            let mut table = Table::new(id)
                .selectable(selectable)
                .selected(Some("rule".into()))
                .on_selection_lost({
                    let lost = lost.clone();
                    move |_, _| lost.set(lost.get() + 1)
                });
            if column {
                table = table.column(Column::new("rule").label("ルール"));
            }
            if row {
                table = table.row(TableRow::new("rule").cell(TableCell::text("名前")));
            }
            div().w(px(200.0)).child(table).into_any_element()
        }
    };
    bench.shoot(draw("table-not-selectable", false, true, false));
    assert_eq!(lost.get(), 0, "選べない表では通知しない");
    let draw = |column, row| draw("table-selection-visibility", true, column, row);
    bench.shoot(draw(true, false));
    assert_eq!(lost.get(), 0, "読み込み前の鍵を失ったとみなさない");
    bench.shoot(draw(true, true));
    bench.shoot(draw(false, true));
    assert_eq!(
        lost.get(),
        1,
        "列がなくなり選択行を描けなくなったことを通知する"
    );
    bench.shoot(draw(false, true));
    assert_eq!(lost.get(), 1, "次の描画で同じ通知を繰り返さない");
}

fn main() -> ExitCode {
    let mut bench = Bench::new();
    bench.set_theme(tokens::COMFORTABLE);
    let mut rows = Vec::new();
    if std::env::args().any(|arg| arg == "--status-bar") {
        status_bar(&mut bench, &mut rows);
        return report(&rows);
    }
    if std::env::args().any(|arg| arg == "--textarea") {
        textareas(&mut bench, &mut rows);
        textarea_editing_regressions(&mut bench);
        return report(&rows);
    }
    if std::env::args().any(|arg| arg == "--prose") {
        prose_view(&mut bench, &mut rows);
        prose_selection_regressions(&mut bench);
        prose_mark_gutter(&mut bench);
        return report(&rows);
    }
    if std::env::args().any(|arg| arg == "--thread") {
        thread_cards(&mut bench, &mut rows);
        return report(&rows);
    }
    if std::env::args().any(|arg| arg == "--composer") {
        composers(&mut bench, &mut rows);
        composer_events(&mut bench);
        return report(&rows);
    }
    if std::env::args().any(|arg| arg == "--table") {
        table(&mut bench);
        table_narrow_end(&mut bench);
        table_controlled_and_nested_click(&mut bench);
        table_selection_visibility(&mut bench);
        return ExitCode::SUCCESS;
    }
    buttons(&mut bench, &mut rows);
    badges(&mut bench, &mut rows);
    banner(&mut bench, &mut rows);
    status_bar(&mut bench, &mut rows);
    tabs(&mut bench, &mut rows);
    tabs_select(&mut bench, &mut rows);
    tabs_overflow(&mut bench, &mut rows);
    file_list_items(&mut bench, &mut rows);
    file_list_scroll(&mut bench, &mut rows);
    file_list_zero_height(&mut bench, &mut rows);
    segmented_controls(&mut bench, &mut rows);
    diff_gutter(&mut bench, &mut rows);
    gutter_short_hunks(&mut bench, &mut rows);
    diff_blocks(&mut bench, &mut rows);
    diff_block_textarea(&mut bench);
    checkboxes(&mut bench, &mut rows);
    textareas(&mut bench, &mut rows);
    textarea_editing_regressions(&mut bench);
    prose_view(&mut bench, &mut rows);
    prose_selection_regressions(&mut bench);
    prose_mark_gutter(&mut bench);
    thread_cards(&mut bench, &mut rows);
    composers(&mut bench, &mut rows);
    composer_events(&mut bench);
    table(&mut bench);
    table_narrow_end(&mut bench);
    table_controlled_and_nested_click(&mut bench);
    table_selection_visibility(&mut bench);
    gutter_checkboxes(&mut bench, &mut rows);
    kbds(&mut bench, &mut rows);
    code_view(&mut bench, &mut rows);
    unified_diff(&mut bench, &mut rows);
    unified_scroll_over_gutter(&mut bench, &mut rows);
    split_diff(&mut bench, &mut rows);
    split_headers(&mut bench, &mut rows);
    split_scroll(&mut bench, &mut rows);
    headings(&mut bench, &mut rows);

    report(&rows)
}

const COMPOSER_WIDTH: f32 = 420.0;

fn composer_sample(
    bench: &mut Bench,
    initial_text: &'static str,
) -> (
    Entity<Composer>,
    impl Fn(&mut Window, &mut App) -> AnyElement + Clone + 'static,
) {
    let composer = bench.cx.update(|window, cx| {
        cx.new(|cx| {
            Composer::new(
                ComposerOptions {
                    initial_text: initial_text.into(),
                    ..ComposerOptions::default()
                },
                window,
                cx,
            )
        })
    });
    let draw = {
        let composer = composer.clone();
        move |_: &mut Window, _: &mut App| {
            div()
                .w(px(COMPOSER_WIDTH))
                .child(composer.clone())
                .into_any_element()
        }
    };
    (composer, draw)
}

fn composer_field(shot: &Shot) -> Bounds<f32> {
    shot.quads
        .iter()
        .find(|q| q.bounds.size.width == COMPOSER_WIDTH && q.border == 1.0)
        .expect("本文欄の枠")
        .bounds
}

fn composer_buttons(shot: &Shot) -> (Bounds<f32>, Bounds<f32>) {
    let bottom = composer_field(shot).bottom();
    let mut buttons = shot
        .quads
        .iter()
        .filter(|q| q.border == 1.0 && q.bounds.origin.y >= bottom)
        .map(|q| q.bounds)
        .collect::<Vec<_>>();
    buttons.sort_by(|a, b| a.origin.x.total_cmp(&b.origin.x));
    let [left, right] = buttons.as_slice() else {
        panic!("操作ボタンが 2 つ要る: {buttons:?}");
    };
    (*left, *right)
}

fn composers(bench: &mut Bench, rows: &mut Vec<Row>) {
    for density in [tokens::COMFORTABLE, tokens::COMPACT] {
        for mode in [Mode::Paper, Mode::Ink] {
            let mut theme = Theme::new(SCHEMES[0].clone(), mode);
            theme.density = density;
            let error_surface = hsla(theme.palette().danger_soft);
            bench.cx.update(|_, cx| cx.set_global(LievreTheme(theme)));
            let (composer, draw) = composer_sample(bench, "parseDate の試験を足しました。");
            let initial = bench.shoot(draw.clone());
            let textarea = composer_field(&initial);
            let (cancel, submit) = composer_buttons(&initial);

            click_composer_button(bench, submit);
            bench.shoot(draw.clone());
            bench.cx.update(|window, cx| {
                composer.update(cx, |area, cx| {
                    area.set_error("時間をおいてからもう一度送ってください。", cx);
                    area.fail_submit(window, cx);
                })
            });
            let failed = bench.shoot(draw.clone());
            let banner = failed
                .quads
                .iter()
                .find(|q| q.color == Some(error_surface))
                .expect("エラーの帯");
            bench.cx.update(|window, cx| {
                composer.update(cx, |area, cx| area.request_cancel(window, cx))
            });
            let confirming = bench.shoot(draw);
            let (keep, discard) = composer_buttons(&confirming);

            let gap = submit.origin.y - textarea.bottom();
            let mut problems = Vec::new();
            if composer_field(&failed) != textarea
                || composer_field(&confirming) != textarea
                || composer_buttons(&failed) != (cancel, submit)
                || banner.bounds.bottom() >= textarea.origin.y
            {
                problems.push("本文欄の位置が動いたか、帯が本文に重なった".into());
            }
            for (left, right) in [(cancel, submit), (keep, discard)] {
                if left.size.height != density.control_height
                    || right.size.height != density.control_height
                    || left.origin.y != right.origin.y
                    || (right.origin.x - left.right() - tokens::space::S2).abs() > TOL_X
                    || (right.right() - textarea.right()).abs() > TOL_X
                {
                    problems.push("操作の高さ・間隔・右端がそろわない".into());
                }
            }
            if (gap - tokens::space::S2).abs() > TOL_Y || submit.origin.y != discard.origin.y {
                problems.push("本文と操作の間隔がそろわない".into());
            }
            rows.push(Row {
                name: format!("Composer {} {}px", mode.name(), density.control_height),
                height: submit.size.height,
                l: 0.0,
                r: textarea.right() - submit.right(),
                t: gap,
                b: 0.0,
                problems,
            });
        }
    }
    bench.set_theme(tokens::COMFORTABLE);
}

fn composer_events(bench: &mut Bench) {
    use ComposerEvent::*;
    use std::time::Duration;

    bench.cx.update(|_, cx| composer::init(cx));
    let clock = bench.cx.update(|_, cx| cx.background_executor().clone());
    let advance = |bench: &Bench, duration| {
        clock.advance_clock(duration);
        bench.cx.run_until_parked();
    };
    let (composer, draw) = composer_sample(bench, " 　");
    let input = bench.cx.update(|window, cx| {
        let area = composer.read(cx);
        let input = area.textarea().clone();
        area.focus_handle(cx).focus(window, cx);
        input
    });
    let events = Rc::new(RefCell::new(Vec::new()));
    bench.cx.update(|_, cx| {
        let events = events.clone();
        cx.subscribe(&composer, move |_, event, _| {
            events.borrow_mut().push(event.clone())
        })
        .detach();
    });
    let empty = bench.shoot(draw.clone());
    let submit_key = if cfg!(target_os = "macos") {
        "cmd-enter"
    } else {
        "ctrl-enter"
    };
    advance(bench, Duration::from_secs(2));
    click_composer_button(bench, composer_buttons(&empty).1);
    bench.cx.simulate_keystrokes(submit_key);
    assert!(
        events.borrow().is_empty(),
        "空白と復元された本文からは通知しない"
    );
    bench.cx.update(|window, cx| {
        input.update(cx, |area, cx| {
            area.set_text("parseDate", window, cx);
            area.replace_and_mark_text_in_range(None, "ひづけ", None, window, cx);
        });
    });
    bench.shoot(draw.clone());
    bench.cx.simulate_keystrokes("enter");
    bench.cx.simulate_keystrokes(submit_key);
    bench.cx.update(|window, cx| {
        input.update(cx, |area, cx| {
            assert!(area.marked_text_range(window, cx).is_some());
            area.replace_text_in_range(None, "の日付", window, cx);
        });
    });
    bench.shoot(draw.clone());
    assert!(events.borrow().is_empty(), "IME の確定では送らない");

    advance(bench, Duration::from_millis(299));
    assert!(events.borrow().is_empty());
    advance(bench, Duration::from_millis(1));
    assert_eq!(
        events.borrow_mut().drain(..).collect::<Vec<_>>(),
        [Changed {
            text: "parseDateの日付".into()
        },]
    );

    bench.cx.simulate_keystrokes("escape");
    bench.shoot(draw.clone());
    assert_eq!(events.borrow().as_slice(), [DiscardRequested]);
    bench.cx.simulate_keystrokes("tab");
    assert!(
        !bench
            .cx
            .update(|window, cx| input.read(cx).focus_handle(cx).is_focused(window)),
        "Tab で確認のボタンに移る"
    );
    bench.cx.simulate_keystrokes("escape");
    bench.shoot(draw.clone());
    assert_eq!(
        events.borrow_mut().drain(..).collect::<Vec<_>>(),
        [DiscardRequested]
    );
    assert!(
        bench
            .cx
            .update(|window, cx| input.read(cx).focus_handle(cx).is_focused(window))
    );

    bench.cx.simulate_input("を確認");
    for expected in [
        vec![Changed {
            text: "parseDateの日付を確認".into(),
        }],
        vec![],
    ] {
        bench
            .cx
            .update(|_, cx| composer.update(cx, |area, cx| area.flush_draft(cx)));
        assert_eq!(
            events.borrow_mut().drain(..).collect::<Vec<_>>(),
            expected,
            "flush_draft は保留中の下書きを1回だけ通知する"
        );
    }
    let edited = bench.shoot(draw.clone());
    click_composer_button(bench, composer_buttons(&edited).1);
    let sending = bench.shoot(draw.clone());
    click_composer_button(bench, composer_buttons(&sending).1);
    bench.cx.simulate_keystrokes(submit_key);
    assert_eq!(
        events.borrow_mut().drain(..).collect::<Vec<_>>(),
        [Submit {
            text: "parseDateの日付を確認".into()
        },]
    );
    advance(bench, Duration::from_millis(300));
    assert!(
        events.borrow().is_empty(),
        "送信後に保留中の変更を通知しない"
    );

    let fail = |bench: &mut Bench| {
        bench.cx.update(|window, cx| {
            composer.update(cx, |area, cx| {
                area.set_error("接続が切れました。", cx);
                area.fail_submit(window, cx);
                assert_eq!(area.text(cx), "parseDateの日付を確認");
            });
        });
        bench.shoot(draw.clone());
        assert_eq!(
            events.borrow_mut().drain(..).collect::<Vec<_>>(),
            [Changed {
                text: "parseDateの日付を確認".into()
            }],
            "失敗したときに本文で下書きを揃える"
        );
    };
    fail(bench);
    let input_focused = |bench: &mut Bench| {
        bench
            .cx
            .update(|window, cx| input.read(cx).focus_handle(cx).is_focused(window))
    };
    assert!(input_focused(bench), "送信に失敗すると本文欄に戻る");
    bench.cx.simulate_keystrokes("tab");
    assert!(!input_focused(bench), "失敗したあとも Tab が効く");
    bench.cx.simulate_keystrokes("shift-tab");
    assert!(input_focused(bench));
    bench.cx.simulate_keystrokes(submit_key);
    bench.shoot(draw.clone());
    assert_eq!(
        events.borrow_mut().drain(..).collect::<Vec<_>>(),
        [Submit {
            text: "parseDateの日付を確認".into()
        }]
    );
    fail(bench);
    bench.cx.simulate_keystrokes("escape");
    bench.shoot(draw.clone());
    bench.cx.simulate_input("しました。");
    bench.cx.simulate_keystrokes("escape");
    let confirming = bench.shoot(draw);
    click_composer_button(bench, composer_buttons(&confirming).1);
    advance(bench, Duration::from_secs(2));
    assert_eq!(
        events.borrow_mut().drain(..).collect::<Vec<_>>(),
        [DiscardRequested, DiscardRequested, Cancel]
    );
    assert!(
        bench
            .cx
            .update(|_, cx| composer.read(cx).text(cx).is_empty())
    );

    let (composer, draw) = composer_sample(bench, "parseDate の");
    bench.cx.update(|window, cx| {
        composer.read(cx).focus_handle(cx).focus(window, cx);
        let events = events.clone();
        cx.subscribe(&composer, move |_, event, _| {
            events.borrow_mut().push(event.clone())
        })
        .detach();
    });
    bench.shoot(draw.clone());
    bench.cx.simulate_input("試験を足しました。");
    let draft = bench.shoot(draw.clone());
    click_composer_button(bench, composer_buttons(&draft).1);
    assert_eq!(
        events.borrow_mut().drain(..).collect::<Vec<_>>(),
        [Submit {
            text: "parseDate の試験を足しました。".into()
        }]
    );
    bench.cx.update(|window, cx| {
        composer.update(cx, |area, cx| area.finish_submit(window, cx));
        assert!(composer.read(cx).text(cx).is_empty());
    });
    assert!(bench.shoot(draw).quads.is_empty(), "送信を終えた欄は閉じる");
    advance(bench, Duration::from_secs(2));
    assert!(events.borrow().is_empty(), "閉じた欄の保存は通知しない");
}

fn click_composer_button(bench: &mut Bench, button: Bounds<f32>) {
    let center = button.center();
    bench.cx.simulate_click(
        gpui::point(px(center.x), px(center.y)),
        gpui::Modifiers::default(),
    );
}

fn thread_cards(bench: &mut Bench, rows: &mut Vec<Row>) {
    let thread = ThreadData {
        id: "parse-date".into(),
        quote: Some("日付を入力したときは、実在する日付か確認してから保存する。".repeat(7)),
        state: ThreadState::Outdated,
        entries: vec![
            ThreadEntry {
                author: "レビュアー".into(),
                role: ThreadRole::Author,
                time: "09:30".into(),
                body: "日付の例を足してください。".into(),
                answer: None,
            },
            ThreadEntry {
                author: "Claude".into(),
                role: ThreadRole::Reply,
                time: "09:38".into(),
                body: "# 日付の試験\n\n- `parseDate` は入力を受け取り、うるう日や月末に実在する日付を保存します。\n- 不正な日付を受け取った場合は入力欄へ戻し、理由を表示します。\n\n```ts\nparseDate('2028-02-29');\nparseDate('2027-02-29');\n```\n\n読み戻した値が保存時と同じことも確かめます。".into(),
                answer: Some(AnswerMark::Filled),
            },
        ],
    };
    let mut problems = Vec::new();
    for mode in [Mode::Paper, Mode::Ink] {
        let theme = Theme::new(SCHEMES[0].clone(), mode);
        bench
            .cx
            .update(|_, cx| cx.set_global(LievreTheme(theme.clone())));
        let p = theme.palette();
        let mut without_footer = Vec::new();
        for (width, footer) in [(380.0, false), (228.0, false), (228.0, true)] {
            let events = Rc::new(RefCell::new(Vec::new()));
            let sent = Rc::new(Cell::new(0));
            let measured = Rc::new(Cell::new(0.0));
            let cache = Rc::new(RefCell::new(ThreadHeightCache::default()));
            let draw = {
                let (events, sent, measured) = (events.clone(), sent.clone(), measured.clone());
                let thread = thread.clone();
                move |window: &mut Window, cx: &mut App| {
                    measured.set(f32::from(thread_height(
                        &thread,
                        px(width),
                        footer.then(|| px(32.0)),
                        Some(&mut cache.borrow_mut()),
                        window,
                        cx,
                    )));
                    let mut card = ThreadCard::new("thread-test", thread.clone())
                        .selected(footer)
                        .on_click({
                            let events = events.clone();
                            move |event, _, _| events.borrow_mut().push(event.clone())
                        });
                    if footer {
                        card = card.footer(
                            div().flex().h(px(32.0)).child(
                                Button::new("send-test", "送る")
                                    .size(ButtonSize::Sm)
                                    .on_click({
                                        let sent = sent.clone();
                                        move |_, _, _| sent.set(sent.get() + 1)
                                    }),
                            ),
                        );
                    }
                    div().w(px(width)).child(card).into_any_element()
                }
            };
            let shot = bench.shoot(draw.clone());
            let colored = |color| {
                shot.quads
                    .iter()
                    .find(|quad| quad.color == Some(hsla(color)))
                    .unwrap()
                    .bounds
            };
            let frame = colored(p.surface);
            let quote = colored(p.surface_sunken);
            let rule = colored(p.border);
            let state = colored(p.info_soft);
            let answer = colored(p.success_soft);
            let label = format!("{} 幅 {width} フッター {footer}", mode.name());
            if (frame.size.height - measured.get()).abs() > 0.25 {
                problems.push(format!(
                    "{label} の実高 {} と測定 {} が違う",
                    frame.size.height,
                    measured.get()
                ));
            }
            if (quote.top() - frame.top() - 13.0).abs() > TOL_Y
                || (quote.left() - frame.left() - 13.0).abs() > TOL_X
                || (frame.right() - state.right() - 13.0).abs() > TOL_X
                || (state.top() - quote.top()).abs() > TOL_Y
            {
                problems.push(format!("{label} の引用と状態の位置が違う"));
            }
            if rule.origin != quote.origin
                || rule.size.width != 2.0
                || rule.size.height != quote.size.height
                || quote.size.height != 3.0 * line::tight(text::SM) + 8.0
            {
                problems.push(format!("{label} の引用線または 3 行の高さが違う"));
            }
            let label_line = shot
                .lines
                .iter()
                .find(|line| {
                    line.left > answer.left()
                        && line.right < answer.right()
                        && answer.top() <= line.underline
                        && line.underline <= answer.bottom()
                })
                .expect("答えの印の字");
            let name_line = shot
                .lines
                .iter()
                .find(|line| {
                    (line.left - quote.left()).abs() < TOL_X
                        && answer.top() <= line.underline
                        && line.underline <= answer.bottom()
                })
                .expect("返事を書いた人の字");
            if (label_line.underline - name_line.underline).abs() > TOL_Y {
                problems.push(format!("{label} の答えの印と名前が上下中央に揃わない"));
            }
            if footer {
                bench.cx.update(|window, cx| window.blur(cx));
                bench.cx.simulate_keystrokes("tab");
                bench.cx.update(|window, cx| window.focus_next(cx));
                let focused = bench.shoot(draw);
                let has_ring = bench.cx.update(|window, _| {
                    let scale = window.scale_factor();
                    window.painted_quads().iter().any(|quad| {
                        quad.border_color == hsla(p.focus)
                            && quad.border_widths.top.0 / scale == 2.0
                            && quad.border_widths.left.0 / scale == 2.0
                            && quad.bounds.size.width.0 / scale == width - 18.0
                    })
                });
                let focused_frame = focused
                    .quads
                    .iter()
                    .find(|quad| quad.color == Some(hsla(p.surface)));
                if !has_ring || focused_frame.map(|quad| quad.bounds) != Some(frame) {
                    problems.push(format!(
                        "{label} のキーボードフォーカスの輪郭またはカードの高さが違う"
                    ));
                }
                bench.cx.simulate_click(
                    gpui::point(px(quote.left() + 8.0), px(quote.top() + 8.0)),
                    gpui::Modifiers::default(),
                );
                bench.cx.simulate_click(
                    gpui::point(px(quote.left() + 16.0), px(frame.bottom() - 29.0)),
                    gpui::Modifiers::default(),
                );
                assert_eq!(
                    *events.borrow(),
                    [ThreadCardEvent::Clicked {
                        id: "parse-date".into()
                    }]
                );
                assert_eq!(sent.get(), 1, "フッターのボタンを押せる");
                assert_eq!(frame.size.height, without_footer[1] + 44.0);
            } else {
                without_footer.push(frame.size.height);
            }
        }
        assert!(
            without_footer[1] > without_footer[0],
            "幅が狭ければ本文の行が増える"
        );

        let mut theme = theme;
        theme.typography = tokens::INTERFACE;
        bench
            .cx
            .update(|_, cx| cx.set_global(LievreTheme(theme.clone())));
        let p = theme.palette();
        let data = ThreadData {
            quote: None,
            state: ThreadState::Open,
            ..thread.clone()
        };
        let measured = Rc::new(Cell::new(0.0));
        let shot = bench.shoot({
            let measured = measured.clone();
            move |window, cx| {
                let width = px(228.0);
                measured.set(f32::from(thread_height(
                    &data, width, None, None, window, cx,
                )));
                div()
                    .w(width)
                    .child(ThreadCard::new("thread-read-only", data.clone()))
                    .into_any_element()
            }
        });
        let frame = shot
            .quads
            .iter()
            .find(|quad| quad.color == Some(hsla(p.surface)))
            .expect("引用なしのカードの地色");
        if (frame.bounds.size.height - measured.get()).abs() > 0.25 {
            problems.push(format!(
                "{} の引用なし・未解決・INTERFACE・クリックなしで実高 {} と測定 {} が違う",
                mode.name(),
                frame.bounds.size.height,
                measured.get()
            ));
        }
    }
    bench.set_theme(tokens::COMFORTABLE);
    rows.push(Row {
        name: "ThreadCard 余白・引用線・答えの印・測定高".into(),
        height: 0.0,
        l: 0.0,
        r: 0.0,
        t: 0.0,
        b: 0.0,
        problems,
    });
}

fn prose_view(bench: &mut Bench, rows: &mut Vec<Row>) {
    let first = "**日付** と `parseDate`。";
    let source = format!("{first}\n\n次の文。\n\n{}", "確認済み。\n\n".repeat(4096));
    let start = source.find("日付").unwrap();
    let end = source.find("parseDate").unwrap() + "parseDate".len();
    let view = bench.cx.new(|cx| {
        ProseView::new("prose-test", source.clone().into(), cx)
            .marks(vec![
                ProseMark {
                    id: 12,
                    range: start..start + "日付".len(),
                    number: 2,
                },
                ProseMark {
                    id: 11,
                    range: start..end,
                    number: 1,
                },
            ])
            .active_mark(Some(12))
    });
    let events = Rc::new(RefCell::new(Vec::new()));
    bench.cx.update(|_, cx| {
        prose_view::init(cx);
        cx.subscribe(&view, {
            let events = events.clone();
            move |_, event, _| events.borrow_mut().push(event.clone())
        })
        .detach();
    });
    let draw = {
        let view = view.clone();
        move |_: &mut Window, _: &mut App| {
            div()
                .w(px(340.0))
                .h(px(176.0))
                .child(view.clone())
                .into_any_element()
        }
    };
    let shot = bench.shoot(draw.clone());
    let palette = Theme::new(SCHEMES[0].clone(), Mode::Paper);
    let palette = palette.palette();
    let box_of = |color| {
        shot.quads
            .iter()
            .find(|quad| quad.color == Some(hsla(color)))
            .expect("ProseView の地色")
            .bounds
    };
    let frame = box_of(palette.surface);
    let active = box_of(palette.accent);
    let inactive = box_of(palette.accent_soft);
    let text_left = shot
        .lines
        .iter()
        .filter(|line| line.left > active.right())
        .map(|line| line.left)
        .min_by(f32::total_cmp)
        .expect("ProseView の本文");
    let text_right = shot.lines.iter().map(|line| line.right).fold(0.0, f32::max);
    let row_height = line::body(text::BASE);
    let center = frame.top() + tokens::space::S6 + row_height / 2.0;
    let mut measurement = Row {
        name: "ProseView 本文・番号の余白と中央".to_owned(),
        height: row_height,
        l: active.left() - frame.left(),
        r: frame.right() - text_right,
        t: active.center().y - (center - row_height / 2.0),
        b: center + row_height / 2.0 - active.center().y,
        problems: Vec::new(),
    };
    if measurement.l < tokens::space::S6 - TOL_X || measurement.r < tokens::space::S6 - TOL_X {
        measurement.problems.push("左右に本文の余白がない".into());
    }
    if (inactive.center().y - center).abs() > TOL_Y || (active.center().y - center).abs() > TOL_Y {
        measurement
            .problems
            .push("番号の地が本文の行の中央にない".into());
    }
    if text_left <= active.right() || inactive.right() > active.left() {
        measurement
            .problems
            .push("番号が小さい順に並んでいないか、本文に重なっている".into());
    }
    rows.push(measurement);
    assert!(shot.lines.len() < 32, "見える位置の本文だけ描く");

    let button = gpui::MouseButton::Left;
    let no_modifiers = gpui::Modifiers::default();
    let at = |x, y| gpui::point(px(x), px(y));
    let mark = at(active.center().x, active.center().y);
    bench.cx.simulate_mouse_down(mark, button, no_modifiers);
    bench.cx.simulate_mouse_up(mark, button, no_modifiers);
    assert_eq!(
        events.borrow_mut().pop(),
        Some(ProseViewEvent::MarkClicked { id: 12 })
    );
    let text = at(text_left + 4.0, center);
    bench.cx.simulate_mouse_down(text, button, no_modifiers);
    bench.cx.simulate_mouse_up(text, button, no_modifiers);
    assert_eq!(
        events.borrow_mut().pop(),
        Some(ProseViewEvent::MarkClicked { id: 12 })
    );
    let assert_selected = |range| {
        assert_eq!(
            events.borrow_mut().pop(),
            Some(ProseViewEvent::Selected { range })
        );
    };
    for (click_count, range) in [(2, start..start + "日付".len()), (3, start..first.len())] {
        bench.cx.simulate_event(gpui::MouseDownEvent {
            position: text,
            button,
            click_count,
            ..Default::default()
        });
        bench.cx.simulate_mouse_up(text, button, no_modifiers);
        assert_selected(range);
    }
    let drag_end = at(
        frame.right() - tokens::space::S6,
        center + row_height + tokens::space::S2,
    );
    bench.cx.simulate_mouse_down(text, button, no_modifiers);
    bench.cx.simulate_mouse_move(drag_end, button, no_modifiers);
    bench.cx.simulate_mouse_up(drag_end, button, no_modifiers);
    assert_selected(start..first.len() + "\n\n次の文。".len());
    let command = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    bench
        .cx
        .simulate_keystrokes(&format!("{command}-a {command}-c"));
    assert_selected(0..source.len());
    let copied = bench
        .cx
        .update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some(source.as_str()));
    assert!(
        events.borrow().is_empty(),
        "同じ操作でイベントを重ねて出さない"
    );

    // 折り返した行で始まる印は、その行に番号を付ける。
    bench.cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.set_marks(
                vec![
                    ProseMark {
                        id: 12,
                        range: start..start + "日付".len(),
                        number: 2,
                    },
                    ProseMark {
                        id: 13,
                        range: end - "parseDate".len()..end,
                        number: 3,
                    },
                ],
                cx,
            );
        })
    });
    let narrow = {
        let view = view.clone();
        move |_: &mut Window, _: &mut App| {
            div()
                .w(px(156.0))
                .h(px(176.0))
                .child(view.clone())
                .into_any_element()
        }
    };
    let wrapped = bench.shoot(narrow.clone());
    let number_y = |shot: &Shot, color| {
        shot.quads
            .iter()
            .find(|quad| quad.color == Some(hsla(color)))
            .map(|quad| quad.bounds.center().y)
    };
    let first_y = number_y(&wrapped, palette.accent).unwrap();
    let second_y = number_y(&wrapped, palette.accent_soft).unwrap();
    assert!(second_y >= first_y + row_height, "折り返した行に番号を置く");
    assert!(((second_y - first_y) % row_height).abs() <= TOL_Y);

    bench.cx.simulate_event(gpui::ScrollEvent {
        position: at(frame.left() + 80.0, center),
        delta: gpui::ScrollDelta::Pixels(at(0.0, -148.0)),
        ..Default::default()
    });
    let scrolled = bench.shoot(narrow);
    assert_eq!(number_y(&scrolled, palette.accent), None);
    let resized = bench.shoot(draw);
    assert_eq!(
        number_y(&resized, palette.accent),
        None,
        "幅が変わっても先頭には戻らない"
    );
    assert_eq!(
        bench.cx.update(|_, cx| view.read(cx).selected_range()),
        Some(0..source.len())
    );
}

fn prose_selection_regressions(bench: &mut Bench) {
    let blank = "  \t\r\n  ";
    let blank_view = bench
        .cx
        .new(|cx| ProseView::new("prose-blank", blank.into(), cx));
    let blank_events = Rc::new(RefCell::new(Vec::new()));
    bench.cx.update(|_, cx| {
        cx.subscribe(&blank_view, {
            let events = blank_events.clone();
            move |_, event, _| events.borrow_mut().push(event.clone())
        })
        .detach();
        cx.write_to_clipboard(gpui::ClipboardItem::new_string("コピー前".into()));
    });
    let blank_shot = bench.shoot(move |_, _| {
        div()
            .w(px(240.0))
            .h(px(72.0))
            .child(blank_view.clone())
            .into_any_element()
    });
    assert!(blank_shot.lines.is_empty());
    let blank_point = gpui::point(px(44.0), px(44.0));
    let button = gpui::MouseButton::Left;
    let mods = gpui::Modifiers::default();
    bench.cx.simulate_mouse_down(blank_point, button, mods);
    bench.cx.simulate_mouse_up(blank_point, button, mods);
    let command = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    bench
        .cx
        .simulate_keystrokes(&format!("{command}-a {command}-c"));
    assert_eq!(
        &*blank_events.borrow(),
        &[ProseViewEvent::Selected {
            range: 0..blank.len()
        }]
    );
    assert_eq!(
        bench
            .cx
            .update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()))
            .as_deref(),
        Some(blank)
    );

    let source = format!("日付を確認。\n---\n\n{}", "日付を確認。\n\n".repeat(39));
    let view = bench
        .cx
        .new(|cx| ProseView::new("prose-drag", source.clone().into(), cx));
    let events = Rc::new(RefCell::new(Vec::new()));
    bench.cx.update(|_, cx| {
        cx.subscribe(&view, {
            let events = events.clone();
            move |_, event, _| events.borrow_mut().push(event.clone())
        })
        .detach();
    });
    let draw = {
        let view = view.clone();
        move |_: &mut Window, _: &mut App| {
            div()
                .w(px(240.0))
                .h(px(138.0))
                .child(view.clone())
                .into_any_element()
        }
    };
    let shot = bench.shoot(draw.clone());
    let frame = shot
        .quads
        .iter()
        .find(|q| q.bounds.size == size(240.0, 138.0))
        .unwrap()
        .bounds;
    let body_x = shot
        .lines
        .iter()
        .map(|line| line.left)
        .min_by(f32::total_cmp)
        .unwrap();
    let at = |x, y| gpui::point(px(frame.left() + x), px(frame.top() + y));
    assert!(
        shot.quads.iter().any(|quad| {
            quad.bounds.size.height == 1.0
                && (quad.bounds.left() - body_x).abs() <= TOL_X
                && (frame.right() - quad.bounds.right() - tokens::space::S6).abs() <= TOL_X
        }),
        "水平線は本文と同じ左右の余白を取る"
    );
    let row = line::body(text::BASE);
    let body_start = body_x - frame.left() + 4.0;
    let body = at(body_start, tokens::space::S6 + row / 2.0);
    let outside = at(100.0, 158.0);
    let selected = |bench: &mut Bench| bench.cx.update(|_, cx| view.read(cx).selected_range());

    // 部品の外へ出た移動を受け取り、動きが止まってからも選択を伸ばす。
    bench.cx.simulate_mouse_down(body, button, mods);
    bench.cx.simulate_mouse_move(outside, button, mods);
    let initially = selected(bench).expect("部品の外への移動で選択する");
    for _ in 0..12 {
        bench
            .cx
            .background_executor
            .advance_clock(std::time::Duration::from_millis(16));
        bench.shoot(draw.clone());
    }
    let extended = selected(bench).unwrap();
    assert!(
        extended.end > initially.end,
        "ポインターが止まってもスクロールする"
    );
    // ボタンを離すイベントが消えても、押していない移動でドラッグを確定する。
    bench.cx.simulate_mouse_move(body, None, mods);
    let confirmed = selected(bench).unwrap();
    assert!(
        confirmed.end >= extended.end,
        "ボタンを離したあとの位置で範囲を戻さない"
    );
    assert_eq!(
        events.borrow_mut().pop(),
        Some(ProseViewEvent::Selected {
            range: confirmed.clone()
        })
    );
    bench
        .cx
        .background_executor
        .advance_clock(std::time::Duration::from_millis(80));
    bench.shoot(draw.clone());
    assert_eq!(selected(bench), Some(confirmed));
    bench.cx.simulate_mouse_up(outside, button, mods);
    assert!(
        events.borrow().is_empty(),
        "後から離す事象が届いても二重に確定しない"
    );

    // 選択の解除は一度だけ伝える。
    for expected in [Some(ProseViewEvent::Cleared), None] {
        bench.cx.simulate_mouse_down(body, button, mods);
        bench.cx.simulate_mouse_up(body, button, mods);
        assert_eq!(events.borrow_mut().pop(), expected);
        assert_eq!(selected(bench), None);
    }

    bench.cx.simulate_event(gpui::ScrollEvent {
        position: body,
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.0), px(320.0))),
        ..Default::default()
    });
    bench.shoot(draw);
    let end_of_line = at(200.0, tokens::space::S6 + row / 2.0);
    let top_padding = at(200.0, tokens::space::S6 / 2.0);
    bench.cx.simulate_mouse_down(end_of_line, button, mods);
    bench.cx.simulate_mouse_move(top_padding, button, mods);
    bench.cx.simulate_mouse_up(top_padding, button, mods);
    assert_eq!(selected(bench), Some(0.."日付を確認。".len()));
    assert_eq!(
        events.borrow_mut().pop(),
        Some(ProseViewEvent::Selected {
            range: 0.."日付を確認。".len()
        })
    );
    let after_line = at(200.0, tokens::space::S6 + row / 2.0);
    let gap = at(body_start, tokens::space::S6 + row + tokens::space::S1);
    for (position, expected) in [(after_line, Some(ProseViewEvent::Cleared)), (gap, None)] {
        bench.cx.simulate_event(gpui::MouseDownEvent {
            position,
            button,
            click_count: 2,
            ..Default::default()
        });
        bench.cx.simulate_mouse_up(position, button, mods);
        assert_eq!(selected(bench), None);
        assert_eq!(events.borrow_mut().pop(), expected);
    }

    let list = bench.cx.new(|cx| {
        ProseView::new(
            "prose-ordered",
            "2028. 年の確認\n1000000. 次の確認\n- 短い印".into(),
            cx,
        )
    });
    let mut lines = bench
        .shoot(move |_, _| {
            div()
                .w(px(320.0))
                .h(px(190.0))
                .child(list.clone())
                .into_any_element()
        })
        .lines;
    lines.sort_by(|a, b| {
        a.underline
            .total_cmp(&b.underline)
            .then(a.left.total_cmp(&b.left))
    });
    assert_eq!(lines.len(), 6);
    for pair in lines.chunks_exact(2) {
        let (marker, body) = (&pair[0], &pair[1]);
        assert!(
            body.left - marker.right >= tokens::space::S2 - TOL_X,
            "印と本文の間に隙間を取る"
        );
    }
    assert!((lines[5].left - lines[4].left - tokens::space::S8).abs() <= TOL_X);
}

fn prose_mark_gutter(bench: &mut Bench) {
    let source = format!("{}\n\n別の段落。", "日付を確認する。  \n".repeat(10));
    let marks: Vec<_> = source
        .match_indices("日付")
        .enumerate()
        .map(|(index, (start, text))| {
            let number = index as u32 + 1;
            ProseMark {
                id: u64::from(number),
                range: start..start + text.len(),
                number,
            }
        })
        .collect();
    let view = bench
        .cx
        .new(|cx| ProseView::new("prose-marks", source.into(), cx));
    let draw = {
        let view = view.clone();
        move |_: &mut Window, _: &mut App| {
            div()
                .w(px(340.0))
                .h(px(415.0))
                .child(view.clone())
                .into_any_element()
        }
    };
    let palette = Theme::new(SCHEMES[0].clone(), Mode::Paper);
    let badge = hsla(palette.palette().accent_soft);
    let unmarked = bench.shoot(draw.clone());
    bench
        .cx
        .update(|_, cx| view.update(cx, |view, cx| view.set_marks(marks.clone(), cx)));
    let spread = bench.shoot(draw.clone());
    assert_eq!(
        spread
            .quads
            .iter()
            .filter(|quad| quad.color == Some(badge))
            .count(),
        10
    );
    let body_positions = |shot: &Shot| {
        shot.lines
            .iter()
            .filter(|line| line.right - line.left > 24.0)
            .map(|line| line.left)
            .collect::<Vec<_>>()
    };
    assert_eq!(body_positions(&unmarked).len(), 11);
    assert_eq!(
        body_positions(&unmarked),
        body_positions(&spread),
        "別々の行に番号を付けても本文の左端を動かさない"
    );

    let events = Rc::new(RefCell::new(Vec::new()));
    bench.cx.update(|_, cx| {
        cx.subscribe(&view, {
            let events = events.clone();
            move |_, event, _| events.borrow_mut().push(event.clone())
        })
        .detach();
        let range = marks[0].range.clone();
        let marks = marks
            .into_iter()
            .rev()
            .map(|mark| ProseMark {
                range: range.clone(),
                ..mark
            })
            .collect();
        view.update(cx, |view, cx| view.set_marks(marks, cx));
    });
    let crowded = bench.shoot(draw.clone());
    let mut badges: Vec<_> = crowded
        .quads
        .iter()
        .filter(|quad| quad.color == Some(badge))
        .map(|quad| quad.bounds.center())
        .collect();
    badges.sort_by(|a, b| a.x.total_cmp(&b.x));
    assert_eq!(badges.len(), 3, "1行の番号を3枠までに収める");
    assert_eq!(body_positions(&unmarked), body_positions(&crowded));
    let click = |bench: &mut Bench, at: gpui::Point<f32>| {
        let at = gpui::point(px(at.x), px(at.y));
        bench
            .cx
            .simulate_mouse_down(at, gpui::MouseButton::Left, gpui::Modifiers::default());
        bench
            .cx
            .simulate_mouse_up(at, gpui::MouseButton::Left, gpui::Modifiers::default());
    };
    for (index, at) in badges.iter().copied().enumerate() {
        click(bench, at);
        assert_eq!(
            events.borrow_mut().pop(),
            Some(ProseViewEvent::MarkClicked {
                id: index as u64 + 1
            })
        );
    }
    bench
        .cx
        .update(|_, cx| view.update(cx, |view, cx| view.set_active_mark(Some(3), cx)));
    bench.shoot(draw);
    click(bench, badges[2]);
    assert_eq!(
        events.borrow_mut().pop(),
        Some(ProseViewEvent::MarkClicked { id: 4 })
    );
}

fn textareas(bench: &mut Bench, rows: &mut Vec<Row>) {
    let line_height = line::body(text::MD);
    let events = Rc::new(RefCell::new(Vec::new()));
    let parent_actions = Rc::new(Cell::new(0));
    let input = bench
        .cx
        .new(|cx| Textarea::new("本文", cx).min_lines(1).max_lines(2));
    bench.cx.update(|_, cx| {
        textarea::init(cx);
        code_view::init(cx);
        let events = events.clone();
        cx.subscribe(&input, move |_, &event, _| events.borrow_mut().push(event))
            .detach();
    });
    let draw = {
        let input = input.clone();
        let parent_actions = parent_actions.clone();
        move |_: &mut Window, _: &mut App| {
            let copy = parent_actions.clone();
            let select_all = parent_actions.clone();
            div()
                .id("差分ビュー")
                .key_context(code_view::CONTEXT)
                .on_action(move |_: &code_view::Copy, _, _| copy.set(copy.get() + 1))
                .on_action(move |_: &code_view::SelectAll, _, _| {
                    select_all.set(select_all.get() + 1)
                })
                .w(px(120.0))
                .child(input.clone())
                .into_any_element()
        }
    };
    bench.shoot(draw.clone());
    bench.cx.update(|window, cx| {
        input.update(cx, |area, cx| {
            area.focus_handle(cx).focus(window, cx);
            area.replace_and_mark_text_in_range(None, "日本😀", Some(2..4), window, cx);
            assert_eq!(area.marked_text_range(window, cx), Some(0..4));
            assert!(area.text().is_empty());
            assert_eq!(area.selected_range(), 0..0);
            assert_eq!(
                area.selected_text_range(false, window, cx).unwrap().range,
                2..4
            );
            assert_eq!(
                area.text_for_range(2..4, &mut None, window, cx).as_deref(),
                Some("😀")
            );
            area.replace_and_mark_text_in_range(None, "にほん", Some(3..3), window, cx);
        });
    });
    let marked = bench.shoot(draw.clone());
    let frame = marked
        .quads
        .iter()
        .find(|q| q.border == 1.0)
        .expect("Textarea の枠");
    let inside = inner(frame);
    let underline = marked.lines.first().expect("変換中の下線");
    let (descent, _) = bench.shape("日本", &sans(weight::REGULAR), text::MD);
    let (top, bottom) = face(underline, descent, text::MD);
    let mut placement = Row {
        name: "Textarea 変換中文字".into(),
        height: frame.bounds.size.height,
        l: underline.left - inside.origin.x,
        r: inside.origin.x + inside.size.width - underline.right,
        t: top - inside.origin.y,
        b: inside.origin.y + inside.size.height - bottom,
        problems: Vec::new(),
    };
    center_rules(&mut placement, false, true);
    if placement.height != line_height + 20.0 || (placement.l - 12.0).abs() > TOL_X {
        placement
            .problems
            .push("1行の高さか左の余白が設計と違う".into());
    }
    rows.push(placement);
    let command = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    bench
        .cx
        .simulate_keystrokes(&format!("{command}-enter escape {command}-a {command}-c"));
    assert!(events.borrow().is_empty(), "変換中に送信・取消しが出た");
    assert_eq!(parent_actions.get(), 0);
    bench.cx.update(|window, cx| {
        input.update(cx, |area, cx| {
            area.replace_text_in_range(None, "日本語", window, cx);
            assert_eq!(area.marked_text_range(window, cx), None);
            assert_eq!(area.text(), "日本語");
        });
    });
    bench
        .cx
        .simulate_keystrokes(&format!("{command}-a {command}-c"));
    bench.cx.update(|_, cx| {
        assert_eq!(input.read(cx).selected_range(), 0.."日本語".len());
        assert_eq!(
            cx.read_from_clipboard()
                .and_then(|item| item.text())
                .as_deref(),
            Some("日本語")
        );
    });
    assert_eq!(parent_actions.get(), 0);
    bench
        .cx
        .simulate_keystrokes(&format!("{command}-enter escape {command}-z"));
    assert_eq!(
        *events.borrow(),
        [
            TextareaEvent::Changed,
            TextareaEvent::Submit,
            TextareaEvent::Cancel,
            TextareaEvent::Changed,
        ]
    );
    assert!(
        bench
            .shoot(draw.clone())
            .quads
            .iter()
            .any(|q| q.border == 2.0)
    );
    bench.cx.update(|window, cx| {
        input.update(cx, |area, cx| {
            assert!(area.text().is_empty());
            area.set_text(
                "日本語の入力欄で横幅に合わせて折り返す。\n最後の行",
                window,
                cx,
            );
        });
    });
    // 末尾へ移動する set_text で欄が流れる。ホイールで先頭を表示し直す。
    let overflow = bench.shoot(draw.clone());
    let frame = overflow
        .quads
        .iter()
        .find(|q| q.border == 1.0)
        .expect("Textarea の枠");
    assert_eq!(frame.bounds.size.height, line_height * 2.0 + 20.0);
    let at = gpui::point(
        px(frame.bounds.origin.x + 15.0),
        px(frame.bounds.origin.y + 15.0),
    );
    let index_at = |bench: &mut Bench| {
        bench.cx.update(|window, cx| {
            input.update(cx, |area, cx| {
                area.character_index_for_point(at, window, cx).unwrap()
            })
        })
    };
    let before = index_at(bench);
    bench.cx.simulate_event(gpui::ScrollEvent {
        position: at,
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.0), px(240.0))),
        ..Default::default()
    });
    bench.cx.run_until_parked();
    assert!(before > 0);
    assert_eq!(index_at(bench), 0);
    bench.cx.update(|window, cx| {
        input.update(cx, |area, cx| {
            let range = 0..area.text().encode_utf16().count();
            let fragments = area.selection_bounds_for_range(range, Bounds::default(), window, cx);
            assert!(fragments.len() > 2, "折り返しで表示上の行が増えない");
            assert_eq!(fragments[1].top() - fragments[0].top(), px(line_height));
            let candidate = area
                .bounds_for_range(0..1, Bounds::default(), window, cx)
                .unwrap();
            assert_eq!(candidate.origin, fragments[0].origin);
        });
    });

    bench.cx.update(|window, cx| {
        input.update(cx, |area, cx| area.set_text("one two\nthree", window, cx));
    });
    bench.shoot(draw);
    let modifiers = gpui::Modifiers::default();
    let button = gpui::MouseButton::Left;
    bench.cx.simulate_event(gpui::MouseDownEvent {
        button,
        position: at,
        click_count: 2,
        ..Default::default()
    });
    assert_eq!(
        bench.cx.update(|_, cx| input.read(cx).selected_range()),
        0..3
    );
    let outside = at + gpui::point(px(60.0), px(line_height * 3.0));
    bench.cx.simulate_mouse_move(outside, button, modifiers);
    bench.cx.simulate_mouse_up(outside, button, modifiers);
    assert_eq!(
        bench.cx.update(|_, cx| input.read(cx).selected_range()),
        0..13
    );
}

fn textarea_editing_regressions(bench: &mut Bench) {
    let input = bench
        .cx
        .new(|cx| Textarea::new("コメント", cx).min_lines(1).max_lines(2));
    bench.cx.update(|window, cx| {
        input.update(cx, |area, cx| {
            area.focus_handle(cx).focus(window, cx);
            area.set_text("abc", window, cx);
        })
    });
    let draw = {
        let input = input.clone();
        move |_: &mut Window, _: &mut App| {
            div().w(px(180.0)).child(input.clone()).into_any_element()
        }
    };
    let initial = bench.shoot(draw.clone());
    let frame = initial
        .quads
        .iter()
        .find(|q| q.border == 1.0)
        .expect("Textarea の枠");
    let first_row = gpui::point(
        px(frame.bounds.origin.x + 14.0),
        px(frame.bounds.origin.y + 20.0),
    );
    bench.cx.update(|window, cx| {
        let old_end = input.update(cx, |area, cx| {
            area.bounds_for_range(3..3, Bounds::default(), window, cx)
                .unwrap()
                .origin
                .x
        });
        assert!(window.dispatch_keystroke(gpui::Keystroke::parse("d").unwrap(), cx));
        let end_key = if cfg!(target_os = "macos") {
            "cmd-right"
        } else {
            "end"
        };
        assert!(window.dispatch_keystroke(gpui::Keystroke::parse(end_key).unwrap(), cx));
        input.update(cx, |area, cx| {
            assert_eq!(area.text(), "abcd");
            assert_eq!(area.selected_range(), 4..4);
            let end = area
                .bounds_for_range(4..4, Bounds::default(), window, cx)
                .unwrap();
            assert!(end.origin.x > old_end, "描画前にも d の右端を返す");
            area.replace_and_mark_text_in_range(None, "にほん", None, window, cx);
            area.set_text("one two\nthree four", window, cx);
            assert_eq!(area.marked_text_range(window, cx), None);
            assert_eq!(area.text(), "one two\nthree four");
        });
    });
    bench.shoot(draw.clone());
    let second_row = first_row + gpui::point(px(8.0), px(line::body(text::MD)));
    let button = gpui::MouseButton::Left;
    for click_count in [3, 4] {
        bench.cx.simulate_event(gpui::MouseDownEvent {
            button,
            position: second_row,
            click_count,
            ..Default::default()
        });
        bench
            .cx
            .simulate_mouse_up(second_row, button, gpui::Modifiers::default());
        assert_eq!(
            bench.cx.update(|_, cx| input.read(cx).selected_range()),
            8..18
        );
    }
    bench.cx.update(|window, cx| {
        input.update(cx, |area, cx| {
            area.replace_and_mark_text_in_range(None, "日本", None, window, cx);
            // set_text と同様、クリックも次の描画を待たずに処理する。
        })
    });
    bench
        .cx
        .simulate_click(first_row, gpui::Modifiers::default());
    bench.cx.update(|window, cx| {
        input.update(cx, |area, cx| {
            assert_eq!(area.marked_text_range(window, cx), None);
            assert_eq!(area.text(), "one two\n日本");
            assert_eq!(area.selected_range(), 0..0);
        })
    });
    bench.cx.simulate_event(gpui::MouseDownEvent {
        button,
        position: first_row,
        click_count: 3,
        ..Default::default()
    });
    bench
        .cx
        .simulate_mouse_up(first_row, button, gpui::Modifiers::default());
    assert_eq!(
        bench.cx.update(|_, cx| input.read(cx).selected_range()),
        0..8
    );

    let disabled = bench.cx.new(|cx| {
        Textarea::new("保存済みコメント", cx)
            .min_lines(1)
            .max_lines(1)
            .disabled(true)
    });
    bench.cx.update(|window, cx| {
        disabled.update(cx, |area, cx| {
            area.set_text("first\nsecond\nthird", window, cx);
            assert!(!area.accepts_text_input(window, cx));
        })
    });
    bench.shoot({
        let disabled = disabled.clone();
        move |_, _| {
            div()
                .w(px(180.0))
                .child(disabled.clone())
                .into_any_element()
        }
    });
    let index_at = |bench: &mut Bench| {
        bench.cx.update(|window, cx| {
            disabled.update(cx, |area, cx| {
                area.character_index_for_point(first_row, window, cx)
            })
        })
    };
    assert_eq!(index_at(bench), Some(0));
    bench.cx.simulate_event(gpui::ScrollEvent {
        position: first_row,
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.0), px(-240.0))),
        ..Default::default()
    });
    bench.cx.run_until_parked();
    assert_eq!(index_at(bench), Some(13));
}

fn report(rows: &[Row]) -> ExitCode {
    println!("| 部品 | 高さ | l | r | t | b | dx | dy | |\n|---|--:|--:|--:|--:|--:|--:|--:|---|");
    let mut failed = 0;
    for row in rows {
        println!(
            "| {} | {} | {:.2} | {:.2} | {:.2} | {:.2} | {:+.2} | {:+.2} | {} |",
            row.name,
            row.height,
            row.l,
            row.r,
            row.t,
            row.b,
            row.dx(),
            row.dy(),
            if row.problems.is_empty() {
                "ok".to_string()
            } else {
                row.problems.join("。")
            }
        );
        if !row.problems.is_empty() {
            failed += 1;
        }
    }
    if failed > 0 {
        eprintln!("配置の検査：{failed} 件がずれている（DESIGN.md「余白と配置」）");
        return ExitCode::FAILURE;
    }
    println!("\n配置の検査：{} 件、ずれなし", rows.len());
    ExitCode::SUCCESS
}
