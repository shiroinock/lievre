//! 本文の組み立てと、表示範囲と元の Markdown の範囲の対応。
use std::ops::Range;

use super::markdown::{
    bullet, code_span, heading, link, link_tail, ordered, quote, run, unescaped_chars,
};

/// 本文に付ける範囲の印。範囲の重なりを許す。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProseMark {
    /// 呼び出し側が付ける一意の ID。
    pub id: u64,
    /// 元の Markdown の UTF-8 バイト範囲。
    pub range: Range<usize>,
    /// 左の余白に出す番号。
    pub number: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Heading,
    Paragraph,
    Item(String),
    Code,
    Quote,
    Rule(Range<usize>),
}

/// 1 字（タブの展開や CRLF の置換も含む）の両側の範囲。
#[derive(Debug)]
struct Mapping {
    display: Range<usize>,
    source: Range<usize>,
}

#[derive(Debug)]
pub(crate) struct Block {
    pub kind: Kind,
    pub text: String,
    pub bold: Vec<Range<usize>>,
    pub mono: Vec<Range<usize>>,
    mapping: Vec<Mapping>,
}

impl Block {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            text: String::new(),
            bold: Vec::new(),
            mono: Vec::new(),
            mapping: Vec::new(),
        }
    }

    fn push(&mut self, text: &str, source: Range<usize>) {
        let start = self.text.len();
        self.text.push_str(text);
        self.mapping.push(Mapping {
            display: start..self.text.len(),
            source,
        });
    }

    fn literal(&mut self, text: &str, offset: usize) {
        for (i, ch) in text.char_indices() {
            let end = i + ch.len_utf8();
            self.push(&text[i..end], offset + i..offset + end);
        }
    }

    pub fn source_extent(&self) -> Range<usize> {
        if let Kind::Rule(range) = &self.kind {
            return range.clone();
        }
        self.mapping.first().unwrap().source.start..self.mapping.last().unwrap().source.end
    }

    /// 両端は最初と最後に選んだ字に合わせる。内側に挟まった記号は範囲に入り、
    /// 両端の外の記号は入らない。空の範囲や記号だけの範囲は表示に対応しない。
    pub fn source_range(&self, display: Range<usize>) -> Option<Range<usize>> {
        let overlap = intersection(&self.mapping, display, |m| &m.display)?;
        Some(overlap.first()?.source.start..overlap.last()?.source.end)
    }

    pub fn display_range(&self, source: Range<usize>) -> Option<Range<usize>> {
        let overlap = intersection(&self.mapping, source, |m| &m.source)?;
        Some(overlap.first()?.display.start..overlap.last()?.display.end)
    }
}

fn intersection<T>(
    entries: &[T],
    range: Range<usize>,
    position: impl Fn(&T) -> &Range<usize>,
) -> Option<&[T]> {
    if range.is_empty() {
        return None;
    }
    let start = entries.partition_point(|entry| position(entry).end <= range.start);
    let end = entries.partition_point(|entry| position(entry).start < range.end);
    Some(&entries[start..end])
}

/// 印は、その範囲がかかるブロックだけに配る。番号は先頭の表示できる字に付ける。
pub(crate) fn marks_by_block(blocks: &[Block], marks: &[ProseMark]) -> Vec<Vec<BlockMark>> {
    let mut result = vec![Vec::new(); blocks.len()];
    for mark in marks {
        let first = blocks.partition_point(|block| block.source_extent().end <= mark.range.start);
        let mut number = Some(mark.number);
        for (index, block) in blocks.iter().enumerate().skip(first) {
            if block.source_extent().start >= mark.range.end {
                break;
            }
            if let Some(range) = block.display_range(mark.range.clone()) {
                result[index].push(BlockMark {
                    id: mark.id,
                    range,
                    number: number.take(),
                });
            }
        }
    }
    result
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BlockMark {
    pub id: u64,
    pub range: Range<usize>,
    pub number: Option<u32>,
}

/// ブロック内の表示バイト位置。ブロック境界には表示上の字を足さない。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Position {
    pub block: usize,
    pub byte: usize,
}

/// ブロックをまたぐときも両端を字に合わせ、内側の記号と改行を含める。
pub(crate) fn source_selection(blocks: &[Block], a: Position, b: Position) -> Option<Range<usize>> {
    let (start, end) = (a.min(b), a.max(b));
    if start >= end {
        return None;
    }
    let selected = blocks.get(start.block..=end.block)?;
    let ranges = || {
        selected.iter().enumerate().filter_map(|(index, block)| {
            let from = if index == 0 { start.byte } else { 0 };
            let to = if index + 1 == selected.len() {
                end.byte
            } else {
                block.text.len()
            };
            block.source_range(from..to)
        })
    };
    let start_byte = ranges().next()?.start;
    let end_byte = ranges().next_back()?.end;
    Some(start_byte..end_byte)
}

/// 字に当たる行を求める。段落間の余白や行末のあとでは最寄りの字に寄せない。
pub(crate) fn glyph_row(
    x: f32,
    y: f32,
    row_height: f32,
    width: impl FnOnce(usize) -> Option<f32>,
) -> Option<usize> {
    if x < 0.0 || y < 0.0 {
        return None;
    }
    let row = (y / row_height) as usize;
    (x < width(row)?).then_some(row)
}

pub(crate) fn parse(source: &str) -> Vec<Block> {
    let mut offset = 0;
    let mut lines = source
        .split_inclusive('\n')
        .map(|line| {
            let start = offset;
            offset += line.len();
            let content = line
                .strip_suffix('\n')
                .map_or(line, |line| line.strip_suffix('\r').unwrap_or(line));
            (start, content)
        })
        .peekable();
    let mut blocks = Vec::new();
    while let Some((offset, raw)) = lines.next() {
        let line = raw.trim_ascii();
        if line.is_empty() {
            continue;
        }
        if line == "---" {
            let start = offset + subslice_offset(raw, line);
            blocks.push(Block::new(Kind::Rule(start..start + line.len())));
            continue;
        }
        let mut block;
        if let Some((marker, count)) = fence(line) {
            block = Block::new(Kind::Code);
            let mut previous_end = None;
            for (start, code) in lines.by_ref() {
                let close = code.trim_ascii();
                let run = run(close, marker);
                if run >= count && close[run..].is_empty() {
                    break;
                }
                if let Some(end) = previous_end {
                    block.push("\n", end..start);
                }
                let (expanded, tabs) = super::code::Tabs::expand(code);
                for (i, ch) in code.char_indices() {
                    let end = i + ch.len_utf8();
                    block.push(
                        &expanded[tabs.shown(i)..tabs.shown(end)],
                        start + i..start + end,
                    );
                }
                previous_end = Some(start + code.len());
            }
        } else {
            let (kind, content) = block_start(line);
            block = Block::new(kind);
            let mut inline_source = InlineSource::default();
            let mut raw_offset = offset;
            let mut raw = raw;
            let mut content = content;
            loop {
                let start = raw_offset + subslice_offset(raw, content);
                inline_source.push(content, start..start + content.len());
                let Some(&(next_offset, next_raw)) = lines.peek() else {
                    break;
                };
                let next_line = next_raw.trim_ascii();
                let next_content = match block.kind {
                    Kind::Paragraph => paragraph_continuation(next_line),
                    Kind::Quote => {
                        quote(next_line).filter(|next| !next.is_empty() && !content.is_empty())
                    }
                    Kind::Item(_) if next_raw.starts_with("  ") && ordered(next_line).is_none() => {
                        paragraph_continuation(next_line)
                    }
                    _ => None,
                };
                let Some(next_content) = next_content else {
                    break;
                };
                let space = if raw.ends_with("  ") { "\n" } else { " " };
                inline_source.push(space, raw_offset + raw.len()..next_offset);
                lines.next();
                (raw_offset, raw, content) = (next_offset, next_raw, next_content);
            }
            inline(&mut block, &inline_source, &inline_source.text, 0);
        }
        if !block.text.is_empty() {
            block
                .bold
                .sort_unstable_by_key(|range| (range.start, range.end));
            let mut end = 0;
            block.bold.retain(|range| {
                let keep = end < range.end;
                end = end.max(range.end);
                keep
            });
            blocks.push(block);
        }
    }
    blocks
}

fn subslice_offset(text: &str, part: &str) -> usize {
    part.as_ptr() as usize - text.as_ptr() as usize
}

fn fence(line: &str) -> Option<(u8, usize)> {
    let marker = *line.as_bytes().first()?;
    let count = run(line, marker);
    (matches!(marker, b'`' | b'~')
        && count >= 3
        && (marker == b'~' || !line[count..].contains('`')))
    .then_some((marker, count))
}

fn paragraph_continuation(line: &str) -> Option<&str> {
    let starts_list = ordered(line).is_some_and(|(marker, _)| matches!(marker, "1." | "1)"));
    (!line.is_empty()
        && line != "---"
        && fence(line).is_none()
        && heading(line).is_none()
        && bullet(line).is_none()
        && quote(line).is_none()
        && !starts_list)
        .then_some(line)
}

fn block_start(line: &str) -> (Kind, &str) {
    if let Some(text) = heading(line) {
        let trimmed = text.trim_end_matches('#').trim_ascii_end();
        let text = if trimmed.len() != text.len() && text[trimmed.len()..].starts_with(' ') {
            trimmed
        } else {
            text
        };
        (Kind::Heading, text)
    } else if let Some(text) = bullet(line) {
        (Kind::Item("•".into()), text)
    } else if let Some((marker, text)) = ordered(line) {
        (Kind::Item(marker.into()), text)
    } else if let Some(text) = quote(line) {
        // quote() は空の引用に空文字列リテラルを返す。
        (
            Kind::Quote,
            if text.is_empty() {
                &line[line.len()..]
            } else {
                text
            },
        )
    } else {
        (Kind::Paragraph, line)
    }
}

#[derive(Default)]
struct InlineSource {
    text: String,
    mapping: Vec<Mapping>,
}

impl InlineSource {
    fn push(&mut self, text: &str, source: Range<usize>) {
        if !text.is_empty() {
            let start = self.text.len();
            self.text.push_str(text);
            self.mapping.push(Mapping {
                display: start..self.text.len(),
                source,
            });
        }
    }

    fn literal(&self, block: &mut Block, range: Range<usize>) {
        for entry in intersection(&self.mapping, range.clone(), |m| &m.display).unwrap_or_default()
        {
            let start = entry.display.start.max(range.start);
            let end = entry.display.end.min(range.end);
            let piece = &self.text[start..end];
            if entry.source.len() == entry.display.len() {
                block.literal(piece, entry.source.start + start - entry.display.start);
            } else {
                // CRLF の 2 バイトを表示上の 1 字に対応させる。
                block.push(piece, entry.source.clone());
            }
        }
    }
}

/// リンクのラベルに画像があれば、画像のラベルとリンク先を飛ばして外側の閉じ括弧を探す。
fn prose_link(text: &str) -> Option<(&str, &str)> {
    let label = text.strip_prefix('[')?;
    let mut chars = unescaped_chars(label).peekable();
    while let Some((i, ch)) = chars.next() {
        match ch {
            '!' if let Some((_, tail)) = link(&label[i + 1..]) => {
                let end = label.len() - tail.len();
                while chars.next_if(|&(index, _)| index < end).is_some() {}
            }
            '[' => return None,
            ']' => return Some((&label[..i], link_tail(&label[i..])?)),
            _ => {}
        }
    }
    None
}

fn inline(block: &mut Block, source: &InlineSource, mut text: &str, mut offset: usize) {
    while let Some(ch) = text.chars().next() {
        let used = match ch {
            '\\' if text.as_bytes().get(1).is_some_and(u8::is_ascii_punctuation) => {
                source.literal(block, offset + 1..offset + 2);
                2
            }
            '`' => {
                let count = run(text, b'`');
                if let Some((code, rest)) = code_span(text, count) {
                    let start = block.text.len();
                    source.literal(block, offset + count..offset + count + code.len());
                    block.mono.push(start..block.text.len());
                    text.len() - rest.len()
                } else {
                    source.literal(block, offset..offset + count);
                    count
                }
            }
            '[' | '!'
                if let Some((label, rest)) = prose_link(text.strip_prefix('!').unwrap_or(text)) =>
            {
                inline(block, source, label, offset + if ch == '!' { 2 } else { 1 });
                text.len() - rest.len()
            }
            '*' | '_' if text.as_bytes().get(1) == Some(&(ch as u8)) => {
                if let Some(end) = bold_end(&text[2..], ch as u8) {
                    let start = block.text.len();
                    inline(block, source, &text[2..2 + end], offset + 2);
                    block.bold.push(start..block.text.len());
                    4 + end
                } else {
                    let count = run(text, ch as u8);
                    source.literal(block, offset..offset + count);
                    count
                }
            }
            _ => {
                let len = text
                    .char_indices()
                    .skip(1)
                    .find(|&(_, ch)| matches!(ch, '\\' | '`' | '[' | '!' | '*' | '_'))
                    .map_or(text.len(), |(i, _)| i);
                source.literal(block, offset..offset + len);
                len
            }
        };
        text = &text[used..];
        offset += used;
    }
}

fn bold_end(text: &str, marker: u8) -> Option<usize> {
    let mut chars = text.char_indices().peekable();
    while let Some((i, ch)) = chars.next() {
        if ch == '\\' {
            chars.next_if(|&(_, next)| next.is_ascii_punctuation());
        } else if ch == '`' || ch == '[' {
            let rest = &text[i..];
            let tail = if ch == '`' {
                code_span(rest, run(rest, b'`')).map(|(_, tail)| tail)
            } else {
                prose_link(rest).map(|(_, tail)| tail)
            };
            if let Some(tail) = tail {
                let end = text.len() - tail.len();
                while chars.next_if(|&(index, _)| index < end).is_some() {}
            }
        } else if ch as u32 == u32::from(marker)
            && i > 0
            && text.as_bytes().get(i + 1) == Some(&marker)
        {
            return Some(i);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_labels_can_include_an_image_between_words() {
        let source = "前 [状態 ![図](badge(a).png) を見る](https://example.com) 後";
        let blocks = parse(source);
        let block = &blocks[0];
        assert_eq!(block.text, "前 状態 図 を見る 後");
        let drawn = block.text.find('図').unwrap();
        let original = source.find('図').unwrap();
        assert_eq!(
            block.source_range(drawn..drawn + "図".len()),
            Some(original..original + "図".len())
        );
        for hidden in ["![", "](badge(a).png)", "](https://example.com)"] {
            let start = source.find(hidden).unwrap();
            assert_eq!(block.display_range(start..start + hidden.len()), None);
        }
    }

    #[test]
    fn image_only_and_plain_links_map_to_their_visible_labels() {
        for (source, expected) in [
            ("[![図](a.png)](https://example.com)", "図"),
            ("[日付の仕様](https://example.com/(date))", "日付の仕様"),
        ] {
            let blocks = parse(source);
            let block = &blocks[0];
            let start = source.find(expected).unwrap();
            assert_eq!(block.text, expected);
            assert_eq!(
                block.display_range(0..source.len()),
                Some(0..expected.len())
            );
            assert_eq!(
                block.source_range(0..expected.len()),
                Some(start..start + expected.len())
            );
            assert_eq!(block.display_range(0..start), None);
            assert_eq!(
                block.display_range(start + expected.len()..source.len()),
                None
            );
        }
    }

    #[test]
    fn images_show_only_their_alt_text_and_keep_its_source_range() {
        let source = "前 ![図](a.png) と ![別の図](b.png)、\\![リンク](c.png)";
        let blocks = parse(source);
        assert_eq!(blocks[0].text, "前 図 と 別の図、!リンク");
        let start = source.find("図").unwrap();
        assert_eq!(
            blocks[0].source_range(4..7),
            Some(start..start + "図".len())
        );
        assert_eq!(
            blocks[0].display_range(start - 2..start + "図](a.png)".len()),
            Some(4..7)
        );
        assert_eq!(blocks[0].display_range(start - 2..start), None);
    }

    #[test]
    fn only_item_one_interrupts_a_paragraph() {
        let blocks =
            parse("日付の予定\n2028. 年の確認\n2) 補足\n1. 最初\n2. 次\n\n別の予定\n1) 最初");
        let texts: Vec<_> = blocks.iter().map(|block| block.text.as_str()).collect();
        assert_eq!(
            texts,
            [
                "日付の予定 2028. 年の確認 2) 補足",
                "最初",
                "次",
                "別の予定",
                "最初"
            ]
        );
        assert_eq!(blocks[0].kind, Kind::Paragraph);
        assert_eq!(blocks[2].kind, Kind::Item("2.".into()));
        assert_eq!(blocks[4].kind, Kind::Item("1)".into()));
    }

    #[test]
    fn three_backticks_with_a_closer_are_inline_code() {
        let source = concat!("```parseDate``` を実行。\n# 確認\n", "```ts\n日付\n```\n");
        let blocks = parse(source);
        let texts: Vec<_> = blocks.iter().map(|block| block.text.as_str()).collect();
        assert_eq!(texts, ["parseDate を実行。", "確認", "日付"]);
        assert_eq!(blocks[0].kind, Kind::Paragraph);
        assert_eq!(blocks[0].mono, std::slice::from_ref(&(0..9)));
        assert_eq!(blocks[0].source_range(0..9), Some(3..12));
        assert_eq!(blocks[2].kind, Kind::Code);
    }

    #[test]
    fn ideographic_spaces_remain_visible_and_do_not_split_paragraphs() {
        let source = " 　日付　\n　\n 続き\n\n次の段落";
        let blocks = parse(source);
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0].text, "　日付　 　 続き");
        assert_eq!(&source[blocks[0].source_range(0..3).unwrap()], "　");
        assert_eq!(&source[blocks[0].source_range(13..16).unwrap()], "　");
    }

    #[test]
    fn horizontal_rules_split_paragraphs_and_are_not_selectable() {
        let source = "前の文\n --- \n次の文";
        let blocks = parse(source);
        assert_eq!(blocks.len(), 3);
        assert!(matches!(blocks[1].kind, Kind::Rule(_)));
        assert_eq!(&source[blocks[1].source_extent()], "---");
        assert_eq!(blocks[1].display_range(blocks[1].source_extent()), None);
        let left = Position { block: 0, byte: 3 };
        let edge = Position {
            block: 0,
            byte: "前の文".len(),
        };
        let right = Position { block: 2, byte: 3 };
        assert_eq!(
            &source[source_selection(&blocks, left, right).unwrap()],
            "の文\n --- \n次"
        );
        assert_eq!(
            &source[source_selection(&blocks, edge, right).unwrap()],
            "次"
        );
    }

    #[test]
    fn double_click_hit_requires_a_position_on_text() {
        let widths = [30.0, 0.0, 40.0];
        let hit = |x, y| glyph_row(x, y, 20.0, |row| widths.get(row).copied());
        assert_eq!(hit(29.0, 10.0), Some(0));
        assert_eq!(hit(30.0, 10.0), None, "行末より右");
        assert_eq!(hit(0.0, 25.0), None, "改行だけの行");
        assert_eq!(hit(3.0, 61.0), None, "段落の下の余白");
        assert_eq!(hit(3.0, -1.0), None, "段落の上の余白");
        assert_eq!(hit(-1.0, 10.0), None, "段落の左の余白");
    }

    #[test]
    fn maps_utf8_and_the_hidden_marks_in_both_directions() {
        let source = "前 **強調**と `code`、[リンク](https://example.com/a(b))。";
        let blocks = parse(source);
        let block = &blocks[0];
        assert_eq!(block.text, "前 強調と code、リンク。");
        for word in ["前", "強調", "と", "code", "リンク", "。"] {
            let from = source.find(word).unwrap();
            let to = block.text.find(word).unwrap();
            let original = from..from + word.len();
            let drawn = to..to + word.len();
            assert_eq!(block.display_range(original.clone()), Some(drawn.clone()));
            assert_eq!(block.source_range(drawn), Some(original));
        }
        let drawn = block.text.find('強').unwrap()..block.text.find('、').unwrap();
        assert_eq!(
            &source[block.source_range(drawn).unwrap()],
            "強調**と `code"
        );
        let title = source.find('[').unwrap();
        let link_end = source.rfind(')').unwrap() + 1;
        let drawn = block.display_range(title..link_end).unwrap();
        assert_eq!(&block.text[drawn], "リンク");
        let url = source.find("https").unwrap();
        assert_eq!(block.display_range(url..link_end), None);
        let japanese = source.find('強').unwrap();
        let drawn = block.display_range(japanese + 1..japanese + 2).unwrap();
        assert_eq!(&block.text[drawn], "強");
        assert_eq!(block.source_range(0..0), None);
    }

    #[test]
    fn parses_blocks_and_maps_crlf_quotes_and_code_tabs() {
        let source = "  # 見出し ##\r\n\r\n本文\r\n  続き\r\n- 一\r\n2. 二\r\n> 引用\r\n> 次\r\n~~~ts\r\n\t日1\r\nx\r\ny\r\n~~~";
        let blocks = parse(source);
        let actual: Vec<_> = blocks
            .iter()
            .map(|block| (&block.kind, block.text.as_str()))
            .collect();
        assert_eq!(
            actual,
            [
                (&Kind::Heading, "見出し"),
                (&Kind::Paragraph, "本文 続き"),
                (&Kind::Item("•".into()), "一"),
                (&Kind::Item("2.".into()), "二"),
                (&Kind::Quote, "引用 次"),
                (&Kind::Code, "    日1\nx\ny"),
            ]
        );
        let paragraph = &blocks[1];
        assert_eq!(&source[paragraph.source_range(6..7).unwrap()], "\r\n");
        let second_quote_marker = source.find("> 次").unwrap();
        assert_eq!(
            blocks[4].display_range(second_quote_marker..second_quote_marker + 1),
            None
        );
        let code = &blocks[5];
        assert_eq!(&source[code.source_range(1..2).unwrap()], "\t");
        assert_eq!(&source[code.source_range(8..12).unwrap()], "\r\nx\r\ny");
    }

    #[test]
    fn selects_across_blocks_in_either_direction_and_shows_overlapping_marks() {
        let source = "# 日付\n\n**入力** と `date`";
        let blocks = parse(source);
        let a = Position { block: 0, byte: 3 };
        let b = Position { block: 1, byte: 3 };
        let range = source_selection(&blocks, a, b).unwrap();
        assert_eq!(&source[range.clone()], "付\n\n**入");
        assert_eq!(source_selection(&blocks, b, a), Some(range.clone()));
        let edge = Position {
            block: 0,
            byte: "日付".len(),
        };
        let next = Position { block: 1, byte: 0 };
        assert_eq!(source_selection(&blocks, edge, next), None);
        assert_eq!(&source[source_selection(&blocks, edge, b).unwrap()], "入");
        let marks = [
            ProseMark {
                id: 9,
                number: 1,
                range,
            },
            ProseMark {
                id: 2,
                number: 2,
                range: source.find("入力").unwrap()..source.len(),
            },
            ProseMark {
                id: 3,
                number: 3,
                range: 0..1,
            },
        ];
        assert_eq!(
            marks_by_block(&blocks, &marks),
            [
                vec![BlockMark {
                    id: 9,
                    number: Some(1),
                    range: 3..6
                }],
                vec![
                    BlockMark {
                        id: 9,
                        number: None,
                        range: 0..3
                    },
                    BlockMark {
                        id: 2,
                        number: Some(2),
                        range: 0..15
                    },
                ],
            ]
        );
    }

    #[test]
    fn preserves_escaped_incomplete_and_code_markers() {
        let blocks = parse("**[名](url)** と `**x**` と \\**未完。");
        assert_eq!(blocks[0].text, "名 と **x** と **未完。");
        assert_eq!(blocks[0].bold, std::slice::from_ref(&(0..3)));
        assert_eq!(blocks[0].mono, std::slice::from_ref(&(8..13)));
        let blocks = parse("**未完 ` [ラベル](未完");
        assert_eq!(blocks[0].text, "**未完 ` [ラベル](未完");
    }

    #[test]
    fn keeps_inline_markup_across_source_lines_and_list_continuations() {
        let source = "- **確認\r\n  済み**  \r\n  次の行";
        let blocks = parse(source);
        let block = &blocks[0];
        assert_eq!(blocks.len(), 1);
        assert_eq!(block.text, "確認 済み\n次の行");
        assert_eq!(block.bold, std::slice::from_ref(&(0..13)));
        assert_eq!(&source[block.source_range(6..7).unwrap()], "\r\n");
        assert_eq!(&source[block.source_range(13..14).unwrap()], "\r\n");
        assert_eq!(
            &source[block.source_range(0..13).unwrap()],
            "確認\r\n  済み"
        );
    }

    #[test]
    fn parses_empty_documents_and_many_blocks() {
        for source in ["", " \r\n\n", ">\n~~~\n~~~", "[](https://example.com)"] {
            let blocks = parse(source);
            assert!(blocks.is_empty());
            let position = Position { block: 0, byte: 0 };
            assert_eq!(source_selection(&blocks, position, position), None);
        }
        let source = "日付 A1\n\n".repeat(12000);
        let blocks = parse(&source);
        assert_eq!(blocks.len(), 12000);
        assert_eq!(&source[blocks[11999].source_range(7..9).unwrap()], "A1");
    }
}
