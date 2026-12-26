//! SVG 쓰기 — 페이지마다 파일 하나. 일러스트레이터 · 잉크스케이프에서 글자가 글자로, 도형이 도형으로 열림
use super::{arr, f, geom, n, st, x, Scene};
use serde_json::Value;

fn paint(k: &str, c: &str, a: f64) -> String { if a < 0.995 { format!(r#" {k}="{c}" {k}-opacity="{}""#, n(a.max(0.0))) } else { format!(r#" {k}="{c}""#) } }
fn grad(defs: &mut String, no: &mut usize, g: &Value) -> String {
    *no += 1; let id = format!("g{}", no); let t = f(&g["a"]).to_radians(); let (s, c) = t.sin_cos(); let k = (s.abs() + c.abs()) / 2.0;
    let stop = |o: &str, v: &Value| format!(r#"<stop offset="{}"{}/>"#, o, paint("stop-color", st(&v[0]), f(&v[1])).replace("stop-color-opacity", "stop-opacity"));
    let (a, b) = (stop("0", &g["from"]), stop("1", &g["to"]));
    *defs += &if g["r"] == 1 { format!(r#"<radialGradient id="{id}">{a}{b}</radialGradient>"#) } else { format!(r#"<linearGradient id="{id}" x1="{}" y1="{}" x2="{}" y2="{}">{a}{b}</linearGradient>"#, n(0.5 - s * k), n(0.5 + c * k), n(0.5 + s * k), n(0.5 - c * k)) };
    format!("url(#{})", id)
}
fn turn(o: &Value) -> String {
    let mut s = vec![]; let mut t = &o["turn"];
    while t.is_object() { let (x, y) = (f(&t["cx"]), f(&t["cy"])); let mut q = format!("rotate({} {} {})", n(f(&t["a"])), n(x), n(y)); if t["fl"] == 1 { q += &format!(" translate({} 0) scale(-1 1)", n(2.0 * x)); } s.insert(0, q); t = &t["up"]; }
    if o["rot"].is_number() { s.push(format!("rotate({} {} {})", n(f(&o["rot"])), n(f(&o["x"]) + f(&o["w"]) / 2.0), n(f(&o["y"]) + f(&o["h"]) / 2.0))); }
    if s.is_empty() { String::new() } else { format!(r#" transform="{}""#, s.join(" ")) }
}
fn font(r: &Value) -> String {
    let mut s = format!(r#" font-family="{}" font-size="{}" font-weight="{}"{}"#, x(st(&r["f"])), n(f(&r["z"])), n(f(&r["w"])), paint("fill", st(&r["c"]), if r["ca"].is_number() { f(&r["ca"]) } else { 1.0 }));
    if r["i"] == 1 { s += r#" font-style="italic""#; } if r["ls"].is_number() { s += &format!(r#" letter-spacing="{}""#, n(f(&r["ls"]))); }
    if r["u"] == 1 { s += r#" text-decoration="underline""#; } else if r["s"] == 1 { s += r#" text-decoration="line-through""#; }
    s
}
/// 페이지 하나
pub fn page(s: &Scene, i: usize) -> String {
    let p = &s.pages[i]; let (w, h) = (f(&p["w"]), f(&p["h"])); let mm = |v: f64| n(v / 96.0 * 25.4);
    let (mut defs, mut no, mut o) = (String::new(), 0usize, String::new()); let mut grp = String::new();
    for it in arr(&p["items"]) {
        let k = st(&it["k"]); if k != grp { if !grp.is_empty() { o += "</g>\n"; } if !k.is_empty() { let nm = st(&it["nm"]); o += &format!(r#"<g id="{}">"#, x(&if nm.is_empty() { format!("칸 {}", k) } else { format!("{} ({})", nm, k) })); } grp = k.into(); }
        let op = if it["op"].is_number() { format!(r#" opacity="{}""#, n(f(&it["op"]))) } else { String::new() };
        let at = format!("{}{}", op, turn(it)); let (bx, by, bw, bh) = (f(&it["x"]), f(&it["y"]), f(&it["w"]), f(&it["h"]));
        match st(&it["t"]) {
            "r" => {
                let b = arr(&it["b"]); let same = b.len() == 4 && b[0].is_array() && b.iter().all(|x| x == &b[0]);
                let fill = if it["g"].is_object() { format!(r#" fill="{}""#, grad(&mut defs, &mut no, &it["g"])) } else if it["f"].is_array() { paint("fill", st(&it["f"][0]), f(&it["f"][1])) } else { r#" fill="none""#.into() };
                let sk = |b: &Value| { let w = f(&b[0]); format!(r#"{} stroke-width="{}"{}"#, paint("stroke", st(&b[1]), f(&b[2])), n(w), match st(&b[3]) { "dashed" => format!(r#" stroke-dasharray="{} {}""#, n(w * 3.0), n(w * 2.0)), "dotted" => format!(r#" stroke-dasharray="{} {}""#, n(w), n(w)), _ => String::new() }) };
                if same || it["g"].is_object() || it["f"].is_array() { let k = if same { f(&b[0][0]) / 2.0 } else { 0.0 }; let r = (f(&it["rad"]) - k).max(0.0); o += &format!(r#"<rect x="{}" y="{}" width="{}" height="{}"{}{}{}{}/>"#, n(bx + k), n(by + k), n((bw - 2.0 * k).max(0.0)), n((bh - 2.0 * k).max(0.0)), if r > 0.1 { format!(r#" rx="{}""#, n(r)) } else { String::new() }, fill, if same { sk(&b[0]) } else { String::new() }, at); }
                if !same { for (i, b) in b.iter().enumerate().filter(|(_, b)| b.is_array()) { let h = f(&b[0]) / 2.0; let l = match i { 0 => [bx, by + h, bx + bw, by + h], 1 => [bx + bw - h, by, bx + bw - h, by + bh], 2 => [bx, by + bh - h, bx + bw, by + bh - h], _ => [bx + h, by, bx + h, by + bh] }; o += &format!(r#"<line x1="{}" y1="{}" x2="{}" y2="{}"{}{}/>"#, n(l[0]), n(l[1]), n(l[2]), n(l[3]), sk(b), at); } }
            }
            "t" => {
                // 줄마다: 가운데 자리 + 글자 바닥선까지(글꼴 크기의 0.355)
                let sp = |rs: &[Value], xy: String| { let last = rs.len().saturating_sub(1); let b: String = rs.iter().enumerate().map(|(i, r)| { let t = st(&r["t"]); let t = if i == last { t.trim_end() } else { t }; format!("<tspan{}{}>{}</tspan>", if r["x"].is_number() && i > 0 { format!(r#" x="{}""#, n(f(&r["x"]))) } else { String::new() }, font(r), x(t)) }).collect(); format!(r#"<text xml:space="preserve"{}{}>{}</text>"#, xy, at, b) };
                if it["ln"].is_array() { for l in arr(&it["ln"]) { let rs = arr(&l["r"]); if rs.iter().all(|r| st(&r["t"]).trim().is_empty()) { continue; } o += &sp(rs, format!(r#" x="{}" y="{}""#, n(f(&l["x"])), n(f(&l["y"]) + super::big(rs) * 0.355))); } }
                else { let lh = f(&it["lh"]); let (ax, an) = match st(&it["al"]) { "center" => (bx + bw / 2.0, "middle"), "right" => (bx + bw, "end"), _ => (bx, "start") }; for (j, p) in arr(&it["ps"]).iter().enumerate() { let rs = arr(p); if rs.is_empty() { continue; } o += &sp(rs, format!(r#" x="{}" y="{}" text-anchor="{}""#, n(ax), n(by + lh * (j as f64 + 0.5) + super::big(rs) * 0.355), an)); } }
            }
            "i" => {
                let Some(Some(pc)) = s.pics.get(it["n"].as_u64().unwrap_or(0) as usize) else { continue };
                let c = &it["clip"]; let cut = c.is_array() && ((f(&c[0]) - bx).abs() > 0.3 || (f(&c[1]) - by).abs() > 0.3 || (f(&c[2]) - bw).abs() > 0.3 || (f(&c[3]) - bh).abs() > 0.3);
                let im = format!(r#"<image x="{}" y="{}" width="{}" height="{}" preserveAspectRatio="none" xlink:href="data:image/{};base64,{}"/>"#, n(bx), n(by), n(bw), n(bh), if pc.ext == "png" { "png" } else { "jpeg" }, pas_core::b64::encode(&pc.data.get()));
                if cut { no += 1; defs += &format!(r#"<clipPath id="c{no}"><rect x="{}" y="{}" width="{}" height="{}"/></clipPath>"#, n(f(&c[0])), n(f(&c[1])), n(f(&c[2])), n(f(&c[3]))); o += &format!(r#"<g{at}><g clip-path="url(#c{no})">{im}</g></g>"#); } else { o += &format!("<g{at}>{im}</g>"); }
            }
            "v" => {
                let d = geom::path_of(it); let q = &it["f"]; let k = &it["s"]; let mut a = String::new();
                if q["pt"].is_object() { no += 1; let bg = st(&q["pt"]["b"]); let g = f(&q["pt"]["g"]); let g = if g > 0.5 { g } else { 6.0 }; let (g, m) = (n(g), n(g / 2.0));
                    let (rot, bd) = match st(&q["pt"]["k"]) { "back" => (-45, format!("M{m} 0V{g}")), "cross" => (45, format!("M{m} 0V{g}M0 {m}H{g}")), "horz" => (0, format!("M0 {m}H{g}")), "vert" => (0, format!("M{m} 0V{g}")), "dots" => (0, format!("M{m} {m}h0.01")), _ => (45, format!("M{m} 0V{g}")) };
                    defs += &format!(r#"<pattern id="p{no}" width="{g}" height="{g}" patternUnits="userSpaceOnUse" patternTransform="rotate({rot})">{}<path d="{bd}"{} stroke-width="{}" stroke-linecap="{}"/></pattern>"#, if bg.is_empty() { String::new() } else { format!(r#"<rect width="{g}" height="{g}" fill="{bg}"/>"#) }, paint("stroke", st(&q["pt"]["c"]), f(&q["a"])), n(f(&q["pt"]["w"])), if st(&q["pt"]["k"]) == "dots" { "round" } else { "butt" }); a += &format!(r#" fill="url(#p{no})""#); }
                else if q["g"].is_object() { a += &format!(r#" fill="{}""#, grad(&mut defs, &mut no, &q["g"])); } else if q.is_object() { a += &paint("fill", st(&q["c"]), f(&q["a"])); } else { a += r#" fill="none""#; }
                if it["eo"] == 1 { a += r#" fill-rule="evenodd""#; }
                if k.is_object() { a += &paint("stroke", st(&k["c"]), f(&k["a"])); a += &format!(r#" stroke-width="{}""#, n(f(&k["w"]))); if !arr(&k["d"]).is_empty() { a += &format!(r#" stroke-dasharray="{}""#, arr(&k["d"]).iter().map(|v| n(f(v))).collect::<Vec<_>>().join(" ")); } if k["cap"] == 1 { a += r#" stroke-linecap="round" stroke-linejoin="round""#; } }
                for (m, kk) in [("ms", "marker-start"), ("me", "marker-end")] { let t = st(&it[m]); if t.is_empty() { continue; } no += 1; let c = st(&k["c"]); let body = match t { "dot" => format!(r#"<circle cx="5" cy="5" r="4" fill="{c}"/>"#), "open" => format!(r#"<path d="M1 1L9 5L1 9" fill="none" stroke="{c}" stroke-width="1.4"/>"#), _ => format!(r#"<path d="M0 0L10 5L0 10Z" fill="{c}"/>"#) }; defs += &format!(r#"<marker id="m{no}" viewBox="0 0 10 10" refX="{}" refY="5" markerWidth="5" markerHeight="5" orient="auto-start-reverse">{body}</marker>"#, if t == "dot" { 5 } else { 9 }); a += &format!(r#" {kk}="url(#m{no})""#); }
                let op = if it["op"].is_number() { format!(r#" opacity="{}""#, n(f(&it["op"]))) } else { String::new() };
                o += &format!(r#"<path d="{}"{}{}/>"#, geom::d_of(&d), a, op);
            }
            _ => {}
        }
        o.push('\n');
    }
    if !grp.is_empty() { o += "</g>"; }
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" version=\"1.1\" width=\"{}mm\" height=\"{}mm\" viewBox=\"0 0 {} {}\"><title>{} {}</title>{}\n{}\n</svg>\n", mm(w), mm(h), n(w), n(h), x(&s.title), i + 1, if defs.is_empty() { String::new() } else { format!("<defs>{}</defs>", defs) }, o)
}
