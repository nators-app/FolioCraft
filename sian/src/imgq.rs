//! 그림을 셋씩만 받음 — 보이는 것부터. 브라우저는 본체와 줄을 여섯만 이으므로, 처음 자르는 그림이 다 차지하면 저장이 몇 초씩 기다림
//! 기다리는 그림은 src 대신 data-iq 에 주소를 적어 둠. 한 번 받은 그림은 바로 src (다시 그려도 깜빡이지 않게)
//! 인쇄 · 내보내기 · 검사는 lazy::all / some 이 flush 로 모두 풀어 줌
use super::*;
use std::cell::Cell;

/// 한꺼번에 받는 수 (여섯 = 그림 셋 + 이 화면이 켜져 있다는 줄 하나 + 저장 · 설정이 바로 나갈 둘)
const MANY: usize = 3;
/// 이만큼 답이 없으면 받는 중으로 세지 않음 (하나가 막혀도 나머지는 이어 받음)
const STUCK: f64 = 30_000.0;
const WAIT: &str = "data-iq";
thread_local! {
    /// 받아 본 주소
    static SEEN: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    /// 받는 중 (그림, 시작한 때)
    static FLY: RefCell<Vec<(HtmlImageElement, f64)>> = const { RefCell::new(Vec::new()) };
    static SOON: Cell<bool> = const { Cell::new(false) };
    static DONE: RefCell<Option<js_sys::Function>> = const { RefCell::new(None) };
}
/// 아직 자르지 않아 오래 걸리는 그림의 주소만 (본체가 끝에 「?w」를 붙여 둠, src/lite.rs SLOW). 이미 잘라 둔 그림은 전처럼 바로 받음
fn key(url: &str) -> Option<&str> { if url.ends_with("?w") { url.find("/img/").map(|i| &url[i..]) } else { None } }
fn direct(url: &str) -> bool {
    let Some(k) = key(url) else { return true };
    SEEN.with(|s| s.borrow().contains(k)) || !pg::server() || lazy::is_all() || doc().body().map(|b| has(&b, "xp") || has(&b, "prt")).unwrap_or(true)
}
/// 그림 태그에 넣을 글: 바로 받을 것은 src, 아니면 차례를 기다림
pub fn attr(url: &str) -> String { if direct(url) { format!("src=\"{}\"", url) } else { kick(); format!("{}=\"{}\"", WAIT, url) } }
pub fn put(im: &Element, url: &str) {
    if direct(url) { im.remove_attribute(WAIT).ok(); im.set_attribute("src", url).ok(); return; }
    if im.dyn_ref::<HtmlImageElement>().map(|i| i.src() == url).unwrap_or(false) { im.remove_attribute(WAIT).ok(); return; } // 이미 받는 중
    im.set_attribute(WAIT, url).ok();
    kick();
}
fn go(im: &Element) {
    let Some(u) = im.get_attribute(WAIT) else { return };
    im.remove_attribute(WAIT).ok(); im.remove_attribute("loading").ok();
    im.set_attribute("src", &u).ok();
}
/// 이 안의 그림은 차례를 기다리지 않고 모두 (내보내기 · 검사)
pub fn flush(l: &[Element]) { for s in l { for im in qa_in(s, "img[data-iq]") { go(&im); } } }
/// 켤 때 ①: 브라우저가 스스로 받기 시작한 그림(화면에 보이는 것)을 받는 중으로 셈. 통합정보로 넘어가 페이지가 숨거나 시트를 다시 놓아도 줄은 그대로 차지함
pub fn near() {
    let h = high();
    for im in qa("#pages img[src]") {
        let r = im.get_bounding_client_rect();
        if r.width() < 1.0 || r.bottom() < 0.0 || r.top() > h || direct(&im.get_attribute("src").unwrap_or_default()) { continue; }
        if let Ok(i) = im.dyn_into::<HtmlImageElement>() { watch(i); }
    }
}
/// 켤 때 ②: 아직 받지 않은 나머지는 차례를 기다리게 (그림 주소를 다 읽은 뒤, 시트를 다시 놓기 앞에서)
pub fn first() {
    pump();
    for im in qa("#pages img[src]") {
        let Some(i) = im.dyn_ref::<HtmlImageElement>() else { continue };
        let u = im.get_attribute("src").unwrap_or_default();
        if i.complete() && i.natural_width() > 0 { if let Some(k) = key(&u) { SEEN.with(|s| s.borrow_mut().insert(k.to_string())); } continue; }
        if !direct(&u) && !FLY.with(|f| f.borrow().iter().any(|x| x.0 == *i)) { im.set_attribute(WAIT, &u).ok(); im.remove_attribute("src").ok(); }
    }
    hub::cap::<web_sys::Event>("scroll", |_| kick()); // 안쪽 목록이 따로 움직여도
}
fn high() -> f64 { win().inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(900.0) }
fn watch(i: HtmlImageElement) {
    let f = DONE.with(|d| d.borrow_mut().get_or_insert_with(|| Closure::<dyn FnMut()>::new(kick).into_js_value().unchecked_into()).clone());
    for e in ["load", "error"] { let _ = i.add_event_listener_with_callback(e, &f); }
    FLY.with(|x| x.borrow_mut().push((i, now_ms())));
}
/// 잠시 뒤 한 번 (그리는 일이 끝나고)
pub fn kick() {
    if SOON.with(|s| s.replace(true)) { return; }
    let c = Closure::once_into_js(|| { SOON.with(|s| s.set(false)); pump(); });
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 0);
}
/// 화면에서 떨어진 만큼 (보이면 0). 가까이 오지 않은 페이지와 숨은 것은 None
fn far(im: &Element, h: f64) -> Option<f64> {
    let e = im.dyn_ref::<HtmlElement>()?; e.offset_parent()?;
    let page = im.closest("#pages .sheet").ok().flatten();
    if let Some(s) = &page { if !s.has_attribute("data-io") { return None; } }
    let mut r = im.get_bounding_client_rect();
    if r.height() < 1.0 { r = im.parent_element()?.get_bounding_client_rect(); }
    let d = (r.top() - h).max(-r.bottom()).max(0.0);
    (page.is_some() || d < 400.0).then_some(d)
}
fn pump() {
    let now = now_ms();
    let n = FLY.with(|f| { let mut f = f.borrow_mut();
        f.retain(|(i, t)| {
            if !i.complete() { return now - t < STUCK; }
            if i.natural_width() > 0 { if let Some(k) = key(&i.src()) { SEEN.with(|s| s.borrow_mut().insert(k.to_string())); } }
            false
        });
        f.len() });
    let l = qa("img[data-iq]");
    if l.is_empty() { return; }
    if n < MANY {
        let h = high();
        let mut w: Vec<(f64, &Element)> = l.iter().filter_map(|i| far(i, h).map(|d| (d, i))).collect();
        w.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut mine: HashSet<String> = FLY.with(|f| f.borrow().iter().filter_map(|(i, _)| key(&i.src()).map(String::from)).collect());
        let mut n = n;
        for (_, i) in w {
            let u = i.get_attribute(WAIT).unwrap_or_default();
            // 같은 그림을 쓰는 자리는 한 번에 (브라우저가 하나로 받음)
            if !direct(&u) && !mine.contains(key(&u).unwrap_or_default()) {
                if n >= MANY { continue; }
                n += 1; mine.insert(key(&u).unwrap_or_default().to_string());
                if let Ok(x) = i.clone().dyn_into() { watch(x); }
            }
            go(i);
        }
    }
    // 답이 없는 그림 때문에 멈추지 않게
    if FLY.with(|f| !f.borrow().is_empty()) {
        thread_local! { static LATE: Cell<bool> = const { Cell::new(false) }; }
        if !LATE.with(|x| x.replace(true)) { let c = Closure::once_into_js(|| { LATE.with(|x| x.set(false)); kick(); }); let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 5000); }
    }
}
