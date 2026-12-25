//! v2.6.13 그림 보기 품질 (인디자인의 빠른 · 일반 · 고품질 보기처럼)
//! - 저품질: 사진 자리를 X 친 회색 상자로 (그림을 그리지 않음)
//! - 중품질: 작게 줄인 그림(흐릿한 썸네일)으로
//! - 고품질: 원본 그대로
//! 단축키: Ctrl+Alt+Shift+Z 저품질 · Ctrl+Alt+Z 중품질 · Ctrl+Alt+H 고품질 (인디자인과 같음)
//! 출력(인쇄 · PDF · 그림 내보내기)은 언제나 원본 — 인쇄 창은 이 설정을 읽지 않고, 내보내기는 원본을 다시 불러 그림
use super::*;
use std::cell::Cell;
use std::collections::HashMap;

const KEY: &str = "pas-view-q";
thread_local! {
    static Q: Cell<u8> = Cell::new(2);
    /// 원본 주소 → 썸네일 주소 · 썸네일 주소 → 원본 주소
    static TH: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
    static REV: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
    static WAIT: RefCell<HashMap<String, Vec<Element>>> = RefCell::new(HashMap::new());
    static OBS: RefCell<Option<web_sys::MutationObserver>> = RefCell::new(None);
}
const NAMES: [&str; 3] = ["저품질", "중품질", "고품질"];
const TIPS: [&str; 3] = ["저품질 보기 — 사진을 X 친 상자로 (가장 가벼움) · Ctrl+Alt+Shift+Z", "중품질 보기 — 흐릿한 작은 그림으로 · Ctrl+Alt+Z", "고품질 보기 — 원본 그대로 · Ctrl+Alt+H (출력은 언제나 고품질)"];

/// 썸네일이면 원본 주소 (내보내기에서 원본으로 다시 그릴 때)
pub fn full_of(src: &str) -> Option<String> { REV.with(|r| r.borrow().get(src).cloned()) }
pub fn print_win() -> bool {
    Reflect::get(&win(), &"location".into()).and_then(|l| Reflect::get(&l, &"hash".into())).ok().and_then(|v| v.as_string()).map(|h| h.starts_with("#print")).unwrap_or(false)
}
fn imgs() -> Vec<Element> { qa("#pages img.fill, #pages .part .pin > img") }
/// 그림 하나를 지금 품질에 맞춤
fn fix(im: &Element) {
    let q = Q.with(|c| c.get());
    let src = im.get_attribute("src").unwrap_or_default();
    if src.is_empty() { return; }
    let full = full_of(&src);
    if q == 2 {
        if let Some(f) = full { im.set_attribute("src", &f).ok(); }
        return;
    }
    if full.is_some() { return; } // 이미 썸네일
    if let Some(t) = TH.with(|t| t.borrow().get(&src).cloned()) { im.set_attribute("src", &t).ok(); return; }
    // 썸네일을 처음 만듦 (만드는 동안 같은 그림을 쓰는 자리는 기다림)
    let first = WAIT.with(|w| { let mut w = w.borrow_mut(); let e = w.entry(src.clone()).or_default(); e.push(im.clone()); e.len() == 1 });
    if !first { return; }
    let Ok(ld) = HtmlImageElement::new() else { return };
    let (s2, ld2) = (src.clone(), ld.clone());
    let c = Closure::once_into_js(move || {
        let (nw, nh) = (ld2.natural_width().max(1) as f64, ld2.natural_height().max(1) as f64);
        let k = (360.0 / nw.max(nh)).min(1.0);
        let (w, h) = ((nw * k).round().max(1.0) as u32, (nh * k).round().max(1.0) as u32);
        let thumb = (|| -> Option<String> {
            let c: web_sys::HtmlCanvasElement = doc().create_element("canvas").ok()?.dyn_into().ok()?;
            c.set_width(w); c.set_height(h);
            let ctx: web_sys::CanvasRenderingContext2d = c.get_context("2d").ok()??.dyn_into().ok()?;
            ctx.draw_image_with_html_image_element_and_dw_and_dh(&ld2, 0.0, 0.0, w as f64, h as f64).ok()?;
            c.to_data_url_with_type_and_encoder_options("image/webp", &JsValue::from_f64(0.7)).ok() // webp: 투명한 곳이 검게 되지 않음
        })();
        let ws = WAIT.with(|w| w.borrow_mut().remove(&s2)).unwrap_or_default();
        let Some(t) = thumb else { return };
        TH.with(|m| m.borrow_mut().insert(s2.clone(), t.clone()));
        REV.with(|m| m.borrow_mut().insert(t.clone(), s2.clone()));
        if Q.with(|c| c.get()) == 2 { return; }
        for e in ws { if e.get_attribute("src").as_deref() == Some(s2.as_str()) { e.set_attribute("src", &t).ok(); } }
    });
    ld.set_onload(Some(c.unchecked_ref()));
    ld.set_src(&src);
}
fn apply_all() { for im in imgs() { fix(&im); } }
pub fn set(q: u8) {
    let q = q.min(2);
    Q.with(|c| c.set(q));
    if let Some(b) = doc().body() { cls(&b, "q-low", q == 0); cls(&b, "q-mid", q == 1); }
    if let Some(ls) = win().local_storage().ok().flatten() { let _ = ls.set_item(KEY, &q.to_string()); }
    for b in qa("#vqSeg button[data-q]") { cls(&b, "on", data(&b, "q") == q.to_string()); }
    apply_all();
}
pub fn init() {
    if print_win() { return; } // 인쇄 창은 언제나 고품질
    // 위 도구줄: 저 · 중 · 고
    let seg = create("div", "tg tg-vq"); seg.set_id("vqSeg");
    for (i, n) in NAMES.iter().enumerate() {
        let b = create("button", ""); b.set_attribute("type", "button").ok(); b.set_attribute("data-q", &i.to_string()).ok();
        b.set_attribute("data-tip", TIPS[i]).ok(); b.set_text_content(Some(&n[..3]));
        seg.append_child(&b).ok();
    }
    match q(".tg-view") { Some(v) => { let _ = v.parent_node().map(|p| p.insert_before(&seg, v.next_sibling().as_ref())); } None => { if let Some(r) = q("header.top .row1") { r.append_child(&seg).ok(); } } }
    listen::<MouseEvent>(&seg, "click", None, |e| { if let Some(b) = closest(&e.target(), "button[data-q]") { set(data(&b, "q").parse().unwrap_or(2)); toast(&format!("그림 보기: {} (출력은 언제나 고품질)", NAMES[data(&b, "q").parse::<usize>().unwrap_or(2).min(2)])); } });
    let d: web_sys::EventTarget = doc().into();
    listen::<KeyboardEvent>(&d, "keydown", None, |e| {
        if !(e.ctrl_key() && e.alt_key()) { return; }
        let q = match (e.code().as_str(), e.shift_key()) { ("KeyZ", true) => 0, ("KeyZ", false) => 1, ("KeyH", false) => 2, _ => return };
        e.prevent_default();
        set(q);
        toast(&format!("그림 보기: {} (출력은 언제나 고품질)", NAMES[q as usize]));
    });
    // 새로 그려진 그림도 지금 품질로
    let cb = Closure::<dyn FnMut(Array, web_sys::MutationObserver)>::new(|recs: Array, _o: web_sys::MutationObserver| {
        if Q.with(|c| c.get()) == 2 { return; }
        let mut seen = false;
        for r in recs.iter() {
            let Ok(r) = r.dyn_into::<web_sys::MutationRecord>() else { continue };
            if r.type_() == "attributes" { if let Some(t) = r.target().and_then(|t| t.dyn_into::<Element>().ok()) { if t.tag_name() == "IMG" { fix(&t); } } } else { seen = true; }
        }
        if seen { apply_all(); }
    });
    if let (Some(p), Ok(o)) = (q("#pages"), web_sys::MutationObserver::new(cb.as_ref().unchecked_ref())) {
        let init = web_sys::MutationObserverInit::new();
        init.set_child_list(true); init.set_subtree(true); init.set_attributes(true);
        init.set_attribute_filter(&Array::of1(&"src".into()));
        let _ = o.observe_with_options(&p, &init);
        OBS.with(|x| *x.borrow_mut() = Some(o));
    }
    cb.forget();
    // 이 창에서 바로 인쇄(Ctrl+P)해도 원본으로
    let before = Closure::<dyn FnMut()>::new(|| { let q = Q.with(|c| c.get()); if q != 2 { set(2); Q.with(|c| c.set(10 + q)); } });
    let after = Closure::<dyn FnMut()>::new(|| { let q = Q.with(|c| c.get()); if q >= 10 { set(q - 10); } });
    let _ = win().add_event_listener_with_callback("beforeprint", before.as_ref().unchecked_ref());
    let _ = win().add_event_listener_with_callback("afterprint", after.as_ref().unchecked_ref());
    before.forget(); after.forget();
    let q0 = win().local_storage().ok().flatten().and_then(|ls| ls.get_item(KEY).ok().flatten()).and_then(|v| v.parse::<u8>().ok()).unwrap_or(2);
    set(q0);
}
