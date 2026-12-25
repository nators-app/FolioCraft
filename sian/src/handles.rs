//! v2.6.20 고른 칸의 손잡이 — 여덟 손잡이로 크기, 위쪽 동그란 손잡이로 돌리기
//! - 화면 배율과 상관없이 늘 같은 크기. 문서 · 인쇄 · PDF에는 들어가지 않음 (#hnd 하나, #board 안)
//! - 돌린 칸은 돌린 방향으로 늘어나고, 잡은 쪽의 반대편은 제자리
//! - 여러 칸 · 그룹은 네 모서리로 비율 그대로 함께 (글자 크기 · 가는 선의 굵기는 그대로)
//! - Shift = 비율 그대로(돌리기는 15도씩) · Alt = 붙지 않음. 끌기 · 취소 · 되돌리기는 mover.rs와 함께 씀
use super::*;
use super::mover::{At, Mv};
use super::words as w;

/// 잡은 손잡이: 가로 · 세로 방향 (-1 · 0 · 1), 돌리기면 rot
#[derive(Clone, Copy)]
pub struct Hd { x: f64, y: f64, pub rot: bool }
thread_local! { static SEEN: RefCell<String> = const { RefCell::new(String::new()) }; }

fn half(v: f64) -> f64 { (v * 2.0).round() / 2.0 }
fn r3(v: f64) -> f64 { (v * 1000.0).round() / 1000.0 }
fn turned(x: f64, y: f64, deg: f64) -> (f64, f64) { let (s, c) = deg.to_radians().sin_cos(); (x * c - y * s, x * s + y * c) }
pub fn deg_of(a: &App, k: &str) -> f64 { v269::sty_opt(a, k).and_then(|s| s["rot"].as_f64()).unwrap_or(0.0) }
/// 돌린 네모를 바르게 둘러싸는 네모
pub fn around(m: [f64; 4], deg: f64) -> [f64; 4] {
    if deg == 0.0 { return m; }
    let (s, c) = deg.to_radians().sin_cos();
    let (s, c) = (if s.abs() < 1e-9 { 0.0 } else { s.abs() }, if c.abs() < 1e-9 { 0.0 } else { c.abs() });
    let (ww, hh) = (m[2] * c + m[3] * s, m[2] * s + m[3] * c);
    [m[0] + (m[2] - ww) / 2.0, m[1] + (m[3] - hh) / 2.0, ww, hh]
}
/// 화면에 보이는 네모 (돌린 칸은 돌린 뒤) mm
pub fn vis(a: &App, k: &str) -> [f64; 4] { around(v269::seen(a, k), deg_of(a, k)) }
/// 용지 밖으로 조금이라도 나갔는지
pub fn outside(a: &App, k: &str) -> bool { let r = vis(a, k); r[0] < -0.2 || r[1] < -0.2 || r[0] + r[2] > a.g.w + 0.2 || r[1] + r[3] > a.g.h + 0.2 }
/// v2.6.27 밖으로 나간 칸에 data-o, 그런 칸이 있는 페이지에 data-out — 편집 화면에서 그 페이지만 용지 밖까지 보임 (시안틀.html)
pub fn mark_out(a: &App, k: &str, el: &Element) {
    let out = outside(a, k);
    if out == el.has_attribute("data-o") { return; }
    if out { el.set_attribute("data-o", "").ok(); } else { el.remove_attribute("data-o").ok(); }
    if let Some(sh) = el.closest(".sheet").ok().flatten() { mark_sheet(&sh); }
}
fn mark_sheet(sh: &Element) {
    if sh.query_selector(":scope > .blk[data-o]:not(.gone):not(.lyoff)").ok().flatten().is_some() { sh.set_attribute("data-out", "").ok(); } else { sh.remove_attribute("data-out").ok(); }
}
/// 그리기 뒤: 칸이 빠졌거나 옮겨 간 페이지의 표시를 맞춤
pub fn sync_out() {
    for sh in qa("#pages .sheet[data-out]") { mark_sheet(&sh); }
    for b in qa("#pages .sheet:not([data-out]) > .blk[data-o]") { if let Some(sh) = b.parent_element() { mark_sheet(&sh); } }
}
fn union(rs: impl Iterator<Item = [f64; 4]>) -> [f64; 4] {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for r in rs { b = [b[0].min(r[0]), b[1].min(r[1]), b[2].max(r[0] + r[2]), b[3].max(r[1] + r[3])]; }
    [b[0], b[1], b[2] - b[0], b[3] - b[1]]
}
/// 크기를 (w, h)로 — 잡은 쪽(hx, hy)의 반대편은 제자리
fn resized(m: [f64; 4], deg: f64, hx: f64, hy: f64, ww: f64, hh: f64) -> [f64; 4] {
    let (ox, oy) = turned(hx * (ww - m[2]) / 2.0, hy * (hh - m[3]) / 2.0, deg);
    [m[0] + m[2] / 2.0 + ox - ww / 2.0, m[1] + m[3] / 2.0 + oy - hh / 2.0, ww, hh]
}
fn thin(m: [f64; 4]) -> [bool; 2] { [m[2] < 2.0 && m[3] >= 2.0, m[3] < 2.0 && m[2] >= 2.0] }

// ───────────────────────── 그리기 ─────────────────────────
/// 고른 것에 맞춰 손잡이를 다시 놓음
pub fn draw(a: &App) {
    let Some(bd) = q("#board") else { return };
    let host = match q("#hnd") { Some(h) => h, None => { let h = create("div", ""); h.set_id("hnd"); bd.append_child(&h).ok(); h } };
    let ks = multi::targets(a);
    let editing = doc().active_element().and_then(|x| x.dyn_into::<HtmlElement>().ok()).map(|x| x.is_content_editable()).unwrap_or(false);
    let moving = matches!(&a.drag, Some(Drag::Move(m)) if m.away());
    let sheet = ks.first().map(|k| a.page_of(k)).filter(|p| ks.iter().all(|k| a.page_of(k) == *p && hub::lock_of(&a.s, k, *p) == "자유")).and_then(sheet_of);
    let Some(sh) = sheet.filter(|_| a.mode == Mode::Blk && a.placing.is_none() && !editing && !moving) else { cls(&host, "on", false); return };
    let (r, b) = (sh.get_bounding_client_rect(), bd.get_bounding_client_rect());
    if r.width() < 1.0 { cls(&host, "on", false); return; }
    let u = r.width() / a.g.w;
    let one = ks.len() == 1;
    let (m, deg) = if one { (v269::seen(a, &ks[0]), deg_of(a, &ks[0])) } else { (union(ks.iter().map(|k| vis(a, k))), 0.0) };
    let (pw, ph) = (m[2] * u, m[3] * u);
    // 작은 칸은 손잡이가 칸을 덮지 않게 바깥으로 띄움
    let pad = |v: f64| if v < 40.0 { 9.0 } else { 0.0 };
    let t = if one { thin(m) } else { [false; 2] };
    let (px, py) = (if t[1] { 0.0 } else { pad(pw) }, if t[0] { 0.0 } else { pad(ph) });
    let mut set: Vec<(i8, i8)> = vec![];
    if !t[0] && !t[1] { set.extend([(-1, -1), (1, -1), (1, 1), (-1, 1)]); }
    if one && !t[1] && (pw >= 40.0 || t[0]) { set.extend([(0, -1), (0, 1)]); }
    if one && !t[0] && (ph >= 40.0 || t[1]) { set.extend([(1, 0), (-1, 0)]); }
    let sig = format!("{:?}|{}", set, (deg / 45.0).round() as i64 % 8);
    if data(&host, "sig") != sig {
        let mut h = String::from(r#"<div class="hf">"#);
        for (x, y) in &set {
            let c = ["ew", "nwse", "ns", "nesw"][(((*y as f64).atan2(*x as f64).to_degrees() + deg) / 45.0).round().rem_euclid(4.0) as usize % 4];
            h += &format!(r#"<i class="hk" data-h="{},{}" title="{}" style="left:{}%;top:{}%;cursor:{}-resize"></i>"#, x, y, if one { w::HD_SIZE } else { w::HD_SIZE_N }, (x + 1) * 50, (y + 1) * 50, c);
        }
        h += &format!(r#"<i class="hk hr" data-h="r" title="{}"></i></div>"#, w::HD_ROT);
        host.set_inner_html(&h);
        host.set_attribute("data-sig", &sig).ok();
    }
    for (p, v) in [("left", b.left()), ("top", b.top()), ("width", bd.client_width() as f64), ("height", bd.client_height() as f64)] { css(&host, p, &format!("{}px", v)); }
    if let Some(f) = host.first_element_child() {
        let (x, y) = (r.left() - b.left() + m[0] * u - px, r.top() - b.top() + m[1] * u - py);
        for (p, v) in [("left", x), ("top", y), ("width", pw + 2.0 * px), ("height", ph + 2.0 * py)] { css(&f, p, &format!("{:.2}px", v)); }
        css(&f, "transform", &if deg == 0.0 { "none".to_string() } else { format!("rotate({}deg)", deg) });
    }
    cls(&host, "on", true);
    SEEN.with(|s| *s.borrow_mut() = place_sig(&r, &b));
}
fn place_sig(r: &web_sys::DomRect, b: &web_sys::DomRect) -> String { format!("{:.1} {:.1} {:.1} {:.1} {:.1} {:.1}", r.left(), r.top(), r.width(), b.left(), b.top(), b.width()) }

// ───────────────────────── 끌기 ─────────────────────────
/// 손잡이를 누름 (mover::wire의 가장 먼저 듣는 자리에서). 손잡이가 아니면 false
pub fn down(e: &PointerEvent) -> bool {
    let Some(h) = closest(&e.target(), "#hnd .hk") else { return false };
    if view::panning() { return false; }
    let v = data(&h, "h");
    let hd = if v == "r" { Hd { x: 0.0, y: -1.0, rot: true } } else {
        let mut it = v.split(',').filter_map(|x| x.parse::<f64>().ok());
        let (Some(x), Some(y)) = (it.next(), it.next()) else { return false };
        Hd { x, y, rot: false }
    };
    with(|a| {
        let ks = multi::targets(a);
        let Some(k) = a.sel.clone().filter(|k| ks.contains(k)).or_else(|| ks.first().cloned()) else { return };
        mover::down_handle(a, &k, &ks, e.client_x() as f64, e.client_y() as f64, hd);
        if let Some(b) = q("#board") { b.set_pointer_capture(e.pointer_id()).ok(); }
    });
    true
}
/// 격자 칸을 격자 단위로 늘리는 중인지 (딱 맞춤 · 돌리지 않은 칸 하나)
fn by_grid(v: &Mv, shift: bool) -> bool { v.grid && !shift && v.lead.rot == 0.0 }
/// 누른 자리에서 (dx, dy)mm 움직인 만큼 크기 · 돌리기. s = 1픽셀의 mm
pub fn step(a: &mut App, v: &Mv, h: Hd, dx: f64, dy: f64, s: f64, alt: bool, shift: bool) {
    let all: Vec<At> = v.mates.iter().chain([&v.lead]).cloned().collect();
    snapto::clear();
    if h.rot { turn_by(a, v, &all, dx, dy, alt, shift); }
    else if all.len() > 1 { together(a, &all, h, dx, dy); }
    else if by_grid(v, shift) { grid_size(a, &v.lead, h, dx, dy); }
    else { one_size(a, v, h, dx, dy, s, alt, shift); }
    a.overlaps(); note::draw(a);
}
fn set(a: &mut App, k: &str, m: [f64; 4]) { multi::put_mm(a, k, m.map(r3)); a.geo(k); a.place(k); }
fn one_size(a: &mut App, v: &Mv, h: Hd, dx: f64, dy: f64, s: f64, alt: bool, shift: bool) {
    let (o, deg) = (&v.lead, v.lead.rot);
    let m0 = o.r;
    let (mut lx, mut ly) = turned(dx, dy, -deg);
    let t = thin(m0);
    // 모서리를 옆으로만 끌 때 다른 쪽이 조금씩 바뀌지 않게
    if !shift { if lx.abs() < 3.0 * s { lx = 0.0; } if ly.abs() < 3.0 * s { ly = 0.0; } }
    let (lo_w, lo_h) = (m0[2].min(2.0), m0[3].min(2.0));
    let (mut ww, mut hh) = (m0[2], m0[3]);
    if shift && !t[0] && !t[1] && m0[2] > 0.0 && m0[3] > 0.0 {
        let (fx, fy) = (1.0 + h.x * lx / m0[2], 1.0 + h.y * ly / m0[3]);
        let f = if h.y == 0.0 || (h.x != 0.0 && (fx - 1.0).abs() > (fy - 1.0).abs()) { fx } else { fy };
        let f = f.max(lo_w / m0[2]).max(lo_h / m0[3]);
        ww = m0[2] * f; hh = m0[3] * f;
    } else {
        if h.x != 0.0 && !t[0] { ww = (m0[2] + half(h.x * lx)).max(lo_w); }
        if h.y != 0.0 && !t[1] { hh = (m0[3] + half(h.y * ly)).max(lo_h); }
        if !alt && deg == 0.0 {
            let x = (h.x != 0.0 && lx != 0.0 && !t[0]).then(|| if h.x > 0.0 { (m0[0] + m0[2] + lx, m0[0], true) } else { (m0[0] + lx, m0[0] + m0[2], false) });
            let y = (h.y != 0.0 && ly != 0.0 && !t[1]).then(|| if h.y > 0.0 { (m0[1] + m0[3] + ly, m0[1], true) } else { (m0[1] + ly, m0[1] + m0[3], false) });
            let to = snapto::edge(a, v.p, x, y, (6.0 * s).min(2.0), &o.k);
            if let (Some(e), Some((_, f, _))) = (to[0], x) { ww = (e - f).abs().max(lo_w); }
            if let (Some(e), Some((_, f, _))) = (to[1], y) { hh = (e - f).abs().max(lo_h); }
        }
    }
    set(a, &o.k, resized(m0, deg, h.x, h.y, ww, hh));
}
fn grid_size(a: &mut App, o: &At, h: Hd, dx: f64, dy: f64) {
    let (c, r) = ((dx / (a.g.cw + a.g.gut)).round() as i64, (dy / (a.g.rh + a.g.rgut)).round() as i64);
    let one = |at: i64, n: i64, d: i64, h: f64, len: i64| if h > 0.0 { (at, (n + d).min(len - at).max(1)) } else if h < 0.0 { let d = d.max(-at).min(n - 1); (at + d, n - d) } else { (at, n) };
    let ((x, n), (y, m)) = (one(o.g[0], o.g[1], c, h.x, a.g.cols), one(o.g[2], o.g[3], r, h.y, a.g.rows));
    a.s.geo.insert(o.k.clone(), [x, n, y, m]); a.geo(&o.k); a.place(&o.k);
}
/// 여러 칸: 잡은 모서리의 맞은편을 두고 비율로
fn together(a: &mut App, all: &[At], h: Hd, dx: f64, dy: f64) {
    let b = union(all.iter().map(|o| around(o.r, o.rot)));
    let (ax, ay) = (if h.x > 0.0 { b[0] } else { b[0] + b[2] }, if h.y > 0.0 { b[1] } else { b[1] + b[3] });
    let (vx, vy) = (h.x * b[2], h.y * b[3]);
    let f = (((vx + dx) * vx + (vy + dy) * vy) / (vx * vx + vy * vy).max(0.01)).max(0.05);
    for o in all {
        let t = thin(o.r);
        let (ww, hh) = (if t[0] { o.r[2] } else { (o.r[2] * f).max(0.2) }, if t[1] { o.r[3] } else { (o.r[3] * f).max(0.2) });
        let (cx, cy) = (ax + (o.r[0] + o.r[2] / 2.0 - ax) * f, ay + (o.r[1] + o.r[3] / 2.0 - ay) * f);
        set(a, &o.k, [cx - ww / 2.0, cy - hh / 2.0, ww, hh]);
    }
}
fn turn_by(a: &mut App, v: &Mv, all: &[At], dx: f64, dy: f64, alt: bool, shift: bool) {
    let b = if all.len() == 1 { v.lead.r } else { union(all.iter().map(|o| around(o.r, o.rot))) };
    let (cx, cy) = (b[0] + b[2] / 2.0, b[1] + b[3] / 2.0);
    let at = |x: f64, y: f64| (y - cy).atan2(x - cx).to_degrees();
    let base = if all.len() == 1 { v.lead.rot } else { 0.0 };
    let to = base + at(v.grab[0] + dx, v.grab[1] + dy) - at(v.grab[0], v.grab[1]);
    let near = (to / 45.0).round() * 45.0;
    let to = if shift { (to / 15.0).round() * 15.0 } else if !alt && (to - near).abs() < 2.0 { near } else { to.round() };
    let d = to - base;
    for o in all {
        let r = (o.rot + d).rem_euclid(360.0);
        let r = if r > 180.0 { r - 360.0 } else { r };
        kan::sty_set(a, &o.k, "rot", if r.abs() < 0.001 { Value::Null } else { json!(r3(r)) });
        if let Some(e) = blk(&o.k) { css(&e, "transform", &if r.abs() < 0.001 { String::new() } else { format!("rotate({}deg)", r3(r)) }); mark_out(a, &o.k, &e); }
        if all.len() > 1 {
            let (x, y) = turned(o.r[0] + o.r[2] / 2.0 - cx, o.r[1] + o.r[3] / 2.0 - cy, d);
            set(a, &o.k, [cx + x - o.r[2] / 2.0, cy + y - o.r[3] / 2.0, o.r[2], o.r[3]]);
        }
    }
}

pub fn wire() {
    let again = |_: web_sys::Event| { with(|a| draw(a)); };
    for ev in ["scroll", "resize"] { listen::<web_sys::Event>(win().as_ref(), ev, None, again); }
    for ev in ["focusin", "focusout"] { listen::<web_sys::Event>(&doc().into(), ev, None, |_| {
        // 글 고치기를 시작하고 끝낸 뒤의 모습으로
        let c = Closure::once_into_js(|| { with(|a| draw(a)); });
        let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 0);
    }); }
    // 첫 누름에 나온 손잡이가 글을 덮어도, 두 번 누르기는 그 아래 칸이 받음
    hub::cap::<MouseEvent>("dblclick", |e| {
        // 끌기가 포인터를 잡아 대상이 판으로 오므로 누른 자리의 요소로 봄
        if doc().element_from_point(e.client_x() as f32, e.client_y() as f32).and_then(|t| t.closest("#hnd .hk").ok().flatten()).is_none() { return; }
        e.stop_propagation(); e.prevent_default();
        let (x, y) = (e.client_x(), e.client_y());
        let c = Closure::once_into_js(move || {
            let Some(host) = q("#hnd") else { return };
            cls(&host, "on", false);
            if let Some(t) = doc().element_from_point(x as f32, y as f32) {
                let i = web_sys::MouseEventInit::new();
                i.set_bubbles(true); i.set_cancelable(true); i.set_client_x(x); i.set_client_y(y); i.set_detail(2);
                if let Ok(ev) = MouseEvent::new_with_mouse_event_init_dict("dblclick", &i) { let _ = t.dispatch_event(&ev); }
            }
            with(|a| draw(a));
        });
        let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 0);
    });
    // 옆 패널을 접거나 펴서 종이가 움직인 때
    listen::<PointerEvent>(&doc().into(), "pointermove", None, |e| {
        if e.buttons() != 0 || q("#hnd.on").is_none() { return; }
        with(|a| {
            let (Some(sh), Some(b)) = (multi::targets(a).first().and_then(|k| sheet_of(a.page_of(k))), q("#board")) else { return };
            let s = place_sig(&sh.get_bounding_client_rect(), &b.get_bounding_client_rect());
            if SEEN.with(|x| *x.borrow() != s) { draw(a); }
        });
    });
}

#[cfg(test)]
mod t { use super::*;
    fn corner(m: [f64; 4], deg: f64, x: f64, y: f64) -> (f64, f64) { let (a, b) = turned(x * m[2] / 2.0, y * m[3] / 2.0, deg); (m[0] + m[2] / 2.0 + a, m[1] + m[3] / 2.0 + b) }
    #[test] fn other_side_stays() {
        for deg in [0.0, 30.0, 90.0, -45.0, 180.0] { for (x, y) in [(1.0, 1.0), (-1.0, 1.0), (0.0, -1.0), (-1.0, 0.0)] {
            let m = [10.0, 20.0, 60.0, 30.0];
            let n = resized(m, deg, x, y, 80.0, 25.0);
            let (p, q) = (corner(m, deg, -x, -y), corner(n, deg, -x, -y));
            assert!((p.0 - q.0).abs() < 1e-9 && (p.1 - q.1).abs() < 1e-9);
        } }
    }
    #[test] fn box_around() { let r = around([0.0, 0.0, 40.0, 20.0], 90.0); assert!(r.iter().zip([10.0, -10.0, 20.0, 40.0]).all(|(p, q)| (p - q).abs() < 1e-9)); }
}
