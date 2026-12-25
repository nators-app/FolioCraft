//! v2.6.20 칸 끌기 — 옮기기 · 크기 (칸 모드에서 칸을 누르고 끄는 일)
//! - 누르면 그 칸이 골라짐. 4픽셀 넘게 움직여야 끌기로 봄 (손이 떨려 자리가 바뀌지 않게)
//! - 되돌리기 기록은 정말 움직였을 때 한 번만. 제자리로 돌아오면 아무 일도 없던 것으로
//! - 다른 페이지 위로 끌면 놓일 자리를 보여 주고, 놓으면 그 페이지로 옮김 (여러 칸 · 그룹은 서로의 자리 · 앞뒤 · 그룹을 지킨 채)
//! - 페이지 밖으로 끌어도 적어도 5mm는 페이지에 남음
//! - 끄는 중 Esc · Ctrl+Z · 오른쪽 단추 · 창을 벗어남 = 취소 (처음 자리로)
use super::*;
use super::words as w;
use std::cell::Cell;

/// 칸 하나의 처음 자리: 격자 자리 · 저장된 mm 자리(없을 수 있음) · 자리 mm · 돌린 각도 · 돌린 뒤 보이는 네모 · 꾸밈 · (크기를 바꿀 때만) 자료 · 서식 글
#[derive(Clone)]
pub struct At { pub k: String, pub g: [i64; 4], m: Option<[f64; 4]>, pub r: [f64; 4], pub rot: f64, vis: [f64; 4], pub sty: Option<Value>, pub dat: Option<Value>, pub rt: Option<Value> }
pub struct Mv {
    /// 끄는 칸(잡은 칸) 처음 자리 · 함께 움직이는 칸들
    pub lead: At, pub mates: Vec<At>,
    pub p: usize,
    /// 누른 자리: 화면 픽셀 · 페이지 위 mm
    x: f64, y: f64, pub grab: [f64; 2],
    size: bool, pub grid: bool, moved: bool,
    /// 잡은 손잡이 (칸을 옮기는 중이면 없음)
    hnd: Option<handles::Hd>,
    /// 페이지 높이 mm
    ph: f64,
    /// 다른 페이지에 놓을 때: 페이지 · 움직일 mm · 움직일 격자 칸
    to: Option<(usize, [f64; 2], [i64; 2])>,
}
impl Mv {
    /// 크기를 바꾸는 중 (손잡이 커서를 그대로 둠)
    pub fn sizing(&self) -> bool { self.size }
    /// 다른 페이지 위에 있는지
    pub fn away(&self) -> bool { self.to.is_some() }
}
const START: f64 = 4.0;
/// 페이지 안에 적어도 이만큼은 남김 (mm)
const KEEP: f64 = 5.0;
thread_local! { static EAT: Cell<bool> = const { Cell::new(false) }; }

fn half(v: f64) -> f64 { (v * 2.0).round() / 2.0 }
fn r3(v: f64) -> f64 { (v * 1000.0).round() / 1000.0 }
/// 움직일 거리 d를, 칸들(시작, 길이)이 모두 0..len 안에 KEEP만큼은 남게 줄임. 이미 밖에 있던 칸은 더 나가지만 않게
fn hold(d: f64, at: &[(f64, f64)], len: f64) -> f64 {
    let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
    for (x, n) in at { let keep = KEEP.min(*n); lo = lo.max((keep - x - n).min(0.0)); hi = hi.min((len - keep - x).max(0.0)); }
    d.min(hi).max(lo)
}
fn hold_i(d: i64, at: &[(i64, i64)], len: i64) -> i64 {
    let (mut lo, mut hi) = (i64::MIN, i64::MAX);
    for (x, n) in at { lo = lo.max((-x).min(0)); hi = hi.min((len - n - x).max(0)); }
    d.min(hi).max(lo)
}
/// 화면 자리 → 그 페이지 위 mm (숨은 페이지면 None)
fn on_sheet(a: &App, sh: &Element, x: f64, y: f64) -> Option<[f64; 2]> {
    let r = sh.get_bounding_client_rect();
    if r.width() < 1.0 { return None; }
    let s = a.g.w / r.width();
    Some([(x - r.left()) * s, (y - r.top()) * s])
}
/// 마우스 아래 페이지 (아래쪽에 잠깐 뜬 알림은 없는 셈).
/// v2.6.27 용지 밖으로 나가 보이는 칸은 건너뛰고, 그 자리에 용지가 실제로 있는 페이지
fn page_under(x: f64, y: f64) -> Option<Element> {
    let v = doc().elements_from_point(x as f32, y as f32);
    let sheet = |e: &Element| e.closest(".sheet[data-p]").ok().flatten();
    let inside = |s: &Element| { let r = s.get_bounding_client_rect(); x >= r.left() && x <= r.right() && y >= r.top() && y <= r.bottom() };
    let top = (0..v.length()).filter_map(|i| v.get(i).dyn_into::<Element>().ok()).find(|e| !has(e, "toast") && sheet(e).map(|s| inside(&s)).unwrap_or(true))?;
    sheet(&top)
}
pub fn at(a: &App, k: &str) -> At { At { k: k.into(), g: a.s.geo.get(k).copied().unwrap_or([0, 1, 0, 1]), m: a.s.mm.get(k).copied(), r: v269::seen(a, k), rot: handles::deg_of(a, k), vis: handles::vis(a, k), sty: a.s.sty.get(k).cloned(), dat: None, rt: None } }

/// 칸 모드에서 칸 k를 누름. rz = 크기 손잡이
pub fn down(a: &mut App, k: &str, sh: &Element, x: f64, y: f64, rz: bool) -> bool {
    if !a.s.geo.contains_key(k) { return false; }
    let Some(grab) = on_sheet(a, sh, x, y) else { return false };
    // v2.6.16 그룹 칸을 누르면 그룹 전체를 고르고 함께 끎 (안으로 들어갔으면 그 칸만)
    let u = grp::unit(a, k);
    let t = multi::targets(a);
    if !u.iter().all(|x| t.contains(x)) { grp::pick(a, k); }
    let size = rz && u.len() < 2;
    let mates: Vec<At> = if size { vec![] } else { multi::mates(a, k).iter().map(|(x, _)| at(a, x)).collect() };
    let lead = if size { inner::at(a, k) } else { at(a, k) };
    // 「딱 맞춤」이고 모두 격자 칸이면 격자 단위로 (격자에서 빠지지 않게). v2.6.17 그 밖에는 자유 자리에서 끎 — 붙는 것은 snapto가 맡음
    let many = multi::targets(a).len() > 1;
    let grid = (snapto::exact() || (size && many)) && lead.m.is_none() && mates.iter().all(|m| m.m.is_none());
    let ph = fv(&a.pan_eff()["h"]);
    a.drag = Some(Drag::Move(Mv { p: a.page_of(k), lead, mates, x, y, grab, size, grid, moved: false, hnd: None, ph, to: None }));
    true
}
/// 고른 칸들의 손잡이를 누름
pub fn down_handle(a: &mut App, k: &str, ks: &[String], x: f64, y: f64, hnd: handles::Hd) {
    let p = a.page_of(k);
    let Some(grab) = sheet_of(p).and_then(|s| on_sheet(a, &s, x, y)) else { return };
    let mates: Vec<At> = ks.iter().filter(|x| x.as_str() != k).map(|x| if hnd.rot { at(a, x) } else { inner::at(a, x) }).collect();
    let lead = if hnd.rot { at(a, k) } else { inner::at(a, k) };
    let grid = snapto::exact() && lead.m.is_none() && mates.is_empty();
    a.drag = Some(Drag::Move(Mv { p, lead, mates, x, y, grab, size: true, grid, moved: false, hnd: Some(hnd), ph: 0.0, to: None }));
}

fn put(a: &mut App, o: &At) {
    a.s.geo.insert(o.k.clone(), o.g);
    match o.m { Some(m) => { a.s.mm.insert(o.k.clone(), m); } None => { a.s.mm.remove(&o.k); } }
    if a.s.sty.get(&o.k) != o.sty.as_ref() {
        match &o.sty { Some(s) => { a.s.sty.insert(o.k.clone(), s.clone()); } None => { a.s.sty.remove(&o.k); } }
        if let Some(e) = blk(&o.k) { css(&e, "transform", &if o.rot == 0.0 { String::new() } else { format!("rotate({}deg)", o.rot) }); kan::apply_sty(a, &o.k, &e); }
    }
    inner::back(a, o);
    a.geo(&o.k); a.place(&o.k);
}
/// 모든 칸을 처음 자리로
fn back(a: &mut App, v: &Mv) {
    for o in v.mates.iter().chain([&v.lead]) { put(a, o); }
    a.overlaps(); note::draw(a);
}
fn ghost(a: &App, v: &Mv, p2: usize, d: [f64; 2], g: [i64; 2]) {
    edit::mv_ghost_clear();
    let Some(sh) = sheet_of(p2) else { return };
    for o in v.mates.iter().filter(|o| a.page_of(&o.k) == v.p).chain([&v.lead]) {
        let r = if v.grid { let (y, h) = hd::yfix(a, p2, a.g.y(o.g[2] + g[1]), a.g.hh(o.g[3])); [a.g.x(o.g[0] + g[0]), y, o.r[2], h] } else { [o.r[0] + d[0], o.r[1] + d[1], o.r[2], o.r[3]] };
        let e = create("div", "mvghost");
        for (k, x) in [("left", r[0]), ("top", r[1]), ("width", r[2]), ("height", r[3])] { css(&e, k, &format!("{}mm", x)); }
        if o.k == v.lead.k { e.set_text_content(Some(w::MV_HERE)); }
        sh.append_child(&e).ok();
    }
}

pub fn drag(a: &mut App, e: &PointerEvent) {
    let Some(Drag::Move(mut v)) = a.drag.take() else { return };
    step(a, &mut v, e.client_x() as f64, e.client_y() as f64, e.alt_key(), e.shift_key());
    // v2.6.21 크기를 바꾸면 안의 표 · 글도 (Ctrl = 글자까지)
    if v.size && v.moved && v.hnd.map(|h| !h.rot).unwrap_or(true) { for o in v.mates.iter().chain([&v.lead]) { inner::go(a, o, e.ctrl_key() || e.meta_key()); } }
    a.drag = Some(Drag::Move(v));
    handles::draw(a);
}
fn step(a: &mut App, v: &mut Mv, x: f64, y: f64, alt: bool, shift: bool) {
    if !v.moved {
        if (x - v.x).hypot(y - v.y) < START { return; }
        a.snap();
        v.moved = true;
        if let Some(f) = q("#ftb") { cls(&f, "on", false); }
    }
    let home = sheet_of(v.p);
    // 다른 페이지 위: 그 페이지에 놓일 자리를 보여 줌
    if !v.size {
        if let Some((sh, p2)) = page_under(x, y).and_then(|s| { let p = data(&s, "p").parse::<usize>().ok()?; Some((s, p)) }).filter(|s| s.1 != v.p && !page_under(v.x, v.y).map(|g| g.is_same_node(Some(&s.0))).unwrap_or(false)) {
            let Some(m) = on_sheet(a, &sh, x, y) else { return };
            if v.to.is_none() { back(a, v); snapto::clear(); }
            let ks: Vec<&At> = v.mates.iter().filter(|o| a.page_of(&o.k) == v.p).chain([&v.lead]).collect();
            let (d, g) = if v.grid {
                let dy = hd::unfix_y(a, p2, m[1]) - hd::unfix_y(a, v.p, v.grab[1]);
                let (c, r) = (((m[0] - v.grab[0]) / (a.g.cw + a.g.gut)).round() as i64, (dy / (a.g.rh + a.g.rgut)).round() as i64);
                ([0.0; 2], [hold_i(c, &ks.iter().map(|o| (o.g[0], o.g[1])).collect::<Vec<_>>(), a.g.cols), hold_i(r, &ks.iter().map(|o| (o.g[2], o.g[3])).collect::<Vec<_>>(), a.g.rows)])
            } else {
                ([hold(half(m[0] - v.grab[0]), &ks.iter().map(|o| (o.vis[0], o.vis[2])).collect::<Vec<_>>(), a.g.w), hold(half(m[1] - v.grab[1]), &ks.iter().map(|o| (o.vis[1], o.vis[3])).collect::<Vec<_>>(), v.ph)], [0; 2])
            };
            if v.to != Some((p2, d, g)) { v.to = Some((p2, d, g)); ghost(a, v, p2, d, g); }
            return;
        }
        if v.to.take().is_some() { edit::mv_ghost_clear(); }
    }
    let Some((m, s)) = home.as_ref().and_then(|h| Some((on_sheet(a, h, x, y)?, a.mm_per_px(h)))) else { return };
    let (mut dx, mut dy) = (m[0] - v.grab[0], m[1] - v.grab[1]);
    if let Some(h) = v.hnd { handles::step(a, v, h, dx, dy, s, alt, shift); return; }
    // Shift를 누른 채 옮기면 가로 · 세로 한 방향으로만
    let axis = if shift && !v.size { Some(if dx.abs() >= dy.abs() { 1 } else { 0 }) } else { None };
    if axis == Some(1) { dy = 0.0; } else if axis == Some(0) { dx = 0.0; }
    if v.grid { step_grid(a, v, dx, dy); return; }
    let (k, m0) = (v.lead.k.clone(), v.lead.r);
    let ms: Vec<(String, [f64; 4])> = v.mates.iter().map(|o| (o.k.clone(), o.r)).collect();
    let still = dx == 0.0 && dy == 0.0;
    let to = |a: &App, raw: [f64; 4], m: [f64; 4]| if alt || still { snapto::clear(); m } else { snapto::snap(a, &k, raw, m, v.size, &ms, (6.0 * s).min(2.0)) };
    let m = if v.size {
        // 움직인 거리만 0.5mm씩 (처음 숫자의 끝자리는 그대로). 가는 선은 굵어지지 않게, 끌지 않은 쪽은 그대로
        let thin = [m0[2] < 2.0 && m0[3] >= 2.0, m0[3] < 2.0 && m0[2] >= 2.0];
        let round = [m0[0], m0[1], (m0[2] + half(dx)).max(m0[2].min(2.0)), (m0[3] + half(dy)).max(m0[3].min(2.0))];
        let mut m = to(a, [m0[0], m0[1], m0[2] + dx, m0[3] + dy], round);
        if thin[0] || dx.abs() < 3.0 * s { m[2] = m0[2]; }
        if thin[1] || dy.abs() < 3.0 * s { m[3] = m0[3]; }
        m
    } else {
        // 돌린 칸은 보이는 끝이 붙게
        let b = v.lead.vis;
        let m = to(a, [b[0] + dx, b[1] + dy, b[2], b[3]], [b[0] + half(dx), b[1] + half(dy), b[2], b[3]]);
        let all: Vec<&At> = v.mates.iter().chain([&v.lead]).collect();
        let hx = hold(m[0] - b[0], &all.iter().map(|o| (o.vis[0], o.vis[2])).collect::<Vec<_>>(), a.g.w);
        let hy = hold(m[1] - b[1], &all.iter().map(|o| (o.vis[1], o.vis[3])).collect::<Vec<_>>(), v.ph);
        // 붙기가 고정한 방향을 건드리지 않게
        [r3(m0[0] + if axis == Some(0) { 0.0 } else { hx }), r3(m0[1] + if axis == Some(1) { 0.0 } else { hy }), m0[2], m0[3]]
    };
    if a.s.mm.get(&k) == Some(&m) { return; }
    multi::put_mm(a, &k, m); a.geo(&k); a.place(&k);
    if !v.size { for (x, r) in &ms { multi::put_mm(a, x, [r3(r[0] + m[0] - m0[0]), r3(r[1] + m[1] - m0[1]), r[2], r[3]]); a.geo(x); a.place(x); } }
    a.overlaps(); note::draw(a);
}
fn step_grid(a: &mut App, v: &Mv, dx: f64, dy: f64) {
    let (c, r) = ((dx / (a.g.cw + a.g.gut)).round() as i64, (dy / (a.g.rh + a.g.rgut)).round() as i64);
    let o = v.lead.g;
    if v.size {
        let g = [o[0], (o[1] + c).min(a.g.cols - o[0]).max(1), o[2], (o[3] + r).min(a.g.rows - o[2]).max(1)];
        if a.s.geo.get(&v.lead.k) != Some(&g) { a.s.geo.insert(v.lead.k.clone(), g); a.geo(&v.lead.k); a.place(&v.lead.k); a.overlaps(); }
        return;
    }
    let all: Vec<&At> = v.mates.iter().chain([&v.lead]).collect();
    let c = hold_i(c, &all.iter().map(|o| (o.g[0], o.g[1])).collect::<Vec<_>>(), a.g.cols);
    let r = hold_i(r, &all.iter().map(|o| (o.g[2], o.g[3])).collect::<Vec<_>>(), a.g.rows);
    if a.s.geo.get(&v.lead.k) == Some(&[o[0] + c, o[1], o[2] + r, o[3]]) { return; }
    for x in all { a.s.geo.insert(x.k.clone(), [x.g[0] + c, x.g[1], x.g[2] + r, x.g[3]]); a.geo(&x.k); a.place(&x.k); }
    a.overlaps(); note::draw(a);
}

pub fn up(a: &mut App, v: Mv) {
    edit::mv_ghost_clear(); snapto::clear();
    let k = v.lead.k.clone();
    if !v.moved && v.hnd.is_some() { return; }
    if !v.moved { grp::pick(a, &k); return; } // 움직이지 않았으면 고르기만
    if let Some((p2, d, g)) = v.to {
        let lv = hub::lock_of(&a.s, "", p2);
        if lv != "자유" { a.undo.pop(); edit::update_ftb(a); toast(w::lock_move_toast(lv)); return; }
        let ks: Vec<At> = v.mates.iter().filter(|o| a.page_of(&o.k) == v.p).chain([&v.lead]).cloned().collect();
        let (n, new, last) = (ks.len(), to_page(a, v.p, p2, &ks, d, g, v.grid), k);
        let last = new.iter().find(|x| x.0 == last).map(|x| x.1.clone()).unwrap_or(last);
        a.commit();
        multi::set_in(a, new.into_iter().map(|x| x.1).collect(), &last);
        toast(&w::mv_done(n));
        return;
    }
    // 제자리로 돌아왔으면 없던 일로 (격자 칸이 mm 자리로 바뀐 채 남지 않게)
    let near = |a: &App, o: &At| a.s.sty.get(&o.k) == o.sty.as_ref() && v269::seen(a, &o.k).iter().zip(&o.r).all(|(p, q)| (p - q).abs() < 0.0015);
    let same = if v.hnd.is_some() { v.mates.iter().chain([&v.lead]).all(|o| near(a, o)) } else if v.grid { a.s.geo.get(&k) == Some(&v.lead.g) } else { a.s.mm.get(&k).map(|m| m.iter().zip(&v.lead.r).all(|(p, q)| (p - q).abs() < 0.0005)).unwrap_or(true) };
    if same { back(a, &v); a.undo.pop(); edit::update_ftb(a); return; }
    if v.hnd.is_some() { a.render_some(v.mates.iter().chain([&v.lead]).map(|o| o.k.clone()).collect()); }
    if let Some(el) = blk(&k) { cls(&el, "edited", a.edited(&k)); }
    if !v.mates.is_empty() || a.s.dat.get(&k).map(note::is_lead).unwrap_or(false) { a.commit(); } else { a.save(); }
    kan::draw_prop(a);
    edit::update_ftb(a);
    if v.size { inner::tell(a, &v.mates.iter().chain([&v.lead]).cloned().collect::<Vec<_>>()); }
}
/// 칸들을 다른 페이지로 — 쌓인 차례 · 서로의 자리 · 그룹을 지킴. (옛 이름, 새 이름)
fn to_page(a: &mut App, p: usize, p2: usize, ks: &[At], d: [f64; 2], g: [i64; 2], grid: bool) -> Vec<(String, String)> {
    let st = a.stack(p);
    let mut ks: Vec<&At> = ks.iter().collect();
    ks.sort_by_key(|o| st.iter().position(|x| *x == o.k).unwrap_or(usize::MAX));
    let taken: HashSet<String> = a.page_keys(p2).iter().filter_map(|k| grp::name_of(a, k)).collect();
    let mut gs: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut out = vec![];
    for o in ks {
        let gp = grp::name_of(a, &o.k);
        let nk = a.move_to_page(&o.k, p2, o.g[0] + g[0], o.g[2] + g[1]);
        if grid { a.s.mm.remove(&nk); } else { multi::put_mm(a, &nk, [r3(o.r[0] + d[0]), r3(o.r[1] + d[1]), o.r[2], o.r[3]]); }
        // 꺾쇠가 가리키는 곳도 함께
        let e = if grid { let n = v269::seen(a, &nk); [n[0] - o.r[0], n[1] - o.r[1]] } else { d };
        if let Some(l) = a.s.dat.get_mut(&nk).filter(|l| note::is_lead(l)) { if let Some(ps) = l.get_mut("끝").and_then(|x| x.as_array_mut()) { for t in ps { *t = json!([r3(fv(&t[0]) + e[0]), r3(fv(&t[1]) + e[1])]); } } }
        if let Some(n) = gp { gs.entry(n).or_default().push(nk.clone()); }
        out.push((o.k.clone(), nk));
    }
    for (n, v) in gs.into_iter().filter(|x| x.1.len() > 1) {
        let n = if taken.contains(&n) { grp::fresh_name(a) } else { n };
        for k in &v { grp::set_name(a, k, Some(&n)); }
    }
    out
}

/// 끄는 중이면 처음 자리로 되돌리고 끝냄
pub fn cancel(a: &mut App) -> bool {
    if !matches!(a.drag, Some(Drag::Move(_))) { return false; }
    let Some(Drag::Move(v)) = a.drag.take() else { return false };
    edit::mv_ghost_clear(); snapto::clear();
    if v.moved { back(a, &v); a.undo.pop(); edit::update_ftb(a); }
    true
}
fn on() -> bool { with(|a| matches!(a.drag, Some(Drag::Move(_)))).unwrap_or(false) }
fn stop() -> bool { with(cancel).unwrap_or(false) }
/// 다른 듣기들보다 먼저 불러야 함 (끄는 동안의 글쇠를 먼저 받음)
pub fn wire() {
    handles::wire();
    hub::cap::<PointerEvent>("pointerdown", |e| {
        EAT.with(|x| x.set(false));
        if e.button() == 0 && handles::down(&e) { e.prevent_default(); e.stop_immediate_propagation(); return; }
        if e.button() != 0 || closest(&e.target(), "#board .blk[data-k]").is_none() { return; }
        // 누르는 순간 고른 칸이 바뀌므로, 패널에서 쓰던 값을 먼저 마무리
        let Some(x) = doc().active_element().and_then(|x| x.dyn_into::<HtmlElement>().ok()) else { return };
        let inside = e.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok()).map(|t| x.contains(Some(&t))).unwrap_or(false);
        if !inside && matches!(x.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT") { let _ = x.blur(); }
    });
    hub::cap::<PointerEvent>("pointermove", |e| {
        // 오른쪽 단추를 함께 누르거나, 놓은 것을 놓친 때
        // 가운데 단추(화면 끌기)를 잘못 함께 누른 것은 그대로 이어 끎
        if !on() || e.buttons() & 3 == 1 { return; }
        if stop() { EAT.with(|x| x.set(e.buttons() & 2 != 0)); e.stop_immediate_propagation(); }
    });
    hub::cap::<MouseEvent>("contextmenu", |e| { if EAT.with(|x| x.replace(false)) || stop() { e.prevent_default(); e.stop_immediate_propagation(); } });
    // 마지막으로 움직인 뒤에 화면이 굴러갔을 수 있으므로, 놓는 순간의 화면으로 자리를 한 번 더 셈
    hub::cap::<PointerEvent>("pointerup", |e| { if e.is_trusted() && e.button() == 0 && on() { with(|a| drag(a, &e)); } });
    hub::cap::<PointerEvent>("pointercancel", |_| { stop(); });
    hub::cap::<web_sys::Event>("blur", |e| { if e.target().map(|t| t.is_instance_of::<web_sys::Window>()).unwrap_or(false) { stop(); } });
    hub::cap::<KeyboardEvent>("keydown", |e| {
        if !on() { return; }
        let k = e.key();
        // 함께 누르는 글쇠와 F9(붙기 켜고 끄기) 같은 것은 그대로
        if matches!(k.as_str(), "Shift" | "Control" | "Alt" | "Meta") || (k.len() > 1 && k.starts_with('F')) { return; }
        stop(); e.prevent_default(); e.stop_immediate_propagation();
    });
    // 작은 칸에서는 × 와 손잡이가 칸을 덮지 않게
    listen::<PointerEvent>(&doc().into(), "pointerover", None, |e| {
        if let Some(b) = closest(&e.target(), ".blk[data-k]") { let r = b.get_bounding_client_rect(); let (w, h) = (r.width() < 40.0, r.height() < 28.0); cls(&b, "tiny", w || h); }
    });
}

#[cfg(test)]
mod t { use super::*;
    #[test] fn stays() {
        assert_eq!(hold(500.0, &[(10.0, 50.0)], 420.0), 405.0);
        assert_eq!(hold(-500.0, &[(10.0, 50.0)], 420.0), -55.0);
        assert_eq!(hold(500.0, &[(10.0, 50.0), (300.0, 20.0)], 420.0), 115.0);
        assert_eq!(hold(500.0, &[(0.0, 0.5)], 297.0), 296.5);
        assert_eq!(hold(10.0, &[(430.0, 20.0)], 420.0), 0.0); // 이미 밖이면 더 나가지 않음
    }
    #[test] fn grid_stays() { assert_eq!(hold_i(9, &[(0, 4), (6, 3)], 12), 3); assert_eq!(hold_i(3, &[(0, 10)], 8), 0); assert_eq!(hold_i(-3, &[(0, 10)], 8), 0); }
}
