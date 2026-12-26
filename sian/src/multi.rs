//! 여러 칸 고르기 (E5) — Shift / Ctrl 누르고 칸 누르기로 더하고 빼기
//! 맞춤(왼 · 가운데 · 오른 · 위 · 가운데 · 아래) · 같은 간격(가로 · 세로) · 같은 크기 · 패널에서 고친 꾸밈은 고른 칸 모두에
//! 잠긴 칸은 누르기 · 끌기 전에 막고 알려 줌
use super::*;
use std::cell::Cell;

thread_local! {
    static MSEL: RefCell<Vec<String>> = RefCell::new(Vec::new());
    static ADDING: Cell<bool> = Cell::new(false);
}
fn list() -> Vec<String> { MSEL.with(|m| m.borrow().clone()) }
fn put(v: Vec<String>) { MSEL.with(|m| *m.borrow_mut() = v); }

/// 칸 하나를 (Shift 없이) 고르면 여러 칸 고르기는 풀림
pub fn on_select(_k: &str) { if !ADDING.with(|a| a.get()) { clear(); } }
pub fn clear() { put(Vec::new()); for e in qa(".blk.msel") { cls(&e, "msel", false); } }
/// 패널 · 단추가 바꿀 칸들 (여러 칸이면 모두, 아니면 고른 칸 하나)
pub fn targets(a: &App) -> Vec<String> {
    let m: Vec<String> = list().into_iter().filter(|k| a.live(k) && a.s.geo.contains_key(k)).collect();
    if m.len() > 1 { return m; }
    a.sel.clone().filter(|k| a.live(k) && a.s.geo.contains_key(k)).into_iter().collect()
}
pub fn marks(a: &App) {
    let m = list();
    let on = m.len() > 1;
    grp::marks(a); lyr::soon();
    for e in qa(".blk.msel") { let k = data(&e, "k"); if !(on && m.contains(&k) && a.live(&k)) { cls(&e, "msel", false); } }
    if on { for k in m.iter().filter(|k| a.live(k)) { if let Some(e) = blk(k) { cls(&e, "msel", true); } } }
}
fn select_keep(a: &mut App, k: &str) {
    ADDING.with(|x| x.set(true));
    a.select(k);
    ADDING.with(|x| x.set(false));
    marks(a);
}
/// 여러 칸을 고른 것으로 (last = 패널에 보일 칸)
pub fn set_in(a: &mut App, ks: Vec<String>, last: &str) {
    let ks: Vec<String> = ks.into_iter().filter(|k| a.live(k)).collect();
    put(if ks.len() > 1 { ks } else { Vec::new() });
    select_keep(a, last);
}
pub fn set_many(ks: Vec<String>) {
    with(|a| {
        if a.mode == Mode::View { a.set_mode(Mode::Blk); }
        let ks: Vec<String> = ks.into_iter().filter(|k| a.live(k)).collect();
        let ks = grp::expand(a, &ks);
        let Some(last) = ks.last().cloned() else { return };
        put(if ks.len() > 1 { ks } else { Vec::new() });
        select_keep(a, &last);
    });
}
fn toggle(a: &mut App, k: &str) {
    let mut m = list();
    if m.is_empty() { if let Some(s) = a.sel.clone().filter(|s| a.live(s) && s != k) { m.push(s); } }
    // 그룹은 통째로 더하고 뺌 (v2.6.16)
    let u = grp::unit(a, k);
    if m.iter().any(|x| x == k) { m.retain(|x| !u.contains(x)); } else { for x in u { if !m.contains(&x) { m.push(x); } } }
    match m.len() {
        0 => { put(Vec::new()); }
        1 => { let one = m[0].clone(); put(Vec::new()); a.select(&one); marks(a); }
        _ => { let last = if m.contains(&k.to_string()) { k.to_string() } else { m.last().cloned().unwrap() }; put(m); select_keep(a, &last); }
    }
}

/// 패널 맨 위 (여러 칸일 때)
pub fn panel_html(a: &App) -> String {
    let ks = targets(a);
    if ks.len() < 2 { return String::new(); }
    let b = |op: &str, lab: &str, tip: &str| format!(r#"<button class="sdbtn" data-ma="{}" title="{}">{}</button>"#, op, tip, lab);
    format!(r#"<div class="kpmulti"><div class="kp-h"><b>고른 칸 {}개</b><small>Shift · Ctrl 누르고 칸을 누르면 더하고 뺌 · 아래 꾸밈은 모두에</small></div>
<div class="kp-sec">맞춤 <small>맨 나중에 고른 칸은 그대로</small></div>
<div class="pg2 seg3">{}{}{}</div><div class="pg2 seg3">{}{}{}</div>
<div class="kp-sec">간격 · 크기</div>
<div class="pg2">{}{}</div><div class="pg2">{}{}{}</div>
<div class="kp-sec">{}</div><div class="pg2">{}{}</div><div class="pg2">{}</div>
<div class="pg2"><button class="sdbtn" data-ma="none">하나만 고르기</button></div></div>"#,
        ks.len(),
        b("l", "왼쪽", "왼쪽 끝을 맞춤"), b("c", "가운데", "가로 가운데를 맞춤"), b("r", "오른쪽", "오른쪽 끝을 맞춤"),
        b("t", "위", "위 끝을 맞춤"), b("m", "가운데", "세로 가운데를 맞춤"), b("b", "아래", "아래 끝을 맞춤"),
        b("gx", "같은 간격 (가로)", "왼쪽 끝 칸과 오른쪽 끝 칸 사이를 같은 간격으로"), b("gy", "같은 간격 (세로)", "위 끝 칸과 아래 끝 칸 사이를 같은 간격으로"),
        b("sw", "같은 너비", "맨 나중에 고른 칸의 너비로"), b("sh", "같은 높이", "맨 나중에 고른 칸의 높이로"), b("ss", "같은 크기", "맨 나중에 고른 칸의 크기로"),
        super::words::GP_TITLE, b("group", super::words::GP_DO, super::words::GP_DO_TIP), b("ungroup", super::words::GP_UNDO, super::words::GP_UNDO_TIP), b("reg", super::words::REG_DO, super::words::REG_DO_TIP))
}

/// 맞춤 · 간격 · 크기 (격자 단위)
pub fn arrange(a: &mut App, op: &str) {
    let ks = targets(a);
    if ks.len() < 2 { return; }
    let refk = a.sel.clone().filter(|k| ks.contains(k)).unwrap_or_else(|| ks[ks.len() - 1].clone());
    let (cols, rows) = (a.g.cols, a.g.rows);
    // v2.6.14 밀리미터 자리 칸이 섞이면 mm로 맞춤
    if ks.iter().any(|k| a.s.mm.contains_key(k) || handles::deg_of(a, k) != 0.0) { arrange_mm(a, op, &ks, &refk); return; }
    a.snap();
    let gs: Vec<[i64; 4]> = ks.iter().map(|k| a.s.geo[k]).collect();
    let r = a.s.geo[&refk];
    let mut out = gs.clone();
    match op {
        "l" => { for g in out.iter_mut() { g[0] = r[0]; } }
        "r" => { for g in out.iter_mut() { g[0] = r[0] + r[1] - g[1]; } }
        "c" => { let cx = r[0] as f64 + r[1] as f64 / 2.0; for g in out.iter_mut() { g[0] = (cx - g[1] as f64 / 2.0).round() as i64; } }
        "t" => { for g in out.iter_mut() { g[2] = r[2]; } }
        "b" => { for g in out.iter_mut() { g[2] = r[2] + r[3] - g[3]; } }
        "m" => { let cy = r[2] as f64 + r[3] as f64 / 2.0; for g in out.iter_mut() { g[2] = (cy - g[3] as f64 / 2.0).round() as i64; } }
        "gx" | "gy" => {
            let (p, s) = if op == "gx" { (0, 1) } else { (2, 3) };
            let mut idx: Vec<usize> = (0..out.len()).collect();
            idx.sort_by_key(|&i| out[i][p]);
            let first = out[idx[0]][p];
            let last = idx[idx.len() - 1];
            let end = out[last][p] + out[last][s];
            let sum: i64 = idx.iter().map(|&i| out[i][s]).sum();
            let gap = (end - first - sum) as f64 / (idx.len() - 1) as f64;
            let mut at = first as f64;
            for &i in &idx { out[i][p] = at.round() as i64; at += out[i][s] as f64 + gap; }
        }
        "sw" => { for g in out.iter_mut() { g[1] = r[1]; } }
        "sh" => { for g in out.iter_mut() { g[3] = r[3]; } }
        "ss" => { for g in out.iter_mut() { g[1] = r[1]; g[3] = r[3]; } }
        _ => {}
    }
    for g in out.iter_mut() {
        g[1] = g[1].clamp(1, cols); g[3] = g[3].clamp(1, rows);
        g[0] = g[0].clamp(0, cols - g[1]); g[2] = g[2].clamp(0, rows - g[3]);
    }
    let mut n = 0;
    for (k, g) in ks.iter().zip(out) { if a.s.geo.get(k) != Some(&g) { a.s.geo.insert(k.clone(), g); n += 1; } }
    if n == 0 { a.undo.pop(); toast("이미 맞춰져 있습니다"); return; }
    a.commit(); kan::draw_prop(a);
    toast(&format!("칸 {}개를 맞췄습니다 (Ctrl+Z로 되돌리기)", n));
}

pub fn put_mm(a: &mut App, k: &str, m: [f64; 4]) { let g = v269::snap(a, m); a.s.mm.insert(k.into(), m); a.s.geo.insert(k.into(), g); }
fn arrange_mm(a: &mut App, op: &str, ks: &[String], refk: &str) {
    // v2.6.20 맞춤 · 간격은 돌린 칸이면 보이는 네모로, 같은 크기는 칸 크기로
    let see = |a: &App, k: &str| if matches!(op, "sw" | "sh" | "ss") { v269::seen(a, k) } else { handles::vis(a, k) };
    let old: Vec<[f64; 4]> = ks.iter().map(|k| see(a, k)).collect();
    let mut o = old.clone();
    let r = see(a, refk);
    for m in o.iter_mut() { match op { "l" => m[0] = r[0], "r" => m[0] = r[0] + r[2] - m[2], "c" => m[0] = r[0] + (r[2] - m[2]) / 2.0, "t" => m[1] = r[1], "b" => m[1] = r[1] + r[3] - m[3], "m" => m[1] = r[1] + (r[3] - m[3]) / 2.0, "sw" => m[2] = r[2], "sh" => m[3] = r[3], "ss" => { m[2] = r[2]; m[3] = r[3]; } _ => {} } }
    if op == "gx" || op == "gy" {
        let (p, s) = if op == "gx" { (0, 2) } else { (1, 3) };
        let mut ix: Vec<usize> = (0..o.len()).collect();
        ix.sort_by(|&i, &j| o[i][p].total_cmp(&o[j][p]));
        let (f, l) = (ix[0], ix[ix.len() - 1]);
        let gap = (o[l][p] + o[l][s] - o[f][p] - ix.iter().map(|&i| o[i][s]).sum::<f64>()) / (ix.len() - 1) as f64;
        let mut at = o[f][p];
        for &i in &ix { o[i][p] = at; at += o[i][s] + gap; }
    }
    if o.iter().zip(&old).all(|(x, y)| x.iter().zip(y).all(|(p, q)| (p - q).abs() < 0.005)) { toast("이미 맞춰져 있습니다"); return; }
    a.snap();
    let size = matches!(op, "sw" | "sh" | "ss");
    let was = if size { inner::hold(a, ks) } else { vec![] };
    for ((k, m), b) in ks.iter().zip(o).zip(old) { let r = v269::seen(a, k); let m = if size { m } else { [r[0] + m[0] - b[0], r[1] + m[1] - b[1], r[2], r[3]] }; put_mm(a, k, m.map(|v| (v * 1000.0).round() / 1000.0)); }
    inner::all(a, &was);
    a.commit(); kan::draw_prop(a);
    toast(&format!("칸 {}개를 맞췄습니다 (Ctrl+Z로 되돌리기)", ks.len()));
    inner::tell(a, &was);
}
/// 고른 칸(들)을 mm만큼 옮김 — 잠긴 칸은 그대로. 옮긴 수
pub fn nudge(a: &mut App, ks: &[String], dx: f64, dy: f64, size: bool) -> usize {
    let mut n = 0;
    for k in ks {
        if hub::lock_of(&a.s, k, a.page_of(k)) != "자유" { continue; }
        let mut m = v269::seen(a, k);
        let i = if size { 2 } else { 0 };
        m[i] = ((m[i] + dx) * 100.0).round() / 100.0; m[i + 1] = ((m[i + 1] + dy) * 100.0).round() / 100.0;
        if size { m[2] = m[2].max(1.0); m[3] = m[3].max(1.0); }
        let was = if size { inner::hold(a, &[k.clone()]) } else { vec![] };
        put_mm(a, k, m); a.geo(k); a.place(k); n += 1;
        inner::all(a, &was);
    }
    n
}
/// 함께 움직이는 칸: 여러 칸을 고르고 그 가운데 하나를 끌면 나머지도 (mm)
pub fn mates(a: &App, k: &str) -> Vec<(String, [f64; 4])> {
    let t = targets(a);
    if t.len() < 2 || !t.iter().any(|x| x == k) { return vec![]; }
    t.into_iter().filter(|x| x != k && hub::lock_of(&a.s, x, a.page_of(x)) == "자유").map(|x| { let r = v269::seen(a, &x); (x, r) }).collect()
}

/// v2.6.14 빈 자리(또는 Alt)에서 끌어 네모로 고르기 · v2.6.17 캐드처럼 끄는 방향에 따라 두 가지
/// 작가 12-24: 「캐드에서 처럼 긁어서 포함된 영역의 객체 모두선택 긁어서 영역안에 모두 들어온 객체 삽입 기능」
/// - 왼쪽 → 오른쪽 (파란 실선): 네모 안에 다 들어온 것만
/// - 오른쪽 → 왼쪽 (초록 점선): 조금이라도 걸친 것 모두. 네모를 통째로 품은 바탕 칸은 캐드처럼 빠짐
struct Mq { x: f64, y: f64, el: Option<Element>, keep: Vec<String>, hit: Option<String> }
thread_local! { static MQ: RefCell<Option<Mq>> = const { RefCell::new(None) }; static FORCE: Cell<bool> = const { Cell::new(false) }; }
/// 왼쪽 도구 「긁어서 고르기」: 다음 한 번은 칸 위에서 눌러도 네모로
pub fn force(on: bool) { FORCE.with(|f| f.set(on)); }
/// 네모(l, t, r, b)가 칸(l, t, r, b)을 고르는가. cross = 걸친 것 모두
pub fn boxed(m: [f64; 4], q: [f64; 4], cross: bool) -> bool {
    if !cross { return q[0] >= m[0] - 1.0 && q[2] <= m[2] + 1.0 && q[1] >= m[1] - 1.0 && q[3] <= m[3] + 1.0; }
    let touch = q[0] <= m[2] && q[2] >= m[0] && q[1] <= m[3] && q[3] >= m[1];
    let holds = q[0] < m[0] && q[2] > m[2] && q[1] < m[1] && q[3] > m[3];
    touch && !holds
}
/// 페이지를 거의 다 덮는 바탕 칸인지 (아직 고르지 않았으면 그 위에서도 긁어서 고름)
fn backdrop(el: &Element) -> bool {
    let Some(sh) = el.closest(".sheet").ok().flatten() else { return false };
    let (a, b) = (el.get_bounding_client_rect(), sh.get_bounding_client_rect());
    a.width() * a.height() >= b.width() * b.height() * 0.85 && with(|a| !targets(a).contains(&data(el, "k"))).unwrap_or(false)
}
/// 긁어 고르는 중에 화면이 (dx, dy)만큼 굴러감 — 처음 누른 자리도 종이를 따라감
pub fn scrolled(dx: f64, dy: f64) { MQ.with(|m| { if let Some(m) = m.borrow_mut().as_mut() { m.x -= dx; m.y -= dy; } }); }
fn wire_marquee() {
    hub::cap::<KeyboardEvent>("keydown", |e| if e.key() == "Escape" { if let Some(m) = MQ.with(|m| m.borrow_mut().take()) { if let Some(d) = m.el { d.remove(); } e.prevent_default(); e.stop_immediate_propagation(); } });
    hub::cap::<PointerEvent>("pointerdown", |e| {
        if e.button() != 0 || note::on() || shp::on().is_some() || cline::pointing() { return; }
        let t = e.target();
        if closest(&t, "[contenteditable=\"true\"], #side, header, #ftb, #dlg, .pop, .shdr, .stp").is_some() || doc().body().map(|b| has(&b, "stamping")).unwrap_or(false) { return; }
        if closest(&t, "#board").is_none() { return; }
        // 스크롤 막대를 누른 것은 아님
        if let Some(b) = q("#board") { let r = b.get_bounding_client_rect(); if e.client_x() as f64 > r.left() + b.client_width() as f64 || e.client_y() as f64 > r.top() + b.client_height() as f64 { return; } }
        let on = closest(&t, ".blk[data-k]");
        let back = on.as_ref().map(backdrop).unwrap_or(false) && closest(&t, ".rzh, .kill, .swap").is_none();
        if on.is_some() && !e.alt_key() && !back && !FORCE.with(|f| f.get()) { return; }
        if with(|a| a.mode != Mode::Blk || a.placing.is_some() || a.drag.is_some()).unwrap_or(true) { return; }
        let keep = if e.shift_key() || e.ctrl_key() { with(|a| targets(a)).unwrap_or_default() } else { vec![] };
        MQ.with(|m| *m.borrow_mut() = Some(Mq { x: e.client_x() as f64, y: e.client_y() as f64, el: None, keep, hit: on.map(|b| data(&b, "k")) }));
        if let Some(x) = doc().active_element().and_then(|x| x.dyn_into::<HtmlElement>().ok()) { if x.is_content_editable() { let _ = x.blur(); } }
        e.prevent_default(); e.stop_propagation();
    });
    hub::cap::<PointerEvent>("pointermove", |e| {
        MQ.with(|m| {
            let mut m = m.borrow_mut();
            let Some(m) = m.as_mut() else { return };
            let (x, y) = (e.client_x() as f64, e.client_y() as f64);
            if m.el.is_none() { if (x - m.x).hypot(y - m.y) < 5.0 { return; } let d = create("div", "mqbox"); doc().body().unwrap().append_child(&d).ok(); m.el = Some(d); }
            e.stop_propagation();
            let d = m.el.as_ref().unwrap();
            let cross = x < m.x;
            cls(d, "cross", cross);
            d.set_attribute("data-t", if cross { super::words::MQ_CROSS } else { super::words::MQ_IN }).ok();
            for (p, v) in [("left", x.min(m.x)), ("top", y.min(m.y)), ("width", (x - m.x).abs()), ("height", (y - m.y).abs())] { css(d, p, &format!("{}px", v)); }
        });
    });
    hub::cap::<PointerEvent>("pointercancel", |_| { if let Some(d) = MQ.with(|m| m.borrow_mut().take()).and_then(|m| m.el) { d.remove(); } });
    hub::cap::<PointerEvent>("pointerup", |e| {
        let Some(m) = MQ.with(|m| m.borrow_mut().take()) else { return };
        let forced = FORCE.with(|f| f.get());
        let Some(d) = m.el else {
            // 끌지 않고 누르기만: 칸 위였으면 그 칸, 빈 곳이면 고르기 풀기
            e.stop_propagation();
            match m.hit { Some(k) if m.keep.is_empty() => { with(|a| grp::pick(a, &k)); } None if m.keep.is_empty() => none(), _ => {} }
            return;
        };
        d.remove(); e.stop_propagation();
        if forced { force(false); cline::tool_done(); }
        let (x, y) = (e.client_x() as f64, e.client_y() as f64);
        let cross = x < m.x;
        let b = [x.min(m.x), y.min(m.y), x.max(m.x), y.max(m.y)];
        // 여러 페이지에 걸치면 가장 많이 걸린 페이지의 칸들만 (한 번에 옮기고 맞출 수 있게)
        let mut best: Vec<String> = vec![];
        for sh in qa("#pages .sheet[data-p]") {
            let s = sh.get_bounding_client_rect();
            // 용지 밖에 나간 칸이 있는 페이지는 네모가 용지에 닿지 않아도 살핌
            let far = s.left() > b[2] || s.right() < b[0] || s.top() > b[3] || s.bottom() < b[1];
            if s.width() < 1.0 || far && sh.query_selector(".blk[data-o]").ok().flatten().is_none() { continue; }
            let mut ks = vec![];
            for el in qa_in(&sh, ".blk[data-k]:not(.gone):not(.lyoff)") {
                let q = el.get_bounding_client_rect();
                if (q.width() > 0.0 || q.height() > 0.0) && boxed(b, [q.left(), q.top(), q.right(), q.bottom()], cross) { ks.push(data(&el, "k")); }
            }
            if ks.len() > best.len() { best = ks; }
        }
        let mut ks = m.keep;
        for k in best { if !ks.contains(&k) { ks.push(k); } }
        if ks.is_empty() { none(); toast(&super::words::mq_none(cross)); return; }
        let n = ks.len();
        if n == 1 { with(|a| a.select(&ks[0])); } else { set_many(ks); }
        toast(&super::words::mq_done(n, cross));
    });
}
/// 고르기 모두 풀기
pub fn none() {
    with(|a| { clear(); a.sel = None; for x in qa(".blk.sel") { cls(&x, "sel", false); } marks(a); kan::draw_prop(a); edit::update_ftb(a); });
}
#[cfg(test)]
mod mq_tests {
    use super::boxed;
    #[test] fn two_ways() {
        let m = [10.0, 10.0, 100.0, 100.0];
        let (inside, touch, holds, out) = ([20.0, 20.0, 50.0, 50.0], [80.0, 80.0, 150.0, 120.0], [0.0, 0.0, 300.0, 300.0], [200.0, 0.0, 300.0, 50.0]);
        assert_eq!([inside, touch, holds, out].map(|q| boxed(m, q, false)), [true, false, false, false]);
        assert_eq!([inside, touch, holds, out].map(|q| boxed(m, q, true)), [true, true, false, false]);
        // 네모를 가로지르는 긴 선도 걸친 것
        assert!(boxed(m, [0.0, 50.0, 300.0, 50.0], true));
    }
}

pub fn wire() {
    wire_marquee();
    // Shift · Ctrl 누르고 칸 누르기 = 더하기 / 빼기 · 잠긴 칸 끌기 막기 (기존 누르기보다 먼저)
    hub::cap::<PointerEvent>("pointerdown", |e| {
        if e.button() != 0 { return; }
        let t = e.target();
        if closest(&t, "[contenteditable=\"true\"], #side, #rtb, #bdlg, #chkPop").is_some() || cline::pointing() { return; }
        let Some(el) = closest(&t, ".blk[data-k]") else { return };
        let k = data(&el, "k");
        let tel = t.as_ref().and_then(|t| t.dyn_ref::<Element>()).cloned();
        let on = |c: &str| tel.as_ref().map(|t| has(t, c)).unwrap_or(false);
        let multi = e.shift_key() || e.ctrl_key() || e.meta_key();
        let stop = with(|a| {
            if a.mode == Mode::View || a.placing.is_some() { return false; }
            if multi && !on("kill") { toggle(a, &k); return true; }
            let lv = hub::lock_of(&a.s, &k, a.page_of(&k));
            if lv == "자유" { return false; }
            if on("kill") { toast(&format!("{} 칸이라 뺄 수 없습니다 — 고른 칸 → 잠금에서 풀기", lv)); return true; }
            // 복합 칸의 그림 조각: 조각 설정은 꾸밈이라 「꾸밈만」이면 됨
            if a.mode == Mode::Img && lv != "꾸밈만" && closest(&t, ".part.pimg").is_some() { a.select(&k); toast(super::words::lock_move_toast(lv)); return true; }
            if on("swap") || on("rzh") || a.mode == Mode::Blk || (a.mode == Mode::Img && a.img_of(&k).is_some()) {
                a.select(&k);
                toast(super::words::lock_move_toast(lv));
                return true;
            }
            false
        }).unwrap_or(false);
        if stop { e.stop_propagation(); e.prevent_default(); }
    });
    if let Some(side) = q("#side") {
        listen::<MouseEvent>(&side, "click", None, |e| {
            let Some(b) = closest(&e.target(), "[data-ma]") else { return };
            let op = data(&b, "ma");
            if matches!(op.as_str(), "group" | "ungroup" | "reg") { edit::act(&op); return; }
            with(|a| {
                if op == "none" { let k = a.sel.clone(); clear(); if let Some(k) = k { a.select(&k); } return; }
                arrange(a, &op);
            });
        });
    }
}
