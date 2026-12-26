//! 인디자인(.idml) 쓰기 — 공개된 IDML 파일 규격서의 짜임대로. 글은 글 상자(스토리), 표는 표, 그림은 문서에 담아 넣음
use super::{arr, big, f, geom, n, paras, st, x, zipx::ZipW, Raw, Scene, Spool};
use geom::Seg;
use serde_json::Value;
use std::collections::BTreeSet;

const PT: f64 = 0.75; // px → pt
const HD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const NS: &str = r#"xmlns:idPkg="http://ns.adobe.com/AdobeInDesign/idml/1.0/packaging" DOMVersion="15.0""#;

fn hx(c: &str) -> String { let h = c.trim_start_matches('#').to_ascii_lowercase(); if h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()) { h } else { "000000".into() } }
fn style(font: &str, w: f64, it: bool) -> String {
    let full = ["pretendard", "noto sans", "apple sd", "spoqa", "suit", "ibm plex", "nanum square neo", "source han", "본고딕"].iter().any(|k| font.to_lowercase().contains(k));
    let b = if full { match w as i64 { ..=149 => "Thin", 150..=249 => "ExtraLight", 250..=349 => "Light", 350..=449 => "Regular", 450..=549 => "Medium", 550..=649 => "SemiBold", 650..=749 => "Bold", 750..=849 => "ExtraBold", _ => "Black" } } else if w >= 600.0 { "Bold" } else { "Regular" };
    if it && !full { if b == "Bold" { "Bold Italic".into() } else { "Italic".into() } } else { b.into() }
}
#[derive(Default)]
struct Doc { colors: BTreeSet<String>, grads: Vec<String>, fonts: BTreeSet<(String, String)>, stories: Vec<(String, String)>, id: usize }
impl Doc {
    fn next(&mut self) -> String { self.id += 1; format!("u{:x}", self.id + 0x200) }
    fn color(&mut self, c: &str) -> String { let h = hx(c); if h == "ffffff" { return "Color/Paper".into(); } self.colors.insert(h.clone()); format!("Color/c_{}", h) }
    fn grad(&mut self, g: &Value) -> String {
        let (a, b) = (self.color(st(&g["from"][0])), self.color(st(&g["to"][0]))); let i = self.grads.len();
        self.grads.push(format!(r#"<Gradient Self="Gradient/g{i}" Type="{}" Name="PAS 그라데이션 {}" ColorOverride="Normal" Hidden="false"><GradientStop Self="u1g{i}a" StopColor="{a}" Location="0"/><GradientStop Self="u1g{i}b" StopColor="{b}" Location="100" Midpoint="50"/></Gradient>"#, if g["r"] == 1 { "Radial" } else { "Linear" }, i + 1));
        format!("Gradient/g{}", i)
    }
    fn chars(&mut self, r: &Value, lh: f64, inner: &str) -> String {
        let font = st(&r["f"]).to_string(); let s = style(&font, f(&r["w"]), r["i"] == 1); self.fonts.insert((font.clone(), s.clone()));
        let z = f(&r["z"]) * PT; let c = self.color(st(&r["c"]));
        let mut at = format!(r#"AppliedCharacterStyle="CharacterStyle/$ID/[No character style]" PointSize="{}" FontStyle="{}" FillColor="{}""#, n(z.max(0.5)), s, c);
        if r["ls"].is_number() && z > 0.0 { at += &format!(r#" Tracking="{}""#, n((f(&r["ls"]) * PT / z * 1000.0).round())); }
        if r["u"] == 1 { at += r#" Underline="true""#; } if r["s"] == 1 { at += r#" StrikeThru="true""#; }
        match r["v"].as_i64() { Some(1) => at += r#" Position="Superscript""#, Some(-1) => at += r#" Position="Subscript""#, _ => {} }
        format!(r#"<CharacterStyleRange {}><Properties><Leading type="unit">{}</Leading><AppliedFont type="string">{}</AppliedFont></Properties>{}</CharacterStyleRange>"#, at, n(lh * PT), x(&font), inner)
    }
    /// 문단들 → 스토리 안의 글. 마지막 문단 뒤에는 줄바꿈을 넣지 않음
    fn text(&mut self, ps: &[(&[Value], f64, &str, f64)], li: bool) -> String {
        let mut s = String::new(); let cnt = ps.len(); let mut last: Option<Value> = None;
        for (i, (rs, lh, al, gap)) in ps.iter().enumerate() {
            s += &format!(r#"<ParagraphStyleRange AppliedParagraphStyle="ParagraphStyle/$ID/NormalParagraphStyle" Justification="{}" SpaceBefore="{}"{}>"#, match *al { "center" => "CenterAlign", "right" => "RightAlign", "justify" => "LeftJustified", _ => "LeftAlign" }, n(gap * PT), if li { r#" BulletsAndNumberingListType="BulletList""# } else { "" });
            let live: Vec<&Value> = rs.iter().filter(|r| !st(&r["t"]).is_empty()).collect();
            for (j, r) in live.iter().enumerate() { let br = if j + 1 == live.len() && i + 1 < cnt { "<Br/>" } else { "" }; s += &self.chars(r, *lh, &format!("<Content>{}</Content>{}", x(st(&r["t"])), br)); last = Some((*r).clone()); }
            if live.is_empty() && i + 1 < cnt { let r = last.clone().or_else(|| ps.iter().flat_map(|p| p.0).next().cloned()).unwrap_or(Value::Null); s += &self.chars(&r, *lh, "<Br/>"); }
            s += "</ParagraphStyleRange>";
        }
        s
    }
    fn story(&mut self, body: String) -> String {
        let id = self.next();
        let t = format!(r#"{HD}<idPkg:Story {NS}><Story Self="{id}" AppliedTOCStyle="n" TrackChanges="false" StoryTitle="$ID/" AppliedNamedGrid="n"><StoryPreference OpticalMarginAlignment="false" OpticalMarginSize="12" FrameType="TextFrameType" StoryOrientation="Horizontal" StoryDirection="LeftToRightDirection"/>{body}</Story></idPkg:Story>"#);
        self.stories.push((id.clone(), t)); id
    }
}
fn points(s: &[Seg]) -> String {
    let mut o = String::new(); let mut cur: Vec<[f64; 6]> = vec![]; let mut open = true; // 점, 들어오는 손잡이, 나가는 손잡이
    let mut flush = |cur: &mut Vec<[f64; 6]>, open: bool| {
        if cur.len() > 1 {
            if !open { let (a, b) = (cur[0], cur[cur.len() - 1]); if cur.len() > 2 && (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01 { cur[0][2] = b[2]; cur[0][3] = b[3]; cur.pop(); } }
            o += &format!(r#"<GeometryPathType PathOpen="{}"><PathPointArray>"#, open);
            for p in cur.iter() { o += &format!(r#"<PathPointType Anchor="{} {}" LeftDirection="{} {}" RightDirection="{} {}"/>"#, n(p[0]), n(p[1]), n(p[2]), n(p[3]), n(p[4]), n(p[5])); }
            o += "</PathPointArray></GeometryPathType>";
        }
        cur.clear();
    };
    for s in s { match *s {
        Seg::M(x, y) => { flush(&mut cur, open); open = true; cur.push([x, y, x, y, x, y]); }
        Seg::L(x, y) => { if !open { let p = cur.first().copied(); flush(&mut cur, false); open = true; if let Some(p) = p { cur.push([p[0], p[1], p[0], p[1], p[0], p[1]]); } } cur.push([x, y, x, y, x, y]); }
        Seg::C(a, b, c, d, e, g) => { if let Some(p) = cur.last_mut() { p[4] = a; p[5] = b; } cur.push([e, g, c, d, e, g]); }
        Seg::Z => { let p = cur.first().copied(); flush(&mut cur, false); open = true; if let Some(p) = p { cur.push([p[0], p[1], p[0], p[1], p[0], p[1]]); } }
    } }
    flush(&mut cur, open);
    format!("<PathGeometry>{}</PathGeometry>", o)
}
fn rect_d(w: f64, h: f64) -> Vec<Seg> { let (a, b) = (w / 2.0, h / 2.0); vec![Seg::M(-a, -b), Seg::L(-a, b), Seg::L(a, b), Seg::L(a, -b), Seg::Z] }
fn alpha(tag: &str, a: f64) -> String { if a < 0.995 { format!(r#"<{t}TransparencySetting><BlendingSetting Opacity="{}"/></{t}TransparencySetting>"#, n(a.max(0.0) * 100.0), t = tag) } else { String::new() } }
fn stroke(d: &mut Doc, w: f64, c: &str, dash: &str) -> String { let c = d.color(c); format!(r#" StrokeWeight="{}" StrokeColor="{}" StrokeType="StrokeStyle/$ID/{}""#, n(w * PT), c, match dash { "dashed" => "Dashed", "dotted" => "Canned Dotted", _ => "Solid" }) }

/// 그라데이션 칠: 물건 자리에서 시작점 · 길이 · 방향까지
fn flow(d: &mut Doc, g: &Value, b: [f64; 4]) -> String {
    let id = d.grad(g); let (s, c) = f(&g["a"]).to_radians().sin_cos(); let (w, h, x, y) = (b[2] - b[0], b[3] - b[1], (b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
    let (len, x, y) = if g["r"] == 1 { (w.max(h) / 2.0, x, y) } else { let l = (w * s).abs() + (h * c).abs(); (l, x - s * l / 2.0, y + c * l / 2.0) };
    format!(r#" FillColor="{}" GradientFillStart="{} {}" GradientFillLength="{}" GradientFillAngle="{}""#, id, n(x), n(y), n(len), n(90.0 - f(&g["a"])))
}
struct Sp<'a> { s: &'a Scene, w: f64, h: f64, out: String }
impl Sp<'_> {
    /// 가운데를 0으로 둔 물건 → 펼침면 자리 (px → pt, 돌림 · 뒤집음)
    fn place(&self, o: &Value, r: [f64; 4]) -> String {
        let (cx, cy, a, fl) = geom::turned(o, r[0], r[1], r[2], r[3]); let (s, c) = a.to_radians().sin_cos(); let k = if fl { -1.0 } else { 1.0 };
        format!("{:.6} {:.6} {:.6} {:.6} {} {}", c * k, s * k, -s, c, n((cx - self.w / 2.0) * PT), n((cy - self.h / 2.0) * PT))
    }
    fn frame(&mut self, d: &mut Doc, tag: &str, o: &Value, kind: &str, at: &str, m: &str, geo: &str, more: &str) {
        let id = d.next(); let nm = st(&o["nm"]); let nm = if nm.is_empty() { kind.to_string() } else { format!("{} · {}", nm, kind) };
        self.out += &format!(r#"<{tag} Self="{id}" Name="{}" ContentType="{}" ItemLayer="uLayer" Visible="true" Locked="false" AppliedObjectStyle="ObjectStyle/$ID/[None]" ItemTransform="{m}"{at}><Properties>{geo}</Properties>{more}</{tag}>"#, x(&nm), if tag == "TextFrame" { "TextType" } else if kind == "그림" { "GraphicType" } else { "Unassigned" });
    }
    fn item(&mut self, d: &mut Doc, o: &Value) {
        let op = if o["op"].is_number() { f(&o["op"]) } else { 1.0 };
        let r = [f(&o["x"]), f(&o["y"]), f(&o["w"]), f(&o["h"])];
        match st(&o["t"]) {
            "r" => {
                let b = arr(&o["b"]); let same = b.len() == 4 && b[0].is_array() && b.iter().all(|x| x == &b[0]);
                let has = o["g"].is_object() || o["f"].is_array();
                if same || has {
                    let (mut at, mut more) = (String::new(), String::new());
                    if o["g"].is_object() { at += &flow(d, &o["g"], [-r[2] / 2.0 * PT, -r[3] / 2.0 * PT, r[2] / 2.0 * PT, r[3] / 2.0 * PT]); more += &alpha("", (f(&o["g"]["from"][1]).max(f(&o["g"]["to"][1]))) * op); }
                    else if has { let c = d.color(st(&o["f"][0])); at += &format!(r#" FillColor="{}""#, c); more += &alpha(if same { "Fill" } else { "" }, f(&o["f"][1]) * op); }
                    else { at += r#" FillColor="Swatch/None""#; }
                    if same { at += &stroke(d, f(&b[0][0]), st(&b[0][1]), st(&b[0][3])); at += r#" StrokeAlignment="InsideAlignment""#; more += &alpha("Stroke", f(&b[0][2]) * op); } else { at += r#" StrokeColor="Swatch/None" StrokeWeight="0""#; }
                    let rad = f(&o["rad"]); if rad > 0.3 { for c in ["TopLeft", "TopRight", "BottomLeft", "BottomRight"] { at += &format!(r#" {c}CornerOption="RoundedCorner" {c}CornerRadius="{}""#, n(rad * PT)); } }
                    let m = self.place(o, r); self.frame(d, "Rectangle", o, "바탕", &at, &m, &points(&rect_d(r[2] * PT, r[3] * PT)), &more);
                }
                if !same { for (i, b) in b.iter().enumerate().filter(|(_, b)| b.is_array()) {
                    let w = f(&b[0]); let h = w / 2.0;
                    let l = match i { 0 => [r[0], r[1] + h, r[2], 0.0], 1 => [r[0] + r[2] - h, r[1], 0.0, r[3]], 2 => [r[0], r[1] + r[3] - h, r[2], 0.0], _ => [r[0] + h, r[1], 0.0, r[3]] };
                    let at = stroke(d, w, st(&b[1]), st(&b[3])); let m = self.place(o, l); let (a, c) = (l[2] / 2.0 * PT, l[3] / 2.0 * PT);
                    self.frame(d, "GraphicLine", o, "선", &format!(r#" FillColor="Swatch/None"{}"#, at), &m, &points(&[Seg::M(-a, -c), Seg::L(a, c)]), &alpha("", f(&b[2]) * op));
                } }
            }
            "t" | "tb" => {
                let tb = o["t"] == "tb";
                let (body, r, base) = if tb { (self.table(d, o), [r[0], r[1], r[2] + 1.0, r[3] + 8.0], 0.0) } else {
                    let ps = paras(o); let many = f(&o["n"]) as usize > ps.len(); let z = ps.first().map(|p| big(p.0)).unwrap_or(12.0); let lh = ps.first().map(|p| p.1).unwrap_or(16.0);
                    let b = d.text(&ps, o["li"] == 1);
                    // 한 줄 글은 글꼴이 조금 달라도 넘치지 않게 넉넉히 (맞춤 방향은 지킴)
                    let more = if many || o["rot"].is_number() { 0.5 } else { (f(&o["tx"][1]) * 1.06 + 2.0 - r[2]).max(0.5) };
                    let x0 = match st(&o["al"]) { "right" => r[0] - more, "center" => r[0] - more / 2.0, _ => r[0] };
                    (b, [x0, r[1], r[2] + more, r[3] + lh * 0.35], lh * 0.5 + z * 0.355)
                };
                let sid = d.story(body); let m = self.place(o, r);
                let ca = if tb { 1.0 } else { arr(&o["ps"]).iter().flat_map(|p| arr(p)).map(|r| if r["ca"].is_number() { f(&r["ca"]) } else { 1.0 }).fold(0.0, f64::max) };
                let ca = if ca > 0.0 { ca } else { 1.0 };
                self.frame(d, "TextFrame", o, if tb { "표" } else { "글" }, &format!(r#" ParentStory="{sid}" PreviousTextFrame="n" NextTextFrame="n" FillColor="Swatch/None" StrokeColor="Swatch/None" StrokeWeight="0""#), &m, &points(&rect_d(r[2] * PT, r[3] * PT)),
                    &format!(r#"{}<TextFramePreference TextColumnCount="1" FirstBaselineOffset="{}" MinimumFirstBaselineOffset="{}" VerticalJustification="TopAlign" AutoSizingType="Off"><Properties><InsetSpacing type="list"><ListItem type="unit">0</ListItem><ListItem type="unit">0</ListItem><ListItem type="unit">0</ListItem><ListItem type="unit">0</ListItem></InsetSpacing></Properties></TextFramePreference>"#, alpha("", ca * op), if tb { "AscentOffset" } else { "FixedHeight" }, n(base * PT)));
            }
            "i" => {
                let Some(Some(p)) = self.s.pics.get(o["n"].as_u64().unwrap_or(0) as usize) else { return };
                let c = &o["clip"]; let c = if c.is_array() { [f(&c[0]), f(&c[1]), f(&c[2]), f(&c[3])] } else { r }; if c[2] <= 0.0 || c[3] <= 0.0 || r[2] <= 0.0 || r[3] <= 0.0 { return; }
                // 틀 = 보이는 자리, 그림 = 틀 안에서 크기와 자리 (그림의 제 크기는 72dpi로 봄)
                let (sx, sy) = (r[2] * PT / p.w as f64, r[3] * PT / p.h as f64); let (tx, ty) = ((r[0] - c[0] - c[2] / 2.0) * PT, (r[1] - c[1] - c[3] / 2.0) * PT);
                let id = d.next(); let b64 = pas_core::b64::encode(&p.data.get()); let k = if p.ext == "png" { "Portable Network Graphics (PNG)" } else { "JPEG" };
                let im = format!(r#"{}<Image Self="{id}" Space="$ID/#Links_RGB" ActualPpi="72 72" EffectivePpi="{} {}" ImageTypeName="$ID/{k}" ItemTransform="{:.6} 0 0 {:.6} {} {}" Visible="true" Name="$ID/"><Properties><Contents><![CDATA[{b64}]]></Contents><GraphicBounds Left="0" Top="0" Right="{}" Bottom="{}"/></Properties></Image>"#, alpha("", op), (72.0 / sx).round() as i64, (72.0 / sy).round() as i64, sx, sy, n(tx), n(ty), p.w, p.h);
                let m = self.place(o, c); self.frame(d, "Rectangle", o, "그림", r#" FillColor="Swatch/None" StrokeColor="Swatch/None" StrokeWeight="0""#, &m, &points(&rect_d(c[2] * PT, c[3] * PT)), &im);
            }
            "v" => {
                let s = geom::path_of(o); if s.len() < 2 { return; } let q = &o["f"]; let k = &o["s"];
                let (mut at, mut more) = (String::new(), String::new());
                if q["g"].is_object() { let b = geom::bounds(&s); let (a, c) = (self.w / 2.0, self.h / 2.0); at += &flow(d, &q["g"], [(b[0] - a) * PT, (b[1] - c) * PT, (b[2] - a) * PT, (b[3] - c) * PT]); more += &alpha("Fill", (f(&q["g"]["from"][1]).max(f(&q["g"]["to"][1]))) * op); }
                // 무늬(빗금)는 인디자인에 같은 것이 없어 옅은 색으로
                else if q.is_object() { let c = d.color(st(&q["c"])); at += &format!(r#" FillColor="{}""#, c); if q["pt"].is_object() { at += r#" FillTint="25""#; } more += &alpha("Fill", f(&q["a"]) * op); } else { at += r#" FillColor="Swatch/None""#; }
                if k.is_object() {
                    let w = f(&k["w"]); at += &stroke(d, w, st(&k["c"]), if arr(&k["d"]).is_empty() { "" } else { "dashed" });
                    let da = arr(&k["d"]); if !da.is_empty() { at += &format!(r#" StrokeDashAndGap="{}""#, da.iter().chain(if da.len() % 2 == 1 { da.iter() } else { [].iter() }).map(|v| n(f(v) * PT)).collect::<Vec<_>>().join(" ")); }
                    if k["cap"] == 1 { at += r#" EndCap="RoundEndCap" EndJoin="RoundEndJoin""#; } else { at += r#" EndCap="ButtEndCap" EndJoin="MiterEndJoin""#; }
                    for (m, t) in [("ms", "LeftLineEnd"), ("me", "RightLineEnd")] { match st(&o[m]) { "" => {} "dot" => at += &format!(r#" {t}="CircleSolidArrowHead""#), "open" => at += &format!(r#" {t}="SimpleArrowHead""#), _ => at += &format!(r#" {t}="TriangleArrowHead""#) } }
                    more += &alpha("Stroke", f(&k["a"]) * op);
                } else { at += r#" StrokeColor="Swatch/None" StrokeWeight="0""#; }
                let g = points(&geom::map(&s, &[PT, 0.0, 0.0, PT, -self.w / 2.0 * PT, -self.h / 2.0 * PT]));
                let tag = if s.len() == 2 && matches!(s[1], Seg::L(..)) { "GraphicLine" } else { "Polygon" };
                self.frame(d, tag, o, "도형", &at, "1 0 0 1 0 0", &g, &more);
            }
            _ => {}
        }
    }
    fn table(&mut self, d: &mut Doc, o: &Value) -> String {
        let (cols, rows) = (arr(&o["cols"]), arr(&o["rows"])); let id = d.next();
        let mut s = format!(r#"<ParagraphStyleRange AppliedParagraphStyle="ParagraphStyle/$ID/NormalParagraphStyle"><CharacterStyleRange AppliedCharacterStyle="CharacterStyle/$ID/[No character style]"><Table Self="{id}" HeaderRowCount="0" FooterRowCount="0" BodyRowCount="{}" ColumnCount="{}" AppliedTableStyle="TableStyle/$ID/[Basic Table]" TableDirection="LeftToRightDirection" SpaceBefore="0" SpaceAfter="0">"#, rows.len(), cols.len());
        for (i, h) in rows.iter().enumerate() { s += &format!(r#"<Row Self="{id}Row{i}" Name="{i}" SingleRowHeight="{h}" MinimumHeight="{h}" AutoGrow="true"/>"#, h = n(f(h) * PT)); }
        for (i, w) in cols.iter().enumerate() { s += &format!(r#"<Column Self="{id}Column{i}" Name="{i}" SingleColumnWidth="{}"/>"#, n(f(w) * PT)); }
        for (i, c) in arr(&o["cells"]).iter().enumerate() {
            let lh = f(&c["lh"]); let al = st(&c["al"]); let ps: Vec<(&[Value], f64, &str, f64)> = arr(&c["ps"]).iter().map(|p| (arr(p), lh, al, 0.0)).collect(); let t = d.text(&ps, false);
            let pad = arr(&c["pad"]); let pd = |i: usize| n(pad.get(i).map(f).unwrap_or(0.0) * PT); let b = arr(&c["b"]); let mut at = String::new();
            for (j, e) in ["Top", "Right", "Bottom", "Left"].iter().enumerate() { match b.get(j).filter(|b| b.is_array()) { Some(q) => { let k = d.color(st(&q[1])); at += &format!(r#" {e}EdgeStrokeWeight="{}" {e}EdgeStrokeColor="{}" {e}EdgeStrokeType="StrokeStyle/$ID/{}""#, n(f(&q[0]) * PT), k, match st(&q[3]) { "dashed" => "Dashed", "dotted" => "Canned Dotted", _ => "Solid" }); } None => at += &format!(r#" {e}EdgeStrokeWeight="0""#) } }
            if c["f"].is_array() { let k = d.color(st(&c["f"][0])); at += &format!(r#" FillColor="{}" FillTint="{}""#, k, n(f(&c["f"][1]) * 100.0)); }
            let g = |k: &str, z: u64| c[k].as_u64().unwrap_or(z);
            s += &format!(r#"<Cell Self="{id}i{i}" Name="{}:{}" RowSpan="{}" ColumnSpan="{}" AppliedCellStyle="CellStyle/$ID/[None]" TextTopInset="{}" TextRightInset="{}" TextBottomInset="{}" TextLeftInset="{}" VerticalJustification="{}"{at}>{t}</Cell>"#, g("c", 0), g("r", 0), g("rs", 1).max(1), g("cs", 1).max(1), pd(0), pd(1), pd(2), pd(3), match st(&c["va"]) { "middle" => "CenterAlign", "bottom" => "BottomAlign", _ => "TopAlign" });
        }
        s + "</Table></CharacterStyleRange></ParagraphStyleRange>"
    }
}
pub fn write(s: &Scene, out: &mut dyn std::io::Write) -> Result<(), String> {
    let p0 = s.pages.first().ok_or("내보낼 페이지가 없습니다")?;
    let (w, h) = (f(&p0["w"]), f(&p0["h"])); let (pw, ph) = (n(w * PT), n(h * PT));
    let mut d = Doc::default(); let mut spreads = vec![]; let (tmp, all) = (Spool::new(), s.pages.len()); // 페이지마다 그림이 글로 들어 있어 커짐 → 임시 파일에
    for (i, pg) in s.pages.iter().enumerate() {
        crate::cdp::step(&format!("페이지 쓰는 중 {}/{}", i + 1, all), i + 1, all)?;
        let mut sp = Sp { s, w: f(&pg["w"]), h: f(&pg["h"]), out: String::new() };
        for o in arr(&pg["items"]) { sp.item(&mut d, o); }
        let (a, b) = (sp.w * PT, sp.h * PT); let (sid, pid) = (format!("uSp{}", i + 1), format!("uPg{}", i + 1));
        let t = Raw::Mem(format!(r#"{HD}<idPkg:Spread {NS}><Spread Self="{sid}" FlattenerOverride="Default" ShowMasterItems="true" PageCount="1" BindingLocation="0" AllowPageShuffle="true" ItemTransform="1 0 0 1 0 {}" PageTransitionType="None"><Page Self="{pid}" Name="{}" AppliedMaster="n" GeometricBounds="0 0 {} {}" ItemTransform="1 0 0 1 {} {}" OverrideList="" TabOrder="" GridStartingPoint="TopOutside" UseMasterGrid="true"><MarginPreference ColumnCount="1" ColumnGutter="12" Top="0" Bottom="0" Left="0" Right="0" ColumnDirection="Horizontal" ColumnsPositions="0 {}"/></Page>{}</Spread></idPkg:Spread>"#, n(i as f64 * (b + 72.0)), i + 1, n(b), n(a), n(-a / 2.0), n(-b / 2.0), n(a), sp.out).into_bytes()); spreads.push((sid, match &tmp { Some(a) => a.keep(t), None => t }));
    }
    let mut z = ZipW::new(out);
    z.add("mimetype", b"application/vnd.adobe.indesign-idml-package", true);
    z.add("META-INF/container.xml", format!(r#"{HD}<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container" version="1.0"><rootfiles><rootfile full-path="designmap.xml" media-type="text/xml"/></rootfiles></container>"#).as_bytes(), false);
    let list: String = d.stories.iter().map(|s| s.0.as_str()).collect::<Vec<_>>().join(" ");
    let mut m = format!(r#"{HD}<?aid style="50" type="document" readerVersion="6.0" featureSet="257" product="15.0(1)" ?><Document {NS} Self="d" StoryList="{list}" Name="{}" ZeroPoint="0 0" ActiveLayer="uLayer" CMYKProfile="$ID/" RGBProfile="sRGB IEC61966-2.1" SolidColorIntent="UseColorSettings" AfterBlendingIntent="UseColorSettings" DefaultImageIntent="UseColorSettings" RGBPolicy="PreserveEmbeddedProfiles" CMYKPolicy="CombinationOfPreserveAndSafeCmyk" AccurateLABSpots="false"><Language Self="Language/$ID/ko_KR" Name="$ID/ko_KR" SingleQuotes="&#8216;&#8217;" DoubleQuotes="&#8220;&#8221;" PrimaryLanguageName="$ID/ko" SublanguageName="$ID/" Id="1042" HyphenationVendor="" SpellingVendor=""/><idPkg:Graphic src="Resources/Graphic.xml"/><idPkg:Fonts src="Resources/Fonts.xml"/><idPkg:Styles src="Resources/Styles.xml"/><idPkg:Preferences src="Resources/Preferences.xml"/><Layer Self="uLayer" Name="PAS" Visible="true" Locked="false" IgnoreWrap="false" ShowGuides="true" LockGuides="false" UI="true" Expendable="true" Printable="true"><Properties><LayerColor type="enumeration">LightBlue</LayerColor></Properties></Layer>"#, x(&s.title));
    for (id, _) in &spreads { m += &format!(r#"<idPkg:Spread src="Spreads/Spread_{id}.xml"/>"#); }
    m += &format!(r#"<Section Self="uSec" Length="{}" Name="" ContinueNumbering="true" IncludeSectionPrefix="false" Marker="" PageStart="uPg1" SectionPrefix=""><Properties><PageNumberStyle type="enumeration">Arabic</PageNumberStyle></Properties></Section><idPkg:BackingStory src="XML/BackingStory.xml"/>"#, spreads.len());
    for (id, _) in &d.stories { m += &format!(r#"<idPkg:Story src="Stories/Story_{id}.xml"/>"#); }
    z.add("designmap.xml", (m + "</Document>").as_bytes(), false);
    let mut g = format!(r#"{HD}<idPkg:Graphic {NS}><Color Self="Color/Black" Model="Process" Space="CMYK" ColorValue="0 0 0 100" ColorOverride="Specialblack" Name="Black" ColorEditable="false" ColorRemovable="false" Visible="true"/><Color Self="Color/Paper" Model="Process" Space="CMYK" ColorValue="0 0 0 0" ColorOverride="Specialpaper" Name="Paper" ColorEditable="true" ColorRemovable="false" Visible="true"/>"#);
    for c in &d.colors { let v = |i: usize| u8::from_str_radix(&c[i..i + 2], 16).unwrap_or(0); g += &format!(r#"<Color Self="Color/c_{c}" Model="Process" Space="RGB" ColorValue="{r} {gg} {b}" ColorOverride="Normal" Name="R={r} G={gg} B={b}" ColorEditable="true" ColorRemovable="true" Visible="true"/>"#, r = v(0), gg = v(2), b = v(4)); }
    g += r#"<Swatch Self="Swatch/None" Name="None" ColorEditable="false" ColorRemovable="false" Visible="true"/>"#; for x in &d.grads { g += x; }
    for t in ["Solid", "Dashed", "Canned Dotted"] { g += &format!(r#"<StrokeStyle Self="StrokeStyle/$ID/{t}" Name="$ID/{t}"/>"#); }
    z.add("Resources/Graphic.xml", (g + "</idPkg:Graphic>").as_bytes(), false);
    let mut t = format!("{HD}<idPkg:Fonts {NS}>"); let mut by: std::collections::BTreeMap<&str, Vec<&str>> = Default::default(); for (a, b) in &d.fonts { by.entry(a).or_default().push(b); }
    for (i, (fam, ss)) in by.iter().enumerate() { t += &format!(r#"<FontFamily Self="uF{i}" Name="{}">"#, x(fam)); for s in ss { t += &format!(r#"<Font Self="uF{i}Fontn{fam} {s}" FontFamily="{fam}" Name="{fam} {s}" PostScriptName="{}-{}" Status="Installed" FontStyleName="{s}" FontType="OpenTypeCFF" WritingScript="0" FullName="{fam} {s}" FullNameNative="{fam} {s}" FontStyleNameNative="{s}" PlatformName="$ID/" Version=""/>"#, x(&fam.replace(' ', "")), s.replace(' ', ""), fam = x(fam)); } t += "</FontFamily>"; }
    z.add("Resources/Fonts.xml", (t + "</idPkg:Fonts>").as_bytes(), false);
    z.add("Resources/Styles.xml", format!(r#"{HD}<idPkg:Styles {NS}><RootCharacterStyleGroup Self="uRc"><CharacterStyle Self="CharacterStyle/$ID/[No character style]" Imported="false" Name="$ID/[No character style]"/></RootCharacterStyleGroup><RootParagraphStyleGroup Self="uRp"><ParagraphStyle Self="ParagraphStyle/$ID/[No paragraph style]" Name="$ID/[No paragraph style]" Imported="false" FillColor="Color/Black" FontStyle="Regular" PointSize="10" AppliedLanguage="$ID/ko_KR" Hyphenation="false" Composer="HL Composer"><Properties><Leading type="enumeration">Auto</Leading><AppliedFont type="string">Pretendard</AppliedFont></Properties></ParagraphStyle><ParagraphStyle Self="ParagraphStyle/$ID/NormalParagraphStyle" Name="$ID/NormalParagraphStyle" Imported="false" NextStyle="ParagraphStyle/$ID/NormalParagraphStyle" Hyphenation="false"><Properties><BasedOn type="string">$ID/[No paragraph style]</BasedOn></Properties></ParagraphStyle></RootParagraphStyleGroup><RootCellStyleGroup Self="uRe"><CellStyle Self="CellStyle/$ID/[None]" AppliedParagraphStyle="ParagraphStyle/$ID/[No paragraph style]" Name="$ID/[None]"/></RootCellStyleGroup><RootTableStyleGroup Self="uRt"><TableStyle Self="TableStyle/$ID/[Basic Table]" Name="$ID/[Basic Table]"/></RootTableStyleGroup><RootObjectStyleGroup Self="uRo"><ObjectStyle Self="ObjectStyle/$ID/[None]" Name="$ID/[None]" AppliedParagraphStyle="ParagraphStyle/$ID/[No paragraph style]" FillColor="Swatch/None" StrokeWeight="0" StrokeColor="Swatch/None"/></RootObjectStyleGroup></idPkg:Styles>"#).as_bytes(), false);
    z.add("Resources/Preferences.xml", format!(r#"{HD}<idPkg:Preferences {NS}><DocumentPreference PageHeight="{ph}" PageWidth="{pw}" PagesPerDocument="{}" FacingPages="false" DocumentBleedTopOffset="0" DocumentBleedBottomOffset="0" DocumentBleedInsideOrLeftOffset="0" DocumentBleedOutsideOrRightOffset="0" PageOrientation="{}" PageBinding="LeftToRight" AllowPageShuffle="true" MasterTextFrame="false"/><ViewPreference HorizontalMeasurementUnits="Millimeters" VerticalMeasurementUnits="Millimeters" RulerOrigin="PageOrigin"/></idPkg:Preferences>"#, s.pages.len(), if w > h { "Landscape" } else { "Portrait" }).as_bytes(), false);
    for (id, t) in &spreads { z.ok().map_err(super::unwritten)?; crate::cdp::step("파일로 묶는 중", 0, 0)?; z.add(&format!("Spreads/Spread_{}.xml", id), &t.get(), false); }
    for (id, t) in &d.stories { z.add(&format!("Stories/Story_{}.xml", id), t.as_bytes(), false); }
    z.add("XML/BackingStory.xml", format!(r#"{HD}<idPkg:BackingStory {NS}><XmlStory Self="uBack" AppliedTOCStyle="n" TrackChanges="false" StoryTitle="$ID/" AppliedNamedGrid="n"/></idPkg:BackingStory>"#).as_bytes(), false);
    z.done().map_err(super::unwritten)
}
