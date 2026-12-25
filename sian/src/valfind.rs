//! v2.6.21 값 찾기 (Ctrl+K) — 「여백 4」처럼 이름과 숫자를 적으면 바로 바꾸고, 숫자가 없으면 그 자리로 감
use super::*;
use super::wdock as w;
use std::cell::Cell;
thread_local! { static AT: Cell<usize> = const { Cell::new(0) }; }

/// 적은 글 → (찾을 말, 숫자 부분)
fn split(t: &str) -> (String, String) {
    let t = t.trim();
    match t.rsplit_once(' ') { Some((a, b)) if b.starts_with(|c: char| c.is_ascii_digit() || "+-*/.".contains(c)) => (a.trim().into(), b.into()), _ => (t.into(), String::new()) }
}
/// 맞는 정도: 이름이 그 말로 시작 3 · 이름에 있음 2 · 다른 말에 있음 1
fn score(d: &vals::Fd, s: &str) -> usize {
    let n = d.name.replace(' ', "");
    let ws: Vec<&str> = s.split_whitespace().collect();
    if ws.is_empty() { return 1; }
    let all = s.replace(' ', "");
    if n.starts_with(&all) { return 4; }
    if n.contains(&all) { return 3; }
    let hay = format!("{} {} {}", d.name, d.words, d.sec);
    if ws.iter().all(|x| n.contains(x)) { 2 } else if ws.iter().all(|x| hay.contains(x)) { 1 } else { 0 }
}
fn hits(t: &str) -> Vec<&'static vals::Fd> {
    let (s, _) = split(t);
    let mut v: Vec<(usize, &'static vals::Fd)> = with(|a| { let k = a.sel.clone().unwrap_or_default(); vals::FIELDS.iter().filter(|d| vals::get(a, &k, d.id).is_some() || vals::of_shown(d)).map(|d| (score(d, &s), d)).filter(|x| x.0 > 0).collect() }).unwrap_or_default();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().map(|x| x.1).take(8).collect()
}
fn val() -> String { q("#dkFind input").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value()).unwrap_or_default() }
fn draw() {
    let Some(l) = q("#dkFind .ls") else { return };
    let t = val();
    let (_, n) = split(&t);
    let v = hits(&t);
    if v.is_empty() { l.set_inner_html(&format!("<p>{}</p>", w::FIND_NONE)); return; }
    let at = AT.with(|a| { a.set(a.get().min(v.len() - 1)); a.get() });
    let h = with(|a| v.iter().enumerate().map(|(i, d)| {
        let now = vals::common(a, d.id).map(|x| format!("{}{}", x, d.unit)).unwrap_or(w::V_MIX.into());
        format!(r#"<div class="r{}" data-i="{}" role="option" aria-selected="{}"><span>{}</span><small>{}</small><em>{}{}</em></div>"#, if i == at { " on" } else { "" }, i, i == at, d.name, d.sec, now, if n.is_empty() { String::new() } else { format!(" → {}", esc(&n)) })
    }).collect::<String>()).unwrap_or_default();
    l.set_inner_html(&h);
}
fn close() { if let Some(f) = q("#dkFind") { f.remove(); cline::focus(); } }
fn go(i: usize) {
    let t = val();
    let (_, n) = split(&t);
    let Some(d) = hits(&t).get(i).copied() else { return };
    if !n.is_empty() {
        let cur = with(|a| vals::common(a, d.id)).flatten().unwrap_or(0.0);
        let Some(how) = vals::parse(&n, cur) else { toast(w::V_BAD); return };
        if let vals::How::To(Some(v)) = how { if v < d.lo || v > d.hi { toast(&w::num_lim(Some(d.lo), Some(d.hi))); } }
        if with(|a| vals::apply(a, d, how, false)).unwrap_or(0) > 0 { with(|a| edit::update_ftb(a)); }
        close(); return;
    }
    close();
    edit::side_tab("sel"); dock::open_sec(d.sec);
    if let Some(e) = d.attr.split_once('=').and_then(|(a, v)| q(&format!("#kanProp [{}=\"{}\"]", a, v))) {
        if let Some(x) = e.closest("#kanProp details").ok().flatten() { x.set_attribute("open", "").ok(); }
        let o = web_sys::ScrollIntoViewOptions::new(); o.set_block(web_sys::ScrollLogicalPosition::Center); e.scroll_into_view_with_scroll_into_view_options(&o);
        let _ = he(&e).focus(); if let Ok(i) = e.dyn_into::<HtmlInputElement>() { i.select(); }
    }
}
pub fn open() {
    if q("#dkFind").is_some() { close(); return; }
    if with(|a| a.sel.as_ref().map(|k| a.live(k)).unwrap_or(false) && a.mode != Mode::View) != Some(true) { toast(w::FIND_PICK); return; }
    let f = create("div", ""); f.set_id("dkFind"); f.set_attribute("role", "dialog").ok(); f.set_attribute("aria-label", w::FIND).ok();
    f.set_inner_html(&format!(r#"<input placeholder="{}" aria-label="{}" autocomplete="off" spellcheck="false"><div class="ls" role="listbox"></div><p class="ft">{}</p>"#, w::FIND_PH, w::FIND, w::FIND_FOOT));
    if let Some(b) = doc().body() { b.append_child(&f).ok(); }
    let (vw, _) = view::size();
    let r = q("#side").map(|s| s.get_bounding_client_rect()).filter(|r| r.width() > 0.0);
    let (x, y) = r.map(|r| (r.right() - 372.0, r.top() + 40.0)).unwrap_or((vw / 2.0 - 180.0, 160.0));
    css(&f, "left", &format!("{}px", x.min(vw - 372.0).max(8.0))); css(&f, "top", &format!("{}px", y));
    AT.with(|a| a.set(0));
    draw();
    if let Some(i) = q("#dkFind input") {
        let _ = he(&i).focus();
        listen::<web_sys::Event>(&i, "input", None, |_| { AT.with(|a| a.set(0)); draw(); });
        listen::<KeyboardEvent>(&i, "keydown", None, |e| {
            e.stop_propagation();
            if e.is_composing() { return; }
            match e.key().as_str() {
                "Enter" => { e.prevent_default(); go(AT.with(|a| a.get())); }
                "Escape" => { e.prevent_default(); close(); }
                "ArrowDown" => { e.prevent_default(); AT.with(|a| a.set(a.get() + 1)); draw(); }
                "ArrowUp" => { e.prevent_default(); AT.with(|a| a.set(a.get().saturating_sub(1))); draw(); }
                _ => {}
            }
        });
    }
    listen::<PointerEvent>(&f, "pointerdown", None, |e| { e.stop_propagation(); if let Some(r) = closest(&e.target(), ".r") { e.prevent_default(); go(data(&r, "i").parse().unwrap_or(0)); } });
}
pub fn wire() {
    hub::cap::<KeyboardEvent>("keydown", |e| {
        if !(e.ctrl_key() || e.meta_key()) || e.shift_key() || e.alt_key() || e.code() != "KeyK" { return; }
        if closest(&e.target(), "[contenteditable=\"true\"]").is_some() { return; }
        e.prevent_default(); e.stop_propagation(); if !e.repeat() { open(); }
    });
    hub::cap::<PointerEvent>("pointerdown", |e| if q("#dkFind").is_some() && closest(&e.target(), "#dkFind").is_none() { close(); });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn words() {
        assert_eq!(split("여백 4"), ("여백".into(), "4".into())); assert_eq!(split("띠 높이 +=2"), ("띠 높이".into(), "+=2".into())); assert_eq!(split("띠 높이"), ("띠 높이".into(), String::new()));
        let best = |s: &str| { let mut v: Vec<_> = vals::FIELDS.iter().map(|d| (score(d, s), d.id)).filter(|x| x.0 > 0).collect(); v.sort_by(|a, b| b.0.cmp(&a.0)); v.first().map(|x| x.1) };
        assert_eq!(best("여백"), Some("pd")); assert_eq!(best("띠 높이"), Some("subh")); assert_eq!(best("폭"), Some("mkw")); assert_eq!(best("너비"), Some("w")); assert_eq!(best("없는말"), None);
    }
}
