//! 파워포인트(.pptx) 쓰기 — ECMA-376 1부(PresentationML · DrawingML)의 짜임대로. 글은 글 상자, 표는 표, 도형은 고칠 수 있는 도형으로
use super::{arr, big, f, geom, paras, st, x, zipx::ZipW, Scene};
use geom::Seg;
use serde_json::Value;

const E: f64 = 9525.0; // px → EMU
fn e(v: f64) -> i64 { (v * E).round() as i64 }
const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#;
const HD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const RT: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn clr(hex: &str, a: f64) -> String {
    let h = hex.trim_start_matches('#').to_uppercase(); let h = if h.len() == 6 { h } else { "000000".into() };
    if a < 0.995 { format!(r#"<a:srgbClr val="{}"><a:alpha val="{}"/></a:srgbClr>"#, h, (a.max(0.0) * 100_000.0).round() as i64) } else { format!(r#"<a:srgbClr val="{}"/>"#, h) }
}
fn solid(hex: &str, a: f64) -> String { format!("<a:solidFill>{}</a:solidFill>", clr(hex, a)) }
fn grad(g: &Value, op: f64) -> String {
    let c = |v: &Value| clr(st(&v[0]), f(&v[1]) * op);
    let tail = if g["r"] == 1 { r#"<a:path path="circle"><a:fillToRect l="50000" t="50000" r="50000" b="50000"/></a:path>"#.to_string() } else { format!(r#"<a:lin ang="{}" scaled="0"/>"#, ((f(&g["a"]) - 90.0).rem_euclid(360.0) * 60_000.0).round() as i64) };
    format!(r#"<a:gradFill rotWithShape="1"><a:gsLst><a:gs pos="0">{}</a:gs><a:gs pos="100000">{}</a:gs></a:gsLst>{}</a:gradFill>"#, c(&g["from"]), c(&g["to"]), tail)
}
fn line(w: f64, c: &str, a: f64, dash: &str, tail: &str, cap: bool) -> String { format!(r#"<a:ln w="{}"{}>{}{}{}</a:ln>"#, e(w).max(1), if cap { r#" cap="rnd""# } else { "" }, solid(c, a), if dash.is_empty() { String::new() } else { format!(r#"<a:prstDash val="{}"/>"#, dash) }, tail) }
fn dash_css(s: &str) -> &'static str { match s { "dashed" => "dash", "dotted" => "sysDot", _ => "" } }
fn dash_arr(d: &Value, w: f64) -> &'static str { let v = arr(d); if v.is_empty() { return ""; } let r = f(&v[0]) / w.max(0.1); if v.len() >= 4 { "lgDashDot" } else if r < 1.8 { "sysDot" } else if r < 4.5 { "dash" } else { "lgDash" } }

/// 자리 (돌림 · 뒤집음까지)
fn xfrm(o: &Value, r: [f64; 4], tag: &str) -> String {
    let (cx, cy, a, fl) = geom::turned(o, r[0], r[1], r[2], r[3]);
    format!(r#"<{t}{}{}><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></{t}>"#, if a > 0.01 && a < 359.99 { format!(r#" rot="{}""#, (a * 60_000.0).round() as i64) } else { String::new() }, if fl { r#" flipH="1""# } else { "" }, e(cx - r[2] / 2.0), e(cy - r[3] / 2.0), e(r[2]).max(0), e(r[3]).max(0), t = tag)
}
fn run(r: &Value, op: f64) -> String {
    let a = if r["ca"].is_number() { f(&r["ca"]) } else { 1.0 } * op;
    let z = f(&r["z"]) * 0.75;
    let font = x(st(&r["f"]));
    format!(r#"<a:rPr lang="ko-KR" altLang="en-US" sz="{}"{}{}{}{}{}{} dirty="0">{}<a:latin typeface="{f}"/><a:ea typeface="{f}"/><a:cs typeface="{f}"/></a:rPr>"#, ((z * 100.0).round() as i64).clamp(100, 400_000), if f(&r["w"]) >= 600.0 { r#" b="1""# } else { "" }, if r["i"] == 1 { r#" i="1""# } else { "" }, if r["u"] == 1 { r#" u="sng""# } else { "" }, if r["s"] == 1 { r#" strike="sngStrike""# } else { "" },
        if r["ls"].is_number() { format!(r#" spc="{}""#, (f(&r["ls"]) * 75.0).round() as i64) } else { String::new() }, match r["v"].as_i64() { Some(1) => r#" baseline="30000""#, Some(-1) => r#" baseline="-25000""#, _ => "" }, solid(st(&r["c"]), a), f = font)
}
fn para(rs: &[Value], lh: f64, al: &str, gap: f64, li: bool, op: f64) -> String {
    let mut s = format!(r#"<a:p><a:pPr{} algn="{}" eaLnBrk="0" latinLnBrk="0"><a:lnSpc><a:spcPts val="{}"/></a:lnSpc><a:spcBef><a:spcPts val="{}"/></a:spcBef>{}</a:pPr>"#, if li { r#" marL="171450" indent="-171450""# } else { "" }, match al { "center" => "ctr", "right" => "r", "justify" => "just", _ => "l" }, (lh * 75.0).round() as i64, (gap * 75.0).round() as i64, if li { r#"<a:buFont typeface="Arial"/><a:buChar char="&#8226;"/>"# } else { "<a:buNone/>" });
    for r in rs { if !st(&r["t"]).is_empty() { s += &format!("<a:r>{}<a:t>{}</a:t></a:r>", run(r, op), x(st(&r["t"]))); } }
    s + "</a:p>"
}
fn body(o: &Value, op: f64) -> String { let li = o["li"] == 1; paras(o).iter().map(|(r, lh, al, g)| para(r, *lh, al, *g, li, op)).collect() }

struct Page<'a> { id: u32, s: &'a Scene, rel: Vec<(usize, String)>, out: String }
impl Page<'_> {
    fn next(&mut self) -> u32 { self.id += 1; self.id }
    fn name(&mut self, o: &Value, kind: &str) -> String { let i = self.next(); let nm = st(&o["nm"]); format!(r#"<p:cNvPr id="{}" name="{}"{}/>"#, i, x(&if nm.is_empty() { format!("{} {}", kind, i) } else { format!("{} · {}", nm, kind) }), if st(&o["alt"]).is_empty() { String::new() } else { format!(r#" descr="{}""#, x(st(&o["alt"]))) }) }
    fn shape(&mut self, o: &Value, kind: &str, xf: String, geo: &str, look: &str) { let nm = self.name(o, kind); self.out += &format!("<p:sp><p:nvSpPr>{}<p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{}{}{}</p:spPr></p:sp>", nm, xf, geo, look); }
    fn rect(&mut self, o: &Value, op: f64) {
        let r = [f(&o["x"]), f(&o["y"]), f(&o["w"]), f(&o["h"])];
        let b = arr(&o["b"]); let same = b.len() == 4 && b[0].is_array() && b.iter().all(|x| x == &b[0]);
        let fill = if o["g"].is_object() { grad(&o["g"], op) } else if o["f"].is_array() { solid(st(&o["f"][0]), f(&o["f"][1]) * op) } else { "<a:noFill/>".into() };
        let ln = if same { line(f(&b[0][0]), st(&b[0][1]), f(&b[0][2]) * op, dash_css(st(&b[0][3])), "", false) } else { "<a:ln><a:noFill/></a:ln>".into() };
        // CSS 테두리는 안쪽, 파워포인트 선은 가운데 → 반만큼 줄임
        let k = if same { f(&b[0][0]) / 2.0 } else { 0.0 };
        let q = [r[0] + k, r[1] + k, (r[2] - 2.0 * k).max(0.0), (r[3] - 2.0 * k).max(0.0)];
        if same || o["g"].is_object() || o["f"].is_array() {
            let rad = f(&o["rad"]);
            let geo = if rad > 0.3 { format!(r#"<a:prstGeom prst="roundRect"><a:avLst><a:gd name="adj" fmla="val {}"/></a:avLst></a:prstGeom>"#, ((rad / q[2].min(q[3]).max(0.1)).min(0.5) * 100_000.0).round() as i64) } else { r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#.into() };
            let xf = xfrm(o, q, "a:xfrm"); self.shape(o, "바탕", xf, &geo, &format!("{}{}", fill, ln));
        }
        if !same { for (i, b) in b.iter().enumerate().filter(|(_, b)| b.is_array()) {
            let w = f(&b[0]); let h = w / 2.0;
            let l = match i { 0 => [r[0], r[1] + h, r[2], 0.0], 1 => [r[0] + r[2] - h, r[1], 0.0, r[3]], 2 => [r[0], r[1] + r[3] - h, r[2], 0.0], _ => [r[0] + h, r[1], 0.0, r[3]] };
            let xf = xfrm(o, l, "a:xfrm"); self.shape(o, "선", xf, r#"<a:prstGeom prst="line"><a:avLst/></a:prstGeom>"#, &line(w, st(&b[1]), f(&b[2]) * op, dash_css(st(&b[3])), "", false));
        } }
    }
    fn text(&mut self, o: &Value, op: f64) {
        let ps = paras(o); let many = f(&o["n"]) as usize > ps.len();
        // 첫 줄 글자 바닥선 맞춤: 화면은 줄 가운데, 파워포인트(줄 간격 고정)는 위에서 80%
        let z = ps.first().map(|p| big(p.0)).unwrap_or(12.0); let lh = ps.first().map(|p| p.1).unwrap_or(16.0);
        let dy = if o["rot"].is_number() { 0.0 } else { lh * 0.5 + z * 0.355 - lh * 0.8 };
        let r = [f(&o["x"]), f(&o["y"]) + dy, f(&o["w"]) + if many { 1.0 } else { 0.0 }, f(&o["h"])];
        let nm = self.name(o, "글"); let (xf, b) = (xfrm(o, r, "a:xfrm"), body(o, op));
        self.out += &format!(r#"<p:sp><p:nvSpPr>{}<p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr>{}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap="{}" lIns="0" tIns="0" rIns="0" bIns="0" anchor="t" rtlCol="0"><a:noAutofit/></a:bodyPr><a:lstStyle/>{}</p:txBody></p:sp>"#, nm, xf, if many { "square" } else { "none" }, b);
    }
    fn image(&mut self, o: &Value, op: f64) {
        let no = o["n"].as_u64().unwrap_or(0) as usize;
        if self.s.pics.get(no).map(|p| p.is_none()).unwrap_or(true) { return; }
        let r = [f(&o["x"]), f(&o["y"]), f(&o["w"]), f(&o["h"])]; if r[2] <= 0.0 || r[3] <= 0.0 { return; }
        let c = &o["clip"]; let c = if c.is_array() { [f(&c[0]), f(&c[1]), f(&c[2]), f(&c[3])] } else { r };
        // 보이는 부분만 자리로, 나머지는 자르기로 (파워포인트에서 자르기를 풀면 원본이 나옴)
        let (x0, y0) = (c[0].max(r[0]), c[1].max(r[1])); let (x1, y1) = ((c[0] + c[2]).min(r[0] + r[2]), (c[1] + c[3]).min(r[1] + r[3])); if x1 <= x0 || y1 <= y0 { return; }
        let p = |v: f64, w: f64| ((v / w).clamp(0.0, 1.0) * 100_000.0).round() as i64;
        let (l, t, rr, b) = (p(x0 - r[0], r[2]), p(y0 - r[1], r[3]), p(r[0] + r[2] - x1, r[2]), p(r[1] + r[3] - y1, r[3]));
        let id = match self.rel.iter().position(|(n, _)| *n == no) { Some(i) => i, None => { self.rel.push((no, format!("rId{}", self.rel.len() + 2))); self.rel.len() - 1 } };
        let id = self.rel[id].1.clone(); let nm = self.name(o, "그림"); let xf = xfrm(o, [x0, y0, x1 - x0, y1 - y0], "a:xfrm");
        self.out += &format!(r#"<p:pic><p:nvPicPr>{}<p:cNvPicPr><a:picLocks noChangeAspect="1"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="{}">{}</a:blip><a:srcRect l="{}" t="{}" r="{}" b="{}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#, nm, id, if op < 0.995 { format!(r#"<a:alphaModFix amt="{}"/>"#, (op * 100_000.0).round() as i64) } else { String::new() }, l, t, rr, b, xf);
    }
    fn vector(&mut self, o: &Value, op: f64) {
        let s = geom::path_of(o); let b = geom::bounds(&s); let (w, h) = (b[2] - b[0], b[3] - b[1]); if s.len() < 2 { return; }
        let pt = |x: f64, y: f64| format!(r#"<a:pt x="{}" y="{}"/>"#, e(x - b[0]), e(y - b[1]));
        let d: String = s.iter().map(|s| match *s { Seg::M(x, y) => format!("<a:moveTo>{}</a:moveTo>", pt(x, y)), Seg::L(x, y) => format!("<a:lnTo>{}</a:lnTo>", pt(x, y)), Seg::C(a, b, c, d, e, g) => format!("<a:cubicBezTo>{}{}{}</a:cubicBezTo>", pt(a, b), pt(c, d), pt(e, g)), Seg::Z => "<a:close/>".into() }).collect();
        let fl = &o["f"];
        let fill = if !fl.is_object() { "<a:noFill/>".to_string() } else if fl["g"].is_object() { grad(&fl["g"], op) }
            else if fl["pt"].is_object() { let bg = st(&fl["pt"]["b"]); format!(r#"<a:pattFill prst="{}"><a:fgClr>{}</a:fgClr><a:bgClr>{}</a:bgClr></a:pattFill>"#, match st(&fl["pt"]["k"]) { "back" => "wdDnDiag", "cross" => "openDmnd", "horz" => "ltHorz", "vert" => "ltVert", "dots" => "pct10", _ => "wdUpDiag" }, clr(st(&fl["pt"]["c"]), f(&fl["a"]) * op), if bg.is_empty() { clr("#ffffff", 0.0) } else { clr(bg, op) }) }
            else { solid(st(&fl["c"]), f(&fl["a"]) * op) };
        let sk = &o["s"];
        let ln = if sk.is_object() { let w = f(&sk["w"]); let en = |v: &Value, t: &str| match st(v) { "" => String::new(), "dot" => format!(r#"<a:{} type="oval"/>"#, t), "open" => format!(r#"<a:{} type="arrow"/>"#, t), _ => format!(r#"<a:{} type="triangle"/>"#, t) }; line(w, st(&sk["c"]), f(&sk["a"]) * op, dash_arr(&sk["d"], w), &format!("{}{}{}", if sk["cap"] == 1 { "<a:round/>" } else { r#"<a:miter lim="800000"/>"# }, en(&o["ms"], "headEnd"), en(&o["me"], "tailEnd")), sk["cap"] == 1) } else { "<a:ln><a:noFill/></a:ln>".into() };
        let xf = format!(r#"<a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm>"#, e(b[0]), e(b[1]), e(w), e(h));
        self.shape(o, "도형", xf, &format!(r#"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path w="{}" h="{}"{}>{}</a:path></a:pathLst></a:custGeom>"#, e(w), e(h), if fl.is_object() { "" } else { r#" fill="none""# }, d), &format!("{}{}", fill, ln));
    }
    fn table(&mut self, o: &Value, op: f64) {
        let (cols, rows) = (arr(&o["cols"]), arr(&o["rows"]));
        let nm = self.name(o, "표"); let xf = xfrm(o, [f(&o["x"]), f(&o["y"]), f(&o["w"]), f(&o["h"])], "p:xfrm");
        let mut s = format!(r#"<p:graphicFrame><p:nvGraphicFramePr>{}<p:cNvGraphicFramePr><a:graphicFrameLocks noGrp="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr>{}<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl><a:tblPr/><a:tblGrid>{}</a:tblGrid>"#, nm, xf, cols.iter().map(|c| format!(r#"<a:gridCol w="{}"/>"#, e(f(c)))).collect::<String>());
        let mut map = vec![vec![None; cols.len()]; rows.len()];
        for (i, c) in arr(&o["cells"]).iter().enumerate() { let g = |k: &str| c[k].as_u64().unwrap_or(0) as usize; for a in 0..g("rs").max(1) { for b in 0..g("cs").max(1) { if let Some(v) = map.get_mut(g("r") + a).and_then(|r| r.get_mut(g("c") + b)) { *v = Some((i, a, b)); } } } }
        for (ri, h) in rows.iter().enumerate() {
            s += &format!(r#"<a:tr h="{}">"#, e(f(h)));
            for m in map[ri].iter() {
                let empty = r#"<a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang="ko-KR" sz="100"/></a:p></a:txBody>"#;
                let Some((i, a, b)) = *m else { s += &format!("<a:tc>{}<a:tcPr/></a:tc>", empty); continue };
                let c = &o["cells"][i]; let g = |k: &str| c[k].as_u64().unwrap_or(1).max(1);
                if a > 0 || b > 0 {
                    let mut at = String::new();
                    if b == 0 && g("cs") > 1 { at += &format!(r#" gridSpan="{}""#, g("cs")); }
                    if a == 0 && g("rs") > 1 { at += &format!(r#" rowSpan="{}""#, g("rs")); }
                    if b > 0 { at += r#" hMerge="1""#; }
                    if a > 0 { at += r#" vMerge="1""#; }
                    s += &format!("<a:tc{}>{}<a:tcPr/></a:tc>", at, empty); continue; }
                let at = format!("{}{}", if g("cs") > 1 { format!(r#" gridSpan="{}""#, g("cs")) } else { String::new() }, if g("rs") > 1 { format!(r#" rowSpan="{}""#, g("rs")) } else { String::new() });
                let lh = f(&c["lh"]); let al = st(&c["al"]);
                let ps: String = arr(&c["ps"]).iter().map(|p| para(arr(p), lh, al, 0.0, false, op)).collect();
                let bd = arr(&c["b"]); let bl = |i: usize, t: &str| match bd.get(i).filter(|b| b.is_array()) { Some(b) => line(f(&b[0]), st(&b[1]), f(&b[2]) * op, dash_css(st(&b[3])), "", false).replacen("<a:ln ", &format!("<a:{} ", t), 1).replace("</a:ln>", &format!("</a:{}>", t)), None => format!(r#"<a:{t} w="0"><a:noFill/></a:{t}>"#) };
                let pad = arr(&c["pad"]); let pd = |i: usize| e(pad.get(i).map(f).unwrap_or(0.0));
                s += &format!(r#"<a:tc{}><a:txBody><a:bodyPr/><a:lstStyle/>{}</a:txBody><a:tcPr marL="{}" marR="{}" marT="{}" marB="{}" anchor="{}">{}{}{}{}{}</a:tcPr></a:tc>"#, at, if ps.is_empty() { r#"<a:p><a:endParaRPr lang="ko-KR" sz="100"/></a:p>"#.into() } else { ps }, pd(3), pd(1), pd(0), pd(2), match st(&c["va"]) { "middle" => "ctr", "bottom" => "b", _ => "t" }, bl(3, "lnL"), bl(1, "lnR"), bl(0, "lnT"), bl(2, "lnB"), if c["f"].is_array() { solid(st(&c["f"][0]), f(&c["f"][1]) * op) } else { "<a:noFill/>".into() });
            }
            s += "</a:tr>";
        }
        self.out += &(s + "</a:tbl></a:graphicData></a:graphic></p:graphicFrame>");
    }
    fn item(&mut self, o: &Value) { let op = if o["op"].is_number() { f(&o["op"]) } else { 1.0 }; match st(&o["t"]) { "r" => self.rect(o, op), "t" => self.text(o, op), "i" => self.image(o, op), "v" => self.vector(o, op), "tb" => self.table(o, op), _ => {} } }
}

pub fn write(s: &Scene, out: &mut dyn std::io::Write) -> Result<(), String> {
    let p0 = s.pages.first().ok_or("내보낼 페이지가 없습니다")?;
    let (w, h) = (e(f(&p0["w"])).clamp(914_400, 51_206_400), e(f(&p0["h"])).clamp(914_400, 51_206_400));
    let mut z = ZipW::new(out);
    let n = s.pages.len();
    let ov = |p: &str, t: &str| format!(r#"<Override PartName="{}" ContentType="application/vnd.openxmlformats-officedocument.{}+xml"/>"#, p, t);
    let mut ct = format!(r#"{}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Default Extension="jpg" ContentType="image/jpeg"/>"#, HD);
    ct += &ov("/ppt/presentation.xml", "presentationml.presentation.main"); ct += &ov("/ppt/slideMasters/slideMaster1.xml", "presentationml.slideMaster"); ct += &ov("/ppt/slideLayouts/slideLayout1.xml", "presentationml.slideLayout"); ct += &ov("/ppt/theme/theme1.xml", "theme"); ct += &ov("/docProps/app.xml", "extended-properties");
    ct += r#"<Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/>"#;
    for i in 1..=n { ct += &ov(&format!("/ppt/slides/slide{}.xml", i), "presentationml.slide"); }
    z.add("[Content_Types].xml", (ct + "</Types>").as_bytes(), false);
    let rels = |l: &[(String, &str, String)]| format!(r#"{}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{}</Relationships>"#, HD, l.iter().map(|(i, t, g)| format!(r#"<Relationship Id="{}" Type="{}" Target="{}"/>"#, i, if t.starts_with("http") { t.to_string() } else { format!("{}/{}", RT, t) }, g)).collect::<String>());
    let r = |i: &str, t: &'static str, g: &str| (i.to_string(), t, g.to_string());
    z.add("_rels/.rels", rels(&[r("rId1", "officeDocument", "ppt/presentation.xml"), r("rId2", "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties", "docProps/core.xml"), r("rId3", "extended-properties", "docProps/app.xml")]).as_bytes(), false);
    let now = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ");
    z.add("docProps/core.xml", format!(r#"{}<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><dc:title>{}</dc:title><dcterms:created xsi:type="dcterms:W3CDTF">{now}</dcterms:created><dcterms:modified xsi:type="dcterms:W3CDTF">{now}</dcterms:modified></cp:coreProperties>"#, HD, x(&s.title)).as_bytes(), false);
    z.add("docProps/app.xml", format!(r#"{}<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"><Application>PAS</Application><Slides>{}</Slides></Properties>"#, HD, n).as_bytes(), false);
    let mut pr = vec![r("rId1", "slideMaster", "slideMasters/slideMaster1.xml"), r("rId2", "theme", "theme/theme1.xml")];
    let mut ids = String::new();
    for i in 1..=n { pr.push((format!("rId{}", i + 2), "slide", format!("slides/slide{}.xml", i))); ids += &format!(r#"<p:sldId id="{}" r:id="rId{}"/>"#, 255 + i, i + 2); }
    z.add("ppt/presentation.xml", format!(r#"{}<p:presentation {}><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst><p:sldIdLst>{}</p:sldIdLst><p:sldSz cx="{}" cy="{}"/><p:notesSz cx="6858000" cy="9144000"/></p:presentation>"#, HD, NS, ids, w, h).as_bytes(), false);
    z.add("ppt/_rels/presentation.xml.rels", rels(&pr).as_bytes(), false);
    let tree0 = r#"<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>"#;
    z.add("ppt/slideMasters/slideMaster1.xml", format!(r#"{}<p:sldMaster {}><p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:effectLst/></p:bgPr></p:bg><p:spTree>{}</p:spTree></p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst><p:txStyles><p:titleStyle/><p:bodyStyle/><p:otherStyle/></p:txStyles></p:sldMaster>"#, HD, NS, tree0).as_bytes(), false);
    z.add("ppt/slideMasters/_rels/slideMaster1.xml.rels", rels(&[r("rId1", "slideLayout", "../slideLayouts/slideLayout1.xml"), r("rId2", "theme", "../theme/theme1.xml")]).as_bytes(), false);
    z.add("ppt/slideLayouts/slideLayout1.xml", format!(r#"{}<p:sldLayout {} type="blank" preserve="1"><p:cSld name="빈 페이지"><p:spTree>{}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"#, HD, NS, tree0).as_bytes(), false);
    z.add("ppt/slideLayouts/_rels/slideLayout1.xml.rels", rels(&[r("rId1", "slideMaster", "../slideMasters/slideMaster1.xml")]).as_bytes(), false);
    let c = |t: &str, v: &str| format!(r#"<a:{t}><a:srgbClr val="{v}"/></a:{t}>"#);
    let ln = r#"<a:ln w="6350"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln>"#; let fi = r#"<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>"#; let ef = "<a:effectStyle><a:effectLst/></a:effectStyle>";
    let ft = r#"<a:latin typeface="Pretendard"/><a:ea typeface="Pretendard"/><a:cs typeface=""/>"#;
    z.add("ppt/theme/theme1.xml", format!(r#"{}<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="PAS"><a:themeElements><a:clrScheme name="PAS">{}{}{}{}{}{}{}{}{}{}{}{}</a:clrScheme><a:fontScheme name="PAS"><a:majorFont>{ft}</a:majorFont><a:minorFont>{ft}</a:minorFont></a:fontScheme><a:fmtScheme name="PAS"><a:fillStyleLst>{fi}{fi}{fi}</a:fillStyleLst><a:lnStyleLst>{ln}{ln}{ln}</a:lnStyleLst><a:effectStyleLst>{ef}{ef}{ef}</a:effectStyleLst><a:bgFillStyleLst>{fi}{fi}{fi}</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>"#, HD, c("dk1", "1B272B"), c("lt1", "FFFFFF"), c("dk2", "4A5A5E"), c("lt2", "F1F3F3"), c("accent1", "2C6E77"), c("accent2", "9AA8AA"), c("accent3", "C9A66B"), c("accent4", "C23B33"), c("accent5", "3E6FA8"), c("accent6", "6B8E5A"), c("hlink", "2F6FDE"), c("folHlink", "6B5B95")).as_bytes(), false);
    for (i, pg) in s.pages.iter().enumerate() {
        let mut p = Page { id: 1, s, rel: vec![], out: String::new() };
        // 같은 칸에서 나온 것은 한 묶음으로 (파워포인트에서 칸째 옮길 수 있게)
        let its = arr(&pg["items"]); let mut a = 0;
        while a < its.len() {
            let k = st(&its[a]["k"]); let mut b = a + 1; while b < its.len() && !k.is_empty() && st(&its[b]["k"]) == k { b += 1; }
            if b - a > 1 {
                let id = p.next(); let nm = st(&its[a]["nm"]); let nm = if nm.is_empty() { format!("칸 {}", k) } else { nm.to_string() };
                let at = p.out.len(); for o in &its[a..b] { p.item(o); }
                let bx = its[a..b].iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |m, o| { let q = if o["t"] == "v" { geom::bounds(&geom::path_of(o)) } else { let c = &o["clip"]; let r = if o["t"] == "i" && c.is_array() { [f(&c[0]), f(&c[1]), f(&c[2]), f(&c[3])] } else { [f(&o["x"]), f(&o["y"]), f(&o["w"]), f(&o["h"])] }; let t = geom::turned(o, r[0], r[1], r[2], r[3]); [t.0 - r[2] / 2.0, t.1 - r[3] / 2.0, t.0 + r[2] / 2.0, t.1 + r[3] / 2.0] }; [m[0].min(q[0]), m[1].min(q[1]), m[2].max(q[2]), m[3].max(q[3])] });
                let (gx, gy, gw, gh) = (e(bx[0]), e(bx[1]), e(bx[2] - bx[0]).max(1), e(bx[3] - bx[1]).max(1));
                let inner = p.out.split_off(at);
                p.out += &format!(r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="{}" name="{}"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="{gx}" y="{gy}"/><a:ext cx="{gw}" cy="{gh}"/><a:chOff x="{gx}" y="{gy}"/><a:chExt cx="{gw}" cy="{gh}"/></a:xfrm></p:grpSpPr>{}</p:grpSp>"#, id, x(&nm), inner);
            } else { p.item(&its[a]); }
            a = b;
        }
        z.add(&format!("ppt/slides/slide{}.xml", i + 1), format!(r#"{}<p:sld {}><p:cSld><p:spTree>{}{}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"#, HD, NS, tree0, p.out).as_bytes(), false);
        let mut l = vec![r("rId1", "slideLayout", "../slideLayouts/slideLayout1.xml")];
        for (no, id) in &p.rel { l.push((id.clone(), "image", format!("../media/image{}.{}", no + 1, s.pics[*no].as_ref().map(|p| p.ext).unwrap_or("png")))); }
        z.add(&format!("ppt/slides/_rels/slide{}.xml.rels", i + 1), rels(&l).as_bytes(), false);
    }
    let all = s.pics.len(); for (i, p) in s.pics.iter().enumerate() { z.ok().map_err(super::unwritten)?; crate::cdp::step(&format!("그림 넣는 중 {}/{}", i + 1, all), i + 1, all)?; if let Some(p) = p { z.add(&format!("ppt/media/image{}.{}", i + 1, p.ext), &p.data.get(), true); } }
    z.done().map_err(super::unwritten)
}
