//! v2.6.21 아이콘줄 — 언제나 한 줄. 자리가 모자라면 덜 쓰는 묶음부터 통째로 「더 보기」 안으로 옮김
//! 단추 자체를 옮기므로 하는 일 · 켜짐 · 숫자 점이 그대로. 묶음과 차례는 v9/PAS_메뉴표.txt [아이콘줄]
use super::*;

thread_local! { static HOME: RefCell<Vec<Element>> = const { RefCell::new(Vec::new()) }; }
const ETC: &str = "그 밖";

fn row() -> Option<Element> { q("header.top .row1") }
fn group(name: &str, ord: i32) -> Element {
    let g = create("div", "tg");
    g.set_attribute("data-g", name).ok(); g.set_attribute("data-ord", &ord.to_string()).ok();
    g
}
fn kids(e: &Element) -> Vec<Element> { qa_in(e, ":scope > *") }
/// 표대로 묶음을 짬. 표에 없는 단추는 「그 밖」으로 남겨 언제나 닿게 함
fn arrange(row: &Element) {
    let mut out: Vec<Element> = vec![];
    let mut gap = false;
    for g in &acts::table().bar {
        if g.right && !gap { gap = true; out.push(q("header.top .sp").unwrap_or_else(|| create("span", "sp"))); }
        let box_ = group(g.name, g.ord);
        for (sel, id) in &g.els {
            let Some(e) = q(&format!("header.top {}", sel)) else { continue };
            if !id.is_empty() && e.tag_name() == "BUTTON" { e.set_attribute("data-do", id).ok(); }
            // 이미 틀(seg)에 든 단추는 틀째로
            let e = match e.closest(".seg").ok().flatten() { Some(s) if s.id().is_empty() => s, _ => e };
            if e.parent_element().as_ref() != Some(&box_) { cls(&e, "tg", false); box_.append_child(&e).ok(); }
        }
        if box_.child_element_count() > 0 { out.push(box_); }
    }
    let keep = |e: &Element| e.tag_name() == "H1" || has(e, "tmeta") || has(e, "sp");
    let rest: Vec<Element> = kids(row).into_iter().filter(|e| !keep(e)).collect();
    for e in &out { row.append_child(e).ok(); }
    for e in rest { if e.query_selector("button, input").ok().flatten().is_some() || e.tag_name() == "BUTTON" { adopt(&e, &mut out); } else if has(&e, "tg") { e.remove(); } }
    HOME.with(|h| *h.borrow_mut() = out);
}
fn adopt(e: &Element, out: &mut Vec<Element>) {
    let g = match out.iter().find(|g| data(g, "g") == ETC) { Some(g) => g.clone(), None => { let g = group(ETC, 5); if let Some(r) = row() { r.append_child(&g).ok(); } out.push(g.clone()); g } };
    cls(e, "tg", false); g.append_child(e).ok();
}
/// 줄 너비에 맞춰 묶음을 「더 보기」로 보냄
pub fn layout() {
    let (Some(r), Some(m), Some(p)) = (row(), q("#more"), q("#morePop")) else { return };
    if r.client_width() == 0 { return; }
    // 나중에 끼어든 단추도 챙김
    let mut home = HOME.with(|h| h.borrow().clone());
    for e in kids(&r) { if e == m || e.tag_name() == "H1" || has(&e, "tmeta") || home.contains(&e) { continue; } adopt(&e, &mut home); }
    HOME.with(|h| *h.borrow_mut() = home.clone());
    close_more();
    for e in &home { r.insert_before(e, Some(&m)).ok(); }
    m.set_attribute("hidden", "").ok();
    let over = || r.scroll_width() > r.client_width();
    if over() {
        m.remove_attribute("hidden").ok();
        let mut v: Vec<(i32, usize)> = home.iter().enumerate().filter(|(_, e)| has(e, "tg")).map(|(i, e)| (data(e, "ord").parse().unwrap_or(5), i)).collect();
        v.sort_by(|a, b| b.cmp(a));
        let mut out: Vec<usize> = vec![];
        for (_, i) in v { if !over() { break; } if let Some(e) = home.get(i) { p.append_child(e).ok(); out.push(i); } }
        out.sort_unstable();
        for i in out { if let Some(e) = home.get(i) { p.append_child(e).ok(); } }
        // 켜져 있는 것이 안에 숨었으면 점으로 알림
        cls(&m, "has", p.query_selector(".pbdg:not(.zero)").ok().flatten().is_some());
    }
    menu::fit();
}
pub fn close_more() { more(false); }
fn more(on: bool) {
    let (Some(m), Some(p)) = (q("#more"), q("#morePop")) else { return };
    if on == has(&p, "on") { return; }
    cls(&p, "on", on); cls(&m, "on", on); m.set_attribute("aria-expanded", if on { "true" } else { "false" }).ok();
    if let Some(h) = q("header.top") { cls(&h, "moreon", on); }
    if !on { return; }
    let (r, h, z) = (m.get_bounding_client_rect(), q("header.top").map(|h| h.get_bounding_client_rect().top()).unwrap_or(0.0), view::uiz());
    let (vw, vh) = view::size();
    css(&p, "max-height", &format!("{:.0}px", (vh - r.bottom() - 14.0) / z));
    css(&p, "top", &format!("{:.1}px", (r.bottom() + 6.0 - h) / z));
    css(&p, "right", &format!("{:.1}px", (vw - r.right()).max(8.0) / z));
}
fn later(ms: i32) { let c = Closure::once_into_js(layout); let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), ms); }

pub fn wire() {
    if super::vq::print_win() { return; }
    let (Some(h), Some(r)) = (q("header.top"), row()) else { return };
    menu::wire();
    arrange(&r);
    let m = create("button", ""); m.set_id("more"); m.set_attribute("type", "button").ok(); m.set_attribute("aria-haspopup", "true").ok(); m.set_attribute("aria-expanded", "false").ok();
    m.set_attribute("data-tip", "더 보기 — 자리가 모자라 넘어온 아이콘").ok();
    m.set_inner_html(&format!("더 보기{}", look::svg("chev")));
    r.append_child(&m).ok();
    let p = create("div", ""); p.set_id("morePop"); p.set_attribute("role", "group").ok(); p.set_attribute("aria-label", "더 보기").ok();
    h.append_child(&p).ok();
    listen::<MouseEvent>(&m, "click", None, |_| { let on = q("#morePop.on").is_none(); more(on); });
    // 한 번 누르면 끝나는 단추는 누른 뒤 접음 (크기 · 품질처럼 이어서 만지는 것은 그대로 둠)
    listen::<MouseEvent>(&p, "click", None, |e| { if let Some(b) = closest(&e.target(), "button") { if b.closest(".seg, #vqSeg, #uiSeg").ok().flatten().is_none() && !matches!(b.id().as_str(), "zOut" | "zIn" | "zFit" | "b2" | "bl" | "bs") { more(false); } } });
    hub::cap::<PointerEvent>("pointerdown", |e| { if closest(&e.target(), "#morePop, #more, #snapPop, #tip").is_none() { more(false); } });
    hub::cap::<KeyboardEvent>("keydown", |e| { if e.key() == "Escape" && q("#morePop.on").is_some() { e.prevent_default(); e.stop_immediate_propagation(); more(false); if let Some(m) = q("#more") { let _ = he(&m).focus(); } } });
    if let Some(b) = q("#bHelp") { listen::<MouseEvent>(&b, "click", None, |_| acts::run("h.how")); }
    listen::<web_sys::Event>(win().as_ref(), "resize", None, |_| layout());
    layout();
    // 글꼴이 늦게 오면 너비가 달라짐
    later(0); later(500);
    if let Ok(f) = Reflect::get(&doc(), &"fonts".into()).and_then(|f| Reflect::get(&f, &"ready".into())).and_then(|p| p.dyn_into::<Promise>()) { spawn_local(async move { let _ = JsFuture::from(f).await; layout(); }); }
}
