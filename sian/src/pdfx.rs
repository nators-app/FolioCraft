//! v2.6.27 PDF의 책갈피와 링크 (12-11) — 보이지 않는 제목(묶음 → 페이지)과 링크를 내보낼 페이지에만 심음
//! 책갈피는 본체가 브라우저에 「제목으로 책갈피 만들기」를 시켜 생김. 글 · 자리 · 모양은 바뀌지 않음
use super::*;

#[derive(Default)]
pub struct Marks { heads: BTreeMap<usize, Vec<(u8, String)>>, links: BTreeMap<usize, Vec<(String, Option<usize>, String, usize)>> }

fn flat(s: &str) -> String { s.split_whitespace().collect::<Vec<_>>().join(" ") }
/// 내보낼 페이지들의 책갈피 이름 · 목차 링크
pub fn plan(a: &App, sheets: &[Element]) -> Marks {
    let ps: Vec<usize> = sheets.iter().filter_map(|s| data(s, "p").parse().ok()).collect();
    let mut m = Marks::default();
    let mut last = String::new();
    for p in &ps {
        let mut h = vec![];
        if let Some(b) = bundle::of_page(*p) { if b.key != last { last = b.key.clone(); let l = flat(&b.label); if !l.is_empty() { h.push((1, match sv(&a.plan["쪽"][*p]["묶음"]).split_once(" · ") { Some((_, n)) if !l.contains(n.trim()) => format!("{} · {}", l, flat(n)), _ => l })); } } }
        let t = flat(&sv(&a.plan["쪽"][*p]["이름"]));
        h.push((if last.is_empty() { 1 } else { 2 }, if t.is_empty() { format!("페이지 {}", p + 1) } else { t }));
        m.heads.insert(*p, h);
    }
    for r in tocx::rows(a) { if ps.contains(&r.page) && ps.contains(&r.target) { m.links.entry(r.page).or_default().push((r.kan.clone(), r.part(), r.name.clone(), r.target)); } }
    m
}
const HEAD: &str = "position:absolute;left:0;top:0;margin:0;padding:0;font-size:2px;line-height:1;white-space:nowrap;color:transparent;background:none;border:0;pointer-events:none;z-index:0";
fn anchor(href: &str) -> Element { let a = create("a", ""); a.set_attribute("href", href).ok(); a.set_attribute("style", "color:inherit;text-decoration:none").ok(); a }
fn texts(n: &web_sys::Node, out: &mut Vec<web_sys::Text>) {
    if let Some(t) = n.dyn_ref::<web_sys::Text>() { out.push(t.clone()); return; }
    if let Some(e) = n.dyn_ref::<Element>() { if ["STYLE", "SCRIPT", "A", "svg"].contains(&e.tag_name().as_str()) { return; } }
    let l = n.child_nodes();
    for i in 0..l.length() { if let Some(c) = l.item(i) { texts(&c, out); } }
}
/// 글 속 메일 · 웹 주소: (시작, 끝, 링크) — 글자 번호
fn addrs(t: &str) -> Vec<(usize, usize, String)> {
    let c: Vec<char> = t.chars().collect();
    let part = |x: char| x.is_ascii_alphanumeric() || "-._~:/?#[]@!$&*+=%".contains(x);
    let (mut v, mut i) = (vec![], 0);
    while i < c.len() {
        if !part(c[i]) { i += 1; continue; }
        let s = i;
        while i < c.len() && part(c[i]) { i += 1; }
        let (mut s, mut e) = (s, i);
        while e > s && ".:?!#[]&/-".contains(c[e - 1]) && !(c[e - 1] == '/' && e - s > 9) { e -= 1; }
        while s < e && ".:?!#[]&/-".contains(c[s]) { s += 1; }
        let w: String = c[s..e].iter().collect();
        let low = w.to_lowercase();
        let host = |h: &str| { let h = h.split(['/', '?', '#']).next().unwrap_or(""); let p: Vec<&str> = h.split('.').collect(); p.len() > 1 && p.iter().all(|x| !x.is_empty()) && p.last().map(|x| x.len() > 1 && x.chars().all(|c| c.is_ascii_alphabetic())).unwrap_or(false) };
        if let Some(r) = low.strip_prefix("https://").or_else(|| low.strip_prefix("http://")) { if host(r) { v.push((s, e, w)); } }
        else if low.starts_with("www.") && host(&low[4..]) { v.push((s, e, format!("https://{}", w))); }
        else if let Some((a, b)) = w.split_once('@') { if !a.is_empty() && a.chars().all(|c| c.is_ascii_alphanumeric() || "._%+-".contains(c)) && b.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c)) && host(b) { v.push((s, e, format!("mailto:{}", w))); } }
    }
    v
}
fn wrap(n: &web_sys::Text, a: &Element) { if let Some(p) = n.parent_node() { let _ = p.insert_before(a, Some(n)); let _ = a.append_child(n); } }
/// 한 페이지(복제본 또는 인쇄 창의 페이지)에 심음
pub fn dress(sh: &Element, p: usize, m: &Marks) {
    for (lv, t) in m.heads.get(&p).into_iter().flatten().rev() {
        let h = create("div", "pdfh"); h.set_attribute("role", "heading").ok(); h.set_attribute("aria-level", &lv.to_string()).ok(); h.set_attribute("style", HEAD).ok(); h.set_text_content(Some(t));
        let _ = sh.insert_before(&h, sh.first_child().as_ref());
    }
    let on = m.links.get(&p).map(|v| v.as_slice()).unwrap_or(&[]);
    for (k, part, name, to) in on {
        let Some(b) = qa_in(sh, ".blk[data-k]").into_iter().find(|b| data(b, "k") == *k) else { continue };
        let href = format!("#pg{}", to);
        // 칸에 목차 줄이 하나뿐이면(카드 꼴) 칸 전체가 링크
        let spot = part.and_then(|j| if on.iter().filter(|x| x.0 == *k).count() == 1 { b.query_selector(":scope > .dat").ok().flatten() } else { b.query_selector(&format!(".part[data-j=\"{}\"]", j)).ok().flatten() });
        match spot {
            Some(x) => { let a = anchor(&href); a.set_attribute("style", "position:absolute;inset:0;z-index:9;display:block").ok(); a.set_text_content(Some("\u{a0}")); x.append_child(&a).ok(); }
            None => { let mut l = vec![]; texts(&b, &mut l); let n: String = name.trim().chars().take(8).collect(); if let Some(t) = l.iter().find(|t| !n.is_empty() && t.data().contains(&n)) { wrap(t, &anchor(&href)); } }
        }
    }
    let mut l = vec![];
    for b in qa_in(sh, ".blk:not(.gone) .tx, .blk:not(.gone) .ptx, .blk:not(.gone) td") { if b.query_selector(".tx, .ptx, td").ok().flatten().is_none() { texts(&b, &mut l); } }
    for t in l {
        let s = t.data();
        if !s.contains('@') && !s.contains("://") && !s.to_lowercase().contains("www.") { continue; }
        // 뒤에서부터 잘라 앞 번호가 밀리지 않게 (브라우저의 글자 번호는 UTF-16)
        for (a, b, href) in addrs(&s).into_iter().rev() {
            let u = |n: usize| s.chars().take(n).map(|c| c.len_utf16() as u32).sum::<u32>();
            if t.split_text(u(b)).is_err() { continue; }
            if let Ok(mid) = t.split_text(u(a)) { wrap(&mid, &anchor(&href)); }
        }
    }
}
#[cfg(test)]
mod t {
    use super::addrs;
    #[test]
    fn finds() {
        let f = |t: &str| addrs(t).into_iter().map(|x| x.2).collect::<Vec<_>>();
        assert_eq!(f("메일 a.b@c-d.co.kr, 웹 https://x.kr/ab?c=1. www.abc.com"), ["mailto:a.b@c-d.co.kr", "https://x.kr/ab?c=1", "https://www.abc.com"]);
        assert!(f("1:200 @ 3.5m · a@b · 12.5").is_empty());
    }
}
