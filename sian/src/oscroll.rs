//! v2.6.21 자리를 차지하지 않는 스크롤 막대 (작가 12-25 「필요할때 생겼다가 시간지나면 사라지게 … 메뉴 위를 임시로 덮는다」)
//! 브라우저 막대는 생기고 없어질 때마다 폭 15px를 먹어 메뉴 줄과 페이지가 좌우로 밀렸음 → 숨기고(시안틀 CSS) 이 막대를 위에 덮음
//! 굴리거나 가장자리에 다가가면 뜨고 조금 뒤 사라짐. 끌 수 있음. 화면에만 있고 출력 · 문서와는 상관없음
use super::*;
use std::cell::Cell;

/// 사라지기까지 (ms)
const REST: i32 = 1200;
const LEAST: f64 = 32.0;
const EDGE: f64 = 16.0;
/// (이름, 가로인지)
const BARS: [(&str, bool); 5] = [("win", false), ("board", false), ("board", true), ("#sdUp", false), ("#lyBody", false)]; // 뒤의 둘 = 오른쪽 패널의 위 · 아래 영역
struct Pull { i: usize, at: f64, pos: f64, per: f64 }
thread_local! {
    static PULL: RefCell<Option<Pull>> = const { RefCell::new(None) };
    static UNTIL: RefCell<[f64; 5]> = const { RefCell::new([0.0; 5]) };
    static NEAR: Cell<f64> = const { Cell::new(0.0) };
    static TICK: Cell<bool> = const { Cell::new(false) };
}
fn info_tab() -> bool { doc().body().and_then(|b| b.get_attribute("data-tab")).as_deref() == Some("info") }
/// 화면 가장자리에 붙은 채 보이는 판의 자리
fn seen(sel: &str) -> Option<web_sys::DomRect> { q(sel).filter(|e| win().get_computed_style(e).ok().flatten().map(|s| s.get_property_value("visibility").unwrap_or_default() != "hidden").unwrap_or(false)).map(|e| e.get_bounding_client_rect()).filter(|r| r.width() > 0.0) }
fn el(i: usize) -> Option<Element> { match BARS[i].0 { "win" => doc().document_element(), "board" => q("#board"), x => q(x).filter(|_| !detach::on("side")) } }
/// 막대가 놓이는 줄: 시작 (x, y) · 길이. 막대는 이 줄의 안쪽(왼쪽 / 위쪽)에 놓임
fn track(i: usize) -> Option<(f64, f64, f64)> {
    let (vw, vh) = view::size();
    let info = info_tab();
    let out = detach::on("side"); // v2.6.28 떼어낸 창은 이 화면을 가리지 않음
    let side = if out { None } else { seen(".rtp.on").or_else(|| if dock::is_float() { None } else { seen("#side") }) };
    let right = side.as_ref().map(|r| r.left()).unwrap_or(vw);
    // 세로 막대는 오른쪽 탭 줄에 가리지 않게 그 왼쪽에
    let post = seen(".rtb").filter(|_| !out).map(|r| r.left().min(right)).unwrap_or(right);
    match (BARS[i].0, BARS[i].1) {
        ("win", _) if info => { let t = q("header.top").map(|h| h.get_bounding_client_rect().bottom()).unwrap_or(0.0); Some((post, t, vh - t)) }
        ("board", h) if !info => {
            let r = seen("#board")?;
            if h { let l = seen(".ltb").filter(|_| !detach::on("ltb")).map(|l| l.right()).unwrap_or(r.left()); Some((l, r.bottom(), right - l)) } else { Some((post, r.top(), r.height())) }
        }
        (x, _) if x.starts_with('#') => { let r = seen(x)?; Some((r.right(), r.top(), r.height())) }
        _ => None,
    }
}
/// (보이는 만큼, 전체, 지금 자리)
fn span(i: usize) -> Option<(f64, f64, f64)> {
    let e = el(i)?;
    let v = if BARS[i].1 { (e.client_width(), e.scroll_width(), e.scroll_left()) } else { (e.client_height(), e.scroll_height(), e.scroll_top()) };
    Some((v.0 as f64, v.1 as f64, v.2 as f64))
}
/// 줄 길이 · 보이는 만큼 · 전체 · 자리 → (막대 길이, 막대 시작, 막대 1px이 굴리는 양). 굴릴 것이 없으면 None
fn thumb(len: f64, seen: f64, all: f64, pos: f64) -> Option<(f64, f64, f64)> {
    if len < LEAST || seen <= 0.0 || all <= seen + 1.0 { return None; }
    let n = (len * seen / all).max(LEAST).min(len);
    let room = len - n;
    if room < 1.0 { return None; }
    Some((n, room * (pos / (all - seen)).clamp(0.0, 1.0), (all - seen) / room))
}
fn bar(i: usize) -> Option<Element> { q(&format!(".osb[data-i=\"{}\"]", i)) }
fn draw(i: usize) -> bool {
    let Some(b) = bar(i) else { return false };
    let on = track(i).zip(span(i)).and_then(|(t, s)| thumb(t.2, s.0, s.1, s.2).map(|m| (t, m)));
    cls(&b, "on", on.is_some());
    let Some((t, m)) = on else { return false };
    let (x, y) = if BARS[i].1 { (t.0 + m.1, t.1) } else { (t.0, t.1 + m.1) };
    css(&b, "left", &format!("{:.1}px", x)); css(&b, "top", &format!("{:.1}px", y));
    css(&b, if BARS[i].1 { "width" } else { "height" }, &format!("{:.1}px", m.0));
    true
}
fn show(i: usize) { if draw(i) { UNTIL.with(|u| u.borrow_mut()[i] = now_ms() + REST as f64); tick(REST + 30); } }
/// 명령어 창의 높이가 바뀌어 판이 늘거나 줄면 떠 있는 막대도 새 자리로
pub fn moved() { for i in 0..BARS.len() { if bar(i).map(|b| has(&b, "on")).unwrap_or(false) { draw(i); } } }
fn tick(ms: i32) {
    if TICK.with(|t| t.replace(true)) { return; }
    let f = Closure::once_into_js(|| {
        TICK.with(|t| t.set(false));
        let now = now_ms();
        let mut left: f64 = 0.0;
        for i in 0..BARS.len() {
            let Some(b) = bar(i).filter(|b| has(b, "on")) else { continue };
            let end = UNTIL.with(|u| u.borrow()[i]);
            let held = PULL.with(|p| p.borrow().as_ref().map(|p| p.i == i).unwrap_or(false)) || b.matches(":hover").unwrap_or(false);
            if held { left = left.max(REST as f64); } else if now >= end { cls(&b, "on", false); } else { left = left.max(end - now); }
        }
        if left > 0.0 { tick(left as i32 + 30); }
    });
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(f.unchecked_ref(), ms);
}
fn go(i: usize, to: f64) { if let Some(e) = el(i) { let v = to.round() as i32; if BARS[i].1 { e.set_scroll_left(v) } else { e.set_scroll_top(v) } } }

pub fn wire() {
    let Some(body) = doc().body() else { return };
    for (i, (_, h)) in BARS.iter().enumerate() {
        let b = create("div", if *h { "osb h" } else { "osb" });
        b.set_attribute("data-i", &i.to_string()).ok(); b.set_attribute("aria-hidden", "true").ok();
        body.append_child(&b).ok();
        listen::<PointerEvent>(&b, "pointerdown", None, move |e| {
            if e.button() != 0 { return; }
            let Some((t, s)) = track(i).zip(span(i)) else { return };
            let Some(m) = thumb(t.2, s.0, s.1, s.2) else { return };
            e.prevent_default(); e.stop_propagation();
            if let Some(b) = bar(i) { b.set_pointer_capture(e.pointer_id()).ok(); cls(&b, "drag", true); }
            PULL.with(|p| *p.borrow_mut() = Some(Pull { i, at: if BARS[i].1 { e.client_x() } else { e.client_y() } as f64, pos: s.2, per: m.2 }));
        });
        listen::<PointerEvent>(&b, "pointermove", None, move |e| {
            let to = PULL.with(|p| p.borrow().as_ref().filter(|p| p.i == i).map(|p| p.pos + (if BARS[i].1 { e.client_x() } else { e.client_y() } as f64 - p.at) * p.per));
            if let Some(v) = to { e.stop_propagation(); go(i, v); show(i); }
        });
        for ev in ["pointerup", "pointercancel"] { listen::<PointerEvent>(&b, ev, None, move |_| { PULL.with(|p| *p.borrow_mut() = None); if let Some(b) = bar(i) { cls(&b, "drag", false); } show(i); }); }
        // 막대 위에서 굴려도 그 아래 화면이 굴러감
        listen::<WheelEvent>(&b, "wheel", None, move |e| { if e.ctrl_key() { return; } if let Some(s) = span(i) { go(i, s.2 + if BARS[i].1 && e.delta_x() != 0.0 { e.delta_x() } else { e.delta_y() }); } });
    }
    hub::cap::<web_sys::Event>("scroll", |e| {
        let id = e.target().and_then(|t| t.dyn_into::<Element>().ok()).map(|t| t.id());
        match id.as_deref() { Some("board") => { show(1); show(2); } Some("sdUp") => show(3), Some("lyBody") => show(4), None if info_tab() => show(0), _ => {} }
    });
    hub::cap::<PointerEvent>("pointermove", |e| {
        let now = now_ms();
        if e.buttons() != 0 || now - NEAR.with(|n| n.get()) < 120.0 { return; }
        NEAR.with(|n| n.set(now));
        let (x, y) = (e.client_x() as f64, e.client_y() as f64);
        for i in 0..BARS.len() {
            let Some(t) = track(i) else { continue };
            let (a, along, from) = if BARS[i].1 { (t.1 - y, x, t.0) } else { (t.0 - x, y, t.1) };
            if (0.0..=EDGE).contains(&a) && along >= from && along <= from + t.2 { show(i); }
        }
    });
    listen::<web_sys::Event>(win().as_ref(), "resize", None, |_| for i in 0..BARS.len() { if bar(i).map(|b| has(&b, "on")).unwrap_or(false) { draw(i); } });
}
#[cfg(test)]
mod tests {
    use super::thumb;
    #[test]
    fn thumb_places() {
        assert_eq!(thumb(100.0, 100.0, 100.0, 0.0), None);
        assert_eq!(thumb(400.0, 100.0, 400.0, 0.0), Some((100.0, 0.0, 1.0)));
        assert_eq!(thumb(400.0, 100.0, 400.0, 300.0), Some((100.0, 300.0, 1.0)));
        let (n, at, per) = thumb(800.0, 800.0, 800_000.0, 400_000.0).unwrap(); // 300장이어도 잡을 수 있는 크기
        assert_eq!(n, 32.0); assert!((at - 384.4).abs() < 0.5); assert!(per > 1000.0);
        assert_eq!(thumb(20.0, 20.0, 400.0, 0.0), None);
    }
}
