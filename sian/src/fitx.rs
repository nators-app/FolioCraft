//! v2.6.14 들여온 문서에서 글을 고칠 때 — 원본의 틀이 무너지지 않게
//! - 길어진 글은 칸 너비에서 줄이 바뀌고, 칸은 글 높이만큼 늘어남 (줄 칸 가운데에 있던 한 줄 글은 가운데를 지킴)
//! - 빈 칸에 글을 쓰면 크기가 같은 옆 칸의 모양(글씨 · 바탕)을 이어받음
//! - 모양 복사 · 입히기 (Ctrl+Alt+C / Ctrl+Alt+V)
//! 들여온 글 칸(꾸밈 ov)만 해당. 예전 문서의 칸은 그대로
use super::*;
use super::words as w;

struct Old { k: String, txt: String, vc: bool, mid: Option<f64>, like: Option<String> }
thread_local! { static OLD: RefCell<Option<Old>> = const { RefCell::new(None) }; static LOOK: RefCell<Option<Value>> = const { RefCell::new(None) }; }

fn tx_of(el: &Element) -> Option<Element> { el.query_selector(":scope > .tx").ok().flatten() }
fn near(a: f64, b: f64, d: f64) -> bool { (a - b).abs() < d }
/// 같은 쪽에 살아 있는 칸들
fn peers(a: &App, k: &str) -> Vec<String> {
    let p = a.page_of(k);
    a.s.geo.keys().filter(|x| x.as_str() != k && a.live(x) && a.page_of(x) == p).cloned().collect()
}
/// 크기가 같은 글 칸 가운데 가장 가까운 것 (같은 줄 먼저, 그다음 같은 열)
fn alike(a: &App, k: &str) -> Option<String> {
    let m = v269::rect(a, k);
    let mut best: Option<(f64, String)> = None;
    for x in peers(a, k) {
        let q = v269::rect(a, &x);
        if !near(q[2], m[2], 0.6) || !near(q[3], m[3], 0.6) || a.s.dat.contains_key(&x) { continue; }
        if blk(&x).and_then(|e| tx_of(&e)).map(|t| t.text_content().unwrap_or_default().trim().is_empty()).unwrap_or(true) { continue; }
        let d = (q[0] - m[0]).abs() + (q[1] - m[1]).abs() * 6.0;
        if best.as_ref().map(|b| d < b.0).unwrap_or(true) { best = Some((d, x)); }
    }
    best.map(|b| b.1)
}
/// 글을 고치기 시작할 때: 지금 자리 매김을 기억
pub fn begin(t: &Element) { OLD.with(|o| *o.borrow_mut() = None); if has(t, "tx") { let _ = with(|a| begin_in(a, t)); } }
pub fn begin_in(a: &App, t: &Element) {
    OLD.with(|o| *o.borrow_mut() = None);
    let Some(el) = t.closest(".blk[data-k]").ok().flatten() else { return };
    let k = data(&el, "k");
        if !a.s.mm.contains_key(&k) || a.s.dat.get(&k).map(note::is_lead).unwrap_or(false) { return; }
        let txt = he(t).inner_text().trim_end_matches('\n').to_string();
        let st = style::effective(a, &k);
        if txt.trim().is_empty() {
            if st["ov"] == true || st["pdl"].is_array() || has(&el, "hasimg") { return; }
            let like = alike(a, &k).filter(|x| style::effective(a, x)["ov"] == true);
            if like.is_some() { OLD.with(|o| *o.borrow_mut() = Some(Old { k: k.clone(), txt, vc: true, mid: None, like })); }
            return;
        }
        if st["ov"] != true { return; }
        let m = v269::rect(a, &k);
        let vc = st["va"] == "가운데";
        // 뒤에 깔린 줄 바탕의 가운데에 놓인 글이면 그 가운데를 지킴
        let c = m[1] + m[3] / 2.0;
        let mut mid: Option<(f64, f64)> = None;
        if !vc && !a.s.rt.get(&k).map(|r| r.as_array().map(|r| r.iter().any(|x| sv(&x["t"]).contains('\n'))).unwrap_or(false)).unwrap_or(false) {
            for x in peers(a, &k) {
                let q = v269::rect(a, &x);
                if q[0] - 0.5 <= m[0] && q[0] + q[2] + 0.5 >= m[0] + m[2] && q[3] > m[3] + 2.0 && q[3] < 45.0 && near(q[1] + q[3] / 2.0, c, 0.8) && mid.map(|b| q[3] < b.1).unwrap_or(true) { mid = Some((q[1] + q[3] / 2.0, q[3])); }
            }
        }
        OLD.with(|o| *o.borrow_mut() = Some(Old { k: k.clone(), txt, vc, mid: mid.map(|x| x.0), like: None }));
}
/// 쓰는 동안: 넘치면 바로 줄을 바꿔 보여 줌
pub fn live(t: &Element) {
    if !OLD.with(|o| o.borrow().is_some()) { return; }
    if t.scroll_width() > t.client_width() + 1 { let _ = he(t).style().set_property("white-space", "pre-wrap"); }
}
/// 글 상자의 자연스러운 너비 · 높이 (mm)
fn measure(t: &Element, w_mm: f64, wrap: bool) -> (f64, f64) {
    let s = he(t).style();
    let keep: Vec<(&str, String)> = ["white-space", "width", "height", "min-height", "flex", "padding", "margin-top", "margin-bottom"].iter().map(|p| (*p, s.get_property_value(p).unwrap_or_default())).collect();
    for (p, v) in [("white-space", if wrap { "pre-wrap" } else { "pre" }), ("flex", "none"), ("height", "auto"), ("min-height", "0"), ("padding", "0"), ("margin-top", "0"), ("margin-bottom", "0")] { let _ = s.set_property(p, v); }
    let _ = s.set_property("width", &if wrap { format!("{}mm", w_mm) } else { "max-content".into() });
    let k = 25.4 / 96.0;
    let r = (he(t).offset_width() as f64 * k, he(t).offset_height() as f64 * k);
    for (p, v) in keep { if v.is_empty() { let _ = s.remove_property(p); } else { let _ = s.set_property(p, &v); } }
    r
}
/// 글에 맞춰 줄바꿈 · 높이 · 가운데를 다시 잡음 (st를 고쳐 넣음)
fn settle(a: &mut App, k: &str, t: &Element, mut st: Value, vc: bool, mid: Option<f64>) {
    let mut m = v269::rect(a, k);
    let hc = st["ta"] == "가운데";
    let p: Vec<f64> = st["pdl"].as_array().filter(|p| p.len() == 4).map(|p| p.iter().map(fv).collect()).unwrap_or(vec![0.0; 4]);
    let (mut l, mut r) = (p[3], p[1]);
    if hc && near(l, r, 0.4) { l = 0.0; r = 0.0; }
    let avail = (m[2] - l - r).max(4.0);
    let long = measure(t, avail, false).0 > avail + 0.3;
    if long { st["nw"] = json!(false); if hc && l < 0.8 { l = 0.8; r = 0.8; } }
    let h = measure(t, (m[2] - l - r).max(4.0), st["nw"] != true).1;
    let top = if vc { st["va"] = json!("가운데"); 0.0 } else { p[0] };
    if l + r + top > 0.0 || st["pdl"].is_array() { st["pdl"] = json!([top, r, if vc { 0.0 } else { p[2] }, l]); }
    if let Some(c) = mid { m[3] = h.max(2.0); m[1] = c - m[3] / 2.0; }
    else if h + top > m[3] + 0.4 { let n = h + top + if vc { 1.0 } else { 0.0 }; if vc { m[1] -= (n - m[3]) / 2.0; } m[3] = n; }
    let m = m.map(|x| (x * 1000.0).round() / 1000.0);
    a.s.sty.insert(k.into(), st);
    if a.s.mm.get(k) != Some(&m) { let g = v269::snap(a, m); a.s.mm.insert(k.into(), m); a.s.geo.insert(k.into(), g); }
}
/// 글을 다 고친 뒤 (저장하기 바로 전)
pub fn end(a: &mut App, k: &str, t: &Element) { if end_in(a, k, t) { a.render_all(); } }
/// 그리기는 부른 쪽이 (여러 칸을 한꺼번에 바꿀 때)
pub fn end_in(a: &mut App, k: &str, t: &Element) -> bool {
    let Some(o) = OLD.with(|o| o.borrow_mut().take()).filter(|o| o.k == k) else { return false };
    let _ = he(t).style().remove_property("white-space");
    let now = he(t).inner_text().trim_end_matches('\n').to_string();
    if now == o.txt { return true; }
    let mut st = a.s.sty.get(k).cloned().filter(|s| s.is_object()).unwrap_or(json!({}));
    if let Some(x) = &o.like {
        if now.trim().is_empty() { return true; }
        st = look_of(a, x, &st);
        a.s.sty.insert(k.into(), st.clone());
        a.render_all();
        toast(w::FIT_LIKE);
    }
    let Some(t) = blk(k).and_then(|e| tx_of(&e)) else { return true };
    settle(a, k, &t, st, o.vc, o.mid);
    true
}
/// x의 모양을 base 위에 (이름 · 순서 · 묶음은 base 것)
fn look_of(a: &App, x: &str, base: &Value) -> Value {
    let mut st = style::effective(a, x);
    for f in ["z", "lb", "gp", "cn", "mir"] { match base.get(f) { Some(v) if !v.is_null() => st[f] = v.clone(), _ => { if let Some(o) = st.as_object_mut() { o.remove(f); } } } }
    st
}
pub fn copy_look() {
    let r = with(|a| { let k = a.sel.clone().filter(|k| a.live(k))?; let mut v = look_of(a, &k, &json!({})); if let Some(l) = shp::shape_look(a, &k) { v["도형선"] = l; } if let Some(l) = a.s.rt.get(&k).map(pas_core::tfit::main_look) { v["글모양"] = l; } LOOK.with(|l| *l.borrow_mut() = Some(v)); Some(()) }).flatten();
    toast(if r.is_some() { w::LOOK_COPIED } else { w::LOOK_PICK });
}
pub fn has_look() -> bool { LOOK.with(|l| l.borrow().is_some()) }
pub fn paste_look() {
    let Some(mut v) = LOOK.with(|l| l.borrow().clone()) else { toast(w::LOOK_NONE); return };
    let line = v.as_object_mut().and_then(|o| o.remove("도형선")); // 칸 꾸밈이 아니라 도형 안의 선 · 면
    let runs = v.as_object_mut().and_then(|o| o.remove("글모양")).unwrap_or(json!({})); // 서식 든 글의 가장 많이 쓴 모양 (12-10)
    with(|a| {
        let ks: Vec<String> = multi::targets(a).into_iter().filter(|k| hub::lock_of(&a.s, k, a.page_of(k)) == "자유").collect();
        if ks.is_empty() { toast(w::LOOK_PICK); return; }
        a.snap();
        for k in &ks {
            let base = a.s.sty.get(k).cloned().unwrap_or(json!({}));
            let mut st = v.clone();
            for f in ["z", "lb", "gp", "cn", "mir"] { if let Some(x) = base.get(f).filter(|x| !x.is_null()) { st[f] = x.clone(); } }
            // 안쪽 여백은 칸 크기에 딸린 것이라 위 여백만 받는 칸 것을 지킴
            if st["va"] != "가운데" { if let (Some(p), Some(q)) = (st["pdl"].as_array().cloned(), base["pdl"].as_array()) { let mut p = p; p[0] = q[0].clone(); st["pdl"] = Value::Array(p); } }
            a.s.sty.insert(k.clone(), st);
            if !a.s.dat.contains_key(k) { if let Some(r) = pas_core::tfit::paint(a.s.rt.get(k), &kan::text_of(a, k), &runs) { a.s.rt.insert(k.clone(), r); } }
        }
        a.render_all();
        if let Some(l) = &line { for k in &ks { shp::put_shape_look(a, k, l); } }
        for k in &ks {
            let st = a.s.sty[k].clone();
            if st["ov"] != true || !a.s.mm.contains_key(k) { continue; }
            if let Some(t) = blk(k).and_then(|e| tx_of(&e)).filter(|t| !t.text_content().unwrap_or_default().trim().is_empty()) { let vc = st["va"] == "가운데"; settle(a, k, &t, st, vc, None); }
        }
        a.commit(); kan::draw_prop(a);
        toast(&format!("{} ({})", w::LOOK_DONE, ks.len()));
    });
}
