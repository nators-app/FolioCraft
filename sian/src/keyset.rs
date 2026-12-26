//! 단축키를 내 손에 맞게 — 「단축키 모두 보기」의 「바꾸기」. 처음 값은 v9/PAS_메뉴표.txt, 바꾼 것만 이 PC 화면 설정에 남음
use super::*;
use pas_core::menutab::{self as mt, Key, Table};

const STORE: &str = "pas-keys";
/// 여러 자리가 함께 쓰는 글쇠라 바꾸지 않는 동작
const FIXED: [&str; 10] = ["file.save", "edit.undo", "edit.redo", "edit.again", "edit.cut", "edit.copy", "edit.paste", "edit.place", "edit.del", "v.log"];
thread_local! {
    /// 새 글쇠를 기다리는 동작
    static REC: RefCell<Option<String>> = const { RefCell::new(None) };
    /// 남이 쓰는 글쇠를 한 번 누른 것 (다시 누르면 가져옴)
    static TAKE: RefCell<String> = const { RefCell::new(String::new()) };
}
fn mine() -> Value { serde_json::from_str::<Value>(&view::get(STORE, "{}")).ok().filter(|v| v.is_object()).unwrap_or(json!({})) }
fn leak(s: &str) -> &'static str { Box::leak(s.to_string().into_boxed_str()) }
/// 표에 내 단축키를 얹음 (표에 없는 동작 · 못 쓰는 글쇠 · 겹치는 글쇠는 버림)
fn over(t: &mut Table, v: &Value) {
    for i in 0..t.acts.len() {
        let id = t.acts[i].id;
        let Some(l) = v[id].as_array().filter(|_| !FIXED.contains(&id)) else { continue };
        let typing = t.acts[i].keys.iter().any(|k| k.typing);
        t.acts[i].keys = l.iter().filter_map(|k| k.as_str()).filter(|k| bad(k).is_none()).map(|k| Key { k: leak(k), typing: typing || k.starts_with('F') }).collect();
    }
    let mut had: HashSet<&str> = HashSet::new();
    // 내가 바꾼 것이 먼저, 나머지는 겹치면 뺌
    for own in [true, false] { for a in t.acts.iter_mut().filter(|a| v[a.id].is_array() == own) { a.keys.retain(|k| had.insert(k.k)); } }
}
pub fn table() -> Table { let mut t = mt::parse(mt::TABLE); over(&mut t, &mine()); t }
/// 쓸 수 없는 글쇠면 그 까닭
fn bad(k: &str) -> Option<&'static str> {
    let last = k.rsplit('+').next().unwrap_or("");
    let last = if last.is_empty() { "+" } else { last };
    let fkey = last.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()).map(|n| (1..=12).contains(&n)).unwrap_or(false);
    if !fkey && !k.starts_with("Ctrl+") && !k.starts_with("Alt+") { return Some("글자를 적는 데 쓰는 글쇠입니다. Ctrl이나 Alt와 함께 누르거나 F1~F12를 쓰세요"); }
    if last.starts_with("Arrow") || matches!(last, "Tab" | "Enter" | "Escape" | "Home" | "End" | "PageUp" | "PageDown" | " " | "Process" | "Dead" | "ContextMenu") { return Some("칸과 페이지를 옮겨 다니는 데 쓰는 글쇠입니다"); }
    if matches!(k, "Ctrl+R" | "Ctrl+W" | "Ctrl+Shift+R" | "Ctrl+Shift+W" | "Ctrl+F4" | "Alt+F4" | "F5" | "Ctrl+F5" | "Shift+F5" | "F2" | "F3" | "Shift+F3" | "F6" | "Shift+F6" | "F10" | "Shift+F10" | "F12" | "Ctrl+Shift+I" | "Ctrl+N" | "Ctrl+T") { return Some("PAS나 윈도우가 이미 다른 데 쓰는 글쇠입니다"); }
    // Alt+글자는 메뉴, Alt+숫자는 탭
    if let Some(x) = k.strip_prefix("Alt+") { if x.chars().count() == 1 && x.chars().all(|c| c.is_ascii_digit() || "FEMICPVAH".contains(c)) { return Some("메뉴나 탭을 여는 글쇠입니다"); } }
    None
}
/// 표의 한 줄 끝에 붙는 단추
pub fn button(id: &str) -> String {
    if FIXED.contains(&id) { return String::new(); }
    let ch = mine()[id].is_array();
    format!(r#"<button type="button" class="kset{}" data-ks="{}" title="{}">{}</button>{}"#, if ch { " my" } else { "" }, esc(id), "누른 뒤 새 글쇠를 누르세요", "바꾸기", if ch { format!(r#"<button type="button" class="kset" data-ks0="{}" title="이 단축키만 처음대로">처음대로</button>"#, esc(id)) } else { String::new() })
}
pub fn all_button() -> String { if mine().as_object().map(|o| o.is_empty()).unwrap_or(true) { String::new() } else { r#"<button type="button" class="sm" data-ks0="*">단축키 모두 처음대로</button>"#.into() } }
/// 내가 바꾼 단축키의 수
pub fn changed() -> usize { mine().as_object().map(|o| o.len()).unwrap_or(0) }
pub fn reset_all() { stop(); store(&json!({})); toast("단축키를 모두 처음대로 돌렸습니다"); }
fn store(v: &Value) { view::put(STORE, &v.to_string()); acts::reload(); setwin::again("keys"); }
/// 표를 다시 그리되 찾던 말 · 굴린 자리 · 초점은 그대로
fn redraw(id: &str) {
    let find = q("#howK").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value()).unwrap_or_default();
    let top = q("#howDlg .howb").map(|e| e.scroll_top()).unwrap_or(0);
    howto::keys();
    if let Some(i) = q("#howK").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) { i.set_value(&find); keys::filter(); }
    if let Some(b) = q("#howDlg .howb") { b.set_scroll_top(top); }
    if let Some(b) = q(&format!("#howDlg [data-ks=\"{}\"]", id)) { let o = web_sys::FocusOptions::new(); o.set_prevent_scroll(true); let _ = he(&b).focus_with_options(&o); }
}
fn stop() { REC.with(|r| *r.borrow_mut() = None); TAKE.with(|t| t.borrow_mut().clear()); for b in qa("#howDlg .kset.rec") { cls(&b, "rec", false); b.set_text_content(Some("바꾸기")); } }
/// 새 글쇠를 받는 중이면 true
pub fn on_key(e: &KeyboardEvent) -> bool {
    let Some(id) = REC.with(|r| r.borrow().clone()) else { return false };
    if q("#howDlg.on").is_none() { stop(); return false; }
    e.prevent_default(); e.stop_immediate_propagation();
    if e.repeat() || matches!(e.key().as_str(), "Shift" | "Control" | "Alt" | "Meta") { return true; }
    if e.key() == "Escape" { stop(); return true; }
    let k = acts::key_name(e);
    if let Some(w) = bad(&k) { toast(&format!("{} — {}", k, w)); return true; }
    let t = acts::table();
    let who = t.by_key(&k).map(|(a, _)| (a.id, a.label()));
    let mut v = mine();
    if let Some((o, n)) = who.filter(|w| w.0 != id) {
        if FIXED.contains(&o) { toast(&format!("{}은(는) 「{}」에 쓰는 글쇠라 바꿀 수 없습니다", k, n)); return true; }
        if TAKE.with(|t| *t.borrow() != k) { TAKE.with(|t| *t.borrow_mut() = k.clone()); toast(&format!("{}은(는) 「{}」에 쓰고 있습니다. 한 번 더 누르면 이쪽으로 가져옵니다", k, n)); return true; }
        v[o] = json!(t.act(o).map(|a| a.keys.iter().map(|x| x.k).filter(|x| *x != k).collect::<Vec<_>>()).unwrap_or_default());
    }
    v[&id] = json!([k]);
    stop(); store(&v); redraw(&id);
    toast(&format!("이제 {} = 「{}」", k, t.act(&id).map(|a| a.label()).unwrap_or("")));
    true
}
pub fn wire() {
    hub::cap::<MouseEvent>("click", |e| {
        let t = e.target();
        if let Some(b) = closest(&t, "#howDlg [data-ks]") {
            let id = data(&b, "ks"); let same = REC.with(|r| r.borrow().as_deref() == Some(id.as_str()));
            stop(); if same { return; }
            REC.with(|r| *r.borrow_mut() = Some(id)); cls(&b, "rec", true); b.set_text_content(Some("새 글쇠를 누르세요 (Esc 그만)")); let _ = he(&b).focus();
        } else if let Some(b) = closest(&t, "#howDlg [data-ks0]") {
            let id = data(&b, "ks0"); stop();
            let mut v = mine();
            if id == "*" { v = json!({}); } else if let Some(o) = v.as_object_mut() { o.shift_remove(&id); }
            store(&v); redraw(&id); toast("처음 단축키로 돌렸습니다");
        } else if REC.with(|r| r.borrow().is_some()) { stop(); }
    });
    // 다른 창에서 바꾼 것도 바로
    listen::<web_sys::StorageEvent>(win().as_ref(), "storage", None, |e| if e.key().as_deref() == Some(STORE) { acts::reload(); });
}
#[cfg(test)]
mod t {
    use super::*;
    #[test] fn mine_first() {
        let mut t = mt::parse(mt::TABLE);
        over(&mut t, &json!({"pg.go": ["Ctrl+L"], "v.view": ["Q", "Alt+F", "F8"], "file.save": ["F8"]}));
        assert_eq!(t.by_key("Ctrl+L").map(|x| x.0.id), Some("pg.go")); assert!(t.by_key("Ctrl+J").is_none());
        assert_eq!(t.by_key("F8").map(|x| x.0.id), Some("v.view")); assert_eq!(t.by_key("Ctrl+S").map(|x| x.0.id), Some("file.save")); assert!(t.act("lk.3").unwrap().keys.is_empty());
    }
    #[test] fn cannot() { for k in ["A", "Shift+A", "Ctrl+Tab", "Alt+1", "Alt+P", "F5", "Enter"] { assert!(bad(k).is_some(), "{}", k); } for k in ["Ctrl+Shift+K", "F8", "Alt+L", "Ctrl++"] { assert!(bad(k).is_none(), "{}", k); } }
}
