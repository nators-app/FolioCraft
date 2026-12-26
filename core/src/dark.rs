//! v2.6.16 어두운 화면: 시안틀의 CSS에서 색이 든 값만 골라 어두운 값으로 바꾼 덮어쓰기를 만듦
//! 작가 12-24: 「다크모드 전환을 통합정보나 설정 패널에서 선택할수 있게」
//! - 쪽(.sheet) 안은 건드리지 않음: 선택자 끝마다 `:not(.sheet *)`를 붙임 — 포트폴리오 색은 밝은 화면 · 어두운 화면 · 출력이 같음
//! - `@media screen` 안에만 두므로 인쇄 · PDF에는 들어가지 않음
//! - 시안틀 색을 고치면 어두운 값도 다음 조립 때 저절로 따라감 (손으로 맞추는 표는 없음)
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq)]
enum Kind { Text, Back, Line }

fn kind(prop: &str) -> Option<Kind> {
    match prop {
        "color" | "fill" | "stroke" | "caret-color" | "-webkit-text-fill-color" => Some(Kind::Text),
        "background" | "background-color" | "background-image" => Some(Kind::Back),
        "border" | "border-top" | "border-bottom" | "border-left" | "border-right" | "border-color" | "border-top-color" | "border-bottom-color" | "border-left-color" | "border-right-color" | "outline" | "outline-color" => Some(Kind::Line),
        _ => None,
    }
}
fn to_hsl(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let l = (mx + mn) / 2.0;
    let d = mx - mn;
    if d < 1e-6 { return (0.0, 0.0, l); }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if mx == r { ((g - b) / d).rem_euclid(6.0) } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    (h * 60.0, s, l)
}
/// 밝은 화면 색 → 어두운 화면 색
fn turn(r: u8, g: u8, b: u8, al: f64, k: Kind) -> String {
    let (h, s, l) = to_hsl(r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0);
    // 창 뒤를 가리는 어두운 막: 테마 색을 띠지 않음 (작가 12-26 「스킨이 내 보고서도 가려」 — 막이 페이지까지 물들였음)
    if k == Kind::Back && (0.2..0.95).contains(&al) && l < 0.5 { return format!("rgba({r},{g},{b},{al})"); }
    let (s2, l2) = match k {
        Kind::Text => if l > 0.85 { (s, l) } else { (s.min(0.55), (0.90 - 0.42 * l).clamp(0.62, 0.92)) },
        Kind::Back => {
            if al < 0.2 { (s.min(0.4), if l < 0.5 { 0.85 } else { 0.2 }) }          // 살짝 덮는 바탕
            else if l > 0.72 { (s.min(0.32) * if l > 0.985 { 0.0 } else { 1.0 }, 0.135 + (1.0 - l) * 0.55) }
            else if l < 0.22 { (s.min(0.2), 0.30) }                                    // 먹색 단추
            else { (s, l.min(0.42)) }
        }
        Kind::Line => if l > 0.62 { (s.min(0.15), 0.27) } else if l < 0.22 { (s.min(0.15), 0.62) } else { (s, l.max(0.5)) },
    };
    let tail = if al >= 0.999 { String::new() } else { format!(" / {}", al) };
    // 나만의 테마(theme.rs)가 바꿀 수 있는 자리: 강조색 갈래는 색상만, 회색 갈래는 색상 · 진하기 · 밝기. 값을 주지 않으면 예전 색 그대로
    if s > 0.25 && (165.0..215.0).contains(&h) { return format!("hsl(var(--thA,{:.0}) {:.0}% {:.1}%{})", h, s2 * 100.0, l2 * 100.0, tail); }
    if s > 0.25 && l < 0.97 { return format!("hsl({:.0} {:.0}% {:.1}%{})", h, s2 * 100.0, l2 * 100.0, tail); } // 뜻이 있는 색(빨강 · 노랑)
    if k == Kind::Text { return format!("hsl({:.0} {:.0}% {:.1}%{})", h, s2 * 100.0, l2 * 100.0, tail); } // 글과 아이콘은 바탕의 색조를 띠지 않음 (탁해지지 않게)
    let (ks, kl) = match k { Kind::Back if l2 > 0.25 => (0.6, 0.3), // 먹색 단추: 흰 글자가 읽히게
         Kind::Back => (1.0, 1.0), _ => (0.8, 0.8) };
    format!("hsl(var(--thH,{:.0}) calc({:.0}% + var(--thS,0%)*{}) calc({:.1}% + var(--thL,0%)*{}){})", h, s2 * 100.0, ks, l2 * 100.0, kl, tail)
}
fn hex(s: &str) -> Option<(u8, u8, u8, f64)> {
    if !s.chars().all(|c| c.is_ascii_hexdigit()) { return None; }
    let v = |i: usize, n: usize| -> Option<u8> { let p = u8::from_str_radix(s.get(i..i + n)?, 16).ok()?; Some(if n == 1 { p * 17 } else { p }) };
    match s.len() {
        3 => Some((v(0, 1)?, v(1, 1)?, v(2, 1)?, 1.0)),
        4 => Some((v(0, 1)?, v(1, 1)?, v(2, 1)?, v(3, 1)? as f64 / 255.0)),
        6 => Some((v(0, 2)?, v(2, 2)?, v(4, 2)?, 1.0)),
        8 => Some((v(0, 2)?, v(2, 2)?, v(4, 2)?, v(6, 2)? as f64 / 255.0)),
        _ => None,
    }
}
fn close(s: &str, open: usize) -> Option<usize> {
    let mut d = 0;
    for (i, c) in s[open..].char_indices() { match c { '(' => d += 1, ')' => { d -= 1; if d == 0 { return Some(open + i); } } _ => {} } }
    None
}
/// 값 안의 색을 모두 바꿈. 변수는 밝은 값으로 풀어서 쓰임새(글 · 바탕 · 선)에 맞게 바꿈
fn value(v: &str, k: Kind, vars: &HashMap<String, String>, deep: u8) -> String {
    let (mut o, mut i) = (String::new(), 0);
    while i < v.len() {
        let r = &v[i..];
        let word0 = !o.chars().last().map(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_').unwrap_or(false);
        if r.starts_with("url(") { if let Some(e) = close(v, i + 3) { o.push_str(&v[i..=e]); i = e + 1; continue; } }
        if let Some(t) = r.strip_prefix('#') {
            let n = t.bytes().take_while(|b| b.is_ascii_hexdigit()).count();
            if let Some((a, b, c, al)) = hex(&t[..n]) { o.push_str(&turn(a, b, c, al, k)); i += 1 + n; continue; }
        }
        if word0 && (r.starts_with("rgb(") || r.starts_with("rgba(")) {
            let p = i + r.find('(').unwrap();
            if let Some(e) = close(v, p) {
                let n: Vec<f64> = v[p + 1..e].split([',', '/', ' ']).filter_map(|x| x.trim().parse().ok()).collect();
                if n.len() >= 3 { o.push_str(&turn(n[0] as u8, n[1] as u8, n[2] as u8, n.get(3).copied().unwrap_or(1.0), k)); i = e + 1; continue; }
            }
        }
        if word0 && r.starts_with("var(") {
            if let Some(e) = close(v, i + 3) {
                let name = v[i + 4..e].split(',').next().unwrap_or("").trim();
                match vars.get(name) { Some(x) if deep < 4 => o.push_str(&value(x, k, vars, deep + 1)), _ => o.push_str(&v[i..=e]) }
                i = e + 1; continue;
            }
        }
        let mut named = false;
        for (w, c) in [("white", 255u8), ("black", 0)] {
            if word0 && r.starts_with(w) && !r[w.len()..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '-') { o.push_str(&turn(c, c, c, 1.0, k)); i += w.len(); named = true; break; }
        }
        if named { continue; }
        let c = r.chars().next().unwrap(); o.push(c); i += c.len_utf8();
    }
    o
}
fn split(s: &str, sep: char) -> Vec<&str> {
    let (mut out, mut d, mut st, mut q) = (vec![], 0i32, 0, None::<char>);
    for (i, c) in s.char_indices() {
        if let Some(x) = q { if c == x { q = None; } continue; }
        match c { '"' | '\'' => q = Some(c), '(' | '[' => d += 1, ')' | ']' => d -= 1, _ if c == sep && d == 0 => { out.push(&s[st..i]); st = i + c.len_utf8(); } _ => {} }
    }
    out.push(&s[st..]); out
}
/// 쪽 안에만 쓰는 선택자인지
fn in_sheet(s: &str) -> bool { [".sheet", ".xpw", "@page"].iter().any(|x| s.contains(x)) }
fn scope(sel: &str) -> Option<String> {
    let s = sel.trim();
    if s.is_empty() || in_sheet(s) || s.starts_with(":root") || s == "*" { return None; }
    // 가짜 요소 앞에 넣음
    let cut = s.find("::").or_else(|| [":before", ":after", ":placeholder"].iter().filter_map(|p| s.rfind(p)).min()).unwrap_or(s.len());
    let (a, b) = s.split_at(cut);
    let a = format!("{}:not(.sheet *)", a);
    Some(if let Some(r) = a.strip_prefix("html") { format!("html.dark{}{}", r, b) } else if let Some(r) = a.strip_prefix("body") { format!("body.dark{}{}", r, b) } else { format!("body.dark {}{}", a, b) })
}
fn rules(css: &str, vars: &HashMap<String, String>, out: &mut String) {
    let mut i = 0;
    while let Some(p) = css[i..].find('{') {
        let head = css[i..i + p].trim();
        let head = head.rsplit(';').next().unwrap_or(head).trim();
        let (mut d, mut e) = (0, css.len());
        for (j, c) in css[i + p..].char_indices() { match c { '{' => d += 1, '}' => { d -= 1; if d == 0 { e = i + p + j; break; } } _ => {} } }
        let body = &css[i + p + 1..e.min(css.len())];
        i = (e + 1).min(css.len());
        if head.starts_with('@') {
            if head.starts_with("@media") && !head.contains("print") { let mut t = String::new(); rules(body, vars, &mut t); if !t.is_empty() { out.push_str(&format!("{}{{{}}}\n", head, t)); } }
            continue;
        }
        let ds: String = split(body, ';').iter().filter_map(|d| { let (p, v) = d.split_once(':')?; let p = p.trim().to_ascii_lowercase(); let k = kind(&p)?; Some(format!("{}:{};", p, value(v.trim(), k, vars, 0))) }).collect();
        if ds.is_empty() { continue; }
        let sels: Vec<String> = split(head, ',').into_iter().filter_map(scope).collect();
        if !sels.is_empty() { out.push_str(&format!("{}{{{}}}\n", sels.join(","), ds)); }
    }
}
fn no_comment(css: &str) -> String {
    let (mut o, mut r) = (String::new(), css);
    while let Some(a) = r.find("/*") { o.push_str(&r[..a]); r = r[a + 2..].find("*/").map(|b| &r[a + 2 + b + 2..]).unwrap_or(""); }
    o.push_str(r); o
}
/// 시안틀 CSS 전체 → 어두운 화면 덮어쓰기
pub fn css(src: &str) -> String {
    let src = no_comment(src);
    // :root 변수 (뒤에 적힌 것이 이김)
    let mut vars: Vec<(String, String)> = vec![];
    let mut r = src.as_str();
    while let Some(a) = r.find(":root{") {
        let e = r[a..].find('}').map(|x| a + x).unwrap_or(r.len());
        for d in split(&r[a + 6..e], ';') { if let Some((n, v)) = d.split_once(':') { let n = n.trim(); if n.starts_with("--") { vars.retain(|x| x.0 != n); vars.push((n.into(), v.trim().into())); } } }
        r = &r[e..];
    }
    let map: HashMap<String, String> = vars.iter().cloned().collect();
    let is_col = |v: &str| v.starts_with('#') || v.starts_with("rgb");
    // 코드 안에서 바로 쓰는 변수: 이름의 쓰임새대로
    let k_of = |n: &str| if ["--paper", "--bg0", "--sf", "--sf2", "--acc-s"].contains(&n) { Kind::Back } else if n.starts_with("--line") || n == "--rule" { Kind::Line } else { Kind::Text };
    let dark: String = vars.iter().filter(|x| is_col(&x.1)).map(|(n, v)| format!("{}:{};", n, value(v, k_of(n), &map, 0))).collect();
    // 패널마다 테마가 다를 수 있으므로 색 변수를 패널 자리에서 다시 셈함 (--th* 는 쓰이는 자리의 값으로 풀림)
    let parts = "body.dark,body.dark header.top,body.dark #mbar,body.dark .ltb,body.dark #side,body.dark #cl,body.dark #board";
    let light: String = vars.iter().filter(|x| is_col(&x.1)).map(|(n, v)| format!("{}:{};", n, v)).collect();
    let mut out = String::from("@media screen{\nhtml.dark{color-scheme:dark;background:#15191A}\n");
    rules(&src, &map, &mut out);
    out.push_str(&format!("{}{{{}}}\nbody.dark .sheet,body.dark .xpw{{{}color-scheme:light}}\nbody.dark .sheet{{color:{}}}\n", parts, dark, light, map.get("--t1").map(|s| s.as_str()).unwrap_or("#171D1F")));
    out.push_str("body.dark{background:#15191A!important}\n}\n");
    out
}

#[cfg(test)]
mod t {
    #[test]
    fn dark_css() {
        let c = super::css(":root{--ink:#1B272B;--paper:#E9EDEC}\n/* x{ */body{color:var(--ink)}#a .b,.sheet .c{background:#fff;padding:1px}.d::before{color:#000}@media print{.e{color:#000}}@media (max-width:9px){.f{border:1px solid #ccc}}");
        assert!(c.contains("body.dark #a .b:not(.sheet *){background:hsl(var(--thH,0) calc(0% + var(--thS,0%)*1) calc(13.5% + var(--thL,0%)*1));}"), "{c}");
        assert!(c.contains("body.dark .d:not(.sheet *)::before{"));
        assert!(!c.contains(".sheet .c") && !c.contains(".e") && !c.contains("padding"));
        assert!(c.contains("body.dark #side,body.dark #cl,body.dark #board{--ink:"));
        assert!(super::css("a{color:#2E6E79;background:#C23B33}").contains("color:hsl(var(--thA,") && !super::css("a{background:#C23B33}").contains("--th"));
        // 뒤를 가리는 막과 글자에는 테마 색이 섞이지 않음
        let v = super::css(".v{background:rgba(20,30,32,.32);color:#4E585C}"); assert!(v.contains("rgba(20,30,32,0.32)") && !v.contains(".v:not(.sheet *){background:hsl") && !v.contains("--thH"), "{v}");
        assert!(c.contains("@media (max-width:9px){body.dark .f:not(.sheet *){border:1px solid "));
    }
}
