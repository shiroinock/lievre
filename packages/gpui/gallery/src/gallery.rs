//! The gallery window: the components on one page and the diff parts on another.
use std::rc::Rc;

use gpui::{
    App, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, Window, canvas, div, point, px,
};

use crate::samples;
use lievre_gpui::core::code::Position;
use lievre_gpui::core::diff::{self, FileDiff};
use lievre_gpui::core::line;
use lievre_gpui::core::syntax::{Language, Syntax};
use lievre_gpui::tokens::{self, radius, space, text, weight};
use lievre_gpui::ui::banner::Banner;
use lievre_gpui::ui::button::{Badge, Button, Size, Tone, Variant};
use lievre_gpui::ui::checkbox::{Checkbox, GutterCheckbox};
use lievre_gpui::ui::code_view::{CodeView, CodeViewEvent};
use lievre_gpui::ui::composer::{Composer, ComposerEvent, ComposerOptions};
use lievre_gpui::ui::diff::{Block, BlockSide};
use lievre_gpui::ui::file_list::{FileList, FileListGroup, FileListItem, FileListRow};
use lievre_gpui::ui::kbd::Kbd;
use lievre_gpui::ui::markdown::MarkdownText;
use lievre_gpui::ui::popover::Popover;
use lievre_gpui::ui::prose_view::{ProseView, ProseViewEvent};
use lievre_gpui::ui::segmented::SegmentedControl;
use lievre_gpui::ui::split::{Side, SplitDiff, SplitDiffEvent};
use lievre_gpui::ui::status_bar::{KeyHint, StatusBar, StatusItem};
use lievre_gpui::ui::tabs::{Tab, Tabs};
use lievre_gpui::ui::text::{Heading, HeadingSize, Text, TextSize};
use lievre_gpui::ui::textarea::Textarea;
use lievre_gpui::ui::thread_card::{ThreadCard, ThreadCardEvent};
use lievre_gpui::ui::tracked::Tracked;
use lievre_gpui::ui::unified::{UnifiedDiff, UnifiedDiffEvent};
use lievre_gpui::ui::{ActiveTheme, hsla, mono, sans, sans_palt};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Components,
    Popover,
    Diff,
    Code,
    Unified,
    Split,
    Prose,
    ProseLong,
    Thread,
    Composer,
    Table,
}

/// The file the code page shows (`--file`); the 9000-line sample when not given.
pub static CODE_FILE: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

impl Page {
    #[cfg(feature = "capture")]
    pub fn name(&self) -> &'static str {
        match self {
            Page::Components => "components",
            Page::Popover => "popover",
            Page::Diff => "diff",
            Page::Code => "code",
            Page::Unified => "unified",
            Page::Split => "split",
            Page::Prose => "prose",
            Page::ProseLong => "prose-long",
            Page::Thread => "thread",
            Page::Composer => "composer",
            Page::Table => "table",
        }
    }
    pub fn size(&self) -> (f32, f32) {
        match self {
            Page::Components => (1200.0, 1040.0),
            Page::Popover => (640.0, 440.0),
            Page::Diff => (1200.0, 840.0),
            Page::Code | Page::Unified | Page::Split => (1200.0, 760.0),
            Page::Prose | Page::ProseLong => (800.0, 680.0),
            Page::Thread => (1200.0, 860.0),
            Page::Composer => (1000.0, 920.0),
            Page::Table => (1100.0, 920.0),
        }
    }
}

/// How a diff is shown: the choices of the 1列｜左右 switch, in its order.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Unified,
    Split,
}

fn review_blocks(after: usize) -> Vec<Block> {
    [
        (
            "thread",
            BlockSide::Right,
            72.0,
            "差分の確認",
            "書き込みの完了を確認したい。",
        ),
        (
            "reply",
            BlockSide::Both,
            64.0,
            "返信を書く",
            "コメントを入力…",
        ),
    ]
    .into_iter()
    .map(|(id, side, height, title, text)| Block {
        after,
        id: id.into(),
        height,
        side,
        render: Rc::new(move |_, cx| {
            let p = cx.palette();
            div()
                .size_full()
                .p(px(space::S2))
                .child(
                    div()
                        .size_full()
                        .px(px(space::S3))
                        .py(px(space::S1))
                        .rounded(px(radius::SM))
                        .border_1()
                        .border_color(hsla(p.border))
                        .bg(hsla(p.surface))
                        .child(Text::new(title).size(TextSize::Small))
                        .child(Text::new(text).size(TextSize::Small).muted()),
                )
                .into_any_element()
        }),
    })
    .collect()
}

/// One file's diff, shown in one column or side by side. The view of a layout is made the first
/// time it is chosen, and takes the "viewed" marks of the one shown before.
pub struct Switched {
    diff: FileDiff,
    /// The base and head to color the views with (none: one color).
    files: Option<(String, String)>,
    pub layout: Layout,
    pub unified: Option<Entity<UnifiedDiff>>,
    pub split: Option<Entity<SplitDiff>>,
    viewed: Vec<bool>,
}

impl Switched {
    fn new(diff: FileDiff, files: Option<(String, String)>, viewed: Vec<bool>) -> Self {
        Self {
            diff,
            files,
            layout: Layout::Unified,
            unified: None,
            split: None,
            viewed,
        }
    }

    /// Shows `layout`, with the marks as they are now.
    fn show(&mut self, layout: Layout, cx: &mut Context<Gallery>) {
        self.viewed = match self.layout {
            Layout::Unified => self.unified.as_ref().map(|v| v.read(cx).viewed().to_vec()),
            Layout::Split => self.split.as_ref().map(|v| v.read(cx).viewed().to_vec()),
        }
        .unwrap_or_else(|| self.viewed.clone());
        self.layout = layout;
        let viewed = self.viewed.clone();
        let blocks = || {
            self.diff
                .hunks
                .first()
                .map_or_else(Vec::new, |hunk| review_blocks(hunk.rows.start))
        };
        match layout {
            Layout::Unified => {
                if let Some(view) = &self.unified {
                    view.update(cx, |v, cx| v.set_viewed(viewed, cx));
                    return;
                }
                let diff = self.diff.clone();
                let blocks = blocks();
                let view = cx.new(|cx| {
                    let mut v = UnifiedDiff::new(diff, cx);
                    v.show_hunks(true, cx);
                    v.set_comment_label("この hunk にコメントを書く", cx);
                    v.set_blocks(blocks, cx);
                    v.set_viewed(viewed, cx);
                    v
                });
                crate::measure::note("1列の差分を組んだ");
                if let Some((base, head)) = &self.files {
                    let syntax = Syntax::new(Language::TypeScript);
                    view.update(cx, |v, cx| v.highlight(base, head, &syntax, cx));
                    crate::measure::note("base と head を色分けした");
                }
                cx.subscribe(&view, |this, view, event, cx| match *event {
                    UnifiedDiffEvent::Pressed { old, new, .. } => {
                        this.diff_pressed = Some((None, old, new));
                        cx.notify();
                    }
                    UnifiedDiffEvent::Comment { hunk } => view.update(cx, |v, cx| {
                        v.set_blocks(review_blocks(v.diff().hunks[hunk].rows.start), cx);
                    }),
                    _ => {}
                })
                .detach();
                self.unified = Some(view);
            }
            Layout::Split => {
                if let Some(view) = &self.split {
                    view.update(cx, |v, cx| v.set_viewed(viewed, cx));
                    return;
                }
                let diff = self.diff.clone();
                let blocks = blocks();
                let view = cx.new(|cx| {
                    let mut v = SplitDiff::new(diff, cx);
                    v.show_hunks(true, cx);
                    v.set_comment_label("この hunk にコメントを書く", cx);
                    v.set_blocks(blocks, cx);
                    v.set_viewed(viewed, cx);
                    v
                });
                crate::measure::note("左右の差分を組んだ");
                if let Some((base, head)) = &self.files {
                    let syntax = Syntax::new(Language::TypeScript);
                    view.update(cx, |v, cx| v.highlight(base, head, &syntax, cx));
                    crate::measure::note("base と head を色分けした");
                }
                cx.subscribe(&view, |this, view, event, cx| match *event {
                    SplitDiffEvent::Pressed { side, old, new, .. } => {
                        this.diff_pressed = Some((Some(side), old, new));
                        cx.notify();
                    }
                    SplitDiffEvent::Comment { hunk } => view.update(cx, |v, cx| {
                        v.set_blocks(review_blocks(v.diff().hunks[hunk].rows.start), cx);
                    }),
                    _ => {}
                })
                .detach();
                self.split = Some(view);
            }
        }
    }

    fn view(&self) -> Option<gpui::AnyElement> {
        match self.layout {
            Layout::Unified => self.unified.clone().map(|v| v.into_any_element()),
            Layout::Split => self.split.clone().map(|v| v.into_any_element()),
        }
    }
}

pub struct Gallery {
    pub page: Page,
    /// The diff page's two columns: the same sample in one column and side by side.
    pub samples: Vec<Switched>,
    /// The diff page's short and touching hunks (samples::short_hunks), in both views.
    short: Option<(Entity<UnifiedDiff>, Entity<SplitDiff>)>,
    /// The code page's view, its file's name and language, and where it was last pressed.
    pub code: Option<Entity<CodeView>>,
    code_name: SharedString,
    code_language: Option<Language>,
    pressed: Option<Position>,
    /// The unified and split pages' 9000-line diff, and the line last pressed in it (its column
    /// in the split view, its base and head numbers).
    pub long: Option<Switched>,
    diff_pressed: Option<(Option<Side>, Option<u32>, Option<u32>)>,
    /// The chosen tab of each tab list and segmented control (components page), and the open file
    /// of the file list (unified and split pages).
    tab: usize,
    file_tab: usize,
    many_tab: usize,
    segment: [usize; 3],
    file: usize,
    trusted: bool,
    textareas: Vec<Entity<Textarea>>,
    prose: Option<Entity<ProseView>>,
    thread_reply: Option<Entity<Composer>>,
    composers: Vec<(&'static str, Entity<Composer>)>,
    composer_status: SharedString,
    selected_thread: String,
}

impl Gallery {
    pub fn new(page: Page, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut gallery = Self {
            page,
            samples: Vec::new(),
            short: None,
            code: None,
            code_name: SharedString::default(),
            code_language: None,
            pressed: None,
            long: None,
            diff_pressed: None,
            tab: 1,
            file_tab: 0,
            many_tab: 14,
            segment: [1, 0, 0],
            file: 0,
            trusted: false,
            textareas: Vec::new(),
            prose: None,
            thread_reply: None,
            composers: Vec::new(),
            composer_status: "コメントの操作を待っています".into(),
            selected_thread: "date-open".into(),
        };
        match page {
            Page::Components => gallery.open_textareas(window, cx),
            Page::Popover => {}
            Page::Diff => {
                gallery.open_samples(cx);
                gallery.open_short_hunks(cx);
            }
            Page::Code => gallery.open_code(cx),
            Page::Unified => gallery.open_long(Layout::Unified, cx),
            Page::Split => gallery.open_long(Layout::Split, cx),
            Page::Prose | Page::ProseLong => gallery.open_prose(page == Page::ProseLong, cx),
            Page::Thread => {
                let reply = cx.new(|cx| {
                    Composer::new(
                        ComposerOptions {
                            aria_label: "スレッドへの返事".into(),
                            placeholder: "返事を書く".into(),
                            submit_label: "返信する".into(),
                            ..ComposerOptions::default()
                        },
                        window,
                        cx,
                    )
                });
                Self::observe_composer(&reply, window, cx);
                gallery.thread_reply = Some(reply);
            }
            Page::Composer => gallery.open_composers(window, cx),
            Page::Table => {}
        }
        gallery
    }

    fn open_prose(&mut self, long: bool, cx: &mut Context<Self>) {
        let (source, marks) = samples::prose(long);
        let view = cx.new(|cx| {
            ProseView::new("prose-sample", source.into(), cx)
                .marks(marks)
                .active_mark(Some(2))
        });
        cx.subscribe(&view, |_, view, event, cx| {
            if let ProseViewEvent::MarkClicked { id } = *event {
                view.update(cx, |view, cx| view.set_active_mark(Some(id), cx));
            }
        })
        .detach();
        cx.observe(&view, |_, _, cx| cx.notify()).detach();
        self.prose = Some(view);
    }

    fn thread_page(&self, cx: &Context<Self>) -> impl IntoElement {
        let cards = samples::threads()
            .into_iter()
            .enumerate()
            .map(|(index, data)| {
                let selected = self.selected_thread == data.id;
                let click = cx.listener(|this, event: &ThreadCardEvent, _, cx| {
                    let ThreadCardEvent::Clicked { id } = event;
                    this.selected_thread.clone_from(id);
                    cx.notify();
                });
                let mut card = ThreadCard::new(("date-thread", index), data)
                    .selected(selected)
                    .on_click(click);
                if index == 1
                    && let Some(reply) = &self.thread_reply
                {
                    card = card.footer(reply.clone());
                }
                div().flex_1().min_w_0().child(card)
            });
        self.composer_page_frame(
            div()
                .id("thread-page")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(space::S4))
                        .child(Heading::new("example-app の日付処理").size(HeadingSize::Minor))
                        .child(
                            div()
                                .flex()
                                .items_start()
                                .gap(px(space::S4))
                                .children(cards),
                        ),
                ),
        )
    }

    fn open_composers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.composers = [
            ("空の欄", ""),
            ("書きかけ", "parseDate にうるう年の試験を足しました。"),
            ("送信中", "日付の範囲を確認しました。"),
            ("送信エラー", "月の末日も試験に入れました。"),
            ("破棄の確認", "空の入力を返すときの説明を足します。"),
        ]
        .into_iter()
        .enumerate()
        .map(|(index, (name, text))| {
            let composer = cx.new(|cx| {
                Composer::new(
                    ComposerOptions {
                        aria_label: format!("{name}の本文").into(),
                        placeholder: "example-app へのコメントを書く".into(),
                        initial_text: text.into(),
                        ..ComposerOptions::default()
                    },
                    window,
                    cx,
                )
            });
            // 送信中・失敗・確認の見本は、表示のために先に操作しておく。
            composer.update(cx, |composer, cx| match index {
                2 => composer.submit(cx),
                3 => {
                    composer.submit(cx);
                    composer.set_error("接続が切れました。もう一度送れます。", cx);
                    composer.fail_submit(window, cx);
                }
                4 => composer.request_cancel(window, cx),
                _ => {}
            });
            Self::observe_composer(&composer, window, cx);
            (name, composer)
        })
        .collect();
    }

    fn observe_composer(composer: &Entity<Composer>, window: &Window, cx: &mut Context<Self>) {
        cx.subscribe_in(composer, window, |this, composer, event, window, cx| {
            this.composer_status = match event {
                ComposerEvent::Submit { text } => {
                    composer.update(cx, |composer, cx| composer.finish_submit(window, cx));
                    format!("送りました　{text}")
                }
                ComposerEvent::Cancel => "やめました".to_owned(),
                ComposerEvent::Changed { text } => format!("下書きの保存　{text}"),
                ComposerEvent::DiscardRequested => "下書きの破棄を確認しています".to_owned(),
            }
            .into();
            cx.notify();
        })
        .detach();
    }

    fn composer_page_frame(&self, body: impl IntoElement) -> impl IntoElement {
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(space::S4))
            .child(body)
            .child(
                StatusBar::new("composer-status")
                    .start(StatusItem::text(self.composer_status.clone())),
            )
    }

    fn composer_page(&self, cx: &App) -> impl IntoElement {
        let rows = self.composers.chunks(2).map(|items| {
            let mut row = div().flex().items_start().gap(px(space::S4));
            for (name, composer) in items {
                row = row.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(panel(name, cx).child(composer.clone())),
                );
            }
            if items.len() == 1 {
                row = row.child(div().flex_1());
            }
            row
        });
        self.composer_page_frame(
            div()
                .id("composer-page")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(div().flex().flex_col().gap(px(space::S4)).children(rows)),
        )
    }

    fn prose_page(&self, cx: &App) -> impl IntoElement {
        let view = self.prose.as_ref().unwrap();
        let selection = view.read(cx).selected_range().map_or_else(
            || "範囲を選択してください".to_owned(),
            |range| format!("元の UTF-8 バイト範囲 {}..{}", range.start, range.end),
        );
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .border_1()
            .border_color(hsla(cx.palette().border))
            .rounded(px(radius::MD))
            .child(div().flex_1().min_h_0().child(view.clone()))
            .child(
                div()
                    .flex_none()
                    .child(StatusBar::new("prose-status").start(StatusItem::text(selection))),
            )
    }

    fn open_textareas(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        const JAPANESE: &str = "「行頭と行末の禁則」を試す。絵文字も入力できる。🐇\n次の行。\n欄の内側をスクロールできる。";
        self.textareas = [
            ("空のメモ", "", "", 1, false),
            ("コメント", "ここにコメントを書く", "", 1, false),
            ("複数行のコメント", "", "Line one\nLine two", 2, false),
            ("日本語のコメント", "", JAPANESE, 2, false),
            ("編集できないメモ", "", "保存済みのメモ", 1, true),
        ]
        .into_iter()
        .map(|(label, placeholder, text, max, disabled)| {
            let view = cx.new(|cx| {
                Textarea::new(label, cx)
                    .min_lines(1)
                    .max_lines(max)
                    .placeholder(placeholder)
                    .disabled(disabled)
            });
            if !text.is_empty() {
                view.update(cx, |area, cx| area.set_text(text, window, cx));
            }
            view
        })
        .collect();
    }

    /// The second hunk is marked as viewed, to show both band colors.
    fn open_samples(&mut self, cx: &mut Context<Self>) {
        let diff = diff::diff(samples::BASE, samples::HEAD, 3);
        let mut viewed = vec![false; diff.hunks.len()];
        if viewed.len() > 1 {
            viewed[1] = true;
        }
        self.samples = [Layout::Unified, Layout::Split]
            .into_iter()
            .map(|layout| {
                let mut sample = Switched::new(diff.clone(), None, viewed.clone());
                sample.layout = layout;
                sample.show(layout, cx);
                sample
            })
            .collect();
    }

    /// The third hunk is marked as viewed: it touches the second, in the other color.
    fn open_short_hunks(&mut self, cx: &mut Context<Self>) {
        let diff = samples::short_hunks();
        let mut viewed = vec![false; diff.hunks.len()];
        viewed[2] = true;
        let unified = cx.new(|cx| {
            let mut view = UnifiedDiff::new(diff.clone(), cx);
            view.show_hunks(true, cx);
            view.set_comment_label("この hunk にコメントを書く", cx);
            view.set_viewed(viewed.clone(), cx);
            view
        });
        let split = cx.new(|cx| {
            let mut view = SplitDiff::new(diff, cx);
            view.show_hunks(true, cx);
            view.set_headers(
                Some(("a1b2c3d 前回の表示".into(), "e4f5g6h 表示中".into())),
                cx,
            );
            view.set_comment_label("この hunk にコメントを書く", cx);
            view.set_viewed(viewed, cx);
            view
        });
        self.short = Some((unified, split));
    }

    /// The 9000-line diff, colored from both files.
    fn open_long(&mut self, layout: Layout, cx: &mut Context<Self>) {
        let t = std::time::Instant::now();
        let (base, head, diff) = samples::long_diff();
        crate::measure::note(&format!(
            "{} 行・{} hunk の差分の行を作った（{:.0} ms）",
            diff.rows.len(),
            diff.hunks.len(),
            t.elapsed().as_secs_f64() * 1000.0
        ));
        let viewed = vec![false; diff.hunks.len()];
        let mut long = Switched::new(diff, Some((base, head)), viewed);
        long.layout = layout;
        long.show(layout, cx);
        self.long = Some(long);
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
            if let CodeViewEvent::Pressed { position, .. } = event {
                this.pressed = Some(*position);
                cx.notify();
            }
        })
        .detach();
        self.code_name = name.into();
        self.code_language = language;
        self.code = Some(view);
    }

    /// Scrolls the diffs so the second hunk starts above the top edge: its checkbox and "+"
    /// are then shown stuck to the top (the sticky behaviour, in a still image).
    #[cfg(feature = "capture")]
    pub fn scroll(gallery: &Entity<Gallery>, cx: &mut App) {
        let views = gallery
            .read(cx)
            .samples
            .iter()
            .map(|s| (s.unified.clone(), s.split.clone()))
            .collect::<Vec<_>>();
        for (unified, split) in views {
            if let Some(view) = unified {
                view.update(cx, |view, cx| {
                    if let Some(hunk) = view.diff().hunks.get(1) {
                        view.scroll_to_line(hunk.rows.start + 2, cx);
                    }
                });
            }
            if let Some(view) = split {
                view.update(cx, |view, cx| {
                    if view.diff().hunks.len() > 1 {
                        let index =
                            (view.band(1).start + 2).min(view.row_count().saturating_sub(1));
                        if let Some(row) = view.rows().get(index).and_then(|r| r.right.or(r.left)) {
                            view.scroll_to_line(row, cx);
                        }
                    }
                });
            }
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
        .child(checks(cx))
        .child(
            panel("複数行の入力欄", cx).child(div().flex().gap(px(space::S4)).children(
                gallery.textareas.chunks(3).map(|areas| {
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(space::S3))
                        .children(areas.iter().cloned())
                }),
            )),
        );
    let right = div()
        .flex()
        .flex_col()
        .gap(px(space::S4))
        .flex_1()
        // Without it a long row (the 18 tabs) widens the column instead of scrolling.
        .min_w_0()
        .child(
            panel("タブと切り替え", cx)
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
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(space::S6))
                        .child(segmented(
                            gallery,
                            view.clone(),
                            0,
                            &["1列", "左右"],
                            Size::Md,
                        ))
                        .child(segmented(
                            gallery,
                            view.clone(),
                            1,
                            &["全部", "未読", "済"],
                            Size::Sm,
                        )),
                )
                .child(
                    segmented(
                        gallery,
                        view.clone(),
                        2,
                        &["全部", "下書き", "公開済み"],
                        Size::Sm,
                    )
                    .disabled_items([1]),
                ),
        )
        .child(
            panel("知らせの帯", cx)
                .child(
                    Banner::new("banner-outside", "PR 外")
                        .text("verify! から")
                        .action("戻る", {
                            let view = view.clone();
                            move |_, _, cx| {
                                view.update(cx, |this, cx| {
                                    this.file_tab = 0;
                                    cx.notify();
                                });
                            }
                        }),
                )
                .child(
                    Banner::new("banner-info", "情報")
                        .text("表示を更新")
                        .tone(Tone::Info),
                )
                .child(
                    Banner::new("banner-danger", "エラー")
                        .text("読み込みに失敗")
                        .tone(Tone::Danger),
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
        .child(panel("下の帯", cx).child(status_bar(gallery.trusted, view)));
    div().flex().gap(px(space::S4)).child(left).child(right)
}

/// L9: the `slot`th segmented control of the components page.
fn segmented(
    gallery: &Gallery,
    view: Entity<Gallery>,
    slot: usize,
    items: &[&'static str],
    size: Size,
) -> SegmentedControl {
    SegmentedControl::new(
        SharedString::from(format!("segmented-{slot}")),
        ["見せ方", "絞り込み", "コメントの状態"][slot],
        items.iter().copied(),
        gallery.segment[slot],
    )
    .size(size)
    .on_select(move |i, _, cx| {
        view.update(cx, |this, cx| {
            this.segment[slot] = i;
            cx.notify();
        })
    })
}

/// The 1列｜左右 switch of a diff; `pick` finds the diff it switches in the gallery.
fn layout_switch(
    id: SharedString,
    layout: Layout,
    view: Entity<Gallery>,
    pick: impl Fn(&mut Gallery) -> Option<&mut Switched> + 'static,
) -> SegmentedControl {
    let selected = match layout {
        Layout::Unified => 0,
        Layout::Split => 1,
    };
    SegmentedControl::new(id, "見せ方", ["1列", "左右"], selected)
        .size(Size::Sm)
        .on_select(move |i, _, cx| {
            let layout = [Layout::Unified, Layout::Split][i];
            view.update(cx, |this, cx| {
                // Taken out while it makes a view, which needs the gallery's context.
                let Some(switched) = pick(this) else {
                    return;
                };
                let mut taken = std::mem::replace(
                    switched,
                    Switched::new(FileDiff::default(), None, Vec::new()),
                );
                taken.show(layout, cx);
                if let Some(switched) = pick(this) {
                    *switched = taken;
                }
                cx.notify();
            })
        })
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
    /// Scrolls the diff to a rewritten line and selects across it (in the head's column when
    /// side by side), for the capture.
    #[cfg(feature = "capture")]
    pub fn select_long_sample(gallery: &Entity<Gallery>, cx: &mut App) {
        use lievre_gpui::core::code::Selection;
        let Some((unified, split)) = gallery
            .read(cx)
            .long
            .as_ref()
            .map(|long| (long.unified.clone(), long.split.clone()))
        else {
            return;
        };
        // fn307: its return line is rewritten (a deleted and an added row).
        let line = 307 * 3 + 2;
        if let Some(view) = unified {
            view.update(cx, |view, cx| {
                let Some(row) = view.diff().row_of_old(line) else {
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
        if let Some(view) = split {
            view.update(cx, |view, cx| {
                let Some(row) = view.diff().row_of_old(line) else {
                    return;
                };
                view.scroll_to_line(row.saturating_sub(4), cx);
                view.select(
                    Some((
                        Side::Right,
                        Selection {
                            anchor: Position::new(row + 1, 2),
                            head: Position::new(row + 3, 12),
                        },
                    )),
                    cx,
                );
            });
        }
    }

    /// The file list on the left and the 9000-line diff, with the 1列｜左右 switch, its size and
    /// where it was pressed.
    fn long_page(&self, view: Entity<Gallery>, cx: &App) -> impl IntoElement {
        let p = cx.palette();
        let Some(long) = &self.long else {
            return div();
        };
        let info = format!(
            "sample.ts · {} 行 · {} hunk · TypeScript",
            long.diff.rows.len(),
            long.diff.hunks.len()
        );
        let side = |n: Option<u32>| n.map_or("なし".to_string(), |n| format!("{n} 行"));
        let pressed = self
            .diff_pressed
            .map(|(column, old, new)| {
                let column = match column {
                    Some(Side::Left) => "左 · ",
                    Some(Side::Right) => "右 · ",
                    None => "",
                };
                format!("押した行：{column}base {} · head {}", side(old), side(new))
            })
            .unwrap_or_else(|| "押した行：なし".into());
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(space::S3))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .font(mono(weight::REGULAR))
                            .text_size(px(text::MONO_MIN))
                            .text_color(hsla(p.muted))
                            .child(info),
                    )
                    .child(layout_switch(
                        "long-layout".into(),
                        long.layout,
                        view.clone(),
                        |this| this.long.as_mut(),
                    )),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap(px(space::S4))
                    .child(file_list(self, view, cx))
                    .child(div().flex_1().min_w_0().children(long.view())),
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
    split: Entity<SplitDiff>,
    cx: &App,
) -> impl IntoElement {
    let rows = [unified.read(cx).row_count(), split.read(cx).row_count()];
    let column = |title: &'static str, rows: usize, view: gpui::AnyElement| {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(space::S3))
            .child(Heading::new(title).level(2).size(HeadingSize::Minor))
            .child(
                div()
                    .h(px(rows as f32 * lievre_gpui::ui::diff::ROW + 2.0))
                    .child(view),
            )
    };
    div()
        .flex()
        .gap(px(space::S4))
        .child(column(
            "1行の hunk（1列）",
            rows[0],
            unified.into_any_element(),
        ))
        .child(column(
            "1行の hunk（左右）",
            rows[1],
            split.into_any_element(),
        ))
}

/// 下の帯に短い状態と操作を並べる。
fn status_bar(trusted: bool, gallery: Entity<Gallery>) -> StatusBar {
    let bar = StatusBar::new("lsp-status")
        .start(StatusItem::badge("ruby-lsp ✓", Tone::Success))
        .start(StatusItem::badge("ts-ls off", Tone::Neutral));
    let bar = if trusted {
        bar.start(StatusItem::badge("信頼済み", Tone::Info))
    } else {
        bar.start(StatusItem::button(
            "trust",
            "信頼する",
            move |_, _, cx| {
                gallery.update(cx, |this, cx| {
                    this.trusted = true;
                    cx.notify();
                });
            },
        ))
    };
    bar.end(StatusItem::text("3f9c2e1"))
        .end(KeyHint::new("⌃-", "戻る"))
}

/// 書き出しでも見えるように、コードの下に浮き出しを開いておく。
fn popover_sample(cx: &App) -> impl IntoElement {
    const SOURCE: &str = "# 位置\n\nソースの `Position` を返す。\n\n```rust\nfn position(&self) -> Position\n```\n\n- 行番号は 0 から\n- 列はバイトで数える";
    panel("浮き出し", cx)
        .h(px(340.0))
        .child(
            div()
                .font(mono(weight::REGULAR))
                .text_size(px(text::MONO_MIN))
                .child("let at = source.position();"),
        )
        .child(
            Popover::new("position-hover")
                .at(point(px(152.0), px(144.0)))
                .child(MarkdownText::new(SOURCE)),
        )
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
            Page::Popover => popover_sample(cx).into_any_element(),
            Page::Diff => {
                let view = cx.entity();
                let columns = self.samples.iter().enumerate().map(|(i, sample)| {
                    let title = match sample.layout {
                        Layout::Unified => "1列",
                        Layout::Split => "左右",
                    };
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
                                .child(layout_switch(
                                    SharedString::from(format!("sample-layout-{i}")),
                                    sample.layout,
                                    view.clone(),
                                    move |this| this.samples.get_mut(i),
                                )),
                        )
                        .child(
                            div()
                                .h(px(10.0 * lievre_gpui::ui::diff::ROW + 2.0))
                                .children(sample.view()),
                        )
                });
                let note = Text::new("hunk の上端が画面の外でも、チェックと + は上端に貼りつく。")
                    .size(TextSize::Small)
                    .muted();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::S4))
                    .child(div().flex().gap(px(space::S4)).children(columns))
                    .child(note)
                    .children(
                        self.short.as_ref().map(|(unified, split)| {
                            short_hunks(unified.clone(), split.clone(), cx)
                        }),
                    )
                    .into_any_element()
            }
            Page::Code => self.code_page(cx).into_any_element(),
            Page::Unified | Page::Split => self.long_page(cx.entity(), cx).into_any_element(),
            Page::Prose | Page::ProseLong => self.prose_page(cx).into_any_element(),
            Page::Thread => self.thread_page(cx).into_any_element(),
            Page::Composer => self.composer_page(cx).into_any_element(),
            Page::Table => crate::table_sample::page().into_any_element(),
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
