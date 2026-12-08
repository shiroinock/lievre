//! hover の本文に使う Markdown の読み取り。
use std::ops::Range;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Block {
    Paragraph(Inline),
    Heading(Inline),
    Bullet(Inline),
    Ordered(String, Inline),
    Code(String),
    Rule,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Inline {
    pub text: String,
    pub mono: Vec<Range<usize>>,
}

impl Inline {
    pub fn plain(text: String) -> Self {
        Self {
            text,
            mono: Vec::new(),
        }
    }
}

/// 空行で段落を分け、フェンス・見出し・箇条書き・引用・水平線を拾う。
pub(crate) fn parse(source: &str) -> Vec<Block> {
    let mut lines = source.lines().peekable();
    let mut blocks = Vec::new();
    while let Some(line) = lines.next() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let fence = run(line, b'`');
        if fence >= 3 {
            let mut code = Vec::new();
            for line in lines.by_ref() {
                let close = line.trim();
                let count = run(close, b'`');
                if count >= fence && close[count..].is_empty() {
                    break;
                }
                code.push(line);
            }
            blocks.push(Block::Code(code.join("\n")));
        } else if let Some(heading) = heading(line) {
            blocks.push(Block::Heading(inline(heading)));
        } else if let Some(item) = bullet(line) {
            blocks.push(Block::Bullet(inline(item)));
        } else if let Some((marker, item)) = ordered(line) {
            blocks.push(Block::Ordered(marker.into(), inline(item)));
        } else if let Some(quote) = quote(line) {
            if !quote.is_empty() {
                blocks.push(Block::Paragraph(inline(quote)));
            }
        } else if line == "---" {
            blocks.push(Block::Rule);
        } else {
            let mut paragraph = String::from(line);
            while let Some(line) = lines.peek().map(|line| line.trim()) {
                if line.is_empty()
                    || run(line, b'`') >= 3
                    || heading(line).is_some()
                    || bullet(line).is_some()
                    || ordered(line).is_some_and(|(marker, _)| matches!(marker, "1." | "1)"))
                    || quote(line).is_some()
                    || line == "---"
                {
                    break;
                }
                paragraph.push(' ');
                paragraph.push_str(line);
                lines.next();
            }
            blocks.push(Block::Paragraph(inline(&paragraph)));
        }
    }
    blocks
}

pub(super) fn run(text: &str, byte: u8) -> usize {
    text.bytes().take_while(|&b| b == byte).count()
}

pub(super) fn heading(text: &str) -> Option<&str> {
    let count = run(text, b'#');
    (1..=6)
        .contains(&count)
        .then(|| text[count..].strip_prefix(' '))
        .flatten()
}

pub(super) fn bullet(text: &str) -> Option<&str> {
    if let [b'-' | b'*' | b'+', b' ', ..] = text.as_bytes() {
        Some(&text[2..])
    } else {
        None
    }
}

pub(super) fn ordered(text: &str) -> Option<(&str, &str)> {
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let rest = &text[digits..];
    let item = rest
        .strip_prefix(". ")
        .or_else(|| rest.strip_prefix(") "))?;
    Some((&text[..digits + 1], item))
}

pub(super) fn quote(text: &str) -> Option<&str> {
    if text == ">" {
        Some("")
    } else {
        text.strip_prefix("> ")
    }
}

/// 同じ数のバッククォートで囲われたコードを拾う。
pub(super) fn code_span(text: &str, delimiter: usize) -> Option<(&str, &str)> {
    let mut rest = &text[delimiter..];
    while let Some(start) = rest.find('`') {
        let count = run(&rest[start..], b'`');
        if count == delimiter {
            let end = text.len() - rest.len() + start;
            return Some((&text[delimiter..end], &text[end + count..]));
        }
        rest = &rest[start + count..];
    }
    None
}

pub(super) fn link(text: &str) -> Option<(&str, &str)> {
    let text = text.strip_prefix('[')?;
    let (end, _) = unescaped_chars(text).find(|&(_, c)| matches!(c, '[' | ']'))?;
    let label = &text[..end];
    Some((label, link_tail(&text[end..])?))
}

/// ラベルを閉じる「](」から、リンク先の後ろに続く本文を得る。
pub(super) fn link_tail(text: &str) -> Option<&str> {
    let destination = text.strip_prefix("](")?;
    let mut depth = 0;
    for (i, c) in unescaped_chars(destination) {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => return Some(&destination[i + 1..]),
            ')' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// リンクの区切りを探すときは、エスケープされた記号を読み飛ばす。
pub(super) fn unescaped_chars(text: &str) -> impl Iterator<Item = (usize, char)> + '_ {
    let mut chars = text.char_indices().peekable();
    std::iter::from_fn(move || {
        while let Some((i, c)) = chars.next() {
            if c == '\\'
                && chars
                    .next_if(|&(_, mark)| mark.is_ascii_punctuation())
                    .is_some()
            {
                continue;
            }
            return Some((i, c));
        }
        None
    })
}

/// 強調の記号と HTML は字のまま残し、リンクはラベルだけにする。
/// ASCII の記号の前のバックスラッシュを外す。コードの中ではそのまま残す。
fn inline(mut source: &str) -> Inline {
    let mut result = Inline::plain(String::new());
    while !source.is_empty() {
        let count = run(source, b'`');
        if let [b'\\', mark, ..] = source.as_bytes()
            && mark.is_ascii_punctuation()
        {
            result.text.push(char::from(*mark));
            source = &source[2..];
        } else if count > 0 {
            if let Some((code, rest)) = code_span(source, count) {
                let start = result.text.len();
                result.text.push_str(code);
                result.mono.push(start..result.text.len());
                source = rest;
            } else {
                result.text.push_str(&source[..count]);
                source = &source[count..];
            }
        } else if let Some((label, rest)) = link(source) {
            let label = inline(label);
            let start = result.text.len();
            result.text.push_str(&label.text);
            result.mono.extend(
                label
                    .mono
                    .into_iter()
                    .map(|r| start + r.start..start + r.end),
            );
            source = rest;
        } else {
            let end = source
                .char_indices()
                .map(|(i, _)| i)
                .skip(1)
                .find(|&i| matches!(source.as_bytes()[i], b'`' | b'[' | b'\\'))
                .unwrap_or(source.len());
            result.text.push_str(&source[..end]);
            source = &source[end..];
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_supported_blocks() {
        let source = "# 型\r\n説明の続き\r\n\r\n本文\r\n続き\r\n- 一\r\n* 二\r\n---\r\n```rust\r\n  let x = 1;\r\n\r\n```\r\n次";
        let plain = |s: &str| Inline::plain(s.into());
        assert_eq!(
            parse(source),
            [
                Block::Heading(plain("型")),
                Block::Paragraph(plain("説明の続き")),
                Block::Paragraph(plain("本文 続き")),
                Block::Bullet(plain("一")),
                Block::Bullet(plain("二")),
                Block::Rule,
                Block::Code("  let x = 1;\n".into()),
                Block::Paragraph(plain("次")),
            ]
        );
    }

    #[test]
    fn inline_code_uses_utf8_bytes_and_links_keep_only_the_label() {
        assert_eq!(
            inline("日 `型` と [`x`](https://example.com/(x))"),
            Inline {
                text: "日 型 と x".into(),
                mono: vec![4..7, 12..13],
            }
        );
        assert_eq!(inline("``a`b``").text, "a`b");
    }

    #[test]
    fn preserves_emphasis_html_and_incomplete_inline_markers() {
        let source = "*強調* _字_ <b>字</b> [未完](url `未完";
        assert_eq!(inline(source), Inline::plain(source.into()));
        assert_eq!(parse(""), []);
    }

    #[test]
    fn a_longer_fence_can_contain_shorter_fences() {
        assert_eq!(
            parse("````md\n```\na\n````"),
            [Block::Code("```\na".into())]
        );
        assert_eq!(parse("```\na"), [Block::Code("a".into())]);
    }

    #[test]
    fn parse_revision_escapes_only_supported_marks_outside_code() {
        assert_eq!(
            parse(r"日\_\*\`x\` `\_` \q"),
            [Block::Paragraph(Inline {
                text: r"日_*`x` \_ \q".into(),
                mono: vec![9..11],
            })],
        );
        assert_eq!(parse("```\n\\_\n```"), [Block::Code(r"\_".into())]);
    }

    #[test]
    fn parse_revision_starts_new_blocks_at_list_markers_and_quotes() {
        let source = "段落\n続き\n1. 一\n2. 二\n前文\n1) 一\n12) 十二\n前文\n+ 三\n前文\n> 引用\n次\n3.14 と 4)例\n>引用なし";
        let plain = |text: &str| Inline::plain(text.into());
        assert_eq!(
            parse(source),
            [
                Block::Paragraph(plain("段落 続き")),
                Block::Ordered("1.".into(), plain("一")),
                Block::Ordered("2.".into(), plain("二")),
                Block::Paragraph(plain("前文")),
                Block::Ordered("1)".into(), plain("一")),
                Block::Ordered("12)".into(), plain("十二")),
                Block::Paragraph(plain("前文")),
                Block::Bullet(plain("三")),
                Block::Paragraph(plain("前文")),
                Block::Paragraph(plain("引用")),
                Block::Paragraph(plain("次 3.14 と 4)例 >引用なし")),
            ],
        );
    }

    #[test]
    fn parse_revision_escapes_every_ascii_punctuation_including_backslash() {
        for mark in (0..=127u8).filter(u8::is_ascii_punctuation).map(char::from) {
            assert_eq!(
                parse(&format!("\\{mark}")),
                [Block::Paragraph(Inline::plain(mark.to_string()))],
            );
        }
        assert_eq!(
            inline(r"\\_ \[x](url) \！ \q"),
            Inline::plain(r"\_ [x](url) \！ \q".into())
        );
        assert_eq!(inline(r"[\[名前\]](url\))"), Inline::plain("[名前]".into()));
    }

    #[test]
    fn parse_revision_later_numbers_stay_in_paragraphs_and_empty_quotes_split_them() {
        let plain = |s: &str| Block::Paragraph(Inline::plain(s.into()));
        assert_eq!(
            parse("予定\n2119. 年の話\n2) 補足\n>  \n次\n>\n> 引用\n>"),
            [
                plain("予定 2119. 年の話 2) 補足"),
                plain("次"),
                plain("引用")
            ],
        );
    }
}
