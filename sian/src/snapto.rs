//! 자리에 붙기 (스냅)
//! - v2.6.14 옆 칸 끝선 · 가운데 · 종이 가장자리에 붙기 (밀리미터 자리 칸) — Alt를 누르고 끌면 붙지 않음
//! - v2.6.17 그리드 스냅 = 「칸 모드」. 작가 12-24: 「그리드 적용하는 점도를 조정하는 버튼을 넣자라는게 의도, 낱개모드 기반으로 칸모드 활성화 개념이 맞을듯,
//!   캐드에도 스냅이 있듯이 우리 프로그램에서 스냅 기능을 대신하는게 칸모드인셈」
//!   바탕은 늘 낱개(자유 자리)이고, 칸 모드를 켜면 그리드 선이 끄는 칸 · 그리는 칸을 끌어당김. 세기 4단계 · 그리드 나눔 1 · 2 · 4
//! - 켜고 끔 · 세기는 이 브라우저에만 남고 문서에는 들어가지 않음
use super::*;
use super::words as w;
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Set { pub on: bool, pub lv: usize, pub div: usize, pub ob: bool }
const KEY: &str = "pas-snap";
/// 세기마다 끌어당기는 거리 (mm) — 마지막은 거리와 상관없이 가장 가까운 선
pub const REACH: [f64; 4] = [2.0, 5.0, 10.0, f64::INFINITY];
thread_local! { static NOW: Cell<Option<Set>> = const { Cell::new(None) }; }

fn parse(s: &str) -> Option<Set> {
    let v: Vec<usize> = s.split(':').map(|x| x.parse().ok()).collect::<Option<_>>()?;
    if v.len() != 4 || v[1] > 3 || ![1, 2, 4].contains(&v[2]) { return None; }
    Some(Set { on: v[0] == 1, lv: v[1], div: v[2], ob: v[3] == 1 })
}
/// 고른 적이 없으면: 낱개로 놓인 문서는 끔, 칸으로 짠 문서는 예전처럼 그리드에 딱 맞춤
pub fn init(a: &App) {
    let saved = win().local_storage().ok().flatten().and_then(|l| l.get_item(KEY).ok().flatten()).and_then(|s| parse(&s));
    let loose = a.s.mm.len() * 2 > a.s.geo.len();
    NOW.with(|n| n.set(Some(saved.unwrap_or(Set { on: !loose, lv: 3, div: 1, ob: true }))));
}
pub fn now() -> Set { NOW.with(|n| n.get()).unwrap_or(Set { on: true, lv: 3, div: 1, ob: true }) }
fn put(s: Set) {
    NOW.with(|n| n.set(Some(s)));
    if let Ok(Some(l)) = win().local_storage() { let _ = l.set_item(KEY, &format!("{}:{}:{}:{}", s.on as u8, s.lv, s.div, s.ob as u8)); }
    draw();
}
/// 예전 칸 모드와 똑같이 움직이는가 (격자 칸을 격자 단위로)
pub fn exact() -> bool { let s = now(); s.on && s.lv == 3 && s.div == 1 }
fn say(s: Set) -> String { if s.on { w::snap_on(w::SNAP_LV[s.lv]) } else { w::SNAP_OFF.into() } }

pub fn act(op: &str) {
    let mut s = now();
    match op {
        "t" => s.on = !s.on,
        "on" => s.on = true,
        "off" => s.on = false,
        "-" => { if !s.on { s.on = true; } else if s.lv == 0 { s.on = false; } else { s.lv -= 1; } }
        "+" => { if !s.on { s.on = true; s.lv = 0; } else { s.lv = (s.lv + 1).min(3); } }
        "ob" => s.ob = !s.ob,
        "fit" => { fit(false); return; }
        "fitp" => { fit(true); return; }
        x if x.starts_with("lv") => { s.on = true; s.lv = x[2..].parse().unwrap_or(3).min(3); }
        x if x.starts_with("dv") => { s.on = true; s.div = x[2..].parse().ok().filter(|d| [1, 2, 4].contains(d)).unwrap_or(1); }
        _ => return,
    }
    put(s);
    toast(&if op == "ob" { if s.ob { w::SNAP_OB_ON.to_string() } else { w::SNAP_OB_OFF.to_string() } } else { say(s) });
}

// ───────────────────────── 선 ─────────────────────────
/// 그리드 선 (왼 · 위 끝이 붙을 선, 오른 · 아래 끝이 붙을 선)
fn cuts(at: f64, len: f64, gap: f64, div: usize, lo: &mut Vec<f64>, hi: &mut Vec<f64>) {
    let w = (len - gap * (div as f64 - 1.0)) / div as f64;
    if w <= 0.5 { lo.push(at); hi.push(at + len); return; }
    for i in 0..div { let x = at + (w + gap) * i as f64; lo.push(x); hi.push(x + w); }
}
pub fn grid(a: &App, p: usize) -> [Vec<f64>; 4] {
    let d = now().div;
    let mut o = [vec![], vec![], vec![], vec![]];
    let [x0, x1, y0, y1] = &mut o;
    for c in 0..a.g.cols { cuts(a.g.x(c), a.g.ww(1), a.g.gut, d, x0, x1); }
    for r in 0..a.g.rows { let (y, h) = hd::yfix(a, p, a.g.y(r), a.g.hh(1)); cuts(y, h, a.g.rgut, d, y0, y1); }
    o
}
fn others(a: &App, p: usize, skip: &dyn Fn(&str) -> bool) -> (Vec<f64>, Vec<f64>) {
    let ph = fv(&a.plan["판"]["h"]);
    let (mut xs, mut ys) = (vec![0.0, a.g.w / 2.0, a.g.w], vec![0.0, ph / 2.0, ph]);
    for o in a.page_keys(p) {
        if skip(&o) { continue; }
        let r = handles::vis(a, &o);
        if r[2] < 0.5 && r[3] < 0.5 { continue; }
        xs.extend([r[0], r[0] + r[2] / 2.0, r[0] + r[2]]);
        ys.extend([r[1], r[1] + r[3] / 2.0, r[1] + r[3]]);
    }
    (xs, ys)
}
/// 후보 가운데 가장 가까운 선까지의 차이 (붙는 거리 안에서만)
fn near(vals: &[f64], cand: &[f64], tol: f64) -> Option<(f64, f64)> {
    let mut best: Option<(f64, f64)> = None;
    for v in vals { for c in cand { let d = c - v; if d.abs() <= tol && best.map(|b| d.abs() < b.0.abs() - 1e-6).unwrap_or(true) { best = Some((d, *c)); } } }
    best
}
/// 한 방향: 붙는 세기 안에 그리드 선이 있으면 그리드가 먼저, 없으면 옆 객체 선 (객체가 먼저면 칸이 많은 페이지에서 세기 단추가 듣지 않음). size = 오른 · 아래 끝만 움직임
fn axis(at: f64, len: f64, size: bool, ob: Option<&[f64]>, gd: Option<(&[f64], &[f64])>, tol: f64, reach: f64) -> Option<(f64, f64)> {
    let o = || ob.and_then(|c| near(&if size { vec![at + len] } else { vec![at, at + len / 2.0, at + len] }, c, tol));
    let g = || gd.and_then(|(lo, hi)| {
        if size { return near(&[at + len], &hi.iter().copied().filter(|h| *h > at + 0.5).collect::<Vec<_>>(), reach); }
        let l = near(&[at], lo, reach);
        if reach.is_infinite() { return l; } // 딱 맞춤: 예전 칸 모드처럼 왼쪽 위 기준
        let r = near(&[at + len], hi, reach);
        match (l, r) { (Some(l), Some(r)) => Some(if r.0.abs() < l.0.abs() - 1e-6 { r } else { l }), (l, r) => l.or(r) }
    });
    g().or_else(o)
}
/// 끄는 칸 k의 자리 m(고친 값) → 붙은 자리. 붙은 축은 0.5mm 반올림 대신 선에 딱 맞춤
pub fn snap(a: &App, k: &str, raw: [f64; 4], round: [f64; 4], size: bool, mates: &[(String, [f64; 4])], tol: f64) -> [f64; 4] {
    let (p, s) = (a.page_of(k), now());
    let ob = s.ob.then(|| others(a, p, &|o| o == k || mates.iter().any(|m| m.0 == o)));
    let gd = s.on.then(|| grid(a, p));
    let reach = REACH[s.lv];
    let mut m = round;
    let gx = axis(raw[0], raw[2], size, ob.as_ref().map(|o| &o.0[..]), gd.as_ref().map(|g| (&g[0][..], &g[1][..])), tol, reach);
    let gy = axis(raw[1], raw[3], size, ob.as_ref().map(|o| &o.1[..]), gd.as_ref().map(|g| (&g[2][..], &g[3][..])), tol, reach);
    let r2 = |v: f64| (v * 1000.0).round() / 1000.0;
    if let Some((d, _)) = gx { if size { m[2] = r2((raw[2] + d).max(0.5)); } else { m[0] = r2(raw[0] + d); } }
    if let Some((d, _)) = gy { if size { m[3] = r2((raw[3] + d).max(0.5)); } else { m[1] = r2(raw[1] + d); } }
    lines(p, gx.map(|g| g.1), gy.map(|g| g.1));
    m
}
/// 찍는 점 하나 (그리기 도구 · 옮기기 기준점). hi = 둘째 점(오른쪽 아래 끝)
pub fn point(a: &App, p: usize, at: [f64; 2], hi: bool, tol: f64, skip: &[String]) -> [f64; 2] {
    let s = now();
    let ob = s.ob.then(|| others(a, p, &|o| skip.iter().any(|k| k == o)));
    let gd = s.on.then(|| grid(a, p));
    let one = |v: f64, ob: Option<&[f64]>, lo: Option<&[f64]>, h: Option<&[f64]>| {
        let o = ob.and_then(|c| near(&[v], c, tol));
        let g = (if hi { h } else { lo }).and_then(|c| near(&[v], c, REACH[s.lv]));
        let r = g.or(o);
        (r.map(|r| r.1).unwrap_or((v * 2.0).round() / 2.0), r.map(|r| r.1))
    };
    let (x, gx) = one(at[0], ob.as_ref().map(|o| &o.0[..]), gd.as_ref().map(|g| &g[0][..]), gd.as_ref().map(|g| &g[1][..]));
    let (y, gy) = one(at[1], ob.as_ref().map(|o| &o.1[..]), gd.as_ref().map(|g| &g[2][..]), gd.as_ref().map(|g| &g[3][..]));
    lines(p, gx, gy);
    [x, y]
}
/// 끄는 변 하나씩: (지금 자리, 맞은편 변, 오른쪽 · 아래 변인지) → 붙은 자리. 세기 안에 그리드 선이 있으면 그리드 먼저
pub fn edge(a: &App, p: usize, x: Option<(f64, f64, bool)>, y: Option<(f64, f64, bool)>, tol: f64, k: &str) -> [Option<f64>; 2] {
    let s = now();
    let ob = s.ob.then(|| others(a, p, &|o| o == k));
    let gd = s.on.then(|| grid(a, p));
    let one = |v: Option<(f64, f64, bool)>, ob: Option<&[f64]>, g: Option<(&[f64], &[f64])>| {
        let (at, far, hi) = v?;
        let ok = |c: &[f64]| c.iter().copied().filter(|c| if hi { *c > far + 0.5 } else { *c < far - 0.5 }).collect::<Vec<_>>();
        g.and_then(|(lo, h)| near(&[at], &ok(if hi { h } else { lo }), REACH[s.lv])).or_else(|| ob.and_then(|c| near(&[at], &ok(c), tol))).map(|r| r.1)
    };
    let gx = one(x, ob.as_ref().map(|o| &o.0[..]), gd.as_ref().map(|g| (&g[0][..], &g[1][..])));
    let gy = one(y, ob.as_ref().map(|o| &o.1[..]), gd.as_ref().map(|g| (&g[2][..], &g[3][..])));
    lines(p, gx, gy);
    [gx, gy]
}
fn lines(p: usize, x: Option<f64>, y: Option<f64>) {
    clear();
    if let Some(sh) = sheet_of(p) {
        for (g, v) in [(x, true), (y, false)] {
            let Some(at) = g else { continue };
            let i = create("i", if v { "gline v" } else { "gline h" });
            css(&i, if v { "left" } else { "top" }, &format!("{}mm", at));
            sh.append_child(&i).ok();
        }
    }
}
pub fn clear() { for i in qa(".gline") { i.remove(); } }

/// 이미 놓인 칸을 지금 세기로 그리드에 맞춤 (고른 칸 · 지금 페이지 모두) — 세기 안쪽에 선이 없는 변은 그대로
fn fit(page: bool) {
    with(|a| {
        if page { a.cur_visible(); }
        let ks: Vec<String> = if page { a.page_keys(a.cur) } else { multi::targets(a) };
        if ks.is_empty() { toast(w::PICK_FIRST); return; }
        let s = now();
        a.snap();
        if s.lv == 3 && s.div == 1 {
            let (n, lk) = v269::grid_put(a, &ks, true);
            if n == 0 { a.undo.pop(); toast(if lk > 0 { w::lock_move_toast("잠김") } else { w::SNAP_FIT_NONE }); return; }
            a.render_all(); a.save(); kan::draw_prop(a); toast(&w::snap_fit(n)); return;
        }
        let mut n = 0;
        for k in &ks {
            if hub::lock_of(&a.s, k, a.page_of(k)) != "자유" { continue; }
            let g = grid(a, a.page_of(k));
            let r = v269::seen(a, k);
            let ax = |at: f64, len: f64, lo: &[f64], hi: &[f64]| {
                let l = near(&[at], lo, REACH[s.lv]).map(|v| v.1).unwrap_or(at);
                let e = near(&[at + len], &hi.iter().copied().filter(|h| *h > l + 0.5).collect::<Vec<_>>(), REACH[s.lv]).map(|v| v.1).unwrap_or(at + len);
                if e - l < 0.5 { (at, len) } else { (l, e - l) }
            };
            // 가는 선(높이나 너비가 거의 0)은 굵어지지 않게 자리만
            let one = |at: f64, len: f64, lo: &[f64], hi: &[f64]| if len < 1.0 { (near(&[at], lo, REACH[s.lv]).map(|v| v.1).unwrap_or(at), len) } else { ax(at, len, lo, hi) };
            let (x, ww) = one(r[0], r[2], &g[0], &g[1]);
            let (y, hh) = one(r[1], r[3], &g[2], &g[3]);
            let m = [x, y, ww, hh].map(|v| (v * 1000.0).round() / 1000.0);
            if m.iter().zip(&r).all(|(p, q)| (p - q).abs() < 0.005) { continue; }
            let gg = v269::snap(a, m);
            a.s.mm.insert(k.clone(), m); a.s.geo.insert(k.clone(), gg); n += 1;
        }
        if n == 0 { a.undo.pop(); toast(w::SNAP_FIT_NONE); return; }
        a.render_all(); a.save(); kan::draw_prop(a); toast(&w::snap_fit(n));
    });
}

// ───────────────────────── 단추 ─────────────────────────
pub fn draw() {
    let s = now();
    if let Some(b) = doc().body() { cls(&b, "nosnap", !s.on); }
    if let Some(b) = q("#snapBox") {
        if b.child_element_count() == 0 {
            b.set_inner_html(&format!(r#"<button type="button" data-sn="t" class="snt" title="{}">{}<span>{}</span></button><button type="button" data-sn="-" title="{}">−</button><span class="snv" role="status"></span><button type="button" data-sn="+" title="{}">＋</button><button type="button" id="snapMore" title="{}">{}</button>"#,
                w::SNAP_TIP, look::svg("grid"), w::SNAP, w::SNAP_LESS, w::SNAP_MORE, w::SNAP_SET, look::svg("chev")));
        }
        if let Some(t) = b.query_selector(".snt").ok().flatten() { cls(&t, "on", s.on); t.set_attribute("aria-pressed", if s.on { "true" } else { "false" }).ok(); }
        if let Some(v) = b.query_selector(".snv").ok().flatten() { v.set_text_content(Some(if s.on { w::SNAP_LV[s.lv] } else { w::SNAP_FREE })); }
    }
    for b in qa(".ltb [data-act=\"snap\"]") { cls(&b, "on", s.on); }
    if let Some(p) = q("#snapPop") {
        let seg = |pre: &str, cur: usize, o: &[(usize, &str)]| o.iter().map(|(v, t)| format!(r#"<button type="button" data-sn="{}{}" class="{}">{}</button>"#, pre, v, if s.on && *v == cur { "on" } else { "" }, t)).collect::<String>();
        let lv: Vec<(usize, &str)> = w::SNAP_LV.iter().enumerate().map(|(i, t)| (i, *t)).collect();
        p.set_inner_html(&format!(r#"<div class="sph">{}</div><div class="gdsw">{}</div><div class="spn">{}</div><div class="sph">{}</div><div class="gdsw">{}</div><label class="spc"><input type="checkbox" data-sn="ob"{}> {}</label><div class="spb"><button type="button" class="sdbtn" data-sn="fit">{}</button><button type="button" class="sdbtn" data-sn="fitp">{}</button></div>"#,
            w::SNAP_T1, seg("lv", s.lv, &lv), w::SNAP_N1, w::SNAP_T2, seg("dv", s.div, &w::SNAP_DIV), if s.ob { " checked" } else { "" }, w::SNAP_OB, w::SNAP_FIT, w::SNAP_FITP));
    }
}
pub fn wire() {
    let _ = with(|a| init(a));
    if let Some(r) = q("header.top .row1") {
        let s = create("span", "seg"); s.set_id("snapBox");
        let at = q("#mView").and_then(|m| m.closest(".seg").ok().flatten()).and_then(|m| if m.parent_node().map(|p| p.is_same_node(Some(r.as_ref()))).unwrap_or(false) { m.next_sibling() } else { m.parent_element().and_then(|p| p.next_sibling()) });
        let host = at.as_ref().and_then(|n| n.parent_node()).unwrap_or(r.clone().into());
        host.insert_before(&s, at.as_ref()).ok();
    }
    let p = create("div", ""); p.set_id("snapPop"); doc().body().unwrap().append_child(&p).ok();
    draw();
    listen::<MouseEvent>(&doc().into(), "click", None, |e| {
        let t = e.target();
        if closest(&t, "#snapMore").is_some() {
            if let (Some(p), Some(b)) = (q("#snapPop"), q("#snapBox")) {
                let on = !has(&p, "on"); cls(&p, "on", on);
                let r = b.get_bounding_client_rect();
                css(&p, "left", &format!("{}px", r.left().min(win().inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(1200.0) - 320.0).max(4.0))); css(&p, "top", &format!("{}px", r.bottom() + 6.0));
            }
            return;
        }
        if let Some(b) = closest(&t, "[data-sn]") { act(&data(&b, "sn")); return; }
        if closest(&t, "#snapPop").is_none() { if let Some(p) = q("#snapPop.on") { cls(&p, "on", false); } }
    });
    // F9는 acts::on_key 한 곳에서 (여기서도 받으면 한 번 눌러 두 번 바뀜)
}

#[cfg(test)]
mod t { use super::*;
    #[test] fn picks_nearest() { assert_eq!(near(&[10.0, 20.0], &[10.9, 20.4, 40.0], 1.0).unwrap().1, 20.4); assert!(near(&[10.0], &[12.0], 1.0).is_none()); }
    #[test] fn strength() {
        let (lo, hi) = (vec![0.0, 34.0, 68.0], vec![30.0, 64.0, 98.0]);
        let g = Some((&lo[..], &hi[..]));
        // 약하게(2mm): 3mm 떨어진 선에는 안 붙고, 보통(5mm)에는 붙음
        assert!(axis(37.0, 20.0, false, None, g, 1.0, 2.0).is_none());
        assert_eq!(axis(37.0, 20.0, false, None, g, 1.0, 5.0).unwrap().1, 34.0);
        // 딱 맞춤: 멀어도 가장 가까운 왼쪽 선
        assert_eq!(axis(50.0, 20.0, false, None, g, 1.0, f64::INFINITY).unwrap().1, 34.0);
        // 세기 안에 그리드 선이 있으면 옆 객체가 더 가까워도 그리드 먼저, 세기 밖이면 옆 객체
        assert_eq!(axis(37.0, 20.0, false, Some(&[37.5]), g, 1.0, 5.0).unwrap().1, 34.0);
        assert_eq!(axis(37.0, 20.0, false, Some(&[37.5]), g, 1.0, 2.0).unwrap().1, 37.5);
        // 크기: 오른쪽 끝이 붙음
        assert_eq!(axis(34.0, 27.0, true, None, g, 1.0, 5.0).unwrap().1, 64.0);
    }
    #[test] fn halves() { let (mut l, mut h) = (vec![], vec![]); cuts(0.0, 30.0, 4.0, 2, &mut l, &mut h); assert_eq!((l, h), (vec![0.0, 17.0], vec![13.0, 30.0])); }
    #[test] fn setting() { assert_eq!(parse("1:2:4:0"), Some(Set { on: true, lv: 2, div: 4, ob: false })); assert_eq!(parse("1:9:1:1"), None); assert_eq!(parse(""), None); }
}
