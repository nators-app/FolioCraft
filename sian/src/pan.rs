//! 화면 끌기 — 작가 12-25: 「가운데 마우스 클릭하면 … 끄는 방향쪽으로 올리고 내리고 좌측우측 대각선 다 옮길수 있게」
//! 가운데 단추(어디서나) · 스페이스(페이지 화면)를 누르고 끌면 종이를 손으로 끄는 것처럼 함께 움직임.
//! 누른 자리에서 가장 가까운, 굴러가는 상자를 움직임. 화면 전체는 위아래로만 (좌우로 밀리지 않게)
use super::*;

struct Pan { el: Element, x: f64, y: f64, left: i32, top: i32, k: f64, wide: bool, bit: u16, moved: bool }
thread_local! { static ON: RefCell<Option<Pan>> = const { RefCell::new(None) }; static LINK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
pub fn on() -> bool { ON.with(|p| p.borrow().is_some()) }
fn hand() { if let Some(b) = doc().body() { cls(&b, "handon", on()); } }
pub fn stop() { ON.with(|p| *p.borrow_mut() = None); hand(); }

/// 누른 자리의 굴러가는 상자 · 좌우로도 움직이는지
fn scroller(t: &Element) -> Option<(Element, bool)> {
    if let Some(b) = t.closest("#board").ok().flatten() { return Some((b, true)); }
    let mut e = Some(t.clone());
    while let Some(x) = e {
        if x.tag_name() == "BODY" || x.tag_name() == "HTML" { break; }
        if let Ok(Some(s)) = win().get_computed_style(&x) {
            let can = |p: &str| matches!(s.get_property_value(p).unwrap_or_default().as_str(), "auto" | "scroll");
            let (v, h) = (can("overflow-y") && x.scroll_height() > x.client_height() + 1, can("overflow-x") && x.scroll_width() > x.client_width() + 1);
            if v || h { return Some((x, h)); }
        }
        e = x.parent_element();
    }
    // 떠 있는 창 안이면 뒤의 화면은 그대로
    if t.closest(".bld, #dlg, .pop, .mn").ok().flatten().is_some() { return None; }
    doc().scrolling_element().map(|e| (e, false))
}
fn begin(e: &PointerEvent, t: &Element, bit: u16) -> bool {
    let Some((el, wide)) = scroller(t) else { return false };
    // 표시줄 배율이 걸린 상자는 화면 값과 굴리는 값의 비가 다름
    let k = if wide && el.id() == "board" || el.tag_name() == "HTML" { 1.0 } else { let o = he(&el).offset_height() as f64; if o > 0.0 { (el.get_bounding_client_rect().height() / o).max(0.1) } else { 1.0 } };
    if el.tag_name() != "HTML" { el.set_pointer_capture(e.pointer_id()).ok(); } else if let Some(b) = doc().body() { b.set_pointer_capture(e.pointer_id()).ok(); }
    ON.with(|p| *p.borrow_mut() = Some(Pan { x: e.client_x() as f64, y: e.client_y() as f64, left: el.scroll_left(), top: el.scroll_top(), el, k, wide, bit, moved: false }));
    hand();
    true
}
pub fn wire() {
    if vq::print_win() { return; }
    hub::cap::<PointerEvent>("pointerdown", |e| {
        LINK.with(|l| l.set(false));
        let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let bit = if e.button() == 1 { 4 } else if e.button() == 0 && view::space() && t.closest("#board").ok().flatten().is_some() { 1 } else { return };
        if begin(&e, &t, bit) { e.prevent_default(); e.stop_propagation(); }
    });
    hub::cap::<PointerEvent>("pointermove", |e| {
        if !on() { return; }
        e.stop_propagation();
        // 창 밖에서 놓은 것을 놓친 때
        if ON.with(|p| p.borrow().as_ref().map(|p| e.buttons() & p.bit == 0).unwrap_or(false)) { stop(); return; }
        ON.with(|p| if let Some(p) = p.borrow_mut().as_mut() {
            let (dx, dy) = (e.client_x() as f64 - p.x, e.client_y() as f64 - p.y);
            p.moved |= dx.hypot(dy) > 3.0;
            if p.moved && p.bit == 4 { LINK.with(|l| l.set(true)); }
            if p.wide { p.el.set_scroll_left(p.left - (dx / p.k).round() as i32); }
            p.el.set_scroll_top(p.top - (dy / p.k).round() as i32);
        });
    });
    for ev in ["pointerup", "pointercancel"] { hub::cap::<PointerEvent>(ev, |e| { if on() { e.stop_propagation(); stop(); } }); }
    listen::<web_sys::Event>(win().as_ref(), "blur", None, |_| if on() { stop(); });
    // 브라우저의 자동 스크롤 동그라미 · 가운데 단추 붙여넣기 막기. 끄는 중에 다른 단추를 함께 눌러도 아무 일 없게
    for ev in ["mousedown", "mouseup", "click", "contextmenu"] { hub::cap::<MouseEvent>(ev, move |e| {
        if e.button() == 1 && matches!(ev, "mousedown" | "mouseup") { e.prevent_default(); }
        else if on() { e.prevent_default(); e.stop_immediate_propagation(); }
    }); }
    // 링크 위에서 끌었으면 새 창을 열지 않음 (끌지 않고 누르기만 한 것은 그대로)
    hub::cap::<MouseEvent>("auxclick", |e| if e.button() == 1 && LINK.with(|l| l.replace(false)) { e.prevent_default(); });
}
