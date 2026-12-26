//! v2.6.20 브라우저 보관 자리 — 본체를 다시 켜도, 창을 둘 열어도 저장하지 않은 작업이 지워지지 않게
//! 화면을 새로 만들면 보관 이름이 달라짐 → 바탕 지문이 같은 자리를 찾아 이어 씀 (고르기는 keep.js)
use super::*;
use super::words as w;
use std::cell::Cell;

thread_local! {
    /// 고른 까닭 · 남은 다른 문서 작업 (보관 이름, 문서 이름, 때)
    static HOW: RefCell<(String, Option<(String, String, f64)>)> = const { RefCell::new((String::new(), None)) };
    /// 저장하지 않은 것이 있나 (칸, 통합정보)
    static PEND: Cell<bool> = const { Cell::new(false) };
    static SET: Cell<bool> = const { Cell::new(false) };
    /// 다 켜졌나 (켜면서 채우는 통합정보 기본값은 고친 것이 아님)
    static READY: Cell<bool> = const { Cell::new(false) };
    /// 떠나며 방금 답한 문서가 있으면 그 때 (이번 한 번만 다시 묻지 않음)
    static DONE: Cell<f64> = const { Cell::new(0.0) };
    static KEY: RefCell<String> = const { RefCell::new(String::new()) };
}
fn ls() -> Option<web_sys::Storage> { win().local_storage().ok().flatten() }
fn key() -> String { KEY.with(|k| k.borrow().clone()) }
fn meta(key: &str) -> Value { ls().and_then(|s| s.get_item(&format!("{}:지문", key)).ok().flatten()).and_then(|t| serde_json::from_str(&t).ok()).filter(Value::is_object).unwrap_or(json!({})) }
fn put_meta(key: &str, m: &Value) { if let Some(s) = ls() { let _ = s.set_item(&format!("{}:지문", key), &m.to_string()); } }
fn set_drop(key: &str) { let mut m = meta(key); m["d"] = json!(1); put_meta(key, &m); }

/// 이번에 쓸 보관 이름
pub async fn pick(key: &str, base: &str, name: &str) -> String {
    let Some(f) = jsx::func("keep", "K,B,N,PR", include_str!("keep.js")) else { return key.to_string() };
    let a = Array::of4(&key.into(), &base.into(), &name.into(), &vq::print_win().into());
    let r = match f.apply(&JsValue::NULL, &a).and_then(|p| p.dyn_into::<Promise>()) { Ok(p) => JsFuture::from(p).await.unwrap_or(JsValue::NULL), Err(_) => JsValue::NULL };
    let g = |o: &JsValue, k: &str| Reflect::get(o, &k.into()).ok();
    let s = |o: &JsValue, k: &str| g(o, k).and_then(|v| v.as_string()).unwrap_or_default();
    let left = g(&r, "left").filter(|v| v.is_object()).map(|l| (s(&l, "key"), s(&l, "n"), g(&l, "t").and_then(|v| v.as_f64()).unwrap_or(0.0)));
    HOW.with(|h| *h.borrow_mut() = (s(&r, "how"), left));
    DONE.with(|d| d.set(g(&r, "done").and_then(|v| v.as_f64()).unwrap_or(0.0)));
    let k = Some(s(&r, "key")).filter(|k| !k.is_empty()).unwrap_or(key.to_string());
    SET.with(|x| x.set(meta(&k)["s"] == 1));
    KEY.with(|x| *x.borrow_mut() = k.clone());
    k
}
pub fn ready() { READY.with(|r| r.set(true)); }
/// 다시 만든 화면에서 앞의 보관을 그대로 이어 쓰는가
pub fn went_on() -> bool { HOW.with(|h| h.borrow().0 == "이어") }
/// 마지막 보관이 자리가 모자라 담기지 못했나
pub fn missed() -> bool { ls().and_then(|s| s.get_item(&format!("{}:못담음", key())).ok().flatten()).is_some() }
/// 본문 보관. 자리가 모자라면 작업 기록의 보관부터 비우고 한 번 더
pub fn put(key: &str, body: &str) -> bool {
    let Some(s) = ls() else { return true };
    if s.set_item(key, body).is_ok() { return true; }
    let _ = s.remove_item(&format!("{}:기록", key));
    s.set_item(key, body).is_ok()
}
pub fn pend(p: bool) { PEND.with(|x| x.set(p)); }
/// 본문을 보관한 뒤: 때와 저장 안 함 표시
pub fn mark(key: &str, ok: bool) {
    if vq::print_win() { return; }
    let k = format!("{}:못담음", key);
    if let Some(s) = ls() { let _ = if ok { s.remove_item(&k) } else { s.set_item(&k, "1") }; }
    if !ok { return; }
    let set = SET.with(|x| x.get());
    let mut m = meta(key);
    m["t"] = json!(now_ms());
    m["u"] = json!((PEND.with(|x| x.get()) || set) as u8);
    m["s"] = json!(set as u8);
    put_meta(key, &m);
}
/// 통합정보를 고침 (칸은 그대로여도 저장하지 않은 작업)
pub fn set_edited() {
    if !READY.with(|r| r.get()) || SET.with(|x| x.replace(true)) { return; }
    mark(&key(), !missed());
}
/// 파일로 저장한 것이 확인됨
pub fn saved(key: &str) { SET.with(|x| x.set(false)); mark(key, !missed()); }

fn bar(id: &str, text: &str, btns: &[(&str, &str)], mut f: impl FnMut(&str) + 'static) {
    let Some(body) = doc().body() else { return };
    let b = create("div", "keepbar");
    b.set_id(id);
    let t = create("span", "");
    t.set_text_content(Some(text));
    b.append_child(&t).ok();
    for (i, (k, l)) in btns.iter().enumerate() {
        let x = create("button", if i == 0 { "on" } else { "" });
        x.set_attribute("data-r", k).ok();
        x.set_text_content(Some(l));
        b.append_child(&x).ok();
    }
    css(&b, "bottom", &format!("{}px", 96 + 78 * qa(".keepbar").len()));
    body.append_child(&b).ok();
    listen::<MouseEvent>(&b.clone(), "click", None, move |e| { let Some(x) = closest(&e.target(), "[data-r]") else { return }; b.remove(); f(&data(&x, "r")); });
}
/// 켜진 뒤 알림. 자동 저장 때(auto)보다 새 작업이 남아 있으면 그것을 묻고 true (자동 저장 물음 대신)
pub fn tell(auto: f64) -> bool {
    let (how, left) = HOW.with(|h| h.borrow().clone());
    if how == "이어" && (SET.with(|x| x.get()) || with(|a| a.unexported()).unwrap_or(false)) {
        bar("keepGo", w::KEEP_ON, &[("ok", w::KEEP_OK), ("new", w::RESUME_NO)], |r| if r == "new" { spawn_local(start_saved()) });
    }
    if how.starts_with("둘째") { bar("keepTwo", if how == "둘째" { w::KEEP_TWO } else { w::KEEP_TWO0 }, &[("ok", w::KEEP_OK)], |_| {}); }
    let Some((k, name, t)) = left.filter(|l| pg::server() && pas_core::docname::is_json(&l.1) && l.2 + 2000.0 >= auto) else {
        // 방금 답하며 남긴 자동 저장이면 「이어서 하기」로도 다시 묻지 않음
        let done = DONE.with(|d| d.get());
        return done > 0.0 && auto <= done + 2000.0;
    };
    let d = js_sys::Date::new(&JsValue::from_f64(t));
    let text = w::keep_left(pas_core::docname::stem(&name), d.get_month() + 1, d.get_date(), d.get_hours(), d.get_minutes());
    bar("keepLeft", &text, &[("open", w::KEEP_OPEN), ("later", w::KEEP_LATER), ("drop", w::KEEP_DROP)], move |r| match r {
        "open" => { let n = name.clone(); spawn_local(pg::open_base(n, None)); }
        "drop" => { set_drop(&k); toast(w::KEEP_DROPPED); }
        _ => {}
    });
    true
}
/// 떠나는 문서를 어떻게 할지 답했고 자동 저장이 폴더에까지 남은 것을 확인한 때에만 부름: 다음 화면에서 한 번 묻지 않음
pub fn answered() { if let Ok(Some(s)) = win().session_storage() { let _ = s.set_item("pas-asked", &json!({"k": key(), "t": now_ms()}).to_string()); } }
/// 저장한 문서로 다시 시작 — 지금 작업은 먼저 자동 저장에 남김
async fn start_saved() {
    if ved::first() { return; }
    if save::auto_save(true).await.is_none() { toast(w::KEEP_NOAUTO); return; }
    let y = save::auto_why();
    if !y.is_empty() { pg::say_new(&w::only_here_short(&y)); }
    leave_saved();
}
/// 자동 저장에 남긴 뒤에만 부름: 이 작업의 보관은 버리고, 다시 켜질 때 저장한 문서 그대로 나오게
pub fn leave_saved() {
    set_drop(&key());
    resume::skip_now();
    if let Ok(Some(s)) = win().session_storage() { let _ = s.set_item("pas-fresh", "1"); }
    Reflect::set(&win(), &"__pasLeave".into(), &true.into()).ok();
    let _ = win().location().reload();
}
