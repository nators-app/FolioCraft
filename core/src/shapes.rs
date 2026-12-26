//! 도형(SVG) 공용 — 받은 SVG 거르기 · 가져오기/내보내기 · 화살촉 · 해치 · 그라데이션 · 다각형/별/호
//! 화면(WASM) · 명령줄 · AI 도구가 같이 씀. 바깥 의존 없음.
//! 거르기 규칙(TAGS · attr_keep)은 여기 한 곳 — 화면에 그리는 v2614::clean, AI 계산 도구 calc/src/svg.rs도 이것을 씀

/// 남기는 태그 (소문자로 견줌) — 나머지는 안의 내용까지 뺌
pub const TAGS: [&str; 24] = ["svg", "g", "path", "rect", "circle", "ellipse", "line", "polyline", "polygon", "text", "tspan", "defs", "marker", "clippath", "lineargradient", "radialgradient", "stop", "pattern", "mask", "symbol", "use", "image", "title", "desc"];
pub const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_DEPTH: usize = 200;
const MAX_NODES: usize = 100_000;

pub(crate) struct Node { pub name: String, pub attrs: Vec<(String, String)>, pub kids: Vec<Kid> }
pub(crate) enum Kid { El(Node), Text(String) }

fn bad() -> String { "SVG 파일을 읽지 못했습니다 (형식이 깨졌습니다)".to_string() }

/// &amp; · &#106; 같은 글자 표를 풂. 모르는 이름이면 거절
fn decode(s: &str) -> Result<String, String> {
    let mut o = String::with_capacity(s.len());
    let mut rest = s;
    while let Some((head, tail)) = rest.split_once('&') {
        o.push_str(head);
        let (ent, after) = tail.split_once(';').ok_or_else(bad)?;
        let c = match ent {
            "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'',
            _ => {
                let n = ent.strip_prefix('#').ok_or_else(bad)?;
                let v = match n.strip_prefix('x').or_else(|| n.strip_prefix('X')) { Some(h) => u32::from_str_radix(h, 16), None => n.parse::<u32>() };
                char::from_u32(v.map_err(|_| bad())?).filter(|c| *c != '\0').ok_or_else(bad)?
            }
        };
        o.push(c);
        rest = after;
    }
    o.push_str(rest);
    Ok(o)
}
fn esc(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }
fn name_ok(n: &str) -> bool { !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.')) && n.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') }

pub(crate) fn parse(src: &str) -> Result<Node, String> {
    if src.len() > MAX_BYTES { return Err("4MB보다 큰 SVG는 받지 않습니다".to_string()); }
    parse_any(src)
}
fn parse_any(src: &str) -> Result<Node, String> {
    let mut s = src.trim_start_matches('\u{feff}');
    let mut stack: Vec<Node> = vec![];
    let mut root: Option<Node> = None;
    let mut count = 0usize;
    fn close(stack: &mut Vec<Node>, root: &mut Option<Node>, n: Node) -> Result<(), String> {
        match stack.last_mut() { Some(p) => p.kids.push(Kid::El(n)), None => { if root.is_some() { return Err(bad()); } *root = Some(n); } }
        Ok(())
    }
    while !s.is_empty() {
        let Some(lt) = s.find('<') else { if !s.trim().is_empty() { return Err(bad()); } break };
        let (text, tail) = s.split_at(lt);
        if !text.is_empty() {
            match stack.last_mut() { Some(p) => p.kids.push(Kid::Text(decode(text)?)), None => if !text.trim().is_empty() { return Err(bad()); } }
        }
        if let Some(r) = tail.strip_prefix("<!--") { s = r.split_once("-->").ok_or_else(bad)?.1; continue; }
        if let Some(r) = tail.strip_prefix("<![CDATA[") {
            let (body, after) = r.split_once("]]>").ok_or_else(bad)?;
            if let Some(p) = stack.last_mut() { p.kids.push(Kid::Text(body.to_string())); }
            s = after; continue;
        }
        if let Some(r) = tail.strip_prefix("<?") { s = r.split_once("?>").ok_or_else(bad)?.1; continue; }
        if let Some(r) = tail.strip_prefix("<!") {
            let (body, after) = r.split_once('>').ok_or_else(bad)?;
            if !body.starts_with("DOCTYPE") || body.contains('[') { return Err("이름을 따로 정의한 SVG는 받지 않습니다".to_string()); }
            s = after; continue;
        }
        if let Some(r) = tail.strip_prefix("</") {
            let (name, after) = r.split_once('>').ok_or_else(bad)?;
            let n = stack.pop().ok_or_else(bad)?;
            if n.name != name.trim() { return Err(bad()); }
            close(&mut stack, &mut root, n)?;
            s = after; continue;
        }
        let r = tail.get(1..).ok_or_else(bad)?;
        let end = r.find(|c: char| c.is_whitespace() || c == '/' || c == '>').ok_or_else(bad)?;
        let (name, mut r) = r.split_at(end);
        if !name_ok(name) { return Err(bad()); }
        let mut node = Node { name: name.to_string(), attrs: vec![], kids: vec![] };
        let selfclose = loop {
            r = r.trim_start();
            if let Some(a) = r.strip_prefix("/>") { r = a; break true; }
            if let Some(a) = r.strip_prefix('>') { r = a; break false; }
            let eq = r.find('=').ok_or_else(bad)?;
            let (an, v) = r.split_at(eq);
            let an = an.trim();
            if !name_ok(an) { return Err(bad()); }
            let v = v.get(1..).ok_or_else(bad)?.trim_start();
            let q = v.chars().next().filter(|c| *c == '"' || *c == '\'').ok_or_else(bad)?;
            let (val, after) = v.get(1..).ok_or_else(bad)?.split_once(q).ok_or_else(bad)?;
            if val.contains('<') || node.attrs.iter().any(|(n, _)| n == an) { return Err(bad()); }
            node.attrs.push((an.to_string(), decode(val)?));
            r = after;
        };
        count += 1;
        if count > MAX_NODES || stack.len() >= MAX_DEPTH { return Err("너무 복잡한 SVG라 받지 않습니다".to_string()); }
        if selfclose { close(&mut stack, &mut root, node)?; } else { stack.push(node); }
        s = r;
    }
    if !stack.is_empty() { return Err(bad()); }
    let root = root.ok_or_else(bad)?;
    if !root.name.eq_ignore_ascii_case("svg") { return Err("SVG 파일이 아닙니다".to_string()); }
    Ok(root)
}

// ───── 거르기: 허락한 것만 남김 (막을 것을 하나씩 적으면 새 꼴이 빠져나감) ─────
/// 칸 도형에 남기는 속성. 그 밖의 것(on… · class · data-k …)은 버림
const ATTRS: [&str; 127] = [
    "id", "x", "y", "x1", "y1", "x2", "y2", "cx", "cy", "r", "rx", "ry", "fx", "fy", "fr", "dx", "dy", "width", "height", "d", "points", "pathlength", "transform", "transform-origin",
    "viewbox", "preserveaspectratio", "version", "href", "xlink:href", "xml:space", "style", "clippathunits", "gradientunits", "gradienttransform", "spreadmethod", "offset",
    "maskunits", "maskcontentunits", "patternunits", "patterncontentunits", "patterntransform", "markerwidth", "markerheight", "markerunits", "refx", "refy", "orient",
    "textlength", "lengthadjust", "rotate", "startoffset", "method", "spacing", "side",
    "fill", "fill-opacity", "fill-rule", "stroke", "stroke-width", "stroke-opacity", "stroke-linecap", "stroke-linejoin", "stroke-miterlimit", "stroke-dasharray", "stroke-dashoffset",
    "stop-color", "stop-opacity", "opacity", "color", "display", "visibility", "overflow", "clip-path", "clip-rule", "mask", "mask-type", "filter", "marker", "marker-start", "marker-mid", "marker-end",
    "paint-order", "vector-effect", "shape-rendering", "text-rendering", "image-rendering", "color-rendering", "color-interpolation", "mix-blend-mode", "isolation",
    "font", "font-family", "font-size", "font-size-adjust", "font-style", "font-weight", "font-stretch", "font-variant", "font-kerning", "font-feature-settings", "font-variation-settings",
    "text-anchor", "text-decoration", "text-transform", "letter-spacing", "word-spacing", "line-height", "white-space", "writing-mode", "text-orientation", "direction", "unicode-bidi",
    "dominant-baseline", "alignment-baseline", "baseline-shift", "glyph-orientation-vertical", "glyph-orientation-horizontal",
    // 저희가 적는 것: 레이어 이름 · 잠금, 돌린 각 · 크기, 무늬 · 그라데이션 값
    "data-name", "data-lock", "data-rot", "data-sc", "data-pas", "data-kind", "data-c", "data-bg", "data-gap", "data-ang",
];
/// 화살표 · 치수 묶음과 번호 글에 저희가 붙이는 이름
const CLASSES: [&str; 2] = ["pasg", "shno"];
/// 그림으로만 쓰는 svg에 더 남기는 태그 · 속성 (필터)
const PIC_TAGS: [&str; 30] = ["style", "filter", "switch", "view", "feblend", "fecolormatrix", "fecomponenttransfer", "fecomposite", "feconvolvematrix", "fediffuselighting", "fedisplacementmap", "fedistantlight", "fedropshadow", "feflood", "fefunca", "fefuncb", "fefuncg", "fefuncr", "fegaussianblur", "feimage", "femerge", "femergenode", "femorphology", "feoffset", "fepointlight", "fespecularlighting", "fespotlight", "fetile", "feturbulence", "color-profile"];
const PIC_ATTRS: [&str; 47] = ["class", "type", "media", "in", "in2", "result", "mode", "values", "operator", "k1", "k2", "k3", "k4", "order", "kernelmatrix", "divisor", "bias", "targetx", "targety", "edgemode", "preservealpha", "kernelunitlength", "surfacescale", "diffuseconstant", "specularconstant", "specularexponent", "limitingconeangle", "azimuth", "elevation", "z", "pointsatx", "pointsaty", "pointsatz", "scale", "xchannelselector", "ychannelselector", "stddeviation", "tablevalues", "slope", "intercept", "amplitude", "exponent", "radius", "basefrequency", "numoctaves", "seed", "stitchtiles"];
const PIC_LOOK: [&str; 7] = ["filterunits", "primitiveunits", "flood-color", "flood-opacity", "lighting-color", "color-interpolation-filters", "enable-background"];
/// 값에 써도 되는 함수. 주소를 받는 것은 url( 하나뿐이고 그것도 #안쪽만
const FUNCS: [&str; 63] = ["url", "rgb", "rgba", "hsl", "hsla", "hwb", "lab", "lch", "oklab", "oklch", "color", "color-mix", "calc", "min", "max", "clamp", "var", "matrix", "matrix3d", "translate", "translatex", "translatey", "translatez", "translate3d", "scale", "scalex", "scaley", "scalez", "scale3d", "rotate", "rotatex", "rotatey", "rotatez", "rotate3d", "skew", "skewx", "skewy", "perspective", "blur", "brightness", "contrast", "drop-shadow", "grayscale", "hue-rotate", "invert", "opacity", "saturate", "sepia", "linear-gradient", "radial-gradient", "conic-gradient", "inset", "circle", "ellipse", "polygon", "path", "not", "is", "where", "nth-child", "nth-of-type", "nth-last-child", "nth-last-of-type"];

/// url("#g") · url( '#g' ) → url(#g). 따옴표가 든 안쪽 주소도 같은 뜻이라 꼴을 하나로 맞춤
pub fn bare_url(v: &str) -> String {
    let low = v.to_ascii_lowercase();
    let (mut o, mut at) = (String::with_capacity(v.len()), 0);
    while let Some(i) = low[at..].find("url(").map(|i| at + i) {
        o.push_str(&v[at..i]); at = i + 4;
        let inside = v[at..].split_once(')').map(|(a, _)| a);
        let t = inside.unwrap_or("").trim();
        let t = ['"', '\''].iter().find_map(|q| t.strip_prefix(*q).and_then(|t| t.strip_suffix(*q))).unwrap_or(t).trim();
        match inside {
            Some(a) if t.len() > 1 && t.starts_with('#') && !t.contains(|c: char| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | '(' | '\\')) => { o.push_str("url("); o.push_str(t); at += a.len(); }
            _ => o.push_str(&v[at - 4..at]),
        }
    }
    o.push_str(&v[at..]);
    o
}
/// 값이 괜찮은지 — 스크립트 · 바깥 주소. 받는 글은 bare_url을 거친 것
fn value_ok(name: &str, v: &str) -> bool {
    if name == "d" || name == "data-name" { return true; }
    let l: String = v.chars().filter(|c| !c.is_whitespace() && !c.is_control()).collect::<String>().to_lowercase();
    if name == "href" || name == "xlink:href" { return v.starts_with('#') || (l.starts_with("data:image/") && !l.starts_with("data:image/svg")); }
    if l.contains("javascript:") || l.contains("@import") { return false; }
    // CSS 는 \75rl( 처럼 글자를 숨겨 적을 수 있음
    if l.contains('\\') { return false; }
    if l.match_indices("url(").any(|(i, _)| !l[i + 4..].starts_with('#')) { return false; }
    // image-set("http://…") 처럼 url( 없이 주소를 받는 함수도 있으므로 아는 함수만
    let w = v.to_lowercase();
    w.match_indices('(').all(|(i, _)| { let h = &w[..i]; let f = &h[h.rfind(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_')).map(|j| j + h[j..].chars().next().map_or(1, char::len_utf8)).unwrap_or(0)..]; f.is_empty() || name == "font-family" || FUNCS.contains(&f) })
}
/// style 글에서 괜찮은 선언만. 하나가 나쁘다고 나머지까지 버리지 않음
fn decls(v: &str, pic: bool) -> String {
    let v = bare_url(v);
    v.split(';').map(str::trim).filter(|d| match d.split_once(':') {
        Some((p, x)) => { let p = p.trim().to_ascii_lowercase(); !x.trim().is_empty() && (pic || p.starts_with("--") || (ATTRS.contains(&p.as_str()) && !p.starts_with("data-") && p != "style" && !p.contains(':'))) && value_ok(if p == "font-family" { "font-family" } else { "style" }, d) }
        None => false,
    }).collect::<Vec<_>>().join(";")
}
/// 속성 하나를 거름 → 남길 값 (없으면 버림). 이름에 앞가지까지: xlink:href
pub fn attr_keep(n: &str, v: &str) -> Option<String> { keep(n, v, false) }
fn keep(n: &str, v: &str, pic: bool) -> Option<String> {
    let l = n.to_ascii_lowercase();
    let l = l.as_str();
    if l == "class" && !pic { let t: Vec<&str> = v.split_whitespace().filter(|c| CLASSES.contains(c)).collect(); return (!t.is_empty()).then(|| t.join(" ")); }
    if !(ATTRS.contains(&l) || pic && (PIC_ATTRS.contains(&l) || PIC_LOOK.contains(&l))) { return None; }
    if l == "style" { return Some(decls(v, pic)).filter(|t| !t.is_empty()); }
    let v = bare_url(v);
    value_ok(l, &v).then_some(v)
}

// ───── <style> 의 .이름 · 태그 규칙을 요소에 옮겨 적음 (그림 도구가 이렇게 내보냄) ─────
type Rule = (String, String);
fn css_rules(n: &Node, out: &mut Vec<Rule>) {
    if n.name.eq_ignore_ascii_case("style") {
        let mut css: String = n.kids.iter().filter_map(|k| match k { Kid::Text(t) => Some(t.as_str()), _ => None }).collect();
        while let Some((a, rest)) = css.split_once("/*") { css = format!("{}{}", a, rest.split_once("*/").map(|x| x.1).unwrap_or("")); }
        for block in css.split('}') {
            let Some((sel, decl)) = block.split_once('{') else { continue };
            if sel.trim_start().starts_with('@') { continue; }
            for s in sel.split(',') {
                for d in decl.split(';') { if let Some((p, v)) = d.split_once(':') { let d = decls(&format!("{}:{}", p.trim(), v.trim()), false); if !d.is_empty() { out.push((s.trim().to_string(), d)); } } }
            }
        }
        return;
    }
    for k in &n.kids { if let Kid::El(c) = k { css_rules(c, out); } }
}
fn style_of(n: &Node, rules: &[Rule]) -> String {
    let class = n.attrs.iter().find(|a| a.0 == "class").map(|a| a.1.as_str()).unwrap_or("");
    let mut o: Vec<String> = vec![];
    for r in rules { if r.0 == n.name { o.push(r.1.clone()); } }
    for r in rules { if r.0.strip_prefix('.').map(|c| class.split_whitespace().any(|x| x == c)).unwrap_or(false) { o.push(r.1.clone()); } }
    o.join(";")
}

fn write(n: &Node, rules: &[Rule], o: &mut String) {
    if !TAGS.contains(&n.name.to_ascii_lowercase().as_str()) { return; }
    o.push('<'); o.push_str(&n.name);
    let css = style_of(n, rules);
    let mut styled = false;
    for (a, v) in &n.attrs {
        if a == "style" {
            let own = decls(v, false);
            let all = if css.is_empty() { own } else { format!("{};{}", css, own) };
            let all = all.trim_end_matches(';');
            if !all.is_empty() { o.push_str(&format!(" style=\"{}\"", esc(all))); }
            styled = true;
            continue;
        }
        if let Some(v) = attr_keep(a, v) { o.push_str(&format!(" {}=\"{}\"", a, esc(&v))); }
    }
    if !styled && !css.is_empty() { o.push_str(&format!(" style=\"{}\"", esc(&css))); }
    if n.kids.is_empty() { o.push_str("/>"); return; }
    o.push('>');
    for k in &n.kids {
        match k { Kid::El(c) => write(c, rules, o), Kid::Text(t) => o.push_str(&esc(t)) }
    }
    o.push_str("</"); o.push_str(&n.name); o.push('>');
}

const NS: &str = r#" xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink""#;

fn inner(root: &Node, rules: &[Rule]) -> String {
    let mut o = String::new();
    for k in &root.kids { match k { Kid::El(c) => write(c, rules, &mut o), Kid::Text(t) => if !t.trim().is_empty() { o.push_str(&esc(t)) } } }
    o
}

/// 받은 SVG 한 벌을 걸러 냄 → 깨끗한 <svg …>…</svg>
pub fn clean_svg(src: &str) -> Result<String, String> {
    let root = parse(src)?;
    let mut rules = vec![]; css_rules(&root, &mut rules);
    let mut o = format!("<svg{}", NS);
    for (a, v) in &root.attrs { if let Some(v) = attr_keep(a, v) { o.push_str(&format!(" {}=\"{}\"", a, esc(&v))); } }
    o.push('>'); o.push_str(&inner(&root, &rules)); o.push_str("</svg>");
    Ok(o)
}

/// "210mm" · "300" · "12pt" → 화면 단위(px)
fn len(v: &str) -> Option<f64> {
    let v = v.trim();
    let cut = v.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(v.len());
    let (n, u) = v.split_at(cut);
    let k = match u.trim() { "" | "px" => 1.0, "mm" => 96.0 / 25.4, "cm" => 960.0 / 25.4, "in" => 96.0, "pt" => 96.0 / 72.0, "pc" => 16.0, _ => return None };
    n.parse::<f64>().ok().map(|n| n * k).filter(|n| *n > 0.0 && n.is_finite())
}
const CARRY: [&str; 16] = ["fill", "fill-opacity", "fill-rule", "stroke", "stroke-width", "stroke-opacity", "stroke-linecap", "stroke-linejoin", "stroke-dasharray", "style", "opacity", "color", "font-family", "font-size", "font-weight", "transform"];

/// 바깥 SVG → 도형 칸에 넣을 (vb, 안쪽 svg)
pub fn import_svg(src: &str) -> Result<([f64; 4], String), String> {
    let root = parse(src)?;
    let mut rules = vec![]; css_rules(&root, &mut rules);
    let get = |n: &str| root.attrs.iter().find(|a| a.0 == n).map(|a| a.1.as_str());
    let vb: Vec<f64> = get("viewBox").map(|v| v.split(|c: char| c == ',' || c.is_whitespace()).filter(|x| !x.is_empty()).filter_map(|x| x.parse().ok()).collect()).unwrap_or_default();
    let vb = match vb.as_slice() {
        [x, y, w, h] if *w > 0.0 && *h > 0.0 && [x, y, w, h].iter().all(|v| v.is_finite()) => [*x, *y, *w, *h],
        _ => match (get("width").and_then(len), get("height").and_then(len)) { (Some(w), Some(h)) => [0.0, 0.0, w, h], _ => return Err("크기를 알 수 없는 SVG입니다".to_string()) },
    };
    let mut body = inner(&root, &rules);
    if body.is_empty() { return Err("SVG 안에 가져올 도형이 없습니다".to_string()); }
    let mut carry: String = root.attrs.iter().filter(|(a, _)| a != "style" && CARRY.contains(&a.as_str())).filter_map(|(a, v)| attr_keep(a, v).map(|v| format!(" {}=\"{}\"", a, esc(&v)))).collect();
    let css = [style_of(&root, &rules), get("style").map(|v| decls(v, false)).unwrap_or_default()].iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(";");
    if !css.is_empty() { carry += &format!(" style=\"{}\"", esc(&css)); }
    if !carry.is_empty() { body = format!("<g{}>{}</g>", carry, body); }
    Ok((vb, body))
}

/// 도형 칸의 (vb, 안쪽 svg) → 따로 열 수 있는 SVG 파일. mm = 종이에서의 칸 크기
pub fn export_svg(vb: [f64; 4], par: &str, body: &str, mm: [f64; 2]) -> String {
    let par: String = par.chars().filter(|c| c.is_ascii_alphabetic() || *c == ' ').collect();
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg{} width=\"{}mm\" height=\"{}mm\" viewBox=\"{} {} {} {}\" preserveAspectRatio=\"{}\">{}</svg>\n", NS, num(mm[0]), num(mm[1]), num(vb[0]), num(vb[1]), num(vb[2]), num(vb[3]), par, body)
}

// ───── 스마트 오브젝트 (v2.6.29): 칸 하나 = 보통 .svg 하나 ─────
/// 그림을 파일 안에 담으므로 도형보다 크게 받음
pub const SMART_MAX: usize = 60 * 1024 * 1024;
const SMART_META: &str = "foliocraft-smart";
const SMART_PIC: &str = "foliocraft-picture";
const SMART_SHAPE: &str = "foliocraft-shape";
pub const SMART_KIND: &str = "FolioCraft 스마트 오브젝트";

/// 칸의 그림: data URL · 돌리기 전 크기(mm) · 가운데 자리(mm) · 시계 방향 90도 몇 번
pub struct SmartPic { pub data: String, pub size: [f64; 2], pub center: [f64; 2], pub turn: i64 }
/// 칸의 도형: vb · par · 안쪽 svg
pub struct SmartShape { pub vb: [f64; 4], pub par: String, pub body: String }
/// 읽은 것. meta = 우리 JSON 글
pub struct Smart { pub meta: String, pub pic: Option<String>, pub shape: Option<SmartShape> }

/// 칸 하나 → 어디서나 열리는 SVG 글. 그림은 받은 data URL 그대로 담음
pub fn smart_svg(mm: [f64; 2], pic: Option<&SmartPic>, shape: Option<&SmartShape>, flip: (bool, bool), font: &str, meta: &str) -> String {
    // 글씨체를 적어 두지 않은 글도 다른 프로그램에서 같은 글씨로 보이게 바깥에 한 번 적음
    let font: String = font.chars().filter(|c| !c.is_control() && !matches!(c, '<' | '>' | '\\' | ';')).take(300).collect();
    let wrap = |t: String| if font.is_empty() { t } else { t.replacen("<svg", &format!("<svg font-family=\"{}\"", esc(&font)), 1) };
    let head = format!("<metadata id=\"{}\">{}</metadata>", SMART_META, esc(meta));
    if let (None, Some(s), (false, false)) = (pic, shape, flip) { return wrap(export_svg(s.vb, &s.par, &format!("{}{}", head, s.body), mm)); }
    let mut o = head;
    let (sx, sy) = (if flip.0 { -1 } else { 1 }, if flip.1 { -1 } else { 1 });
    if flip != (false, false) { o += &format!("<g transform=\"matrix({} 0 0 {} {} {})\">", sx, sy, if flip.0 { num(mm[0]) } else { "0".into() }, if flip.1 { num(mm[1]) } else { "0".into() }); }
    if let Some(p) = pic {
        let (c, z) = (p.center, p.size);
        let turn = if p.turn.rem_euclid(4) == 0 { String::new() } else { format!(" transform=\"rotate({} {} {})\"", p.turn.rem_euclid(4) * 90, num(c[0]), num(c[1])) };
        o += &format!("<image id=\"{}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" preserveAspectRatio=\"none\"{} xlink:href=\"{}\"/>", SMART_PIC, num(c[0] - z[0] / 2.0), num(c[1] - z[1] / 2.0), num(z[0]), num(z[1]), turn, esc(&p.data));
    }
    if let Some(s) = shape {
        let par: String = s.par.chars().filter(|c| c.is_ascii_alphabetic() || *c == ' ').collect();
        o += &format!("<svg id=\"{}\" x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" viewBox=\"{} {} {} {}\" preserveAspectRatio=\"{}\">{}</svg>", SMART_SHAPE, num(mm[0]), num(mm[1]), num(s.vb[0]), num(s.vb[1]), num(s.vb[2]), num(s.vb[3]), par, s.body);
    }
    if flip != (false, false) { o += "</g>"; }
    wrap(export_svg([0.0, 0.0, mm[0], mm[1]], "xMidYMid meet", &o, mm))
}
fn by_id<'a>(n: &'a Node, id: &str) -> Option<&'a Node> {
    if n.attrs.iter().any(|a| a.0 == "id" && a.1 == id) { return Some(n); }
    n.kids.iter().find_map(|k| match k { Kid::El(c) => by_id(c, id), _ => None })
}
/// 우리가 꺼낸 스마트 오브젝트인지 보고 읽음. 우리 JSON이 없으면 None (보통 그림)
pub fn smart_read(src: &str) -> Result<Option<Smart>, String> {
    if !src.contains(SMART_META) { return Ok(None); }
    if src.len() > SMART_MAX { return Err("60MB보다 큰 스마트 오브젝트는 받지 않습니다".to_string()); }
    let root = parse_any(src)?;
    let Some(m) = by_id(&root, SMART_META).filter(|m| m.name == "metadata") else { return Ok(None) };
    let meta: String = m.kids.iter().filter_map(|k| match k { Kid::Text(t) => Some(t.as_str()), _ => None }).collect();
    let get = |n: &Node, a: &str| n.attrs.iter().find(|x| x.0 == a).map(|x| x.1.clone());
    let pic = by_id(&root, SMART_PIC).filter(|n| n.name == "image").and_then(|n| get(n, "xlink:href").or_else(|| get(n, "href"))).filter(|d| value_ok("href", d) && d.starts_with("data:"));
    let part = by_id(&root, SMART_SHAPE).filter(|n| n.name == "svg");
    // 그림 없이 도형뿐이면 바깥 svg가 그대로 도형임
    let sh = part.or(if pic.is_none() { Some(&root) } else { None });
    let shape = match sh {
        None => None,
        Some(n) => {
            let mut rules = vec![]; css_rules(&root, &mut rules);
            let vb: Vec<f64> = get(n, "viewBox").map(|v| v.split(|c: char| c == ',' || c.is_whitespace()).filter(|x| !x.is_empty()).filter_map(|x| x.parse().ok()).collect()).unwrap_or_default();
            let vb = match vb.as_slice() { [x, y, w, h] if *w > 0.0 && *h > 0.0 && vb.iter().all(|v| v.is_finite()) => [*x, *y, *w, *h], _ => return Err(bad()) };
            let body = inner(n, &rules);
            if body.trim().is_empty() { None } else { Some(SmartShape { vb, par: get(n, "preserveAspectRatio").unwrap_or_else(|| "xMidYMid meet".into()).chars().filter(|c| c.is_ascii_alphabetic() || *c == ' ').take(30).collect(), body }) }
        }
    };
    Ok(Some(Smart { meta, pic, shape }))
}
/// 레이어 짜임: 이름 · 끔 · 잠금 · 안에 든 것 (낱개는 이름을 붙인 것만)
pub fn layers(body: &str) -> serde_json::Value {
    fn go(n: &Node, d: usize, left: &mut usize) -> Vec<serde_json::Value> {
        let mut o = vec![];
        for k in &n.kids {
            let Kid::El(e) = k else { continue };
            let get = |a: &str| e.attrs.iter().find(|x| x.0 == a).map(|x| x.1.as_str());
            if (e.name != "g" && get("data-name").is_none() && get("data-lock").is_none() && get("display") != Some("none")) || e.name == "defs" || *left == 0 || d > 12 { continue; }
            *left -= 1;
            let mut v = serde_json::json!({"이름": get("data-name").unwrap_or(if e.name == "g" { "묶음" } else { "낱개" }), "보임": get("display") != Some("none"), "잠금": get("data-lock") == Some("1")});
            let kids = go(e, d + 1, left);
            if !kids.is_empty() { v["안"] = serde_json::json!(kids); }
            o.push(v);
        }
        o
    }
    parse_any(&format!("<svg>{}</svg>", body)).map(|r| serde_json::json!(go(&r, 0, &mut 400))).unwrap_or(serde_json::json!([]))
}
/// 그림으로 쓸 바깥 SVG: 보이는 모양(필터 · 스타일)은 두고 스크립트 · 이벤트 · 바깥 주소만 뺌
pub fn safe_picture(src: &str) -> Result<String, String> {
    if src.len() > SMART_MAX { return Err("60MB보다 큰 SVG는 받지 않습니다".to_string()); }
    let root = parse_any(src)?;
    fn css(t: &str) -> String {
        let mut t = t.to_string();
        while let Some(i) = t.find("/*") { let e = t[i..].find("*/").map(|e| i + e + 2).unwrap_or(t.len()); t.replace_range(i..e, " "); }
        while let Some(i) = t.to_ascii_lowercase().find("@import") { let e = t[i..].find(';').map(|e| i + e + 1).unwrap_or(t.len()); t.replace_range(i..e, ""); }
        bare_url(&t).split_inclusive('}').filter(|b| value_ok("style", b)).collect()
    }
    fn go(n: &Node, top: bool, o: &mut String) {
        let l = n.name.to_ascii_lowercase();
        // 링크는 껍데기만 벗김
        let bare = l == "a";
        if !bare && !top && !TAGS.contains(&l.as_str()) && !PIC_TAGS.contains(&l.as_str()) { return; }
        if !bare {
            o.push('<'); o.push_str(&n.name);
            if top { o.push_str(NS); }
            for (a, v) in &n.attrs { if let Some(v) = keep(a, v, true) { o.push_str(&format!(" {}=\"{}\"", a, esc(&v))); } }
            o.push('>');
        }
        for k in &n.kids { match k { Kid::El(c) => go(c, false, o), Kid::Text(t) => o.push_str(&esc(&if l == "style" { css(t) } else { t.clone() })) } }
        if !bare { o.push_str("</"); o.push_str(&n.name); o.push('>'); }
    }
    let mut o = String::with_capacity(src.len()); go(&root, true, &mut o);
    Ok(o)
}

// ───── 화살촉 · 무늬 · 그라데이션 (svg 안 defs) ─────
pub fn num(v: f64) -> String { let s = format!("{:.3}", v); let s = s.trim_end_matches('0').trim_end_matches('.'); if s == "-0" || s.is_empty() { "0".into() } else { s.to_string() } }
/// "#rrggbb" 가 아니면 검정 계열
pub fn hex(c: &str) -> String { if c.len() == 7 && c.starts_with('#') && c.chars().skip(1).all(|x| x.is_ascii_hexdigit()) { c.to_ascii_lowercase() } else { "#1b272b".into() } }
fn h6(c: &str) -> String { hex(c).chars().skip(1).collect() }

/// 선 끝 모양: (안쪽 값, 이름)
pub const ENDS: [(&str, &str); 6] = [("", "없음"), ("arrow", "화살"), ("open", "열린 화살"), ("dot", "점"), ("ring", "동그라미"), ("bar", "막대")];
/// 선 끝 표시 → (id, <marker>). 굵기에 비례해 커지고 선 방향을 따름
pub fn marker_def(kind: &str, color: &str) -> Option<(String, String)> {
    let c = hex(color);
    let (refx, body) = match kind {
        "arrow" => (7.5, format!(r#"<path d="M0 0L10 5L0 10Z" fill="{c}" stroke="none"/>"#)),
        "open" => (8.0, format!(r#"<path d="M1 1L9 5L1 9" fill="none" stroke="{c}" stroke-width="2"/>"#)),
        "dot" => (5.0, format!(r#"<circle cx="5" cy="5" r="4" fill="{c}" stroke="none"/>"#)),
        "ring" => (5.0, format!(r##"<circle cx="5" cy="5" r="3.5" fill="#ffffff" stroke="{c}" stroke-width="2"/>"##)),
        "bar" => (5.0, format!(r#"<path d="M5 0L5 10" fill="none" stroke="{c}" stroke-width="2.2"/>"#)),
        _ => return None,
    };
    let id = format!("pm-{}-{}", kind, h6(&c));
    Some((id.clone(), format!(r#"<marker id="{id}" viewBox="0 0 10 10" refX="{}" refY="5" markerWidth="4.5" markerHeight="4.5" markerUnits="strokeWidth" orient="auto-start-reverse" data-kind="{kind}" data-c="{c}">{body}</marker>"#, num(refx))))
}

/// 면 무늬: (안쪽 값, 이름)
pub const HATCHES: [(&str, &str); 6] = [("diag", "빗금"), ("back", "반대 빗금"), ("cross", "격자 빗금"), ("horz", "가로줄"), ("vert", "세로줄"), ("dots", "점무늬")];
/// 해치 → (id, <pattern>). gap · lw 는 도형 안 단위, bg = 바탕색(없으면 비침)
pub fn hatch_def(kind: &str, color: &str, bg: Option<&str>, gap: f64, lw: f64) -> Option<(String, String)> {
    if !HATCHES.iter().any(|h| h.0 == kind) || !gap.is_finite() || !lw.is_finite() || gap <= 0.0 || lw <= 0.0 { return None; }
    let c = hex(color); let bg = bg.map(hex);
    let (g, w, m) = (num(gap), num(lw), num(gap / 2.0));
    let id = format!("ph-{}-{}-{}-{}-{}", kind, h6(&c), bg.as_deref().map(h6).unwrap_or_else(|| "n".into()), g.replace('.', "_"), w.replace('.', "_"));
    let ln = |x1: &str, y1: &str, x2: &str, y2: &str| format!(r#"<line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" stroke="{c}" stroke-width="{w}"/>"#);
    let body = match kind {
        "horz" => ln("0", &m, &g, &m),
        "cross" => ln("0", &m, &g, &m) + &ln(&m, "0", &m, &g),
        "dots" => format!(r#"<circle cx="{m}" cy="{m}" r="{}" fill="{c}"/>"#, num(lw * 1.2)),
        _ => ln(&m, "0", &m, &g),
    };
    let turn = match kind { "diag" => r#" patternTransform="rotate(45)""#, "back" | "cross" => r#" patternTransform="rotate(-45)""#, _ => "" };
    let back = bg.as_ref().map(|b| format!(r#"<rect width="{g}" height="{g}" fill="{b}"/>"#)).unwrap_or_default();
    let xml = format!(r#"<pattern id="{id}" width="{g}" height="{g}" patternUnits="userSpaceOnUse"{turn} data-kind="{kind}" data-c="{c}" data-bg="{}" data-gap="{g}">{back}{body}</pattern>"#, bg.as_deref().unwrap_or(""));
    Some((id, xml))
}

/// 그라데이션 → (id, <linearGradient|radialGradient>). to = None 이면 점점 투명하게
pub fn grad_def(radial: bool, from: &str, to: Option<&str>, angle: f64) -> (String, String) {
    let a = hex(from); let b = to.map(hex);
    let ang = if radial || !angle.is_finite() { 0.0 } else { angle.round().rem_euclid(360.0) };
    let id = format!("pg-{}-{}-{}-{}", if radial { "r" } else { "l" }, h6(&a), b.as_deref().map(h6).unwrap_or_else(|| "n".into()), num(ang));
    let stops = format!(r#"<stop offset="0" stop-color="{a}"/><stop offset="1" stop-color="{}" stop-opacity="{}"/>"#, b.as_deref().unwrap_or(&a), if b.is_some() { "1" } else { "0" });
    let data = format!(r#"data-kind="{}" data-c="{a}" data-bg="{}" data-ang="{}""#, if radial { "radial" } else { "linear" }, b.as_deref().unwrap_or(""), num(ang));
    let xml = if radial { format!(r#"<radialGradient id="{id}" {data}>{stops}</radialGradient>"#) } else {
        let (s, c) = ang.to_radians().sin_cos();
        format!(r#"<linearGradient id="{id}" x1="{}" y1="{}" x2="{}" y2="{}" {data}>{stops}</linearGradient>"#, num(0.5 - c / 2.0), num(0.5 - s / 2.0), num(0.5 + c / 2.0), num(0.5 + s / 2.0))
    };
    (id, xml)
}

// ───── 다각형 · 별 · 호 ─────
fn pt(c: [f64; 2], r: f64, a: f64) -> String { format!("{},{}", num(c[0] + r * a.cos()), num(c[1] + r * a.sin())) }
/// 중심 · 한 꼭짓점 → 정다각형 꼭짓점 (3~60각)
pub fn polygon_pts(c: [f64; 2], p: [f64; 2], n: usize) -> String {
    let n = n.clamp(3, 60); let (r, a) = ((p[0] - c[0]).hypot(p[1] - c[1]), (p[1] - c[1]).atan2(p[0] - c[0]));
    (0..n).map(|i| pt(c, r, a + std::f64::consts::TAU * i as f64 / n as f64)).collect::<Vec<_>>().join(" ")
}
/// 중심 · 뾰족 끝 → 별 (뾰족 수 3~60, ratio = 안쪽 반지름 비)
pub fn star_pts(c: [f64; 2], p: [f64; 2], n: usize, ratio: f64) -> String {
    let n = n.clamp(3, 60); let (r, a) = ((p[0] - c[0]).hypot(p[1] - c[1]), (p[1] - c[1]).atan2(p[0] - c[0]));
    let ratio = if ratio.is_finite() { ratio.clamp(0.05, 0.95) } else { 0.45 };
    (0..n * 2).map(|i| pt(c, if i % 2 == 0 { r } else { r * ratio }, a + std::f64::consts::PI * i as f64 / n as f64)).collect::<Vec<_>>().join(" ")
}
/// 중심 · 시작 · 끝(방향) → 시계 방향 호. pie면 부채꼴
pub fn arc_d(c: [f64; 2], from: [f64; 2], to: [f64; 2], pie: bool) -> String {
    let r = (from[0] - c[0]).hypot(from[1] - c[1]);
    let a0 = (from[1] - c[1]).atan2(from[0] - c[0]);
    let a1 = (to[1] - c[1]).atan2(to[0] - c[0]);
    let mut sweep = (a1 - a0).rem_euclid(std::f64::consts::TAU);
    if sweep < 1e-3 { sweep = std::f64::consts::TAU - 1e-3; }
    let large = if sweep > std::f64::consts::PI { 1 } else { 0 };
    let arc = format!("M{}A{r} {r} 0 {large} 1 {}", pt(c, r, a0), pt(c, r, a0 + sweep), r = num(r));
    if pie { format!("{}L{},{}Z", arc, num(c[0]), num(c[1])) } else { arc }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn outside_svg_is_washed() {
        let s = r##"<?xml version="1.0"?><!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "x.dtd">
<svg xmlns="http://www.w3.org/2000/svg" xmlns:ink="urn:x" viewBox="0 0 10 20" onload="x()">
<script>alert(1)</script><foreignObject><b/></foreignObject><a href="http://x"><rect/></a>
<rect width="5" height="5" onclick="y()" ink:label="a" style="fill:red;background:url(http://x/y.png)" fill="url(#g)"/>
<image href="http://x/y.png"/><image href="data:image/svg+xml;base64,AAAA"/><image href="data:image/png;base64,AAAA"/>
<use href="&#106;avascript:alert(1)"/><rect stroke="url( 'http://x')"/><rect style="fill:\75rl(http://x)"/>
<set attributeName="href" to="javascript:1"/><text>a &lt; b &amp; c</text></svg>"##;
        let c = clean_svg(s).unwrap();
        for w in ["script", "foreignObject", "onload", "onclick", "http://x", "javascript", "svg+xml", "ink:", "<a ", "<set", "75rl"] { assert!(!c.contains(w), "{w}: {c}"); }
        for w in ["style=\"fill:red\"", "url(#g)", "data:image/png", "a &lt; b &amp; c", "viewBox=\"0 0 10 20\""] { assert!(c.contains(w), "{w}: {c}"); }
    }
    #[test]
    fn broken_or_hostile_is_refused() {
        assert!(clean_svg("<!DOCTYPE svg [<!ENTITY a \"b\">]><svg/>").is_err());
        assert!(clean_svg("<svg><g></svg>").is_err());
        assert!(clean_svg("<html/>").is_err());
        assert!(clean_svg("<svg a=\"&nope;\"/>").is_err());
        assert!(clean_svg(&format!("<svg>{}{}</svg>", "<g>".repeat(300), "</g>".repeat(300))).is_err());
        assert!(clean_svg(&format!("<svg><title>{}</title></svg>", "a".repeat(MAX_BYTES))).is_err());
        for s in ["<", "<svg", "<svg a=", "<svg a='", "</", "<!--", "<svg>&"] { assert!(clean_svg(s).is_err(), "{s}"); }
    }
    #[test]
    fn import_keeps_look() {
        let (vb, b) = import_svg(r##"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="20mm" fill="none"><style>.a{stroke:#f00} rect{stroke-width:2}</style><rect class="a" width="3" height="3"/></svg>"##).unwrap();
        assert!((vb[2] - 37.795).abs() < 0.01 && (vb[3] - 75.59).abs() < 0.01);
        assert!(b.starts_with("<g fill=\"none\">") && b.contains("style=\"stroke-width:2;stroke:#f00\"") && !b.contains("<style"), "{b}");
        assert!(import_svg("<svg><rect/></svg>").is_err());
        let out = export_svg([0.0, 0.0, 10.0, 20.0], "none", &b, [10.0, 20.0]);
        assert!(import_svg(&out).unwrap().1.contains("<rect"));
    }
    #[test]
    fn defs_and_shapes() {
        assert!(marker_def("arrow", "#FF0000").unwrap().0 == "pm-arrow-ff0000");
        assert!(marker_def("", "#000000").is_none());
        assert!(hatch_def("diag", "red\" onload=\"", None, 2.5, 0.3).unwrap().1.contains("data-c=\"#1b272b\""));
        assert!(hatch_def("diag", "#000000", None, 0.0, 0.3).is_none());
        assert!(grad_def(false, "#000000", None, 90.0).1.contains("stop-opacity=\"0\""));
        assert_eq!(polygon_pts([0.0, 0.0], [0.0, -1.0], 4), "0,-1 1,0 0,1 -1,0");
        assert_eq!(star_pts([0.0, 0.0], [0.0, -2.0], 5, 0.5).split(' ').count(), 10);
        assert_eq!(arc_d([0.0, 0.0], [1.0, 0.0], [0.0, 1.0], false), "M1,0A1 1 0 0 1 0,1");
        assert!(arc_d([0.0, 0.0], [1.0, 0.0], [0.0, -1.0], true).contains("0 1 1 0,-1L0,0Z"));
    }
    #[test] fn smart_round() {
        let body = r#"<g data-name="주기" data-lock="1"><text x="1" y="2">가 &amp; 나</text></g><path data-name="선" display="none" d="M0 0L5 5"/><g><rect width="2" height="2"/></g>"#;
        let meta = r#"{"형식":"x","이름":"<b> & \"q\""}"#;
        let sh = SmartShape { vb: [0.0, 0.0, 50.0, 40.0], par: "xMidYMid meet".into(), body: body.into() };
        let pic = SmartPic { data: "data:image/png;base64,AAAA".into(), size: [60.0, 40.0], center: [25.0, 20.0], turn: 1 };
        for (p, s, f) in [(None, true, (false, false)), (Some(&pic), true, (false, false)), (Some(&pic), false, (true, false)), (None, true, (false, true))] {
            let t = smart_svg([100.0, 80.0], p, s.then_some(&sh), f, "\"가 체\", sans-serif", meta);
            let r = smart_read(&t).unwrap().unwrap();
            assert_eq!(r.meta, meta);
            assert_eq!(r.pic.is_some(), p.is_some());
            assert_eq!(r.shape.as_ref().map(|x| x.body.as_str()), s.then_some(body), "{}", t);
            if s { assert_eq!(r.shape.unwrap().vb, [0.0, 0.0, 50.0, 40.0]); }
        }
        let l = layers(body);
        assert_eq!(l.as_array().unwrap().len(), 3);
        assert_eq!((l[0]["이름"].as_str(), l[0]["잠금"].as_bool(), l[1]["보임"].as_bool()), (Some("주기"), Some(true), Some(false)));
        assert!(smart_read("<svg><g/></svg>").unwrap().is_none());
    }
    #[test] fn smart_bad() {
        // 우리 표시를 달고 온 나쁜 파일도 같은 규칙으로 거름
        let t = r##"<svg viewBox="0 0 9 9" xmlns:xlink="x"><metadata id="foliocraft-smart">{}</metadata><script>alert(1)</script><g onclick="x()"><rect width="3" height="3" style="fill:url(http://e/x);stroke:red"/></g><image xlink:href="http://e/a.png"/></svg>"##;
        let b = smart_read(t).unwrap().unwrap().shape.unwrap().body;
        assert!(!b.contains("script") && !b.contains("onclick") && !b.contains("http") && b.contains("stroke:red"), "{}", b);
        assert!(smart_read(r#"<svg viewBox="0 0 9 9"><metadata id="foliocraft-smart">{}</metadata><image id="foliocraft-picture" href="http://e/a.png"/></svg>"#).unwrap().unwrap().pic.is_none());
    }
    /// v2.6.29 밖에서 온 svg가 화면을 멈추게 하던 이름표: 칸 이름표(class="blk" data-k)를 흉내 냄
    #[test] fn no_foreign_labels() {
        let t = r##"<svg viewBox="0 0 9 9"><metadata id="foliocraft-smart">{}</metadata><style>.blk{fill:red}</style><g class="pasg blk" data-name="기둥(가)" data-lock="1"><rect class="blk" data-k="3_1" data-act="x" tabindex="0" contenteditable="true" width="3" height="3"/></g></svg>"##;
        let b = smart_read(t).unwrap().unwrap().shape.unwrap().body;
        for bad in ["blk", "data-k", "data-act", "tabindex", "contenteditable"] { assert!(!b.contains(bad), "{} {}", bad, b); }
        for ok in ["class=\"pasg\"", "data-name=\"기둥(가)\"", "data-lock=\"1\"", "style=\"fill:red\""] { assert!(b.contains(ok), "{} {}", ok, b); }
    }
    /// v2.6.29 url( 없이 바깥 주소를 부르는 꼴
    #[test] fn no_address_without_url() {
        for bad in ["background-image:image-set('http://e/a.png' 1x)", "mask-image:-webkit-image-set(\"http://e/a.png\" 1x)", "cursor:image-set('http://e/a.png' 1x),auto", "mask:image-set('http://e/a.png' 1x)", "fill:image('http://e/a.png')", "fill:src('http://e/a.png')",
            "mask:/*'*/image-set('http://e/a.png' 1x)/*'*/", "mask:cross-fade(url('http://e/a.png'),red)", "fill:url('http://e/#g')", "fill:url(\"#g\" , url(http://e/a))", "fill:url( 'http://e/a.png' )", "fill:URL(//e/a.png)", "mask:\\69mage-set('http://e/a.png' 1x)"] {
            let one = clean_svg(&format!("<svg><rect style=\"{};stroke:red\" width=\"3\"/></svg>", bad.replace('"', "&quot;"))).unwrap();
            assert!(!one.contains("//e") && one.contains("stroke:red"), "{} {}", bad, one);
            let pic = safe_picture(&format!("<svg><style>.a{{{}}}.b{{fill:red}}</style><rect class=\"a\" style=\"{};stroke:red\" width=\"3\"/></svg>", bad, bad.replace('"', "&quot;"))).unwrap();
            assert!(!pic.contains("//e") && pic.contains("stroke:red") && pic.contains(".b{fill:red}"), "{} {}", bad, pic);
        }
        for ok in ["fill:rgb(1, 2, 3)", "transform:translate(3px, 4px) rotate(5deg)", "stroke:hsl(20 30% 40%)", "font-family:'가람 (바탕)'", "fill:var(--a)"] { assert_eq!(attr_keep("style", ok).as_deref(), Some(ok)); }
        assert_eq!(attr_keep("transform", "translate (3 4) scale(2)").as_deref(), Some("translate (3 4) scale(2)"));
        assert_eq!(attr_keep("transform", "image-set('http://e')"), None);
    }
    /// v2.6.29 따옴표가 든 안쪽 주소가 지워져 그라데이션 · 자르기가 사라지던 것
    #[test] fn quoted_inner_url() {
        let t = r##"<svg><style>.a{fill:url("#g")}</style><rect class="a" clip-path="url('#c')" style="stroke:url( &quot;#g&quot; ) red;filter:URL(#f)" width="3"/></svg>"##;
        let o = clean_svg(t).unwrap();
        for ok in ["fill:url(#g)", "clip-path=\"url(#c)\"", "stroke:url(#g) red", "filter:url(#f)"] { assert!(o.contains(ok), "{} {}", ok, o); }
        let p = safe_picture(t).unwrap();
        for ok in [".a{fill:url(#g)}", "clip-path=\"url(#c)\"", "stroke:url(#g) red"] { assert!(p.contains(ok), "{} {}", ok, p); }
    }
    #[test] fn picture_filter() {
        let t = r##"<svg width="9" height="9" onload="a()" xmlns:q="z" q:v="1"><style>@import url(http://e/a.css);.a{fill:red}.b{fill:url(http://e)}.c{fill:url(#g)}</style><filter id="f"><feGaussianBlur stdDeviation="2"/></filter><a href="http://e"><rect class="a" filter="url(#f)" width="3" height="3"/></a><script>x</script><foreignObject><p/></foreignObject><q:k/><image href="//e/a.png"/><image href="data:image/png;base64,AA"/></svg>"##;
        let o = safe_picture(t).unwrap();
        for bad in ["http://e", "onload", "script", "foreignObject", "import", "//e", "q:"] { assert!(!o.contains(bad), "{} {}", bad, o); }
        for ok in ["feGaussianBlur", "url(#f)", "url(#g)", "data:image/png", "class=\"a\"", ".a{fill:red}", "xmlns=\"http"] { if ok.starts_with("xmlns") { assert!(o.contains("w3.org/2000/svg")); } else { assert!(o.contains(ok), "{} {}", ok, o); } }
    }
}
