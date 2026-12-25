//! v2.6.23 머리말 편집 — 작가 12-25: 「머릿말에 직접 선을 그어 … 전체 적용 · 해당 머릿말만 · 이페이지만 별개」
//! - 머리말을 두 번 누르거나 메뉴 「머리말 편집」 → 다른 칸은 흐리게, Esc로 나옴
//! - 선은 「머리말 선」이라는 도형 칸(페이지마다 한 벌), 꾸밈은 페이지의 머리 값 — 문서 형식은 그대로
//! - 「같은 머리말」 = 꾸밈 값과 선이 똑같은 페이지. 가장 많은 것이 「공통」, 다른 것이 「따로」
use super::*;

pub const LINE: &str = "머리말 선";
const DECOR: [&str; 11] = ["선자리", "선굵기", "선색", "높이", "맞춤", "바탕", "글색", "정렬", "틀", "ts", "숨김"];
const SCOPES: [(&str, &str); 3] = [("all", "모든 페이지"), ("same", "이 머리말을 쓰는 페이지"), ("one", "이 페이지만 따로")];
const NO_HEAD: &str = "이 페이지에는 머리말이 없습니다 — 「이 페이지에 머리 넣기」를 먼저 하세요";

#[derive(Clone)]
struct Ed { p: usize, scope: &'static str, sel: Option<String>, draw: Option<Option<[f64; 2]>> }
struct Drag { k: String, x: f64, y: f64, dx: f64, dy: f64 }
thread_local! {
    static ED: RefCell<Option<Ed>> = const { RefCell::new(None) };
    static DRAG: RefCell<Option<Drag>> = const { RefCell::new(None) };
}
pub fn on() -> bool { ED.with(|e| e.borrow().is_some()) }
fn get() -> Option<Ed> { ED.with(|e| e.borrow().clone()) }
fn edit(f: impl FnOnce(&mut Ed)) { ED.with(|e| if let Some(e) = e.borrow_mut().as_mut() { f(e) }); }
fn r2(v: f64) -> f64 { (v * 100.0).round() / 100.0 }

// ───── 페이지의 머리말 ─────
fn pages() -> Vec<usize> { qa(".sheet[data-p]").iter().filter(|s| s.query_selector(".hdA").ok().flatten().is_some()).filter_map(|s| data(s, "p").parse().ok()).collect() }
fn decor(a: &App, p: usize) -> Value { a.s.hd.get(&p.to_string()).map(|h| Value::Object(DECOR.iter().filter_map(|f| h.get(*f).filter(|v| !v.is_null()).map(|v| (f.to_string(), v.clone()))).collect())).unwrap_or_else(|| json!({})) }

#[derive(Clone)]
struct Line { k: String, a: [f64; 2], b: [f64; 2], w: f64, color: String }
impl Line {
    /// 다른 페이지의 같은 선을 알아보는 값
    fn sig(&self) -> String { format!("{:.1},{:.1},{:.1},{:.1},{:.2},{}", self.a[0], self.a[1], self.b[0], self.b[1], self.w, self.color.to_ascii_lowercase()) }
}
fn attr(svg: &str, n: &str) -> Option<String> {
    let p = format!(" {}=\"", n);
    let i = svg.find(&p)? + p.len();
    svg.get(i..)?.split('"').next().map(|x| x.to_string())
}
/// 머리말 선 칸인가 — 화면에서 더한 칸이거나, 페이지 차례를 고쳐 배치표에 굳은 칸
fn is_line(a: &App, k: &str) -> bool { if is_orig(k) { a.ob(k)["label"] == LINE } else { a.s.add.get(k).map(|x| x.label == LINE).unwrap_or(false) } }
fn lines(a: &App, p: usize) -> Vec<Line> {
    let mut o: Vec<Line> = a.page_keys(p).iter().filter(|k| is_line(a, k)).filter_map(|k| {
        let d = a.s.dat.get(k).filter(|d| v2614::is_shape(d))?;
        let svg = pool::svg(d);
        if !svg.trim_start().starts_with("<line") { return None; }
        let m = v269::rect(a, k);
        let vb: Vec<f64> = d["vb"].as_array()?.iter().map(fv).collect();
        let (vw, vh) = (*vb.get(2)?, *vb.get(3)?);
        let at = |n: &str| attr(&svg, n).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
        let pt = |x: f64, y: f64| [m[0] + x * m[2] / vw.max(1e-6), m[1] + y * m[3] / vh.max(1e-6)];
        Some(Line { k: k.clone(), a: pt(at("x1"), at("y1")), b: pt(at("x2"), at("y2")), w: attr(&svg, "stroke-width").and_then(|v| v.parse().ok()).unwrap_or(0.3), color: attr(&svg, "stroke").unwrap_or_else(|| "#1B272B".into()) })
    }).collect();
    o.sort_by_key(|l| l.sig());
    o
}
fn sig(a: &App, p: usize) -> String { format!("{}|{}", decor(a, p), lines(a, p).iter().map(|l| l.sig()).collect::<Vec<_>>().join(";")) }
/// (공통 머리말을 쓰는 페이지 하나, 따로 가는 페이지들)
fn split(a: &App) -> (Option<usize>, Vec<usize>) {
    let ps: Vec<(usize, String)> = pages().into_iter().map(|p| (p, sig(a, p))).collect();
    let mut best: Option<(usize, &str, usize)> = None;
    for (p, s) in &ps {
        let n = ps.iter().filter(|x| &x.1 == s).count();
        if best.map(|b| n > b.2).unwrap_or(true) { best = Some((*p, s, n)); }
    }
    let Some((rep, s, _)) = best else { return (None, vec![]) };
    (Some(rep), ps.iter().filter(|x| x.1 != s).map(|x| x.0).collect())
}
/// 지금 적용 범위의 페이지 (바꾸기 전에 셈)
fn targets(a: &App, e: &Ed) -> Vec<usize> {
    match e.scope { "one" => vec![e.p], "all" => pages(), _ => { let s = sig(a, e.p); pages().into_iter().filter(|p| sig(a, *p) == s).collect() } }
}
pub fn locked(a: &App, p: usize) -> bool { a.s.lock.get(&format!("p{}", p)).map(|x| x != "자유").unwrap_or(false) }
fn number(p: usize) -> String { sheet_of(p).and_then(|s| s.closest(".pwrap").ok().flatten()).and_then(|w| w.query_selector(".pcap b").ok().flatten()).and_then(|b| b.text_content()).map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).unwrap_or_else(|| (p + 1).to_string()) }

/// 범위의 페이지마다 f — 되돌리기 한 번. 잠긴 페이지는 건너뛰고 알림
fn each(f: impl Fn(&mut App, usize)) {
    let Some(e) = get() else { return };
    with(|a| {
        let all = targets(a, &e);
        let open: Vec<usize> = all.iter().copied().filter(|p| !locked(a, *p)).collect();
        if open.is_empty() { toast("잠긴 페이지라 머리말을 바꾸지 않았습니다"); return; }
        a.snap();
        for p in &open { f(a, *p); }
        a.commit(); kan::draw_prop(a);
        if open.len() < all.len() { toast(&format!("잠긴 {}개 페이지는 그대로 두었습니다", all.len() - open.len())); }
    });
}
fn set_decor(f: &'static str, v: Value) {
    each(move |a, p| {
        let key = p.to_string();
        let mut o = a.s.hd.get(&key).cloned().filter(|x| x.is_object()).unwrap_or(json!({}));
        if let Some(m) = o.as_object_mut() { if v.is_null() { m.remove(f); } else { m.insert(f.to_string(), v.clone()); } }
        if o.as_object().map(|x| x.is_empty()).unwrap_or(true) { a.s.hd.remove(&key); } else { a.s.hd.insert(key, o); }
    });
}

// ───── 선 ─────
fn box_of(p: [f64; 2], q: [f64; 2]) -> ([f64; 4], [f64; 4]) {
    let (dx, dy) = ((q[0] - p[0]).abs(), (q[1] - p[1]).abs());
    let (mut x, mut y, mut w, mut h) = (p[0].min(q[0]), p[1].min(q[1]), dx, dy);
    if h < 1.0 { y = (p[1] + q[1]) / 2.0 - 0.5; h = 1.0; }
    if w < 1.0 { x = (p[0] + q[0]) / 2.0 - 0.5; w = 1.0; }
    let inside = |pt: [f64; 2]| [r2(if dx < 1.0 { w / 2.0 } else { pt[0] - x }), r2(if dy < 1.0 { h / 2.0 } else { pt[1] - y })];
    let (u, v) = (inside(p), inside(q));
    ([r2(x), r2(y), r2(w), r2(h)], [u[0], u[1], v[0], v[1]])
}
fn add_line(a: &mut App, p: usize, from: [f64; 2], to: [f64; 2], w: f64, color: &str) -> String {
    let (m, l) = box_of(from, to);
    let g = v269::snap(a, m);
    let k = a.new_block(p, "txt", LINE, g);
    a.s.mm.insert(k.clone(), m);
    let z = a.top_z(p, &k) + 1;
    a.s.sty.insert(k.clone(), json!({"lb": "숨김", "bd": "없음", "nobg": true, "ov": true, "wb": true, "z": z}));
    a.s.dat.insert(k.clone(), json!({"종류": "도형", "vb": [0, 0, m[2], m[3]], "par": "none", "svg": format!(r#"<line x1="{}" y1="{}" x2="{}" y2="{}" stroke="{}" stroke-width="{}" fill="none"/>"#, l[0], l[1], l[2], l[3], pas_core::shapes::hex(color), w)}));
    v269::fill_tags(a);
    k
}
fn drop_line(a: &mut App, k: &str) {
    a.remove_block(k);
    a.s.sty.remove(k); a.s.dat.remove(k); a.s.mm.remove(k); a.s.tag.remove(k);
}
/// 고른 선과 같은 선(범위의 페이지마다)에 f
fn on_same(f: impl Fn(&mut App, &Line)) {
    let Some(k) = get().and_then(|e| e.sel) else { return };
    let Some(want) = with(|a| a.s.add.get(&k).map(|x| x.p).and_then(|p| lines(a, p).into_iter().find(|l| l.k == k).map(|l| l.sig()))).flatten() else { return };
    each(move |a, p| { if let Some(l) = lines(a, p).into_iter().find(|l| l.sig() == want) { f(a, &l); } });
}
fn restyle(a: &mut App, k: &str, attr: &str, v: &str) {
    shp::mutate(a, k, |_, r| r.first_element_child().map(|e| e.set_attribute(attr, v).is_ok()).unwrap_or(false));
}
fn move_line(a: &mut App, k: &str, dx: f64, dy: f64) {
    let mut m = v269::rect(a, k);
    m[0] = r2(m[0] + dx); m[1] = r2(m[1] + dy);
    let g = v269::snap(a, m);
    a.s.geo.insert(k.into(), g);
    a.s.mm.insert(k.into(), m);
}
/// 이 페이지의 꾸밈 · 선을 공통과 같게
pub fn common(p: usize) {
    with(|a| {
        let (Some(rep), sep) = split(a) else { return };
        if !sep.contains(&p) { return; }
        if locked(a, p) { toast("잠긴 페이지라 머리말을 바꾸지 않았습니다"); return; }
        a.snap();
        let want = decor(a, rep);
        let key = p.to_string();
        let mut o = a.s.hd.get(&key).cloned().filter(|x| x.is_object()).unwrap_or(json!({}));
        if let Some(m) = o.as_object_mut() { for f in DECOR { match want.get(f) { Some(v) => { m.insert(f.to_string(), v.clone()); } None => { m.remove(f); } } } }
        if o.as_object().map(|x| x.is_empty()).unwrap_or(true) { a.s.hd.remove(&key); } else { a.s.hd.insert(key, o); }
        for l in lines(a, p) { drop_line(a, &l.k); }
        for l in lines(a, rep) { add_line(a, p, l.a, l.b, l.w, &l.color); }
        edit(|e| e.sel = None);
        a.commit(); kan::draw_prop(a);
        toast("이 페이지의 머리말을 공통으로 되돌렸습니다");
    });
}

/// 화면에서 바로 더한 빈 페이지들(fresh)에 공통 머리말 선을 넣음. from = 페이지를 더하기 전의 a.build_plan().0
/// 되돌리기 자리는 페이지를 더한 쪽이 이미 만든 것을 함께 씀 · 다시 그리기 · 저장도 부른 쪽이
#[allow(dead_code)] // 부르는 곳: 새로고침 없는 페이지 더하기 (pgl.rs)
pub fn give_lines(a: &mut App, from: &Value, fresh: &[usize]) {
    let lines = pas_core::pages::head_lines(from);
    for &p in fresh {
        if a.page_keys(p).iter().any(|k| is_line(a, k)) { continue; }
        for b in &lines {
            let g = [b["c"].as_i64().unwrap_or(0), b["n"].as_i64().unwrap_or(1), b["r"].as_i64().unwrap_or(0), b["m"].as_i64().unwrap_or(1)];
            let k = a.new_block(p, "txt", LINE, g);
            if let Some(m) = pas_core::doc::mm_of(&b["mm"]) { a.s.mm.insert(k.clone(), m); }
            if let Some(s) = kan::sty_of_block(b) { a.s.sty.insert(k.clone(), s); }
            if let Some(d) = kan::dat_of_block(b, &k) { a.s.dat.insert(k.clone(), d); }
        }
    }
    v269::fill_tags(a);
}

// ───── 들어가기 · 나오기 ─────
pub fn enter(p: usize) {
    if !pages().contains(&p) { toast(NO_HEAD); return; }
    foot::stop();
    let fresh = !on();
    ED.with(|e| { let mut e = e.borrow_mut(); match e.as_mut() { Some(e) => { if e.p != p { e.p = p; e.sel = None; e.draw = None; } } None => *e = Some(Ed { p, scope: "same", sel: None, draw: None }) } });
    shp::stop();
    multi::clear();
    with(|a| {
        a.sel = None;
        for x in qa(".blk.sel") { cls(&x, "sel", false); }
        if a.cur != p { a.set_cur(p); }
        after(a);
        kan::draw_prop(a);
        edit::side_tab("sel");
        edit::update_ftb(a);
    });
    if fresh { toast("머리말 편집 — 글은 두 번 눌러 고치고, 선은 「선 긋기」. Esc로 나갑니다"); }
}
/// 고칠 범위를 정해서 들어감 (메뉴 「머리말 꾸미기」 · 오른쪽 클릭)
pub fn enter_as(p: usize, scope: &'static str) { enter(p); edit(|e| e.scope = scope); if on() { with(|a| kan::draw_prop(a)); } }

// ───── 편집 상태에 들어가지 않고 이 페이지만 (메뉴 · 오른쪽 클릭) ─────
pub fn has(p: usize) -> bool { pages().contains(&p) }
/// 대제목 정렬을 따르는 머리인지 (격자로 나눈 머리 틀 · 「가는선」 틀은 자리가 정해져 있음)
pub fn can_align(p: usize) -> bool { sheet_of(p).and_then(|s| s.query_selector(".hdA").ok().flatten()).map(|h| !super::has(&h, "hgrid") && !super::has(&h, "hline")).unwrap_or(false) }
pub fn apart(a: &App, p: usize) -> bool { split(a).1.contains(&p) }
/// 문서를 열었을 때의 머리 값 (꼬리말 값 「바닥」과 머리를 넣은 표시는 머리말을 고친 것이 아니므로 지금 것 그대로)
fn first(a: &App, p: usize) -> serde_json::Map<String, Value> {
    let key = p.to_string();
    let mut o = hub::orig_hd().get(&key).and_then(|x| x.as_object()).cloned().unwrap_or_default();
    for f in ["넣기", "바닥"] { match val(a, p, f) { Value::Null => { o.remove(f); } v => { o.insert(f.into(), v); } } }
    o
}
pub fn touched(a: &App, p: usize) -> bool { let now = a.s.hd.get(&p.to_string()).and_then(|h| h.as_object()).cloned().unwrap_or_default(); now != first(a, p) }
pub fn val(a: &App, p: usize, f: &str) -> Value { a.s.hd.get(&p.to_string()).map(|h| h[f].clone()).unwrap_or(Value::Null) }
fn pan_align(a: &App) -> String { a.pan_eff()["머리"]["정렬"].as_str().unwrap_or("오른쪽").to_string() }
pub fn align(a: &App, p: usize) -> String { val(a, p, "정렬").as_str().map(|s| s.to_string()).unwrap_or_else(|| pan_align(a)) }
fn here(p: usize, f: impl FnOnce(&mut serde_json::Map<String, Value>)) {
    with(|a| {
        if locked(a, p) { toast("잠긴 페이지라 머리말을 바꾸지 않았습니다"); return; }
        a.snap();
        let key = p.to_string();
        let mut o = a.s.hd.get(&key).and_then(|x| x.as_object()).cloned().unwrap_or_default();
        f(&mut o);
        if o.is_empty() { a.s.hd.remove(&key); } else { a.s.hd.insert(key, Value::Object(o)); }
        a.commit(); kan::draw_prop(a);
    });
}
pub fn hide(p: usize) { let now = with(|a| val(a, p, "숨김") == true).unwrap_or(false); here(p, |o| if now { o.remove("숨김"); } else { o.insert("숨김".into(), json!(true)); }); }
pub fn put_align(p: usize, v: &str) { let base = with(|a| pan_align(a)).unwrap_or_default(); here(p, |o| if base == v { o.remove("정렬"); } else { o.insert("정렬".into(), json!(v)); }); }
pub fn reset(p: usize) { let Some(v) = with(|a| first(a, p)) else { return }; here(p, |o| *o = v); }
pub fn stop() {
    if !on() { return; }
    ED.with(|e| *e.borrow_mut() = None);
    DRAG.with(|d| *d.borrow_mut() = None);
    if let Some(b) = doc().body() { cls(&b, "hdedit", false); cls(&b, "hddraw", false); }
    for e in qa(".hddot, .hdmark") { e.remove(); }
    for e in qa(".blk.hdsel") { cls(&e, "hdsel", false); }
    unselect_and_redraw();
}
fn unselect_and_redraw() { hd::unselect_quiet(); with(|a| kan::draw_prop(a)); }
/// 다 그린 뒤: 선 칸 표시 · 따로 가는 페이지 표시
pub fn after(a: &App) {
    // 선 칸은 편집 중이 아닐 때도 누르기 쉽게 표를 둠
    for k in a.s.geo.keys().filter(|k| is_line(a, k)) { if let Some(el) = blk(k) { cls(&el, "hdline", true); } }
    for e in qa(".hdmark, .hddot") { e.remove(); }
    let Some(e) = get() else { return };
    if a.mode == Mode::View || sheet_of(e.p).is_none() { return; }
    if let Some(b) = doc().body() { cls(&b, "hdedit", true); cls(&b, "hddraw", e.draw.is_some()); }
    for x in qa(".blk.hdsel") { cls(&x, "hdsel", false); }
    if let Some(el) = e.sel.as_ref().and_then(|k| blk(k)) { cls(&el, "hdsel", true); }
    let sep = split(a).1;
    for p in pages() {
        let Some(sh) = sheet_of(p) else { continue };
        let text = if p == e.p { if sep.contains(&p) { "편집 중 · 따로" } else { "편집 중" } } else if sep.contains(&p) { "따로" } else { continue };
        let m = create("div", "hdmark");
        m.set_text_content(Some(text));
        sh.append_child(&m).ok();
    }
    if let (Some(Some(pt)), Some(sh)) = (e.draw, sheet_of(e.p)) {
        let d = create("div", "hddot");
        css(&d, "left", &format!("{}mm", r2(pt[0]))); css(&d, "top", &format!("{}mm", r2(pt[1])));
        sh.append_child(&d).ok();
    }
}

// ───── 오른쪽 패널 ─────
pub fn panel(a: &App, box_: &Element) {
    let Some(e) = get() else { return };
    let hv = a.s.hd.get(&e.p.to_string()).cloned().unwrap_or(Value::Null);
    let h = sheet_of(e.p).and_then(|s| s.query_selector(".hdA").ok().flatten());
    let orig: Value = h.as_ref().and_then(|h| serde_json::from_str(&data(h, "o")).ok()).unwrap_or(Value::Null);
    let val = |f: &str| hv[f].as_str().map(|s| s.to_string()).unwrap_or_else(|| sv(&orig[f]));
    let (rep, sep) = split(a);
    let n = targets(a, &e).len();
    let mut o = format!(r#"<div class="kp-h"><b>머리말 편집</b><small>{} 페이지 · Esc로 나감</small></div><section class="kps"><div class="pg2"><button class="sdbtn pri" data-hed="out">머리말 편집 끝내기</button></div></section>"#, esc(&number(e.p)));
    o += r#"<section class="kps"><div class="kp-sec">적용 범위 <small>선 · 꾸밈</small></div>"#;
    for (v, lab) in SCOPES { o += &format!(r#"<div class="pg2 chk"><label><input type="radio" name="hedsc" data-hed="sc-{}"{}> {}</label></div>"#, v, if e.scope == v { " checked" } else { "" }, lab); }
    o += &format!(r#"<div class="hdnote">지금 바꾸면 <b>{}개 페이지</b>에 들어갑니다</div>"#, n);
    if sep.contains(&e.p) { o += &format!(r#"<div class="hdnote">이 페이지는 <b>따로</b> 갑니다 (공통은 {} 페이지의 머리말)</div><div class="pg2"><button class="sdbtn" data-hed="common">공통으로 되돌리기</button></div>"#, rep.map(number).unwrap_or_default()); }
    else if !sep.is_empty() { o += &format!(r#"<div class="hdnote">따로 가는 페이지: {}</div>"#, sep.iter().map(|p| format!(r#"<button class="lnk" data-hed="go-{}">{}</button>"#, p, esc(&number(*p)))).collect::<Vec<_>>().join(" ")); }
    o += "</section>";
    o += &format!(r#"<section class="kps"><div class="kp-sec">글 <small>이 페이지</small></div><label class="pf2 wide">대제목<input data-hed="t-글" value="{}"></label><label class="pf2 wide">작은 줄<input data-hed="t-부" value="{}"></label><label class="pf2 wide">페이지 이름<input data-hed="t-쪽" value="{}"></label><div class="pg2"><button class="sdbtn" data-hed="subs">작은 줄을 범위 페이지에 똑같이</button></div></section>"#, esc(&val("글")), esc(&val("부")), esc(&val("쪽")));
    // 선 긋기
    let ls = lines(a, e.p);
    o += &format!(r#"<section class="kps"><div class="kp-sec">직접 긋는 선</div><div class="pg2"><button class="sdbtn{}" data-hed="draw">선 긋기</button></div>"#, if e.draw.is_some() { " on" } else { "" });
    if e.draw.is_some() { o += r#"<div class="hdnote">머리말 자리에서 시작과 끝을 누르세요 · Shift = 곧게</div>"#; }
    for (i, l) in ls.iter().enumerate() {
        let kind = if (l.a[1] - l.b[1]).abs() < 0.05 { "가로선" } else if (l.a[0] - l.b[0]).abs() < 0.05 { "세로선" } else { "비스듬한 선" };
        o += &format!(r#"<div class="pg2"><button class="sdbtn{}" data-hed="pick-{}">{} {}</button></div>"#, if e.sel.as_deref() == Some(l.k.as_str()) { " on" } else { "" }, l.k, kind, i + 1);
    }
    if let Some(l) = e.sel.as_ref().and_then(|k| ls.iter().find(|l| &l.k == k)) {
        o += &format!(r#"<div class="pg2"><label class="pf2">굵기<input type="number" min="0.05" max="10" step="0.05" data-hed="lw" value="{}"><i>mm</i></label><label class="pf2">색<input type="color" data-hed="lc" value="{}"></label></div><div class="pg2"><button class="sdbtn warn" data-hed="rm">선 지우기</button></div>"#, l.w, pas_core::shapes::hex(&l.color));
    }
    o += "</section>";
    // 머리줄 선 · 꾸밈
    let cur = hv["선자리"].as_str().unwrap_or("");
    let opts: String = words::LINE_POS.iter().map(|(k, t)| format!(r#"<option value="{}"{}>{}</option>"#, k, if *k == cur { " selected" } else { "" }, t)).collect();
    let col = |f: &str, lab: &str, def: &str| { let c = hv[f].as_str().unwrap_or(""); format!(r#"<label class="pf2">{}<input type="color" data-hed="d-{}" value="{}"><button class="clr" data-hed="clr-{}">{}</button></label>"#, lab, f, if c.is_empty() { def } else { c }, f, if c.is_empty() { "기본" } else { "↺" }) };
    o += &format!(r#"<section class="kps"><div class="kp-sec">{}</div><div class="pg2"><label class="pf2">자리<select data-hed="d-선자리">{}</select></label><label class="pf2">굵기<input type="number" step="0.1" min="0.1" max="3" data-hed="d-선굵기" value="{}" placeholder="0.7"><i>mm</i></label></div><div class="pg2">{}</div></section>"#,
        words::LINE_TITLE, opts, hv["선굵기"].as_f64().map(|x| x.to_string()).unwrap_or_default(), col("선색", "색", "#1B272B"));
    let al = hv["정렬"].as_str().map(|s| s.to_string()).unwrap_or_else(|| a.pan_eff()["머리"]["정렬"].as_str().unwrap_or("오른쪽").to_string());
    o += r#"<section class="kps"><div class="kp-sec">꾸밈</div><div class="pg2">"#;
    o += &format!(r#"<label class="pf2">머리 높이<input type="number" step="0.5" min="0" max="80" data-hed="d-높이" value="{}"><i>mm</i></label><label class="pf2">대제목 정렬<select data-hed="d-정렬">"#, r2(hv["높이"].as_f64().unwrap_or(fv(&a.pan_eff()["머리높이"]))));
    for v in ["왼쪽", "가운데", "오른쪽"] { o += &format!(r#"<option{}>{}</option>"#, if al == v { " selected" } else { "" }, v); }
    o += &format!(r#"</select></label></div><label class="pf2 wide">머리 틀<select data-hed="d-틀">{}</select></label><div class="pg2">{}{}</div></section>"#, rule::head_options(hv["틀"].as_str().unwrap_or(""), true), col("바탕", "바탕", "#FFFFFF"), col("글색", "글씨", "#1B272B"));
    box_.set_inner_html(&o);
}

fn pt_mm(x: f64, y: f64, p: usize) -> Option<[f64; 2]> {
    let sh = sheet_of(p)?;
    let s = with(|a| a.mm_per_px(&sh))?;
    let r = sh.get_bounding_client_rect();
    Some([(x - r.left()) * s, (y - r.top()) * s])
}
fn click_side(act: &str) {
    if let Some(v) = act.strip_prefix("sc-") { if let Some((v, _)) = SCOPES.iter().find(|x| x.0 == v) { edit(|e| e.scope = v); with(|a| kan::draw_prop(a)); } return; }
    if let Some(p) = act.strip_prefix("go-").and_then(|p| p.parse::<usize>().ok()) { if let Some(s) = sheet_of(p) { s.scroll_into_view(); } enter(p); return; }
    if let Some(k) = act.strip_prefix("pick-") { edit(|e| e.sel = Some(k.to_string())); with(|a| { after(a); kan::draw_prop(a); }); return; }
    if let Some(f) = act.strip_prefix("clr-") { if let Some(f) = DECOR.iter().find(|x| **x == f) { set_decor(f, Value::Null); } return; }
    match act {
        "out" => stop(),
        "common" => if let Some(e) = get() { common(e.p); },
        "draw" => { edit(|e| { e.draw = if e.draw.is_some() { None } else { Some(None) }; }); with(|a| { after(a); kan::draw_prop(a); }); }
        "rm" => { on_same(|a, l| drop_line(a, &l.k)); edit(|e| e.sel = None); with(|a| kan::draw_prop(a)); }
        "subs" => {
            let Some(e) = get() else { return };
            let Some(v) = with(|a| a.s.hd.get(&e.p.to_string()).and_then(|h| h["부"].as_str().map(|s| s.to_string()))) else { return };
            let v = v.or_else(|| sheet_of(e.p).and_then(|s| s.query_selector(".hdA").ok().flatten()).and_then(|h| serde_json::from_str::<Value>(&data(&h, "o")).ok()).map(|o| sv(&o["부"])));
            if let Some(v) = v { set_decor("부", json!(v)); }
        }
        _ => {}
    }
}
fn change_side(key: &str, v: String) {
    if let Some(f) = key.strip_prefix("t-") {
        let Some(e) = get() else { return };
        let f = f.to_string();
        with(|a| {
            if a.s.lock.get(&format!("p{}", e.p)).map(|x| x == "잠김" || x == "꾸밈만").unwrap_or(false) { toast("잠긴 페이지라 머리말을 바꾸지 않았습니다"); return; }
            let orig = sheet_of(e.p).and_then(|s| s.query_selector(".hdA").ok().flatten()).and_then(|h| serde_json::from_str::<Value>(&data(&h, "o")).ok()).map(|o| sv(&o[f.as_str()])).unwrap_or_default();
            a.snap();
            let k = e.p.to_string();
            let mut o = a.s.hd.get(&k).cloned().filter(|x| x.is_object()).unwrap_or(json!({}));
            if let Some(m) = o.as_object_mut() { if v == orig { m.remove(&f); } else { m.insert(f.clone(), json!(v)); } }
            if o.as_object().map(|x| x.is_empty()).unwrap_or(true) { a.s.hd.remove(&k); } else { a.s.hd.insert(k, o); }
            a.commit(); kan::draw_prop(a);
        });
        return;
    }
    let num = v.trim().parse::<f64>().ok().filter(|x| x.is_finite());
    if let Some(f) = key.strip_prefix("d-") {
        let Some(f) = DECOR.iter().find(|x| **x == f) else { return };
        let val = match *f {
            "높이" => num.map(|x| json!(r2(x.clamp(0.0, 80.0)))).unwrap_or(Value::Null),
            "선굵기" => num.map(|x| json!(r2(x.clamp(0.1, 3.0)))).unwrap_or(Value::Null),
            "정렬" => if with(|a| a.pan_eff()["머리"]["정렬"].as_str().unwrap_or("오른쪽") == v).unwrap_or(false) { Value::Null } else { json!(v) },
            _ => if v.is_empty() { Value::Null } else { json!(v) },
        };
        set_decor(f, val);
        return;
    }
    match key {
        "lw" => if let Some(n) = num { let n = r2(n.clamp(0.05, 10.0)).to_string(); on_same(move |a, l| restyle(a, &l.k, "stroke-width", &n)); },
        "lc" => { let c = pas_core::shapes::hex(&v); on_same(move |a, l| restyle(a, &l.k, "stroke", &c)); }
        _ => {}
    }
}

pub fn wire() {
    if vq::print_win() { return; }
    hub::cap::<PointerEvent>("pointerdown", |ev| {
        let Some(e) = get() else { return };
        let t = ev.target();
        if ev.button() != 0 || closest(&t, ".sheet[data-p]").is_none() { return; }
        let Some(sh) = closest(&t, ".sheet[data-p]") else { return };
        let p: usize = data(&sh, "p").parse().unwrap_or(0);
        let (x, y) = (ev.client_x() as f64, ev.client_y() as f64);
        if let Some(first) = e.draw.filter(|_| p == e.p) {
            ev.stop_propagation(); ev.prevent_default();
            let Some(mut pt) = pt_mm(x, y, p) else { return };
            pt = [r2(pt[0]), r2(pt[1])];
            let Some(from) = first else { edit(|e| e.draw = Some(Some(pt))); with(|a| { after(a); kan::draw_prop(a); }); return };
            // Shift 거나 거의 곧으면 가로 · 세로로
            let (dx, dy) = ((pt[0] - from[0]).abs(), (pt[1] - from[1]).abs());
            if (ev.shift_key() && dx >= dy) || dy < 1.0 { pt[1] = from[1]; } else if ev.shift_key() || dx < 1.0 { pt[0] = from[0]; }
            if (pt[0] - from[0]).hypot(pt[1] - from[1]) < 1.0 { return; }
            edit(|e| e.draw = None);
            let made = std::cell::RefCell::new(None);
            let here = e.p;
            each_add(from, pt, |p, k| if p == here { *made.borrow_mut() = Some(k) });
            edit(|e| e.sel = made.into_inner());
            with(|a| { after(a); kan::draw_prop(a); });
            return;
        }
        // 머리말 선: 고르고 끌기
        if let Some(b) = closest(&t, ".blk.hdline") {
            ev.stop_propagation(); ev.prevent_default();
            let k = data(&b, "k");
            if p != e.p { edit(|e| { e.p = p; e.draw = None; }); }
            edit(|e| e.sel = Some(k.clone()));
            DRAG.with(|d| *d.borrow_mut() = Some(Drag { k, x, y, dx: 0.0, dy: 0.0 }));
            with(|a| { after(a); kan::draw_prop(a); });
            return;
        }
        if closest(&t, ".hdA").is_some() { if p != e.p { edit(|e| { e.p = p; e.sel = None; e.draw = None; }); with(|a| { after(a); }); } return; }
        // 흐려진 곳은 아무 일도 하지 않음
        ev.stop_propagation(); ev.prevent_default();
    });
    hub::cap::<PointerEvent>("pointermove", |ev| {
        DRAG.with(|d| {
            let mut d = d.borrow_mut();
            let Some(d) = d.as_mut() else { return };
            ev.stop_propagation();
            d.dx = ev.client_x() as f64 - d.x; d.dy = ev.client_y() as f64 - d.y;
            if let Some(el) = blk(&d.k) { css(&el, "translate", &format!("{}px {}px", d.dx, d.dy)); }
        });
    });
    hub::cap::<PointerEvent>("pointerup", |ev| {
        let Some(d) = DRAG.with(|d| d.borrow_mut().take()) else { return };
        ev.stop_propagation();
        if let Some(el) = blk(&d.k) { let _ = he(&el).style().remove_property("translate"); }
        if d.dx.hypot(d.dy) < 3.0 { return; }
        let Some(sh) = blk(&d.k).and_then(|b| b.closest(".sheet").ok().flatten()) else { return };
        let Some(s) = with(|a| a.mm_per_px(&sh)) else { return };
        // 화면 px → 종이 mm (확대 배율 포함)
        let (dx, dy) = (r2(d.dx * s), r2(d.dy * s));
        edit(|e| e.sel = Some(d.k.clone()));
        let made = std::cell::RefCell::new(None);
        on_same(|a, l| { move_line(a, &l.k, dx, dy); if l.k == d.k { *made.borrow_mut() = Some(l.k.clone()); } });
    });
    hub::cap::<MouseEvent>("dblclick", |ev| {
        let Some(h) = closest(&ev.target(), ".hdA") else { return };
        let Some(sh) = h.closest(".sheet[data-p]").ok().flatten() else { return };
        // 글 위 두 번 누르기는 hd.rs가 그 자리에서 고치게 이어서 받음
        if let Ok(p) = data(&sh, "p").parse::<usize>() { enter(p); }
    });
    hub::cap::<KeyboardEvent>("keydown", |ev| {
        let Some(e) = get() else { return };
        // 글을 고치는 중의 글쇠는 그쪽 일. 패널의 값 칸에서는 Esc만 받음
        if closest(&ev.target(), "[contenteditable=\"true\"],#dlg").is_some() { return; }
        // 빈 명령어 창(고른 칸이 없으면 늘 여기 커서가 있음)의 Esc · Delete 는 편집 상태의 것
        let cl = closest(&ev.target(), "#clIn").and_then(|e| e.dyn_into::<HtmlInputElement>().ok());
        if cl.as_ref().map(|i| !i.value().is_empty()).unwrap_or(false) { return; }
        if ev.key() != "Escape" && cl.is_none() && closest(&ev.target(), "input,textarea,select").is_some() { return; }
        match ev.key().as_str() {
            "Escape" => { ev.stop_propagation(); ev.prevent_default(); if e.draw.is_some() { edit(|e| e.draw = None); with(|a| { after(a); kan::draw_prop(a); }); } else { stop(); } }
            "Delete" | "Backspace" => { ev.stop_propagation(); ev.prevent_default(); if e.sel.is_some() { click_side("rm"); } }
            _ => {}
        }
    });
    // 내보내기 · 인쇄 전에는 편집 상태에서 나옴 (흐리게 한 모습이 결과에 남지 않게)
    hub::cap::<MouseEvent>("click", |ev| { if on() && closest(&ev.target(), "#bOut, #bPrint").is_some() { stop(); } });
    let Some(side) = q("#side") else { return };
    listen::<MouseEvent>(&side, "click", None, |ev| {
        let Some(b) = closest(&ev.target(), "[data-hed]") else { return };
        let act = data(&b, "hed");
        if act == "enter" { if let Some(p) = hd::selected() { enter(p); } return; }
        if b.tag_name() == "BUTTON" || act.starts_with("sc-") { click_side(&act); }
    });
    listen::<web_sys::Event>(&side, "change", None, |ev| {
        let Some(t) = closest(&ev.target(), "input[data-hed],select[data-hed]") else { return };
        let v = Reflect::get(&t, &"value".into()).ok().and_then(|v| v.as_string()).unwrap_or_default();
        change_side(&data(&t, "hed"), v);
    });
}
/// 범위의 페이지마다 선 하나를 더함
fn each_add(from: [f64; 2], to: [f64; 2], note: impl Fn(usize, String)) {
    each(move |a, p| { let k = add_line(a, p, from, to, 0.3, "#1B272B"); note(p, k); });
}
