//! コメントのスレッドと、幅ごとに測ったカードの高さの控え。
use std::collections::{HashMap, HashSet, VecDeque};

use super::plain_text::excerpt;
use crate::tokens::{Typography, space};

/// 表示に使うスレッド 1 本。本文の範囲の位置は呼び出し側が持つ。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThreadData {
    /// 一覧の中でスレッドを識別する ID。
    pub id: String,
    /// 範囲から抜き出した平文。
    pub quote: Option<String>,
    /// 上から表示する順のコメント。
    pub entries: Vec<ThreadEntry>,
    /// スレッド全体の状態。
    pub state: ThreadState,
}

/// コメント 1 件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThreadEntry {
    /// 名前の表示。
    pub author: String,
    /// コメントを書いた側か、返事をした側か。
    pub role: ThreadRole,
    /// Markdown の本文。
    pub body: String,
    /// 呼び出し側で整えた時刻の表示。
    pub time: String,
    /// 答えの印。`None` なら表示しない。
    pub answer: Option<AnswerMark>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadRole {
    Author,
    Reply,
}

/// スレッドの状態。呼び出し側が選ぶ。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadState {
    Open,
    Resolved,
    Outdated,
}

/// 答えの結果。コメントごとに呼び出し側が選ぶ。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnswerMark {
    Filled,
    Unknown,
    Declined,
}

/// バッジの配色に使う意味の区分。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadTone {
    Neutral,
    Success,
    Info,
    Danger,
}

/// バッジの文言と色の種類。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThreadBadge {
    pub label: &'static str,
    pub tone: ThreadTone,
}

impl ThreadState {
    pub fn badge(self) -> ThreadBadge {
        let (label, tone) = match self {
            Self::Open => ("未解決", ThreadTone::Neutral),
            Self::Resolved => ("解決済み", ThreadTone::Success),
            Self::Outdated => ("古い範囲", ThreadTone::Info),
        };
        ThreadBadge { label, tone }
    }
}

impl AnswerMark {
    pub fn badge(self) -> ThreadBadge {
        let (label, tone) = match self {
            Self::Filled => ("補った", ThreadTone::Success),
            Self::Unknown => ("要確認", ThreadTone::Info),
            Self::Declined => ("直さなかった", ThreadTone::Danger),
        };
        ThreadBadge { label, tone }
    }
}

/// 引用の空白をまとめ、160 字までの抜粋にする。収まらなければ最後の字を `…` にする。
/// 描画側ではさらに表示幅に合わせて行数を制限する。
pub fn quote_excerpt(source: &str) -> String {
    excerpt(source, 160)
}

pub(crate) const BORDER: f32 = 1.0;
pub(crate) const PADDING: f32 = space::S3;
pub(crate) const SECTION_GAP: f32 = space::S3;

/// 測定時のカードの幅、書体、フッターの高さ。寸法は論理 px。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadLayout {
    pub width: f32,
    pub typography: Typography,
    pub scale_factor: f32,
    /// フッターなしは `None`。高さ 0 のフッターにも上の間隔が付く。
    pub footer_height: Option<f32>,
}

/// 描画側で本文とバッジを組んだ高さに、カードの枠・余白・フッターを足す。
/// `measure_content` に渡す幅は枠と余白の内側。
pub fn thread_height(layout: ThreadLayout, measure_content: impl FnOnce(f32) -> f32) -> f32 {
    let insets = 2.0 * (BORDER + PADDING);
    let content = measure_content((layout.width - insets).max(0.0));
    insets
        + content
        + layout
            .footer_height
            .map_or(0.0, |height| SECTION_GAP + height)
}

/// スレッドごとに直近の 4 通りの測定を控える。データが変わるとその ID の測定を捨てる。
#[derive(Default)]
pub struct ThreadHeightCache {
    threads: HashMap<String, CachedThread>,
}

struct CachedThread {
    data: ThreadData,
    heights: VecDeque<(ThreadLayout, f32)>,
}

impl ThreadHeightCache {
    /// 一覧から外れたスレッドの控えを捨てる。
    pub fn retain_threads(&mut self, threads: &[ThreadData]) {
        let ids: HashSet<_> = threads.iter().map(|thread| thread.id.as_str()).collect();
        self.threads.retain(|id, _| ids.contains(id.as_str()));
    }

    /// 同じデータ・組み方で測ってあればその高さを返す。
    pub fn height(
        &mut self,
        data: &ThreadData,
        layout: ThreadLayout,
        measure_content: impl FnOnce(f32) -> f32,
    ) -> f32 {
        let cached = self
            .threads
            .entry(data.id.clone())
            .or_insert_with(|| CachedThread {
                data: data.clone(),
                heights: VecDeque::new(),
            });
        if cached.data != *data {
            cached.data = data.clone();
            cached.heights.clear();
        }
        let height = match cached.heights.iter().position(|(key, _)| *key == layout) {
            Some(index) => cached.heights.remove(index).unwrap().1,
            None => thread_height(layout, measure_content),
        };
        cached.heights.push_front((layout, height));
        cached.heights.truncate(4);
        height
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(width: f32) -> ThreadLayout {
        ThreadLayout {
            width,
            typography: crate::tokens::STANDARD,
            scale_factor: 1.0,
            footer_height: None,
        }
    }

    #[test]
    fn height_accounts_for_content_width_and_footer() {
        // 一字 10px、行高 20px の組み手で、幅を渡す位置と足し算を確かめる。
        let measure = |chars: f32, width: f32| (chars * 10.0 / width).ceil() * 20.0;
        let short = thread_height(layout(126.0), |w| measure(9.0, w));
        let long = thread_height(layout(126.0), |w| measure(16.0, w));
        let narrow = thread_height(layout(86.0), |w| measure(16.0, w));
        assert_eq!([short, long, narrow], [46.0, 66.0, 86.0]);
        let footer = ThreadLayout {
            footer_height: Some(32.0),
            ..layout(126.0)
        };
        assert_eq!(
            thread_height(footer, |w| measure(9.0, w)),
            short + SECTION_GAP + 32.0
        );
    }

    #[test]
    fn cache_invalidates_when_data_or_layout_changes() {
        let mut data = ThreadData {
            id: "date-review".into(),
            quote: None,
            state: ThreadState::Open,
            entries: Vec::new(),
        };
        let wide = layout(350.0);
        let narrow = layout(220.0);
        let mut cache = ThreadHeightCache::default();
        assert_eq!(cache.height(&data, wide, |_| 20.0), 46.0);
        assert_eq!(cache.height(&data, narrow, |_| 40.0), 66.0);
        assert_eq!(cache.height(&data, wide, |_| panic!("測り直した")), 46.0);
        data.quote = Some("日付を確認した。".into());
        assert_eq!(cache.height(&data, wide, |_| 60.0), 86.0);
        assert_eq!(cache.height(&data, narrow, |_| 80.0), 106.0);
        let interface = ThreadLayout {
            typography: crate::tokens::INTERFACE,
            ..wide
        };
        assert_eq!(cache.height(&data, interface, |_| 48.0), 74.0);
        let footer = ThreadLayout {
            footer_height: Some(0.0),
            ..wide
        };
        assert_eq!(cache.height(&data, footer, |_| 60.0), 98.0);
        cache.retain_threads(&[]);
        assert_eq!(cache.height(&data, wide, |_| 100.0), 126.0);
    }

    #[test]
    fn quote_excerpt_collapses_whitespace_and_keeps_utf8_boundaries() {
        assert_eq!(quote_excerpt("  日付\r\n を確認。\t"), "日付 を確認。");
        assert_eq!(quote_excerpt("\t\n"), "");
        assert_eq!(quote_excerpt(&"日".repeat(160)), "日".repeat(160));
        assert_eq!(
            quote_excerpt(&"日".repeat(161)),
            format!("{}…", "日".repeat(159))
        );
    }

    #[test]
    fn quote_excerpt_drops_invisible_direction_marks_before_truncating() {
        assert_eq!(
            quote_excerpt(
                "\u{202A}\u{202B}日\u{202C}\u{202D}\u{202E}付 \u{200B} \u{2066}\u{2067}\u{2068}確認\u{2069}"
            ),
            "日付 確認"
        );
        assert_eq!(
            quote_excerpt(&format!("{}日付", "\u{200B}".repeat(160))),
            "日付"
        );
    }

    #[test]
    fn badges_have_distinct_labels() {
        assert_eq!(
            [
                ThreadState::Open,
                ThreadState::Resolved,
                ThreadState::Outdated
            ]
            .map(|state| state.badge().label),
            ["未解決", "解決済み", "古い範囲"]
        );
        assert_eq!(
            [
                AnswerMark::Filled,
                AnswerMark::Unknown,
                AnswerMark::Declined
            ]
            .map(|answer| answer.badge().label),
            ["補った", "要確認", "直さなかった"]
        );
    }
}
