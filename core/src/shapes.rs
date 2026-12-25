//! 도형(SVG) 공용 — 받은 SVG 거르기 · 가져오기/내보내기 · 화살촉 · 해치 · 그라데이션 · 다각형/별/호
//! 화면(WASM) · 명령줄 · AI 도구가 같이 씀. 바깥 의존 없음.
//! 거르기 규칙(TAGS · attr_ok)은 여기 한 곳 — 화면에 그리는 v2614::clean, AI 계산 도구 calc/src/svg.rs도 이것을 씀

/// 남기는 태그 (소문자로 견줌) — 나머지는 안의 내용까지 뺌
pub const TAGS: [&str; 24] = ["svg", "g", "path", "rect", "circle", "ellipse", "line", "polyline", "polygon", "text", "tspan", "defs", "marker", "clippath", "lineargradient", "radialgradient", "stop", "pattern", "mask", "symbol", "use", "image", "title", "desc"];
pub const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_DEPTH: usize = 200;
const MAX_NODES: usize = 100_000;

struct Node { name: String, attrs: Vec<(String, String)>, kids: Vec<Kid> }
enum Kid { El(Node), Text(String) }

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

fn parse(src: &str) -> Result<Node, String> {
    if src.len() > MAX_BYTES { return Err("4MB보다 큰 SVG는 받지 않습니다".to_string()); }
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

/// 속성 값이 괜찮은지 — 스크립트 · 바깥 주소
fn value_ok(name: &str, v: &str) -> bool {
    let l: String = v.chars().filter(|c| !c.is_whitespace() && !c.is_control()).collect::<String>().to_lowercase();
    if l.contains("javascript:") || l.contains("@import") || l.contains("expression(") { return false; }
    if l.match_indices("url(").any(|(i, _)| !l.get(i + 4..).map(|r| r.starts_with('#')).unwrap_or(false)) { return false; }
    // CSS 는 \75rl( 처럼 글자를 숨겨 적을 수 있음
    if l.contains('\\') && name != "d" { return false; }
    if name == "href" || name == "xlink:href" { return v.starts_with('#') || (l.starts_with("data:image/") && !l.starts_with("data:image/svg")); }
    true
}
/// 이 속성을 남겨도 되나 (이름에 앞가지까지: xlink:href)
pub fn attr_ok(n: &str, v: &str) -> bool {
    let l = n.to_ascii_lowercase();
    if l.starts_with("on") || l.starts_with("xmlns") { return false; }
    if l.contains(':') && l != "xlink:href" && l != "xml:space" { return false; }
    value_ok(&l, v)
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
                for d in decl.split(';') { if let Some((p, v)) = d.split_once(':') { let (p, v) = (p.trim(), v.trim()); if name_ok(p) && !v.is_empty() && value_ok("style", v) { out.push((s.trim().to_string(), format!("{}:{}", p, v))); } } }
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
            // 선언 하나가 나쁘다고 나머지까지 버리지 않음
            let own: Vec<&str> = v.split(';').filter(|d| !d.trim().is_empty() && value_ok("style", d)).collect();
            let all = if css.is_empty() { own.join(";") } else { format!("{};{}", css, own.join(";")) };
            let all = all.trim_end_matches(';');
            if !all.is_empty() { o.push_str(&format!(" style=\"{}\"", esc(all))); }
            styled = true;
            continue;
        }
        if attr_ok(a, v) { o.push_str(&format!(" {}=\"{}\"", a, esc(v))); }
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
    for (a, v) in &root.attrs { if attr_ok(a, v) { o.push_str(&format!(" {}=\"{}\"", a, esc(v))); } }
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
    let mut carry: String = root.attrs.iter().filter(|(a, v)| a != "style" && CARRY.contains(&a.as_str()) && attr_ok(a, v)).map(|(a, v)| format!(" {}=\"{}\"", a, esc(v))).collect();
    let css = [style_of(&root, &rules), get("style").map(|v| v.split(';').filter(|d| !d.trim().is_empty() && value_ok("style", d)).collect::<Vec<_>>().join(";")).unwrap_or_default()].iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(";");
    if !css.is_empty() { carry += &format!(" style=\"{}\"", esc(&css)); }
    if !carry.is_empty() { body = format!("<g{}>{}</g>", carry, body); }
    Ok((vb, body))
}

/// 도형 칸의 (vb, 안쪽 svg) → 따로 열 수 있는 SVG 파일. mm = 종이에서의 칸 크기
pub fn export_svg(vb: [f64; 4], par: &str, body: &str, mm: [f64; 2]) -> String {
    let par: String = par.chars().filter(|c| c.is_ascii_alphabetic() || *c == ' ').collect();
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg{} width=\"{}mm\" height=\"{}mm\" viewBox=\"{} {} {} {}\" preserveAspectRatio=\"{}\">{}</svg>\n", NS, num(mm[0]), num(mm[1]), num(vb[0]), num(vb[1]), num(vb[2]), num(vb[3]), par, body)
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
}
