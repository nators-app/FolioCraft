//! 오른쪽 패널을 위아래 두 영역으로 (작가 12-25 「영역 내 스크롤 · 사이단 조절」)
//! - 위(#sdUp) = 지금까지의 탭 내용, 아래(#sdLow) = 레이어 창. 영역마다 안에서 따로 굴러감
//! - 사이의 경계를 끌면 높이가 바뀌고 두 번 누르면 반반. 접힘 · 몫은 dock.rs의 화면 설정(pas-dock)에 함께 기억
//! - 창이 낮으면 아래 영역이 저절로 접힘 (그동안 편 것은 기억하지 않아, 창이 커지면 정해 둔 모양으로)
use super::*;
use super::wlyr as w;
use std::cell::Cell;

/// 아래 영역이 처음에 차지하는 몫
pub const SHARE: f64 = 0.42;
/// 패널 높이가 이보다 낮으면 저절로 접음 (화면 글자 크기를 뺀 값)
const SHORT: f64 = 600.0;
/// 영역마다 남겨 둘 높이
const LEAST: (f64, f64) = (150.0, 190.0);
thread_local! {
    static PULL: Cell<bool> = const { Cell::new(false) };
    /// 낮은 창에서 사람이 편 때
    static PEEK: Cell<bool> = const { Cell::new(false) };
}
fn short() -> bool {
    let z = view::uiz();
    let top = if detach::on("side") { 0.0 } else { q("header.top").map(|h| h.get_bounding_client_rect().bottom()).unwrap_or(86.0) };
    (q("#side").map(|s| detach::size_at(&s)).unwrap_or_else(view::size).1 - top) / z < SHORT
}
/// 지금 아래 영역이 펴져 있나
pub fn is_open() -> bool { if short() { PEEK.with(|p| p.get()) } else { dock::low().0 } }
pub fn set_open(on: bool) { if short() { PEEK.with(|p| p.set(on)); } else { dock::set_low(Some(on), None, true); } lay_out(); lyr::soon(); }
/// 몫을 그릴 수 있는 범위로 (전체 높이, 바라는 몫)
fn fit(all: f64, share: f64) -> f64 { if all <= LEAST.0 + LEAST.1 { 0.5 } else { share.clamp(LEAST.1 / all, 1.0 - LEAST.0 / all) } }
fn both() -> f64 { ["#sdUp", "#sdLow"].iter().filter_map(|s| q(s)).map(|e| he(&e).offset_height() as f64).sum() }
pub fn lay_out() {
    let (Some(b), Some(up), Some(low)) = (doc().body(), q("#sdUp"), q("#sdLow")) else { return };
    if !short() { PEEK.with(|p| p.set(false)); }
    let on = is_open();
    cls(&b, "dklow", on);
    let all = both();
    let s = if all > 1.0 { fit(all, dock::low().1) } else { dock::low().1 };
    css(&up, "flex-grow", &format!("{:.4}", if on { 1.0 - s } else { 1.0 })); css(&low, "flex-grow", &format!("{:.4}", if on { s } else { 0.0 }));
    if let Some(h) = q("#lyHead [data-lyf]") { h.set_attribute("aria-expanded", if on { "true" } else { "false" }).ok(); }
    if let Some(d) = q("#dkSplit") { d.set_attribute("aria-valuenow", &format!("{:.0}", (1.0 - s) * 100.0)).ok(); }
}
fn pull(y: f64) {
    let (Some(up), Some(low)) = (q("#sdUp"), q("#sdLow")) else { return };
    let (a, b) = (up.get_bounding_client_rect(), low.get_bounding_client_rect());
    let bar = b.top() - a.bottom();
    let all = a.height() + b.height();
    if all < 1.0 { return; }
    dock::set_low(None, Some(fit(all / view::uiz(), (b.bottom() - y - bar / 2.0) / all)), false);
    lay_out();
}
/// dock::wire에서: 패널 안의 것을 위 영역으로 담고 경계 · 아래 영역을 붙임
pub fn wire(side: &Element) {
    let up = create("div", ""); up.set_id("sdUp");
    let all: Vec<web_sys::Node> = { let c = side.child_nodes(); (0..c.length()).filter_map(|i| c.item(i)).collect() };
    for n in all {
        let keep = n.dyn_ref::<Element>().map(|e| e.id() == "dkbar" || has(e, "sd-tabs")).unwrap_or(false);
        if !keep { up.append_child(&n).ok(); }
    }
    let sp = create("div", ""); sp.set_id("dkSplit");
    for (k, v) in [("title", w::SPLIT), ("role", "separator"), ("aria-orientation", "horizontal"), ("aria-label", w::SPLIT), ("aria-valuemin", "0"), ("aria-valuemax", "100"), ("tabindex", "0")] { sp.set_attribute(k, v).ok(); }
    let low = create("section", ""); low.set_id("sdLow"); low.set_attribute("aria-label", w::TITLE).ok();
    for e in [&up, &sp, &low] { side.append_child(e).ok(); }
    listen::<PointerEvent>(&sp, "pointerdown", None, |e| {
        if e.button() != 0 || !is_open() { return; }
        e.prevent_default(); e.stop_propagation();
        if let Some(d) = q("#dkSplit") { d.set_pointer_capture(e.pointer_id()).ok(); cls(&d, "on", true); }
        PULL.with(|p| p.set(true));
    });
    listen::<PointerEvent>(&sp, "pointermove", None, |e| if PULL.with(|p| p.get()) { e.stop_propagation(); pull(e.client_y() as f64); });
    for ev in ["pointerup", "pointercancel"] { listen::<PointerEvent>(&sp, ev, None, |_| {
        if !PULL.with(|p| p.replace(false)) { return; }
        if let Some(d) = q("#dkSplit") { cls(&d, "on", false); }
        dock::set_low(None, None, true);
    }); }
    listen::<MouseEvent>(&sp, "dblclick", None, |_| { if !is_open() { return; } dock::set_low(None, Some(0.5), true); lay_out(); });
    listen::<KeyboardEvent>(&sp, "keydown", None, |e| {
        let d = match e.key().as_str() { "ArrowUp" => 0.05, "ArrowDown" => -0.05, _ => return };
        e.prevent_default(); e.stop_propagation();
        dock::set_low(None, Some(fit(both(), dock::low().1 + d)), true); lay_out();
    });
}
#[cfg(test)]
mod tests {
    use super::{fit, LEAST};
    #[test] fn both_stay_usable() {
        assert_eq!(fit(600.0, 0.5), 0.5);
        assert!((fit(600.0, 0.0) * 600.0 - LEAST.1).abs() < 0.01);
        assert!(((1.0 - fit(600.0, 1.0)) * 600.0 - LEAST.0).abs() < 0.01);
        assert_eq!(fit(100.0, 0.9), 0.5);
    }
}
