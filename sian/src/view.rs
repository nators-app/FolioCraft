//! v2.6.16 보는 화면: 넓은 대지 · 마우스 자리 확대 · 화면 끌어 움직이기 · 어두운 화면
//! 작가 12-24: 「포토샵이나 일러스트 레이터 처럼 … 대지 편집 영역은 크게 잡아서 확대 축소시 마우스 스크롤을 잡은 지점에서 확대 축소 화면 PULL UP, PULL DOWN 가능하게」
//!             「다크모드 전환을 통합정보나 설정 패널에서 선택할수 있게」
//! - 쪽들은 #board(스크롤 상자) 안에 넓은 여백과 함께 놓임. 확대는 기준 자리 아래의 쪽 위 점을 잡아 두고, 바뀐 뒤 그 점이 같은 자리에 오게 스크롤을 맞춤
//! - 여기 값(밝기 · 휠)은 이 브라우저에만 남고 문서 · 출력에는 들어가지 않음
use super::*;
use super::words as w;
use std::cell::Cell;

pub const ZMIN: f64 = 0.1;
pub const ZMAX: f64 = 4.0;

struct Hold { el: Element, fx: f64, fy: f64, x: f64, y: f64 }
thread_local! {
    static SPACE: Cell<bool> = const { Cell::new(false) };
    /// 휠이 몰려올 때 한 화면에 한 번만 (쌓인 배율, 자리)
    static WH: Cell<Option<(f64, f64, f64)>> = const { Cell::new(None) };
    static HOLD: RefCell<Option<Hold>> = const { RefCell::new(None) };
    static BUSY: Cell<bool> = const { Cell::new(false) };
}
pub fn board() -> Option<Element> { q("#board") }
fn zin() -> Option<HtmlInputElement> { q("#z").and_then(|e| e.dyn_into().ok()) }
pub fn zoom() -> f64 { zin().and_then(|i| i.value().parse().ok()).unwrap_or(0.75) }
fn shown(el: &Element) -> bool { he(el).offset_parent().is_some() }
fn on_pages() -> bool { board().map(|b| shown(&b)).unwrap_or(false) }
pub fn center() -> (f64, f64) { board().map(|b| { let r = b.get_bounding_client_rect(); let (l, w) = field(&b); (l + w / 2.0, r.top() + b.client_height() as f64 / 2.0) }).unwrap_or((0.0, 0.0)) }

/// 화면 자리 (x, y) 아래(또는 가장 가까운) 쪽의 어느 점인지
fn hold(x: f64, y: f64) -> Option<Hold> {
    let mut best: Option<(f64, Element, web_sys::DomRect)> = None;
    for s in qa("#pages .sheet") {
        let r = s.get_bounding_client_rect();
        if r.width() < 1.0 { continue; }
        let d = (r.left() - x).max(x - r.right()).max(0.0).hypot((r.top() - y).max(y - r.bottom()).max(0.0));
        if best.as_ref().map(|b| d < b.0).unwrap_or(true) { best = Some((d, s, r)); }
    }
    let (_, el, r) = best?;
    Some(Hold { fx: (x - r.left()) / r.width(), fy: (y - r.top()) / r.height(), el, x, y })
}
fn settle(h: &Hold) {
    let Some(b) = board() else { return };
    let r = h.el.get_bounding_client_rect();
    b.set_scroll_left(b.scroll_left() + (r.left() + h.fx * r.width() - h.x).round() as i32);
    b.set_scroll_top(b.scroll_top() + (r.top() + h.fy * r.height() - h.y).round() as i32);
}
/// 배율을 z로 — 화면의 (x, y)에 있던 점은 그 자리에 그대로
pub fn zoom_to(z: f64, x: f64, y: f64) {
    let Some(i) = zin() else { return };
    let z = (z.clamp(ZMIN, ZMAX) * 1000.0).round() / 1000.0;
    if (z - zoom()).abs() < 1e-6 { return; }
    let h = hold(x, y);
    i.set_value(&format!("{}", z));
    BUSY.with(|b| b.set(true));
    if let Ok(ev) = web_sys::Event::new("input") { let _ = i.dispatch_event(&ev); }
    BUSY.with(|b| b.set(false));
    if let Some(h) = h { settle(&h); }
    with(|a| edit::update_ftb(a));
}
const STEPS: [f64; 17] = [0.1, 0.15, 0.2, 0.25, 0.33, 0.4, 0.5, 0.6, 0.75, 0.9, 1.0, 1.25, 1.5, 2.0, 2.5, 3.0, 4.0];
/// − · ＋ 단추, Ctrl + − · ＋ : 화면 가운데 기준
pub fn step(d: i32) {
    let z = zoom();
    let to = if d > 0 { STEPS.iter().find(|s| **s > z + 0.005).copied().unwrap_or(ZMAX) } else { STEPS.iter().rev().find(|s| **s < z - 0.005).copied().unwrap_or(ZMIN) };
    let (x, y) = center();
    zoom_to(to, x, y);
}
/// 페이지를 놓는 자리 (왼쪽 끝, 너비): 왼쪽 도구 상자와 오른쪽 패널을 뺀 곳. 둘은 페이지 위에 덮이므로
/// 켜졌는지와 상관없이 늘 같은 자리로 셈함 — 모드나 도구 창을 바꿔도 페이지가 좌우로 움직이지 않음
fn field(b: &Element) -> (f64, f64) {
    let r = b.get_bounding_client_rect();
    let l = doc().document_element().and_then(|r| he(&r).style().get_property_value("--ltw").ok()).and_then(|v| v.trim().trim_end_matches("px").parse::<f64>().ok()).unwrap_or(44.0);
    let l = if detach::on("ltb") { 0.0 } else { l };
    let w = r.width() - l - if detach::on("side") { 0.0 } else { dock::width() };
    if w < 320.0 { (r.left(), r.width()) } else { (r.left() + l, w) }
}
/// 지금 쪽이 화면에 다 보이게
pub fn fit_page() {
    let Some(b) = board().filter(|b| shown(b)) else { return };
    let Some(sh) = with(|a| { a.cur_visible(); a.cur }).and_then(sheet_of).filter(shown) else { return };
    let r = sh.get_bounding_client_rect();
    let z = zoom();
    let (fl, fw) = field(&b);
    let (w, h) = (fw - 36.0, b.client_height() as f64 - 64.0);
    let to = (z * (w / r.width()).min(h / r.height())).clamp(ZMIN, ZMAX);
    let (x, y) = center();
    zoom_to(to, x, y);
    let (r, br) = (sh.get_bounding_client_rect(), b.get_bounding_client_rect());
    b.set_scroll_left(b.scroll_left() + ((r.left() + r.width() / 2.0) - (fl + fw / 2.0)).round() as i32);
    b.set_scroll_top(b.scroll_top() + ((r.top() + r.height() / 2.0) - (br.top() + b.client_height() as f64 / 2.0) - 8.0).round() as i32);
}
/// 탭을 열었을 때: 보이는 첫 쪽이 위에, 좌우로는 가운데에
pub fn home() {
    let Some(b) = board().filter(shown) else { return };
    let Some(p) = qa("#pages .pwrap").into_iter().find(shown) else { return };
    let Some(pg) = q("#pages") else { return };
    let (r, br, pr) = (p.get_bounding_client_rect(), b.get_bounding_client_rect(), pg.get_bounding_client_rect());
    // 쪽들 전체의 가운데 (2쪽씩 보기면 두 쪽의 가운데)
    let mid = pr.left() + pr.width() / 2.0;
    let half = if has(&pg, "grid2") { r.width() + 13.0 } else { r.width() / 2.0 };
    let (fl, cw) = field(&b);
    let left = if half * 2.0 + 36.0 > cw { mid - half - 18.0 } else { mid - cw / 2.0 };
    b.set_scroll_left(b.scroll_left() + (left - fl).round() as i32);
    b.set_scroll_top(b.scroll_top() + (r.top() - br.top() - 16.0).round() as i32);
}

// ───────────────────────── 화면 설정 (밝기 · 휠) ─────────────────────────
pub fn get(key: &str, d: &str) -> String { win().local_storage().ok().flatten().and_then(|l| l.get_item(key).ok().flatten()).unwrap_or(d.into()) }
/// 이 브라우저에 적고, 이 PC의 화면 설정에도 곧 적게 함 (src/uiset.rs. 1.5초마다 보는 것을 기다리다 꺼지면 앞의 것이 되살아남)
pub fn put(key: &str, v: &str) {
    if let Ok(Some(l)) = win().local_storage() { let _ = l.set_item(key, v); }
    if let Ok(f) = Reflect::get(&win(), &"__pasUiNow".into()) { if let Ok(f) = f.dyn_into::<js_sys::Function>() { let _ = f.call0(&JsValue::NULL); } }
}
pub fn theme() -> String { get("pas-theme", "light") }
pub fn wheel() -> String { get("pas-wheel", "scroll") }
// v2.6.19 표시줄 크기: 작게 · 중간 · 크게 (작가 12-25 「3가지 형태로 고정하고 마우스 휠이 아닌 아이콘 클릭형으로」)
const UI_KEY: &str = "pas-ui";
const UI_VAL: [&str; 3] = ["s", "m", "l"];
const UI_K: [f64; 3] = [0.86, 1.0, 1.25];
pub fn ui_now() -> usize { let v = get(UI_KEY, "m"); UI_VAL.iter().position(|x| *x == v).unwrap_or(1) }
fn set_ui(i: usize) { put(UI_KEY, UI_VAL[i]); apply_ui(); draw(); relayout(); }
/// 브라우저 자체의 확대 배율 (전에 Ctrl+휠로 키워 둔 채여도 표시줄은 정한 크기로) — 창 바깥 너비와 화면 배율이 둘 다 맞을 때만
fn browser_zoom() -> f64 {
    let f = |v: Result<JsValue, JsValue>| v.ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
    let (o, i, d) = (f(win().outer_width()), f(win().inner_width()), win().device_pixel_ratio());
    if o < 200.0 || i < 200.0 { return 1.0; }
    let near = |x: f64, l: &[f64], t: f64| l.iter().copied().filter(|v| (x / v - 1.0).abs() < t).min_by(|a, b| (x / a - 1.0).abs().total_cmp(&(x / b - 1.0).abs()));
    let Some(z) = near(o / i, &[0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0], 0.035) else { return 1.0 };
    if near(d / z, &[1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 2.5, 3.0], 0.02).is_none() { return 1.0; }
    z
}
pub fn apply_ui() {
    let i = ui_now();
    let k = ((UI_K[i] / browser_zoom()) * 1000.0).round() / 1000.0;
    if let Some(r) = doc().document_element() { let s = he(&r).style(); if s.get_property_value("--uiz").unwrap_or_default() != k.to_string() { s.set_property("--uiz", &k.to_string()).ok(); } }
    for b in qa("#uiSeg button") { let on = data(&b, "vset") == format!("{}:{}", UI_KEY, UI_VAL[i]); cls(&b, "on", on); b.set_attribute("aria-pressed", if on { "true" } else { "false" }).ok(); }
}
/// 지금 표시줄 배율 (메뉴처럼 화면 자리를 셈해 놓는 것이 씀)
pub fn uiz() -> f64 { doc().document_element().and_then(|r| he(&r).style().get_property_value("--uiz").ok()).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| *v > 0.1).unwrap_or(1.0) }
/// 화면(body) 바로 아래에 띄우는 것의 left · top: 부르는 쪽은 화면 px를 주고, 배율을 따르는 것이면 여기서 나눔 (커져서 화면 밖으로 나가는 만큼은 안으로)
pub fn spot(el: &Element, k: &str, v: &str) -> Option<String> {
    if !matches!(k, "left" | "top") { return None; }
    let x: f64 = v.strip_suffix("px")?.parse().ok()?;
    if el.parent_element()?.tag_name() != "BODY" { return None; }
    let z: f64 = win().get_computed_style(el).ok()??.get_property_value("zoom").ok()?.parse().ok()?;
    if z <= 0.0 || (z - 1.0).abs() < 0.001 { return None; }
    let (r, (w, h)) = (el.get_bounding_client_rect(), detach::size_at(el));
    let far = if k == "left" { w - r.width() } else { h - r.height() } - 4.0;
    Some(format!("{:.1}px", if r.width() > 0.0 && x > far { far.max(4.0) } else { x } / z))
}
/// 이 자리까지 걸린 배율 (화면 px를 그 안의 px로 바꿀 때)
pub fn zoom_at(el: &Element) -> f64 { Reflect::get(el, &"currentCSSZoom".into()).ok().and_then(|v| v.as_f64()).filter(|v| *v > 0.1).unwrap_or(1.0) }
/// 표시줄 높이가 바뀐 것을 다른 곳(옆 판 · 왼쪽 도구 · 떠 있는 도구줄)에 알림
pub fn relayout() { if let Ok(ev) = web_sys::Event::new("resize") { let _ = win().dispatch_event(&ev); } }
/// 위 도구줄의 「가」 세 개
fn ui_seg() {
    if q("#uiSeg").is_some() || super::vq::print_win() { return; }
    let seg = create("div", "tg tg-ui"); seg.set_id("uiSeg");
    let h: String = (0..3).map(|i| format!(r#"<button type="button" data-vset="{}:{}" data-tip="표시줄 {} — {}" aria-label="표시줄 {}"><span class="ga g{}">가</span></button>"#, UI_KEY, UI_VAL[i], w::UI_SIZES[i], w::UI_TIP, w::UI_SIZES[i], i)).collect();
    seg.set_inner_html(&h);
    match q(".tg-end") { Some(v) => { let _ = v.parent_node().map(|p| p.insert_before(&seg, Some(&v))); } None => { if let Some(r) = q("header.top .row1") { r.append_child(&seg).ok(); } } }
}
pub fn apply_theme() {
    let t = theme();
    let dark = t == "dark" || (t == "auto" && win().match_media("(prefers-color-scheme: dark)").ok().flatten().map(|m| m.matches()).unwrap_or(false));
    if let Some(b) = doc().body() { cls(&b, "dark", dark); }
    if let Some(r) = doc().document_element() { cls(&r, "dark", dark); }
    super::theme::apply();
}
fn rows() -> String {
    let seg = |name: &str, key: &str, cur: &str, opts: &[(&str, &str)]| {
        let b: String = opts.iter().map(|(v, t)| format!(r#"<button type="button" data-vset="{}:{}" aria-pressed="{}" class="{}">{}</button>"#, key, v, *v == cur, if *v == cur { "on" } else { "" }, t)).collect();
        format!(r#"<div class="vset"><span>{}</span><div class="gdsw">{}</div></div>"#, name, b)
    };
    format!(r#"{}{}{}{}<div class="sd-note">{}</div>"#, seg(w::THEME, "pas-theme", &theme(), &w::THEMES) + &super::theme::row(), seg(w::UI_SIZE, UI_KEY, UI_VAL[ui_now()], &[(UI_VAL[0], w::UI_SIZES[0]), (UI_VAL[1], w::UI_SIZES[1]), (UI_VAL[2], w::UI_SIZES[2])]), seg(guide::NAME, guide::KEY, &guide::state(), &guide::OPTS), seg(w::WHEEL, "pas-wheel", &wheel(), &w::WHEELS), w::VIEW_NOTE)
}
/// 설정 창 「화면」과 옆 패널 「판」 두 곳을 같은 값으로. 누르던 단추의 초점은 그대로
pub fn draw() {
    let h = rows();
    let at = doc().active_element().filter(|a| a.has_attribute("data-vset"));
    for e in qa(".vsets") {
        let v = at.as_ref().filter(|a| e.contains(Some(a))).map(|a| data(a, "vset"));
        e.set_inner_html(&h);
        if let Some(b) = v.and_then(|v| e.query_selector(&format!("[data-vset=\"{}\"]", v)).ok().flatten()) { let o = web_sys::FocusOptions::new(); o.set_prevent_scroll(true); he(&b).focus_with_options(&o).ok(); }
    }
}
/// 옆 패널에 넣을 자리
pub fn panel_html() -> String { format!(r#"<details class="kdat vsd" open><summary>{}</summary><div class="vsets"></div></details>"#, w::VIEW_TITLE) }
fn typing(t: &Option<web_sys::EventTarget>) -> bool { closest(t, "input, textarea, select, [contenteditable=\"true\"]").is_some() }
pub fn size() -> (f64, f64) { let f = |v: Result<JsValue, JsValue>, d: f64| v.ok().and_then(|v| v.as_f64()).unwrap_or(d); (f(win().inner_width(), 1200.0), f(win().inner_height(), 800.0)) }
/// 스페이스를 누르고 있거나 화면을 끄는 중
pub fn panning() -> bool { space() || pan::on() }
/// 스페이스를 누르고 있는지 (화면 끌기는 pan.rs)
pub fn space() -> bool { SPACE.with(|s| s.get()) }
/// 화면 움직이기 도구 (명령어 PAN)
pub fn hold_space(on: bool) { SPACE.with(|s| s.set(on)); if !on { pan::stop(); } pan_cls(); }
fn pan_cls() { if let Some(b) = doc().body() { cls(&b, "hand", space()); } }

pub fn wire() {
    apply_theme(); ui_seg(); apply_ui(); draw();
    listen::<web_sys::Event>(win().as_ref(), "resize", None, |_| apply_ui());
    if let Ok(Some(m)) = win().match_media("(prefers-color-scheme: dark)") { listen::<web_sys::Event>(&m, "change", None, |_| apply_theme()); }
    listen::<MouseEvent>(&doc().into(), "click", None, |e| {
        let Some(b) = closest(&e.target(), "[data-vset]") else { return };
        let v = data(&b, "vset");
        if let Some((k, v)) = v.split_once(':') { put(k, v); }
        apply_theme(); draw();
        if v.starts_with(UI_KEY) { apply_ui(); relayout(); }
        if v.starts_with(guide::KEY) { guide::draw(); }
    });
    // 다른 창에서 바꾼 것도 바로
    listen::<web_sys::StorageEvent>(win().as_ref(), "storage", None, |e| { if matches!(e.key().as_deref(), Some("pas-theme" | "pas-wheel" | "pas-look")) { apply_theme(); draw(); } });
    let Some(b) = board() else { return };
    // 상자 안 스크롤을 창 스크롤처럼 알림 (떠 있는 도구줄 · 설명 풍선이 따라오게)
    listen::<web_sys::Event>(&b, "scroll", Some(true), |_| { if let Ok(ev) = web_sys::Event::new("scroll") { let _ = win().dispatch_event(&ev); } });
    // 휠: Ctrl · Alt(또는 「확대 · 축소」로 정함) = 마우스 자리 기준 확대. 그림 방식에서 그냥 굴리면 예전처럼 그림만
    hub::cap::<WheelEvent>("wheel", |e| {
        let t = e.target();
        // v2.6.19 표시줄 위에서 Ctrl+휠: 브라우저가 화면 전체를 키워 아이콘이 밀려나던 것을 막음 (표시줄 크기는 단추로)
        if closest(&t, "#board").is_none() { if e.ctrl_key() || e.meta_key() { e.prevent_default(); } return; }
        let key = e.ctrl_key() || e.alt_key() || e.meta_key();
        let on_pic = with(|a| a.mode == Mode::Img).unwrap_or(false) && closest(&t, ".blk.hasimg, .part.pimg").is_some();
        if !key && (e.shift_key() || on_pic || wheel() != "zoom") { return; }
        e.prevent_default(); e.stop_propagation();
        let u = match e.delta_mode() { 1 => 33.0, 2 => 400.0, _ => 1.0 };
        let f = (-(e.delta_y() * u).clamp(-240.0, 240.0) * if e.ctrl_key() && e.delta_y().abs() < 40.0 { 0.01 } else { 0.0015 }).exp();
        let (x, y) = (e.client_x() as f64, e.client_y() as f64);
        let old = WH.with(|w| w.replace(None));
        let first = old.is_none();
        WH.with(|w| w.set(Some((old.map(|o| o.0).unwrap_or(1.0) * f, x, y))));
        if first {
            let c = Closure::once_into_js(|| { if let Some((f, x, y)) = WH.with(|w| w.replace(None)) { zoom_to(zoom() * f, x, y); } });
            let _ = win().request_animation_frame(c.unchecked_ref());
        }
    });
    // 배율 막대: 화면 가운데 기준
    if let Some(i) = q("#z") {
        hub::cap::<web_sys::Event>("input", |e| {
            if BUSY.with(|b| b.get()) || closest(&e.target(), "#z").is_none() || !on_pages() { return; }
            let (x, y) = center();
            HOLD.with(|h| *h.borrow_mut() = hold(x, y)); // 바뀌기 전 자리
        });
        listen::<web_sys::Event>(&i, "input", None, |_| { if let Some(h) = HOLD.with(|h| h.borrow_mut().take()) { settle(&h); with(|a| edit::update_ftb(a)); } });
    }
    hub::cap::<KeyboardEvent>("keydown", |e| {
        if (e.ctrl_key() || e.meta_key()) && !e.alt_key() && !on_pages() && matches!(e.key().as_str(), "0" | "=" | "+" | "-") {
            e.prevent_default(); e.stop_propagation();
            let i = ui_now(); set_ui(match e.key().as_str() { "0" => 1, "-" => i.saturating_sub(1), _ => (i + 1).min(2) });
            return;
        }
        if typing(&e.target()) || !on_pages() || opened(&["cfm", "dlg", "gdlg"], &[]) { return; }
        if e.code() == "Space" && !e.ctrl_key() && !e.alt_key() {
            // 탭 글쇠로 단추에 와 있으면 단추 누르기로 둠
            if doc().active_element().map(|x| x.matches("button:focus-visible, summary:focus-visible, a:focus-visible").unwrap_or(false)).unwrap_or(false) { return; }
            e.prevent_default(); e.stop_propagation();
            if !SPACE.with(|s| s.replace(true)) { pan_cls(); }
            return;
        }
        if !(e.ctrl_key() || e.meta_key()) || e.alt_key() || e.shift_key() && e.key() != "+" { return; }
        match e.key().as_str() { "0" => fit_page(), "=" | "+" => step(1), "-" => step(-1), _ => return }
        e.prevent_default(); e.stop_propagation();
    });
    hub::cap::<KeyboardEvent>("keyup", |e| { if e.code() == "Space" && SPACE.with(|s| s.replace(false)) { e.prevent_default(); pan_cls(); } });
    listen::<web_sys::Event>(win().as_ref(), "blur", None, |_| { SPACE.with(|s| s.set(false)); pan_cls(); });
}
