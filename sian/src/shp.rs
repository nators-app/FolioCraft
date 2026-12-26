//! v2.6.14 도형 고치기 — 다시 그린 단면 · 평면 · 도식(SVG)의 글과 모양을 화면에서 바로 고침
//! 작가 12-24: 「다시그린 단면 등도 입력 내용 수정할수 있게 해줬으면함」 · 「초록색하고 같은 영역으로 체크해주고」
//! - 글: 도형 안 글을 두 번 누르면 그 자리에서 고침 (Enter = 끝 · Tab = 다음 글 · Esc = 그만). 오른쪽 「고른 칸」에는 글 목록
//! - 모양: 「도형 고치기」를 켜면 안의 선 · 면 · 글을 눌러 고르고, 끌어 옮기고, 색 · 굵기 바꾸고, 꼭짓점을 끌고, 지우고, 같은 모양으로 영역을 더 그림
//! - 그림 칸에는 「그림 위에 표시하기」로 빈 도형을 얹음 (표시 · 치수 · 번호)
//! 고치는 곳은 늘 저장된 SVG의 n번째 요소 (화면에 그린 것과 차례가 같음)
use super::*;
use super::words as w;

const LEAF: &str = "path,rect,circle,ellipse,line,polyline,polygon,text,image,use";
#[derive(Clone, Default)]
struct Edit { k: String, i: Option<usize>, more: Vec<usize>, tool: String, pts: Vec<[f64; 2]>, look: Option<String> }
struct Dr { others: Vec<(usize, String)>, i: usize, v: Option<usize>, x: f64, y: f64, moved: bool, base: String, pts: Vec<[f64; 2]> }
thread_local! {
    static ED: RefCell<Option<Edit>> = const { RefCell::new(None) };
    static DR: RefCell<Option<Dr>> = const { RefCell::new(None) };
    /// 그 자리에서 고치는 글: (칸, 몇 번째)
    static IN: RefCell<Option<(String, usize)>> = const { RefCell::new(None) };
}
/// (칸, 고른 요소들 — 첫째가 마지막에 누른 것)
pub fn selected() -> Option<(String, Vec<usize>)> { ED.with(|e| e.borrow().as_ref().and_then(|e| e.i.map(|i| (e.k.clone(), std::iter::once(i).chain(e.more.iter().copied()).collect())))) }
pub fn set_selected(v: Vec<usize>) { ed(|e| { e.i = v.first().copied(); e.more = v.get(1..).map(|x| x.to_vec()).unwrap_or_default(); }); }
pub fn on() -> Option<String> { ED.with(|e| e.borrow().as_ref().map(|e| e.k.clone())) }
/// v2.6.21 메뉴가 보는 상태: 안의 것을 골랐는지 · 지금 그리기 도구
pub fn picked() -> bool { ed(|e| e.i.is_some()).unwrap_or(false) }
pub fn tool() -> String { ed(|e| e.tool.clone()).unwrap_or_default() }
fn ed<R>(f: impl FnOnce(&mut Edit) -> R) -> Option<R> { ED.with(|e| e.borrow_mut().as_mut().map(f)) }
pub(super) fn root_of(k: &str) -> Option<Element> { blk(k)?.query_selector(":scope > .dat > svg.shp").ok().flatten() }
pub(super) fn all(root: &Element) -> Vec<Element> { qa_in(root, "*") }
fn nth(k: &str, i: usize) -> Option<Element> { all(&root_of(k)?).into_iter().nth(i) }
fn index(k: &str, el: &Element) -> Option<usize> { all(&root_of(k)?).iter().position(|e| e.is_same_node(Some(el))) }
/// 글이 든 끝 요소들 (text · tspan 가운데 안에 다른 요소가 없는 것)
fn texts(root: &Element) -> Vec<(usize, Element)> {
    all(root).into_iter().enumerate().filter(|(_, e)| matches!(e.tag_name().to_lowercase().as_str(), "text" | "tspan") && e.child_element_count() == 0 && !e.text_content().unwrap_or_default().trim().is_empty()).collect()
}
fn in_defs(e: &Element) -> bool { e.closest("defs,clipPath,mask,pattern,marker,symbol").ok().flatten().is_some() }

// ───── 자리 계산 (화면 px ↔ 도형 안 좌표) ─────
pub(super) fn ctm(e: &JsValue) -> Option<[f64; 6]> {
    let f = Reflect::get(e, &"getScreenCTM".into()).ok()?.dyn_into::<Function>().ok()?;
    let m = f.call0(e).ok()?;
    if m.is_null() || m.is_undefined() { return None; }
    let g = |n: &str| Reflect::get(&m, &n.into()).ok().and_then(|v| v.as_f64());
    Some([g("a")?, g("b")?, g("c")?, g("d")?, g("e")?, g("f")?])
}
pub(super) fn inv(m: [f64; 6], x: f64, y: f64) -> [f64; 2] { let d = m[0] * m[3] - m[1] * m[2]; let (x, y) = (x - m[4], y - m[5]); [(m[3] * x - m[2] * y) / d, (m[0] * y - m[1] * x) / d] }
pub(super) fn fwd(m: [f64; 6], p: [f64; 2]) -> [f64; 2] { [m[0] * p[0] + m[2] * p[1] + m[4], m[1] * p[0] + m[3] * p[1] + m[5]] }
pub(super) fn scale(m: [f64; 6]) -> f64 { (m[0] * m[3] - m[1] * m[2]).abs().sqrt().max(1e-9) }
/// 이 도형에서 1mm가 몇 단위인지
pub(super) fn unit_mm(a: &App, k: &str) -> f64 { let (Some(r), Some(sh)) = (root_of(k), blk(k).and_then(|b| b.closest(".sheet").ok().flatten())) else { return 1.0 }; ctm(&r).map(|m| 1.0 / (scale(m) * a.mm_per_px(&sh))).unwrap_or(1.0) }

// ───── 고치기 (저장된 SVG) ─────
/// 저장된 도형의 SVG를 고침. f가 false면 그만
pub fn mutate(a: &mut App, k: &str, f: impl FnOnce(&Document, &Element) -> bool) -> bool {
    let Some(d) = a.s.dat.get(k).filter(|d| v2614::is_shape(d)) else { return false };
    let src = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink">{}</svg>"#, v2614::clean(&pool::svg(d), ""));
    let Some(x) = web_sys::DomParser::new().ok().and_then(|p| p.parse_from_string(&src, web_sys::SupportedType::ImageSvgXml).ok()) else { return false };
    let Some(root) = x.document_element() else { return false };
    if !f(&x, &root) { return false; }
    let s = v2614::no_ns(&root.inner_html());
    if let Some(d) = a.s.dat.get_mut(k) { d["svg"] = json!(s); pool::pack(d); }
    true
}
pub(super) fn commit(a: &mut App) { a.commit(); kan::draw_prop(a); }
pub(super) fn locked(a: &App, k: &str, text: bool) -> bool {
    let l = hub::lock_of(&a.s, k, a.page_of(k));
    if l == "자유" || (text && l == "글만") { return false; }
    toast(w::lock_move_toast(l)); true
}
pub(super) fn css_strip(e: &Element, prop: &str) {
    if let Some(s) = e.get_attribute("style") {
        let v: Vec<&str> = s.split(';').filter(|x| x.split(':').next().map(|p| p.trim() != prop).unwrap_or(false) && !x.trim().is_empty()).collect();
        if v.is_empty() { let _ = e.remove_attribute("style"); } else { let _ = e.set_attribute("style", &v.join(";")); }
    }
}
pub(super) fn put(e: &Element, prop: &str, v: &str) { css_strip(e, prop); if v.is_empty() { let _ = e.remove_attribute(prop); } else { let _ = e.set_attribute(prop, v); } }
fn change(f: impl Fn(&Document, &Element) -> bool) {
    let Some((k, sel)) = selected() else { return };
    with(|a| {
        if locked(a, &k, false) { return; }
        a.snap();
        if mutate(a, &k, |d, r| { let v = all(r); let mut ok = false; for e in sel.iter().filter_map(|i| v.get(*i)) { ok |= f(d, e); } ok }) { commit(a); } else { a.undo.pop(); }
    });
}
fn set_text(k: &str, i: usize, t: &str) {
    with(|a| {
        if locked(a, k, true) { return; }
        let cur = nth(k, i).and_then(|e| e.text_content()).unwrap_or_default();
        if cur == t { return; }
        a.snap();
        if mutate(a, k, |_, r| all(r).get(i).map(|e| { e.set_text_content(Some(t)); true }).unwrap_or(false)) { a.commit(); } else { a.undo.pop(); }
    });
}

// ───── 그 자리에서 글 고치기 ─────
fn text_at(k: &str, x: f64, y: f64) -> Option<usize> {
    texts(&root_of(k)?).into_iter().rev().find(|(_, e)| { let r = e.get_bounding_client_rect(); r.width() > 0.0 && x >= r.left() - 2.0 && x <= r.right() + 2.0 && y >= r.top() - 2.0 && y <= r.bottom() + 2.0 }).map(|(i, _)| i)
}
fn open_input(k: &str, i: usize) {
    let Some(e) = nth(k, i) else { return };
    let r = e.get_bounding_client_rect();
    let inp = q("#shpIn").unwrap_or_else(|| { let i = create("input", ""); i.set_id("shpIn"); i.set_attribute("spellcheck", "false").ok(); doc().body().unwrap().append_child(&i).ok(); i });
    let i2: HtmlInputElement = inp.clone().dyn_into().unwrap();
    i2.set_value(&e.text_content().unwrap_or_default());
    let cs = win().get_computed_style(&e).ok().flatten();
    let g = |p: &str| cs.as_ref().and_then(|c| c.get_property_value(p).ok()).unwrap_or_default();
    let fs = ctm(&e).map(scale).unwrap_or(1.0) * g("font-size").trim_end_matches("px").parse::<f64>().unwrap_or(12.0);
    let wd = (r.width() + 40.0).max(120.0);
    let left = match g("text-anchor").as_str() { "middle" => r.left() + r.width() / 2.0 - wd / 2.0, "end" => r.right() - wd, _ => r.left() - 5.0 };
    let h = (fs * 1.35).max(20.0);
    for (p, v) in [("left", format!("{}px", left.max(2.0))), ("top", format!("{}px", r.top() + r.height() / 2.0 - h / 2.0)), ("width", format!("{}px", wd)), ("height", format!("{}px", h)), ("font-size", format!("{}px", fs.max(10.0))), ("font-weight", g("font-weight")),
        ("text-align", match g("text-anchor").as_str() { "middle" => "center".into(), "end" => "right".into(), _ => "left".into() })] { css(&inp, p, &v); }
    cls(&inp, "on", true);
    IN.with(|x| *x.borrow_mut() = Some((k.to_string(), i)));
    let _ = i2.focus(); i2.select();
}
fn close_input(save: bool) -> Option<(String, usize)> {
    let cur = IN.with(|x| x.borrow_mut().take())?;
    let v = q("#shpIn").and_then(|e| { cls(&e, "on", false); e.dyn_into::<HtmlInputElement>().ok() }).map(|i| i.value()).unwrap_or_default();
    if save { if v.trim().is_empty() { toast(w::SHP_EMPTY); } else { set_text(&cur.0, cur.1, &v); } }
    Some(cur)
}

// ───── 꼭짓점 ─────
pub(super) fn nums(s: &str) -> Vec<f64> {
    let mut o = vec![]; let mut c = String::new();
    let mut fl = |c: &mut String| { if let Ok(v) = c.parse::<f64>() { o.push(v); } c.clear(); };
    let mut pe = false;
    for ch in s.chars() {
        match ch {
            '-' | '+' if !c.is_empty() && !pe => { fl(&mut c); c.push(ch); }
            '.' if c.contains('.') && !pe => { fl(&mut c); c.push(ch); }
            '0'..='9' | '.' | '-' | '+' => c.push(ch),
            'e' | 'E' => c.push(ch),
            _ => fl(&mut c),
        }
        pe = ch == 'e' || ch == 'E';
    }
    fl(&mut c); o
}
/// 곧은 선으로만 된 길 → 꼭짓점 (굽은 선 · 여러 조각이면 None)
fn path_pts(d: &str) -> Option<(Vec<[f64; 2]>, bool)> {
    let mut p: Vec<[f64; 2]> = vec![]; let (mut x, mut y) = (0.0, 0.0); let mut closed = false;
    let mut segs: Vec<(char, String)> = vec![];
    for ch in d.chars() { if ch.is_ascii_alphabetic() && ch != 'e' && ch != 'E' { segs.push((ch, String::new())); } else if let Some(s) = segs.last_mut() { s.1.push(ch); } }
    for (i, (c, s)) in segs.iter().enumerate() {
        if closed { return None; }
        let n = nums(s); let rel = c.is_ascii_lowercase();
        match c.to_ascii_uppercase() {
            'M' if i > 0 => return None,
            'M' | 'L' => for q in n.chunks(2) { if q.len() < 2 { return None; } if rel && !(i == 0 && p.is_empty()) { x += q[0]; y += q[1]; } else { x = q[0]; y = q[1]; } p.push([x, y]); },
            'H' => for v in n { x = if rel { x + v } else { v }; p.push([x, y]); },
            'V' => for v in n { y = if rel { y + v } else { v }; p.push([x, y]); },
            'Z' => closed = true,
            _ => return None,
        }
    }
    (p.len() >= 2 && p.len() <= 60).then_some((p, closed))
}
fn at(e: &Element, n: &str) -> f64 { e.get_attribute(n).and_then(|v| v.trim_end_matches("px").parse().ok()).unwrap_or(0.0) }
pub(super) fn verts(e: &Element) -> Vec<[f64; 2]> {
    match e.tag_name().to_lowercase().as_str() {
        "polygon" | "polyline" => { let v = nums(&e.get_attribute("points").unwrap_or_default()); if v.len() <= 120 { v.chunks(2).filter(|c| c.len() == 2).map(|c| [c[0], c[1]]).collect() } else { vec![] } }
        "line" => vec![[at(e, "x1"), at(e, "y1")], [at(e, "x2"), at(e, "y2")]],
        "rect" => { let (x, y, ww, h) = (at(e, "x"), at(e, "y"), at(e, "width"), at(e, "height")); vec![[x, y], [x + ww, y], [x + ww, y + h], [x, y + h]] }
        "path" => path_pts(&e.get_attribute("d").unwrap_or_default()).map(|p| p.0).unwrap_or_default(),
        _ => vec![],
    }
}
pub(super) fn n2(v: f64) -> String { let s = format!("{:.3}", v); s.trim_end_matches('0').trim_end_matches('.').to_string() }
fn join(p: &[[f64; 2]]) -> String { p.iter().map(|q| format!("{},{}", n2(q[0]), n2(q[1]))).collect::<Vec<_>>().join(" ") }
pub(super) fn put_verts(e: &Element, p: &[[f64; 2]], vi: usize) {
    match e.tag_name().to_lowercase().as_str() {
        "polygon" | "polyline" => { let _ = e.set_attribute("points", &join(p)); }
        "line" => for (n, v) in [("x1", p[0][0]), ("y1", p[0][1]), ("x2", p[1][0]), ("y2", p[1][1])] { let _ = e.set_attribute(n, &n2(v)); },
        "rect" => { let o = p[(vi + 2) % 4]; let m = p[vi]; for (n, v) in [("x", o[0].min(m[0])), ("y", o[1].min(m[1])), ("width", (o[0] - m[0]).abs().max(0.01)), ("height", (o[1] - m[1]).abs().max(0.01))] { let _ = e.set_attribute(n, &n2(v)); } }
        "path" => { let z = path_pts(&e.get_attribute("d").unwrap_or_default()).map(|x| x.1).unwrap_or(true); let _ = e.set_attribute("d", &format!("M{}{}", join(p).replace(' ', "L"), if z { "Z" } else { "" })); }
        _ => {}
    }
}

// ───── 화면 표시 (고른 것 테두리 · 꼭짓점 · 그리는 중) ─────
pub fn after(a: &App) {
    for o in by_class("shpov") { o.remove(); }
    let Some(e) = ED.with(|e| e.borrow().clone()) else { return };
    if !a.live(&e.k) || !a.s.dat.get(&e.k).map(v2614::is_shape).unwrap_or(false) || a.mode == Mode::View { stop(); return; }
    for b in by_class("shped") { if data(&b, "k") != e.k { cls(&b, "shped", false); } }
    let (Some(b), Some(root)) = (blk(&e.k), root_of(&e.k)) else { return };
    cls(&b, "shped", true);
    let Some(rm) = ctm(&root) else { return };
    let ov = create("div", "shpov");
    let br = b.get_bounding_client_rect();
    if br.width() < 1.0 { return; }
    let s = { let r = v269::rect(a, &e.k); r[2] / br.width() };
    let mm = |x: f64, y: f64| [(x - br.left()) * s, (y - br.top()) * s];
    let mut h = String::new();
    if let Some(el) = e.i.and_then(|i| nth(&e.k, i)) {
        let r = el.get_bounding_client_rect();
        let p = mm(r.left(), r.top());
        h += &format!(r#"<div class="so" style="left:{:.2}mm;top:{:.2}mm;width:{:.2}mm;height:{:.2}mm"></div>"#, p[0] - 0.6, p[1] - 0.6, r.width() * s + 1.2, r.height() * s + 1.2);
        if let Some(m) = ctm(&el).filter(|_| e.more.is_empty()) { for (vi, v) in verts(&el).iter().enumerate() { let q = fwd(m, *v); let q = mm(q[0], q[1]); h += &format!(r#"<i class="shv" data-v="{}" style="left:{:.2}mm;top:{:.2}mm"></i>"#, vi, q[0], q[1]); } }
    }
    for el in e.more.iter().filter_map(|i| nth(&e.k, *i)) {
        let r = el.get_bounding_client_rect();
        let p = mm(r.left(), r.top());
        h += &format!(r#"<div class="so" style="left:{:.2}mm;top:{:.2}mm;width:{:.2}mm;height:{:.2}mm"></div>"#, p[0] - 0.6, p[1] - 0.6, r.width() * s + 1.2, r.height() * s + 1.2);
    }
    if !e.pts.is_empty() {
        let ps: Vec<[f64; 2]> = e.pts.iter().map(|p| { let q = fwd(rm, *p); mm(q[0], q[1]) }).collect();
        let w_ = br.width() * s; let hh = br.height() * s;
        h += &format!(r##"<svg viewBox="0 0 {:.2} {:.2}" style="width:{:.2}mm;height:{:.2}mm"><{} points="{}" fill="rgba(47,111,222,.12)" stroke="#2F6FDE" stroke-width=".4"/>{}</svg>"##, w_, hh, w_, hh, if e.tool == "영역" { "polygon" } else { "polyline" }, ps.iter().map(|p| format!("{:.2},{:.2}", p[0], p[1])).collect::<Vec<_>>().join(" "),
            ps.iter().map(|p| format!(r##"<circle cx="{:.2}" cy="{:.2}" r=".7" fill="#2F6FDE"/>"##, p[0], p[1])).collect::<String>());
    }
    ov.set_inner_html(&h);
    b.append_child(&ov).ok();
}
pub fn start(k: &str) {
    ED.with(|e| *e.borrow_mut() = Some(Edit { k: k.into(), ..Default::default() }));
    if let Some(b) = doc().body() { cls(&b, "shping", true); }
    with(|a| { if a.mode != Mode::Blk { a.set_mode(Mode::Blk); } after(a); kan::draw_prop(a); });
    toast(w::SHP_ON_TOAST);
}
pub fn stop() {
    ED.with(|e| *e.borrow_mut() = None); DR.with(|d| *d.borrow_mut() = None);
    if let Some(b) = doc().body() { cls(&b, "shping", false); cls(&b, "shpdraw", false); }
    for b in by_class("shped") { cls(&b, "shped", false); }
    for o in by_class("shpov") { o.remove(); }
}
pub fn set_tool(t: &str) {
    ed(|e| { e.tool = if e.tool == t { String::new() } else { t.into() }; e.pts.clear(); });
    let on = ed(|e| !e.tool.is_empty()).unwrap_or(false);
    if let Some(b) = doc().body() { cls(&b, "shpdraw", on); }
    if on { if let Some(r) = w::SHP_TOOLS.iter().find(|r| r.0 == t) { toast(r.3); } }
    with(|a| { after(a); kan::draw_prop(a); });
}
/// 지금 점선이 어느 이름인지 (첫 마디 길이 mm · 마디 수)
fn dash_id(first: Option<f64>, n: usize) -> &'static str { match first { None => "", Some(_) if n >= 4 => "2.4 .7 .5 .7", Some(f) if f < 0.55 => ".3 .8", Some(f) if f < 1.6 => "1 .7", Some(_) => "2.4 1.2" } }
fn pick(i: Option<usize>) { ed(|e| { e.i = i; e.more.clear(); }); with(|a| { after(a); kan::draw_prop(a); }); }

/// 스포이트 · 모양 복사: 그 도형의 선 · 면 (굵기 · 점선은 mm로)
pub fn shape_look(a: &App, k: &str) -> Option<Value> {
    a.s.dat.get(k).filter(|d| v2614::is_shape(d))?;
    let root = root_of(k)?;
    let el = all(&root).into_iter().find(|e| !in_defs(e) && e.matches("line,rect,circle,ellipse,path,polyline,polygon").unwrap_or(false))?;
    let cs = win().get_computed_style(&el).ok().flatten()?;
    let g = |p: &str| cs.get_property_value(p).unwrap_or_default();
    let u = unit_mm(a, k);
    let kx = match (ctm(&el), ctm(&root)) { (Some(a), Some(b)) => scale(a) / scale(b), _ => 1.0 };
    let mm = |t: &str| t.trim().trim_end_matches("px").parse::<f64>().ok().map(|v| v * kx / u);
    let (urls, defs) = art::look_defs(&root, &el);
    let paint = |at: &str, t: String| urls.iter().find(|u| u.0 == at).map(|u| u.1.clone()).unwrap_or(if t.contains("url(") { String::new() } else { t });
    let ends: Vec<String> = ["marker-start", "marker-end"].iter().map(|at| paint(at, String::new())).collect();
    let dash: Vec<f64> = g("stroke-dasharray").split(',').filter_map(mm).collect();
    Some(json!({"ms": ends.first(), "me": ends.get(1), "cap": g("stroke-linecap"), "defs": defs, "stroke": paint("stroke", g("stroke")), "fill": paint("fill", g("fill")), "fo": g("fill-opacity"), "so": g("stroke-opacity"), "sw": mm(&g("stroke-width")), "dash": dash}))
}
/// 복사한 선 · 면을 도형에 입힘 (글자는 그대로)
pub fn put_shape_look(a: &mut App, k: &str, l: &Value) -> bool {
    let Some(root) = root_of(k) else { return false };
    let u = unit_mm(a, k);
    let kx: Vec<f64> = all(&root).iter().map(|e| match (ctm(e), ctm(&root)) { (Some(a), Some(b)) => scale(a) / scale(b), _ => 1.0 }).collect();
    mutate(a, k, |_, r| {
        art::put_defs(r, l);
        for (i, e) in all(r).into_iter().enumerate().take(kx.len()) {
            if in_defs(&e) { continue; }
            let group = e.class_list().contains("pasg");
            let inner = !group && e.closest("g.pasg").ok().flatten().is_some();
            let tag = e.tag_name().to_lowercase();
            if inner { if matches!(tag.as_str(), "polygon" | "text") { put(&e, "fill", &sv(&l["stroke"])); } continue; }
            if !group && !matches!(tag.as_str(), "line" | "rect" | "circle" | "ellipse" | "path" | "polyline" | "polygon") { continue; }
            let q = u / kx.get(i).copied().unwrap_or(1.0);
            put(&e, "stroke", &sv(&l["stroke"]));
            put(&e, "stroke-opacity", &sv(&l["so"]));
            if let Some(w) = l["sw"].as_f64() { put(&e, "stroke-width", &n2(w * q)); }
            let dash: Vec<String> = l["dash"].as_array().map(|d| d.iter().filter_map(|v| v.as_f64()).map(|v| n2(v * q)).collect()).unwrap_or_default();
            put(&e, "stroke-dasharray", &dash.join(" "));
            if !group && matches!(tag.as_str(), "line" | "polyline" | "path") { put(&e, "marker-start", &sv(&l["ms"])); put(&e, "marker-end", &sv(&l["me"])); put(&e, "stroke-linecap", &sv(&l["cap"])); }
            if !group && !matches!(tag.as_str(), "line" | "polyline") { put(&e, "fill", &sv(&l["fill"])); put(&e, "fill-opacity", &sv(&l["fo"])); }
        }
        true
    })
}

// ───── 그려 넣기 ─────
/// 고른 도형의 모양(색 · 선 · 투명도)을 글로 — 새로 그릴 때 이어받음
fn look_of(e: &Element) -> String {
    let cs = win().get_computed_style(e).ok().flatten();
    let g = |p: &str| cs.as_ref().and_then(|c| c.get_property_value(p).ok()).unwrap_or_default();
    // 화면에서 실제로 보이는 굵기: 요소와 바탕의 배율 차이를 곱함
    let k = match (ctm(e), e.closest("svg.shp").ok().flatten().and_then(|r| ctm(&r))) { (Some(a), Some(b)) => scale(a) / scale(b), _ => 1.0 };
    let mut o = String::new();
    for p in ["fill", "fill-opacity", "stroke", "stroke-opacity", "stroke-linejoin", "opacity"] { let v = g(p); if !v.is_empty() && !v.contains("url(") { o += &format!(r#" {}="{}""#, p, v.replace('"', "")); } }
    if let Ok(v) = g("stroke-width").trim_end_matches("px").parse::<f64>() { o += &format!(r#" stroke-width="{}""#, n2(v * k)); }
    let d = g("stroke-dasharray"); if d != "none" && !d.is_empty() { o += &format!(r#" stroke-dasharray="{}""#, d.replace("px", "")); }
    o
}
fn draw_done() {
    let Some(e) = ED.with(|e| e.borrow().clone()) else { return };
    let need = if e.tool == "영역" { 3 } else if matches!(e.tool.as_str(), "글" | "번호") { 1 } else if e.tool == "호" { 3 } else { 2 };
    if e.pts.len() < need { return; }
    let mut openi = None;
    with(|a| {
        if locked(a, &e.k, false) { return; }
        let u = unit_mm(a, &e.k); // 1mm
        let lk = e.look.clone().filter(|_| matches!(e.tool.as_str(), "" | "영역" | "네모" | "다각형" | "별"));
        let line = lk.clone().unwrap_or_else(|| format!(r##" stroke="#1B272B" stroke-width="{}""##, n2(0.3 * u)));
        let face = lk.unwrap_or_else(|| format!(r##" fill="#5F9A50" fill-opacity="0.45" stroke="#3F7A35" stroke-width="{}""##, n2(0.7 * u)));
        let p = &e.pts;
        let ah = |b: [f64; 2], t: [f64; 2]| { let h = pas_core::lead::head_svg("화살", b, t, 0.3 * u, "#1B272B"); h };
        let ln = |x: [f64; 2], y: [f64; 2]| format!(r#"<line x1="{}" y1="{}" x2="{}" y2="{}"{}/>"#, n2(x[0]), n2(x[1]), n2(y[0]), n2(y[1]), line);
        let tx = |x: f64, y: f64, s: &str, pt: f64, an: &str, more: &str| format!(r##"<text x="{}" y="{}" font-size="{}" text-anchor="{}" fill="#1B272B"{}>{}</text>"##, n2(x), n2(y), n2(pt * 0.3528 * u), an, more, esc(s));
        // v2.6.20 화살표 · 치수는 한 덩어리(g)로 — 끌면 화살촉 · 눈금 · 숫자가 함께
        let bare = |x: [f64; 2], y: [f64; 2]| format!(r#"<line x1="{}" y1="{}" x2="{}" y2="{}"/>"#, n2(x[0]), n2(x[1]), n2(y[0]), n2(y[1]));
        let whole = |inner: String| format!(r##"<g class="pasg" fill="none" stroke="#1B272B" stroke-width="{}">{}</g>"##, n2(0.3 * u), inner);
        let svg = match e.tool.as_str() {
            "영역" => format!(r#"<polygon points="{}"{}/>"#, join(p), face),
            "네모" => format!(r#"<rect x="{}" y="{}" width="{}" height="{}"{}/>"#, n2(p[0][0].min(p[1][0])), n2(p[0][1].min(p[1][1])), n2((p[0][0] - p[1][0]).abs()), n2((p[0][1] - p[1][1]).abs()), face),
            "선" => ln(p[0], p[1]),
            "다각형" | "별" | "호" => match art::draw(&e.tool, p, &face, &line) { Some(x) => x, None => return },
            "화살표" => whole(bare(p[0], p[1]) + &ah(p[0], p[1]).replacen("<polygon", r#"<polygon stroke="none""#, 1)),
            "치수" => {
                let (x, y) = (p[0], p[1]); let l = (y[0] - x[0]).hypot(y[1] - x[1]).max(1e-6); let (nx, ny) = (-(y[1] - x[1]) / l * 0.9 * u, (y[0] - x[0]) / l * 0.9 * u);
                let tick = |c: [f64; 2]| bare([c[0] - nx, c[1] - ny], [c[0] + nx, c[1] + ny]);
                let (mx, my) = ((x[0] + y[0]) / 2.0, (x[1] + y[1]) / 2.0);
                let vert = (y[1] - x[1]).abs() > (y[0] - x[0]).abs();
                let rot = if vert { format!(r#" transform="rotate(-90 {} {})""#, n2(mx), n2(my)) } else { String::new() };
                whole(bare(x, y) + &tick(x) + &tick(y) + &tx(mx, my - 0.8 * u, w::SHP_NEW_DIM, 7.0, "middle", &format!(r#" stroke="none"{}"#, rot)))
            }
            "번호" => {
                let n = texts(&root_of(&e.k).unwrap_or_else(|| create("svg", ""))).iter().filter(|(_, t)| has(t, "shno")).filter_map(|(_, t)| t.text_content().and_then(|s| s.trim().parse::<u32>().ok())).max().unwrap_or(0) + 1;
                format!(r##"<circle cx="{}" cy="{}" r="{}" fill="#A2502C"/><text class="shno" x="{}" y="{}" font-size="{}" font-weight="700" text-anchor="middle" fill="#fff">{}</text>"##, n2(p[0][0]), n2(p[0][1]), n2(2.0 * u), n2(p[0][0]), n2(p[0][1] + 0.95 * u), n2(2.7 * u), n)
            }
            _ => tx(p[0][0], p[0][1], w::SHP_NEW_TEXT, 8.0, "start", ""),
        };
        a.snap();
        let mut ni = 0;
        let mut ti = 0;
        let isx = matches!(e.tool.as_str(), "글" | "치수");
        if mutate(a, &e.k, |_, r| { r.insert_adjacent_html("beforeend", &svg).ok(); let v = all(r); ti = v.len().saturating_sub(1); ni = r.last_element_child().and_then(|g| v.iter().position(|x| x.is_same_node(Some(&g)))).unwrap_or(ti); true }) {
            ed(|x| { x.i = Some(ni); x.pts.clear(); if isx { x.tool.clear(); } });
            if isx { if let Some(b) = doc().body() { cls(&b, "shpdraw", false); } openi = Some((e.k.clone(), ti)); }
            commit(a);
        } else { a.undo.pop(); }
    });
    if let Some((k, i)) = openi { open_input(&k, i); }
}
/// 그림 · 도면 칸 위에 빈 도형 (1단위 = 1mm)
fn overlay(k: &str) {
    let ok = with(|a| {
        if a.s.dat.contains_key(k) { return false; }
        if locked(a, k, false) { return false; }
        a.snap();
        let r = v269::rect(a, k);
        a.s.dat.insert(k.into(), json!({"종류": "도형", "vb": [0, 0, (r[2] * 100.0).round() / 100.0, (r[3] * 100.0).round() / 100.0], "par": "xMidYMid meet", "svg": ""}));
        commit(a); true
    }).unwrap_or(false);
    if ok { start(k); }
}

// ───── 고른 칸 패널 ─────
pub(super) fn hexof(c: &str) -> String {
    let n = nums(&c.replace(['(', ')', ',', '/'], " "));
    if c.starts_with("rgb") && n.len() >= 3 { return format!("#{:02x}{:02x}{:02x}", n[0] as u8, n[1] as u8, n[2] as u8); }
    if c.starts_with('#') && c.len() == 7 { c.into() } else { String::new() }
}
pub fn panel(a: &App, k: &str) -> String {
    let d = a.s.dat.get(k).cloned().unwrap_or(Value::Null);
    if !v2614::is_shape(&d) {
        if d.is_null() && is_pick(&a.kind_of(k)) { return format!(r#"<div class="pg2"><button class="sdbtn" data-sh="over" title="{}">{}{}</button><button class="sdbtn" data-sh="pic">{}{}</button></div>{}"#, w::SHP_OVER_TIP, look::svg("pen"), w::SHP_OVER, look::svg("image"), w::PC_CHANGE, art::files_panel(false)); }
        return String::new();
    }
    let e = ED.with(|e| e.borrow().clone()).filter(|e| e.k == k);
    let mut h = format!(r#"<div class="kp-sec">{} <small>{}</small></div><div class="pg2"><button class="sdbtn pri{}" data-sh="edit" title="{}">{}{}</button></div>"#, w::SHP_TITLE, w::SHP_NOTE, if e.is_some() { " on" } else { "" }, w::SHP_EDIT_TIP, look::svg("pen"), if e.is_some() { w::SHP_END } else { w::SHP_EDIT });
    h += &ved::button();
    if a.img_of(k).is_some() { h += &format!(r#"<div class="pg2"><button class="sdbtn" data-sh="pic">{}{}</button></div>"#, look::svg("image"), w::PC_CHANGE); }
    h += &art::files_panel(true);
    let root = root_of(k);
    if let Some(e) = &e {
        h += r#"<div class="pg2 shtools">"#;
        for (v, ic, lab, tip) in w::SHP_TOOLS { h += &format!(r#"<button class="sdbtn{}" data-sht="{}" title="{}">{}<span>{}</span></button>"#, if e.tool == *v { " on" } else { "" }, v, tip, look::svg(ic), lab); }
        h += "</div>";
        h += &art::tool_panel(&e.tool);
        if e.look.is_some() { h += &format!(r#"<div class="v9note">{} <button class="lnk" data-sh="nolook">{}</button></div>"#, w::SHP_LOOK_ON, w::SHP_LOOK_OFF); }
        if let Some(el) = e.i.and_then(|i| nth(k, i)) {
            let cs = win().get_computed_style(&el).ok().flatten();
            let g = |p: &str| cs.as_ref().and_then(|c| c.get_property_value(p).ok()).unwrap_or_default();
            let tag = el.tag_name().to_lowercase();
            let istx = tag == "text" || tag == "tspan";
            let (fill, st) = (hexof(&g("fill")), hexof(&g("stroke")));
            let pw = |p: &str| g(p).trim_end_matches("px").parse::<f64>().unwrap_or(0.0);
            let u = unit_mm(a, k);
            let kx = match (ctm(&el), root.as_ref().and_then(|r| ctm(r))) { (Some(a), Some(b)) => scale(a) / scale(b), _ => 1.0 };
            h += &format!(r#"<div class="kp-sec">{} <small>{}</small></div>"#, w::SHP_SEL, w::shape_name(&tag));
            if istx && el.child_element_count() == 0 { h += &format!(r#"<div class="pg2"><label class="pf2 wide">{}<input data-shi="txt" value="{}"></label></div>"#, w::SHP_TXT, esc(&el.text_content().unwrap_or_default())); }
            h += &format!(r#"<div class="pg2"><label class="pf2">{}<input type="color" data-shi="fill" value="{}"><button class="clr" data-shx="fill" title="{}">{}</button></label>"#, w::SHP_FILL, if fill.is_empty() { "#ffffff" } else { &fill }, w::SHP_NONE_TIP, if fill.is_empty() { w::SHP_IS_NONE } else { w::SHP_NONE });
            if istx { h += &format!(r#"<label class="pf2">{}<input type="number" min="3" max="80" step="0.5" data-shi="pt" value="{}"><i>pt</i></label></div>"#, w::SHP_SIZE, n2((pw("font-size") * kx / u / 0.3528 * 10.0).round() / 10.0)); }
            else {
                h += &format!(r#"<label class="pf2">{}<input type="color" data-shi="stroke" value="{}"><button class="clr" data-shx="stroke" title="{}">{}</button></label></div><div class="pg2"><label class="pf2">{}<input type="number" min="0.05" max="10" step="0.05" data-shi="sw" value="{}"><i>mm</i></label><label class="pf2">{}<input type="number" min="5" max="100" step="5" data-shi="fo" value="{}"><i>%</i></label></div>"#,
                    w::SHP_LINE, if st.is_empty() { "#1b272b" } else { &st }, w::SHP_NONE_TIP, if st.is_empty() { w::SHP_IS_NONE } else { w::SHP_NONE }, w::SHP_W, n2((pw("stroke-width") * kx / u * 100.0).round() / 100.0), w::SHP_OP, (g("fill-opacity").parse::<f64>().unwrap_or(1.0) * 100.0).round());
            }
            if !istx {
                let d: Vec<f64> = g("stroke-dasharray").split(',').filter_map(|x| x.trim().trim_end_matches("px").parse().ok()).collect();
                let now = d.first().map(|x| x * kx / u);
                h += &format!(r#"<div class="pg2"><label class="pf2 wide">{}<select data-shd>"#, w::SHP_DASH);
                for (v, lab) in w::SHP_DASHES { h += &format!(r#"<option value="{}"{}>{}</option>"#, v, if dash_id(now, d.len()) == *v { " selected" } else { "" }, lab); }
                h += "</select></label></div>";
            }
            h += r#"<div class="pg2">"#;
            for (op, ic, lab, tip) in w::SHP_OPS { if *op == "same" && istx { continue; } h += &format!(r#"<button class="sdbtn{}" data-sh="{}" title="{}">{}{}</button>"#, if *op == "rm" { " warn" } else { "" }, op, tip, look::svg(ic), lab); }
            h += "</div>";
            h += &art::panel(a, k, &el, 1 + e.more.len());
        } else { h += &format!(r#"<div class="v9note">{}</div>"#, w::SHP_PICK_NOTE); }
    }
    let ts = root.map(|r| texts(&r)).unwrap_or_default();
    if !ts.is_empty() {
        h += &format!(r#"<details class="kdat shtx" open><summary>{} ({})</summary>"#, w::SHP_TEXTS, ts.len());
        for (i, t) in ts.iter().take(150) { h += &format!(r#"<input data-shl="{}" value="{}">"#, i, esc(&t.text_content().unwrap_or_default())); }
        h += "</details>";
    }
    h
}
pub fn cmd(op: &str) {
    match op {
        "pic" => if let Some(k) = with(|a| a.sel.clone()).flatten() { pics::pick(vec![k]); },
        "over" => if let Some(k) = with(|a| a.sel.clone()).flatten() { overlay(&k); },
        "edit" => { let Some(k) = with(|a| a.sel.clone()).flatten() else { return }; if on().as_deref() == Some(k.as_str()) { stop(); with(|a| kan::draw_prop(a)); } else { start(&k); } }
        "nolook" => { ed(|e| e.look = None); with(|a| kan::draw_prop(a)); }
        "same" => {
            let Some((k, Some(i))) = ed(|e| (e.k.clone(), e.i)) else { return };
            let Some(l) = nth(&k, i).map(|e| look_of(&e)) else { return };
            ed(|e| { e.look = Some(l); e.tool.clear(); });
            set_tool("영역");
        }
        "rm" => { art::apply(|_, e, _| { e.remove(); true }); pick(None); }
        "dup" => {
            let Some((k, Some(i))) = ed(|e| (e.k.clone(), e.i)) else { return };
            pick(Some(i)); // 복제는 하나씩
            let u = with(|a| unit_mm(a, &k)).unwrap_or(1.0) * 3.0;
            let n = nth(&k, i).map(|e| all(&e).len()).unwrap_or(0) + 1;
            change(move |_, e| { let Ok(c) = e.clone_node_with_deep(true) else { return false }; let c: Element = c.unchecked_into(); shift(&c, u, u); e.parent_node().map(|p| p.insert_before(&c, e.next_sibling().as_ref()).is_ok()).unwrap_or(false) });
            pick(Some(i + n));
        }
        "front" | "back" => {
            let fr = op == "front";
            let Some((k, Some(i))) = ed(|e| (e.k.clone(), e.i)) else { return };
            // 옮긴 뒤에도 같은 것을 골라 두려고 표를 붙였다 뗌
            let mut ni = None;
            with(|a| {
                if locked(a, &k, false) { return; }
                a.snap();
                if mutate(a, &k, |_, r| { let v = all(r); let Some(e) = v.get(i) else { return false }; let Some(p) = e.parent_node() else { return false }; let ok = if fr { p.append_child(e).is_ok() } else { p.insert_before(e, p.first_child().as_ref()).is_ok() }; ni = all(r).iter().position(|x| x.is_same_node(Some(e))); ok }) { ed(|e| e.i = ni); commit(a); } else { a.undo.pop(); }
            });
        }
        _ => {}
    }
}
/// 요소를 (dx, dy)만큼 옮김 — 부모 좌표
pub(super) fn shift(e: &Element, dx: f64, dy: f64) {
    let t = e.get_attribute("transform").unwrap_or_default();
    // 앞에 붙은 옮김은 합침
    let (mut x, mut y, mut rest) = (dx, dy, t.trim().to_string());
    if let Some(r) = t.trim().strip_prefix("translate(") { if let Some((v, tail)) = r.split_once(')') { let n = nums(v); x += n.first().copied().unwrap_or(0.0); y += n.get(1).copied().unwrap_or(0.0); rest = tail.trim().to_string(); } }
    let s = format!("translate({} {}) {}", n2(x), n2(y), rest);
    let _ = e.set_attribute("transform", s.trim());
}

pub fn wire() {
    if vq::print_win() { return; }
    // 도형 안 글 두 번 누르기
    hub::cap::<MouseEvent>("dblclick", |e| {
        let (x, y) = (e.client_x() as f64, e.client_y() as f64);
        if ed(|d| d.tool == "영역" && d.pts.len() >= 3).unwrap_or(false) { e.stop_propagation(); e.prevent_default(); draw_done(); return; }
        let Some(b) = doc().element_from_point(x as f32, y as f32).and_then(|t| t.closest(".blk[data-k]").ok().flatten()) else { return };
        let k = data(&b, "k");
        if let Some(i) = text_at(&k, x, y) {
            e.stop_propagation(); e.prevent_default();
            if with(|a| locked(a, &k, true)).unwrap_or(true) { return; }
            open_input(&k, i);
        }
    });
    hub::cap::<PointerEvent>("pointerdown", |e| {
        let t = e.target();
        if closest(&t, "#shpIn").is_some() { return; }
        close_input(true);
        let Some(k) = on() else { return };
        if closest(&t, "header, #side, #ftb, .pop, #dlg").is_some() || e.button() != 0 { return; }
        let (x, y) = (e.client_x() as f64, e.client_y() as f64);
        let Some(root) = root_of(&k) else { return };
        let tool = ed(|d| d.tool.clone()).unwrap_or_default();
        if !tool.is_empty() {
            if closest(&t, ".sheet").is_none() { return; }
            e.stop_propagation(); e.prevent_default();
            let Some(m) = ctm(&root) else { return };
            let mut p = inv(m, x, y);
            let done = ed(|d| {
                if let (true, Some(l)) = (e.shift_key(), d.pts.last()) { if (p[0] - l[0]).abs() > (p[1] - l[1]).abs() { p[1] = l[1]; } else { p[0] = l[0]; } } // Shift = 곧게
                if tool == "영역" && d.pts.len() >= 3 { let a = fwd(m, d.pts[0]); if (a[0] - x).hypot(a[1] - y) < 8.0 { return true; } }
                // 두 번 누를 때 같은 점이 겹쳐 들어오지 않게
                if d.pts.last().map(|l| { let q = fwd(m, *l); (q[0] - x).hypot(q[1] - y) < 2.0 }).unwrap_or(false) { return false; }
                d.pts.push(p);
                match tool.as_str() { "영역" => false, "글" | "번호" => true, "호" => d.pts.len() >= 3, _ => d.pts.len() >= 2 }
            }).unwrap_or(false);
            if done { draw_done(); } else { with(|a| after(a)); }
            return;
        }
        // 꼭짓점
        if let Some(v) = closest(&t, ".shv") {
            let Some(i) = ed(|d| d.i).flatten() else { return };
            let Some(el) = nth(&k, i) else { return };
            e.stop_propagation(); e.prevent_default();
            DR.with(|d| *d.borrow_mut() = Some(Dr { others: vec![], i, v: data(&v, "v").parse().ok(), x, y, moved: false, base: String::new(), pts: verts(&el) }));
            return;
        }
        let hit = doc().elements_from_point(x as f32, y as f32).iter().filter_map(|x| x.dyn_into::<Element>().ok()).find(|h| root.contains(Some(h)) && !h.is_same_node(Some(&root)) && h.matches(&format!("{},tspan", LEAF)).unwrap_or(false) && !in_defs(h));
        if let Some(mut h) = hit {
            if h.tag_name().eq_ignore_ascii_case("tspan") { if let Ok(Some(p)) = h.closest("text") { if p.child_element_count() < 2 || !e.alt_key() { h = p; } } }
            e.stop_propagation(); e.prevent_default();
            if !e.alt_key() { if let Ok(Some(g)) = h.closest("g.pasg") { h = g; } } // 화살표 · 치수는 통째로 (Alt = 그 안의 하나)
            let Some(i) = index(&k, &h) else { return };
            let mut sel = selected().map(|s| s.1).unwrap_or_default();
            if e.shift_key() {
                // Shift = 더 고르기 · 빼기
                if let Some(p) = sel.iter().position(|x| *x == i) { sel.remove(p); } else { sel.insert(0, i); }
                set_selected(sel); with(|a| { after(a); kan::draw_prop(a); });
                return;
            }
            // 이미 여럿 고른 것 가운데 하나를 끌면 함께
            let others: Vec<(usize, String)> = if sel.len() > 1 && sel.contains(&i) { sel.iter().filter(|x| **x != i).filter_map(|x| nth(&k, *x).map(|e| (*x, e.get_attribute("transform").unwrap_or_default()))).collect() } else { vec![] };
            if others.is_empty() { pick(Some(i)); }
            DR.with(|d| *d.borrow_mut() = Some(Dr { others, i, v: None, x, y, moved: false, base: h.get_attribute("transform").unwrap_or_default(), pts: vec![] }));
        } else if closest(&t, ".blk[data-k]").map(|b| data(&b, "k") == k).unwrap_or(false) { e.stop_propagation(); e.prevent_default(); pick(None); }
        else { stop(); }
    });
    hub::cap::<PointerEvent>("pointermove", |e| {
        let Some(k) = on() else { return };
        let (x, y) = (e.client_x() as f64, e.client_y() as f64);
        DR.with(|d| {
            let mut d = d.borrow_mut();
            let Some(d) = d.as_mut() else { return };
            e.stop_propagation();
            if !d.moved && (x - d.x).hypot(y - d.y) < 3.0 { return; }
            d.moved = true;
            let Some(el) = nth(&k, d.i) else { return };
            match d.v {
                Some(v) => { let Some(m) = ctm(&el) else { return }; let mut p = d.pts.clone(); if v < p.len() { p[v] = inv(m, x, y); put_verts(&el, &p, v); } }
                None => for (el, base) in std::iter::once((el, d.base.clone())).chain(d.others.iter().filter_map(|(i, b)| Some((nth(&k, *i)?, b.clone())))) { let Some(m) = el.parent_node().and_then(|p| ctm(&p)) else { continue }; let (a, b) = (inv(m, d.x, d.y), inv(m, x, y)); if base.is_empty() { let _ = el.remove_attribute("transform"); } else { let _ = el.set_attribute("transform", &base); } shift(&el, b[0] - a[0], b[1] - a[1]); },
            }
        });
        if DR.with(|d| d.borrow().as_ref().map(|d| d.moved).unwrap_or(false)) { with(|a| after(a)); }
    });
    hub::cap::<PointerEvent>("pointerup", |e| {
        let Some(d) = DR.with(|d| d.borrow_mut().take()) else { return };
        e.stop_propagation();
        if !d.moved { return; }
        let Some(k) = on() else { return };
        let Some(el) = nth(&k, d.i) else { return };
        if !d.others.is_empty() {
            let moved: Vec<Option<String>> = selected().map(|s| s.1.iter().map(|i| nth(&k, *i).and_then(|e| e.get_attribute("transform"))).collect()).unwrap_or_default();
            art::apply(move |_, s, n| { if let Some(Some(t)) = moved.get(n) { let _ = s.set_attribute("transform", t); } true });
            return;
        }
        let keep: Vec<(String, Option<String>)> = ["transform", "points", "d", "x", "y", "width", "height", "x1", "y1", "x2", "y2"].iter().map(|n| (n.to_string(), el.get_attribute(n))).collect();
        let vt = d.v.is_some();
        // 이미 화면의 것을 옮겼으므로 저장된 것에 같은 값을 적음 (안에 든 url(#…)은 이 속성들에 없음)
        change(move |_, s| { for (n, v) in &keep { if (n == "transform") == vt { continue; } if let Some(v) = v { let _ = s.set_attribute(n, v); } } true });
    });
    hub::cap::<KeyboardEvent>("keydown", |e| {
        let inp = closest(&e.target(), "#shpIn").is_some();
        if inp {
            e.stop_propagation();
            match e.key().as_str() {
                "Enter" => { e.prevent_default(); close_input(true); with(|a| kan::draw_prop(a)); }
                "Escape" => { e.prevent_default(); close_input(false); }
                "Tab" => { e.prevent_default(); let back = e.shift_key(); if let Some((k, i)) = close_input(true) { if let Some(r) = root_of(&k) { let v: Vec<usize> = texts(&r).into_iter().map(|x| x.0).collect(); if let Some(p) = v.iter().position(|x| *x == i) { let n = if back { (p + v.len() - 1) % v.len() } else { (p + 1) % v.len() }; open_input(&k, v[n]); } } } }
                _ => {}
            }
            return;
        }
        if on().is_none() || closest(&e.target(), "input,textarea,select,[contenteditable=\"true\"]").is_some() { return; }
        match e.key().as_str() {
            "Escape" => { e.stop_propagation(); e.prevent_default(); let (t, p) = ed(|d| (!d.tool.is_empty(), d.i.is_some())).unwrap_or((false, false)); if t { let n = ed(|d| d.tool.clone()).unwrap_or_default(); set_tool(&n); } else if p { pick(None); } else { stop(); with(|a| kan::draw_prop(a)); } }
            "Enter" => { e.stop_propagation(); e.prevent_default(); draw_done(); }
            "Delete" | "Backspace" => { e.stop_propagation(); e.prevent_default(); if ed(|d| d.pts.pop().is_some()).unwrap_or(false) { with(|a| after(a)); } else { cmd("rm"); } }
            x if x.starts_with("Arrow") => {
                let Some((k, Some(_))) = ed(|e| (e.k.clone(), e.i)) else { return };
                e.stop_propagation(); e.prevent_default();
                let u = with(|a| unit_mm(a, &k)).unwrap_or(1.0) * if e.shift_key() { 2.0 } else { 0.25 };
                let (dx, dy) = match x { "ArrowLeft" => (-u, 0.0), "ArrowRight" => (u, 0.0), "ArrowUp" => (0.0, -u), _ => (0.0, u) };
                change(move |_, e| { shift(e, dx, dy); true });
            }
            _ => {}
        }
    });
    let Some(side) = q("#side") else { return };
    listen::<MouseEvent>(&side, "click", None, |e| {
        let t = e.target();
        if let Some(b) = closest(&t, "[data-sht]") { set_tool(&data(&b, "sht")); return; }
        if let Some(b) = closest(&t, "[data-shx]") { e.prevent_default(); let p = data(&b, "shx"); change(move |_, e| { put(e, &p, "none"); true }); return; }
        if let Some(b) = closest(&t, "[data-sh]") { cmd(&data(&b, "sh")); }
    });
    listen::<web_sys::Event>(&side, "change", None, |e| {
        if let Some(v) = e.target().and_then(|t| t.dyn_into::<web_sys::HtmlSelectElement>().ok()).filter(|t| t.has_attribute("data-shd")).map(|t| t.value()) {
            let Some((k, Some(i))) = ed(|e| (e.k.clone(), e.i)) else { return };
            let u = with(|a| unit_mm(a, &k)).unwrap_or(1.0);
            let kx = match (nth(&k, i).and_then(|e| ctm(&e)), root_of(&k).and_then(|r| ctm(&r))) { (Some(a), Some(b)) => scale(a) / scale(b), _ => 1.0 };
            change(move |_, e| { put(e, "stroke-dasharray", &if v.is_empty() { "none".to_string() } else { v.split(' ').filter_map(|x| x.parse::<f64>().ok()).map(|x| n2(x * u / kx)).collect::<Vec<_>>().join(" ") }); true });
            return;
        }
        let Some(t) = e.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
        let v = t.value();
        if let Some(i) = t.get_attribute("data-shl").and_then(|i| i.parse::<usize>().ok()) {
            if v.trim().is_empty() { toast(w::SHP_EMPTY); return; }
            if let Some(k) = with(|a| a.sel.clone()).flatten() { set_text(&k, i, &v); }
            return;
        }
        let Some(p) = t.get_attribute("data-shi") else { return };
        let Some((k, Some(i))) = ed(|e| (e.k.clone(), e.i)) else { return };
        if p == "txt" { if !v.trim().is_empty() { set_text(&k, i, &v); } return; }
        let u = with(|a| unit_mm(a, &k)).unwrap_or(1.0);
        let kx = match (nth(&k, i).and_then(|e| ctm(&e)), root_of(&k).and_then(|r| ctm(&r))) { (Some(a), Some(b)) => scale(a) / scale(b), _ => 1.0 };
        let f = v.parse::<f64>().ok();
        change(move |_, e| {
            match (p.as_str(), f) {
                ("fill" | "stroke", _) => { put(e, &p, &v); if p == "stroke" && e.class_list().contains("pasg") { for c in qa_in(e, "polygon,text") { put(&c, "fill", &v); } } if p == "stroke" && e.get_attribute("stroke-width").is_none() && !e.get_attribute("style").unwrap_or_default().contains("stroke-width") { put(e, "stroke-width", &n2(0.3 * u / kx)); } if p == "stroke" { if let Some(r) = e.closest("svg").ok().flatten() { art::recolor(&r, e); } } }
                ("sw", Some(f)) => put(e, "stroke-width", &n2(f * u / kx)),
                ("fo", Some(f)) => put(e, "fill-opacity", &n2((f / 100.0).clamp(0.0, 1.0))),
                ("pt", Some(f)) => put(e, "font-size", &n2(f.clamp(2.0, 200.0) * 0.3528 * u / kx)),
                _ => return false,
            }
            true
        });
    });
}
