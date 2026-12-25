//! v2.6.28 도구창 떼어내기 — 작가 12-26 「떼어낸 창으로 존재, 화면밖으로 보낼수도」 「도구창을 우측에 띄워놓고 쓰고 싶을거 같기도」
//! - 오른쪽 창(탭 줄 · 도구 · 편집)과 왼쪽 도구 모음을 저마다 따로 뜨는 창으로. 창 사이를 잇는 일은 detach.js
//! - 떼어 두었는지와 창 자리는 이 PC의 화면 설정에만 기억 (문서에는 넣지 않음). 값: "x,y,너비,높이", 붙어 있으면 빈 글
//! - 창을 ×로 닫으면 제자리로 돌아옴. 삼각형 · F4 · 접기로 닫으면 떼어 둔 채 닫혀, 다시 열 때 그 자리에 뜸
use super::*;
use super::words as w;

struct Win { id: &'static str, key: &'static str, els: &'static [&'static str], size: (f64, f64), name: &'static str, no: &'static str }
const WINS: [Win; 2] = [
    Win { id: "side", key: "pas-out-side", els: &[".rtb", "#side", "#pePane"], size: (340.0, 820.0), name: w::OUT_SIDE, no: w::OUT_SIDE_NO },
    Win { id: "ltb", key: "pas-out-ltb", els: &[".ltb"], size: (96.0, 620.0), name: w::OUT_LTB, no: w::OUT_LTB_NO },
];
thread_local! { static API: RefCell<Option<JsValue>> = const { RefCell::new(None) }; static AT: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) }; static ON: RefCell<HashSet<String>> = RefCell::new(HashSet::new()); }

fn get(id: &str) -> Option<&'static Win> { WINS.iter().find(|x| x.id == id) }
fn js(name: &str, args: &[JsValue]) -> Option<JsValue> {
    let o = API.with(|a| a.borrow().clone())?;
    let f: Function = Reflect::get(&o, &name.into()).ok()?.dyn_into().ok()?;
    let l = Array::new(); for a in args { l.push(a); }
    f.apply(&o, &l).ok()
}
/// "x,y,너비,높이" → 네 수. 꼴이 틀리거나 너무 작거나 크면 없음
fn rect(s: &str) -> Option<[f64; 4]> {
    let v: Vec<f64> = s.split(',').map(|x| x.trim().parse().ok().filter(|v: &f64| v.is_finite() && v.abs() < 100_000.0)).collect::<Option<_>>()?;
    let r: [f64; 4] = v.try_into().ok()?;
    if r[2] < 60.0 || r[3] < 60.0 { None } else { Some(r) }
}
/// 떼어 두기로 한 것인지 (창이 지금 닫혀 있어도)
pub fn kept(id: &str) -> bool { get(id).map(|x| rect(&view::get(x.key, "")).is_some()).unwrap_or(false) }
/// 창이 지금 떠 있는지
pub fn on(id: &str) -> bool { ON.with(|o| o.borrow().contains(id)) }
/// 떼어 두었지만 창이 닫혀 있음
pub fn waiting(id: &str) -> bool { kept(id) && !on(id) }

/// 이 요소가 있는 창의 크기
pub fn size_at(e: &Element) -> (f64, f64) {
    let f = |v: Result<JsValue, JsValue>| v.ok().and_then(|v| v.as_f64());
    e.owner_document().and_then(|d| d.default_view()).and_then(|v| Some((f(v.inner_width())?, f(v.inner_height())?))).unwrap_or_else(view::size)
}
/// 작은 창을 그 단추가 있는 창으로
pub fn home(pop: &Element, by: &Element) {
    let (Some(a), Some(b)) = (pop.owner_document(), by.owner_document()) else { return };
    if !pop.is_connected() || !a.is_same_node(Some(b.as_ref())) { if let Some(x) = b.body() { x.append_child(pop).ok(); } }
}
/// 지금 쓰고 있는 창에 있는 요소인지
pub fn near(e: &Element) -> bool { here().and_then(|h| h.owner_document()).zip(e.owner_document()).map(|(a, b)| a.is_same_node(Some(b.as_ref()))).unwrap_or(true) }
/// 떼어낸 창에서 일어난 일인지
pub fn foreign(t: &Option<web_sys::EventTarget>) -> bool { t.as_ref().and_then(|t| t.dyn_ref::<Element>()).and_then(|e| e.owner_document()).map(|d| !d.is_same_node(Some(doc().as_ref()))).unwrap_or(false) }
/// 지금 일어난 일(누르기 · 글쇠)의 창의 몸통
pub fn here() -> Option<Element> { js("here", &[]).and_then(|d| Reflect::get(&d, &"body".into()).ok()).and_then(|b| b.dyn_into::<Element>().ok()).or_else(|| doc().body().map(|b| b.into())) }

/// 막 떼거나 붙인 참인지 (단추가 창을 옮겨 가며 설명 풍선이 엉뚱한 데 남지 않게)
pub fn moving() -> bool { js_sys::Date::now() - AT.with(|a| a.get()) < 1500.0 }
fn mark(id: &str, now: bool) {
    AT.with(|a| a.set(js_sys::Date::now())); look::hide_tip();
    ON.with(|o| { let mut o = o.borrow_mut(); if now { o.insert(id.into()); } else { o.remove(id); } });
    if let Some(b) = doc().body() { cls(&b, &format!("out-{}", id), now); }
}
/// 단추 그림과 이름, 패널 모양을 지금 상태대로
fn paint() {
    for (id, sel, a, b) in [("side", "#rtOut", w::OUT_GO_SIDE, w::OUT_BACK), ("ltb", ".ltb .lto", w::OUT_GO_LTB, w::OUT_BACK)] {
        let Some(e) = q(sel) else { continue };
        let (o, n) = (on(id), if on(id) { b } else { a });
        for k in ["title", "data-tip", "aria-label"] { e.remove_attribute(k).ok(); }
        e.set_attribute("data-tip", n).ok(); e.set_attribute("aria-label", n).ok(); e.set_attribute("aria-pressed", if o { "true" } else { "false" }).ok();
        e.set_inner_html(if o { IN } else { OUT });
    }
    tools::show(); look::side_show(); dock::relay(); lyr::soon();
}
const OUT: &str = r#"<svg class="ic" viewBox="0 0 24 24" aria-hidden="true"><path d="M14 4h6v6"/><path d="M20 4 11 13"/><path d="M18 14v5H5V6h5"/></svg>"#;
const IN: &str = r#"<svg class="ic" viewBox="0 0 24 24" aria-hidden="true"><path d="M11 7v6h6"/><path d="M20 4l-9 9"/><path d="M18 14v5H5V6h5"/></svg>"#;

/// 창 열기. at = 창을 둘 화면 자리(끌어서 뗄 때). 막혀 있으면 false
fn open(x: &Win, at: Option<(f64, f64)>) -> bool {
    let m = js("at", &[]).and_then(|v| v.dyn_into::<Array>().ok()).map(|a| a.iter().map(|v| v.as_f64().unwrap_or(0.0)).collect::<Vec<_>>()).filter(|v| v.len() == 6).unwrap_or(vec![0.0; 6]);
    let old = rect(&view::get(x.key, ""));
    let el = q(x.els[x.els.len().min(2) - 1]).map(|e| e.get_bounding_client_rect()).filter(|r| r.width() > 0.0);
    let (ww, hh) = old.map(|r| (r[2], r[3])).unwrap_or(x.size);
    let (px, py) = at.map(|p| (p.0 - 60.0, p.1 - 20.0)).or(old.map(|r| (r[0], r[1])))
        // 처음 떼면 있던 자리 바로 그 언저리에
        .unwrap_or_else(|| (if x.id == "side" { m[0] + m[2] - ww - 24.0 } else { m[0] + m[4] + 12.0 }, m[1] + m[5] + el.map(|r| r.top()).unwrap_or(90.0)));
    let sels = Array::new(); for s in x.els { sels.push(&(*s).into()); }
    let r = [px, py, ww, hh]; let ra = Array::new(); for v in r { ra.push(&v.round().into()); }
    let ok = js("open", &[x.id.into(), format!("{} · FolioCraft", x.name).into(), sels.into(), ra.into(), x.no.into()]).map(|v| v == JsValue::TRUE).unwrap_or(false);
    if ok { mark(x.id, true); view::put(x.key, &r.map(|v| v.round().to_string()).join(",")); }
    ok
}
/// 떼어내기 (이미 떼어 둔 것이면 그 자리에 다시 띄움)
pub fn go(id: &str, at: Option<(f64, f64)>) {
    let Some(x) = get(id) else { return };
    if on(id) { return; }
    let first = !kept(id);
    if id == "side" { dock::sink(); }
    if !open(x, at) { view::put(x.key, ""); toast(w::OUT_BLOCKED); } else if first { toast(w::OUT_DONE); }
    view::put(if id == "side" { "pas-side-hide" } else { "pas-ltb" }, if id == "side" { "0" } else { "1" });
    paint();
}
/// 도로 붙이기
pub fn back(id: &str) {
    let Some(x) = get(id) else { return };
    js("close", &[id.into()]); view::put(x.key, ""); mark(id, false); paint();
}
/// 떼어 둔 채 창만 닫기
pub fn hide(id: &str) { if on(id) { js("close", &[id.into()]); mark(id, false); paint(); } }
pub fn toggle(id: &str) { if on(id) { back(id); } else { go(id, None); } }

/// 무엇보다 먼저 (문서 전체의 듣기를 붙이기 전에)
pub fn early() {
    if vq::print_win() { return; }
    let t = js_sys::Object::new();
    let set = |k: &str, v: &JsValue| { Reflect::set(&t, &k.into(), v).ok(); };
    set("css", &include_str!("detach.css").into());
    let c = Closure::<dyn FnMut() -> bool>::new(|| APP.with(|a| a.try_borrow().map(|a| a.as_ref().map(|a| matches!(a.drag, Some(Drag::Tray { .. } | Drag::Smp { .. } | Drag::Swap { .. }))).unwrap_or(false)).unwrap_or(false)));
    set("carry", c.as_ref()); c.forget();
    let c = Closure::<dyn FnMut() -> bool>::new(acts::covered); set("cover", c.as_ref()); c.forget();
    let c = Closure::<dyn FnMut()>::new(view::relayout); set("sized", c.as_ref()); c.forget();
    let c = Closure::<dyn FnMut(String, String)>::new(|id: String, r: String| if let Some(x) = get(&id) { if rect(&r).is_some() { view::put(x.key, &r); } }); set("rect", c.as_ref()); c.forget();
    // ×로 닫음 → 제자리로
    let c = Closure::<dyn FnMut(String)>::new(|id: String| { if let Some(x) = get(&id) { view::put(x.key, ""); } mark(&id, false); paint(); }); set("closed", c.as_ref()); c.forget();
    let o = jsx::func("detach", "T", include_str!("detach.js")).and_then(|f| f.call1(&JsValue::NULL, &t).ok());
    API.with(|a| *a.borrow_mut() = o);
}
/// 화면이 다 켜진 뒤: 단추를 붙이고, 지난번에 떼어 둔 창을 다시 띄움 (브라우저가 막으면 누를 때까지 기다림)
pub fn wire() {
    if vq::print_win() || API.with(|a| a.borrow().is_none()) { return; }
    if let Some(b) = q(".rtb") {
        let e = create("button", "rto"); e.set_id("rtOut"); e.set_attribute("type", "button").ok(); b.append_child(&e).ok();
        listen::<MouseEvent>(&e, "click", None, |e| { e.stop_propagation(); look::hide_tip(); toggle("side"); });
    }
    if let Some(b) = q(".ltb") {
        let e = create("button", "lto"); e.set_attribute("type", "button").ok();
        b.insert_before(&e, q(".ltb .ltf").as_deref()).ok();
        listen::<MouseEvent>(&e, "click", None, |e| { e.stop_propagation(); look::hide_tip(); toggle("ltb"); });
    }
    paint();
    if !WINS.iter().any(|x| waiting(x.id) && !shut(x)) { return; }
    // 화면이 자리를 잡은 뒤에 염. 켜지는 도중에 새 창을 열면 크롬이 그 순간의 크기 알림(ResizeObserver)을 빠뜨려 윗줄 높이가 틀린 채 남음
    let c = Closure::once_into_js(|| {
        let mut late = false;
        for x in &WINS { if waiting(x.id) && !shut(x) && !open(x, None) { late = true; } }
        if late { toast(w::OUT_WAIT); }
        paint();
    });
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 250);
}
/// 접어 둔 채였는지
fn shut(x: &Win) -> bool { if x.id == "side" { view::get("pas-side-hide", "0") == "1" } else { view::get("pas-ltb", "1") == "0" } }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn rects() {
        assert_eq!(rect("-1900,40,340,800"), Some([-1900.0, 40.0, 340.0, 800.0]));
        for s in ["", "1,2,3", "1,2,3,x", "0,0,10,800", "0,0,NaN,900", "9e9,0,300,300", "1,2,300,400,5"] { assert_eq!(rect(s), None, "{}", s); }
    }
}
