//! 名前や引用を一行の平文に整える。

pub(crate) fn one_line_chars(text: &str) -> impl Iterator<Item = char> + '_ {
    // 向きを変える制御とゼロ幅の空白を除く。ZWJ・ZWNJ と LRM・RLM は残す。
    let mut chars = text
        .chars()
        .filter(|c| !matches!(c, '\u{200B}' | '\u{061C}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'))
        .peekable();
    let separator = |c: char| c.is_whitespace() || c.is_control();
    let mut started = false;
    std::iter::from_fn(move || {
        let c = chars.next()?;
        if !separator(c) {
            started = true;
            return Some(c);
        }
        while chars.next_if(|c| separator(*c)).is_some() {}
        if started {
            chars.peek().map(|_| ' ')
        } else {
            started = true;
            chars.next()
        }
    })
}

pub(crate) fn excerpt(text: &str, limit: usize) -> String {
    let mut chars = one_line_chars(text);
    let mut excerpt: String = chars.by_ref().take(limit).collect();
    if limit > 0 && chars.next().is_some() {
        excerpt.pop();
        excerpt.push('…');
    }
    excerpt
}
