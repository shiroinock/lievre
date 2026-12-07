//! 複数行の入力欄の編集状態。文字列の位置は UTF-8 のバイトで持つ。

use std::{collections::VecDeque, ops::Range};

use icu_segmenter::{GraphemeClusterSegmenter, WordSegmenter};

fn word_boundaries(text: &str) -> impl Iterator<Item = usize> + '_ {
    WordSegmenter::new_dictionary(Default::default()).segment_str(text)
}

pub(crate) fn word_at(text: &str, index: usize) -> Range<usize> {
    let mut start = 0;
    for end in word_boundaries(text).skip(1) {
        if index < end || end == text.len() {
            return start..end;
        }
        start = end;
    }
    start..start
}

const HISTORY_LIMIT: usize = 100;

#[derive(Clone, Debug, Default)]
struct State {
    text: String,
    anchor: usize,
    caret: usize,
}

impl State {
    fn selected_range(&self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }
}

#[derive(Debug)]
struct Composition {
    before: State,
    range: Range<usize>,
}

/// 編集中の本文、選択、IME の変換範囲と履歴。
#[derive(Debug, Default)]
pub struct Buffer {
    state: State,
    composition: Option<Composition>,
    undo: VecDeque<State>,
    redo: Vec<State>,
}

/// 左右それぞれの移動・削除の単位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Grapheme,
    Word,
    Line,
    Document,
}

/// CRLF と CR を改行にそろえる。
fn normalize(text: &str) -> std::borrow::Cow<'_, str> {
    if text.contains('\r') {
        text.replace("\r\n", "\n").replace('\r', "\n").into()
    } else {
        text.into()
    }
}

/// UTF-16 の範囲を UTF-8 に直す。サロゲートペアの途中では、空の範囲は
/// 手前の境界にそろえ、空でない範囲はペア全体を含める。
pub fn from_utf16(text: &str, range: Range<usize>) -> Range<usize> {
    fn byte(text: &str, offset: usize, ceil: bool) -> usize {
        let mut units = 0;
        for (i, c) in text.char_indices() {
            if units == offset {
                return i;
            }
            units += c.len_utf16();
            if units > offset {
                return if ceil { i + c.len_utf8() } else { i };
            }
        }
        text.len()
    }
    let start = byte(text, range.start, false);
    start..byte(text, range.end.max(range.start), range.end > range.start)
}

impl Buffer {
    /// 現在の本文。変換中の文字も含む。
    pub fn text(&self) -> &str {
        &self.state.text
    }

    fn committed_state(&self) -> &State {
        self.composition
            .as_ref()
            .map_or(&self.state, |mark| &mark.before)
    }

    /// IME の変換開始前の本文を、確定するまで返す。
    pub fn committed_text(&self) -> &str {
        &self.committed_state().text
    }

    /// 確定済みの本文に対する選択範囲。
    pub fn committed_selection(&self) -> Range<usize> {
        self.committed_state().selected_range()
    }

    /// 本文を入れ替えて履歴を初期化する。
    pub fn reset(&mut self, text: &str) -> bool {
        let text = normalize(text).into_owned();
        let changed = self.committed_text() != text;
        let end = text.len();
        *self = Self {
            state: State {
                text,
                anchor: end,
                caret: end,
            },
            ..Self::default()
        };
        changed
    }

    pub fn caret(&self) -> usize {
        self.state.caret
    }

    pub fn selected_range(&self) -> Range<usize> {
        self.state.selected_range()
    }

    pub fn selection_reversed(&self) -> bool {
        self.caret() < self.state.anchor
    }

    pub fn select(&mut self, anchor: usize, caret: usize) {
        self.state.anchor = self.text().floor_char_boundary(anchor);
        self.state.caret = self.text().floor_char_boundary(caret);
    }

    pub fn move_to(&mut self, caret: usize, extend: bool) {
        self.select(if extend { self.state.anchor } else { caret }, caret);
    }

    pub fn to_utf16(&self, range: Range<usize>) -> Range<usize> {
        let units = |offset| {
            self.text()[..self.text().floor_char_boundary(offset)]
                .encode_utf16()
                .count()
        };
        units(range.start)..units(range.end)
    }

    pub fn marked_range(&self) -> Option<Range<usize>> {
        self.composition
            .as_ref()
            .map(|mark| mark.range.clone())
            .filter(|range| !range.is_empty())
    }

    fn replacement_range(&self, utf16: Option<Range<usize>>) -> Range<usize> {
        utf16
            .map(|range| from_utf16(self.text(), range))
            .or_else(|| self.composition.as_ref().map(|mark| mark.range.clone()))
            .unwrap_or_else(|| self.selected_range())
    }

    fn replace_bytes(&mut self, range: Range<usize>, text: &str) {
        let end = range.start + text.len();
        self.state.text.replace_range(range, text);
        self.select(end, end);
    }

    fn remember(&mut self, before: State) -> bool {
        if self.text() == before.text {
            return false;
        }
        if self.undo.len() == HISTORY_LIMIT {
            self.undo.pop_front();
        }
        self.undo.push_back(before);
        self.redo.clear();
        true
    }

    /// 選択または IME の範囲を置き換える。本文が変わったときに true を返す。
    pub fn replace(&mut self, range_utf16: Option<Range<usize>>, text: &str) -> bool {
        let range = self.replacement_range(range_utf16);
        let before = self
            .composition
            .take()
            .map_or_else(|| self.state.clone(), |mark| mark.before);
        self.replace_bytes(range, &normalize(text));
        self.remember(before)
    }

    /// 変換中文字を置き換える。選択の UTF-16 範囲は挿入した文字列の先頭から数える。
    pub fn mark(
        &mut self,
        range_utf16: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
    ) -> bool {
        if text.is_empty() {
            return self.replace(range_utf16, text);
        }
        let range = self.replacement_range(range_utf16);
        let start = range.start;
        let before = self
            .composition
            .take()
            .map_or_else(|| self.state.clone(), |mark| mark.before);
        let shown = normalize(text);
        self.replace_bytes(range, &shown);
        self.composition = Some(Composition {
            before,
            range: start..start + shown.len(),
        });
        if let Some(selected) = selected {
            let selected = from_utf16(text, selected);
            self.select(
                start + normalize(&text[..selected.start]).len(),
                start + normalize(&text[..selected.end]).len(),
            );
        }
        false
    }

    /// 変換中の下線を外し、ここまでの変換をまとめて確定する。
    pub fn unmark(&mut self) -> bool {
        self.composition
            .take()
            .is_some_and(|mark| self.remember(mark.before))
    }

    pub fn undo(&mut self) -> bool {
        self.unmark();
        let Some(before) = self.undo.pop_back() else {
            return false;
        };
        self.redo.push(std::mem::replace(&mut self.state, before));
        true
    }

    pub fn redo(&mut self) -> bool {
        self.unmark();
        let Some(after) = self.redo.pop() else {
            return false;
        };
        self.undo
            .push_back(std::mem::replace(&mut self.state, after));
        true
    }

    pub fn shift(&mut self, unit: Unit, forward: bool, extend: bool) {
        let selection = self.selected_range();
        let mut caret = if unit == Unit::Grapheme && !extend && !selection.is_empty() {
            if forward {
                selection.end
            } else {
                selection.start
            }
        } else {
            self.target(unit, forward)
        };
        if unit == Unit::Line && caret == self.caret() {
            if forward && caret < self.text().len() {
                caret = self.line_edge(caret + 1, true);
            } else if !forward && caret > 0 {
                caret = self.line_edge(caret - 1, false);
            }
        }
        self.move_to(caret, extend);
    }

    pub fn delete(&mut self, unit: Unit, forward: bool) -> bool {
        let mut range = self.selected_range();
        if range.is_empty() {
            let target = self.target(unit, forward);
            range = target.min(self.caret())..target.max(self.caret());
            // IME やクリックから書記素の途中に置かれた場合も、書記素全体を消す。
            if unit == Unit::Grapheme {
                range.start = self.grapheme_at(range.start);
                range.end = self
                    .graphemes()
                    .find(|&i| i >= range.end)
                    .unwrap_or(self.text().len());
            }
        }
        if range.is_empty() {
            return false;
        }
        let before = self.state.clone();
        self.replace_bytes(range, "");
        self.remember(before)
    }

    pub fn grapheme_at(&self, index: usize) -> usize {
        self.graphemes()
            .take_while(|&i| i <= index)
            .last()
            .unwrap_or(0)
    }

    pub fn word_at(&self, index: usize) -> Range<usize> {
        word_at(self.text(), index)
    }

    /// バイト位置を含む論理行。末尾に改行があれば範囲に含める。
    pub fn line_at(&self, index: usize) -> Range<usize> {
        let index = self.text().floor_char_boundary(index);
        let end = self.line_edge(index, true);
        self.line_edge(index, false)..(end + 1).min(self.text().len())
    }

    fn graphemes(&self) -> impl Iterator<Item = usize> + '_ {
        GraphemeClusterSegmenter::new().segment_str(self.text())
    }

    fn word_boundaries(&self) -> impl Iterator<Item = usize> + '_ {
        word_boundaries(self.text())
    }

    fn line_edge(&self, caret: usize, forward: bool) -> usize {
        let text = self.text();
        if forward {
            text[caret..].find('\n').map_or(text.len(), |i| caret + i)
        } else {
            text[..caret].rfind('\n').map_or(0, |i| i + 1)
        }
    }

    fn target(&self, unit: Unit, forward: bool) -> usize {
        let text = self.text();
        let caret = self.caret();
        match (unit, forward) {
            (Unit::Document, false) => 0,
            (Unit::Document, true) => text.len(),
            (Unit::Line, forward) => self.line_edge(caret, forward),
            (Unit::Grapheme, false) => self
                .graphemes()
                .take_while(|&i| i < caret)
                .last()
                .unwrap_or(0),
            (Unit::Grapheme, true) => self.graphemes().find(|&i| i > caret).unwrap_or(text.len()),
            (Unit::Word, _) => {
                let mut start = 0;
                let mut previous = 0;
                for end in self.word_boundaries().skip(1) {
                    if !text[start..end].chars().all(char::is_whitespace) {
                        if forward && end > caret {
                            return end;
                        }
                        if !forward && start < caret {
                            previous = start;
                        }
                    }
                    if !forward && end >= caret {
                        return previous;
                    }
                    start = end;
                }
                if forward { text.len() } else { previous }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buffer(text: &str) -> Buffer {
        let mut buffer = Buffer::default();
        buffer.reset(text);
        buffer
    }

    #[test]
    fn utf16_crosses_lines_and_handles_surrogates() {
        let b = buffer("日😀\ne\u{301}本");
        assert_eq!(from_utf16(b.text(), 2..2), 3..3);
        assert_eq!(from_utf16(b.text(), 2..5), 3..9);
        assert_eq!(b.to_utf16(3..9), 1..5);
        assert_eq!(from_utf16(b.text(), 90..100), 14..14);
        for i in (0..=b.text().len()).filter(|&i| b.text().is_char_boundary(i)) {
            assert_eq!(from_utf16(b.text(), b.to_utf16(i..i)), i..i);
        }
    }

    #[test]
    fn movement_and_deletion_preserve_graphemes() {
        let mut b = buffer("日e\u{301}\n👩‍💻🇯🇵");
        b.shift(Unit::Grapheme, false, true);
        assert_eq!(&b.text()[b.selected_range()], "🇯🇵");
        assert!(b.selection_reversed());
        b.shift(Unit::Grapheme, false, false);
        assert!(b.selected_range().is_empty());
        assert!(b.delete(Unit::Grapheme, false));
        assert_eq!(b.text(), "日e\u{301}\n🇯🇵");
        b.select(4, 4);
        assert!(b.delete(Unit::Grapheme, true));
        assert_eq!(b.text(), "日\n🇯🇵");
    }

    #[test]
    fn word_and_line_commands_follow_the_source() {
        let mut b = buffer("今日 は\nnext line");
        b.shift(Unit::Line, false, false);
        assert_eq!(b.caret(), "今日 は\n".len());
        b.shift(Unit::Word, false, false);
        assert_eq!(&b.text()[b.word_at(b.caret())], "は");
        b.shift(Unit::Document, false, false);
        b.shift(Unit::Word, true, true);
        assert_eq!(&b.text()[b.selected_range()], "今日");
        b.replace(None, "明日\r\nも");
        assert_eq!(b.text(), "明日\nも は\nnext line");
    }

    #[test]
    fn line_movement_crosses_newlines_but_line_deletion_stops_at_them() {
        let mut b = buffer("一\n\n二\n三");
        b.shift(Unit::Line, false, false);
        assert_eq!(b.caret(), "一\n\n二\n".len());
        assert!(!b.delete(Unit::Line, false));
        b.shift(Unit::Line, false, true);
        assert_eq!(&b.text()[b.selected_range()], "二\n");
        assert!(b.delete(Unit::Line, false));
        assert_eq!(b.text(), "一\n\n三");
        assert!(b.delete(Unit::Word, false));
        assert_eq!(b.text(), "三");
    }

    #[test]
    fn composition_uses_relative_utf16_and_undoes_as_one_edit() {
        let mut b = buffer("日😀\nhere");
        b.select(8, 3);
        b.mark(None, "に😀", Some(1..3));
        assert_eq!(b.committed_text(), "日😀\nhere");
        assert_eq!(b.committed_selection(), 3..8);
        assert_eq!(b.marked_range(), Some(3..10));
        assert_eq!(b.selected_range(), 6..10);
        b.mark(None, "日本\n語", Some(2..3));
        assert_eq!(&b.text()[b.selected_range()], "\n");
        assert!(b.replace(None, "日本語\n"));
        assert_eq!(b.committed_text(), "日日本語\nhere");
        assert_eq!(b.text(), "日日本語\nhere");
        assert_eq!(b.marked_range(), None);
        assert!(b.undo());
        assert_eq!(b.text(), "日😀\nhere");
        assert_eq!(b.selected_range(), 3..8);
        assert!(b.selection_reversed());
        assert!(!b.undo());
        assert!(b.redo());
        assert_eq!(b.text(), "日日本語\nhere");
    }

    #[test]
    fn unmark_commits_and_new_edits_clear_redo() {
        let mut b = buffer("文");
        b.mark(None, "字", Some(100..100));
        assert_eq!(b.caret(), 6);
        assert!(b.unmark());
        assert_eq!(b.committed_text(), "文字");
        assert!(!b.unmark());
        assert!(b.undo());
        assert!(b.replace(None, "章"));
        assert!(!b.redo());
        assert_eq!(b.text(), "文章");
    }

    #[test]
    fn canceled_composition_and_noop_do_not_add_history() {
        let mut b = buffer("文");
        b.mark(None, "字", None);
        assert!(!b.mark(None, "", None));
        assert_eq!(b.marked_range(), None);
        assert!(!b.unmark());
        assert!(!b.replace(None, ""));
        assert!(!b.undo());
    }
}
