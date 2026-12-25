//! 글자 다루기 — 견줄 꼴(norm) · 글자 수 · 자르기 · 내보낼 때 다듬기

/// 파이썬 str.isspace 와 같은 빈칸
pub fn is_space(c: char) -> bool {
    matches!(c,
        '\t' | '\n' | '\u{0b}' | '\u{0c}' | '\r' | '\u{1c}'..='\u{1f}' | ' ' | '\u{85}' | '\u{a0}' | '\u{1680}'
        | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}')
}

pub fn strip(s: &str) -> &str {
    s.trim_matches(is_space)
}

pub fn clen(s: &str) -> usize {
    s.chars().count()
}

/// 앞에서 n 글자
pub fn take(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// n 글자가 넘으면 자르고 「…」
pub fn cut(s: &str, n: usize) -> String {
    if clen(s) <= n {
        s.to_string()
    } else {
        format!("{}…", take(s, n.saturating_sub(1)))
    }
}

/// norm — 견줄 꼴: 빈칸 · 가운뎃점 · 낫표 · 따옴표 · 꾸밈표를 빼고 소문자로
pub fn norm(s: &str) -> String {
    let t: String = s.chars().filter(|c| !(is_space(*c) || "·「」『』\"'`*".contains(*c))).collect();
    t.to_lowercase()
}

pub fn is_hangul(c: char) -> bool {
    ('\u{AC00}'..='\u{D7A3}').contains(&c)
}

pub fn is_digit_u(c: char) -> bool {
    c.is_ascii_digit() || ('\u{FF10}'..='\u{FF19}').contains(&c)
}

/// 내보낼 때 다듬기 — 제어 글자(터미널을 움직이는 글자)와 글 방향을 뒤집는 글자를 지운다
pub fn safe(s: &str) -> String {
    s.chars()
        .filter_map(|c| {
            let u = c as u32;
            if c == '\t' {
                Some(' ')
            } else if u < 0x20 || u == 0x7f || (0x80..=0x9f).contains(&u) {
                Some(' ')
            } else if (0x202a..=0x202e).contains(&u) || (0x2066..=0x2069).contains(&u) || u == 0x200e || u == 0x200f || u == 0x061c {
                None
            } else {
                Some(c)
            }
        })
        .collect()
}

/// JSON 글 칸 — 따옴표 안에 넣을 꼴
pub fn json_str(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 || c == '\u{2028}' || c == '\u{2029}' => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn basics() {
        assert_eq!(norm("「환불 규정」 · A"), "환불규정a");
        assert_eq!(cut("가나다라마", 3), "가나…");
        assert_eq!(safe("a\u{1b}[2Jb\u{202e}c"), "a [2Jbc");
        assert_eq!(json_str("a\"b\n"), "\"a\\\"b\\n\"");
    }
}
