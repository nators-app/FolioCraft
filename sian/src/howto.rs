//! v2.6.21 도움말 창 — 사용법(v9/사용법.md) · 단축키 모두 보기(메뉴표에서 저절로) · PAS 정보
use super::*;

const DOC: &str = include_str!("../../v9/사용법.md");
/// 처음 쓰는 사람을 위한 쉬운 글 (사용법보다 위에 보임)
const EASY: &str = include_str!("../../v9/도움말.md");

/// 글 안의 `코드` · **굵게**
fn inline(s: &str) -> String {
    let mut out = String::new();
    for (i, p) in esc(s).split('`').enumerate() {
        if i % 2 == 1 { out += &format!("<code>{}</code>", p); continue; }
        for (j, b) in p.split("**").enumerate() { if j % 2 == 1 { out += &format!("<b>{}</b>", b); } else { out += b; } }
    }
    out
}
/// 사용법 글 → (제목, 속 HTML) 장마다
fn chapters(t: &str) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = vec![("처음에".into(), String::new())];
    let (mut code, mut tbl, mut li) = (false, false, false);
    for l in t.trim_start_matches('\u{feff}').lines() {
        let s = l.trim();
        let Some(last) = v.last_mut() else { break };
        let h = &mut last.1;
        if s.starts_with("```") { if li { *h += "</ul>"; li = false; } *h += if code { "</pre>" } else { "<pre>" }; code = !code; continue; }
        if code { *h += &esc(l); *h += "\n"; continue; }
        if tbl && !s.starts_with('|') { *h += "</table>"; tbl = false; }
        let item = s.strip_prefix("- ").or_else(|| s.split_once(". ").filter(|(n, _)| !n.is_empty() && n.len() < 3 && n.chars().all(|c| c.is_ascii_digit())).map(|x| x.1));
        if li && item.is_none() && !(l.starts_with("  ") && !s.is_empty()) { *h += "</ul>"; li = false; }
        if let Some(x) = s.strip_prefix("## ") { v.push((x.to_string(), String::new())); continue; }
        // 「찾기:」 줄은 보이지 않고 찾을 때만 걸림 (같은 뜻의 다른 낱말)
        if let Some(x) = s.strip_prefix("찾기:") { *h += &format!("<span hidden>{}</span>", esc(x)); continue; }
        if s.starts_with("# ") || s.is_empty() || s == "---" { continue; }
        if let Some(x) = s.strip_prefix("### ") { *h += &format!("<h4>{}</h4>", inline(x)); }
        else if let Some(x) = item { if !li { *h += "<ul>"; li = true; } *h += &format!("<li{}>{}</li>", if l.starts_with("  ") { r#" class="in""# } else { "" }, inline(x)); }
        else if s.starts_with('|') {
            if s.chars().all(|c| "|-: ".contains(c)) { continue; }
            if !tbl { *h += "<table>"; tbl = true; }
            *h += &format!("<tr>{}</tr>", s.trim_matches('|').split('|').map(|c| format!("<td>{}</td>", inline(c.trim()))).collect::<String>());
        }
        else { *h += &format!("<p>{}</p>", inline(s.trim_start_matches("> "))); }
    }
    if let Some(l) = v.last_mut() { if li { l.1 += "</ul>"; } if tbl { l.1 += "</table>"; } if code { l.1 += "</pre>"; } }
    v.retain(|c| !c.1.is_empty());
    v
}
fn dlg() -> Option<Element> {
    if let Some(d) = q("#howDlg") { return Some(d); }
    let d = create("div", "bld"); d.set_id("howDlg");
    doc().body()?.append_child(&d).ok()?;
    listen::<MouseEvent>(&d, "click", None, |e| {
        let t = e.target();
        if closest(&t, ".bclose").is_some() || closest(&t, ".bwin").is_none() { hide(); return; }
        if let Some(b) = closest(&t, "[data-how]") { if let Some(s) = q(&format!("#how{}", data(&b, "how"))) { s.set_attribute("open", "").ok(); s.scroll_into_view(); } }
    });
    listen::<KeyboardEvent>(&d, "keydown", None, |e| { if e.key() == "Escape" { e.stop_propagation(); hide(); } });
    listen::<web_sys::Event>(&d, "input", None, |_| filter());
    // 창 밖에 포커스가 있을 때의 Esc
    hub::cap::<KeyboardEvent>("keydown", |e| { if e.key() == "Escape" && q("#howDlg.on").is_some() { e.prevent_default(); e.stop_immediate_propagation(); hide(); } });
    Some(d)
}
fn hide() { if let Some(d) = q("#howDlg") { cls(&d, "on", false); } if let Some(e) = doc().active_element() { let _ = he(&e).blur(); } cline::focus(); }
fn show(title: &str, extra: &str, body: &str) {
    let Some(d) = dlg() else { return };
    d.set_inner_html(&format!(r#"<div class="bwin howw" role="dialog" aria-label="{}"><div class="bh"><b>{}</b>{}<span class="sp"></span><button class="bclose" type="button">닫기</button></div><div class="howb">{}</div></div>"#, title, title, extra, body));
    cls(&d, "on", true);
    if let Some(i) = d.query_selector("input, .bclose").ok().flatten() { let _ = he(&i).focus(); }
}
pub fn open() {
    let mut v = chapters(EASY);
    let easy = v.len();
    v.extend(chapters(DOC));
    sheets("도움말", &v, easy);
}
/// 버전마다 무엇이 바뀌었는지 (사용법의 버전 장을 새 것부터)
pub fn versions() {
    let v: Vec<_> = chapters(DOC).into_iter().filter(|c| c.0.contains("v2.")).rev().collect();
    sheets("지난 버전 내용", &v, 0);
}
/// 장 목록 · 찾기가 있는 창. easy = 앞쪽 몇 장이 쉬운 글인지 (뒤는 「자세한 사용법」)
fn sheets(title: &str, v: &[(String, String)], easy: usize) {
    let rest = |i: usize, tag: &str| if easy > 0 && i == easy { format!("<{tag}>자세한 사용법</{tag}>") } else { String::new() };
    let nav: String = v.iter().enumerate().map(|(i, c)| format!(r#"{}<button type="button" data-how="{}">{}</button>"#, rest(i, "h4"), i, esc(&c.0))).collect();
    let body: String = v.iter().enumerate().map(|(i, c)| format!(r#"{}<details id="how{}"{}><summary>{}</summary>{}</details>"#, rest(i, "h4"), i, if i == 0 { " open" } else { "" }, inline(&c.0), c.1)).collect();
    show(title, r#"<input id="howF" type="search" placeholder="찾을 말" autocomplete="off" aria-label="도움말에서 찾기"><span class="mut" id="howN"></span>"#, &format!(r#"<nav class="hown">{}</nav><div class="howt">{}</div>"#, nav, body));
}
/// 찾는 말이 든 장만 펴서 보임
fn filter() {
    let Some(t) = q("#howF").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value().trim().to_lowercase()) else { return };
    let mut n = 0;
    for (i, d) in qa("#howDlg .howt > details").iter().enumerate() {
        let hit = t.is_empty() || d.text_content().unwrap_or_default().to_lowercase().contains(&t);
        if hit { n += 1; }
        cls(d, "no", !hit); if let Some(b) = q(&format!("#howDlg [data-how=\"{}\"]", i)) { cls(&b, "no", !hit); }
        if (hit && !t.is_empty()) || (t.is_empty() && i == 0) { d.set_attribute("open", "").ok(); } else { d.remove_attribute("open").ok(); }
        // 맞는 줄을 눈에 띄게
        for l in qa_in(d, "li, p, td, h4") { cls(&l, "hit", !t.is_empty() && l.text_content().unwrap_or_default().to_lowercase().contains(&t)); }
    }
    if let Some(c) = q("#howN") { c.set_text_content(Some(&if t.is_empty() { String::new() } else if n == 0 { "찾는 말이 없습니다".into() } else { format!("{}곳", n) })); }
    if let Some(h) = q("#howDlg .howt .hit") { h.scroll_into_view(); }
}
pub fn keys() { show("단축키 모두 보기", &format!(r#"<input id="howK" type="search" placeholder="하는 일이나 글쇠 (예: 저장 · Ctrl D)" autocomplete="off" aria-label="단축키 찾기"><span class="mut" id="howN"></span>{}"#, keyset::all_button()), &keys::table_html()); }
pub fn about() {
    let g = |s: &str| q(s).and_then(|e| e.text_content()).map(|t| t.trim().to_string()).unwrap_or_default();
    let dir = g("#expDir"); let dir = dir.trim_start_matches(['·', '→', ' ']).to_string();
    let rows: String = [("버전", g("header.top .ver")), ("지금 문서", g("#docNm")), ("바탕 배치표", g("#baseNm b")), ("저장 폴더", dir)].iter().filter(|r| !r.1.is_empty()).map(|r| format!("<tr><td>{}</td><td>{}</td></tr>", r.0, esc(&r.1))).collect();
    show("PAS 정보", "", &format!("<table>{}</table>", rows));
}
#[cfg(test)]
mod t {
    use super::*;
    #[test] fn reads_doc() {
        let v = chapters(DOC);
        assert!(v.len() > 20 && v.iter().all(|c| !c.0.is_empty()));
        let e = chapters(EASY);
        assert!(e.len() >= 10);
        for c in v.iter().chain(&e) { for t in ["ul", "table", "pre"] { assert_eq!(c.1.matches(&format!("<{}>", t)).count(), c.1.matches(&format!("</{}>", t)).count(), "{} {}", c.0, t); } }
        assert_eq!(inline("가 `a<b` **나**"), "가 <code>a&lt;b</code> <b>나</b>");
    }
}
