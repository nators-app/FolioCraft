//! SVG 정리 · 그림으로 보기 · 검사. 무엇을 남기는지는 코어(core/src/shapes.rs) 한 곳의 규칙을 씀 — 여기서 통과한 것은 화면에서도 그대로 보임.
use crate::*;
use resvg::tiny_skia::{Pixmap, Rect, Transform};
use resvg::usvg::{self, roxmltree, Node, Paint};
use std::collections::HashSet;

use pas_core::shapes::{attr_keep, bare_url, TAGS};
/// 짧게 줄일 자리 숫자 (transform · 굵기 · 투명도는 그대로)
const COORD: [&str; 15] = ["d", "points", "x", "y", "x1", "y1", "x2", "y2", "cx", "cy", "r", "rx", "ry", "width", "height"];
const NS: &str = r#"xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink""#;

fn esc(s: &str, attr: bool) -> String { let s = s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;"); if attr { s.replace('"', "&quot;").replace('\n', "&#10;") } else { s } }
/// 숫자만 소수 dg 자리로 (글자 · 띄어쓰기는 그대로). 호(A)의 붙은 깃발 때문에 a/A 가 든 경로는 건드리지 않음
fn short(v: &str, dg: usize) -> String {
    if v.contains(['a', 'A', 'e', 'E', '%']) { return v.into(); }
    let (b, mut o, mut i) = (v.as_bytes(), String::with_capacity(v.len()), 0);
    while i < b.len() {
        let c = b[i];
        if !(c.is_ascii_digit() || c == b'.' || (c == b'-' || c == b'+') && b.get(i + 1).map(|n| n.is_ascii_digit() || *n == b'.').unwrap_or(false)) { let l = v[i..].chars().next().unwrap(); o.push(l); i += l.len_utf8(); continue; }
        let s = i; i += 1; let mut dot = c == b'.';
        while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.' && !dot) { dot |= b[i] == b'.'; i += 1; }
        let raw = &v[s..i];
        let t = match raw.parse::<f64>() { Ok(x) => { let t = format!("{:.*}", dg, x); let t = if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_string() } else { t }; if t == "-0" { "0".into() } else { t } } Err(_) => raw.into() };
        let t = if t.len() < raw.len() { t } else { raw.to_string() };
        // 「1.5.25」처럼 붙여 쓴 숫자가 하나로 합쳐지지 않게
        if s > 0 && (b[s - 1].is_ascii_digit() || b[s - 1] == b'.') && !t.starts_with(['-', '+']) { o.push(' '); }
        o += &t;
    }
    o
}
pub struct Clean { pub svg: String, pub dropped: Vec<String> }
/// 안쪽 SVG 글 정리. dg = 자리 숫자 소수점 아래 몇 자리까지 (None = 숫자는 그대로), no_text = 글을 뺌(바탕색 재기용)
pub fn clean(src: &str, dg: Option<usize>, no_text: bool) -> R<Clean> {
    if src.len() > MAX_SVG { return Err("SVG가 4MB보다 큽니다".into()); }
    let whole = src.trim_start().starts_with("<svg") || src.trim_start().starts_with("<?xml");
    let s = if whole { src.to_string() } else { format!("<svg {}>{}</svg>", NS, src) };
    let doc = roxmltree::Document::parse(&s).map_err(|e| format!("SVG 글이 잘못됐습니다 (화면에서 칸이 비어 보임): {}", e))?;
    // 쓰이는 id
    let mut used: HashSet<String> = HashSet::new();
    let ids: HashSet<&str> = doc.descendants().filter_map(|n| n.attribute("id")).collect();
    for n in doc.descendants() { for a in n.attributes() {
        let v = &bare_url(a.value());
        for p in v.split("url(#").skip(1) { if let Some(e) = p.find(')') { used.insert(p[..e].to_string()); } }
        if a.name() == "href" { if let Some(x) = v.strip_prefix('#') { used.insert(x.into()); } }
    } }
    let mut drop: Vec<String> = used.iter().filter(|u| !ids.contains(u.as_str())).map(|u| format!("가리키는 것이 없음: #{}", u)).collect();
    drop.sort();
    let mut o = String::new();
    for c in doc.root_element().children() { walk(c, &mut o, &used, dg, no_text, &mut drop, 0)?; }
    drop.dedup();
    Ok(Clean { svg: o.trim().to_string(), dropped: drop })
}
fn walk(n: roxmltree::Node, o: &mut String, used: &HashSet<String>, dg: Option<usize>, no_text: bool, drop: &mut Vec<String>, depth: usize) -> R<()> {
    if depth > 200 { return Err("SVG가 너무 깊게 겹쳐 있습니다".into()); }
    if n.is_text() { o.push_str(&esc(n.text().unwrap_or(""), false)); return Ok(()); }
    if !n.is_element() { return Ok(()); }
    let t = n.tag_name().name();
    if !TAGS.contains(&t.to_lowercase().as_str()) { drop.push(format!("쓸 수 없는 것: <{}>", t)); return Ok(()); }
    if no_text && t == "text" { return Ok(()); }
    o.push('<'); o.push_str(t);
    for a in n.attributes() {
        let (k, v) = (a.name(), a.value());
        let xl = a.namespace() == Some("http://www.w3.org/1999/xlink");
        let l = k.to_lowercase();
        let xml = a.namespace() == Some("http://www.w3.org/XML/1998/namespace");
        if a.namespace().is_some() && !xl && !xml { continue; } // 그림 도구가 붙인 저희만의 표시
        let Some(v) = attr_keep(&format!("{}{}", if xl { "xlink:" } else if xml { "xml:" } else { "" }, k), v) else { drop.push(if l == "href" { "바깥 주소 그림".into() } else { format!("쓸 수 없는 값: {}", k) }); continue };
        let v = v.as_str();
        if l == "id" && !used.contains(v) { continue; }
        let v2 = match dg { Some(d) if COORD.contains(&k) => short(v, d), _ => v.to_string() };
        let pre = if xl { "xlink:" } else if xml { "xml:" } else { "" };
        o.push_str(&format!(" {}{}=\"{}\"", pre, k, esc(&v2, true)));
    }
    if !n.has_children() { o.push_str("/>"); return Ok(()); }
    o.push('>');
    for c in n.children() { walk(c, o, used, dg, no_text, drop, depth + 1)?; }
    o.push_str(&format!("</{}>", t));
    Ok(())
}
pub fn vb(a: &Value) -> R<[f64; 4]> {
    let v = grid::arr(&a["vb"], 4, "vb")?;
    if v[2] <= 0.0 || v[3] <= 0.0 { return Err("「vb」의 너비 · 높이는 0보다 커야 합니다".into()); }
    Ok([v[0], v[1], v[2], v[3]])
}
pub fn tree(inner: &str, v: [f64; 4]) -> R<usvg::Tree> {
    let s = format!(r#"<svg {} viewBox="{} {} {} {}" width="{}" height="{}">{}</svg>"#, NS, v[0], v[1], v[2], v[3], v[2], v[3], inner);
    let opt = usvg::Options { font_family: "Pretendard".into(), ..Default::default() };
    // 그림은 글 안에 든 것(data:)만 — 파일 길은 열지 않음
    let rs = usvg::Resolvers { image_href: usvg::ImageHrefResolver { resolve_data: usvg::ImageHrefResolver::default_data_resolver(), resolve_string: Box::new(|_, _, _| None) }, font: font::resolver() };
    let doc = roxmltree::Document::parse(&s).map_err(|e| e.to_string())?;
    usvg::Tree::from_xmltree(&doc, &opt, &rs).map_err(|e| format!("SVG를 그리지 못했습니다: {}", e))
}
/// 그림으로. area = 종이 자리(mm), px = 긴 변
pub fn render(t: &usvg::Tree, v: [f64; 4], area: [f64; 4], px: u32, bg: [f64; 3]) -> R<Pixmap> {
    if area[2] <= 0.0 || area[3] <= 0.0 { return Err("볼 자리의 크기가 0입니다".into()); }
    let k = px.clamp(16, MAX_PX) as f64 / area[2].max(area[3]);
    let mut pm = Pixmap::new((area[2] * k).ceil().max(1.0) as u32, (area[3] * k).ceil().max(1.0) as u32).ok_or("그림 크기가 이상합니다")?;
    pm.fill(resvg::tiny_skia::Color::from_rgba8(bg[0] as u8, bg[1] as u8, bg[2] as u8, 255));
    resvg::render(t, Transform::from_row(k as f32, 0.0, 0.0, k as f32, ((v[0] - area[0]) * k) as f32, ((v[1] - area[1]) * k) as f32), &mut pm.as_mut());
    Ok(pm)
}
/// 두 그림에서 눈에 띄게 다른 점의 비율
pub fn diff(a: &Pixmap, b: &Pixmap) -> f64 { let n = a.data().chunks(4).zip(b.data().chunks(4)).filter(|(x, y)| (0..3).any(|i| x[i].abs_diff(y[i]) > 24)).count(); n as f64 / (a.data().len() / 4) as f64 }

pub fn render_tool(a: &Value) -> R<Out> {
    let v = vb(a)?; let c = clean(text(a, "svg")?, None, false)?;
    let ar = if a["자리"].is_array() { let r = grid::arr(&a["자리"], 4, "자리")?; [r[0], r[1], r[2], r[3]] } else { v };
    let bg = a["바탕"].as_str().map(color::hex).transpose()?.unwrap_or([255.0; 3]);
    let pm = render(&tree(&c.svg, v)?, v, ar, a["px"].as_u64().unwrap_or(1000) as u32, bg)?;
    let png = pm.encode_png().map_err(|e| e.to_string())?;
    Ok(Out { v: json!({"가로px": pm.width(), "세로px": pm.height(), "뺀것": c.dropped}), png: vec![("그림".into(), png)] })
}
pub fn clean_tool(a: &Value) -> R<Value> {
    let v = vb(a)?; let src = text(a, "svg")?;
    let c0 = clean(src, None, false)?;
    let base = render(&tree(&c0.svg, v)?, v, v, 1400, [255.0; 3])?;
    for dg in [2usize, 3, 4] {
        let c = clean(src, Some(dg), false)?;
        let d = diff(&base, &render(&tree(&c.svg, v)?, v, v, 1400, [255.0; 3])?);
        if d < 0.0002 { return Ok(json!({"svg": c.svg, "앞크기": src.len(), "뒤크기": c.svg.len(), "소수자리": dg, "그림차이": d, "뺀것": c.dropped})); }
    }
    Ok(json!({"svg": c0.svg, "앞크기": src.len(), "뒤크기": c0.svg.len(), "뺀것": c0.dropped, "알림": "숫자를 줄이면 그림이 달라져 그대로 두었습니다"}))
}

// ───────── 검사 ─────────
type B = [f64; 4]; // x0 y0 x1 y1
struct Txt { s: String, b: B, pt: f64, bold: bool, fill: Option<[f64; 3]>, at: usize }
struct Ln { segs: Vec<[geom::P; 2]>, w: f64, at: usize }
struct Cover { b: B, at: usize }
#[derive(Default)] struct Found { t: Vec<Txt>, l: Vec<Ln>, c: Vec<Cover>, art: Vec<(B, String, usize)>, n: usize }
fn bx(r: Rect, v: &[f64; 4]) -> B { [r.left() as f64 + v[0], r.top() as f64 + v[1], r.right() as f64 + v[0], r.bottom() as f64 + v[1]] }
fn cut(a: B, b: B) -> B { [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])] }
fn ok(b: B) -> bool { b[2] > b[0] && b[3] > b[1] }
fn gather(g: &usvg::Group, v: &[f64; 4], clip: B, f: &mut Found) {
    for n in g.children() {
        f.n += 1; let at = f.n;
        match n {
            Node::Group(g) => {
                let mut c = clip;
                if let Some(cp) = g.clip_path() { let t = g.abs_transform().pre_concat(cp.transform()); if let Some(r) = cp.root().abs_bounding_box().and_then(|r| r.transform(t)) { c = cut(c, bx(r, v)); } }
                if ok(c) && g.opacity().get() > 0.02 { gather(g, v, c, f); }
            }
            Node::Text(t) => {
                let Some(b) = t.flattened().abs_bounding_box().map(|r| bx(r, v)) else { continue };
                let k = { let m = t.abs_transform(); ((m.sx * m.sy - m.kx * m.ky).abs() as f64).sqrt() };
                let sp: Vec<_> = t.chunks().iter().flat_map(|c| c.spans()).filter(|s| s.is_visible()).collect();
                if sp.is_empty() { continue; }
                let pt = sp.iter().map(|s| s.font_size().get() as f64).fold(f64::MAX, f64::min) * k / PT;
                let fill = sp[0].fill().and_then(|p| match p.paint() { Paint::Color(c) if p.opacity().get() > 0.5 => Some([c.red as f64, c.green as f64, c.blue as f64]), _ => None });
                let s = t.chunks().iter().map(|c| c.text()).collect::<Vec<_>>().join(" ");
                if ok(cut(b, clip)) { f.t.push(Txt { s, b, pt, bold: sp[0].font().weight() >= 600, fill, at }); }
            }
            Node::Path(p) => {
                if !p.is_visible() { continue; }
                let Some(b) = p.abs_stroke_bounding_box().map(|r| bx(r, v)) else { continue };
                if !ok(cut(b, clip)) { continue; }
                f.art.push((b, "도형".into(), at));
                let m = p.abs_transform();
                if let (Some(fl), Some(fb)) = (p.fill(), p.abs_bounding_box()) {
                    // 덮는 것: 불투명한 네모꼴 채움만 (넓이가 상자의 95% 넘음)
                    if fl.opacity().get() > 0.9 && solid(p, m) { f.c.push(Cover { b: cut(bx(fb, v), clip), at }); }
                }
                if let Some(st) = p.stroke().filter(|s| s.opacity().get() > 0.3) {
                    let k = ((m.sx * m.sy - m.kx * m.ky).abs() as f64).sqrt();
                    let segs: Vec<_> = segments(p.data(), m).into_iter().map(|s| s.map(|q| [q[0] + v[0], q[1] + v[1]])).filter(|s| ok(cut([s[0][0].min(s[1][0]) - 1e-6, s[0][1].min(s[1][1]) - 1e-6, s[0][0].max(s[1][0]) + 1e-6, s[0][1].max(s[1][1]) + 1e-6], clip))).collect();
                    f.l.push(Ln { segs, w: st.width().get() as f64 * k, at });
                }
            }
            Node::Image(i) => { let b = bx(i.abs_bounding_box(), v); if ok(cut(b, clip)) { f.art.push((b, "그림".into(), at)); f.c.push(Cover { b: cut(b, clip), at }); } }
        }
    }
}
fn segments(p: &resvg::tiny_skia::Path, m: Transform) -> Vec<[geom::P; 2]> {
    use resvg::tiny_skia::PathSegment as G;
    let mut o = vec![]; let (mut a, mut st) = ([0.0; 2], [0.0; 2]);
    let map = |x: f32, y: f32| { let mut q = [resvg::tiny_skia::Point::from_xy(x, y)]; m.map_points(&mut q); [q[0].x as f64, q[0].y as f64] };
    let curve = |a: &mut geom::P, c: [geom::P; 3], o: &mut Vec<[geom::P; 2]>| { let z = *a; for i in 1..=10 { let t = i as f64 / 10.0; let u = 1.0 - t; let q = [0, 1].map(|j| u * u * u * z[j] + 3.0 * u * u * t * c[0][j] + 3.0 * u * t * t * c[1][j] + t * t * t * c[2][j]); o.push([*a, q]); *a = q; } };
    for s in p.segments() { match s {
        G::MoveTo(q) => { a = map(q.x, q.y); st = a; }
        G::LineTo(q) => { let b = map(q.x, q.y); o.push([a, b]); a = b; }
        G::QuadTo(c, q) => { let (c, q) = (map(c.x, c.y), map(q.x, q.y)); let k = |p: geom::P| [0, 1].map(|j| p[j] + (c[j] - p[j]) * 2.0 / 3.0); let (x, y) = (k(a), k(q)); curve(&mut a, [x, y, q], &mut o); }
        G::CubicTo(c, d, q) => { let c = [map(c.x, c.y), map(d.x, d.y), map(q.x, q.y)]; curve(&mut a, c, &mut o); }
        G::Close => { if a != st { o.push([a, st]); } a = st; }
    } }
    o
}
fn solid(p: &usvg::Path, m: Transform) -> bool {
    let s = segments(p.data(), m); if s.len() < 3 { return false; }
    let ar: f64 = s.iter().map(|[a, b]| a[0] * b[1] - b[0] * a[1]).sum::<f64>().abs() / 2.0;
    p.abs_bounding_box().map(|r| ar > 0.95 * r.width() as f64 * r.height() as f64).unwrap_or(false)
}
/// 선분이 상자 안을 지나가는 길이
fn inside(s: &[geom::P; 2], b: B) -> f64 {
    let (d, mut t0, mut t1) = ([s[1][0] - s[0][0], s[1][1] - s[0][1]], 0.0f64, 1.0f64);
    for j in 0..2 {
        if d[j].abs() < 1e-9 { if s[0][j] < b[j] || s[0][j] > b[j + 2] { return 0.0; } continue; }
        let (p, q) = ((b[j] - s[0][j]) / d[j], (b[j + 2] - s[0][j]) / d[j]);
        t0 = t0.max(p.min(q)); t1 = t1.min(p.max(q));
    }
    if t1 > t0 { (t1 - t0) * d[0].hypot(d[1]) } else { 0.0 }
}
fn rb(b: B) -> Value { json!([r3(b[0]), r3(b[1]), r3(b[2] - b[0]), r3(b[3] - b[1])]) }
fn head(s: &str) -> String { let t: String = s.trim().chars().take(24).collect(); if s.trim().chars().count() > 24 { t + "…" } else { t } }

pub fn check(a: &Value) -> R<Out> {
    let v = vb(a)?; let c = clean(text(a, "svg")?, None, false)?;
    let t = tree(&c.svg, v)?;
    let mut f = Found::default();
    gather(t.root(), &v, [-1e9, -1e9, 1e9, 1e9], &mut f);
    let mut p: Vec<Value> = c.dropped.iter().map(|d| json!({"종류": "빠짐", "말": format!("화면에서 빠집니다 — {}", d)})).collect();
    let min = a["최소pt"].as_f64().unwrap_or(5.0);
    let page = [v[0], v[1], v[0] + v[2], v[1] + v[3]];
    let out = |b: B| [page[0] - b[0], page[1] - b[1], b[2] - page[2], b[3] - page[3]].into_iter().fold(0.0, f64::max);
    for x in &f.t {
        let o = out(x.b); if o > 0.05 { p.push(json!({"종류": "글잘림", "글": head(&x.s), "자리": rb(x.b), "말": format!("글 「{}」이(가) 칸 밖으로 {:.1}mm 나가 잘립니다", head(&x.s), o)})); }
        if x.pt < min - 0.005 { p.push(json!({"종류": "작은글자", "글": head(&x.s), "자리": rb(x.b), "말": format!("글 「{}」이(가) {:.1}pt라 읽기 어렵습니다 ({}pt 이상)", head(&x.s), x.pt, min)})); }
    }
    let n = f.art.iter().filter(|x| !ok(cut(x.0, page))).count();
    if n > 0 { p.push(json!({"종류": "안보임", "말": format!("칸 밖에 있어 안 보이는 도형이 {}개 있습니다", n)})); }
    // 두 가지 사이를 덮는 불투명한 것이 있으면 겹침이 아님
    let hidden = |lo: usize, hi: usize, b: B| f.c.iter().any(|c| c.at > lo && c.at < hi && c.b[0] <= b[0] + 0.05 && c.b[1] <= b[1] + 0.05 && c.b[2] >= b[2] - 0.05 && c.b[3] >= b[3] - 0.05);
    for i in 0..f.t.len() { for j in i + 1..f.t.len() {
        let (x, y) = (&f.t[i], &f.t[j]); let k = cut(x.b, y.b);
        // 글자 높이의 12% 넘게 물리면
        let e = 0.12 * x.pt.min(y.pt) * PT;
        if k[2] - k[0] > e && k[3] - k[1] > e && !hidden(x.at, y.at, k) { p.push(json!({"종류": "글겹침", "글": head(&x.s), "글2": head(&y.s), "자리": rb(k), "말": format!("글 「{}」와 「{}」이(가) 겹칩니다 ({:.1}×{:.1}mm)", head(&x.s), head(&y.s), k[2] - k[0], k[3] - k[1])})); }
    } }
    for x in &f.t {
        // 테두리에 살짝 닿는 것은 빼려고 글 상자를 조금 줄임
        let e = 0.1 * x.pt * PT; let b = [x.b[0] + e, x.b[1] + e, x.b[2] - e, x.b[3] - e]; if !ok(b) { continue; }
        let mut n = 0;
        for l in &f.l { if l.w > 0.0 && l.segs.iter().map(|s| inside(s, b)).sum::<f64>() > 0.3 * (b[3] - b[1]) && !(l.at < x.at && hidden(l.at, x.at, x.b)) { n += 1; } }
        if n > 0 { p.push(json!({"종류": "선이글을지남", "글": head(&x.s), "자리": rb(x.b), "선수": n, "말": format!("글 「{}」 위로 선 {}개가 지나갑니다", head(&x.s), n)})); }
    }
    // 바탕색: 글을 뺀 그림에서 글 자리의 평균
    let known = a["바탕"].as_str().map(color::hex).transpose()?;
    if f.t.iter().any(|x| x.fill.is_some()) {
        let bt = tree(&clean(text(a, "svg")?, None, true)?.svg, v)?;
        let (bare, bare2) = (render(&bt, v, v, 1200, known.unwrap_or([255.0; 3]))?, render(&bt, v, v, 1200, if known.is_some() { known.unwrap() } else { [0.0; 3] })?);
        let k = bare.width() as f64 / v[2];
        for x in &f.t { if let Some(fg) = x.fill {
            let r = cut(x.b, page); if !ok(r) { continue; }
            let (x0, y0) = (((r[0] - v[0]) * k) as u32, ((r[1] - v[1]) * k) as u32);
            let (x1, y1) = ((((r[2] - v[0]) * k).ceil() as u32).clamp(x0 + 1, bare.width().max(x0 + 1)), (((r[3] - v[1]) * k).ceil() as u32).clamp(y0 + 1, bare.height().max(y0 + 1)));
            let (mut s, mut n, mut thru) = ([0.0; 3], 0.0, 0.0);
            for yy in y0..y1 { for xx in x0..x1 { if let (Some(q), Some(z)) = (bare.pixel(xx, yy), bare2.pixel(xx, yy)) { thru += (q.green() as f64 - z.green() as f64) / 255.0; s[0] += q.red() as f64; s[1] += q.green() as f64; s[2] += q.blue() as f64; n += 1.0; } } }
            if n == 0.0 { continue; }
            // 도형 안에 바탕이 없고(뒤 칸 · 칸 바탕이 비침) 글이 밝으면 여기서는 알 수 없음
            if known.is_none() && thru / n > 0.5 && color::lum(fg) > 0.4 { p.push(json!({"종류": "바탕모름", "글": head(&x.s), "자리": rb(x.b), "말": format!("밝은 글 「{}」 뒤에 바탕이 없습니다 — 뒤 칸 색을 「바탕」으로 주거나 그림으로 확인하세요", head(&x.s))})); continue; }
            let bg = s.map(|q| q / n); let (rt, nd) = (color::ratio(fg, bg), color::need(x.pt, x.bold));
            // 종이에 찍는 일이라 큰 글 기준(3)보다 낮을 때만 문제로, 4.5 아래는 참고로
            if rt < nd { p.push(json!({"종류": if rt < 3.0 { "색대비" } else { "색대비참고" }, "글": head(&x.s), "자리": rb(x.b), "대비": (rt * 100.0).floor() / 100.0, "권하는글색": color::to_hex(color::fix(fg, bg, nd)), "말": format!("글 「{}」 색이 바탕과 비슷합니다 (대비 {:.1}, 권장 {})", head(&x.s), rt, nd)})); }
        } }
    }
    let mut png = vec![];
    let px = a["px"].as_u64().unwrap_or(1000) as u32;
    if a["그림"].as_bool() != Some(false) { png.push(("그림".to_string(), render(&t, v, v, px, [255.0; 3])?.encode_png().map_err(|e| e.to_string())?)); }
    let cnt = p.len(); let more = cnt.saturating_sub(60); p.truncate(60);
    let mut o = json!({"문제수": cnt, "문제": p, "글수": f.t.len(), "도형수": f.art.len(), "크기": c.svg.len()});
    if more > 0 { o["더있음"] = json!(more); }
    if cnt == 0 { o["말"] = json!("문제를 찾지 못했습니다"); }
    Ok(Out { v: o, png })
}
