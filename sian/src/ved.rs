//! 도형 편집 창 — 칸 하나의 도형을 화면 가득 펼쳐 마우스로 고침 (작가 12-26: 「사람도 수정하기 쉬운 환경」)
//! - 창 안에서 고치는 동안 원래 칸은 그대로. 저장할 때만 snap · commit 한 번이라 Ctrl+Z 한 번에 되돌아감
//! - 고르기(누르기 · 긁기 · 비슷한 것) · 옮기기 · 크기 · 돌리기 · 맞추기 · 레이어 · 선 · 색 · 그리기 · 꼭짓점
//! - 고칠 때마다 step() 한 곳을 지나감 → trace(고친 과정)로 나감
//! 도형에 새로 적는 값: data-name(이름) · data-lock="1"(잠금) · display="none"(눈 끔)
use super::*;
use super::shp::{ctm, css_strip, fwd, hexof, inv, n2, nums, put, scale, shift, verts};
use super::words as w;
use pas_core::shapes as s;

use super::trace; // 고친 과정 (core/src/trace.rs)

type M = [f64; 6];
type P = [f64; 2];
/// 창 안의 id 앞가지 (화면의 다른 id와 겹치지 않게) — 저장할 때 뗌
const PRE: &str = "ved-";
const LEAF: &str = "path,rect,circle,ellipse,line,polyline,polygon,text,image,use";
const DEFS: &str = "defs,clipPath,mask,pattern,marker,symbol,linearGradient,radialGradient,title,desc";
const NEAR: f64 = 6.0;

// ───── 화면 글 ─────
/// (안쪽 값, 그림표, 이름, 글쇠, 하는 법)
const TOOLS: &[(&str, &str, &str, &str, &str)] = &[
    ("sel", "pointer", "고르기", "V", "누르거나 긁어서 고르고 끌어서 옮깁니다 · Shift = 더 고르기 · Alt 끌기 = 복사 · 묶음은 두 번 눌러 안으로"),
    ("dir", "poly", "직접 고르기", "A", "긁으면 네모 안에 든 꼭짓점만 골라 선이 늘어납니다 · 묶음 안의 하나를 바로 고르기 · 선을 두 번 누르면 꼭짓점 더하기 · Delete = 빼기"),
    ("line", "line", "선", "\\", "끌어서 그립니다 · Shift = 곧게"),
    ("pen", "pen", "펜", "P", "꼭짓점을 차례로 누릅니다 · 누른 채 끌면 굽은 선 · Enter = 끝 · 첫 점을 누르면 닫힘 · Backspace = 한 점 취소"),
    ("rect", "rect", "네모", "M", "끌어서 그립니다 · Shift = 정사각형 · Alt = 가운데에서"),
    ("oval", "ellipse", "원", "L", "끌어서 그립니다 · Shift = 정원 · Alt = 가운데에서"),
    ("text", "type", "글", "T", "글을 넣을 자리를 누릅니다 · 있는 글을 누르면 고침"),
    ("note", "leada", "주기", "N", "가리킬 곳을 누르고, 글이 놓일 곳을 누릅니다"),
    ("drop", "pipette", "스포이드", "I", "고른 것에 누른 것의 색 · 선을 입힙니다"),
    ("hand", "hand", "손", "H", "끌어서 화면을 옮깁니다 · 다른 도구에서도 스페이스나 휠 단추로 끌기"),
];
const ALIGNS: &[(&str, &str)] = &[("l", "왼쪽 끝"), ("c", "가로 중심"), ("r", "오른쪽 끝"), ("t", "위쪽 끝"), ("m", "세로 중심"), ("b", "아래쪽 끝"), ("h", "가로 고르게"), ("v", "세로 고르게")];
const LIKES: &[(&str, &str)] = &[("all", "모두 고르기"), ("inv", "고른 것 뒤집기"), ("fill", "채움 색이 같은 것"), ("stroke", "선 색이 같은 것"), ("sw", "선 굵기가 같은 것"), ("pt", "글자 크기가 같은 것"), ("text", "글 모두"), ("line", "선 모두")];
const ORDERS: &[(&str, &str, &str)] = &[("top", "tofront", "맨 앞으로"), ("up", "up1", "한 칸 앞으로"), ("down", "down1", "한 칸 뒤로"), ("bot", "toback", "맨 뒤로")];
const SIZES: &[(&str, &str)] = &[("60", "작게"), ("100", "보통"), ("160", "크게"), ("240", "아주 크게")];
const T_NAME: &str = "도형 편집";
const T_SAVE: &str = "저장하고 닫기";
const T_CLOSE: &str = "닫기";
const T_NEED: &str = "도형이나 그림이 든 칸을 하나 고른 뒤 눌러 주세요";
const T_SAVED: &str = "칸에 반영했습니다. 문서는 아직 저장 전입니다. 문서까지 저장하려면 Ctrl+S, 되돌리려면 Ctrl+Z";
const T_KEPT: &str = "칸에 반영했습니다. 문서는 아직 저장 전입니다. 창을 닫고 Ctrl+S를 누르면 문서까지 저장됩니다";
const T_ASK: &str = "저장하지 않은 것이 있습니다";
const T_LOCK: &str = "잠근 레이어입니다. 레이어 목록의 자물쇠를 풀면 고를 수 있습니다";
const T_CURVE: &str = "이 모양은 꼭짓점을 고칠 수 없습니다";
const T_CUT: &str = "오려 낸 묶음은 풀 수 없습니다. 두 번 눌러 안에서 고쳐 주세요";
const T_NONE: &str = "없음";
const T_MIX: &str = "여러 값";

#[derive(Clone)]
struct Cur { fill: String, stroke: String, sw: f64, dash: String, ms: String, me: String, es: String, pt: f64 }
#[derive(Clone)]
struct Snap { svg: String, sel: Vec<usize>, open: Vec<usize>, inn: Option<usize> }
#[derive(Clone)]
struct It { e: Element, base: Option<String>, p: M, t: M, part: Option<(Vec<Seg>, Vec<usize>)> }
#[derive(Clone)]
enum Dr {
    Move { x: f64, y: f64, its: Vec<It>, bx: [f64; 4], moved: bool, copy: bool, single: Option<Element> },
    Size { h: usize, bx: [f64; 4], its: Vec<It>, now: [f64; 4] },
    Turn { c: P, a0: f64, its: Vec<It>, now: f64 },
    Band { x: f64, y: f64, x2: f64, y2: f64, add: Vec<Element>, tap: Option<Element> },
    Pan { x: f64, y: f64, ox: f64, oy: f64 },
    Node { e: Element, i: usize, base: Vec<Seg>, x: f64, y: f64, moved: bool },
    Shape { a: P, b: P },
    Pen,
    Row { i: usize, y: f64, to: Option<(usize, u8)>, on: bool },
}
struct V {
    k: String, z: f64, ox: f64, oy: f64, mm: P, new: bool,
    tool: String, sel: Vec<Element>, inn: Option<Element>, open: Vec<Element>, node: Option<usize>, part: Vec<(Element, Vec<usize>)>,
    hist: Vec<Snap>, at: usize, saved: String, cur: Cur, act: &'static str, recent: Vec<String>, clip: Vec<String>,
    dr: Option<Dr>, pts: Vec<(P, P)>, mouse: P, sx: Vec<f64>, sy: Vec<f64>, sp: Vec<P>, gl: (Option<f64>, Option<f64>),
    snap: bool, whole: bool, elbow: bool, space: bool, edit: Option<(Element, bool)>, ask: bool, lock_ar: bool,
}
thread_local! { static VV: RefCell<Option<V>> = const { RefCell::new(None) }; }
fn v<R>(f: impl FnOnce(&mut V) -> R) -> Option<R> { VV.with(|x| x.borrow_mut().as_mut().map(f)) }
pub fn on() -> bool { VV.with(|x| x.borrow().is_some()) }

// ───── 셈 ─────
fn mul(a: M, b: M) -> M { [a[0] * b[0] + a[2] * b[1], a[1] * b[0] + a[3] * b[1], a[0] * b[2] + a[2] * b[3], a[1] * b[2] + a[3] * b[3], a[0] * b[4] + a[2] * b[5] + a[4], a[1] * b[4] + a[3] * b[5] + a[5]] }
fn minv(m: M) -> M { let d = m[0] * m[3] - m[1] * m[2]; let d = if d.abs() < 1e-12 { 1e-12 } else { d }; [m[3] / d, -m[1] / d, -m[2] / d, m[0] / d, (m[2] * m[5] - m[3] * m[4]) / d, (m[1] * m[4] - m[0] * m[5]) / d] }
fn n5(x: f64) -> String { let t = format!("{:.5}", x); let t = t.trim_end_matches('0').trim_end_matches('.'); if t == "-0" { "0".into() } else { t.into() } }
fn put_m(e: &Element, m: M) {
    let plain = (m[0] - 1.0).abs() < 1e-6 && m[1].abs() < 1e-6 && m[2].abs() < 1e-6 && (m[3] - 1.0).abs() < 1e-6;
    let _ = if plain && m[4].abs() < 1e-4 && m[5].abs() < 1e-4 { e.remove_attribute("transform") }
        else if plain { e.set_attribute("transform", &format!("translate({} {})", n2(m[4]), n2(m[5]))) }
        else { e.set_attribute("transform", &format!("matrix({})", m.iter().map(|x| n5(*x)).collect::<Vec<_>>().join(" "))) };
}
fn pm(e: &Element) -> Option<M> { e.parent_node().and_then(|p| ctm(&p)) }
/// 이 요소의 transform만 (부모 좌표 기준)
fn own(e: &Element) -> M { own_in(e, None) }
/// up = 이미 읽어 둔 부모의 자리
fn own_in(e: &Element, up: Option<M>) -> M { if e.has_attribute("transform") { if let (Some(p), Some(c)) = (up.or_else(|| pm(e)), ctm(e)) { return mul(minv(p), c); } } [1.0, 0.0, 0.0, 1.0, 0.0, 0.0] }
/// 부모의 자리: 같은 묶음 안의 것들은 한 번만 읽음
fn pms(l: &[Element]) -> Vec<Option<M>> { let mut last: Option<(Element, Option<M>)> = None; l.iter().map(|e| { let p = e.parent_element()?; if let Some((q, m)) = &last { if same(q, &p) { return *m; } } let m = ctm(&p); last = Some((p, m)); m }).collect() }
fn items(l: &[Element]) -> Vec<It> {
    let part = v(|x| x.part.clone()).unwrap_or_default();
    l.iter().zip(pms(l)).filter_map(|(e, up)| Some(It { e: e.clone(), base: e.get_attribute("transform"), p: up?, t: own_in(e, up), part: part.iter().find(|x| same(&x.0, e)).and_then(|x| Some((segs(e)?, x.1.clone()))) })).collect()
}
/// 화면(px) 기준 변환을 처음 자리에서 다시 걸음
fn place(it: &It, sm: M) { put_m(&it.e, mul(mul(mul(minv(it.p), sm), it.p), it.t)); }
fn reset(it: &It) { let _ = match &it.base { Some(b) => it.e.set_attribute("transform", b), None => it.e.remove_attribute("transform") }; }
fn move_px(it: &It, dx: f64, dy: f64) {
    if let Some((base, n)) = &it.part { // 네모 안에 든 꼭짓점만
        let Some(m) = ctm(&it.e) else { return };
        let (a, b) = (inv(m, 0.0, 0.0), inv(m, dx, dy)); let mut s = base.clone();
        for i in n { if let Some(p) = anchors(&s).get(*i).map(|a| a.p) { s = node_to(&s, *i, [p[0] + b[0] - a[0], p[1] + b[1] - a[1]]); } }
        put_segs(&it.e, &s, n.first().copied().unwrap_or(0));
        if tag(&it.e) == "rect" && n.len() > 1 { let p: Vec<P> = s.iter().map(|s| [s.1[0], s.1[1]]).collect(); let f = |i: usize| (p.iter().map(|q| q[i]).fold(f64::MAX, f64::min), p.iter().map(|q| q[i]).fold(f64::MIN, f64::max)); let (x, y) = (f(0), f(1)); for (k, w0) in [("x", x.0), ("y", y.0), ("width", x.1 - x.0), ("height", y.1 - y.0)] { let _ = it.e.set_attribute(k, &n2(w0)); } }
        return;
    }
    reset(it); let (a, b) = (inv(it.p, 0.0, 0.0), inv(it.p, dx, dy)); shift(&it.e, b[0] - a[0], b[1] - a[1]);
}
fn bb(e: &Element) -> [f64; 4] { let r = e.get_bounding_client_rect(); [r.left(), r.top(), r.right(), r.bottom()] }
fn join(v: &[Element]) -> Option<[f64; 4]> { v.iter().map(bb).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]) }
fn tag(e: &Element) -> String { e.tag_name().to_lowercase() }
fn root() -> Option<Element> { q("#vsvg") }
fn all() -> Vec<Element> { root().map(|r| shp::all(&r)).unwrap_or_default() }
fn idx(l: &[Element], e: &Element) -> Option<usize> { l.iter().position(|x| x.is_same_node(Some(e))) }
fn same(a: &Element, b: &Element) -> bool { a.is_same_node(Some(b)) }
fn has_el(l: &[Element], e: &Element) -> bool { l.iter().any(|x| same(x, e)) }
fn is_def(e: &Element) -> bool { e.closest(DEFS).ok().flatten().is_some() }
fn locked(e: &Element) -> bool { e.closest("[data-lock]").ok().flatten().is_some() }
fn shown(e: &Element) -> bool { e.closest("[display=\"none\"]").ok().flatten().is_none() }
fn cs(e: &Element, p: &str) -> String { win().get_computed_style(e).ok().flatten().and_then(|c| c.get_property_value(p).ok()).unwrap_or_default() }
fn kids(e: &Element) -> Vec<Element> { let c = e.children(); (0..c.length()).filter_map(|i| c.item(i)).filter(|e| !e.matches(DEFS).unwrap_or(false)).collect() }
/// 1mm가 몇 단위인지 (도형 바깥 좌표)
fn unit() -> f64 { let z = v(|x| x.z).unwrap_or(1.0); root().and_then(|r| ctm(&r)).map(|m| z / scale(m)).unwrap_or(1.0) }
/// 1mm가 이 요소 안에서 몇 단위인지
fn unit_of(e: &Element) -> f64 { let z = v(|x| x.z).unwrap_or(1.0); ctm(e).map(|m| z / scale(m)).unwrap_or(1.0) }
fn page() -> [f64; 4] { q("#vpage").map(|p| bb(&p)).unwrap_or([0.0; 4]) }
/// 화면 px → 용지 mm
fn mm_of(x: f64, y: f64) -> P { let p = page(); let z = v(|x| x.z).unwrap_or(1.0); [(x - p[0]) / z, (y - p[1]) / z] }
fn r2(x: f64) -> f64 { (x * 100.0).round() / 100.0 }

// ───── 고르는 범위 ─────
/// 지금 안에 들어와 있는 곳: 두 번 눌러 들어온 묶음, 없으면 맨 바깥 (온통 한 묶음이면 그 안)
fn scope() -> Option<Element> {
    if let Some(e) = v(|x| x.inn.clone()).flatten() { return Some(e); }
    let mut r = root()?;
    loop { let k = kids(&r); if k.len() == 1 && tag(&k[0]) == "g" && !k[0].has_attribute("data-name") && !k[0].has_attribute("data-lock") && !has(&k[0], "pasg") { r = k[0].clone(); } else { return Some(r); } }
}
fn leaves_in(e: &Element) -> Vec<Element> { if e.matches(LEAF).unwrap_or(false) { vec![e.clone()] } else { qa_in(e, LEAF).into_iter().filter(|x| !is_def(x)).collect() } }
fn leaves(v: &[Element]) -> Vec<Element> { v.iter().flat_map(leaves_in).collect() }
/// 고를 수 있는 것들. deep = 묶음 안의 낱개까지
fn pickable(deep: bool) -> Vec<Element> {
    let Some(sc) = scope() else { return vec![] };
    let l = if deep { root().map(|r| leaves_in(&r)).unwrap_or_default() } else { kids(&sc) };
    l.into_iter().filter(|e| !locked(e) && shown(e) && (tag(e) != "g" || !kids(e).is_empty())).collect()
}
fn up(leaf: &Element, deep: bool) -> Option<Element> {
    if deep { return Some(leaf.clone()); }
    let sc = scope()?;
    if !sc.contains(Some(leaf)) { return None; }
    let mut e = leaf.clone();
    loop { let p = e.parent_element()?; if same(&p, &sc) { return Some(e); } e = p; }
}
/// 이 자리의 낱개 (가는 선도 잡히게 둘레까지)
fn leaf_at(x: f64, y: f64) -> Option<Element> {
    let r = root()?;
    let mut top = None;
    for h in doc().elements_from_point(x as f32, y as f32).iter().filter_map(|x| x.dyn_into::<Element>().ok()) {
        if !r.contains(Some(&h)) || same(&h, &r) { if h.id() == "vstage" { break; } if closest(&Some(h.into()), "#vstage").is_none() { return None; } continue; }
        let h = if tag(&h) == "tspan" { h.closest("text").ok().flatten().unwrap_or(h) } else { h };
        if h.matches(LEAF).unwrap_or(false) && !is_def(&h) { top = Some(h); break; }
    }
    if top.as_ref().map(|t| tag(t) == "text").unwrap_or(false) { return top; }
    // 종이에서 0.1mm인 선은 화면에서 한 점보다 가늘어 정확히 누를 수 없음: 가까이 있는 선을 위에 있는 것부터 봄
    let l = leaves_in(&r);
    let from = top.as_ref().and_then(|t| idx(&l, t)).map(|i| i + 1).unwrap_or(0);
    let near = |d: f64| l[from..].iter().rev().find(|e| !matches!(tag(e).as_str(), "text" | "image" | "use") && touches(e, [x - d, y - d, x + d, y + d]) && !is_def(e) && !hidden(e) && !hexof(&cs(e, "stroke")).is_empty()).cloned();
    near(1.5).or_else(|| near(4.0)).or(top)
}
fn hidden(e: &Element) -> bool { e.closest("[display=\"none\"]").ok().flatten().is_some() }
fn set_sel(l: Vec<Element>) { v(|x| { x.sel = l; x.node = None; x.part.clear(); }); }
fn get_sel() -> Vec<Element> { v(|x| x.sel.clone()).unwrap_or_default() }
fn is_line(e: &Element) -> bool { let t = tag(e); t == "line" || t == "polyline" || (t == "path" && !e.get_attribute("d").unwrap_or_default().to_ascii_lowercase().contains('z')) }
/// 선 위의 점들을 짚어 네모 안을 지나는지 봄 (큰 도형의 빈 속은 치지 않음)
fn touches(e: &Element, b: [f64; 4]) -> bool {
    let r = bb(e);
    if r[0] > b[2] || r[2] < b[0] || r[1] > b[3] || r[3] < b[1] { return false; }
    if r[0] >= b[0] && r[2] <= b[2] && r[1] >= b[1] && r[3] <= b[3] { return true; }
    let t = tag(e);
    if t == "g" { return leaves_in(e).iter().any(|x| touches(x, b)); }
    if t == "text" || t == "image" || t == "use" { return true; }
    let Some(m) = ctm(e) else { return false };
    let get = |n: &str| Reflect::get(e, &n.into()).ok().and_then(|f| f.dyn_into::<Function>().ok());
    if let (Some(fl), Some(fp)) = (get("getTotalLength"), get("getPointAtLength")) {
        let len = fl.call0(e).ok().and_then(|x| x.as_f64()).unwrap_or(0.0);
        let n = ((len * scale(m) / 4.0).ceil() as usize).clamp(1, 1500);
        for i in 0..=n {
            let Ok(p) = fp.call1(e, &(len * i as f64 / n as f64).into()) else { break };
            let g = |k: &str| Reflect::get(&p, &k.into()).ok().and_then(|x| x.as_f64()).unwrap_or(0.0);
            let q = fwd(m, [g("x"), g("y")]);
            if q[0] >= b[0] && q[0] <= b[2] && q[1] >= b[1] && q[1] <= b[3] { return true; }
        }
    }
    // 채운 면의 속을 긁은 것
    let c = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0];
    !is_line(e) && cs(e, "fill") != "none" && r[2] - r[0] < (b[2] - b[0]) * 3.0 && r[3] - r[1] < (b[3] - b[1]) * 3.0 && c[0] > r[0] && c[0] < r[2] && c[1] > r[1] && c[1] < r[3]
}
fn like(kind: &str) {
    let sel = get_sel();
    let deep = v(|x| x.tool == "dir").unwrap_or(false);
    let l = pickable(deep);
    let first = leaves(&sel).into_iter().next();
    let key = |e: &Element| -> Option<String> { let t = tag(e); match kind {
        "fill" => (!is_line(e)).then(|| cs(e, "fill")).filter(|c| c != "none"),
        "stroke" => Some(cs(e, "stroke")).filter(|c| c != "none"),
        "sw" => (cs(e, "stroke") != "none").then(|| format!("{:.2}", px(&cs(e, "stroke-width")) / unit_of(e))),
        "pt" => (t == "text").then(|| format!("{:.1}", px(&cs(e, "font-size")) / unit_of(e) / 0.3528)),
        _ => None } };
    let out = match kind {
        "all" => l,
        "inv" => l.into_iter().filter(|e| !has_el(&sel, e)).collect(),
        "text" => l.into_iter().filter(|e| tag(e) == "text").collect(),
        "line" => l.into_iter().filter(is_line).collect(),
        _ => {
            let Some(f) = first else { note("먼저 하나를 골라 주세요"); return };
            let Some(want) = key(&f) else { note("고른 것에 그 값이 없습니다"); return };
            // 묶음 안의 것은 묶음째 고르지 않고 낱개로
            let l = root().map(|r| leaves_in(&r)).unwrap_or_default();
            l.into_iter().filter(|e| !locked(e) && shown(e) && key(e).as_deref() == Some(want.as_str())).collect()
        }
    };
    set_sel(out); paint();
}
fn px(t: &str) -> f64 { t.trim().trim_end_matches("px").parse().unwrap_or(0.0) }

// ───── 되돌리기 ─────
fn inner() -> String { root().map(|r| r.inner_html().replace("&nbsp;", "&#160;")).unwrap_or_default() }
/// 창 안의 앞가지를 뗀, 문서에 적을 글
fn plain(t: &str) -> String { t.replace("id=\"ved-", "id=\"").replace("url(#ved-", "url(#").replace("href=\"#ved-", "href=\"#").replace("url(&quot;#ved-", "url(&quot;#") }
fn mark() -> Snap {
    let l = all();
    let (sel, open, inn) = v(|x| (x.sel.clone(), x.open.clone(), x.inn.clone())).unwrap_or_default();
    Snap { svg: inner(), sel: sel.iter().filter_map(|e| idx(&l, e)).collect(), open: open.iter().filter_map(|e| idx(&l, e)).collect(), inn: inn.and_then(|e| idx(&l, &e)) }
}
/// 한 번 고침. 이름은 차이만으로 알 수 없는 것만
fn step(name: &str) {
    if let Some(r) = root() { art::gc(&r); }
    // 지워진 것은 고른 것에서 뺌
    let l = all();
    v(|x| { x.sel.retain(|e| has_el(&l, e)); x.open.retain(|e| has_el(&l, e)); if x.inn.as_ref().map(|e| !has_el(&l, e)).unwrap_or(false) { x.inn = None; } });
    let m = mark();
    let r = v(|x| {
        let old = x.hist[x.at].svg.clone();
        if old == m.svg { x.hist[x.at] = m; return None; }
        x.hist.truncate(x.at + 1); x.hist.push(m.clone());
        if x.hist.len() > 200 { x.hist.remove(0); }
        x.at = x.hist.len() - 1; x.ask = false;
        Some((x.k.clone(), old, m.svg))
    }).flatten();
    if let Some((k, a, b)) = r { trace::step(&k, &plain(&a), &plain(&b), name); }
    paint();
}
fn go(back: bool) {
    end_edit(true);
    let Some((k, sn)) = v(|x| {
        if x.dr.is_some() { return None; }
        let was = x.at;
        if back { if x.at == 0 { return None; } x.at -= 1; } else { if x.at + 1 >= x.hist.len() { return None; } x.at += 1; }
        x.pts.clear(); x.node = None; x.ask = false;
        let mut sn = x.hist[x.at].clone();
        // 값만 바뀐 것을 되돌릴 때는 방금 고치던 것을 그대로 고른 채로 둠
        let o = &x.hist[was];
        if back && o.svg.matches('<').count() == sn.svg.matches('<').count() { sn.sel = o.sel.clone(); sn.open = o.open.clone(); sn.inn = o.inn; }
        Some((x.k.clone(), sn))
    }).flatten() else { return };
    if back { trace::back(&k); } else { trace::again(&k); }
    load(&sn); paint();
}
fn load(sn: &Snap) {
    if let Some(r) = root() { r.set_inner_html(&sn.svg); }
    let l = all();
    let g = |v: &[usize]| v.iter().filter_map(|i| l.get(*i).cloned()).collect::<Vec<_>>();
    v(|x| { x.sel = g(&sn.sel); x.part.clear(); x.open = g(&sn.open); x.inn = sn.inn.and_then(|i| l.get(i).cloned()); });
}

// ───── 열기 · 저장 · 닫기 ─────
/// 고른 칸을 엶 (메뉴에서 부름). 도형도 그림도 아니면 안내만
pub fn open_sel() { match with(|a| a.sel.clone()).flatten() { Some(k) => open(&k), None => toast(T_NEED) } }
pub fn open(k: &str) {
    if on() { return; }
    let got = with(|a| {
        let d = a.s.dat.get(k).cloned();
        let sh = d.as_ref().map(v2614::is_shape).unwrap_or(false);
        if !sh && !(d.is_none() && is_pick(&a.kind_of(k))) { toast(T_NEED); return None; }
        if shp::locked(a, k, false) { return None; }
        let r = v269::rect(a, k);
        Some((d, r, a.s.lab.get(k).cloned().unwrap_or_default(), a.page_of(k)))
    }).flatten();
    let Some((d, r, _, pg)) = got else { return };
    shp::stop();
    let new = d.is_none();
    let d = d.unwrap_or_else(|| blank(r));
    let vb: Vec<f64> = d["vb"].as_array().map(|a| a.iter().map(fv).collect()).filter(|v: &Vec<f64>| v.len() == 4 && v[2] > 0.0 && v[3] > 0.0).unwrap_or(vec![0.0, 0.0, 100.0, 100.0]);
    let par: String = d["par"].as_str().unwrap_or("xMidYMid meet").chars().filter(|c| c.is_ascii_alphabetic() || *c == ' ').collect();
    let name = with(|a| a.s.tag.get(k).cloned()).flatten().filter(|t| !t.trim().is_empty());
    let el = create("div", ""); el.set_id("ved"); el.set_attribute("role", "dialog").ok(); el.set_attribute("aria-label", T_NAME).ok();
    let tools: String = TOOLS.iter().map(|t| format!(r#"<button data-vt="{}" aria-label="{}" title="{} ({})&#10;{}">{}<i>{}</i></button>"#, t.0, t.2, t.2, t.3, t.4, look::svg(t.1), if t.3 == "\\" { "\\" } else { t.3 })).collect();
    el.set_inner_html(&format!(r##"<div class="vtop"><b class="vti">{T_NAME}</b><span class="vwh">{}</span><span class="vsp"></span><span id="vopt"></span><span class="vsp"></span><button data-va="undo" title="되돌리기 (Ctrl+Z)">{}</button><button data-va="redo" title="다시 하기 (Ctrl+Shift+Z)">{}</button><span class="vln"></span><button data-va="out" title="작게 (Ctrl+-)">{}</button><button data-va="fit" id="vzm" title="창에 맞추기 (Ctrl+0)"></button><button data-va="in" title="크게 (Ctrl++)">{}</button><span class="vln"></span><span id="vask"></span><button data-va="file" class="vtx" title="이 칸을 svg 파일 하나로 저장합니다. 그림과 레이어가 파일 안에 함께 들어갑니다">스마트 오브젝트로 저장</button><button data-va="close" class="vtx">{T_CLOSE}</button><button data-va="done" class="vtx pri" title="Ctrl+S는 창을 닫지 않고 저장">{T_SAVE}</button></div>
<div class="vmid"><div class="vtools">{tools}</div><div id="vstage"><div id="vback"></div><div id="vpage"><svg id="vsvg" class="shp" xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="{} {} {} {}" preserveAspectRatio="{}">{}</svg></div><svg id="vov"></svg><input id="vtin" spellcheck="false" aria-label="글"></div>
<div id="vside"><div id="vprop"></div><div class="vlh"><b>레이어</b><button data-va="group" title="묶기 (Ctrl+G)">{}</button><button data-va="ungroup" title="묶음 풀기 (Ctrl+Shift+G)">{}</button><button data-va="rm" title="지우기 (Delete)">{}</button></div><div id="vlay"></div></div></div><div class="vfoot"><span id="vmsg"></span><span id="vpos"></span></div>"##,
        esc(&match name { Some(n) => format!("{}페이지 · {}", pg + 1, n), None => format!("{}페이지", pg + 1) }), look::svg("undo"), look::svg("redo"), look::svg("zoomout"), look::svg("zoomin"),
        vb[0], vb[1], vb[2], vb[3], par, v2614::clean(&pool::svg(&d), PRE), look::svg("group"), look::svg("ungroup"), look::svg("trash")));
    let Some(body) = doc().body() else { return };
    body.append_child(&el).ok();
    cls(&body, "veding", true);
    // 그림 위에 얹은 도형이면 그림도 뒤에 보임
    if let (Some(b), Some(bk)) = (blk(k), q("#vback")) {
        if let Ok(c) = b.clone_node_with_deep(true) {
            let c: Element = c.unchecked_into();
            for e in qa_in(&c, "svg.shp,.lb,.src,.hdl,.shpov,.bar,.stp") { e.remove(); }
            for e in std::iter::once(c.clone()).chain(qa_in(&c, "*")) { for n in ["id", "data-k", "contenteditable", "tabindex"] { let _ = e.remove_attribute(n); } }
            for x in ["sel", "shped", "edited", "msel"] { cls(&c, x, false); }
            for (p, x) in [("left", "0"), ("top", "0"), ("margin", "0"), ("transform", "none"), ("outline", "none"), ("opacity", "1")] { css(&c, p, x); }
            let o = he(&b); css(&c, "width", &format!("{}px", o.offset_width())); css(&c, "height", &format!("{}px", o.offset_height()));
            bk.set_attribute("data-w", &o.offset_width().to_string()).ok();
            bk.append_child(&c).ok();
        }
    }
    let recent = win().local_storage().ok().flatten().and_then(|l| l.get_item("pas-ved-colors").ok().flatten()).map(|t| t.split(' ').filter(|c| c.len() == 7 && c.starts_with('#')).map(|c| c.to_string()).collect()).unwrap_or_default();
    VV.with(|x| *x.borrow_mut() = Some(V { k: k.into(), z: 1.0, ox: 0.0, oy: 0.0, mm: [r[2].max(1.0), r[3].max(1.0)], new, tool: "sel".into(), sel: vec![], inn: None, open: vec![], node: None, part: vec![], hist: vec![], at: 0, saved: String::new(),
        cur: Cur { fill: "none".into(), stroke: "#1b272b".into(), sw: 0.2, dash: String::new(), ms: String::new(), me: String::new(), es: "100".into(), pt: 8.0 }, act: "stroke", recent, clip: vec![], dr: None, pts: vec![], mouse: [0.0; 2], sx: vec![], sy: vec![], sp: vec![], gl: (None, None), snap: true, whole: false, elbow: false, space: false, edit: None, ask: false, lock_ar: false }));
    fit();
    // 새로 그리는 것은 이 도형에서 많이 쓰인 글자 크기 · 선을 따름
    let l = root().map(|r| leaves_in(&r)).unwrap_or_default();
    let many = |t: Vec<String>| { let mut c: BTreeMap<String, usize> = BTreeMap::new(); for x in t { *c.entry(x).or_default() += 1; } c.into_iter().max_by_key(|x| x.1).map(|x| x.0) };
    if let Some(p) = many(l.iter().filter(|e| tag(e) == "text").map(|e| format!("{:.1}", px(&cs(e, "font-size")) / unit_of(e) / 0.3528)).collect()).and_then(|t| t.parse::<f64>().ok()).filter(|p| *p > 0.5) { v(|x| x.cur.pt = p); }
    if let Some((w0, c)) = many(l.iter().filter(|e| is_line(e) && cs(e, "stroke") != "none").map(|e| format!("{:.2} {}", px(&cs(e, "stroke-width")) / unit_of(e), hexof(&cs(e, "stroke")))).collect()).and_then(|t| t.split_once(' ').map(|(a, b)| (a.parse::<f64>().unwrap_or(0.2), b.to_string()))) { v(|x| { x.cur.sw = w0.max(0.05); if !c.is_empty() { x.cur.stroke = c; } }); }
    let m = mark();
    v(|x| { x.saved = m.svg.clone(); x.hist.push(m); });
    paint();
    el.set_attribute("tabindex", "-1").ok(); let _ = he(&el).focus();
}
fn blank(r: [f64; 4]) -> Value { json!({"종류": "도형", "vb": [0, 0, r2(r[2]), r2(r[3])], "par": "xMidYMid meet", "svg": ""}) }
fn dirty() -> bool { v(|x| x.hist[x.at].svg != x.saved).unwrap_or(false) }
/// 창에 칸으로 옮기지 않은 것이 있나 (적고 있는 글 · 찍고 있는 펜까지)
pub fn unsaved() -> bool {
    let Ok(Some((d, t))) = VV.try_with(|x| x.try_borrow().ok().and_then(|x| x.as_ref().map(|x| (x.hist[x.at].svg != x.saved || x.pts.len() > 1, x.edit.as_ref().map(|e| e.0.clone()))))) else { return false };
    d || t.map(|t| { let i = q("#vtin").and_then(|i| i.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value()).unwrap_or_default(); !i.trim().is_empty() && i != t.text_content().unwrap_or_default() }).unwrap_or(false)
}
/// 문서를 떠나는 일 앞에: 이 창에 남은 것이 있으면 알리고 true (떠나지 않음)
pub fn first() -> bool { let y = unsaved(); if y { note(w::VED_FIRST); toast(w::VED_FIRST); } y }
fn save() -> bool {
    end_edit(true); pen_end();
    if !dirty() { return true; }
    let Some((k, t, new)) = v(|x| (x.k.clone(), x.hist[x.at].svg.clone(), x.new)) else { return false };
    let t2 = v2614::clean(&plain(&t), "");
    if t2.is_empty() && !t.trim().is_empty() { note("저장하지 못했습니다. 되돌리기를 한 번 누르고 다시 저장해 주세요"); return false; }
    if !new && !with(|a| a.s.dat.contains_key(&k)).unwrap_or(false) { note("이 칸이 문서에서 없어져 저장하지 못했습니다"); return false; }
    with(|a| {
        a.snap();
        if new { let r = v269::rect(a, &k); a.s.dat.insert(k.clone(), blank(r)); }
        if let Some(d) = a.s.dat.get_mut(&k) { d["svg"] = json!(t2); pool::pack(d); }
        shp::commit(a);
    });
    saved(&k);
    v(|x| { x.saved = t; x.new = false; });
    true
}
/// 칸에 저장한 바로 뒤에 불림. 컴포넌트를 쓴 곳에 함께 반영하는 일(여덟 자리 코드)이 붙을 자리
fn saved(_k: &str) {}
fn close(keep: bool) {
    end_edit(keep);
    let k = v(|x| x.k.clone()).unwrap_or_default();
    let d = dirty();
    if keep { if !save() { return; } } else { if d && !v(|x| x.ask).unwrap_or(false) { v(|x| x.ask = true); bar(); return; } if d { trace::drop(&k); } }
    VV.with(|x| *x.borrow_mut() = None);
    if let Some(e) = q("#ved") { e.remove(); }
    if let Some(b) = doc().body() { cls(&b, "veding", false); }
    if keep && d { toast(T_SAVED); }
    super::winlink::again();
}
fn note(t: &str) { if let Some(e) = q("#vmsg") { e.set_text_content(Some(t)); cls(&e, "hot", true); } }

// ───── 보는 자리 ─────
fn stage() -> [f64; 4] { q("#vstage").map(|e| bb(&e)).unwrap_or([0.0, 0.0, 800.0, 600.0]) }
fn fit() { let s = stage(); let (sw, sh) = (s[2] - s[0], s[3] - s[1]); v(|x| { x.z = ((sw - 70.0) / x.mm[0]).min((sh - 60.0) / x.mm[1]).max(0.2); x.ox = (sw - x.mm[0] * x.z) / 2.0; x.oy = (sh - x.mm[1] * x.z) / 2.0; }); lay(); }
fn zoom(f: f64, at: Option<P>) {
    let s = stage();
    let c = at.map(|p| [p[0] - s[0], p[1] - s[1]]).unwrap_or([(s[2] - s[0]) / 2.0, (s[3] - s[1]) / 2.0]);
    v(|x| { let z = (x.z * f).clamp(0.3, 400.0); let k = z / x.z; x.ox = c[0] - (c[0] - x.ox) * k; x.oy = c[1] - (c[1] - x.oy) * k; x.z = z; });
    lay(); over();
}
fn lay() {
    let Some((z, ox, oy, mm)) = v(|x| (x.z, x.ox, x.oy, x.mm)) else { return };
    let (wd, ht) = (mm[0] * z, mm[1] * z);
    for id in ["#vpage", "#vback"] { if let Some(p) = q(id) { for (n, x) in [("left", ox), ("top", oy), ("width", wd), ("height", ht)] { css(&p, n, &format!("{:.2}px", x)); } } }
    if let Some(b) = q("#vback") { if let (Some(c), Ok(o)) = (b.first_element_child(), data(&b, "w").parse::<f64>()) { css(&c, "transform", &format!("scale({})", wd / o.max(1.0))); css(&c, "transform-origin", "0 0"); } }
    if let Some(e) = q("#vzm") { let mpp = 96.0 / 25.4; e.set_text_content(Some(&format!("{:.0}%", z / mpp * 100.0))); }
}

// ───── 화면 표시: 고른 것 · 손잡이 · 그리는 중 ─────
fn handles(b: [f64; 4]) -> [P; 8] { let (cx, cy) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0); [[b[0], b[1]], [cx, b[1]], [b[2], b[1]], [b[2], cy], [b[2], b[3]], [cx, b[3]], [b[0], b[3]], [b[0], cy]] }
/// 손잡이를 두는 네모 (아주 얇은 것은 손잡이끼리 겹치지 않게 조금 벌림)
fn hbox(sel: &[Element]) -> Option<[f64; 4]> { join(sel).map(|b| { let (px_, py) = (((14.0 - (b[2] - b[0])) / 2.0).max(3.0), ((14.0 - (b[3] - b[1])) / 2.0).max(3.0)); [b[0] - px_, b[1] - py, b[2] + px_, b[3] + py] }) }
fn quad(e: &Element) -> Vec<P> {
    let r = Reflect::get(e, &"getBBox".into()).ok().and_then(|f| f.dyn_into::<Function>().ok()).and_then(|f| f.call0(e).ok());
    let (Some(r), Some(m)) = (r, ctm(e)) else { return vec![] };
    let g = |k: &str| Reflect::get(&r, &k.into()).ok().and_then(|x| x.as_f64()).unwrap_or(0.0);
    let (x, y, a, b) = (g("x"), g("y"), g("width"), g("height"));
    [[x, y], [x + a, y], [x + a, y + b], [x, y + b]].iter().map(|p| fwd(m, *p)).collect()
}
fn over() {
    let Some(ov) = q("#vov") else { return };
    let st = stage();
    let Some((sel, tool, dr, pts, mouse, gl, node, elbow, inn)) = v(|x| (x.sel.clone(), x.tool.clone(), x.dr.clone(), x.pts.clone(), x.mouse, x.gl, x.node, x.elbow, x.inn.clone())) else { return };
    let l = |p: P| [p[0] - st[0], p[1] - st[1]];
    let poly = |v: &[P], c: &str, z: bool| format!(r#"<{} class="{}" points="{}"/>"#, if z { "polygon" } else { "polyline" }, c, v.iter().map(|p| { let p = l(*p); format!("{:.1},{:.1}", p[0], p[1]) }).collect::<Vec<_>>().join(" "));
    let bx = |b: [f64; 4], c: &str| poly(&[[b[0], b[1]], [b[2], b[1]], [b[2], b[3]], [b[0], b[3]]], c, true);
    let dot = |p: P, c: &str, r: f64| { let p = l(p); format!(r#"<rect class="{}" x="{:.1}" y="{:.1}" width="{}" height="{}"/>"#, c, p[0] - r, p[1] - r, r * 2.0, r * 2.0) };
    let mut h = bx(page(), "vpg");
    if let Some(e) = &inn { h += &bx({ let b = bb(e); [b[0] - 5.0, b[1] - 5.0, b[2] + 5.0, b[3] + 5.0] }, "vin"); }
    for e in sel.iter().take(800) {
        // 네모 · 선은 제 모양대로, 굽은 것도 제 모양대로, 글과 묶음은 둘레 네모
        if tag(e) == "path" { if let (Some(m), Some(d)) = (ctm(e), e.get_attribute("d")) { h += &format!(r#"<path class="vo" transform="matrix({} {} {} {} {} {})" d="{}"/>"#, m[0], m[1], m[2], m[3], m[4] - st[0], m[5] - st[1], esc(&d)); continue; } }
        if let (Some(m), Some(sg)) = (ctm(e), segs(e)) { h += &poly(&sg.iter().map(|s| fwd(m, [s.1[0], s.1[1]])).collect::<Vec<_>>(), "vo", !is_line(e)); continue; }
        let p = quad(e); if !p.is_empty() { h += &poly(&p, "vo", true); }
    }
    if tool == "dir" && sel.len() > 1 && sel.len() <= 300 {
        let part = v(|x| x.part.clone()).unwrap_or_default();
        for e in &sel { if let (Some(m), Some(sg)) = (ctm(e), segs(e)) { let n = part.iter().find(|x| same(&x.0, e)).map(|x| &x.1); for (i, a) in anchors(&sg).iter().enumerate().filter(|a| !a.1.ctl) { h += &dot(fwd(m, a.p), if n.map(|n| n.contains(&i)).unwrap_or(true) { "vh on" } else { "vh" }, 2.2); } } }
    }
    let part1: Vec<usize> = v(|x| x.part.first().map(|p| p.1.clone())).flatten().unwrap_or_default();
    let busy = matches!(dr, Some(Dr::Move { moved: true, .. }) | Some(Dr::Turn { .. }));
    if tool == "dir" && sel.len() == 1 {
        if let Some((sg, m)) = segs(&sel[0]).zip(ctm(&sel[0])) {
            for (i, a) in anchors(&sg).iter().enumerate() {
                if a.ctl { if let Some(o) = a.of { h += &poly(&[fwd(m, a.p), fwd(m, o)], "vo", false); } let p = l(fwd(m, a.p)); h += &format!(r#"<circle class="vh" cx="{:.1}" cy="{:.1}" r="3.5"/>"#, p[0], p[1]); }
                else { h += &dot(fwd(m, a.p), if node == Some(i) || part1.contains(&i) { "vh on" } else { "vh" }, 3.5); }
            }
        }
    } else if !busy && tool == "sel" {
        if let Some(b) = hbox(&sel) {
            h += &bx(b, "vb");
            for p in handles(b) { h += &dot(p, "vh", 3.5); }
            let c = l([(b[0] + b[2]) / 2.0, b[1]]);
            h += &format!(r#"<path class="vo" d="M{0:.1} {1:.1}V{2:.1}"/><circle class="vh" cx="{0:.1}" cy="{2:.1}" r="4.5"/>"#, c[0], c[1], c[1] - 22.0);
        }
    }
    if let Some(x) = gl.0 { h += &poly(&[[x, st[1]], [x, st[3]]], "vg", false); }
    if let Some(y) = gl.1 { h += &poly(&[[st[0], y], [st[2], y]], "vg", false); }
    match &dr {
        Some(Dr::Band { x, y, x2, y2, .. }) => h += &bx([x.min(*x2), y.min(*y2), x.max(*x2), y.max(*y2)], "vband"),
        Some(Dr::Shape { a, b }) => h += &match tool.as_str() { "line" => poly(&[*a, *b], "vdraw", false), "oval" => { let (a, b) = (l(*a), l(*b)); format!(r#"<ellipse class="vdraw" cx="{:.1}" cy="{:.1}" rx="{:.1}" ry="{:.1}"/>"#, (a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[0] - b[0]).abs() / 2.0, (a[1] - b[1]).abs() / 2.0) }, _ => bx([a[0], a[1], b[0], b[1]], "vdraw") },
        _ => {}
    }
    if !pts.is_empty() {
        if let Some(m) = root().and_then(|r| ctm(&r)) {
            if tool == "note" { h += &poly(&elbow_pts(fwd(m, pts[0].0), mouse, elbow), "vdraw", false); }
            else {
                let mut p2 = pts.clone(); if !matches!(dr, Some(Dr::Pen)) { let q = inv(m, mouse[0], mouse[1]); p2.push((q, q)); }
                let sm = [m[0], m[1], m[2], m[3], m[4] - st[0], m[5] - st[1]];
                h += &format!(r#"<path class="vdraw" d="{}"/>"#, pen_d(&p2.iter().map(|(a, b)| (fwd(sm, *a), fwd(sm, *b))).collect::<Vec<_>>(), false));
                for (a, b) in &pts { h += &dot(fwd(m, *a), "vh", 3.0); if a != b { h += &poly(&[fwd(m, *a), fwd(m, *b)], "vo", false); } }
            }
        }
    }
    ov.set_inner_html(&h);
}
fn elbow_pts(a: P, b: P, side: bool) -> Vec<P> { if (a[0] - b[0]).abs() < 1.0 || (a[1] - b[1]).abs() < 1.0 { vec![a, b] } else if side { vec![a, [b[0], a[1]], b] } else { vec![a, [a[0], b[1]], b] } }

// ───── 꼭짓점 (굽은 선까지) ─────
type Seg = (char, Vec<f64>);
struct An { p: P, seg: usize, off: usize, ctl: bool, of: Option<P> }
/// 길을 절대 좌표로 풀어 씀
fn parse(d: &str) -> Option<Vec<Seg>> {
    let mut raw: Vec<(char, String)> = vec![];
    for ch in d.chars() { if ch.is_ascii_alphabetic() && ch != 'e' && ch != 'E' { raw.push((ch, String::new())); } else if let Some(s) = raw.last_mut() { s.1.push(ch); } }
    let (mut o, mut c, mut st): (Vec<Seg>, P, P) = (vec![], [0.0; 2], [0.0; 2]);
    for (ch, t) in raw {
        let n = nums(&t); let r = ch.is_ascii_lowercase(); let up_ = ch.to_ascii_uppercase();
        let size = match up_ { 'M' | 'L' | 'T' => 2, 'H' | 'V' => 1, 'C' => 6, 'S' | 'Q' => 4, 'A' => 7, 'Z' => 0, _ => return None };
        if size == 0 { o.push(('Z', vec![])); c = st; continue; }
        if n.is_empty() || n.len() % size != 0 { return None; }
        for (i, q) in n.chunks(size).enumerate() {
            let b = if r { c } else { [0.0; 2] };
            let (k, q): Seg = match up_ {
                'H' => ('L', vec![q[0] + b[0], c[1]]), 'V' => ('L', vec![c[0], q[0] + b[1]]),
                'A' => ('A', vec![q[0], q[1], q[2], q[3], q[4], q[5] + b[0], q[6] + b[1]]),
                x => (if x == 'M' && i > 0 { 'L' } else { x }, q.iter().enumerate().map(|(j, v)| v + b[j % 2]).collect()),
            };
            c = [q[q.len() - 2], q[q.len() - 1]];
            if k == 'M' { st = c; }
            o.push((k, q));
        }
    }
    Some(o)
}
fn write(v: &[Seg]) -> String { v.iter().map(|(c, n)| format!("{}{}", c, n.iter().map(|x| n2(*x)).collect::<Vec<_>>().join(" "))).collect() }
fn segs(e: &Element) -> Option<Vec<Seg>> {
    match tag(e).as_str() {
        "path" => parse(&e.get_attribute("d")?).filter(|v| v.len() <= 400),
        "line" | "polyline" | "polygon" | "rect" => { let p = verts(e); (!p.is_empty()).then(|| p.iter().enumerate().map(|(i, p)| (if i == 0 { 'M' } else { 'L' }, p.to_vec())).collect()) }
        _ => None,
    }
}
fn anchors(v: &[Seg]) -> Vec<An> {
    let mut o = vec![]; let mut c: Option<P> = None;
    for (i, (k, n)) in v.iter().enumerate() {
        if n.len() < 2 { continue; }
        let e = [n[n.len() - 2], n[n.len() - 1]];
        match k { 'C' => { o.push(An { p: [n[0], n[1]], seg: i, off: 0, ctl: true, of: c }); o.push(An { p: [n[2], n[3]], seg: i, off: 2, ctl: true, of: Some(e) }); } 'Q' | 'S' => o.push(An { p: [n[0], n[1]], seg: i, off: 0, ctl: true, of: Some(e) }), _ => {} }
        o.push(An { p: e, seg: i, off: n.len() - 2, ctl: false, of: None });
        c = Some(e);
    }
    o
}
/// 한 점을 옮긴 새 길 (꼭짓점이면 붙은 손잡이도 함께)
fn node_to(base: &[Seg], i: usize, p: P) -> Vec<Seg> {
    let a = anchors(base); let mut o = base.to_vec();
    let Some(a) = a.get(i) else { return o };
    let d = [p[0] - a.p[0], p[1] - a.p[1]];
    let mv = |n: &mut Vec<f64>, at: usize| { n[at] += d[0]; n[at + 1] += d[1]; };
    mv(&mut o[a.seg].1, a.off);
    if !a.ctl {
        if o[a.seg].0 == 'C' { mv(&mut o[a.seg].1, 2); }
        if o.get(a.seg + 1).map(|s| s.0 == 'C').unwrap_or(false) { mv(&mut o[a.seg + 1].1, 0); }
    }
    o
}
fn put_segs(e: &Element, v: &[Seg], i: usize) {
    let p: Vec<P> = v.iter().filter(|s| s.1.len() >= 2).map(|s| [s.1[s.1.len() - 2], s.1[s.1.len() - 1]]).collect();
    match tag(e).as_str() { "path" => { let _ = e.set_attribute("d", &write(v)); } _ => shp::put_verts(e, &p, i) }
}
fn node_del() -> bool {
    let Some((e, i)) = v(|x| x.sel.first().cloned().zip(x.node)).flatten() else { return false };
    let Some(mut sg) = segs(&e) else { return false };
    let a = anchors(&sg);
    let Some(n) = a.get(i).filter(|n| !n.ctl) else { return false };
    if matches!(tag(&e).as_str(), "line" | "rect") || a.iter().filter(|x| !x.ctl).count() <= 2 { note("이 꼭짓점은 뺄 수 없습니다"); return true; }
    let first = sg[n.seg].0 == 'M'; sg.remove(n.seg);
    if first { if let Some(s) = sg.get_mut(n.seg) { let l = s.1.len(); if l >= 2 { *s = ('M', s.1[l - 2..].to_vec()); } } }
    put_segs(&e, &sg, 0); v(|x| x.node = None); step("꼭짓점 빼기"); true
}
/// 선 위를 두 번 누르면 그 자리에 꼭짓점
fn node_add(e: &Element, x: f64, y: f64) -> bool {
    if tag(e) == "line" || tag(e) == "rect" { // 꺾을 수 있는 모양으로 바꿈
        return false;
    }
    let (Some(sg), Some(m)) = (segs(e), ctm(e)) else { return false };
    let p = inv(m, x, y);
    let mut best: Option<(f64, usize, P)> = None; let mut c: Option<P> = None; let mut st = [0.0; 2];
    let closed = tag(e) == "polygon";
    let mut l: Vec<(usize, char, P)> = sg.iter().enumerate().filter(|s| s.1 .1.len() >= 2 || s.1 .0 == 'Z').map(|(i, s)| (i, s.0, if s.0 == 'Z' { [f64::NAN; 2] } else { [s.1[s.1.len() - 2], s.1[s.1.len() - 1]] })).collect();
    if closed { l.push((sg.len(), 'Z', [f64::NAN; 2])); }
    for (i, k, q) in l {
        let q = if k == 'Z' { st } else { q };
        if k == 'M' { st = q; }
        if let (Some(a), true) = (c, matches!(k, 'L' | 'Z')) {
            let (dx, dy) = (q[0] - a[0], q[1] - a[1]); let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
            let w0 = [a[0] + dx * t, a[1] + dy * t]; let d = (w0[0] - p[0]).hypot(w0[1] - p[1]) * scale(m);
            if best.map(|b| d < b.0).unwrap_or(true) { best = Some((d, i, w0)); }
        }
        c = Some(q);
    }
    let Some((d, i, q)) = best else { return false };
    if d > 6.0 { return false; }
    let mut sg = sg; sg.insert(i.min(sg.len()), ('L', q.to_vec()));
    put_segs(e, &sg, 0); step("꼭짓점 더하기"); true
}

// ───── 크기 바꾸기: 선 굵기는 그대로 두고 모양의 값만 ─────
fn num_at(e: &Element, n: &str) -> f64 { e.get_attribute(n).and_then(|t| t.trim_end_matches("px").split([' ', ',']).next().and_then(|t| t.parse().ok())).unwrap_or(0.0) }
/// x → sx·x + o[0], y → sy·y + o[1] (부모 좌표)
fn bake(e: &Element, sx: f64, sy: f64, o: P) {
    let t = e.get_attribute("transform").unwrap_or_default(); let t = t.trim();
    let tr = if t.is_empty() { Some([0.0; 2]) } else if t.starts_with("translate(") && t.matches('(').count() == 1 { let n = nums(t); Some([n.first().copied().unwrap_or(0.0), n.get(1).copied().unwrap_or(0.0)]) } else { None };
    let tg = tag(e);
    let whole = |e: &Element| put_m(e, mul([sx, 0.0, 0.0, sy, o[0], o[1]], own(e)));
    let Some(tr) = tr else { whole(e); return };
    let o2 = [sx * tr[0] + o[0] - tr[0], sy * tr[1] + o[1] - tr[1]];
    let f = |p: P| [sx * p[0] + o2[0], sy * p[1] + o2[1]];
    let set = |n: &str, x: f64| { let _ = e.set_attribute(n, &n2(x)); };
    match tg.as_str() {
        "g" => { if e.has_attribute("clip-path") || e.has_attribute("mask") { whole(e); return; } for c in kids(e) { bake(&c, sx, sy, o2); } }
        "rect" | "image" => { let p = f([num_at(e, "x"), num_at(e, "y")]); set("x", p[0]); set("y", p[1]); set("width", num_at(e, "width") * sx); set("height", num_at(e, "height") * sy); }
        "ellipse" => { let p = f([num_at(e, "cx"), num_at(e, "cy")]); set("cx", p[0]); set("cy", p[1]); set("rx", num_at(e, "rx") * sx); set("ry", num_at(e, "ry") * sy); }
        "circle" if (sx - sy).abs() < 1e-4 => { let p = f([num_at(e, "cx"), num_at(e, "cy")]); set("cx", p[0]); set("cy", p[1]); set("r", num_at(e, "r") * sx); }
        "line" => for (a, b) in [("x1", "y1"), ("x2", "y2")] { let p = f([num_at(e, a), num_at(e, b)]); set(a, p[0]); set(b, p[1]); },
        "polyline" | "polygon" => { let n = nums(&e.get_attribute("points").unwrap_or_default()); let _ = e.set_attribute("points", &n.chunks(2).filter(|c| c.len() == 2).map(|c| { let p = f([c[0], c[1]]); format!("{},{}", n2(p[0]), n2(p[1])) }).collect::<Vec<_>>().join(" ")); }
        "path" => {
            let Some(sg) = parse(&e.get_attribute("d").unwrap_or_default()).filter(|v| v.iter().all(|s| s.0 != 'A' || (sx - sy).abs() < 1e-4 || s.1[2] == 0.0)) else { whole(e); return };
            let v: Vec<Seg> = sg.into_iter().map(|(c, n)| if c == 'A' { let p = f([n[5], n[6]]); (c, vec![n[0] * sx, n[1] * sy, n[2], n[3], n[4], p[0], p[1]]) } else { (c, n.chunks(2).flat_map(|q| f([q[0], q[1]])).collect()) }).collect();
            let _ = e.set_attribute("d", &write(&v));
        }
        "text" => {
            // 글자는 찌그러뜨리지 않음: 두 쪽을 함께 바꿀 때만 크기가 바뀜
            let k = if (sx - 1.0).abs() > 1e-6 && (sy - 1.0).abs() > 1e-6 { (sx * sy).sqrt() } else { 1.0 };
            for x in std::iter::once(e.clone()).chain(qa_in(e, "tspan")) {
                let own_ = same(&x, e);
                if own_ || x.has_attribute("x") { let _ = x.set_attribute("x", &n2(sx * num_at(&x, "x") + o2[0])); }
                if own_ || x.has_attribute("y") { let _ = x.set_attribute("y", &n2(sy * num_at(&x, "y") + o2[1])); }
                if k != 1.0 { for a in ["dx", "dy"] { if x.has_attribute(a) && !x.get_attribute(a).unwrap_or_default().contains("em") { let _ = x.set_attribute(a, &n2(num_at(&x, a) * k)); } } if own_ || x.has_attribute("font-size") || x.get_attribute("style").unwrap_or_default().contains("font-size") { let z = px(&cs(&x, "font-size")); if z > 0.0 { put(&x, "font-size", &n2(z * k)); } } }
            }
        }
        _ => whole(e),
    }
}
/// 화면 네모 a를 b로 (부모가 돌아가 있으면 변환으로)
fn fit_box(its: &[It], a: [f64; 4], b: [f64; 4]) {
    let k = |i: usize| { let w0 = a[i + 2] - a[i]; if w0 < 0.3 { 1.0 } else { ((b[i + 2] - b[i]) / w0).max(0.001) } };
    let (sx, sy) = (k(0), k(1));
    for it in its {
        reset(it);
        let sm = [sx, 0.0, 0.0, sy, b[0] - a[0] * sx, b[1] - a[1] * sy];
        if it.p[1].abs() > 1e-6 || it.p[2].abs() > 1e-6 { place(it, sm); continue; }
        let m = mul(mul(minv(it.p), sm), it.p);
        bake(&it.e, m[0], m[3], [m[4], m[5]]);
    }
}

// ───── 자석 ─────
fn magnets(skip: &[Element], points: bool) {
    let p = page();
    let (mut sx, mut sy, mut sp) = (vec![p[0], (p[0] + p[2]) / 2.0, p[2]], vec![p[1], (p[1] + p[3]) / 2.0, p[3]], vec![]);
    let l = root().map(|r| leaves_in(&r)).unwrap_or_default();
    let st = stage();
    for e in l.iter().filter(|e| shown(e) && !skip.iter().any(|s| s.contains(Some(e)))).take(2500) {
        let b = bb(e);
        if b[2] < st[0] || b[0] > st[2] || b[3] < st[1] || b[1] > st[3] { continue; }
        for x in [b[0], (b[0] + b[2]) / 2.0, b[2]] { sx.push(x); } for y in [b[1], (b[1] + b[3]) / 2.0, b[3]] { sy.push(y); }
        if points {
            if let (Some(m), false) = (ctm(e), sp.len() > 6000) { if let Some(sg) = segs(e) { for a in anchors(&sg).iter().filter(|a| !a.ctl) { sp.push(fwd(m, a.p)); } } }
            if tag(e) != "text" { sp.push([(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]); }
        }
    }
    v(|x| { x.sx = sx; x.sy = sy; x.sp = sp; x.gl = (None, None); });
}
fn near(l: &[f64], c: &[f64]) -> Option<(f64, f64)> { let mut b: Option<(f64, f64)> = None; for x in l { for y in c { let d = x - y; if d.abs() <= NEAR && b.map(|b| d.abs() < b.0.abs()).unwrap_or(true) { b = Some((d, *x)); } } } b }
/// 점 하나를 가까운 끝점 · 줄에 붙임
fn stick(x: f64, y: f64, free: bool) -> P {
    v(|s| {
        s.gl = (None, None);
        if !s.snap || free { return [x, y]; }
        if let Some(p) = s.sp.iter().filter(|p| (p[0] - x).hypot(p[1] - y) <= NEAR + 1.0).min_by(|a, b| (a[0] - x).hypot(a[1] - y).total_cmp(&(b[0] - x).hypot(b[1] - y))).copied() { s.gl = (Some(p[0]), Some(p[1])); return p; }
        let (a, b) = (near(&s.sx, &[x]), near(&s.sy, &[y]));
        s.gl = (a.map(|a| a.1), b.map(|b| b.1));
        [x + a.map(|a| a.0).unwrap_or(0.0), y + b.map(|b| b.0).unwrap_or(0.0)]
    }).unwrap_or([x, y])
}
fn straight(a: P, b: P) -> P { let (dx, dy) = (b[0] - a[0], b[1] - a[1]); let g = (dy.atan2(dx) / (std::f64::consts::PI / 4.0)).round() * (std::f64::consts::PI / 4.0); let l = dx * g.cos() + dy * g.sin(); [a[0] + l * g.cos(), a[1] + l * g.sin()] }

// ───── 옮기기 · 맞추기 · 차례 · 묶기 ─────
fn move_mm(dx: f64, dy: f64, name: &str) {
    let sel = get_sel(); if sel.is_empty() || (dx == 0.0 && dy == 0.0) { return; }
    let z = v(|x| x.z).unwrap_or(1.0);
    for it in items(&sel) { move_px(&it, dx * z, dy * z); }
    step(name);
}
fn turn(deg: f64) {
    let sel = get_sel(); let Some(b) = join(&sel) else { return };
    let m = rot_m([(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0], deg);
    for it in items(&sel) { place(&it, m); }
    step("");
}
fn rot_m(c: P, deg: f64) -> M { let (s, k) = deg.to_radians().sin_cos(); [k, s, -s, k, c[0] - k * c[0] + s * c[1], c[1] - s * c[0] - k * c[1]] }
fn align(how: &str) {
    let sel = get_sel(); if sel.is_empty() { return; }
    let one = sel.len() == 1;
    let bs: Vec<[f64; 4]> = sel.iter().map(bb).collect();
    let t = if one { page() } else { match join(&sel) { Some(b) => b, None => return } };
    let its = items(&sel);
    match how {
        "h" | "v" => {
            if sel.len() < 3 { note("셋 넘게 골라야 고르게 놓을 수 있습니다"); return; }
            let a = if how == "h" { 0 } else { 1 };
            let mut o: Vec<usize> = (0..bs.len()).collect(); o.sort_by(|x, y| (bs[*x][a] + bs[*x][a + 2]).total_cmp(&(bs[*y][a] + bs[*y][a + 2])));
            let sum: f64 = bs.iter().map(|b| b[a + 2] - b[a]).sum();
            let g = (t[a + 2] - t[a] - sum) / (sel.len() - 1) as f64; let mut p = t[a];
            for i in o { let d = p - bs[i][a]; if a == 0 { move_px(&its[i], d, 0.0); } else { move_px(&its[i], 0.0, d); } p += bs[i][a + 2] - bs[i][a] + g; }
        }
        _ => for (it, b) in its.iter().zip(&bs) {
            let (dx, dy) = match how { "l" => (t[0] - b[0], 0.0), "r" => (t[2] - b[2], 0.0), "c" => ((t[0] + t[2] - b[0] - b[2]) / 2.0, 0.0), "t" => (0.0, t[1] - b[1]), "b" => (0.0, t[3] - b[3]), _ => (0.0, (t[1] + t[3] - b[1] - b[3]) / 2.0) };
            move_px(it, dx, dy);
        },
    }
    step(&format!("맞추기: {}", ALIGNS.iter().find(|a| a.0 == how).map(|a| a.1).unwrap_or("")));
}
/// 첫 것은 두고 나머지를 정한 간격으로
fn gap(mm: f64, down: bool) {
    let sel = get_sel(); if sel.len() < 2 { note("둘 넘게 골라 주세요"); return; }
    let z = v(|x| x.z).unwrap_or(1.0); let a = down as usize;
    let bs: Vec<[f64; 4]> = sel.iter().map(bb).collect(); let its = items(&sel);
    let mut o: Vec<usize> = (0..bs.len()).collect(); o.sort_by(|x, y| bs[*x][a].total_cmp(&bs[*y][a]));
    let mut p = bs[o[0]][a];
    for i in o { let d = p - bs[i][a]; if down { move_px(&its[i], 0.0, d); } else { move_px(&its[i], d, 0.0); } p += bs[i][a + 2] - bs[i][a] + mm * z; }
    step(&format!("간격 {}mm", n2(mm)));
}
/// 여러 개를 견줄 때: 하나하나 훑지 않고 바로 찾음 (도면은 선이 수천 개)
fn set_of(l: &[Element]) -> js_sys::Set { let s = js_sys::Set::new(&JsValue::NULL); for e in l { s.add(e); } s }
fn index(l: &[Element]) -> js_sys::Map { let m = js_sys::Map::new(); for (i, e) in l.iter().enumerate() { m.set(e, &JsValue::from_f64(i as f64)); } m }
fn sorted(s: Vec<Element>) -> Vec<Element> { let m = index(&all()); let mut v: Vec<_> = s.into_iter().map(|e| (m.get(&e).as_f64().unwrap_or(0.0) as usize, e)).collect(); v.sort_by_key(|x| x.0); v.into_iter().map(|x| x.1).collect() }
/// 고른 것 가운데 다른 고른 것 안에 든 것은 뺌
fn tops(s: Vec<Element>) -> Vec<Element> { let c = set_of(&s); sorted(s).into_iter().filter(|e| { let mut p = e.parent_element(); while let Some(x) = p { if c.has(&x) { return false; } p = x.parent_element(); } true }).collect() }
fn order(how: &str) {
    let s = tops(get_sel()); if s.is_empty() { return; }
    let it: Vec<Element> = if matches!(how, "top" | "down") { s } else { s.into_iter().rev().collect() };
    for e in it {
        let Some(p) = e.parent_element() else { continue };
        let l = kids(&p); let Some(i) = idx(&l, &e) else { continue };
        let _ = match how {
            "top" => l.last().filter(|x| !same(x, &e)).map(|x| p.insert_before(&e, x.next_sibling().as_ref())),
            "bot" => l.first().filter(|x| !same(x, &e)).map(|x| p.insert_before(&e, Some(x))),
            "up" => l.get(i + 1).map(|x| p.insert_before(&e, x.next_sibling().as_ref())),
            _ => i.checked_sub(1).and_then(|j| l.get(j)).map(|x| p.insert_before(&e, Some(x))),
        };
    }
    step(&format!("차례: {}", ORDERS.iter().find(|o| o.0 == how).map(|o| o.2).unwrap_or("")));
}
/// 다른 묶음으로 옮겨도 화면의 자리는 그대로
fn move_into(e: &Element, p: &Element, before: Option<&web_sys::Node>) { move_all(std::slice::from_ref(e), p, before) }
/// 자리를 다 읽은 뒤에 옮김: 하나 옮기고 하나 읽으면 그때마다 화면을 다시 셈해 수천 개에서 멈춤
fn move_all(l: &[Element], p: &Element, before: Option<&web_sys::Node>) {
    let new = ctm(p); let at: Vec<_> = l.iter().zip(pms(l)).map(|(e, up)| (up, own_in(e, up))).collect();
    for (e, (old, t)) in l.iter().zip(at) { move_one(e, p, before, old, new, t); }
}
fn move_one(e: &Element, p: &Element, before: Option<&web_sys::Node>, old: Option<M>, new: Option<M>, t: M) {
    if let Some(from) = e.parent_element() { if !same(&from, p) { hand_down(&from, e, p); } }
    let _ = p.insert_before(e, before);
    if let (Some(a), Some(b)) = (old, new) { let m = mul(minv(b), a); if (0..6).any(|i| (m[i] - [1.0, 0.0, 0.0, 1.0, 0.0, 0.0][i]).abs() > 1e-6) { put_m(e, mul(m, t)); } }
}
const INHERIT: [&str; 18] = ["fill", "fill-opacity", "stroke", "stroke-width", "stroke-opacity", "stroke-dasharray", "stroke-linecap", "stroke-linejoin", "font-size", "font-family", "font-weight", "font-style", "text-anchor", "letter-spacing", "dominant-baseline", "marker-start", "marker-end", "fill-rule"];
fn attr_or_css(e: &Element, p: &str) -> Option<String> { e.get_attribute("style").and_then(|s| s.split(';').find_map(|d| d.split_once(':').filter(|x| x.0.trim() == p).map(|x| x.1.trim().to_string()))).or_else(|| e.get_attribute(p)) }
/// 묶음에 적혀 물려받던 값을 나가는 것에 옮겨 적음
fn hand_down(from: &Element, e: &Element, to: &Element) {
    for p in INHERIT {
        if attr_or_css(e, p).is_some() { continue; }
        let mut g = Some(from.clone());
        while let Some(x) = g { if x.contains(Some(to)) { break; } if let Some(t) = attr_or_css(&x, p) { let _ = e.set_attribute(p, &t); break; } g = x.parent_element(); }
    }
    let mut o = 1.0; let mut g = Some(from.clone());
    while let Some(x) = g { if x.contains(Some(to)) { break; } o *= attr_or_css(&x, "opacity").and_then(|t| t.parse::<f64>().ok()).unwrap_or(1.0); g = x.parent_element(); }
    if o < 0.999 { let me = attr_or_css(e, "opacity").and_then(|t| t.parse::<f64>().ok()).unwrap_or(1.0); put(e, "opacity", &n2(o * me)); }
}
fn group() {
    let s = tops(get_sel()); let Some(last) = s.last().cloned() else { return };
    let Some(p) = last.parent_element() else { return };
    let Ok(g) = doc().create_element_ns(Some("http://www.w3.org/2000/svg"), "g") else { return };
    let _ = p.insert_before(&g, last.next_sibling().as_ref());
    move_all(&s, &g, None);
    set_sel(vec![g]); step("묶기");
}
fn ungroup() {
    let mut out = vec![]; let mut any = false;
    for g in tops(get_sel()) {
        if tag(&g) != "g" { out.push(g); continue; }
        if ["clip-path", "mask", "filter"].iter().any(|a| attr_or_css(&g, a).is_some()) { note(T_CUT); out.push(g); continue; }
        let Some(p) = g.parent_element() else { continue };
        let c = kids(&g); move_all(&c, &p, Some(&g)); out.extend(c);
        g.remove(); any = true;
    }
    set_sel(out); if any { step("묶음 풀기"); } else { paint(); }
}
fn remove() { if node_del() { return; } let s = get_sel(); if s.is_empty() { return; } for e in s { e.remove(); } set_sel(vec![]); step(""); }
fn copy() -> bool { let s = tops(get_sel()); if s.is_empty() { return false; } let t: Vec<String> = s.iter().map(|e| e.outer_html().replace("&nbsp;", "&#160;")).collect(); v(|x| x.clip = t); true }
fn paste(off: f64) {
    let (Some(p), Some(c)) = (scope(), v(|x| x.clip.clone())) else { return }; if c.is_empty() { return; }
    let n = kids(&p).len();
    for t in &c { let _ = p.insert_adjacent_html("beforeend", t); }
    let new = kids(&p).split_off(n);
    let z = v(|x| x.z).unwrap_or(1.0);
    for it in items(&new) { move_px(&it, off * z, off * z); }
    set_sel(new); step("붙여넣기");
}

// ───── 선 · 색 ─────
/// 이 값을 바꿀 낱개들: 섞여 있으면 지금 그 값이 있는 것만 (글에 선이 생기거나 꺾은선에 면이 차지 않게)
fn targets(p: &str) -> Vec<Element> {
    let l = leaves(&get_sel());
    if p == "font-size" || p == "font-weight" || p == "text-anchor" { return l.into_iter().filter(|e| tag(e) == "text").collect(); }
    if p == "ends" { return l.into_iter().filter(is_line).collect(); }
    if p == "opacity" { return l; }
    let key = if p == "fill" { "fill" } else { "stroke" };
    let have: Vec<Element> = l.iter().filter(|e| cs(e, key) != "none" && !(key == "fill" && is_line(e))).cloned().collect();
    if have.is_empty() { l.into_iter().filter(|e| tag(e) != "image" && (key != "stroke" || tag(e) != "text" || get_sel().len() == 1)).collect() } else { have }
}
/// 우리 선 끝 표시: 크기까지 이름에 담음
fn end_mark(root: &Element, kind: &str, color: &str, size: &str) -> Option<String> {
    let (id, xml) = s::marker_def(kind, color)?;
    let k: f64 = size.parse::<f64>().unwrap_or(100.0) / 100.0;
    let nid = if size == "100" { format!("{PRE}{id}") } else { format!("{PRE}{id}-s{size}") };
    let m = format!("{}", n2(4.5 * k));
    let xml = xml.replacen(&format!(r#"id="{id}""#), &format!(r#"id="{nid}""#), 1).replace(r#"markerWidth="4.5""#, &format!(r#"markerWidth="{m}""#)).replace(r#"markerHeight="4.5""#, &format!(r#"markerHeight="{m}""#));
    art::ensure(root, &nid, &xml);
    Some(format!("url(#{nid})"))
}
/// 지금 달린 끝 표시 (종류, 크기)
fn end_of(e: &Element, at: &str) -> (String, String) {
    let id = attr_or_css(e, at).unwrap_or_default().trim_start_matches("url(").trim_matches(|c| c == ')' || c == '"' || c == '\'').trim_start_matches('#').to_string();
    if id.is_empty() || id == "none" { return (String::new(), "100".into()); }
    let kind = all().into_iter().find(|x| x.id() == id).and_then(|d| d.get_attribute("data-kind")).unwrap_or_default();
    (kind, id.rsplit_once("-s").map(|x| x.1.to_string()).filter(|s| SIZES.iter().any(|z| z.0 == s)).unwrap_or("100".into()))
}
fn set_color(which: &'static str, c: &str) {
    let r = root();
    for e in targets(which) {
        put(&e, which, c);
        if which == "stroke" {
            if c != "none" && px(&cs(&e, "stroke-width")) <= 0.0 { put(&e, "stroke-width", &n2(0.2 * unit_of(&e))); }
            if let (Some(r), true) = (&r, is_line(&e) && c != "none") { for at in ["marker-start", "marker-end"] { let (k, z) = end_of(&e, at); if !k.is_empty() { if let Some(u) = end_mark(r, &k, c, &z) { put(&e, at, &u); } } } }
            // 화살표 묶음의 촉은 선 색을 따라감
            if let Some(g) = e.closest("g.pasg").ok().flatten() { for t in qa_in(&g, "polygon,text") { put(&t, "fill", c); } }
        } else { for t in qa_in(&e, "tspan") { if attr_or_css(&t, "fill").is_some() { put(&t, "fill", c); } } }
    }
    v(|x| { if which == "fill" { x.cur.fill = c.into(); } else { x.cur.stroke = c.into(); } x.act = which; });
    if c != "none" { used(c); }
    if get_sel().is_empty() { paint(); } else { step(""); }
}
fn used(c: &str) {
    let r = v(|x| { x.recent.retain(|y| y != c); x.recent.insert(0, c.into()); x.recent.truncate(12); x.recent.join(" ") }).unwrap_or_default();
    if let Ok(Some(l)) = win().local_storage() { let _ = l.set_item("pas-ved-colors", &r); }
}
fn set_val(p: &str, t: &str) {
    let f = t.trim().parse::<f64>().ok();
    match p {
        "sw" => { let Some(f) = f.map(|f| f.clamp(0.0, 30.0)) else { return }; for e in targets("sw") { if cs(&e, "stroke") == "none" { put(&e, "stroke", "#1b272b"); } put(&e, "stroke-width", &n2(f * unit_of(&e))); } v(|x| x.cur.sw = f); }
        "dash" => { let d: Vec<f64> = nums(t).into_iter().map(|x| x.abs()).collect(); for e in targets("sw") { let u = unit_of(&e); put(&e, "stroke-dasharray", &if d.iter().sum::<f64>() <= 0.0 { "none".to_string() } else { d.iter().map(|x| n2(x * u)).collect::<Vec<_>>().join(" ") }); } v(|x| x.cur.dash = t.trim().into()); }
        "ms" | "me" | "es" => {
            let Some(r) = root() else { return };
            for e in targets("ends") {
                let c = { let c = hexof(&cs(&e, "stroke")); if c.is_empty() { "#1b272b".into() } else { c } };
                for (n, at) in [("ms", "marker-start"), ("me", "marker-end")] {
                    let (k, z) = end_of(&e, at);
                    let (k, z) = if p == "es" { (k, t.to_string()) } else if p == n { (t.to_string(), z) } else { continue };
                    if k.is_empty() { if p == n { css_strip(&e, at); let _ = e.remove_attribute(at); } } else if let Some(u) = end_mark(&r, &k, &c, &z) { put(&e, at, &u); }
                }
            }
            v(|x| match p { "ms" => x.cur.ms = t.into(), "me" => x.cur.me = t.into(), _ => x.cur.es = t.into() });
        }
        "cap" => for e in targets("sw") { put(&e, "stroke-linecap", t); put(&e, "stroke-linejoin", if t == "round" { "round" } else { "miter" }); },
        "op" => { let Some(f) = f else { return }; for e in get_sel() { put(&e, "opacity", &if f >= 100.0 { String::new() } else { n2((f / 100.0).max(0.0)) }); } }
        "pt" => { let Some(f) = f.map(|f| f.clamp(1.0, 400.0)) else { return }; for e in targets("font-size") { let old = px(&cs(&e, "font-size")); let n = f * 0.3528 * unit_of(&e); put(&e, "font-size", &n2(n)); for t in qa_in(&e, "tspan") { if attr_or_css(&t, "font-size").is_some() && old > 0.0 { let z = px(&cs(&t, "font-size")); put(&t, "font-size", &n2(z * n / old)); } } } v(|x| x.cur.pt = f); }
        "bold" => for e in targets("font-weight") { put(&e, "font-weight", t); },
        "anchor" => for e in targets("text-anchor") { let b = bb(&e); put(&e, "text-anchor", t); let c = bb(&e); if let Some(it) = items(&[e]).first() { move_px(it, b[0] - c[0], 0.0); } },
        "txt" => { let l = targets("font-size"); if t.trim().is_empty() { note(w::SHP_EMPTY); return; } if let Some(e) = l.first() { let tx = if e.child_element_count() == 1 { e.first_element_child().unwrap_or(e.clone()) } else { e.clone() }; if tx.child_element_count() == 0 { tx.set_text_content(Some(t)); } } }
        "x" | "y" | "w" | "h" => {
            let sel = get_sel(); let (Some(f), Some(b)) = (f, join(&sel)) else { return }; let m = mm_of(b[0], b[1]); let z = v(|x| x.z).unwrap_or(1.0);
            match p {
                "x" => { move_mm(f - m[0], 0.0, ""); return; } "y" => { move_mm(0.0, f - m[1], ""); return; }
                _ => { let ar = v(|x| x.lock_ar).unwrap_or(false); let mut n = b; let i = (p == "h") as usize; let old = b[i + 2] - b[i]; if f <= 0.0 || old < 0.3 { return; } n[i + 2] = b[i] + f * z; if ar { let j = 1 - i; n[j + 2] = b[j] + (b[j + 2] - b[j]) * f * z / old; } fit_box(&items(&sel), b, n); }
            }
        }
        "rot" => { if let Some(f) = f.filter(|f| *f != 0.0) { turn(f); } return; }
        _ => return,
    }
    if get_sel().is_empty() { paint(); } else { step(""); }
}
/// 스포이드: 누른 것의 모양을 고른 것에 (고른 것이 없으면 다음에 그릴 모양으로)
fn eyedrop(from: &Element) {
    let g = |p: &str| cs(from, p);
    let (fill, stroke) = (hexof(&g("fill")), hexof(&g("stroke")));
    let (u, istx) = (unit_of(from), tag(from) == "text");
    let sw = px(&g("stroke-width")) / u;
    let dash: Vec<f64> = g("stroke-dasharray").split(',').filter_map(|x| x.trim().trim_end_matches("px").parse::<f64>().ok()).map(|x| x / u).collect();
    let sel = leaves(&get_sel());
    v(|x| { if !fill.is_empty() && !istx { x.cur.fill = fill.clone(); } else if !istx { x.cur.fill = "none".into(); } if !stroke.is_empty() { x.cur.stroke = stroke.clone(); x.cur.sw = r2(sw); x.cur.dash = dash.iter().map(|d| n2(*d)).collect::<Vec<_>>().join(" "); } if istx { x.cur.pt = (px(&g("font-size")) / u / 0.3528 * 10.0).round() / 10.0; } });
    if sel.is_empty() { note("다음에 그릴 색과 선으로 가져왔습니다"); paint(); return; }
    let Some(r) = root() else { return };
    let (ms, me) = (end_of(from, "marker-start"), end_of(from, "marker-end"));
    let none = |c: &str| if c.is_empty() { "none".to_string() } else { c.to_string() };
    for e in &sel {
        let q = unit_of(e);
        if tag(e) == "text" { let c = if istx || stroke.is_empty() { &fill } else { &stroke }; if !c.is_empty() { put(e, "fill", c); } if istx { for p in ["font-weight", "letter-spacing"] { put(e, p, &g(p)); } put(e, "font-size", &n2(px(&g("font-size")) / u * q)); } continue; }
        if istx { let c = none(&fill); if cs(e, "stroke") != "none" { put(e, "stroke", &c); } else { put(e, "fill", &c); } continue; }
        if !is_line(e) || !is_line(from) { if !is_line(from) && !is_line(e) { put(e, "fill", &none(&fill)); put(e, "fill-opacity", &g("fill-opacity")); } }
        put(e, "stroke", &none(&stroke)); put(e, "stroke-opacity", &g("stroke-opacity"));
        if !stroke.is_empty() { put(e, "stroke-width", &n2(sw * q)); put(e, "stroke-dasharray", &if dash.is_empty() { "none".into() } else { dash.iter().map(|d| n2(d * q)).collect::<Vec<_>>().join(" ") }); }
        if is_line(e) && is_line(from) { for (at, (k, z)) in [("marker-start", &ms), ("marker-end", &me)] { if k.is_empty() { put(e, at, ""); } else if let Some(u) = end_mark(&r, k, &none(&stroke), z) { put(e, at, &u); } } }
    }
    step("스포이드");
}
/// 화면 어디서나 색 한 점 (그림 속 색까지)
fn pick_screen() {
    let Some(c) = Reflect::get(&win(), &"EyeDropper".into()).ok().and_then(|f| f.dyn_into::<Function>().ok()) else { note("이 브라우저에서는 화면의 색을 찍을 수 없습니다"); return };
    spawn_local(async move {
        let Ok(d) = Reflect::construct(&c, &Array::new()) else { return };
        let Some(p) = Reflect::get(&d, &"open".into()).ok().and_then(|f| f.dyn_into::<Function>().ok()).and_then(|f| f.call0(&d).ok()).and_then(|p| p.dyn_into::<Promise>().ok()) else { return };
        if let Ok(r) = JsFuture::from(p).await { if let Some(h) = Reflect::get(&r, &"sRGBHex".into()).ok().and_then(|x| x.as_string()) { let h = if h.starts_with('#') { h.to_lowercase() } else { hexof(&h) }; if let (Some(a), true) = (v(|x| x.act), h.len() == 7) { set_color(a, &h); } } }
    });
}

// ───── 그리기 ─────
fn cur_style(line: bool) -> String {
    let c = v(|x| x.cur.clone()).unwrap_or(Cur { fill: "none".into(), stroke: "#1b272b".into(), sw: 0.2, dash: String::new(), ms: String::new(), me: String::new(), es: "100".into(), pt: 8.0 });
    let u = unit(); let Some(r) = root() else { return String::new() };
    let stroke = if c.stroke == "none" && (line || c.fill == "none") { "#1b272b".to_string() } else { c.stroke.clone() };
    let mut o = format!(r#" fill="{}" stroke="{}" stroke-width="{}""#, if line { "none" } else { &c.fill }, stroke, n2(c.sw.max(0.05) * u));
    let d = nums(&c.dash); if d.iter().sum::<f64>() > 0.0 { o += &format!(r#" stroke-dasharray="{}""#, d.iter().map(|x| n2(x * u)).collect::<Vec<_>>().join(" ")); }
    if line { for (at, k) in [("marker-start", &c.ms), ("marker-end", &c.me)] { if !k.is_empty() { if let Some(m) = end_mark(&r, k, &stroke, &c.es) { o += &format!(r#" {}="{}""#, at, m); } } } }
    o
}
/// 바깥 좌표로 만든 것을 지금 들어와 있는 곳에 넣음
fn add(xml: &str) -> Option<Element> {
    let (r, sc) = (root()?, scope()?);
    let n = kids(&r).len();
    r.insert_adjacent_html("beforeend", xml).ok()?;
    let e = kids(&r).get(n)?.clone();
    if !same(&r, &sc) { move_into(&e, &sc, None); }
    Some(e)
}
fn upt(p: P) -> P { root().and_then(|r| ctm(&r)).map(|m| inv(m, p[0], p[1])).unwrap_or(p) }
fn draw_shape(a: P, b: P) {
    if (a[0] - b[0]).hypot(a[1] - b[1]) < 3.0 { over(); return; }
    let tool = v(|x| x.tool.clone()).unwrap_or_default();
    let (p, q) = (upt(a), upt(b));
    let (x, y, wd, ht) = (p[0].min(q[0]), p[1].min(q[1]), (p[0] - q[0]).abs(), (p[1] - q[1]).abs());
    let xml = match tool.as_str() {
        "line" => format!(r#"<line x1="{}" y1="{}" x2="{}" y2="{}"{}/>"#, n2(p[0]), n2(p[1]), n2(q[0]), n2(q[1]), cur_style(true)),
        "oval" => format!(r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}"{}/>"#, n2(x + wd / 2.0), n2(y + ht / 2.0), n2(wd / 2.0), n2(ht / 2.0), cur_style(false)),
        _ => format!(r#"<rect x="{}" y="{}" width="{}" height="{}"{}/>"#, n2(x), n2(y), n2(wd), n2(ht), cur_style(false)),
    };
    if let Some(e) = add(&xml) { set_sel(vec![e]); step(""); }
}
fn pen_d(p: &[(P, P)], close: bool) -> String {
    let mut d = String::new();
    let sg = |a: &(P, P), b: &(P, P)| { if a.0 == a.1 && b.0 == b.1 { format!("L{} {}", n2(b.0[0]), n2(b.0[1])) } else { format!("C{} {} {} {} {} {}", n2(a.1[0]), n2(a.1[1]), n2(2.0 * b.0[0] - b.1[0]), n2(2.0 * b.0[1] - b.1[1]), n2(b.0[0]), n2(b.0[1])) } };
    for (i, a) in p.iter().enumerate() { if i == 0 { d += &format!("M{} {}", n2(a.0[0]), n2(a.0[1])); } else { d += &sg(&p[i - 1], a); } }
    if close && p.len() > 1 { let l = &p[p.len() - 1]; if l.0 != l.1 || p[0].0 != p[0].1 { d += &sg(l, &p[0]); } d.push('Z'); }
    d
}
fn pen_done(close: bool) {
    let p = v(|x| std::mem::take(&mut x.pts)).unwrap_or_default();
    if p.len() < 2 { over(); return; }
    if let Some(e) = add(&format!(r#"<path d="{}"{}/>"#, pen_d(&p, close), cur_style(!close))) { set_sel(vec![e]); step(""); }
}
fn pen_end() { if v(|x| x.tool == "pen" && x.pts.len() > 1).unwrap_or(false) { pen_done(false); } else { v(|x| x.pts.clear()); } }
fn esc_font() -> String { let l = root().map(|r| leaves_in(&r)).unwrap_or_default(); l.iter().find(|e| tag(e) == "text").and_then(|e| attr_or_css(e, "font-family")).map(|f| format!(r#" font-family="{}""#, esc(&f))).unwrap_or_default() }
fn ink() -> String { v(|x| if x.cur.stroke == "none" { "#1b272b".into() } else { x.cur.stroke.clone() }).unwrap_or("#1b272b".into()) }
fn put_text(p: P, anchor: &str) -> Option<Element> {
    let q = upt(p); let pt = v(|x| x.cur.pt).unwrap_or(8.0);
    add(&format!(r#"<text x="{}" y="{}" font-size="{}" text-anchor="{}" fill="{}"{}></text>"#, n2(q[0]), n2(q[1]), n2(pt * 0.3528 * unit()), anchor, ink(), esc_font()))
}
/// 주기: 가리킨 곳(끝 표시) → 꺾인 선 → 글
fn put_note(a: P, b: P) {
    let (elbow, me, es) = v(|x| (x.elbow, x.cur.me.clone(), x.cur.es.clone())).unwrap_or((false, String::new(), "100".into()));
    let pts = elbow_pts(a, b, elbow);
    let (Some(r), Some(sc)) = (root(), scope()) else { return };
    let kind = if me.is_empty() { "dot".to_string() } else { me };
    let c = ink(); let u = unit();
    let m = end_mark(&r, &kind, &c, &es).unwrap_or_default();
    let last = pts[pts.len() - 2]; let left = b[0] < last[0] - 0.5;
    let flat = (b[1] - last[1]).abs() < 1.0;
    let d: Vec<String> = pts.iter().map(|p| { let q = upt(*p); format!("{},{}", n2(q[0]), n2(q[1])) }).collect();
    let (sw, pt) = v(|x| (x.cur.sw.max(0.05), x.cur.pt)).unwrap_or((0.2, 8.0));
    let q = upt(b); let fs = pt * 0.3528 * u;
    let (tx, ty, an) = if flat { (q[0] + if left { -0.8 * u } else { 0.8 * u }, q[1] + fs * 0.35, if left { "end" } else { "start" }) } else { (q[0], q[1] + if b[1] < last[1] { -fs * 0.35 } else { fs * 1.05 }, "middle") };
    let xml = format!(r#"<g data-name="주기"><polyline points="{}" fill="none" stroke="{}" stroke-width="{}" marker-start="{}"/><text x="{}" y="{}" font-size="{}" text-anchor="{}" fill="{}"{}></text></g>"#, d.join(" "), c, n2(sw * u), m, n2(tx), n2(ty), n2(fs), an, c, esc_font());
    let Some(g) = add(&xml) else { return };
    let _ = sc;
    let t = g.query_selector("text").ok().flatten();
    set_sel(vec![g]);
    if let Some(t) = t { edit(&t, true); }
}

// ───── 글 고치기 ─────
fn edit(e: &Element, new: bool) {
    let t = if e.child_element_count() == 1 { e.first_element_child().unwrap_or(e.clone()) } else { e.clone() };
    let Some(i) = q("#vtin").and_then(|i| i.dyn_into::<HtmlInputElement>().ok()) else { return };
    let st = stage(); let b = bb(&t);
    let fs = px(&cs(&t, "font-size")) * ctm(&t).map(scale).unwrap_or(1.0);
    // 빈 글은 네모가 없어 놓은 자리로
    let (x, y) = if b[2] - b[0] < 0.5 { ctm(&t).map(|m| fwd(m, [num_at(e, "x"), num_at(e, "y")])).map(|p| (p[0], p[1] - fs * 0.35)).unwrap_or((b[0], b[1])) } else { ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0) };
    let wd = (b[2] - b[0] + 40.0).max(140.0); let h = (fs * 1.4).max(24.0);
    let an = cs(e, "text-anchor"); let mid = b[2] - b[0] >= 0.5;
    let left = match an.as_str() { "middle" => x - wd / 2.0, "end" => if mid { b[2] - wd + 6.0 } else { x - wd + 6.0 }, _ => if mid { b[0] - 6.0 } else { x - 6.0 } };
    for (p, x) in [("left", format!("{:.0}px", left - st[0])), ("top", format!("{:.0}px", y - h / 2.0 - st[1])), ("width", format!("{:.0}px", wd)), ("height", format!("{:.0}px", h)), ("font-size", format!("{:.1}px", fs.clamp(11.0, 90.0))), ("font-weight", cs(&t, "font-weight")), ("text-align", match an.as_str() { "middle" => "center".into(), "end" => "right".into(), _ => "left".into() })] { css(&i, p, &x); }
    i.set_value(&t.text_content().unwrap_or_default());
    cls(&i, "on", true);
    v(|x| x.edit = Some((t, new)));
    paint();
    let _ = i.focus(); i.select();
}
fn end_edit(keep: bool) {
    let Some((t, new)) = v(|x| x.edit.take()).flatten() else { return };
    let i = q("#vtin").and_then(|i| i.dyn_into::<HtmlInputElement>().ok());
    let val = i.as_ref().map(|i| i.value()).unwrap_or_default();
    if let Some(i) = &i { cls(i, "on", false); let _ = i.blur(); }
    let empty = val.trim().is_empty();
    if keep && !empty { if t.text_content().unwrap_or_default() != val { t.set_text_content(Some(&val)); } step(""); return; }
    if new { // 비워 둔 새 글은 없던 것으로 (주기는 선만 남김)
        let g = t.closest("g[data-name]").ok().flatten().filter(|g| g.child_element_count() == 2);
        t.remove();
        if let Some(g) = g { if !keep { g.remove(); set_sel(vec![]); } } else { set_sel(vec![]); }
        step("");
    } else if empty && keep { note(w::SHP_EMPTY); }
}

// ───── 오른쪽 패널 ─────
fn paint() { bar(); over(); props(); layers(); }
fn bar() {
    let Some((tool, at, n, snap, whole, elbow, ask, act_sel, me)) = v(|x| (x.tool.clone(), x.at, x.hist.len(), x.snap, x.whole, x.elbow, x.ask, x.sel.len(), x.cur.me.clone())) else { return };
    for b in qa("#ved .vtools [data-vt]") { cls(&b, "on", data(&b, "vt") == tool); }
    if let Some(s) = q("#vstage") { s.set_attribute("data-t", &tool).ok(); }
    for (a, on) in [("undo", at > 0), ("redo", at + 1 < n)] { if let Some(b) = q(&format!("#ved .vtop [data-va=\"{}\"]", a)) { if on { let _ = b.remove_attribute("disabled"); } else { let _ = b.set_attribute("disabled", ""); } } }
    let d = dirty();
    if let Some(e) = q("#vask") { e.set_inner_html(&if ask { format!(r#"<em>{T_ASK}</em><button data-va="drop" class="vtx warn">버리고 닫기</button><button data-va="stay" class="vtx">계속 고치기</button>"#) } else { String::new() }); }
    if let Some(e) = q("#ved [data-va=\"close\"]") { css(&e, "display", if ask { "none" } else { "" }); e.set_text_content(Some(if d { "저장하지 않고 닫기" } else { T_CLOSE })); }
    let mut h = format!(r#"<label class="vck" title="끌거나 그릴 때 다른 것의 끝 · 가운데에 붙습니다. Ctrl을 누르는 동안은 붙지 않습니다"><input type="checkbox" data-vc="snap"{}>자석</label>"#, if snap { " checked" } else { "" });
    match tool.as_str() {
        "sel" | "dir" => {
            h += &format!(r#"<label class="vck" title="끄면 긁은 네모에 닿기만 해도 골라집니다"><input type="checkbox" data-vc="whole"{}>다 들어온 것만</label><select data-vlike title="비슷한 것 고르기"><option value="">비슷한 것 고르기</option>{}</select>"#, if whole { " checked" } else { "" }, LIKES.iter().map(|l| format!(r#"<option value="{}">{}</option>"#, l.0, l.1)).collect::<String>());
            let _ = act_sel;
        }
        "note" => h += &format!(r#"<label class="vck">꺾는 쪽<select data-vc="elbow"><option value="">위아래 먼저</option><option value="1"{}>옆으로 먼저</option></select></label><label class="vck">가리키는 끝<select data-vi="me">{}</select></label>"#, if elbow { " selected" } else { "" }, opts(s::ENDS.iter().skip(1).copied(), if me.is_empty() { "dot" } else { &me })),
        _ => {}
    }
    if let Some(e) = q("#vopt") { e.set_inner_html(&h); }
    if let Some(e) = q("#vmsg") { cls(&e, "hot", false); e.set_text_content(TOOLS.iter().find(|t| t.0 == tool).map(|t| t.4)); }
}
fn opts<'a>(l: impl Iterator<Item = (&'a str, &'a str)>, now: &str) -> String { l.map(|(a, b)| format!(r#"<option value="{}"{}>{}</option>"#, a, if a == now { " selected" } else { "" }, b)).collect() }
/// 여러 개의 값: 모두 같으면 그 값, 다르면 None
fn one<T: PartialEq + Clone>(l: &[T]) -> Option<T> { let f = l.first()?; l.iter().all(|x| x == f).then(|| f.clone()) }
fn props() {
    let Some(box_) = q("#vprop") else { return };
    // 고치던 칸에 다시 초점
    let foc = doc().active_element().filter(|e| box_.contains(Some(e))).and_then(|e| e.get_attribute("data-vi"));
    let Some((sel, cur, act, recent, ar)) = v(|x| (x.sel.clone(), x.cur.clone(), x.act, x.recent.clone(), x.lock_ar)) else { return };
    let lv = leaves(&sel);
    let some: Vec<Element> = lv.iter().take(600).cloned().collect();
    let num = |lab: &str, id: &str, val: Option<f64>, unit: &str, st: &str, tip: &str| format!(r#"<label class="vf" title="{tip}"><span>{lab}</span><input type="number" step="{st}" data-vi="{id}" value="{}" placeholder="{}"><i>{unit}</i></label>"#, val.map(|x| n2(r2(x))).unwrap_or_default(), if val.is_none() && !lab.is_empty() { T_MIX } else { "" });
    let mut h = String::new();
    // 자리와 크기
    if let Some(b) = join(&sel) {
        let z = v(|x| x.z).unwrap_or(1.0); let m = mm_of(b[0], b[1]);
        h += &format!(r#"<div class="vs">자리와 크기 <small>{}개 고름</small></div><div class="vg2">{}{}{}{}</div>"#, sel.len(), num("X", "x", Some(m[0]), "mm", "0.5", "왼쪽 끝"), num("Y", "y", Some(m[1]), "mm", "0.5", "위쪽 끝"), num("너비", "w", Some((b[2] - b[0]) / z), "mm", "0.5", ""), num("높이", "h", Some((b[3] - b[1]) / z), "mm", "0.5", ""));
        h += &format!(r#"<label class="vck"><input type="checkbox" data-vc="ar"{}>너비와 높이를 같은 비율로</label>"#, if ar { " checked" } else { "" });
        h += r#"<div class="vs">옮기기 <small>Enter로 적용</small></div><div class="vg3"><label class="vf"><span>가로</span><input type="number" step="0.5" id="vdx" data-vi="dx" value="0"><i>mm</i></label><label class="vf"><span>세로</span><input type="number" step="0.5" id="vdy" data-vi="dy" value="0"><i>mm</i></label><button data-va="move">옮기기</button></div>"#;
        h += r#"<div class="vg3 a"><label class="vf"><span>각도</span><input type="number" step="15" id="vrot" data-vi="rot0" value="0"><i>°</i></label><button data-va="turn">돌리기</button></div><div class="vg3 a"><label class="vf"><span>간격</span><input type="number" step="0.5" id="vgap" data-vi="gap0" value="2"><i>mm</i></label><button data-va="gaph" title="고른 것을 이 간격으로 가로로 놓음">가로로</button><button data-va="gapv" title="고른 것을 이 간격으로 세로로 놓음">세로로</button></div>"#;
        h += &format!(r#"<div class="vs">맞추기 <small>{}</small></div><div class="vr al">{}</div><div class="vr">{}</div>"#, if sel.len() == 1 { "칸 기준" } else { "고른 것끼리" }, ALIGNS.iter().map(|a| format!(r#"<button data-val="{}">{}</button>"#, a.0, a.1)).collect::<String>(), ORDERS.iter().map(|o| format!(r#"<button data-vod="{}" title="{}" aria-label="{}">{}</button>"#, o.0, o.2, o.2, look::svg(o.1))).collect::<String>());
    }
    // 글
    let tx: Vec<&Element> = some.iter().filter(|e| tag(e) == "text").collect();
    let tool = v(|x| x.tool.clone()).unwrap_or_default();
    if !tx.is_empty() || tool == "text" || tool == "note" {
        let pt = if tx.is_empty() { Some(cur.pt) } else { one(&tx.iter().map(|e| (px(&cs(e, "font-size")) / unit_of(e) / 0.3528 * 10.0).round() / 10.0).collect::<Vec<_>>()) };
        h += r#"<div class="vs">글</div>"#;
        if tx.len() == 1 && some.iter().filter(|e| tag(e) == "text").count() == 1 && tx[0].child_element_count() <= 1 { h += &format!(r#"<label class="vf wide"><input data-vi="txt" value="{}" aria-label="글 내용"></label>"#, esc(&tx[0].text_content().unwrap_or_default())); }
        let bold = one(&tx.iter().map(|e| cs(e, "font-weight")).collect::<Vec<_>>()).unwrap_or_default(); let an = one(&tx.iter().map(|e| cs(e, "text-anchor")).collect::<Vec<_>>()).unwrap_or_default();
        h += &format!(r#"<div class="vg2">{}"#, num("크기", "pt", pt, "pt", "0.5", ""));
        if !tx.is_empty() { h += &format!(r#"<label class="vf"><span>굵기</span><select data-vi="bold">{}</select></label></div><label class="vf wide"><span>맞춤</span><select data-vi="anchor">{}</select></label>"#, opts([("", T_MIX), ("300", "가늘게"), ("400", "보통"), ("500", "조금 굵게"), ("600", "굵게"), ("700", "더 굵게"), ("800", "아주 굵게")].into_iter().filter(|x| !x.0.is_empty() || bold.is_empty()), &bold), opts([("", T_MIX), ("start", "왼쪽"), ("middle", "가운데"), ("end", "오른쪽")].into_iter().filter(|x| !x.0.is_empty() || an.is_empty()), &an)); } else { h += "</div>"; }
    }
    // 색
    let col = |p: &str| -> Option<String> { if some.is_empty() { return Some(if p == "fill" { cur.fill.clone() } else { cur.stroke.clone() }); } let l: Vec<String> = some.iter().filter(|e| p == "stroke" || tag(e) != "line").map(|e| cs(e, p)).filter(|c| c != "none").map(|c| hexof(&c)).collect(); if l.is_empty() { Some("none".into()) } else { one(&l) } };
    let (cf, cst) = (col("fill"), col("stroke"));
    let sw = |id: &str, lab: &str, c: &Option<String>| { let bg = match c.as_deref() { Some("none") => "none".into(), Some(c) if c.len() == 7 => c.to_string(), _ => String::new() }; format!(r#"<button class="vsw {id}{}{}" data-vact="{id}" title="{lab} 색을 고치기 (X로 서로 바꿈)"><b style="background:{}"></b><span>{lab}</span><small>{}</small></button>"#, if act == id { " on" } else { "" }, if bg == "none" { " no" } else if bg.is_empty() { " mix" } else { "" }, if bg.len() == 7 { &bg } else { "transparent" }, if bg == "none" { T_NONE } else if bg.is_empty() { T_MIX } else { &bg }) };
    let now = if act == "fill" { &cf } else { &cst }.clone().unwrap_or_default();
    let chip = |c: &str, t: &str| format!(r#"<button class="vcp{}" data-vcol="{c}" title="{}" aria-label="{}" style="background:{c}"></button>"#, if now == c { " on" } else { "" }, esc(t), esc(t));
    h += &format!(r#"<div class="vs">색 <small>{}</small></div><div class="vsws">{}{}</div><div class="vg3"><label class="vf"><input type="color" data-vi="color" value="{}" aria-label="색 고르기"><input data-vi="hex" value="{}" maxlength="7" aria-label="색 값"></label><button data-va="none">{T_NONE}</button><button data-va="screen" title="그림이나 화면의 색 한 점을 가져옴">화면 색</button></div>"#, if some.is_empty() { "다음에 그릴 색" } else { "" }, sw("fill", "채움", &cf), sw("stroke", "선", &cst), if now.len() == 7 { &now } else { "#1b272b" }, if now.len() == 7 { now.as_str() } else { "" });
    let pal: Vec<(usize, String, String)> = pal::list();
    if !pal.is_empty() { h += &format!(r#"<div class="vcl">문서 색</div><div class="vcs">{}</div>"#, pal.iter().filter(|p| p.2.len() == 7).map(|p| chip(&p.2.to_lowercase(), &format!("{} {}", p.1, p.2))).collect::<String>()); }
    let mut cnt: BTreeMap<String, usize> = BTreeMap::new();
    for e in all().iter().filter(|e| !is_def(e)).take(3000) { for p in ["fill", "stroke"] { if let Some(c) = attr_or_css(e, p).map(|c| hexof(&c).to_lowercase()).filter(|c| c.len() == 7) { *cnt.entry(c).or_default() += 1; } } }
    let mut cnt: Vec<(String, usize)> = cnt.into_iter().collect(); cnt.sort_by(|a, b| b.1.cmp(&a.1));
    if !cnt.is_empty() { h += &format!(r#"<div class="vcl">이 도형에 쓴 색</div><div class="vcs">{}</div>"#, cnt.iter().take(16).map(|c| chip(&c.0, &c.0)).collect::<String>()); }
    if !recent.is_empty() { h += &format!(r#"<div class="vcl">최근 색</div><div class="vcs">{}</div>"#, recent.iter().map(|c| chip(c, c)).collect::<String>()); }
    // 선
    let st: Vec<&Element> = some.iter().filter(|e| cs(e, "stroke") != "none").collect();
    let swv = if some.is_empty() { Some(cur.sw) } else if st.is_empty() { Some(0.0) } else { one(&st.iter().map(|e| r2(px(&cs(e, "stroke-width")) / unit_of(e))).collect::<Vec<_>>()) };
    let dash = if some.is_empty() { Some(cur.dash.clone()) } else { one(&st.iter().map(|e| { let u = unit_of(e); cs(e, "stroke-dasharray").split(',').filter_map(|x| x.trim().trim_end_matches("px").parse::<f64>().ok()).map(|x| n2(r2(x / u))).collect::<Vec<_>>().join(" ") }).collect::<Vec<_>>()).or(st.is_empty().then(String::new)) };
    let std = |d: &str| w::SHP_DASHES.iter().find(|x| nums(x.0) == nums(d)).map(|x| x.0);
    let ds = dash.as_deref().and_then(std);
    let op = one(&sel.iter().map(|e| (attr_or_css(e, "opacity").and_then(|t| t.parse::<f64>().ok()).unwrap_or(1.0) * 100.0).round()).collect::<Vec<_>>());
    h += &format!(r#"<div class="vs">선</div><div class="vg2">{}<label class="vf"><span>모양</span><select data-vi="dash">{}{}</select></label></div><label class="vf wide" title="선과 빈 곳의 길이를 mm로 차례로 적습니다. 비우면 실선"><span>마디</span><input data-vi="dash2" value="{}" placeholder="예: 2 1"><i>mm</i></label>"#, num("굵기", "sw", swv, "mm", "0.05", ""), if ds.is_none() { format!(r#"<option value="{}" selected>{}</option>"#, dash.clone().unwrap_or_default(), if dash.is_none() { T_MIX } else { "직접 정함" }) } else { String::new() }, opts(w::SHP_DASHES.iter().copied(), ds.unwrap_or("-")), esc(&dash.clone().unwrap_or_default()));
    let ln: Vec<&Element> = some.iter().filter(|e| is_line(e)).collect();
    if !ln.is_empty() || (some.is_empty() && matches!(tool.as_str(), "line" | "pen")) {
        let en = |at: &str, c: &str| if ln.is_empty() { Some(c.to_string()) } else { one(&ln.iter().map(|e| end_of(e, at).0).collect::<Vec<_>>()) };
        let (a, b) = (en("marker-start", &cur.ms), en("marker-end", &cur.me));
        let z = if ln.is_empty() { cur.es.clone() } else { ln.iter().flat_map(|e| ["marker-start", "marker-end"].map(|at| end_of(e, at))).find(|x| !x.0.is_empty()).map(|x| x.1).unwrap_or("100".into()) };
        let sl = |id: &str, lab: &str, x: &Option<String>| format!(r#"<label class="vf"><span>{lab}</span><select data-vi="{id}">{}{}</select></label>"#, if x.is_none() { format!(r#"<option value="-" selected>{T_MIX}</option>"#) } else { String::new() }, opts(s::ENDS.iter().copied(), x.as_deref().unwrap_or("-")));
        h += &format!(r#"<div class="vg2">{}{}<label class="vf"><span>끝 크기</span><select data-vi="es">{}</select></label></div>"#, sl("ms", "시작", &a), sl("me", "끝", &b), opts(SIZES.iter().copied(), &z));
    }
    if !sel.is_empty() { h += &format!(r#"<div class="vg2">{}</div>"#, num("투명도", "op", op, "%", "5", "100 = 다 보임")); }
    if sel.is_empty() { h = format!(r#"<p class="vhint">고른 것이 없습니다. 누르거나 긁어서 고르세요.</p>{h}"#); }
    box_.set_inner_html(&h);
    if let Some(f) = foc { if let Some(e) = q(&format!("#vprop [data-vi=\"{}\"]", f)) { let _ = he(&e).focus(); } }
}

// ───── 레이어 ─────
fn name_of(e: &Element) -> String {
    if let Some(n) = e.get_attribute("data-name").filter(|n| !n.trim().is_empty()) { return n; }
    let t = tag(e);
    if t == "g" { if has(e, "pasg") { return "화살표 · 치수".into(); } let tx: String = e.text_content().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ").chars().take(18).collect(); return if tx.is_empty() { format!("묶음 ({})", leaves_in(e).len()) } else { format!("묶음 · {}", tx) }; }
    if t == "text" { return e.text_content().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" "); }
    if t == "path" && is_line(e) { return "선".into(); }
    w::shape_name(&t).into()
}
fn layers() {
    let (Some(bx), Some(r)) = (q("#vlay"), root()) else { return };
    let l = all(); let (sel, open) = v(|x| (x.sel.clone(), x.open.clone())).unwrap_or_default();
    let mut h = String::new(); let mut n = 0;
    fn rows(p: &Element, d: usize, l: &js_sys::Map, sel: (&[Element], &js_sys::Set), open: &[Element], h: &mut String, n: &mut usize) {
        for e in kids(p).iter().rev() {
            if *n > 900 { return; } *n += 1;
            let g = tag(e) == "g"; let op = g && has_el(open, e);
            let i = l.get(e).as_f64().unwrap_or(0.0) as usize;
            let (off, lk) = (e.get_attribute("display").as_deref() == Some("none"), e.has_attribute("data-lock"));
            let c = if g { String::new() } else { let c = hexof(&cs(e, "fill")); if c.is_empty() || is_line(e) { hexof(&cs(e, "stroke")) } else { c } };
            let part = !op && g && sel.0.iter().any(|s| !same(s, e) && e.contains(Some(s)));
            h.push_str(&format!(r#"<div class="vl{}{}{}" data-vl="{i}" style="padding-left:{}px"><button data-vly="eye" aria-label="보이기" title="보이기 · 끄면 인쇄에도 안 나옵니다">{}</button><button data-vly="lock" class="{}" aria-label="잠금" title="잠그면 창에서 골라지지 않습니다">{}</button>{}<b class="vld" style="background:{}"></b><span>{}</span></div>"#,
                if sel.1.has(e) { " on" } else { "" }, if part { " part" } else { "" }, if off { " off" } else { "" }, 4 + d * 14, look::svg(if off { "eyeoff" } else { "eye" }), if lk { "on" } else { "" }, look::svg(if lk { "lock" } else { "unlock" }),
                if g { format!(r#"<button data-vly="open" class="vtw{}" aria-label="펼치기">{}</button>"#, if op { " open" } else { "" }, look::svg("chevr")) } else { r#"<i class="vtw"></i>"#.into() }, if c.is_empty() { "transparent" } else { &c }, esc(&name_of(e))));
            if op { rows(e, d + 1, l, sel, open, h, n); }
        }
    }
    rows(&r, 0, &index(&l), (&sel, &set_of(&sel)), &open, &mut h, &mut n);
    if h.is_empty() { h = r#"<p class="vhint">아직 아무것도 없습니다. 왼쪽 도구로 그려 보세요.</p>"#.into(); }
    let top = bx.scroll_top(); bx.set_inner_html(&h); bx.set_scroll_top(top);
}
fn row_name(i: usize) {
    let (Some(row), Some(e)) = (q(&format!("#vlay [data-vl=\"{}\"] span", i)), all().get(i).cloned()) else { return };
    let now = e.get_attribute("data-name").unwrap_or_else(|| name_of(&e));
    row.set_inner_html(&format!(r#"<input data-vnm="{i}" value="{}">"#, esc(&now)));
    if let Some(x) = row.first_element_child().and_then(|x| x.dyn_into::<HtmlInputElement>().ok()) { let _ = x.focus(); x.select(); }
}
fn row_drop(from: usize, to: usize, how: u8) {
    let l = all(); let (Some(a), Some(b)) = (l.get(from).cloned(), l.get(to).cloned()) else { return };
    let mv = { let s = get_sel(); if has_el(&s, &a) { tops(s) } else { vec![a] } };
    if mv.iter().any(|m| m.contains(Some(&b))) { return; }
    // 목록은 위가 앞이라 「위에」는 뒤에 넣는 것
    let (p, at): (Element, Option<web_sys::Node>) = if how == 1 { (b.clone(), None) } else { let Some(p) = b.parent_element() else { return }; (p, if how == 0 { b.next_sibling() } else { Some(b.clone().into()) }) };
    for m in &mv { if at.as_ref().map(|n| n.is_same_node(Some(m))).unwrap_or(false) { continue; } move_into(m, &p, at.as_ref()); }
    if how == 1 { v(|x| x.open.push(b)); }
    set_sel(mv); step("레이어 차례");
}

// ───── 누르기 · 글쇠 ─────
fn set_tool(t: &str) { pen_end(); v(|x| { x.tool = t.into(); x.dr = None; x.gl = (None, None); x.node = None; if t == "note" { if x.cur.me.is_empty() { x.cur.me = "dot".into(); } } if t == "sel" && x.act.is_empty() { x.act = "stroke"; } }); paint(); }
fn act(a: &str) {
    let val = |id: &str| q(id).and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).and_then(|i| i.value().trim().parse::<f64>().ok()).unwrap_or(0.0);
    match a {
        "undo" => go(true), "redo" => go(false), "in" => zoom(1.25, None), "out" => zoom(0.8, None), "fit" => { fit(); over(); }
        "file" => { end_edit(true); pen_end(); if let Some((k, new)) = v(|x| (x.k.clone(), x.new)) { let t = v2614::clean(&plain(&inner()), ""); smart::save(k, if new { None } else { Some(t) }); } }
        "done" => close(true), "close" => close(false), "drop" => close(false), "stay" => { v(|x| x.ask = false); bar(); }
        "group" => group(), "ungroup" => ungroup(), "rm" => remove(),
        "move" => move_mm(val("#vdx"), val("#vdy"), ""), "turn" => { let d = val("#vrot"); if d != 0.0 { turn(d); } }
        "gaph" => gap(val("#vgap"), false), "gapv" => gap(val("#vgap"), true),
        "none" => if let Some(a) = v(|x| x.act) { set_color(a, "none"); },
        "screen" => pick_screen(),
        _ => {}
    }
}
fn down(e: &PointerEvent) {
    let t = e.target(); let (x, y) = (e.client_x() as f64, e.client_y() as f64);
    if closest(&t, "#vtin").is_some() { return; }
    if v(|x| x.edit.is_some()).unwrap_or(false) { end_edit(true); }
    if e.button() == 0 { if let Some(r) = closest(&t, "#vlay [data-vl]") { if closest(&t, "button,input").is_none() { if let Ok(i) = data(&r, "vl").parse() { v(|s| s.dr = Some(Dr::Row { i, y, to: None, on: false })); } } return; } }
    if closest(&t, "#vstage").is_none() { return; }
    e.prevent_default();
    if let Some(w0) = q("#ved") { let _ = he(&w0).focus(); }
    let (tool, space) = v(|s| (s.tool.clone(), s.space)).unwrap_or_default();
    if e.button() == 1 || space || tool == "hand" { v(|s| s.dr = Some(Dr::Pan { x, y, ox: s.ox, oy: s.oy })); return; }
    if e.button() != 0 { return; }
    let free = e.ctrl_key() || e.meta_key(); let deep = tool == "dir";
    match tool.as_str() {
        "sel" | "dir" => {
            let sel = get_sel();
            if tool == "sel" { if let Some(b) = hbox(&sel) {
                let c = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0];
                if (c[0] - x).hypot(b[1] - 22.0 - y) < 8.0 { let its = items(&sel); v(|s| s.dr = Some(Dr::Turn { c, a0: (y - c[1]).atan2(x - c[0]), its, now: 0.0 })); return; }
                if let Some(h) = handles(b).iter().position(|p| (p[0] - x).abs() < 6.0 && (p[1] - y).abs() < 6.0) { if let Some(b) = join(&sel) { magnets(&sel, false); let its = items(&sel); v(|s| s.dr = Some(Dr::Size { h, bx: b, its, now: b })); return; } }
            } }
            if deep && sel.len() == 1 { if let Some((sg, m)) = segs(&sel[0]).zip(ctm(&sel[0])) {
                let hit = anchors(&sg).iter().enumerate().map(|(i, a)| { let p = fwd(m, a.p); (i, (p[0] - x).hypot(p[1] - y)) }).filter(|h| h.1 < 7.0).min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((i, _)) = hit { magnets(&sel, true); v(|s| { s.node = Some(i); s.dr = Some(Dr::Node { e: sel[0].clone(), i, base: sg, x, y, moved: false }); }); over(); return; }
            } }
            let leaf = leaf_at(x, y);
            if leaf.as_ref().map(locked).unwrap_or(false) { note(T_LOCK); }
            let hit = leaf.filter(|e| !locked(e)).and_then(|l| up(&l, deep));
            // 바탕처럼 깔린 큰 면은 긁기를 막지 않음 (움직이지 않고 떼면 골라짐)
            let p = page(); let big = |e: &Element| { let b = bb(e); (b[2] - b[0]) * (b[3] - b[1]) > (p[2] - p[0]) * (p[3] - p[1]) * 0.7 && !has_el(&sel, e) };
            match hit {
                Some(h) if !big(&h) => {
                    let mut now = sel.clone();
                    if e.shift_key() { if let Some(i) = idx(&now, &h) { now.remove(i); set_sel(now); paint(); return; } now.push(h.clone()); }
                    else if !has_el(&now, &h) { now = vec![h.clone()]; }
                    let single = (!e.shift_key() && now.len() > 1).then(|| h.clone());
                    if now.len() != sel.len() || !has_el(&sel, &h) { set_sel(now.clone()); paint(); }
                    if let Some(bx) = join(&now) { magnets(&now, false); let its = items(&now); v(|s| s.dr = Some(Dr::Move { x, y, its, bx, moved: false, copy: false, single })); }
                }
                other => v(|s| s.dr = Some(Dr::Band { x, y, x2: x, y2: y, add: if e.shift_key() { sel } else { vec![] }, tap: other })).unwrap_or(()),
            }
        }
        "line" | "rect" | "oval" => { magnets(&[], true); let p = stick(x, y, free); v(|s| s.dr = Some(Dr::Shape { a: p, b: p })); }
        "pen" => {
            magnets(&[], true);
            let mut p = stick(x, y, free);
            let m = root().and_then(|r| ctm(&r)); let first = v(|s| s.pts.first().copied().zip(Some(s.pts.len()))).flatten();
            if let (Some(m), Some((f, n))) = (m, first) { let q = fwd(m, f.0); if n >= 2 && (q[0] - x).hypot(q[1] - y) < 8.0 { pen_done(true); return; } }
            if let (Some(m), true, Some(l)) = (m, e.shift_key(), v(|s| s.pts.last().copied()).flatten()) { p = straight(fwd(m, l.0), p); }
            let q = upt(p); v(|s| { if s.pts.last().map(|l| l.0 != q).unwrap_or(true) { s.pts.push((q, q)); } s.dr = Some(Dr::Pen); }); over();
        }
        "text" => {
            if let Some(l) = leaf_at(x, y).filter(|l| tag(l) == "text" && !locked(l)) { set_sel(vec![l.clone()]); edit(&l, false); return; }
            if let Some(t) = put_text([x, y], "start") { set_sel(vec![t.clone()]); edit(&t, true); }
        }
        "note" => {
            let f = v(|s| s.pts.first().copied()).flatten();
            magnets(&[], true);
            match f { None => { let q = upt(stick(x, y, free)); v(|s| s.pts = vec![(q, q)]); over(); } Some(a) => { let Some(m) = root().and_then(|r| ctm(&r)) else { return }; let b = stick(x, y, free); v(|s| { s.pts.clear(); s.gl = (None, None); }); put_note(fwd(m, a.0), b); } }
        }
        "drop" => { if let Some(l) = leaf_at(x, y) { eyedrop(&l); } }
        _ => {}
    }
}
fn drag(e: &PointerEvent) {
    let (x, y) = (e.client_x() as f64, e.client_y() as f64);
    let free = e.ctrl_key() || e.meta_key();
    let Some((z, tool, npts, snap)) = v(|s| (s.z, s.tool.clone(), s.pts.len(), s.snap)) else { return };
    v(|s| s.mouse = [x, y]);
    let m = mm_of(x, y);
    let mut msg = format!("{:.1} , {:.1} mm", m[0], m[1]);
    let Some(mut d) = v(|s| s.dr.take()).flatten() else {
        if let Some(p) = q("#vpos") { p.set_text_content(Some(&msg)); }
        if matches!(tool.as_str(), "pen" | "note") && npts > 0 { let mut p = stick(x, y, free); if let (true, Some(m), Some(l)) = (e.shift_key() && tool == "pen", root().and_then(|r| ctm(&r)), v(|s| s.pts.last().copied()).flatten()) { p = straight(fwd(m, l.0), p); } v(|s| s.mouse = p); over(); }
        return;
    };
    match &mut d {
        Dr::Pan { x: x0, y: y0, ox, oy } => { let (a, b) = (*ox + x - *x0, *oy + y - *y0); v(|s| { s.ox = a; s.oy = b; }); lay(); }
        Dr::Move { x: x0, y: y0, its, bx, moved, copy, .. } => {
            let (mut dx, mut dy) = (x - *x0, y - *y0);
            if !*moved && dx.hypot(dy) < 3.0 { v(|s| s.dr = Some(d)); return; }
            if !*moved && e.alt_key() { // 처음 자리에 한 벌을 남김
                for it in its.iter() { if let (Ok(c), Some(p)) = (it.e.clone_node_with_deep(true), it.e.parent_node()) { let _ = p.insert_before(&c, Some(&it.e)); } }
                *copy = true;
            }
            *moved = true;
            let mut gl = (None, None);
            if e.shift_key() { let p = straight([0.0; 2], [dx, dy]); dx = p[0]; dy = p[1]; }
            else if snap && !free {
                let (l, r) = v(|s| (near(&s.sx, &[bx[0] + dx, (bx[0] + bx[2]) / 2.0 + dx, bx[2] + dx]), near(&s.sy, &[bx[1] + dy, (bx[1] + bx[3]) / 2.0 + dy, bx[3] + dy]))).unwrap_or_default();
                if let Some(l) = l { dx += l.0; gl.0 = Some(l.1); } if let Some(r) = r { dy += r.0; gl.1 = Some(r.1); }
            }
            v(|s| s.gl = gl);
            for it in its.iter() { move_px(it, dx, dy); }
            msg = format!("가로 {:.2} · 세로 {:.2} mm", dx / z, dy / z);
        }
        Dr::Size { h, bx, its, now } => {
            let mut b = *bx;
            let (l, t, r, bt) = (matches!(h, 0 | 6 | 7), matches!(h, 0..=2), matches!(h, 2..=4), matches!(h, 4..=6));
            let p = stick(x, y, free); let gl = v(|s| s.gl).unwrap_or_default(); v(|s| s.gl = (gl.0.filter(|_| l || r), gl.1.filter(|_| t || bt)));
            if l { b[0] = p[0].min(b[2] - 1.0); } if r { b[2] = p[0].max(b[0] + 1.0); } if t { b[1] = p[1].min(b[3] - 1.0); } if bt { b[3] = p[1].max(b[1] + 1.0); }
            let (w0, h0) = (bx[2] - bx[0], bx[3] - bx[1]);
            if e.shift_key() && w0 > 0.5 && h0 > 0.5 {
                let k = if (l || r) && (t || bt) { ((b[2] - b[0]) / w0).max((b[3] - b[1]) / h0) } else if l || r { (b[2] - b[0]) / w0 } else { (b[3] - b[1]) / h0 };
                if l { b[0] = b[2] - w0 * k; } else { b[2] = b[0] + w0 * k; } if t { b[1] = b[3] - h0 * k; } else { b[3] = b[1] + h0 * k; }
            }
            if e.alt_key() { let (cx, cy) = ((bx[0] + bx[2]) / 2.0, (bx[1] + bx[3]) / 2.0); let (hw, hh) = if e.shift_key() { ((b[2] - b[0] - w0 / 2.0).max(0.5), (b[3] - b[1] - h0 / 2.0).max(0.5)) } else { (if l { cx - b[0] } else if r { b[2] - cx } else { w0 / 2.0 }, if t { cy - b[1] } else if bt { b[3] - cy } else { h0 / 2.0 }) }; let (hw, hh) = (hw.abs().max(0.5), hh.abs().max(0.5)); b = [cx - hw, cy - hh, cx + hw, cy + hh]; }
            let (sx, sy) = (if w0 < 0.3 { 1.0 } else { (b[2] - b[0]) / w0 }, if h0 < 0.3 { 1.0 } else { (b[3] - b[1]) / h0 });
            for it in its.iter() { place(it, [sx, 0.0, 0.0, sy, b[0] - bx[0] * sx, b[1] - bx[1] * sy]); }
            *now = b; msg = format!("너비 {:.2} · 높이 {:.2} mm", (b[2] - b[0]) / z, (b[3] - b[1]) / z);
        }
        Dr::Turn { c, a0, its, now } => {
            let mut a = ((y - c[1]).atan2(x - c[0]) - *a0).to_degrees(); if a > 180.0 { a -= 360.0; } if a < -180.0 { a += 360.0; }
            a = if e.shift_key() { (a / 15.0).round() * 15.0 } else { (a * 10.0).round() / 10.0 };
            for it in its.iter() { place(it, rot_m(*c, a)); } *now = a; msg = format!("{:.1}°", a);
        }
        Dr::Band { x: x0, y: y0, x2, y2, add, .. } => {
            *x2 = x; *y2 = y; let b = [x.min(*x0), y.min(*y0), x.max(*x0), y.max(*y0)];
            let (whole, deep) = v(|s| (s.whole, s.tool == "dir")).unwrap_or_default();
            if (x - *x0).hypot(y - *y0) > 3.0 {
                let mut l = add.clone();
                for e in pickable(deep) { let r = bb(&e); if (if whole { r[0] >= b[0] && r[1] >= b[1] && r[2] <= b[2] && r[3] <= b[3] } else { touches(&e, b) }) && !has_el(&l, &e) { l.push(e); } }
                msg = format!("{}개", l.len());
                // 직접 고르기: 네모 안에 든 꼭짓점만 고름 (다 들었으면 통째로)
                let mut part = vec![];
                if deep && !whole { for e in &l { if let Some((sg, m)) = segs(e).zip(ctm(e)) { let a = anchors(&sg); let tot = a.iter().filter(|a| !a.ctl).count(); let n: Vec<usize> = a.iter().enumerate().filter(|(_, a)| !a.ctl).filter(|(_, a)| { let q = fwd(m, a.p); q[0] >= b[0] && q[0] <= b[2] && q[1] >= b[1] && q[1] <= b[3] }).map(|x| x.0).collect(); if !n.is_empty() && n.len() < tot { part.push((e.clone(), n)); } } } }
                set_sel(l); v(|s| s.part = part);
            }
        }
        Dr::Node { e: el, i, base, x: x0, y: y0, moved } => {
            if !*moved && (x - *x0).hypot(y - *y0) < 3.0 { v(|s| s.dr = Some(d)); return; }
            *moved = true; let mut p = stick(x, y, free);
            if let Some(m) = ctm(el) {
                if e.shift_key() { let a = anchors(base); if let Some(q) = i.checked_sub(1).and_then(|j| a.get(j)).or(a.get(*i + 1)) { p = straight(fwd(m, q.p), p); } }
                put_segs(el, &node_to(base, *i, inv(m, p[0], p[1])), *i);
            }
        }
        Dr::Shape { a, b } => {
            let mut p = stick(x, y, free);
            if e.shift_key() { p = if tool == "line" { straight(*a, p) } else { let k = (p[0] - a[0]).abs().max((p[1] - a[1]).abs()); [a[0] + k * (p[0] - a[0]).signum(), a[1] + k * (p[1] - a[1]).signum()] }; }
            *b = p; msg = format!("너비 {:.2} · 높이 {:.2} mm", (p[0] - a[0]).abs() / z, (p[1] - a[1]).abs() / z);
        }
        Dr::Pen => { let q = upt([x, y]); v(|s| if let Some(l) = s.pts.last_mut() { if (q[0] - l.0[0]).hypot(q[1] - l.0[1]) > 0.0 { l.1 = q; } }); }
        Dr::Row { i, y: y0, to, on } => {
            if !*on && (y - *y0).abs() < 4.0 { v(|s| s.dr = Some(d)); return; }
            *on = true; for r in qa("#vlay .vl") { for c in ["up", "into", "dn"] { cls(&r, c, false); } }
            *to = None;
            if let Some(r) = doc().element_from_point(x as f32, y as f32).and_then(|t| t.closest("#vlay [data-vl]").ok().flatten()) {
                let b = bb(&r); let f = (y - b[1]) / (b[3] - b[1]).max(1.0); let j: usize = data(&r, "vl").parse().unwrap_or(0);
                let g = all().get(j).map(|e| tag(e) == "g").unwrap_or(false);
                let how = if g && f > 0.3 && f < 0.7 { 1 } else if f < 0.5 { 0 } else { 2 };
                if j != *i { cls(&r, ["up", "into", "dn"][how as usize], true); *to = Some((j, how)); }
            }
            v(|s| s.dr = Some(d)); return;
        }
    }
    v(|s| s.dr = Some(d));
    over();
    if let Some(p) = q("#vpos") { p.set_text_content(Some(&msg)); }
}
fn drop_(e: &PointerEvent) {
    let Some(d) = v(|s| { s.gl = (None, None); s.dr.take() }).flatten() else { return };
    let alt = e.alt_key();
    match d {
        Dr::Move { moved, copy, single, .. } => if moved { step(if copy { "복사" } else { "" }); } else if let Some(s) = single { set_sel(vec![s]); paint(); },
        Dr::Size { bx, its, now, .. } => { if now == bx { for it in &its { reset(it); } over(); } else { fit_box(&its, bx, now); step(""); } }
        Dr::Turn { its, now, .. } => if now == 0.0 { for it in &its { reset(it); } over(); } else { step(""); },
        Dr::Band { x, y, x2, y2, add, tap } => { if (x - x2).hypot(y - y2) <= 3.0 { let mut l = add; if let Some(t) = tap { if !has_el(&l, &t) { l.push(t); } } else if l.is_empty() { v(|s| s.inn = None); } set_sel(l); } paint(); }
        Dr::Node { moved, .. } => if moved { let n = v(|s| s.node).flatten(); step(""); v(|s| s.node = n); over(); },
        Dr::Shape { a, b } => { let (a, b) = if alt && !v(|s| s.tool == "line").unwrap_or(false) { ([2.0 * a[0] - b[0], 2.0 * a[1] - b[1]], b) } else { (a, b) }; draw_shape(a, b); }
        Dr::Pen => { // 손이 조금 떨린 것은 굽은 선으로 치지 않음
            let m = root().and_then(|r| ctm(&r)).map(scale).unwrap_or(1.0); v(|s| if let Some(l) = s.pts.last_mut() { if (l.0[0] - l.1[0]).hypot(l.0[1] - l.1[1]) * m < 5.0 { l.1 = l.0; } }); over(); }
        Dr::Row { i, to, on, .. } => {
            if on { match to { Some((j, how)) => row_drop(i, j, how), None => layers() } return; }
            let Some(el) = all().get(i).cloned() else { return };
            if locked(&el) { note(T_LOCK); return; }
            // 누를 때마다 목록을 새로 그려 브라우저의 dblclick이 오지 않으므로 여기서 셈
            thread_local! { static LAST: std::cell::Cell<(usize, f64)> = const { std::cell::Cell::new((0, 0.0)) }; }
            let twice = LAST.with(|x| { let p = x.replace((i, now_ms())); p.0 == i && now_ms() - p.1 < 450.0 });
            if twice && !e.shift_key() && !e.ctrl_key() && !e.meta_key() { LAST.with(|x| x.set((0, 0.0))); row_name(i); return; }
            let mut l = get_sel();
            if e.shift_key() || e.ctrl_key() || e.meta_key() { if let Some(p) = idx(&l, &el) { l.remove(p); } else { l.push(el); } } else { l = vec![el]; }
            set_sel(l); if v(|s| s.tool != "dir").unwrap_or(false) && v(|s| s.tool != "sel").unwrap_or(false) { set_tool("sel"); } else { paint(); }
        }
        Dr::Pan { .. } => over(),
    }
}
fn click(t: &Option<web_sys::EventTarget>) {
    if let Some(b) = closest(t, "[data-vly]") {
        let Some(e) = closest(t, "[data-vl]").and_then(|r| data(&r, "vl").parse::<usize>().ok()).and_then(|i| all().get(i).cloned()) else { return };
        match data(&b, "vly").as_str() {
            "open" => { v(|x| if let Some(p) = idx(&x.open, &e) { x.open.remove(p); } else { x.open.push(e); }); layers(); }
            "eye" => { if e.get_attribute("display").as_deref() == Some("none") { let _ = e.remove_attribute("display"); } else { let _ = e.set_attribute("display", "none"); v(|x| x.sel.retain(|s| !e.contains(Some(s)))); } step(""); }
            _ => { if e.has_attribute("data-lock") { let _ = e.remove_attribute("data-lock"); } else { let _ = e.set_attribute("data-lock", "1"); v(|x| x.sel.retain(|s| !e.contains(Some(s)))); } step(""); }
        }
        return;
    }
    if let Some(b) = closest(t, "[data-vt]") { set_tool(&data(&b, "vt")); }
    else if let Some(b) = closest(t, "[data-val]") { align(&data(&b, "val")); }
    else if let Some(b) = closest(t, "[data-vod]") { order(&data(&b, "vod")); }
    else if let Some(b) = closest(t, "[data-vact]") { let f = data(&b, "vact") == "fill"; v(|x| x.act = if f { "fill" } else { "stroke" }); props(); }
    else if let Some(b) = closest(t, "[data-vcol]") { let c = data(&b, "vcol"); if let Some(a) = v(|x| x.act) { set_color(a, &c); } }
    else if let Some(b) = closest(t, "#ved [data-va]") { if !b.has_attribute("disabled") { act(&data(&b, "va")); } }
}
fn dbl(x: f64, y: f64, t: &Option<web_sys::EventTarget>) {
    if closest(t, "#vstage").is_none() { return; }
    let tool = v(|s| s.tool.clone()).unwrap_or_default();
    if tool == "pen" { pen_done(false); return; }
    let Some(l) = leaf_at(x, y).filter(|l| !locked(l)) else { v(|s| s.inn = None); set_sel(vec![]); paint(); return };
    if tag(&l) == "text" && matches!(tool.as_str(), "sel" | "dir") { edit(&l, false); return; }
    if tool == "dir" { if !node_add(&l, x, y) { if segs(&l).is_none() { note(T_CURVE); } } return; }
    if tool != "sel" { return; }
    match up(&l, false) {
        Some(g) if tag(&g) == "g" => { v(|s| s.inn = Some(g)); set_sel(up(&l, false).into_iter().collect()); paint(); }
        Some(g) => { v(|s| s.tool = "dir".into()); set_sel(vec![g]); paint(); }
        None => {}
    }
}
fn key(e: &KeyboardEvent) {
    let inp = closest(&e.target(), "input,select,textarea").filter(|i| i.get_attribute("type").as_deref() != Some("checkbox"));
    // 뒤 화면의 명령어 줄 같은 칸이 초점을 쥐고 있으면 놓게 함
    let inp = inp.filter(|i| { if i.closest("#ved").ok().flatten().is_some() { return true; } let _ = he(i).blur(); e.prevent_default(); false });
    let (code, k, ctrl, sh) = (e.code(), e.key(), e.ctrl_key() || e.meta_key(), e.shift_key());
    if e.is_composing() { return; }
    if let Some(i) = inp {
        if i.id() == "vtin" { match k.as_str() { "Enter" => { e.prevent_default(); end_edit(true); } "Escape" => { e.prevent_default(); end_edit(false); } _ => {} } return; }
        if i.has_attribute("data-vnm") { if k == "Enter" || k == "Escape" { e.prevent_default(); if k == "Escape" { let _ = i.remove_attribute("data-vnm"); layers(); } else { let _ = he(&i).blur(); } } return; }
        match k.as_str() {
            "Enter" => { e.prevent_default(); match data(&i, "vi").as_str() { "dx" | "dy" => act("move"), "rot0" => act("turn"), "gap0" => {} _ => { let _ = he(&i).blur(); } } return; }
            "Escape" => { e.prevent_default(); let _ = he(&i).blur(); return; }
            _ => {}
        }
        if !(ctrl && matches!(code.as_str(), "KeyS" | "KeyZ" | "KeyY")) { return; }
        if code != "KeyS" && i.tag_name().eq_ignore_ascii_case("input") && !matches!(i.get_attribute("type").as_deref(), Some("number")) { return; }
        let _ = he(&i).blur();
    }
    if v(|s| s.dr.is_some()).unwrap_or(false) && k != "Escape" { return; }
    let z = |x: &str| code == x;
    if ctrl {
        let hit = match code.as_str() {
            "KeyZ" => { go(!sh); true } "KeyY" => { go(false); true }
            "KeyS" => { if save() { note(T_KEPT); let d = q("#ved [data-va=\"close\"]"); if let Some(d) = d { d.set_text_content(Some(T_CLOSE)); } } true }
            "KeyA" => { like("all"); true } "KeyG" => { if sh { ungroup() } else { group() } true }
            "KeyC" => { copy(); true } "KeyX" => { if copy() { v(|s| s.node = None); remove(); } true } "KeyV" => { paste(if sh { 0.0 } else { 3.0 }); true } "KeyD" => { if copy() { paste(3.0); } true }
            "BracketRight" => { order(if sh { "top" } else { "up" }); true } "BracketLeft" => { order(if sh { "bot" } else { "down" }); true }
            "Digit0" | "Numpad0" => { fit(); over(); true } "Equal" | "NumpadAdd" => { zoom(1.25, None); true } "Minus" | "NumpadSubtract" => { zoom(0.8, None); true }
            _ => false,
        };
        if hit || matches!(code.as_str(), "KeyP" | "KeyO" | "KeyN" | "KeyF" | "KeyR" | "KeyE") { e.prevent_default(); }
        return;
    }
    if k.starts_with("Arrow") {
        e.prevent_default(); let d = if sh { 2.0 } else { 0.25 };
        let (dx, dy) = match k.as_str() { "ArrowLeft" => (-d, 0.0), "ArrowRight" => (d, 0.0), "ArrowUp" => (0.0, -d), _ => (0.0, d) };
        move_mm(dx, dy, ""); return;
    }
    match k.as_str() {
        "Escape" => { e.prevent_default(); esc_key(); return; }
        "Enter" => { e.prevent_default(); if v(|s| !s.pts.is_empty()).unwrap_or(false) { pen_done(false); } else if let Some(i) = q("#vdx").and_then(|i| i.dyn_into::<HtmlInputElement>().ok()) { let _ = i.focus(); i.select(); } return; }
        "Delete" | "Backspace" => { e.prevent_default(); if v(|s| s.pts.pop().is_some()).unwrap_or(false) { over(); } else { remove(); } return; }
        "Tab" => return,
        _ => {}
    }
    if z("Space") { e.prevent_default(); if !e.repeat() { v(|s| s.space = true); if let Some(s) = q("#vstage") { cls(&s, "pan", true); } } return; }
    if z("KeyX") { v(|x| x.act = if x.act == "fill" { "stroke" } else { "fill" }); props(); return; }
    if z("Slash") { act("none"); return; }
    let want = if z("Backslash") { "\\".to_string() } else { code.trim_start_matches("Key").to_string() };
    if let Some(t) = TOOLS.iter().find(|t| t.3 == want) { e.prevent_default(); set_tool(t.0); }
}
/// Esc: 하던 것 하나씩 물러남. 창은 닫지 않음
fn esc_key() {
    let Some((d, pts, tool, sel, inn)) = v(|s| (s.dr.take(), !s.pts.is_empty(), s.tool.clone(), !s.sel.is_empty(), s.inn.is_some())) else { return };
    v(|s| s.gl = (None, None));
    if let Some(d) = d { let sn = v(|s| s.hist[s.at].clone()); if !matches!(d, Dr::Pan { .. } | Dr::Row { .. } | Dr::Band { .. }) { if let Some(sn) = sn { let keep = mark(); load(&Snap { svg: sn.svg, sel: if matches!(d, Dr::Move { copy: true, .. }) { sn.sel } else { keep.sel }, open: keep.open, inn: keep.inn }); } } v(|s| s.pts.clear()); paint(); return; }
    if pts { v(|s| s.pts.clear()); over(); return; }
    if tool != "sel" { set_tool("sel"); return; }
    if sel { set_sel(vec![]); } else if inn { v(|s| s.inn = None); }
    paint();
}
fn changed(t: &Option<web_sys::EventTarget>) {
    if let Some(i) = closest(t, "[data-vnm]") {
        let val = i.dyn_ref::<HtmlInputElement>().map(|x| x.value()).unwrap_or_default();
        if let Some(e) = data(&i, "vnm").parse::<usize>().ok().and_then(|n| all().get(n).cloned()) { if val.trim().is_empty() { let _ = e.remove_attribute("data-name"); } else if val != name_of(&e) || e.has_attribute("data-name") { let _ = e.set_attribute("data-name", val.trim()); } step(""); }
        return;
    }
    let val = |i: &Element| i.dyn_ref::<HtmlInputElement>().map(|x| x.value()).or_else(|| i.dyn_ref::<web_sys::HtmlSelectElement>().map(|x| x.value())).unwrap_or_default();
    if let Some(i) = closest(t, "[data-vlike]") { let x = val(&i); if !x.is_empty() { like(&x); } return; }
    if let Some(i) = closest(t, "[data-vc]") {
        let c = i.dyn_ref::<HtmlInputElement>().map(|x| x.checked()).unwrap_or(val(&i) == "1");
        v(|x| match data(&i, "vc").as_str() { "snap" => x.snap = c, "whole" => x.whole = c, "elbow" => x.elbow = c, _ => x.lock_ar = c }); return;
    }
    let Some(i) = closest(t, "[data-vi]") else { return };
    let (p, x) = (data(&i, "vi"), val(&i));
    match p.as_str() {
        "dx" | "dy" | "rot0" | "gap0" => {}
        "color" | "hex" => { let c = if x.starts_with('#') { x.to_lowercase() } else { format!("#{}", x.to_lowercase()) }; let c = if c.len() == 4 { let b: Vec<char> = c.chars().collect(); format!("#{0}{0}{1}{1}{2}{2}", b[1], b[2], b[3]) } else { c }; if c.len() == 7 && c.chars().skip(1).all(|x| x.is_ascii_hexdigit()) { if let Some(a) = v(|x| x.act) { set_color(a, &c); } } else { note("색 값은 #1b272b 처럼 여섯 자리로 적어 주세요"); } }
        "dash2" => set_val("dash", &x),
        "ms" | "me" if x == "-" => {}
        _ => set_val(&p, &x),
    }
}

/// 여는 단추와 창 안의 듣기 — 다른 듣기보다 먼저 불러야 함 (열려 있는 동안 뒤 화면으로 아무것도 새지 않게)
pub fn wire() {
    if vq::print_win() { return; }
    if let Some(b) = doc().body() { let st = create("style", ""); st.set_id("vedcss"); st.set_text_content(Some(include_str!("ved.css"))); b.append_child(&st).ok(); }
    hub::cap::<PointerEvent>("pointerdown", |e| if on() { e.stop_immediate_propagation(); down(&e); });
    hub::cap::<PointerEvent>("pointermove", |e| if on() { e.stop_immediate_propagation(); drag(&e); });
    hub::cap::<PointerEvent>("pointerup", |e| if on() { e.stop_immediate_propagation(); drop_(&e); });
    hub::cap::<PointerEvent>("pointercancel", |e| if on() { e.stop_immediate_propagation(); esc_key(); });
    for n in ["mousedown", "mouseup", "mousemove", "dragstart", "contextmenu", "copy", "cut", "paste", "keypress", "drop", "dragover"] {
        hub::cap::<web_sys::Event>(n, move |e| if on() { e.stop_immediate_propagation(); if matches!(n, "dragstart" | "drop" | "dragover") || (n == "contextmenu" && closest(&e.target(), "input").is_none()) { e.prevent_default(); } });
    }
    hub::cap::<MouseEvent>("click", |e| {
        if on() { e.stop_immediate_propagation(); click(&e.target()); return; }
        if closest(&e.target(), "[data-ved]").is_some() { e.stop_immediate_propagation(); open_sel(); }
    });
    hub::cap::<MouseEvent>("dblclick", |e| if on() { e.stop_immediate_propagation(); dbl(e.client_x() as f64, e.client_y() as f64, &e.target()); });
    hub::cap::<KeyboardEvent>("keydown", |e| if on() { e.stop_immediate_propagation(); key(&e); });
    hub::cap::<KeyboardEvent>("keyup", |e| if on() { e.stop_immediate_propagation(); if e.code() == "Space" { v(|s| s.space = false); if let Some(s) = q("#vstage") { cls(&s, "pan", false); } } });
    hub::cap::<web_sys::Event>("change", |e| if on() { e.stop_immediate_propagation(); changed(&e.target()); });
    hub::cap::<web_sys::Event>("input", |e| if on() { e.stop_immediate_propagation(); });
    hub::cap::<WheelEvent>("wheel", |e| {
        if !on() { return; }
        e.stop_immediate_propagation();
        if closest(&e.target(), "#vstage").is_none() { if e.ctrl_key() { e.prevent_default(); } return; }
        e.prevent_default();
        let u = match e.delta_mode() { 1 => 33.0, 2 => 400.0, _ => 1.0 };
        if e.ctrl_key() || e.alt_key() || e.meta_key() || (view::wheel() == "zoom" && !e.shift_key()) { zoom((-(e.delta_y() * u).clamp(-240.0, 240.0) * 0.0015).exp(), Some([e.client_x() as f64, e.client_y() as f64])); return; }
        let (dx, dy) = if e.shift_key() && e.delta_x() == 0.0 { (e.delta_y() * u, 0.0) } else { (e.delta_x() * u, e.delta_y() * u) };
        v(|s| { s.ox -= dx; s.oy -= dy; }); lay(); over();
    });
    listen::<web_sys::Event>(win().as_ref(), "resize", None, |_| if on() { over(); });
}
/// 고른 칸 패널에 다는 여는 단추
pub fn button() -> String { format!(r#"<div class="pg2 vedb"><button class="sdbtn" data-ved title="화면 가득 펼쳐서 마우스로 고칩니다. 저장하기 전까지 원래 칸은 그대로입니다">{}편집 창으로 열기</button></div>"#, look::svg("frame")) }

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn path_abs() {
        let p = parse("m10 10h5v5l-5-5zM0 0c1 1 2 2 3 3").unwrap();
        assert_eq!(write(&p), "M10 10L15 10L15 15L10 10ZM0 0C1 1 2 2 3 3");
        assert_eq!(anchors(&p).iter().filter(|a| a.ctl).count(), 2);
        // 옮길 자리를 그대로 줌(더할 만큼이 아님): 손잡이를 끌면 그 손잡이만, 꼭짓점을 끌면 붙은 손잡이도 같은 만큼
        let c = |i, q| write(&node_to(&p, i, q)).split_off("M10 10L15 10L15 15L10 10Z".len());
        assert_eq!(c(5, [2.0, 2.0]), "M0 0C2 2 2 2 3 3");
        assert_eq!(c(4, [1.0, 0.0]), "M1 0C2 1 2 2 3 3");
        assert_eq!(c(7, [4.0, 5.0]), "M0 0C1 1 3 4 4 5");
        assert!(parse("M0 0A1 1 0 01 5 5").is_none());
    }
    #[test] fn pen() { let a = [0.0, 0.0]; let b = [10.0, 0.0]; assert_eq!(pen_d(&[(a, a), (b, b)], true), "M0 0L10 0Z"); assert_eq!(pen_d(&[(a, [2.0, 2.0]), (b, b)], false), "M0 0C2 2 10 0 10 0"); }
    #[test] fn mats() { let m = [2.0, 0.5, -0.5, 2.0, 7.0, 9.0]; let i = mul(minv(m), m); for (a, b) in i.iter().zip([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]) { assert!((a - b).abs() < 1e-9); } }
}
