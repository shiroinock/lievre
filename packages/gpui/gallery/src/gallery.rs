//! The gallery window: the components on one page and the diff parts on another.
use gpui::{
    App, AppContext, Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled,
    Window, canvas, div, px,
};

use crate::samples;
use lievre_gpui::core::code::Position;
use lievre_gpui::core::line;
use lievre_gpui::core::syntax::{Language, Syntax};
use lievre_gpui::tokens::{self, radius, space, text, weight};
use lievre_gpui::ui::button::{Badge, Button, Size, Tone, Variant};
use lievre_gpui::ui::checkbox::{Checkbox, GutterCheckbox};
use lievre_gpui::ui::code_view::{CodeView, CodeViewEvent};
use lievre_gpui::ui::diff::{DiffView, Layout, layout_switch};
use lievre_gpui::ui::file_list::{FileList, FileListGroup, FileListItem, FileListRow};
use lievre_gpui::ui::kbd::Kbd;
use lievre_gpui::ui::tabs::{Tab, Tabs};
use lievre_gpui::ui::text::{Heading, HeadingSize, Text, TextSize};
use lievre_gpui::ui::tracked::Tracked;
use lievre_gpui::ui::unified::{UnifiedDiff, UnifiedDiffEvent};
use lievre_gpui::ui::{ActiveTheme, hsla, mono, sans, sans_palt};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Components,
    Diff,
    Code,
    Unified,
}

/// The file the code page shows (`--file`); the 9000-line sample when not given.
pub static CODE_FILE: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

impl Page {
    #[cfg(feature = "capture")]
    pub fn name(&self) -> &'static str {
        match self {
            Page::Components => "components",
            Page::Diff => "diff",
            Page::Code => "code",
            Page::Unified => "unified",
        }
    }
    pub fn size(&self) -> (f32, f32) {
        match self {
            Page::Components => (1200.0, 1000.0),
            Page::Diff => (1200.0, 840.0),
            Page::Code | Page::Unified => (1200.0, 760.0),
        }
    }
}

pub struct Gallery {
    pub page: Page,
    pub unified: Entity<DiffView>,
    pub split: Entity<DiffView>,
    /// The diff page's short and touching hunks (samples::short_hunks), in UnifiedDiff and in
    /// the split view.
    short: Option<(Entity<UnifiedDiff>, Entity<DiffView>)>,
    /// The code page's view, its file's name and language, and where it was last pressed.
    pub code: Option<Entity<CodeView>>,
    code_name: SharedString,
    code_language: Option<Language>,
    pressed: Option<Position>,
    /// The unified page's view (the 9000-line diff), and where it was last pressed.
    pub unified_diff: Option<Entity<UnifiedDiff>>,
    unified_pressed: Option<(Option<u32>, Option<u32>)>,
    /// The chosen tab of each tab list (components page), and the open file of the file list
    /// (unified page).
    tab: usize,
    file_tab: usize,
    many_tab: usize,
    file: usize,
}

impl Gallery {
    pub fn new(page: Page, cx: &mut Context<Self>) -> Self {
        let make = |layout: Layout, cx: &mut Context<Self>| {
            cx.new(|_| {
                let mut view = DiffView::new(samples::BASE, samples::HEAD);
                view.layout = layout;
                // The second hunk is marked as viewed, to show both band colors.
                if view.viewed.len() > 1 {
                    view.viewed[1] = true;
                }
                view
            })
        };
        let unified = make(Layout::Unified, cx);
        let split = make(Layout::Split, cx);
        let mut gallery = Self {
            page,
            unified,
            split,
            short: None,
            code: None,
            code_name: SharedString::default(),
            code_language: None,
            pressed: None,
            unified_diff: None,
            unified_pressed: None,
            tab: 1,
            file_tab: 0,
            many_tab: 14,
            file: 0,
        };
        if page == Page::Diff {
            gallery.open_short_hunks(cx);
        }
        if page == Page::Code {
            gallery.open_code(cx);
        }
        if page == Page::Unified {
            gallery.open_unified(cx);
        }
        gallery
    }

    /// The third hunk is marked as viewed: it touches the second, in the other color.
    fn open_short_hunks(&mut self, cx: &mut Context<Self>) {
        let diff = samples::short_hunks();
        let mut viewed = vec![false; diff.hunks.len()];
        viewed[2] = true;
        let unified = cx.new(|cx| {
            let mut view = UnifiedDiff::new(diff.clone(), cx);
            view.show_hunks(true, cx);
            view.set_viewed(viewed.clone(), cx);
            view
        });
        let split = cx.new(|_| {
            let mut view = DiffView::from_diff(diff);
            view.layout = Layout::Split;
            view.viewed = viewed;
            view
        });
        self.short = Some((unified, split));
    }

    /// The 9000-line diff in UnifiedDiff, colored from both files.
    fn open_unified(&mut self, cx: &mut Context<Self>) {
        let t = std::time::Instant::now();
        let (base, head, diff) = samples::long_diff();
        let rows = diff.rows.len();
        let hunks = diff.hunks.len();
        let view = cx.new(|cx| UnifiedDiff::new(diff, cx));
        crate::measure::note(&format!(
            "{rows} 行・{hunks} hunk の差分を組んだ（{:.0} ms）",
            t.elapsed().as_secs_f64() * 1000.0
        ));
        let t = std::time::Instant::now();
        let syntax = Syntax::new(Language::TypeScript);
        view.update(cx, |v, cx| v.highlight(&base, &head, &syntax, cx));
        crate::measure::note(&format!(
            "base と head を色分けした（{:.0} ms）",
            t.elapsed().as_secs_f64() * 1000.0
        ));
        cx.subscribe(&view, |this, _, event, cx| {
            if let UnifiedDiffEvent::Pressed { old, new, .. } = event {
                this.unified_pressed = Some((*old, *new));
                cx.notify();
            }
        })
        .detach();
        self.unified_diff = Some(view);
    }

    fn open_code(&mut self, cx: &mut Context<Self>) {
        let (name, source) = match CODE_FILE.get() {
            Some(path) => (
                path.display().to_string(),
                std::fs::read_to_string(path).unwrap_or_else(|e| format!("読めない：{e}")),
            ),
            None => ("sample.ts".to_string(), samples::long_ts()),
        };
        let t = std::time::Instant::now();
        let language = Language::from_path(&name);
        let syntax = language.map(Syntax::new);
        let view = cx.new(|cx| CodeView::new(&source, syntax.as_ref(), cx));
        crate::measure::note(&format!(
            "{} 行を読んで色分けした（{:?}、{:.0} ms）",
            view.read(cx).line_count(),
            language,
            t.elapsed().as_secs_f64() * 1000.0
        ));
        cx.subscribe(&view, |this, _, event, cx| {
            let CodeViewEvent::Pressed { position, .. } = event;
            this.pressed = Some(*position);
            cx.notify();
        })
        .detach();
        self.code_name = name.into();
        self.code_language = language;
        self.code = Some(view);
    }

    /// Scrolls the diffs so the second hunk starts above the top edge: its checkbox and "+"
    /// are then shown stuck to the top (the sticky behaviour, in a still image).
    #[cfg(feature = "capture")]
    pub fn scroll(views: &[Entity<DiffView>], cx: &mut App) {
        for view in views {
            view.update(cx, |this, _| {
                if this.diff.hunks.len() < 2 {
                    return;
                }
                let start = this.band(1).start;
                let state = this.scroll.0.borrow();
                let handle = state.base_handle.clone();
                drop(state);
                handle.set_offset(gpui::point(
                    px(0.0),
                    -px((start as f32 + 2.0) * lievre_gpui::ui::diff::ROW),
                ));
            });
        }
    }
}

fn panel(title: &'static str, cx: &App) -> gpui::Div {
    let p = cx.palette();
    div()
        .flex()
        .flex_col()
        .gap(px(space::S3))
        .p(px(cx.theme().density.panel_padding))
        .bg(hsla(p.surface))
        .border_1()
        .border_color(hsla(p.border))
        .rounded(px(radius::LG))
        .child(
            div()
                .font(sans(weight::BOLD))
                .text_size(px(text::XS))
                .line_height(px(line::body(text::XS)))
                .text_color(hsla(p.muted))
                .child(title),
        )
}

/// The files of the file list sample: group, name, directory, progress.
const FILES: &[(&str, &str, &str, &str)] = &[
    ("PR", "sample.ts", "src", "0/180"),
    ("PR", "marks.rb", "app/models", "1/3"),
    (
        "PR",
        "review_controller.rb",
        "app/controllers/api/v1/reviews",
        "済",
    ),
    ("PR", "README.md", "", "済"),
    ("PR", "use_keyboard_navigation.test.tsx", "src/hooks", "0/4"),
    ("開いた", "base.rb", "lib/x", ""),
];

/// L5: the file list of the left strip, by groups. Pressing a row (or ↑ ↓) chooses it (the 4th
/// row is drawn with the focus ring, for the capture; the long name gives way to its progress).
fn file_list(gallery: &Gallery, view: Entity<Gallery>, cx: &App) -> impl IntoElement {
    let p = cx.palette();
    let mut rows: Vec<FileListRow> = Vec::new();
    let mut group = "";
    for (i, (g, name, dir, progress)) in FILES.iter().enumerate() {
        if *g != group {
            group = g;
            let count = FILES.iter().filter(|f| f.0 == *g).count();
            rows.push(FileListGroup::new(*g).count(count).into());
        }
        let mut item = FileListItem::new(*name).directory(*dir);
        if !progress.is_empty() {
            item = item.progress(*progress);
        }
        if i == 3 {
            item = item.show_focus();
        }
        rows.push(item.into());
    }
    div()
        .flex_none()
        .w(px(280.0))
        .py(px(space::S1))
        .bg(hsla(p.surface))
        .border_1()
        .border_color(hsla(p.border))
        .rounded(px(radius::MD))
        .overflow_hidden()
        .child(
            FileList::new("files", rows, Some(gallery.file)).on_select(move |i, _, cx| {
                view.update(cx, |this, cx| {
                    this.file = i;
                    cx.notify();
                })
            }),
        )
}

fn components(gallery: &Gallery, view: Entity<Gallery>, cx: &App) -> impl IntoElement {
    let p = *cx.palette();
    let narrow = |width: f32, content: &'static str| {
        div()
            .w(px(width))
            .border_l_1()
            .border_r_1()
            .border_color(hsla(p.border_strong))
            .child(Text::new(content))
    };
    let left = div()
        .flex()
        .flex_col()
        .gap(px(space::S4))
        .w(px(560.0))
        .child(
            panel("見出し", cx)
                .child(
                    Heading::new("差分を全文で読む")
                        .level(2)
                        .size(HeadingSize::Title),
                )
                .child(Heading::new("hunk の溝と見た印").level(3))
                .child(
                    Heading::new("1列と左右を切り替える")
                        .level(4)
                        .size(HeadingSize::Subsection),
                )
                .child(
                    Heading::new("外観は OS に従う")
                        .level(5)
                        .size(HeadingSize::Minor),
                ),
        )
        .child(
            panel("段落", cx)
                .child(Text::new(samples::PARAGRAPH))
                .child(Text::new(samples::MIXED))
                .child(
                    Text::new("補助の文は 12px で、行の高さは 20px。")
                        .size(TextSize::Small)
                        .muted(),
                ),
        )
        .child(
            panel("ボタン", cx)
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(space::S3))
                        .child(Button::new("b1", "送る").variant(Variant::Primary))
                        .child(Button::new("b2", "コメント"))
                        .child(Button::new("b3", "開く").variant(Variant::Ghost))
                        .child(Button::new("b4", "取消").variant(Variant::Danger))
                        .child(Button::new("b5", "下書きへ").disabled(true)),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(space::S3))
                        .items_center()
                        .child(
                            Button::new("b6", "送る")
                                .variant(Variant::Primary)
                                .size(Size::Sm),
                        )
                        .child(Button::new("b7", "戻る").size(Size::Sm))
                        .child(Button::new("b8", "フォーカス").show_focus())
                        .child(Badge::new("下書き 1"))
                        .child(Badge::new("PR 外"))
                        .child(Badge::new("ruby-lsp ✓").tone(Tone::Success)),
                ),
        )
        .child(checks(cx));
    let right = div()
        .flex()
        .flex_col()
        .gap(px(space::S4))
        .flex_1()
        // Without it a long row (the 18 tabs) widens the column instead of scrolling.
        .min_w_0()
        .child(
            panel("タブ", cx)
                .child(
                    Tabs::new(
                        "tabs",
                        vec![Tab::new("概要"), Tab::new("差分"), Tab::new("コメント")],
                        gallery.tab,
                    )
                    .on_select({
                        let view = view.clone();
                        move |i, _, cx| {
                            view.update(cx, |this, cx| {
                                this.tab = i;
                                cx.notify();
                            })
                        }
                    }),
                )
                .child(
                    Tabs::new(
                        "file-tabs",
                        vec![
                            Tab::new("a.rb").progress("1/3"),
                            Tab::new("b.rb").progress("0/2"),
                            Tab::new("c.rb").progress("済"),
                            Tab::new("lib/x.rb").badge("PR 外").group_start(),
                        ],
                        gallery.file_tab,
                    )
                    .on_select({
                        let view = view.clone();
                        move |i, _, cx| {
                            view.update(cx, |this, cx| {
                                this.file_tab = i;
                                cx.notify();
                            })
                        }
                    }),
                )
                // 18 files (a large PR): the row scrolls sideways and the chosen tab is in view.
                .child(
                    Tabs::new(
                        "many-tabs",
                        (1..=18)
                            .map(|i| {
                                Tab::new(format!("file{i}.rb")).progress(if i % 4 == 0 {
                                    "済".to_string()
                                } else {
                                    format!("0/{}", i % 3 + 1)
                                })
                            })
                            .collect(),
                        gallery.many_tab,
                    )
                    .on_select({
                        let view = view.clone();
                        move |i, _, cx| {
                            view.update(cx, |this, cx| {
                                this.many_tab = i;
                                cx.notify();
                            })
                        }
                    }),
                ),
        )
        .child(
            panel("禁則と字詰め", cx)
                .child(
                    div()
                        .flex()
                        .gap(px(space::S4))
                        .child(narrow(13.0 * 16.0, samples::KINSOKU))
                        .child(narrow(9.0 * 16.0, samples::KINSOKU)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(space::S1))
                        .child(
                            div()
                                .font(sans_palt(weight::BOLD))
                                .text_size(px(text::XL))
                                .line_height(px(line::tight(text::XL)))
                                .text_color(hsla(p.text))
                                .child(Tracked::new(
                                    samples::HEADING_PALT,
                                    tokens::line::TRACKING_HEADING,
                                )),
                        )
                        .child(
                            div()
                                .font(sans(weight::BOLD))
                                .text_size(px(text::XL))
                                .line_height(px(line::tight(text::XL)))
                                .text_color(hsla(p.text))
                                .child(samples::HEADING_PALT),
                        )
                        .child(
                            Text::new("上は palt と字間あり、下はなし。")
                                .size(TextSize::Small)
                                .muted(),
                        ),
                )
                .child({
                    let line = "本文と等幅：3f9c2e1 12:04 差分が並ぶ";
                    let start = line.find('3').unwrap();
                    let end = line.find("が並ぶ").unwrap();
                    Text::new(line).mono(start..end)
                }),
        )
        .child(panel("下の帯", cx).child(status_bar(cx)));
    div().flex().gap(px(space::S4)).child(left).child(right)
}

/// Checkbox, the gutter's GutterCheckbox (L10) and Kbd. The gutter boxes have no visible
/// label; their names (the hunk's range) are read by screen readers.
fn checks(cx: &App) -> impl IntoElement {
    let p = cx.palette();
    let key = |keys: &[&'static str], what: &'static str| {
        div()
            .flex()
            .items_center()
            .gap(px(space::S1))
            .children(keys.iter().map(|k| Kbd::new(*k)))
            .child(
                div()
                    .ml(px(space::S1))
                    .text_size(px(text::SM))
                    .text_color(hsla(p.muted))
                    .child(what),
            )
    };
    panel("チェックとキー", cx)
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_x(px(space::S6))
                .gap_y(px(space::S2))
                .child(Checkbox::new("c1", "見た hunk を隠す"))
                .child(Checkbox::new("c2", "PR 外も開く").checked(true))
                .child(Checkbox::new("c3", "下書きを残す").disabled(true))
                .child(
                    Checkbox::new("c4", "入りのまま固定")
                        .checked(true)
                        .disabled(true),
                )
                .child(Checkbox::new("c5", "フォーカス").show_focus()),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(space::S4))
                .child(
                    div()
                        .flex()
                        .bg(hsla(p.surface_sunken))
                        .rounded(px(radius::SM))
                        .child(GutterCheckbox::new("g1", "12〜14 行の hunk"))
                        .child(GutterCheckbox::new("g2", "20〜21 行の hunk").checked(true))
                        .child(GutterCheckbox::new("g4", "40 行の hunk").show_focus()),
                )
                .child(key(&["j", "k"], "次・前の hunk"))
                .child(key(&["Space"], "見た"))
                .child(key(&["⌃-"], "戻る")),
        )
}

impl Gallery {
    /// Scrolls the code into the middle of the file and selects a few lines across a template
    /// string, so a capture shows the colors under the selection too.
    #[cfg(feature = "capture")]
    pub fn select_sample(code: &Entity<CodeView>, cx: &mut App) {
        use lievre_gpui::core::code::Selection;
        code.update(cx, |view, cx| {
            view.scroll_to_line(4500, cx);
            view.select(
                Some(Selection {
                    anchor: Position::new(4503, 9),
                    head: Position::new(4505, 20),
                }),
                cx,
            );
        });
    }

    /// CodeView over the whole file, with the file's name, its size and where it was pressed.
    fn code_page(&self, cx: &App) -> impl IntoElement {
        let p = cx.palette();
        let Some(view) = self.code.clone() else {
            return div();
        };
        let lines = view.read(cx).line_count();
        let info = format!(
            "{} · {} 行 · {}",
            self.code_name,
            lines,
            self.code_language
                .map(|l| format!("{l:?}"))
                .unwrap_or_else(|| "色分けなし".into())
        );
        let pressed = self
            .pressed
            .map(|at| {
                // column is a byte; show the characters before it, as an editor counts.
                let chars = view
                    .read(cx)
                    .line(at.line)
                    .map_or(0, |l| l.get(..at.column).map_or(0, |t| t.chars().count()));
                format!("押した位置：{} 行 {} 字目", at.line + 1, chars + 1)
            })
            .unwrap_or_else(|| "押した位置：なし".into());
        let key = if cfg!(target_os = "macos") {
            "⌘C"
        } else {
            "Ctrl+C"
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(space::S3))
            .child(
                div()
                    .font(mono(weight::REGULAR))
                    .text_size(px(text::MONO_MIN))
                    .text_color(hsla(p.muted))
                    .child(info),
            )
            .child(div().flex_1().min_h_0().child(view))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(space::S2))
                    .text_size(px(text::SM))
                    .text_color(hsla(p.muted))
                    .child(pressed)
                    .child(div().w(px(space::S2)))
                    .child(Kbd::new(key))
                    .child("コピー"),
            )
    }
}

impl Gallery {
    /// Scrolls the diff to a rewritten line and selects across it, for the capture.
    #[cfg(feature = "capture")]
    pub fn select_unified_sample(view: &Entity<UnifiedDiff>, cx: &mut App) {
        use lievre_gpui::core::code::Selection;
        view.update(cx, |view, cx| {
            // fn307: its return line is rewritten (a deleted and an added row).
            let Some(row) = view.diff().row_of_old(307 * 3 + 2) else {
                return;
            };
            view.scroll_to_line(row.saturating_sub(4), cx);
            view.select(
                Some(Selection {
                    anchor: Position::new(row + 1, 2),
                    head: Position::new(row + 2, 1),
                }),
                cx,
            );
        });
    }

    /// The file list on the left and UnifiedDiff over the 9000-line diff, with its size and
    /// where it was pressed.
    fn unified_page(&self, view: Entity<Gallery>, cx: &App) -> impl IntoElement {
        let p = cx.palette();
        let Some(diff) = self.unified_diff.clone() else {
            return div();
        };
        let (rows, hunks) = {
            let v = diff.read(cx);
            (v.row_count(), v.diff().hunks.len())
        };
        let info = format!("sample.ts · {rows} 行 · {hunks} hunk · TypeScript");
        let side = |n: Option<u32>| n.map_or("なし".to_string(), |n| format!("{n} 行"));
        let pressed = self
            .unified_pressed
            .map(|(old, new)| format!("押した行：base {} · head {}", side(old), side(new)))
            .unwrap_or_else(|| "押した行：なし".into());
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(space::S3))
            .child(
                div()
                    .font(mono(weight::REGULAR))
                    .text_size(px(text::MONO_MIN))
                    .text_color(hsla(p.muted))
                    .child(info),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap(px(space::S4))
                    .child(file_list(self, view, cx))
                    .child(div().flex_1().min_w_0().child(diff)),
            )
            .child(
                div()
                    .text_size(px(text::SM))
                    .text_color(hsla(p.muted))
                    .child(pressed),
            )
    }
}

/// One-line and touching hunks, in both views: every row is in view.
fn short_hunks(
    unified: Entity<UnifiedDiff>,
    split: Entity<DiffView>,
    cx: &App,
) -> impl IntoElement {
    let rows = unified.read(cx).row_count() as f32;
    let column = |title: &'static str, view: gpui::AnyElement| {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(space::S3))
            .child(Heading::new(title).level(2).size(HeadingSize::Minor))
            .child(
                div()
                    .h(px(rows * lievre_gpui::ui::diff::ROW + 2.0))
                    .child(view),
            )
    };
    div()
        .flex()
        .gap(px(space::S4))
        .child(column(
            "1行の hunk（UnifiedDiff）",
            unified.into_any_element(),
        ))
        .child(column("1行の hunk（試作の左右）", split.into_any_element()))
}

/// L6: names and short marks, no sentences.
fn status_bar(cx: &App) -> impl IntoElement {
    let p = cx.palette();
    let sep = || div().text_color(hsla(p.subtle)).child("·");
    div()
        .flex()
        .gap(px(space::S2))
        .px(px(space::S3))
        .h(px(28.0))
        .items_center()
        .bg(hsla(p.surface_sunken))
        .rounded(px(radius::SM))
        .font(mono(weight::REGULAR))
        .text_size(px(text::MONO_MIN))
        .text_color(hsla(p.muted))
        .child(
            div()
                .flex()
                .gap(px(space::S1))
                .child("ruby-lsp")
                .child(div().text_color(hsla(p.success)).child("✓")),
        )
        .child(sep())
        .child("ts-ls off")
        .child(sep())
        .child("3f9c2e1")
        .child(sep())
        .child("⌃- 戻る")
}

impl Render for Gallery {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let p = theme.palette();
        let header = div()
            .flex()
            .items_center()
            .gap(px(space::S3))
            .child(Heading::new("lievre · GPUI").level(1))
            .child(Badge::new(format!("scheme {}", theme.scheme.name)))
            .child(Badge::new(theme.mode.name()));
        let body = match self.page {
            Page::Components => components(self, cx.entity(), cx).into_any_element(),
            Page::Diff => {
                let column = |title: &'static str, view: Entity<DiffView>, cx: &App| {
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(space::S3))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(Heading::new(title).level(2).size(HeadingSize::Minor))
                                .child(layout_switch(view.clone(), cx)),
                        )
                        .child(
                            div()
                                .h(px(10.0 * lievre_gpui::ui::diff::ROW + 2.0))
                                .child(view),
                        )
                };
                let note = Text::new("hunk の上端が画面の外でも、チェックと + は上端に貼りつく。")
                    .size(TextSize::Small)
                    .muted();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::S4))
                    .child(
                        div()
                            .flex()
                            .gap(px(space::S4))
                            .child(column("1列", self.unified.clone(), cx))
                            .child(column("左右", self.split.clone(), cx)),
                    )
                    .child(note)
                    .children(
                        self.short.as_ref().map(|(unified, split)| {
                            short_hunks(unified.clone(), split.clone(), cx)
                        }),
                    )
                    .into_any_element()
            }
            Page::Code => self.code_page(cx).into_any_element(),
            Page::Unified => self.unified_page(cx.entity(), cx).into_any_element(),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(space::S4))
            .p(px(space::S6))
            .bg(hsla(p.bg))
            .font(sans(weight::REGULAR))
            .text_color(hsla(p.text))
            .child(header)
            .child(body)
            // Notes the first frame for --measure.
            .child(
                canvas(|_, _, _| {}, |_, _, _, cx| crate::measure::painted(cx))
                    .absolute()
                    .size_0(),
            )
    }
}
