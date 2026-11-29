//! `--report`: measures what lievre-gpui claims, with GPUI's own text system, and prints Markdown.
//! Text is shaped in an offscreen window, the same path the components paint with.
use gpui::{
    App, AppContext, Bounds, Font, SharedString, TextRun, Window, WindowBounds, WindowOptions,
    point, px, size,
};

use crate::samples;
use lievre_gpui::core::{kinsoku, line, rules};
use lievre_gpui::tokens::{self, text, weight};
use lievre_gpui::ui::{mono, sans};

struct Empty;
impl gpui::Render for Empty {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        gpui::div()
    }
}

pub fn run(cx: &mut App) {
    let bounds = Bounds {
        origin: point(px(-10000.0), px(-10000.0)),
        size: size(px(100.0), px(100.0)),
    };
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        focus: false,
        show: false,
        ..Default::default()
    };
    let handle = cx
        .open_window(options, |_, cx| cx.new(|_| Empty))
        .expect("窓を開けない");
    handle
        .update(cx, |_, window, cx| {
            let mut out = String::new();
            out.push_str("# lievre-gpui の測定\n\n`lievre-gpui-gallery --report` が書き出したもの。手で直さない。\n\n");
            fonts(&mut out, window, cx);
            metrics(&mut out, window);
            breaks(&mut out, window);
            out.push_str("## コントラスト\n\n`packages/tokens/contrast-rules.json` の組（と `src/core/rules.rs` の案のトークンの組）を、配色とテーマごとに測った（WCAG 2.x）。太字は下限に届かないもの。\n\n");
            out.push_str(&rules::report(tokens::SCHEMES));
            print!("{out}");
        })
        .ok();
}

fn run_of(font: &Font, len: usize) -> TextRun {
    TextRun {
        len,
        font: font.clone(),
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

fn families(
    window: &Window,
    cx: &App,
    font: &Font,
    size: f32,
    content: &str,
) -> Vec<(String, String)> {
    let line = window.text_system().shape_line(
        SharedString::from(content.to_string()),
        px(size),
        &[run_of(font, content.len())],
        None,
    );
    let mut out: Vec<(String, String)> = Vec::new();
    for run in &line.runs {
        // Fonts CoreText picks from the cascade list have no Font in GPUI's table.
        let family = cx
            .text_system()
            .get_font_for_id(run.font_id)
            .map(|f| f.family.to_string())
            .unwrap_or("（cascade）".into());
        let start = run.glyphs.first().map_or(0, |g| g.index);
        let end = run.glyphs.last().map_or(0, |g| {
            g.index
                + content[g.index..]
                    .chars()
                    .next()
                    .map_or(0, |c| c.len_utf8())
        });
        let piece = content[start..end].to_string();
        match out.last_mut() {
            Some((f, p)) if *f == family => p.push_str(&piece),
            _ => out.push((family, piece)),
        }
    }
    out
}

fn fonts(out: &mut String, window: &Window, cx: &App) {
    let names = cx.text_system().all_font_names();
    out.push_str("## 書体\n\n");
    for family in ["Lievre Sans", "Lievre Term JP"] {
        let ok = names.iter().any(|n| n == family);
        out.push_str(&format!(
            "- `{family}`：{}\n",
            if ok {
                "読めた"
            } else {
                "**無い**（システムの書体で描く）"
            }
        ));
    }
    out.push_str(
        "\n和文と欧文の切り替え（shape した run ごとの書体）：\n\n| 指定 | run |\n|---|---|\n",
    );
    let mut latin_first = sans(weight::REGULAR);
    latin_first.family = "Menlo".into();
    let cases = [
        ("Lievre Sans → …", sans(weight::REGULAR), samples::MIXED),
        (
            "Lievre Term JP → …",
            mono(weight::REGULAR),
            "hunk 3/11 見た 12:04",
        ),
        ("Menlo → Lievre Sans → …", latin_first, samples::MIXED),
    ];
    for (label, font, content) in cases {
        let runs = families(window, cx, &font, text::BASE, content)
            .into_iter()
            .map(|(f, p)| format!("`{f}`「{}」", p.trim()))
            .collect::<Vec<_>>()
            .join(" ");
        out.push_str(&format!("| {label} | {runs} |\n"));
    }
    out.push('\n');
}

fn metrics(out: &mut String, window: &Window) {
    out.push_str("## 行の高さと字面の中央\n\nGPUI は行の箱の上下に (行の高さ − ascent − descent) / 2 を置く（CSS の半行送りと同じ）。日本語の字面の枠（-0.12〜0.88em）の中央はベースラインの 0.38em 上。その中央と行の箱の中央の差を測った（DESIGN.md「余白と配置」4 の基準は 0.8px 以内）。\n\n");
    out.push_str("| 書体 | 字の大きさ | 行の高さ | ascent | descent | 中央の差 |\n|---|--:|--:|--:|--:|--:|\n");
    let ts = window.text_system();
    let cases = [
        (
            "Lievre Sans",
            sans(weight::REGULAR),
            text::BASE,
            line::body(text::BASE),
        ),
        (
            "Lievre Sans",
            sans(weight::REGULAR),
            text::MD,
            line::body(text::MD),
        ),
        (
            "Lievre Sans（操作）",
            sans(weight::BOLD),
            text::MD,
            line::tight(text::MD),
        ),
        (
            "Lievre Sans（見出し）",
            sans(weight::BOLD),
            text::XL,
            line::tight(text::XL),
        ),
        (
            "Lievre Term JP",
            mono(weight::REGULAR),
            text::MONO_MIN,
            line::body(text::MONO_MIN),
        ),
    ];
    for (name, font, size, lh) in cases {
        let id = ts.resolve_font(&font);
        let ascent = f32::from(ts.ascent(id, px(size)));
        // font-kit gives the descent as a negative number; the line layout uses its size.
        let descent = f32::from(ts.descent(id, px(size))).abs();
        let baseline = (lh - ascent - descent) / 2.0 + ascent;
        let center = baseline - 0.38 * size;
        out.push_str(&format!(
            "| {name} | {size} | {lh} | {:.3}em | {:.3}em | {:+.2}px |\n",
            ascent / size,
            descent / size,
            center - lh / 2.0
        ));
    }
    out.push('\n');
}

/// Lines as laid out at `width` by GPUI's wrapper.
pub fn wrap(window: &Window, content: &str, size: f32, width: f32) -> Vec<String> {
    let font = sans(weight::REGULAR);
    let lines = window
        .text_system()
        .shape_text(
            SharedString::from(content.to_string()),
            px(size),
            &[run_of(&font, content.len())],
            Some(px(width)),
            None,
        )
        .expect("shape できない");
    let mut out = Vec::new();
    for line in lines.iter() {
        let layout = &line.unwrapped_layout;
        let mut start = 0;
        for b in line.wrap_boundaries.iter() {
            let at = layout.runs[b.run_ix].glyphs[b.glyph_ix].index;
            out.push(line.text[start..at].to_string());
            start = at;
        }
        out.push(line.text[start..].to_string());
    }
    out
}

fn breaks(out: &mut String, window: &Window) {
    out.push_str("## 折り返しと禁則\n\n段落を 16px で、幅を 96px から 480px まで 4px ずつ変えて GPUI に折り返させ、行頭禁則（`、。」ー` と小書きの仮名など）と行末禁則（`「（` など）を `src/core/kinsoku.rs` で数えた。\n\n");
    out.push_str("| 文 | 幅の数 | 禁則を破った幅 | 例 |\n|---|--:|--:|---|\n");
    let texts = [
        ("段落", samples::PARAGRAPH),
        ("禁則の試し", samples::KINSOKU),
        ("和欧混植", samples::MIXED),
    ];
    for (name, content) in texts {
        let mut widths = 0;
        let mut broken = 0;
        let mut example = String::new();
        let mut width = 96.0;
        while width <= 480.0 {
            widths += 1;
            let lines = wrap(window, content, text::BASE, width);
            let refs: Vec<&str> = lines.iter().map(|s| s.as_str()).collect();
            let v = kinsoku::check(&refs);
            if !v.is_empty() {
                broken += 1;
                if example.is_empty() {
                    let first = &v[0];
                    example = format!(
                        "{}px：{}の「{}」（{}）",
                        width,
                        if first.at_start { "行頭" } else { "行末" },
                        first.char,
                        lines
                            .iter()
                            .map(|l| format!("`{}`", l.trim()))
                            .collect::<Vec<_>>()
                            .join(" / ")
                    );
                }
            }
            width += 4.0;
        }
        out.push_str(&format!(
            "| {name} | {widths} | {broken} | {} |\n",
            if example.is_empty() {
                "なし".into()
            } else {
                example
            }
        ));
    }
    out.push_str("\n208px（13字）での折り返し：\n\n```text\n");
    for l in wrap(window, samples::KINSOKU, text::BASE, 208.0) {
        out.push_str(&l);
        out.push('\n');
    }
    out.push_str("```\n\n");
}
