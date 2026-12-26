//! v2.6.27 도형 꾸미기 — 선 끝 · 빗금 · 그라데이션 · 돌리기/크기 · 맞추기 · 다각형/별/호 · SVG 가져오기/내보내기
//! 값은 모두 도형 SVG 안(속성 · defs · data-*)에 적음 — 문서 형식은 그대로, 옛 버전에서도 같은 모양으로 보임
use super::*;
use pas_core::shapes as s;
use std::cell::Cell;

pub const T_END: &str = "선 끝";
pub const T_PAINT: &str = "면 채우기";
pub const T_TURN: &str = "돌리기 · 크기";
pub const T_ALIGN: &str = "도형 맞추기";
const IMPORT: &str = "도형 파일(SVG) 넣기";
const IMPORT_MORE: &str = "도형 파일 더 넣기";
const EXPORT: &str = "도형 파일로 내보내기";
pub const BIG: &str = "도형 파일이 너무 커서 넣지 않았습니다 (1.5MB까지). 그림 파일로 바꿔 넣어 주세요";
const PAINTS: [(&str, &str); 2] = [("linear", "그라데이션"), ("radial", "둥근 그라데이션")];
const ALIGNS: [(&str, &str); 8] = [("l", "왼쪽"), ("c", "가운데"), ("r", "오른쪽"), ("t", "위"), ("m", "중간"), ("b", "아래"), ("h", "가로 고르게"), ("v", "세로 고르게")];

thread_local! {
    static SIDES: Cell<(usize, usize, bool)> = const { Cell::new((6, 5, false)) };
}

fn url_id(v: &str) -> Option<String> {
    let t = v.trim().strip_prefix("url(")?.split(')').next()?;
    t.trim_matches(|c| c == '"' || c == '\'' || c == ' ').strip_prefix('#').map(|x| x.to_string())
}
fn by_id(root: &Element, id: &str) -> Option<Element> { shp::all(root).into_iter().find(|e| e.id() == id) }
/// 요소의 fill · marker-* 가 가리키는 정의
fn def_of(root: &Element, e: &Element, attr: &str) -> Option<Element> {
    let v = e.get_attribute(attr).filter(|v| v.starts_with("url(")).or_else(|| e.get_attribute("style").and_then(|s| s.split(';').find_map(|d| d.split_once(':').filter(|x| x.0.trim() == attr).map(|x| x.1.trim().to_string()))))?;
    by_id(root, &url_id(&v)?)
}
/// 정의가 없으면 끝에 붙임 (앞 요소들의 차례가 바뀌지 않게)
pub fn ensure(root: &Element, id: &str, xml: &str) {
    if by_id(root, id).is_none() { let _ = root.insert_adjacent_html("beforeend", &format!(r#"<defs data-pas="1">{}</defs>"#, xml)); }
}
/// 아무도 쓰지 않는 우리 정의를 지움
pub(super) fn gc(root: &Element) {
    let xml = root.inner_html();
    for d in qa_in(root, "defs[data-pas]") {
        let used = d.first_element_child().map(|c| { let id = c.id(); xml.contains(&format!("url(#{})", id)) || xml.contains(&format!("url(&quot;#{}&quot;)", id)) }).unwrap_or(false);
        if !used { d.remove(); }
    }
}
/// 고른 것 모두에 f — 되돌리기 한 번. n = 몇 번째로 고른 것
pub fn apply(f: impl Fn(&Element, &Element, usize) -> bool) {
    let Some((k, sel)) = shp::selected() else { return };
    with(|a| {
        if shp::locked(a, &k, false) { return; }
        a.snap();
        let mut keep = vec![];
        let ok = shp::mutate(a, &k, |_, r| {
            let v = shp::all(r);
            let els: Vec<Element> = sel.iter().filter_map(|i| v.get(*i).cloned()).collect();
            let mut any = false;
            for (n, e) in els.iter().enumerate() { any |= f(r, e, n); }
            if !any { return false; }
            gc(r);
            let v = shp::all(r);
            keep = els.iter().filter_map(|e| v.iter().position(|x| x.is_same_node(Some(e)))).collect();
            true
        });
        if ok { shp::set_selected(keep); shp::commit(a); } else { a.undo.pop(); }
    });
}
/// 선 색을 바꾸면 선 끝 표시도 같은 색으로
pub fn recolor(root: &Element, e: &Element) {
    let color = e.get_attribute("stroke").unwrap_or_default();
    for at in ["marker-start", "marker-end"] {
        let Some(kind) = def_of(root, e, at).and_then(|d| d.get_attribute("data-kind")) else { continue };
        if let Some((id, xml)) = s::marker_def(&kind, &color) { ensure(root, &id, &xml); shp::put(e, at, &format!("url(#{})", id)); }
    }
    gc(root);
}

/// 모양 복사(스포이트)에 담는 정의 — 화면의 id에서 칸 머리글을 뗌
pub fn look_defs(root: &Element, e: &Element) -> (Vec<(String, String)>, Vec<String>) {
    let mut attrs = vec![]; let mut defs = vec![];
    for at in ["fill", "marker-start", "marker-end"] {
        let Some(d) = def_of(root, e, at) else { continue };
        let id = d.id();
        let Some(i) = ["ph-", "pg-", "pm-"].iter().find_map(|p| id.find(p)) else { continue };
        let Some(plain) = id.get(i..).map(|x| x.to_string()) else { continue };
        defs.push(d.outer_html().replacen(&format!("id=\"{}\"", id), &format!("id=\"{}\"", plain), 1));
        attrs.push((at.to_string(), format!("url(#{})", plain)));
    }
    (attrs, defs)
}
/// 복사해 둔 정의를 받는 도형에 넣음
pub fn put_defs(root: &Element, l: &Value) {
    for x in l["defs"].as_array().into_iter().flatten() {
        let x = sv(x);
        let Some(id) = x.split("id=\"").nth(1).and_then(|r| r.split('"').next()) else { continue };
        ensure(root, id, &x);
    }
}

// ───── 다각형 · 별 · 호 ─────
/// 새로 그리기 도구: 찍은 점 → SVG 요소
pub fn draw(tool: &str, p: &[[f64; 2]], face: &str, line: &str) -> Option<String> {
    let (n, st, pie) = SIDES.with(|x| x.get());
    let (c, q) = (*p.first()?, *p.get(1)?);
    Some(match tool {
        "다각형" => format!(r#"<polygon points="{}"{}/>"#, s::polygon_pts(c, q, n), face),
        "별" => format!(r#"<polygon points="{}"{}/>"#, s::star_pts(c, q, st, 0.45), face),
        "호" => { let d = s::arc_d(c, q, *p.get(2)?, pie); format!(r#"<path d="{}"{}/>"#, d, if pie { face.to_string() } else { format!(r#"{} fill="none""#, line) }) }
        _ => return None,
    })
}
pub fn tool_panel(tool: &str) -> String {
    let (n, st, pie) = SIDES.with(|x| x.get());
    let num = |lab: &str, key: &str, v: usize| format!(r#"<div class="pg2"><label class="pf2">{}<input type="number" min="3" max="60" step="1" data-art="{}" value="{}"></label></div>"#, lab, key, v);
    match tool { "다각형" => num("변의 수", "n", n), "별" => num("뾰족한 끝 수", "star", st), "호" => format!(r#"<div class="pg2"><label class="pf2 wide"><input type="checkbox" data-art="pie"{}> 부채꼴로 그리기</label></div>"#, if pie { " checked" } else { "" }), _ => String::new() }
}

// ───── 패널 ─────
fn opts(list: &[(&str, &str)], now: &str) -> String { list.iter().map(|(v, l)| format!(r#"<option value="{}"{}>{}</option>"#, v, if *v == now { " selected" } else { "" }, l)).collect() }
fn gstyle(e: &Element, p: &str) -> String { win().get_computed_style(e).ok().flatten().and_then(|c| c.get_property_value(p).ok()).unwrap_or_default() }
fn color_or(v: String, or: &str) -> String { let h = shp::hexof(&v); if h.is_empty() { or.to_string() } else { h } }
/// 화면의 도형 요소 e가 지금 어떻게 칠해져 있는지: (종류, 색1, 색2, 간격(안 단위), 각도)
fn paint_of(root: &Element, e: &Element) -> (String, String, String, f64, f64) {
    match def_of(root, e, "fill") {
        Some(d) => {
            let g = |n: &str| d.get_attribute(n).unwrap_or_default();
            (g("data-kind"), g("data-c"), g("data-bg"), g("data-gap").parse().unwrap_or(0.0), g("data-ang").parse().unwrap_or(0.0))
        }
        None => (String::new(), color_or(gstyle(e, "fill"), "#5f9a50"), String::new(), 0.0, 0.0),
    }
}
/// 고른 요소에 대한 칸 (도형 고치는 중)
pub fn panel(a: &App, k: &str, el: &Element, count: usize) -> String {
    let Some(root) = shp::root_of(k) else { return String::new() };
    let tag = el.tag_name().to_lowercase();
    let grouped = el.class_list().contains("pasg");
    let mut h = String::new();
    let open = tag == "line" || tag == "polyline" || (tag == "path" && !el.get_attribute("d").unwrap_or_default().to_ascii_lowercase().contains('z'));
    if open && !grouped {
        let now = |at: &str| def_of(&root, el, at).and_then(|d| d.get_attribute("data-kind")).unwrap_or_default();
        let cap = gstyle(el, "stroke-linecap");
        h += &format!(r#"<div class="kp-sec">{}</div><div class="pg2"><label class="pf2">시작<select data-art="marker-start">{}</select></label><label class="pf2">끝<select data-art="marker-end">{}</select></label></div><div class="pg2"><label class="pf2 wide">끝 모양<select data-art="cap">{}</select></label></div>"#,
            T_END, opts(&s::ENDS, &now("marker-start")), opts(&s::ENDS, &now("marker-end")), opts(&[("butt", "딱 자름"), ("round", "둥글게"), ("square", "네모나게")], &cap));
    }
    if matches!(tag.as_str(), "rect" | "circle" | "ellipse" | "polygon" | "path" | "polyline") && !grouped {
        let (kind, c1, c2, gap, ang) = paint_of(&root, el);
        let list: Vec<(&str, &str)> = std::iter::once(("", "단색")).chain(s::HATCHES.iter().copied()).chain(PAINTS.iter().copied()).collect();
        let hatch = s::HATCHES.iter().any(|x| x.0 == kind);
        let grad = PAINTS.iter().any(|x| x.0 == kind);
        h += &format!(r#"<div class="kp-sec">{}</div><div class="pg2"><label class="pf2 wide">무늬<select data-art="paint">{}</select></label></div>"#, T_PAINT, opts(&list, &kind));
        if hatch || grad {
            let c1 = if c1.is_empty() { "#1b272b".to_string() } else { c1 };
            h += &format!(r#"<div class="pg2"><label class="pf2">{}<input type="color" data-art="c1" value="{}"></label><label class="pf2"><input type="checkbox" data-art="c2on"{}>{}<input type="color" data-art="c2" value="{}"></label></div>"#,
                if hatch { "선 색" } else { "첫 색" }, c1, if c2.is_empty() { "" } else { " checked" }, if hatch { "바탕색" } else { "둘째 색" }, if c2.is_empty() { "#ffffff" } else { &c2 });
            if hatch {
                let mm = gap * rel(&root, el) / shp::unit_mm(a, k);
                h += &format!(r#"<div class="pg2"><label class="pf2">간격<input type="number" min="0.5" max="30" step="0.5" data-art="gap" value="{}"><i>mm</i></label></div>"#, s::num((mm * 10.0).round() / 10.0));
            }
            if kind == "linear" { h += &format!(r#"<div class="pg2"><label class="pf2">방향<input type="number" min="0" max="359" step="15" data-art="ang" value="{}"><i>°</i></label></div>"#, s::num(ang)); }
        }
    }
    let at = |n: &str, or: &str| el.get_attribute(n).unwrap_or_else(|| or.to_string());
    h += &format!(r#"<div class="kp-sec">{}</div><div class="pg2"><label class="pf2">돌리기<input type="number" step="5" data-art="rot" value="{}"><i>°</i></label><label class="pf2">크기<input type="number" min="5" max="2000" step="5" data-art="sc" value="{}"><i>%</i></label></div>"#, T_TURN, esc(&at("data-rot", "0")), esc(&at("data-sc", "100")));
    h += &format!(r#"<div class="kp-sec">{} <small>{}</small></div><div class="pg2 shalign">"#, T_ALIGN, if count > 1 { format!("고른 {}개끼리", count) } else { "칸에".to_string() });
    for (v, lab) in ALIGNS { if count < 3 && (v == "h" || v == "v") { continue; } h += &format!(r#"<button class="sdbtn" data-arta="al-{}">{}</button>"#, v, lab); }
    h += "</div>";
    if count == 1 { h += r#"<div class="v9note">Shift를 누른 채 다른 것을 누르면 여러 개를 고릅니다</div>"#; }
    h
}
/// 도형 칸 아래: 파일로 넣고 빼기
pub fn files_panel(has: bool) -> String {
    let b = |act: &str, ic: &str, lab: &str| format!(r#"<button class="sdbtn" data-arta="{}">{}{}</button>"#, act, look::svg(ic), lab);
    if has { format!(r#"<div class="pg2">{}{}</div>"#, b("export", "export", EXPORT), b("import", "open", IMPORT_MORE)) } else { format!(r#"<div class="pg2">{}</div>"#, b("import", "open", IMPORT)) }
}
/// 요소 좌표 1 = 도형 좌표 몇
fn rel(root: &Element, e: &Element) -> f64 { match (shp::ctm(e), shp::ctm(root)) { (Some(a), Some(b)) => shp::scale(a) / shp::scale(b), _ => 1.0 } }

// ───── 값 바꾸기 ─────
/// 화면에서 고른 요소들
fn screen() -> Option<(String, Element, Vec<Element>)> {
    let (k, sel) = shp::selected()?;
    let root = shp::root_of(&k)?;
    let v = shp::all(&root);
    let els: Vec<Element> = sel.iter().filter_map(|i| v.get(*i).cloned()).collect();
    (!els.is_empty()).then_some((k, root, els))
}
fn val(sel: &str) -> Option<String> {
    let e = q(&format!("#side [data-art=\"{}\"]", sel))?;
    Reflect::get(&e, &"value".into()).ok()?.as_string()
}
fn checked(sel: &str) -> bool { q(&format!("#side [data-art=\"{}\"]", sel)).and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.checked()).unwrap_or(false) }

fn set_paint(changed: &str) {
    let Some((k, root, els)) = screen() else { return };
    let kind = val("paint").unwrap_or_default();
    let (_, old1, _, _, _) = paint_of(&root, &els[0]);
    let c1 = val("c1").unwrap_or(old1);
    let grad = PAINTS.iter().any(|x| x.0 == kind);
    // 그라데이션을 새로 고르면 둘째 색은 흰색, 빗금은 바탕 없이
    let c2 = if checked("c2on") { val("c2") } else if changed == "paint" && grad && q("#side [data-art=\"c2on\"]").is_none() { Some("#ffffff".to_string()) } else { None };
    let gap = val("gap").and_then(|v| v.parse::<f64>().ok()).unwrap_or(2.0).clamp(0.5, 30.0);
    let ang = val("ang").and_then(|v| v.parse::<f64>().ok()).unwrap_or(90.0);
    let u = with(|a| shp::unit_mm(a, &k)).unwrap_or(1.0);
    let kx: Vec<f64> = els.iter().map(|e| rel(&root, e)).collect();
    apply(move |r, e, n| {
        let q = u / kx.get(n).copied().unwrap_or(1.0);
        let def = if grad { Some(s::grad_def(kind == "radial", &c1, c2.as_deref(), ang)) } else { s::hatch_def(&kind, &c1, c2.as_deref(), gap * q, 0.25 * q) };
        match def {
            Some((id, xml)) => { ensure(r, &id, &xml); shp::put(e, "fill", &format!("url(#{})", id)); shp::put(e, "fill-opacity", ""); }
            None => shp::put(e, "fill", &s::hex(&c1)),
        }
        true
    });
}
fn set_end(at: &str, kind: &str) {
    let Some((_, _, els)) = screen() else { return };
    let colors: Vec<String> = els.iter().map(|e| color_or(gstyle(e, "stroke"), "#1b272b")).collect();
    let (at, kind) = (at.to_string(), kind.to_string());
    apply(move |r, e, n| {
        match s::marker_def(&kind, colors.get(n).map(|x| x.as_str()).unwrap_or("#1b272b")) {
            Some((id, xml)) => { ensure(r, &id, &xml); shp::put(e, &at, &format!("url(#{})", id)); }
            None => shp::put(e, &at, ""),
        }
        true
    });
}
/// 돌리기 · 크기: 각 요소의 가운데를 축으로
fn turn(rot: bool, v: f64) {
    let Some((_, _, els)) = screen() else { return };
    let centers: Vec<[f64; 2]> = els.iter().map(|e| {
        let r = e.get_bounding_client_rect();
        e.parent_element().and_then(|p| shp::ctm(&p)).map(|m| shp::inv(m, r.left() + r.width() / 2.0, r.top() + r.height() / 2.0)).unwrap_or([0.0, 0.0])
    }).collect();
    let widths: Vec<f64> = els.iter().map(|e| gstyle(e, "stroke-width").trim_end_matches("px").parse().unwrap_or(0.0)).collect();
    apply(move |_, e, n| {
        let Some(c) = centers.get(n) else { return false };
        let (key, def) = if rot { ("data-rot", 0.0) } else { ("data-sc", 100.0) };
        let now = e.get_attribute(key).and_then(|x| x.parse::<f64>().ok()).unwrap_or(def);
        let want = if rot { v.rem_euclid(360.0) } else { v.clamp(5.0, 2000.0) };
        if (want - now).abs() < 1e-6 { return false; }
        let old = e.get_attribute("transform").unwrap_or_default();
        let (x, y) = (s::num(c[0]), s::num(c[1]));
        let t = if rot {
            // 같은 축으로 이미 돌렸으면 합침
            let head = old.strip_prefix("rotate(").and_then(|r| r.split_once(')'));
            match head.map(|(h, tail)| (shp::nums(h), tail)) {
                Some((h, tail)) if h.len() == 3 && (h[1] - c[0]).abs() < 0.05 && (h[2] - c[1]).abs() < 0.05 => format!("rotate({} {} {}){}", s::num((h[0] + want - now).rem_euclid(360.0)), x, y, tail),
                _ => format!("rotate({} {} {}) {}", s::num(want - now), x, y, old),
            }
        } else {
            let f = want / now.max(0.01);
            // 선 굵기는 그대로
            if !e.class_list().contains("pasg") { if let Some(w) = widths.get(n).filter(|w| **w > 0.0) { shp::put(e, "stroke-width", &s::num(w / f)); } }
            format!("translate({x} {y}) scale({}) translate({} {}) {}", s::num(f), s::num(-c[0]), s::num(-c[1]), old)
        };
        let _ = e.set_attribute("transform", t.trim());
        if (want - def).abs() < 1e-6 { let _ = e.remove_attribute(key); } else { let _ = e.set_attribute(key, &s::num(want)); }
        true
    });
}
fn align(how: &str) {
    let Some((_, root, els)) = screen() else { return };
    let r: Vec<[f64; 4]> = els.iter().map(|e| { let r = e.get_bounding_client_rect(); [r.left(), r.top(), r.width(), r.height()] }).collect();
    // 가로(0) · 세로(1), 앞(0) · 가운데(.5) · 뒤(1)
    let (ax, at) = match how { "l" => (0, 0.0), "c" => (0, 0.5), "r" => (0, 1.0), "t" => (1, 0.0), "m" => (1, 0.5), "b" => (1, 1.0), "h" => (0, -1.0), _ => (1, -1.0) };
    let mut d = vec![0.0; r.len()];
    let pos = |b: &[f64; 4], f: f64| b[ax] + b[ax + 2] * f;
    if at < 0.0 {
        let mut order: Vec<usize> = (0..r.len()).collect();
        order.sort_by(|a, b| pos(&r[*a], 0.5).total_cmp(&pos(&r[*b], 0.5)));
        let (Some(f), Some(l)) = (order.first(), order.last()) else { return };
        if r.len() < 3 { return; }
        let (from, step) = (pos(&r[*f], 0.5), (pos(&r[*l], 0.5) - pos(&r[*f], 0.5)) / (r.len() - 1) as f64);
        for (n, i) in order.iter().enumerate() { d[*i] = from + step * n as f64 - pos(&r[*i], 0.5); }
    } else {
        let base = if r.len() > 1 {
            let lo = r.iter().map(|b| b[ax]).fold(f64::MAX, f64::min);
            let hi = r.iter().map(|b| b[ax] + b[ax + 2]).fold(f64::MIN, f64::max);
            lo + (hi - lo) * at
        } else { let b = root.get_bounding_client_rect(); if ax == 0 { b.left() + b.width() * at } else { b.top() + b.height() * at } };
        for (n, b) in r.iter().enumerate() { d[n] = base - pos(b, at); }
    }
    let mv: Vec<[f64; 2]> = els.iter().zip(&r).zip(&d).map(|((e, b), d)| {
        let Some(m) = e.parent_element().and_then(|p| shp::ctm(&p)) else { return [0.0, 0.0] };
        let (x, y) = (b[0], b[1]);
        let p = shp::inv(m, x, y); let q = shp::inv(m, x + if ax == 0 { *d } else { 0.0 }, y + if ax == 1 { *d } else { 0.0 });
        [q[0] - p[0], q[1] - p[1]]
    }).collect();
    apply(move |_, e, n| { let Some(m) = mv.get(n) else { return false }; shp::shift(e, m[0], m[1]); true });
}

// ───── SVG 파일 ─────
fn export() {
    let Some((text, name)) = with(|a| {
        let k = a.sel.clone()?;
        let d = a.s.dat.get(&k).filter(|d| v2614::is_shape(d))?;
        let vb: Vec<f64> = d["vb"].as_array().map(|v| v.iter().map(fv).collect()).unwrap_or_default();
        let vb = match vb.as_slice() { [x, y, w, h] => [*x, *y, *w, *h], _ => [0.0, 0.0, 100.0, 100.0] };
        let r = v269::rect(a, &k);
        Some((s::export_svg(vb, d["par"].as_str().unwrap_or("xMidYMid meet"), &v2614::clean(&pool::svg(d), ""), [r[2], r[3]]), format!("도형_{}.svg", k)))
    }).flatten() else { return };
    save_file(&text, &name);
    toast(&format!("{} 파일로 내보냈습니다", name));
}
/// 글을 svg 파일로 내려받게 함
pub fn save_file(text: &str, name: &str) {
    let parts = js_sys::Array::of1(&text.into());
    let opt = web_sys::BlobPropertyBag::new(); opt.set_type("image/svg+xml");
    let Ok(b) = web_sys::Blob::new_with_str_sequence_and_options(&parts, &opt) else { return };
    let Ok(u) = web_sys::Url::create_object_url_with_blob(&b) else { return };
    if let Ok(l) = create("a", "").dyn_into::<web_sys::HtmlAnchorElement>() {
        l.set_href(&u); l.set_download(name);
        let _ = doc().body().map(|b| b.append_child(&l)); l.click(); l.remove();
    }
}
/// 받은 SVG를 걸러서 칸에 넣음. 이미 도형이면 그 위에 겹쳐 넣음
pub fn put_svg(a: &mut App, k: &str, src: &str) -> Result<(), String> {
    if shp::locked(a, k, false) { return Err(String::new()); }
    let (vb, body) = s::import_svg(src)?;
    if body.len() > 1_500_000 { return Err(BIG.to_string()); }
    a.snap();
    match a.s.dat.get(k).filter(|d| v2614::is_shape(d)) {
        Some(d) => {
            let at: Vec<f64> = d["vb"].as_array().map(|v| v.iter().map(fv).collect()).unwrap_or_default();
            let at = match at.as_slice() { [x, y, w, h] => [*x, *y, *w, *h], _ => [0.0, 0.0, 100.0, 100.0] };
            // 두 파일의 id가 겹치지 않게 머리글을 붙임
            let n = pool::svg(d).matches("<svg").count() + 1;
            let body = v2614::clean(&body, &format!("in{}-", n));
            let add = format!(r#"<svg x="{}" y="{}" width="{}" height="{}" viewBox="{} {} {} {}">{}</svg>"#, s::num(at[0]), s::num(at[1]), s::num(at[2]), s::num(at[3]), s::num(vb[0]), s::num(vb[1]), s::num(vb[2]), s::num(vb[3]), body);
            if !shp::mutate(a, k, |_, r| r.insert_adjacent_html("beforeend", &add).is_ok()) { a.undo.pop(); return Err("이 도형에는 더 넣지 못했습니다".to_string()); }
        }
        None => {
            if a.s.dat.contains_key(k) { a.undo.pop(); return Err("자료가 든 칸에는 넣지 않습니다. 빈 칸을 고르세요".to_string()); }
            let mut d = json!({"종류": "도형", "vb": vb, "par": "xMidYMid meet", "svg": body});
            pool::pack(&mut d);
            a.s.dat.insert(k.to_string(), d);
        }
    }
    shp::commit(a);
    Ok(())
}
fn import(k: String) {
    let Some(i) = create("input", "").dyn_into::<HtmlInputElement>().ok() else { return };
    i.set_type("file"); i.set_id("artIn"); let _ = i.set_attribute("accept", ".svg,image/svg+xml"); let _ = i.set_attribute("hidden", "");
    if let Some(o) = q("#artIn") { o.remove(); }
    let _ = doc().body().map(|b| b.append_child(&i));
    listen::<web_sys::Event>(&i, "change", None, move |e| {
        let Some(x) = e.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
        let Some(f) = x.files().and_then(|f| f.get(0)) else { return };
        let k = k.clone();
        x.remove();
        spawn_local(async move {
            if f.size() > s::MAX_BYTES as f64 { toast(BIG); return; }
            let Some(t) = JsFuture::from(f.text()).await.ok().and_then(|v| v.as_string()) else { toast("파일을 읽지 못했습니다"); return };
            match with(|a| put_svg(a, &k, &t)) {
                Some(Ok(())) => toast("도형 파일을 넣었습니다 (Ctrl+Z로 되돌리기)"),
                Some(Err(m)) if !m.is_empty() => toast(&m),
                _ => {}
            }
        });
    });
    i.click();
}

pub fn wire() {
    if vq::print_win() { return; }
    let Some(side) = q("#side") else { return };
    listen::<MouseEvent>(&side, "click", None, |e| {
        let Some(b) = closest(&e.target(), "[data-arta]") else { return };
        let act = data(&b, "arta");
        match act.as_str() {
            "export" => export(),
            "import" => if let Some(k) = with(|a| a.sel.clone()).flatten() { import(k) },
            x => if let Some(h) = x.strip_prefix("al-") { align(h) },
        }
    });
    listen::<web_sys::Event>(&side, "change", None, |e| {
        let Some(t) = closest(&e.target(), "[data-art]") else { return };
        let key = data(&t, "art");
        let v = Reflect::get(&t, &"value".into()).ok().and_then(|v| v.as_string()).unwrap_or_default();
        let num = v.trim().parse::<f64>().ok().filter(|x| x.is_finite());
        match key.as_str() {
            "n" | "star" => if let Some(n) = num { SIDES.with(|x| { let mut c = x.get(); let n = (n as usize).clamp(3, 60); if key == "n" { c.0 = n } else { c.1 = n } x.set(c); }); },
            "pie" => SIDES.with(|x| { let mut c = x.get(); c.2 = checked("pie"); x.set(c); }),
            "marker-start" | "marker-end" => set_end(&key, &v),
            "cap" => apply(move |_, e, _| { shp::put(e, "stroke-linecap", &v); true }),
            "rot" => if let Some(n) = num { turn(true, n) },
            "sc" => if let Some(n) = num { turn(false, n) },
            "paint" | "c1" | "c2" | "c2on" | "gap" | "ang" => set_paint(&key),
            _ => {}
        }
    });
}
