//! v2.6.21 칸의 숫자 값 표 — 오른쪽 패널 · 작은 도구줄 · 값 찾기가 같은 표를 씀 (검수 10 설계서 4-3)
//! 값을 읽고 쓰는 길을 하나로: 여러 칸이면 모두에, 상대로 바꾸면(↑↓ · 끌기 · +=) 저마다 제 값에서
use super::*;
use super::wdock as w;

pub struct Fd { pub id: &'static str, pub name: &'static str, pub unit: &'static str, pub lo: f64, pub hi: f64, pub step: f64, pub sec: &'static str, pub attr: &'static str, pub words: &'static str }
const fn f(id: &'static str, name: &'static str, unit: &'static str, lo: f64, hi: f64, step: f64, sec: &'static str, attr: &'static str, words: &'static str) -> Fd { Fd { id, name, unit, lo, hi, step, sec, attr, words } }
pub const FIELDS: &[Fd] = &[
    f("fs", "글자 크기", "pt", 4.0, 40.0, 0.5, w::S_TXT, "id=kpFs", "글씨 폰트 크기"),
    f("pd", "안쪽 여백", "mm", 0.0, 20.0, 0.5, w::S_PAD, "data-dkn=pd", "여백 패딩 안여백"),
    f("lh", "줄 간격", "%", 80.0, 300.0, 5.0, w::S_PAD, "data-dkn=lh", "행간 줄간격"),
    f("ls", "자간", "%", -20.0, 60.0, 1.0, w::S_PAD, "data-dkn=ls", "글자 사이 간격"),
    f("ti", "첫 줄 들여쓰기", "mm", -20.0, 20.0, 0.5, w::S_PAD, "data-dkn=ti", "들여쓰기 내어쓰기"),
    f("x", "가로 자리", "mm", -2000.0, 2000.0, 0.5, w::S_POS, "data-v9i=x", "왼쪽 위치"),
    f("y", "세로 자리", "mm", -2000.0, 2000.0, 0.5, w::S_POS, "data-v9i=y", "위쪽 위치"),
    f("w", "너비", "mm", 1.0, 2000.0, 0.5, w::S_POS, "data-v9i=w", "폭 가로 크기"),
    f("h", "높이", "mm", 1.0, 2000.0, 0.5, w::S_POS, "data-v9i=h", "세로 크기"),
    f("subh", "부제 띠 높이", "mm", 2.0, 40.0, 0.5, w::S_TTL, "data-sub=높이", "제목 띠 높이"),
    f("subpt", "부제 띠 글자", "pt", 3.0, 40.0, 0.5, w::S_TTL, "data-sub=pt", "제목 띠 글자 크기"),
    f("lfs", "칸 제목 글자", "pt", 3.0, 60.0, 0.5, w::S_TTL, "data-tk=lfs", "이름 글자 크기"),
    f("mkw", "제목 표시 폭", "mm", 0.0, 30.0, 0.1, w::S_TTL, "data-tk=mkw", "막대 폭"),
    f("mkg", "표시와 글 사이", "mm", 0.0, 30.0, 0.1, w::S_TTL, "data-tk=mkg", "막대 간격"),
    f("rad", "둥글기", "mm", 0.0, 30.0, 0.5, w::S_IMG, "data-ik=rad", "모서리 라운드"),
    f("op", "진하기", "%", 0.0, 100.0, 5.0, w::S_IMG, "data-ik=op", "투명도 흐리게"),
    f("vz", "그림 확대", "%", 10.0, 2000.0, 5.0, w::S_IMG, "data-vw=z", "자르기 줌 배율"),
];
pub fn by_id(id: &str) -> Option<&'static Fd> { FIELDS.iter().find(|x| x.id == id) }
/// 값 칸 요소 → 표의 줄
pub fn of(e: &Element) -> Option<&'static Fd> {
    e.closest("#kanProp").ok().flatten()?;
    FIELDS.iter().find(|x| x.attr.split_once('=').map(|(a, v)| e.get_attribute(a).as_deref() == Some(v)).unwrap_or(false))
}
/// 지금 패널에 그 값 칸이 있는지
pub fn of_shown(d: &Fd) -> bool { d.attr.split_once('=').map(|(a, v)| q(&format!("#kanProp [{}=\"{}\"]", a, v)).is_some()).unwrap_or(false) }
pub fn r2(v: f64) -> f64 { (v * 100.0).round() / 100.0 }
fn sub(a: &App, k: &str) -> Value { v269::sty(a, k)["sub"].clone() }
/// 지금 값 (정하지 않은 값은 화면에 쓰이는 처음 값). 이 칸에 없는 값이면 None
pub fn get(a: &App, k: &str, id: &str) -> Option<f64> {
    let st = style::effective(a, k);
    let pic = a.img_of(k);
    Some(match id {
        "fs" => edit::fs_now(a, k),
        "pd" => match st["pdl"].as_array() { Some(p) if p.len() == 4 => { let v: Vec<f64> = p.iter().map(fv).collect(); if v.iter().any(|x| (x - v[0]).abs() > 0.01) { return None; } v[0] } _ => st["pd"].as_f64().unwrap_or(1.4) },
        "lh" => st["lh"].as_f64().unwrap_or(138.0),
        "ls" | "ti" => st[id].as_f64().unwrap_or(0.0),
        "x" | "y" | "w" | "h" => { let m = v269::seen(a, k); r2(m["xywh".find(id)?]) }
        "subh" => sub(a, k)["높이"].as_f64().unwrap_or(5.4),
        "subpt" => sub(a, k)["pt"].as_f64().unwrap_or(8.0),
        "lfs" => st["lfs"].as_f64().unwrap_or(8.0),
        "mkw" => st["mkw"].as_f64().unwrap_or(1.0),
        "mkg" => st["mkg"].as_f64().unwrap_or(1.0),
        "rad" => { pic?; st["rad"].as_f64().unwrap_or(0.0) }
        "op" => { pic?; st["op"].as_f64().unwrap_or(100.0) }
        "vz" => { let s = pic?; (a.get_view(k, &s).z * 100.0).round() }
        _ => return None,
    })
}
/// 잠금이 막는 값인지: 자리 · 크기 · 그림 확대는 「자유」에서만, 나머지는 「꾸밈만」에서도
pub fn barred(a: &App, k: &str, id: &str) -> bool { match hub::lock_of(&a.s, k, a.page_of(k)) { "자유" => false, "꾸밈만" => matches!(id, "x" | "y" | "w" | "h" | "vz"), _ => true } }
/// 값 하나 쓰기 (None = 처음 값으로). 되돌리기 · 다시 그리기는 부른 쪽이. 바꿨으면 true
pub fn set(a: &mut App, k: &str, d: &Fd, v: Option<f64>) -> bool {
    let v = v.map(|v| r2(v.clamp(d.lo, d.hi)));
    let j = v.map(|v| json!(v)).unwrap_or(Value::Null);
    if barred(a, k, d.id) { return false; }
    match d.id {
        "x" | "y" | "w" | "h" => {
            let (Some(v), Some(i)) = (v, "xywh".find(d.id)) else { return false };
            let mut m = v269::seen(a, k); m[i] = v; multi::put_mm(a, k, m);
        }
        "fs" => edfix::set_look(a, k, "fs", j),
        "pd" => { kan::sty_set(a, k, "pdl", Value::Null); kan::sty_set(a, k, "pd", j); }
        "lh" | "ls" => edfix::set_look(a, k, d.id, j),
        "subh" => kan::sub_set(a, k, "높이", j),
        "subpt" => kan::sub_set(a, k, "pt", j),
        "rad" | "op" => { if a.img_of(k).is_none() { return false; } let plain = v == Some(if d.id == "op" { 100.0 } else { 0.0 }); kan::sty_set(a, k, d.id, if plain { Value::Null } else { j }) }
        "vz" => { if a.img_of(k).is_none() { return false; } lay::set_view(a, k, "z", v.unwrap_or(100.0)) }
        _ => kan::sty_set(a, k, d.id, j),
    }
    true
}
/// 칸 크기를 바꾸는 값: 안의 표 · 글도 함께 (inner.rs)
pub fn size(d: &Fd) -> bool { matches!(d.id, "w" | "h") }
#[derive(Clone, Copy)]
pub enum How { To(Option<f64>), By(f64) }
/// 고른 칸 모두에. chain = 바로 앞과 이어진 일(되돌리기 자리를 새로 만들지 않음). 바뀐 칸 수
pub fn apply(a: &mut App, d: &Fd, how: How, chain: bool) -> usize {
    let ks = multi::targets(a);
    if ks.is_empty() { return 0; }
    if !chain { a.snap(); }
    let was = if size(d) { inner::hold(a, &ks) } else { vec![] };
    let mut hit = vec![];
    for k in &ks {
        let v = match how { How::To(v) => v, How::By(x) => match get(a, k, d.id) { Some(c) => Some(c + x), None => continue } };
        if set(a, k, d, v) { hit.push(k.clone()); }
    }
    if hit.is_empty() { if !chain { a.undo.pop(); } if ks.iter().any(|k| barred(a, k, d.id)) { toast(w::V_LOCK); } kan::draw_prop(a); return 0; }
    let n = hit.len();
    inner::all(a, &was);
    show(a, hit); a.save(); kan::draw_prop(a);
    inner::tell(a, &was);
    n
}
/// 바뀐 칸만 다시 그림
pub fn show(a: &App, ks: Vec<String>) {
    for k in &ks { if let Some(x) = blk(k).and_then(|e| e.query_selector(":scope > .dat").ok().flatten()) { x.remove_attribute("data-sig").ok(); } }
    a.render_some(ks.into_iter().collect());
}
/// 고른 칸들의 값: 같으면 그 값, 다르면 None
pub fn common(a: &App, id: &str) -> Option<f64> {
    let v: Vec<f64> = multi::targets(a).iter().filter_map(|k| get(a, k, id)).collect();
    v.first().copied().filter(|x| v.iter().all(|y| (x - y).abs() < 0.005))
}
/// 적은 글 → 바꿀 일: 「90」 「90/2」 「+=2」 「*=1.5」 「」(처음 값)
/// 숫자에 붙은 단위를 그 칸의 단위로 (「2cm」 → mm 칸이면 20, 「3mm」 → pt 칸이면 8.5). 단위가 없으면 그대로
pub fn units(t: &str, to: &str) -> String {
    const U: [(&str, f64); 9] = [("센티미터", 10.0), ("밀리미터", 1.0), ("센티", 10.0), ("밀리", 1.0), ("cm", 10.0), ("mm", 1.0), ("in", 25.4), ("pt", 25.4 / 72.0), ("px", 25.4 / 96.0)];
    let Some(base) = U.iter().find(|u| u.0 == to).map(|u| u.1) else { return t.to_string() };
    let (t, mut out, mut i) = (t.to_lowercase(), String::new(), 0);
    while let Some(c) = t[i..].chars().next() {
        if !c.is_ascii_digit() && c != '.' { out.push(c); i += c.len_utf8(); continue; }
        let n = t[i..].find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ','))).unwrap_or(t.len() - i);
        let (num, rest) = (&t[i..i + n], &t[i + n..]);
        let sp = rest.len() - rest.trim_start().len();
        match (U.iter().find(|u| rest[sp..].starts_with(u.0)), num.replace(',', ".").parse::<f64>()) {
            (Some(u), Ok(v)) => { out += &r2(v * u.1 / base).to_string(); i += n + sp + u.0.len(); }
            _ => { out += num; i += n; }
        }
    }
    out
}
/// 단위까지 읽음
pub fn parse_in(t: &str, cur: f64, unit: &str) -> Option<How> { parse(&units(t, unit), cur) }
pub fn parse(t: &str, cur: f64) -> Option<How> {
    let t: String = t.chars().filter(|c| !c.is_whitespace()).map(|c| match c { '×' | 'x' => '*', '÷' => '/', '−' => '-', ',' => '.', c => c }).collect();
    let t = t.trim_end_matches("mm").trim_end_matches("pt").trim_end_matches('%');
    if t.is_empty() { return Some(How::To(None)); }
    for op in ["+=", "-=", "*=", "/="] {
        if let Some(r) = t.strip_prefix(op) {
            let v = calc(r)?;
            return Some(match op { "+=" => How::By(v), "-=" => How::By(-v), "*=" => How::To(Some(cur * v)), _ => if v == 0.0 { return None } else { How::To(Some(cur / v)) } });
        }
    }
    calc(t).map(|v| How::To(Some(v)))
}
/// + - * / 만 있는 셈 (곱하기 · 나누기 먼저)
fn calc(t: &str) -> Option<f64> {
    let c: Vec<char> = t.chars().collect();
    let mut i = 0;
    fn num(c: &[char], i: &mut usize) -> Option<f64> {
        // 괄호 먼저
        let neg = matches!(c.get(*i..*i + 2), Some(['-', '(']));
        if neg || c.get(*i) == Some(&'(') { *i += 1 + neg as usize; let v = sum(c, i)?; if c.get(*i) != Some(&')') { return None; } *i += 1; return Some(if neg { -v } else { v }); }
        let s = *i;
        if matches!(c.get(*i), Some('-' | '+')) { *i += 1; }
        while matches!(c.get(*i), Some(x) if x.is_ascii_digit() || *x == '.') { *i += 1; }
        c.get(s..*i)?.iter().collect::<String>().parse().ok()
    }
    fn term(c: &[char], i: &mut usize) -> Option<f64> {
        let mut v = num(c, i)?;
        while let Some(o @ ('*' | '/')) = c.get(*i).copied() { *i += 1; let r = num(c, i)?; if o == '*' { v *= r } else { if r == 0.0 { return None; } v /= r } }
        Some(v)
    }
    fn sum(c: &[char], i: &mut usize) -> Option<f64> {
        let mut v = term(c, i)?;
        while let Some(o @ ('+' | '-')) = c.get(*i).copied() { *i += 1; let r = term(c, i)?; if o == '+' { v += r } else { v -= r } }
        Some(v)
    }
    let v = sum(&c, &mut i)?;
    if i == c.len() && v.is_finite() { Some(v) } else { None }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn calc_order() {
        assert_eq!(calc("90/2"), Some(45.0)); assert_eq!(calc("2+3*4-1"), Some(13.0)); assert_eq!(calc("-5+2"), Some(-3.0));
        assert_eq!(calc("4/0"), None); assert_eq!(calc("4+"), None); assert_eq!(calc("abc"), None);
        assert_eq!(calc("(210-10*2)/2"), Some(95.0)); assert_eq!(calc("-(2+3)*2"), Some(-10.0)); assert_eq!(calc("(1+2"), None);
        assert_eq!(units("2cm+5", "mm"), "20+5"); assert_eq!(units("3 mm", "pt"), "8.5"); assert_eq!(units("+=1cm", "mm"), "+=10"); assert_eq!(units("1in", "mm"), "25.4"); assert_eq!(units("50", "%"), "50"); assert_eq!(units("2.5센티", "mm"), "25");
    }
    #[test] fn relative() {
        assert!(matches!(parse("+=2", 10.0), Some(How::By(v)) if v == 2.0)); assert!(matches!(parse("*=1.5", 10.0), Some(How::To(Some(v))) if v == 15.0));
        assert!(matches!(parse("", 1.0), Some(How::To(None)))); assert!(matches!(parse("12.5 mm", 1.0), Some(How::To(Some(v))) if v == 12.5)); assert!(parse("??", 1.0).is_none());
    }
}
