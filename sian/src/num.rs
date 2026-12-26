//! v2.6.20 오른쪽 패널의 값 칸 (검수 10)
//! - 값을 바꾸면 패널을 통째로 다시 그리는데, 쓰던 자리(포커스)를 되살려 다음 글쇠가 칸을 지우거나 옮기지 않게 함
//! - Tab = 다음 값 · ↑↓를 이어 누르면 되돌리기 한 번 · 적어 둔 최소~최대를 벗어나면 맞춰 줌
//! - 펴고 접은 묶음을 칸 종류마다 기억 (이 PC의 화면 설정에만, 문서에는 넣지 않음)
use super::*;
use std::cell::Cell;

const PANES: &str = "#kanProp, #panSet";
/// 끌어서 바꿀 때 몇 픽셀에 한 걸음
const PX: f64 = 4.0;
/// 이어 누른 것으로 보는 사이 (ms)
const CHAIN: f64 = 800.0;

/// 쓰던 자리: 누가(글쇠 / 마우스) · 어떤 칸(요소)
#[derive(Clone, Copy, PartialEq)]
enum By { None, Mouse, Key }
struct Arrow { sig: String, sel: Option<String>, n: usize, t: f64, chain: bool }
thread_local! {
    static BY: Cell<By> = const { Cell::new(By::None) };
    static ARROW: RefCell<Option<Arrow>> = const { RefCell::new(None) };
    static ORIG: RefCell<String> = const { RefCell::new(String::new()) };
    static LOST: Cell<bool> = const { Cell::new(false) };
    static FOLD: RefCell<Option<Value>> = const { RefCell::new(None) };
}

fn field(e: &Element) -> bool { e.closest(PANES).ok().flatten().is_some() && matches!(e.tag_name().as_str(), "INPUT" | "SELECT" | "TEXTAREA" | "BUTTON" | "SUMMARY") }
fn typ(e: &Element) -> String { if e.tag_name() == "INPUT" { e.get_attribute("type").unwrap_or("text".into()) } else { e.tag_name().to_lowercase() } }
fn is_num(e: &Element) -> bool { has(e, "nump") || typ(e) == "number" }
fn is_text(e: &Element) -> bool { matches!(typ(e).as_str(), "number" | "text") }
fn active() -> Option<Element> { doc().active_element().filter(field) }
fn val(e: &Element) -> String { e.clone().dyn_into::<HtmlInputElement>().map(|i| i.value()).unwrap_or_default() }
/// 다시 그려도 같은 자리인지 알아보는 이름 (id와 data-* 이름표)
fn sig(e: &Element) -> String {
    let mut v: Vec<String> = e.get_attribute_names().iter().filter_map(|n| n.as_string()).filter(|n| n == "id" || n.starts_with("data-")).map(|n| format!("{}={}", n, e.get_attribute(&n).unwrap_or_default())).collect();
    v.sort();
    format!("{}|{}|{}", e.tag_name(), typ(e), v.join("|"))
}
fn sel_of(a: &App) -> Option<String> { a.sel.clone() }

// ───── 다시 그리기 앞뒤 ─────
pub struct Held { sig: String, nth: usize, top: i32 }
/// 다시 그리기 바로 앞에서 부름
pub fn hold() -> Option<Held> {
    let e = active()?;
    let ok = match BY.with(|b| b.get()) { By::Key => true, By::Mouse => is_text(&e), By::None => false };
    if !ok || e.tag_name() == "TEXTAREA" { return None; }
    let s = sig(&e);
    let nth = same(&s).iter().position(|x| x.is_same_node(Some(&e))).unwrap_or(0);
    Some(Held { sig: s, nth, top: e.closest(".sd-pane").ok().flatten().map(|p| p.scroll_top()).unwrap_or(0) })
}
fn same(s: &str) -> Vec<Element> { PANES.split(", ").filter_map(q).flat_map(|p| qa_in(&p, "input, select, button, summary, .sw[tabindex=\"0\"]")).filter(|e| sig(e) == s).collect() }
/// 다시 그린 바로 뒤에서 부름
pub fn back(h: Option<Held>) {
    let Some(h) = h else { return };
    let v = same(&h.sig);
    let Some(e) = v.get(h.nth).or(v.first()) else { LOST.with(|l| l.set(true)); return };
    if let Some(p) = e.closest(".sd-pane").ok().flatten() { p.set_scroll_top(h.top); }
    go(e);
}
fn go(e: &Element) {
    let o = web_sys::FocusOptions::new(); o.set_prevent_scroll(true);
    let _ = he(e).focus_with_options(&o);
    if is_text(e) { if let Ok(i) = e.clone().dyn_into::<HtmlInputElement>() { i.select(); } }
    ORIG.with(|o| *o.borrow_mut() = val(e));
}
/// 값을 고치던 자리가 사라졌으면 다음에 마우스를 누를 때까지 글쇠로 칸을 지우거나 옮기지 않음
pub fn lost(e: &KeyboardEvent) -> bool { LOST.with(|l| l.get()) && !e.ctrl_key() && (matches!(e.key().as_str(), "Delete" | "Backspace") || e.key().starts_with("Arrow")) }

// ───── 숫자 칸 꾸미기 ─────
/// 숫자 칸을 셈식도 적을 수 있는 칸으로 바꾸고, 여러 칸의 값이 다르면 「여러 값」
pub fn enhance(a: &App) {
    let many = multi::targets(a).len() > 1;
    for e in PANES.split(", ").filter_map(q).flat_map(|p| qa_in(&p, "input[type=number]")) {
        let Ok(i) = e.clone().dyn_into::<HtmlInputElement>() else { continue };
        i.set_type("text"); e.set_attribute("inputmode", "decimal").ok(); e.set_attribute("autocomplete", "off").ok(); cls(&e, "nump", true);
        let Some(d) = vals::of(&e) else { continue };
        if many && vals::get(a, multi::targets(a).last().map(|s| s.as_str()).unwrap_or(""), d.id).is_some() && vals::common(a, d.id).is_none() {
            i.set_value(""); e.set_attribute("placeholder", wdock::V_MIX).ok(); cls(&e, "mix", true);
        }
    }
}
/// 값 칸의 지금 숫자 (비었으면 흐린 글씨의 처음 값)
fn cur(e: &Element) -> f64 {
    val(e).trim().parse().ok().or_else(|| vals::of(e).and_then(|d| with(|a| a.sel.clone().and_then(|k| vals::get(a, &k, d.id))).flatten()))
        .or_else(|| e.get_attribute("placeholder").and_then(|p| p.trim().parse().ok())).unwrap_or(0.0)
}
/// 값 표에 없는 칸인데 값이 여러 가지라 비어 있음 — 더하고 뺄 바탕이 없음
fn mixed(t: &Element) -> bool { vals::of(t).is_none() && val(t).trim().is_empty() && t.get_attribute("placeholder").map(|p| p.trim().parse::<f64>().is_err() && !p.is_empty()).unwrap_or(false) }
fn lim(t: &Element, n: &str) -> Option<f64> { t.get_attribute(n).and_then(|x| x.parse::<f64>().ok()) }
fn step(t: &Element) -> f64 { vals::of(t).map(|d| d.step).or(lim(t, "step")).filter(|s| *s > 0.0).unwrap_or(1.0) }
fn clamp(t: &Element, v: f64) -> f64 {
    let v = lim(t, "min").map(|l| v.max(l)).unwrap_or(v);
    vals::r2(lim(t, "max").map(|h| v.min(h)).unwrap_or(v))
}
fn mult(shift: bool, alt: bool) -> f64 { if shift { 10.0 } else if alt { 0.1 } else { 1.0 } }
fn fire(t: &Element) { let o = web_sys::EventInit::new(); o.set_bubbles(true); if let Ok(e) = web_sys::Event::new_with_event_init_dict("change", &o) { let _ = t.dispatch_event(&e); } }
/// 한 걸음 더하고 빼기 (여러 칸이면 저마다)
fn nudge(t: &Element, by: f64, chain: bool) {
    if mixed(t) { toast(wdock::V_REL); return; }
    match vals::of(t) {
        Some(d) => { with(|a| vals::apply(a, d, vals::How::By(by), chain)); }
        None => { if let Ok(i) = t.clone().dyn_into::<HtmlInputElement>() { i.set_value(&clamp(t, cur(t) + by).to_string()); } fire(t); }
    }
}

// ───── 끌어서 바꾸기 ─────
struct Pull { el: Element, d: Option<&'static vals::Fd>, x: f64, at: f64, from: Vec<(String, f64)>, was: Vec<mover::At>, one: f64, moved: bool, pid: i32 }
thread_local! { static PULL: RefCell<Option<Pull>> = const { RefCell::new(None) }; static EAT: Cell<bool> = const { Cell::new(false) }; }
/// 끌 수 있는 자리: 패널의 값 이름, 작은 도구줄의 값
fn grab(e: &PointerEvent) -> Option<(Element, Option<&'static vals::Fd>)> {
    let t = e.target().and_then(|t| t.dyn_into::<Element>().ok())?;
    if let Some(v) = t.closest("#ftb [data-dkd]").ok().flatten() { let d = vals::by_id(&data(&v, "dkd"))?; return Some((v, Some(d))); }
    if matches!(t.tag_name().as_str(), "INPUT" | "SELECT" | "BUTTON") { return None; }
    let i = t.closest("#side label.pf2").ok().flatten()?.query_selector(":scope > input.nump").ok().flatten()?;
    if i.has_attribute("disabled") { return None; }
    let d = vals::of(&i);
    if mixed(&i) { return None; }
    Some((i, d))
}
fn pull_down(e: &PointerEvent) {
    EAT.with(|x| x.set(false));
    if e.button() != 0 { return; }
    let Some((el, d)) = grab(e) else { return };
    // 모두 잠겼으면 끌기를 시작하지 않고 까닭만 (작가 12-26)
    if let Some(d) = d { if with(|a| { let ks = multi::targets(a); let no = !ks.is_empty() && ks.iter().all(|k| vals::barred(a, k, d.id)); if no { toast(super::wdock::V_LOCK); } no }).unwrap_or(false) { return; } }
    let from = d.map(|d| with(|a| multi::targets(a).into_iter().filter(|k| !vals::barred(a, k, d.id)).filter_map(|k| vals::get(a, &k, d.id).map(|v| (k, v))).collect::<Vec<_>>()).unwrap_or_default()).unwrap_or_default();
    let one = if d.is_some() { from.last().map(|f| f.1).unwrap_or(0.0) } else { cur(&el) };
    PULL.with(|p| *p.borrow_mut() = Some(Pull { el, d, x: e.client_x() as f64, at: 0.0, from, was: vec![], one, moved: false, pid: e.pointer_id() }));
}
fn pull_move(e: &PointerEvent) {
    PULL.with(|p| {
        let mut p = p.borrow_mut();
        let Some(p) = p.as_mut().filter(|p| p.pid == e.pointer_id()) else { return };
        let dx = e.client_x() as f64 - p.x;
        if !p.moved && dx.abs() < 3.0 { return; }
        let st = p.d.map(|d| d.step).unwrap_or_else(|| step(&p.el));
        let by = (dx / PX).round() * st * mult(e.shift_key(), e.alt_key());
        e.prevent_default(); e.stop_propagation();
        if p.moved && by == p.at { return; }
        if !p.moved { p.moved = true; if let Some(b) = doc().body() { cls(&b, "dkpull", true); } if let Some(d) = p.d { p.was = with(|a| { a.snap(); if vals::size(d) { inner::hold(a, &multi::targets(a)) } else { vec![] } }).unwrap_or_default(); } }
        p.at = by;
        let now = match p.d {
            Some(d) => {
                with(|a| { let ks: Vec<String> = p.from.iter().filter(|(k, v)| vals::set(a, k, d, Some(v + by))).map(|x| x.0.clone()).collect(); inner::all(a, &p.was); vals::show(a, ks); });
                vals::r2((p.one + by).clamp(d.lo, d.hi))
            }
            None => clamp(&p.el, p.one + by),
        };
        match p.el.clone().dyn_into::<HtmlInputElement>() { Ok(i) => { if !has(&p.el, "mix") { i.set_value(&now.to_string()) } } Err(_) => if let Some(b) = p.el.query_selector("b").ok().flatten() { b.set_text_content(Some(&now.to_string())) } }
    });
}
fn pull_up(cancel: bool) {
    let Some(p) = PULL.with(|p| p.borrow_mut().take()) else { return };
    if !p.moved { return; }
    EAT.with(|x| x.set(true));
    if let Some(b) = doc().body() { cls(&b, "dkpull", false); }
    if p.d.is_none() { if cancel { if let Ok(i) = p.el.clone().dyn_into::<HtmlInputElement>() { i.set_value(&p.one.to_string()); } } else { fire(&p.el); } return; }
    with(|a| {
        let ks: Vec<String> = p.from.iter().map(|x| x.0.clone()).collect();
        if cancel || p.at == 0.0 { if let Some(s) = a.undo.pop().and_then(|t| serde_json::from_str(&t).ok()) { a.s = s; } vals::show(a, ks); }
        else { a.save(); inner::tell(a, &p.was); }
        kan::draw_prop(a); edit::update_ftb(a);
    });
}

// ───── 접고 편 것 ─────
fn folds<R>(f: impl FnOnce(&mut Value) -> R) -> R {
    FOLD.with(|x| {
        let mut x = x.borrow_mut();
        let v = x.get_or_insert_with(|| serde_json::from_str(&view::get("pas-fold", "{}")).ok().filter(|v: &Value| v.is_object()).unwrap_or(json!({})));
        f(v)
    })
}
/// 고른 것의 종류 (접힘을 따로 기억하는 단위)
pub fn group(a: &App) -> &'static str {
    let ks = multi::targets(a);
    let Some(k) = ks.last() else { return "없음" };
    if ks.len() > 1 { return "여러 칸"; }
    let d = &a.s.dat.get(k).cloned().unwrap_or(Value::Null);
    if v2614::is_shape(d) && !(is_pick(&a.kind_of(k)) || a.img_of(k).is_some()) { return "도형"; }
    if sv(&d["종류"]) == "복합" || a.kind_of(k) == "mix" { return "복합"; }
    if tbl::grid_of(d).is_some() { return "표"; }
    if is_pick(&a.kind_of(k)) || a.img_of(k).is_some() { return "그림"; }
    "글"
}
fn title(d: &Element) -> Option<String> {
    if has(d, "laylist") { return None; } // 칸 목록은 제 기억이 따로 있음 (lay.rs)
    let t = d.query_selector(":scope > summary").ok().flatten()?.text_content()?;
    Some(t.split(" · ").next().unwrap_or("").split(" (").next().unwrap_or("").trim().to_string()).filter(|t| !t.is_empty())
}
pub fn fold_back(a: &App) {
    let g = group(a);
    for d in qa("#kanProp details") {
        let Some(t) = title(&d) else { continue };
        match folds(|v| v[g][&t].as_bool()) { Some(true) => { d.set_attribute("open", "").ok(); } Some(false) => { d.remove_attribute("open").ok(); } None => {} }
    }
}
fn fold_note(d: &Element) {
    let Some(t) = title(d) else { return };
    let open = !d.has_attribute("open"); // 누른 뒤의 모습
    let Some(g) = with(|a| group(a)) else { return };
    let s = folds(|v| { if !v[g].is_object() { v[g] = json!({}); } v[g][&t] = json!(open); v.to_string() });
    view::put("pas-fold", &s);
}

// ───── 글쇠 ─────
fn commit(e: &Element) { let _ = he(e).blur(); }
fn next_of(e: &Element, back: bool) -> Option<Element> {
    let p = e.closest(PANES).ok().flatten()?;
    let v: Vec<Element> = qa_in(&p, "input, select, textarea, button, summary, .sw[tabindex=\"0\"]").into_iter().filter(|x| x.is_same_node(Some(e)) || (!x.has_attribute("disabled") && he(x).offset_parent().is_some())).collect();
    let i = v.iter().position(|x| x.is_same_node(Some(e)))?;
    if back { i.checked_sub(1).and_then(|i| v.get(i).cloned()) } else { v.get(i + 1).cloned() }
}
fn on_key(e: &KeyboardEvent) {
    let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()).filter(field) else { return };
    BY.with(|b| b.set(By::Key));
    let k = e.key();
    let ctrl = e.ctrl_key() || e.meta_key();
    let clean = ORIG.with(|o| *o.borrow() == val(&t));
    let stop = || { e.prevent_default(); e.stop_propagation(); };
    if k == "Tab" && !ctrl && !e.alt_key() && !e.is_composing() {
        let Some(n) = next_of(&t, e.shift_key()) else { return };
        let s = sig(&n);
        let nth = same(&s).iter().position(|x| x.is_same_node(Some(&n))).unwrap_or(0);
        stop();
        if is_text(&t) { BY.with(|b| b.set(By::None)); commit(&t); BY.with(|b| b.set(By::Key)); }
        let v = same(&s);
        if let Some(n) = v.get(nth).or(v.first()) { go(n); n.scroll_into_view_with_scroll_into_view_options(&{ let o = web_sys::ScrollIntoViewOptions::new(); o.set_block(web_sys::ScrollLogicalPosition::Nearest); o }); }
        return;
    }
    if !is_text(&t) { return; }
    if k == "Escape" {
        stop();
        if clean { commit(&t); return; }
        if let Ok(i) = t.dyn_into::<HtmlInputElement>() { i.set_value(&ORIG.with(|o| o.borrow().clone())); i.select(); }
        return;
    }
    // 저장 · 되돌리기는 값 칸 안에서도 문서에 (고치던 글이 있으면 되돌리기는 그 글에)
    let code = e.code();
    if ctrl && (code == "KeyS" || (clean && matches!(code.as_str(), "KeyZ" | "KeyY"))) {
        if code == "KeyS" { BY.with(|b| b.set(By::None)); commit(&t); return; } // 저장은 safe::wire 한 곳에서 (한 번에 두 벌 남지 않게)
        stop();
        if code == "KeyY" || e.shift_key() { rec::redo(); } else { undo(); }
        return;
    }
    if !is_num(&t) { return; }
    // 숫자 칸에서 글자를 치면 명령어 창으로
    if clean && !ctrl && !e.alt_key() && (e.key_code() == 229 || k.chars().count() == 1 && k.chars().all(|c| c.is_alphabetic())) { commit(&t); cline::focus(); return; }
    if (k == "ArrowUp" || k == "ArrowDown") && !ctrl && has(&t, "nump") {
        stop();
        let s = sig(&t);
        let Some((sel, n)) = with(|a| (sel_of(a), a.undo.len())) else { return };
        // 적던 값이 있으면 그 값부터 넣고 거기서 한 걸음
        if !clean {
            fire(&t);
            if let Some(t) = active().filter(|t| sig(t) == s) { nudge(&t, step(&t) * mult(e.shift_key(), e.alt_key()) * if k == "ArrowUp" { 1.0 } else { -1.0 }, true); }
            return;
        }
        let chain = ARROW.with(|x| {
            let mut x = x.borrow_mut();
            let chain = x.as_ref().map(|p| p.sig == s && p.sel == sel && now_ms() - p.t < CHAIN).unwrap_or(false);
            *x = Some(Arrow { sig: s, sel, n, t: now_ms(), chain });
            chain
        });
        nudge(&t, step(&t) * mult(e.shift_key(), e.alt_key()) * if k == "ArrowUp" { 1.0 } else { -1.0 }, chain);
        return;
    }
    if (k == "ArrowUp" || k == "ArrowDown") && !ctrl {
        let s = sig(&t);
        let Some((sel, n)) = with(|a| (sel_of(a), a.undo.len())) else { return };
        ARROW.with(|x| {
            let mut x = x.borrow_mut();
            let chain = x.as_ref().map(|p| p.sig == s && p.sel == sel && now_ms() - p.t < CHAIN).unwrap_or(false);
            *x = Some(Arrow { sig: s, sel, n, t: now_ms(), chain });
        });
    }
}
/// 값이 문서에 들어가기 전: 셈식 풀기 · 최소 ~ 최대. 값 표에 있는 값은 여기서 바로 넣음 (true = 다 했음)
fn before(t: &Element) -> bool {
    if !is_num(t) { return false; }
    let Ok(i) = t.clone().dyn_into::<HtmlInputElement>() else { return false };
    let d = vals::of(t);
    let now = if d.is_some() { with(|a| a.sel.clone().and_then(|k| d.and_then(|d| vals::get(a, &k, d.id)))).flatten().unwrap_or(0.0) } else { ORIG.with(|o| o.borrow().trim().parse().unwrap_or(0.0)) };
    let Some(how) = vals::parse_in(&i.value(), now, d.map(|d| d.unit).unwrap_or("")) else { toast(wdock::V_BAD); i.set_value(&ORIG.with(|o| o.borrow().clone())); return true };
    if matches!(how, vals::How::By(_)) && d.is_none() && ORIG.with(|o| o.borrow().trim().is_empty()) && t.get_attribute("placeholder").as_deref() == Some(wdock::V_MIX) { toast(wdock::V_REL); i.set_value(""); return true; }
    let (lo, hi) = d.map(|d| (Some(d.lo), Some(d.hi))).unwrap_or((lim(t, "min"), lim(t, "max")));
    let out = |v: f64| lo.map(|l| v < l).unwrap_or(false) || hi.map(|h| v > h).unwrap_or(false);
    if let vals::How::To(Some(v)) = how { if out(v) { toast(&wdock::num_lim(lo, hi)); } }
    if let Some(d) = d {
        with(|a| vals::apply(a, d, how, false));
        if t.is_connected() { ORIG.with(|o| *o.borrow_mut() = val(t)); }
        return true;
    }
    match how { vals::How::To(Some(v)) => i.set_value(&clamp(t, v).to_string()), vals::How::By(b) => i.set_value(&clamp(t, now + b).to_string()), _ => {} }
    false
}
/// 값이 들어간 뒤: 이어 누른 ↑↓는 되돌리기 하나로
fn after(t: &Element) {
    ARROW.with(|x| {
        let x = x.borrow();
        let Some(p) = x.as_ref().filter(|p| p.chain && now_ms() - p.t < CHAIN) else { return };
        let _ = with(|a| if a.undo.len() == p.n + 1 && a.sel == p.sel { a.undo.pop(); });
    });
    if t.is_connected() && field(t) { ORIG.with(|o| *o.borrow_mut() = val(t)); }
}

pub fn wire() {
    hub::cap::<KeyboardEvent>("keydown", |e| on_key(&e));
    hub::cap::<PointerEvent>("pointerdown", |e| {
        LOST.with(|l| l.set(false));
        ARROW.with(|x| *x.borrow_mut() = None);
        let on = e.target().and_then(|t| t.dyn_into::<Element>().ok()).map(|t| field(&t)).unwrap_or(false);
        BY.with(|b| b.set(if on { By::Mouse } else { By::None }));
    });
    hub::cap::<web_sys::FocusEvent>("focusin", |e| { if let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()).filter(field) { ORIG.with(|o| *o.borrow_mut() = val(&t)); } });
    hub::cap::<web_sys::Event>("change", |e| { if let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()).filter(field) { if before(&t) { e.stop_propagation(); } } });
    // 값 이름을 끌어서 바꾸기
    hub::cap::<PointerEvent>("pointerdown", |e| pull_down(&e));
    hub::cap::<PointerEvent>("pointermove", |e| pull_move(&e));
    hub::cap::<PointerEvent>("pointerup", |_| pull_up(false));
    hub::cap::<PointerEvent>("pointercancel", |_| pull_up(true));
    hub::cap::<KeyboardEvent>("keydown", |e| if e.key() == "Escape" && PULL.with(|p| p.borrow().as_ref().map(|p| p.moved).unwrap_or(false)) { e.prevent_default(); e.stop_propagation(); pull_up(true); });
    hub::cap::<MouseEvent>("click", |e| if EAT.with(|x| x.replace(false)) { e.prevent_default(); e.stop_propagation(); });
    listen::<web_sys::Event>(win().as_ref(), "change", None, |e| { if let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) { after(&t); } });
    hub::cap::<MouseEvent>("click", |e| {
        let Some(s) = closest(&e.target(), "#kanProp summary") else { return };
        if let Some(d) = s.parent_element().filter(|d| d.tag_name() == "DETAILS") { fold_note(&d); }
    });
}
