//! v2.6.21 도움말 창 — 사용법(v9/사용법.md) · 단축키 모두 보기(메뉴표에서 저절로) · PAS 정보
use super::*;
use pas_core::menutab::Item;

const DOC: &str = include_str!("../../v9/사용법.md");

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
    let v = chapters(DOC);
    let nav: String = v.iter().enumerate().map(|(i, c)| format!(r#"<button type="button" data-how="{}">{}</button>"#, i, esc(&c.0))).collect();
    let body: String = v.iter().enumerate().map(|(i, c)| format!(r#"<details id="how{}"{}><summary>{}</summary>{}</details>"#, i, if i == 0 { " open" } else { "" }, inline(&c.0), c.1)).collect();
    show("사용법", r#"<input id="howF" type="search" placeholder="찾을 말" autocomplete="off" aria-label="사용법에서 찾기"><span class="mut" id="howN"></span>"#, &format!(r#"<nav class="hown">{}</nav><div class="howt">{}</div>"#, nav, body));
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
pub fn keys() {
    let (t, no) = (acts::table(), acts::missing());
    fn walk(v: &[Item], out: &mut Vec<&'static str>) { for i in v { match i { Item::Act(a) => out.push(a), Item::Sub(_, x) => walk(x, out), _ => {} } } }
    let mut h = String::new();
    for m in &t.menus {
        let mut ids = vec![]; walk(&m.items, &mut ids);
        let rows: String = ids.iter().filter(|i| !no.contains(i)).filter_map(|i| t.act(i)).filter(|a| !a.keys.is_empty()).map(|a| format!("<div><span>{}</span>{}</div>", esc(a.label()), a.keys.iter().map(|k| format!("<kbd>{}</kbd>", esc(k.k))).collect::<String>())).collect();
        if !rows.is_empty() { h += &format!(r#"<h4>{}</h4><div class="howk">{}</div>"#, esc(m.name), rows); }
    }
    let row = |a: &str, k: &str| format!("<div><span>{}</span><kbd>{}</kbd></div>", a, k);
    h += &format!(r#"<h4>메뉴 · 화면</h4><div class="howk">{}{}{}{}{}</div>"#, row("메뉴 이름으로", "Alt"), row("파일 메뉴 (괄호 안 글자)", "Alt+F"), row("칸 옮기기 · 크기", "화살표 · Shift+화살표"), row("화면 움직이기", "스페이스바+끌기"), row("그만 · 고르기 풀기", "Esc"));
    show("단축키 모두 보기", "", &h);
}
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
        for c in &v { for t in ["ul", "table", "pre"] { assert_eq!(c.1.matches(&format!("<{}>", t)).count(), c.1.matches(&format!("</{}>", t)).count(), "{} {}", c.0, t); } }
        assert_eq!(inline("가 `a<b` **나**"), "가 <code>a&lt;b</code> <b>나</b>");
    }
}
