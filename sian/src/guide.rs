//! v2.6.27 자와 안내선 — 페이지 위 · 왼쪽 자에서 끌어 내면 안내선. 칸을 끌면 안내선에 붙음 (옆 칸 끝선 붙기와 같은 길)
//! 화면 설정으로만 둠(이 컴퓨터 · 문서 이름마다). 문서 · 인쇄 · 내보내기에는 들어가지 않음
use super::*;

pub const NAME: &str = "자 · 안내선";
pub const KEY: &str = "pas-ruler";
pub const OPTS: [(&str, &str); 2] = [("off", "끔"), ("on", "켬")];
const CSS: &str = ".gdr{position:absolute;z-index:70;display:none;background-color:rgba(255,255,255,.9);background-repeat:no-repeat;touch-action:none}.sheet.cur>.gdr{display:block}.gdr.t{left:0;top:0;right:0;height:4mm;cursor:row-resize;border-bottom:.15mm solid #9AA5A8}.gdr.l{left:0;top:4mm;bottom:0;width:4mm;cursor:col-resize;border-right:.15mm solid #9AA5A8}.gdl{position:absolute;z-index:69;touch-action:none}.gdl::after{content:'';position:absolute;background:#12A5C9}.gdl.v{top:0;bottom:0;width:1.6mm;margin-left:-.8mm;cursor:col-resize}.gdl.v::after{left:.7mm;top:0;bottom:0;width:.2mm}.gdl.h{left:0;right:0;height:1.6mm;margin-top:-.8mm;cursor:row-resize}.gdl.h::after{top:.7mm;left:0;right:0;height:.2mm}.gdl.out{opacity:.25}body.prt .gdr,body.prt .gdl{display:none!important}@media print{.gdr,.gdl{display:none!important}}";

struct Drag { p: usize, v: bool, el: Element, from: Option<f64>, at: Option<f64> }
thread_local! { static DRAG: RefCell<Option<Drag>> = const { RefCell::new(None) }; static ALL: RefCell<Option<(String, Value)>> = const { RefCell::new(None) }; }

pub fn state() -> String { view::get(KEY, "off") }
fn on() -> bool { state() == "on" && !vq::print_win() }
fn key() -> String { let n = save::cur_doc_name(); let n = n.rsplit(['/', '\\']).next().unwrap_or(&n).to_string(); format!("pas-guides:{}", n) }
fn load() -> Value {
    let k = key();
    ALL.with(|a| {
        let mut a = a.borrow_mut();
        if a.as_ref().map(|x| x.0 != k).unwrap_or(true) { let v = serde_json::from_str(&view::get(&k, "{}")).ok().filter(|v: &Value| v.is_object()).unwrap_or(json!({})); *a = Some((k, v)); }
        a.as_ref().map(|x| x.1.clone()).unwrap_or(json!({}))
    })
}
fn store(v: Value) { let k = key(); view::put(&k, &v.to_string()); ALL.with(|a| *a.borrow_mut() = Some((k, v))); }
fn of(v: &Value, p: usize, ax: &str) -> Vec<f64> { v[p.to_string()][ax].as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default() }
/// 붙을 선에 안내선 더하기 (snapto)
pub fn add(p: usize, xs: &mut Vec<f64>, ys: &mut Vec<f64>) { if on() { let v = load(); xs.extend(of(&v, p, "x")); ys.extend(of(&v, p, "y")); } }

fn ruler(len: f64, tall: bool) -> String {
    let mut s = String::new();
    let mut i = 0;
    while i as f64 <= len {
        let l = if i % 10 == 0 { 2.4 } else if i % 5 == 0 { 1.5 } else { 0.8 };
        s += &if tall { format!("M{} {}h{}", 4.0 - l, i, l) } else { format!("M{} {}v{}", i, 4.0 - l, l) };
        i += 1;
    }
    let t: String = (1..=(len / 10.0) as i32).map(|n| { let m = n * 10; if tall { format!("<text x='.3' y='{}'>{}</text>", m as f64 - 0.4, m) } else { format!("<text x='{}' y='2'>{}</text>", m as f64 + 0.4, m) } }).collect();
    let (w, h) = if tall { (4.0, len) } else { (len, 4.0) };
    let svg = format!("<svg xmlns='http://www.w3.org/2000/svg' width='{w}mm' height='{h}mm' viewBox='0 0 {w} {h}'><path d='{s}' stroke='#5B686C' stroke-width='.12' fill='none'/><g font-family='sans-serif' font-size='1.9' fill='#5B686C'>{t}</g></svg>");
    format!("url(\"data:image/svg+xml;charset=utf-8,{}\")", String::from(js_sys::encode_uri_component(&svg)).replace('\'', "%27"))
}
fn put(el: &Element, v: bool, at: f64) { css(el, if v { "left" } else { "top" }, &format!("{}mm", at)); el.set_attribute("title", &format!("안내선 {:.1}mm — 끌어서 옮기고, 종이 밖으로 끌면 지움", at)).ok(); }
pub fn draw() {
    for e in qa(".gdr, .gdl") { e.remove(); }
    if !on() { return; }
    if q("#gdCss").is_none() { let s = create("style", ""); s.set_id("gdCss"); s.set_text_content(Some(CSS)); if let Some(h) = q("head") { h.append_child(&s).ok(); } }
    let (w, h) = with(|a| { let p = a.pan_eff(); (fv(&p["w"]), fv(&p["h"])) }).unwrap_or((297.0, 210.0));
    let (top, left) = (ruler(w, false), ruler(h, true));
    let all = load();
    for sh in qa("#pages .sheet[data-p]") {
        let Ok(p) = data(&sh, "p").parse::<usize>() else { continue };
        for (c, bg, off, tip) in [("gdr t", &top, "0 0", "아래로 끌면 가로 안내선"), ("gdr l", &left, "0 -4mm", "오른쪽으로 끌면 세로 안내선")] {
            let r = create("div", c); css(&r, "background-image", bg); css(&r, "background-position", off); r.set_attribute("title", tip).ok(); sh.append_child(&r).ok();
        }
        for (ax, v) in [("x", true), ("y", false)] { for at in of(&all, p, ax) { let g = create("div", if v { "gdl v" } else { "gdl h" }); g.set_attribute("data-at", &at.to_string()).ok(); put(&g, v, at); sh.append_child(&g).ok(); } }
    }
}
fn end(keep: bool) {
    let Some(d) = DRAG.with(|d| d.borrow_mut().take()) else { return };
    if keep {
        let (mut all, ax) = (load(), if d.v { "x" } else { "y" });
        let mut l = of(&all, d.p, ax);
        if let Some(f) = d.from { if let Some(i) = l.iter().position(|x| (x - f).abs() < 1e-6) { l.remove(i); } }
        if let Some(at) = d.at { if !l.iter().any(|x| (x - at).abs() < 0.05) { l.push(at); } }
        if !all[d.p.to_string()].is_object() { all[d.p.to_string()] = json!({}); }
        all[d.p.to_string()][ax] = json!(l);
        store(all);
    }
    d.el.remove();
    draw();
}
pub fn wire() {
    if vq::print_win() { return; }
    hub::cap::<web_sys::PointerEvent>("pointerdown", |e| {
        if !on() || e.button() != 0 { return; }
        let t = e.target();
        let Some(b) = closest(&t, ".gdr, .gdl") else { return };
        let Some(sh) = b.closest(".sheet[data-p]").ok().flatten() else { return };
        let Ok(p) = data(&sh, "p").parse::<usize>() else { return };
        e.stop_propagation(); e.prevent_default();
        let old = has(&b, "gdl");
        let v = if old { has(&b, "v") } else { has(&b, "l") };
        let from = if old { data(&b, "at").parse().ok() } else { None };
        let el = if old { b } else { let g = create("div", if v { "gdl v out" } else { "gdl h out" }); put(&g, v, 0.0); sh.append_child(&g).ok(); g };
        DRAG.with(|d| *d.borrow_mut() = Some(Drag { p, v, el, from, at: from }));
    });
    hub::cap::<web_sys::PointerEvent>("pointermove", |e| {
        let Some((p, v)) = DRAG.with(|d| d.borrow().as_ref().map(|d| (d.p, d.v))) else { return };
        e.stop_propagation(); e.prevent_default();
        let Some(sh) = sheet_of(p) else { return };
        let r = sh.get_bounding_client_rect();
        let at = with(|a| {
            let s = a.mm_per_px(&sh);
            let m = [(e.client_x() as f64 - r.left()) * s, (e.client_y() as f64 - r.top()) * s];
            let (lo, hi) = (m[if v { 0 } else { 1 }], if v { r.width() } else { r.height() } * s);
            if lo < 0.5 || lo > hi - 0.2 { return None; }
            let m = if e.alt_key() { m } else { snapto::point(a, p, m, false, 6.0 * s, &[]) };
            Some((m[if v { 0 } else { 1 }] * 10.0).round() / 10.0)
        }).flatten();
        snapto::clear();
        DRAG.with(|d| if let Some(d) = d.borrow_mut().as_mut() { d.at = at; cls(&d.el, "out", at.is_none()); if let Some(at) = at { put(&d.el, v, at); } });
    });
    hub::cap::<web_sys::PointerEvent>("pointerup", |e| { if DRAG.with(|d| d.borrow().is_some()) { e.stop_propagation(); end(true); } });
    hub::cap::<web_sys::PointerEvent>("pointercancel", |_| end(false));
    hub::cap::<KeyboardEvent>("keydown", |e| { if e.key() == "Escape" && DRAG.with(|d| d.borrow().is_some()) { e.stop_propagation(); end(false); } });
    // 문서 이름이 정해진 뒤에 그림
    let c = Closure::once_into_js(draw);
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 600);
}
