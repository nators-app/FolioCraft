//! PDF 쓰기 — 화면이 읽은 그림 차례(walk_pdf.js)를 그대로 PDF로. 브라우저를 켜지 않음.
//! 글자는 글자로(글꼴 조각 + 뜻), JPEG는 다시 누르지 않고 그대로, 용지 밖은 자르거나(걸친 것) 넣지 않음(완전히 밖)
use super::geom::{self, Mx, Seg};
use super::pdffont::Sub;
use super::pdfobj::{fix, num, text, uri, Pdf};
use super::{arr, f, st, Pic, Scene};
use pas_calc::glyph::{Book, Cmd, Face};
use pas_core::outlay::{lay, Lay};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

const MM: f64 = 72.0 / 25.4;
const ID: Mx = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

type Box4 = [f64; 4]; // 왼쪽 위 오른쪽 아래
fn meet(a: Box4, b: Box4) -> Box4 { [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])] }
fn empty(a: Box4) -> bool { a[2] - a[0] <= 1e-6 || a[3] - a[1] <= 1e-6 }
fn around(m: &Mx, r: Box4) -> Box4 { let p = [(r[0], r[1]), (r[2], r[1]), (r[2], r[3]), (r[0], r[3])].map(|(x, y)| geom::ap(m, x, y)); p.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]) }
pub(super) fn inv(m: &Mx) -> Option<Mx> { let d = m[0] * m[3] - m[1] * m[2]; if d.abs() < 1e-12 { return None; } Some([m[3] / d, -m[1] / d, -m[2] / d, m[0] / d, (m[2] * m[5] - m[3] * m[4]) / d, (m[1] * m[4] - m[0] * m[5]) / d]) }
fn cm(m: &Mx) -> String { m.iter().map(|v| fix(*v, 6)).collect::<Vec<_>>().join(" ") + " cm\n" }
fn path(s: &[Seg]) -> String {
    let n = |v: f64| fix(v, 3); let mut o = String::new();
    for s in s { match *s { Seg::M(x, y) => o += &format!("{} {} m\n", n(x), n(y)), Seg::L(x, y) => o += &format!("{} {} l\n", n(x), n(y)), Seg::C(a, b, c, d, e, g) => o += &format!("{} {} {} {} {} {} c\n", n(a), n(b), n(c), n(d), n(e), n(g)), Seg::Z => o += "h\n" } }
    o
}
fn rgb(c: &str) -> [f64; 3] { let v = u32::from_str_radix(c.trim_start_matches('#').get(..6).unwrap_or("000000"), 16).unwrap_or(0); [(v >> 16) as f64 / 255.0, ((v >> 8) & 255) as f64 / 255.0, (v & 255) as f64 / 255.0] }
fn ink(c: &str, op: &str) -> String { let c = rgb(c); if c[0] == c[1] && c[1] == c[2] { format!("{} {}\n", fix(c[0], 4), if op == "rg" { "g" } else { "G" }) } else { format!("{} {} {} {}\n", fix(c[0], 4), fix(c[1], 4), fix(c[2], 4), op) } }
/// 곧은 네모 하나인가 (그러면 그 안에 다 들어오는 것은 오릴 필요가 없음)
fn plain(s: &[Seg]) -> bool { s.len() == 5 && s[4] == Seg::Z && s[..4].windows(2).all(|w| match (w[0], w[1]) { (Seg::M(a, b) | Seg::L(a, b), Seg::L(c, d)) => (a - c).abs() < 1e-6 || (b - d).abs() < 1e-6, _ => false }) }
fn alpha(v: &Value) -> f64 { v.as_f64().unwrap_or(1.0).clamp(0.0, 1.0) }

/// 그리는 글 한 덩어리 (페이지 하나 또는 묶음 하나) — 쓴 자원만 적음
#[derive(Default)]
struct Buf { s: Vec<u8>, res: BTreeMap<(&'static str, String), usize>, cl: Option<Vec<u64>>, group: Option<Value> }
impl Buf { fn w(&mut self, t: &str) { self.s.extend(t.bytes()); } }
struct Clip { s: Vec<Seg>, b: Box4, eo: bool, plain: bool }

struct Pen<'a> {
    p: Pdf<'a>, pics: &'a [Option<Pic>], book: Book, fonts: HashMap<usize, Vec<Sub>>, gs: HashMap<String, usize>, im: HashMap<(u64, [u32; 4]), (usize, Mx)>, had: HashMap<(usize, [u64; 4]), (usize, Mx)>, need: Vec<f64>, dpi: f64,
    buf: Vec<Buf>, clips: Vec<Clip>, area: Box4, notes: Vec<String>, marks: Vec<(u8, String, usize)>, links: Vec<Vec<(Box4, String)>>, lost: usize,
}
fn rect(x: f64, y: f64, w: f64, h: f64) -> String { format!("{} {} {} {} re\n", num(x), num(y), num(w), num(h)) }
impl Pen<'_> {
    fn b(&mut self) -> &mut Buf { self.buf.last_mut().expect("그릴 자리") }
    fn note(&mut self, t: &str) { if !self.notes.iter().any(|x| x == t) { self.notes.push(t.into()); } }
    fn res(&mut self, kind: &'static str, pre: &str, id: usize) -> String { let n = format!("{}{}", pre, id); self.b().res.insert((kind, n.clone()), id); n }
    /// 비침 · 섞기 상태
    fn state(&mut self, d: String) { let id = match self.gs.get(&d) { Some(i) => *i, None => { let i = self.p.add(format!("<</Type/ExtGState{}>>", d)); self.gs.insert(d, i); i } }; let n = self.res("ExtGState", "G", id); self.b().w(&format!("/{} gs\n", n)); }
    fn fade(&mut self, a: f64, s: f64) { if a < 0.9995 || s < 0.9995 { self.state(format!("/ca {}/CA {}", fix(a, 3), fix(s, 3))); } }
    fn dict(res: &BTreeMap<(&'static str, String), usize>) -> String { let mut m: BTreeMap<&str, String> = BTreeMap::new(); for ((k, n), id) in res { *m.entry(k).or_default() += &format!("/{} {} 0 R", n, id); } m.iter().map(|(k, v)| format!("/{}<<{}>>", k, v)).collect() }

    /// 오려 내는 모양을 맞춤. 돌려줌: 그릴 것이 남는가
    fn clip(&mut self, o: &Value, bb: Box4) -> bool {
        let mut l = vec![]; let mut left = meet(bb, self.area); if empty(left) { return false; }
        for i in arr(&o["cl"]) { let i = i.as_u64().unwrap_or(0) as usize; let Some(c) = self.clips.get(i) else { continue }; left = meet(left, c.b); if empty(left) { return false; }
            if !c.plain || bb[0] < c.b[0] - 1e-3 || bb[1] < c.b[1] - 1e-3 || bb[2] > c.b[2] + 1e-3 || bb[3] > c.b[3] + 1e-3 { l.push(i as u64); } }
        if self.b().cl.as_ref() == Some(&l) { return true; }
        let mut t = String::new(); if self.b().cl.is_some() { t += "Q\n"; } t += "q\n";
        for i in &l { let c = &self.clips[*i as usize]; t += &path(&c.s); t += if c.eo { "W* n\n" } else { "W n\n" }; }
        let b = self.b(); b.w(&t); b.cl = Some(l); true
    }
    /// 물건 쪽 자리에서 본 오림 모양들의 테두리 (q = 페이지 → 물건)
    fn inner(&self, o: &Value, q: &Mx) -> Box4 { arr(&o["cl"]).iter().filter_map(|i| self.clips.get(i.as_u64()? as usize)).fold([f64::MIN, f64::MIN, f64::MAX, f64::MAX], |b, c| meet(b, geom::bounds(&geom::map(&c.s, q)))) }
    fn close(&mut self) { let b = self.b(); if b.cl.take().is_some() { b.w("Q\n"); } }
    fn form(&mut self, b: Buf, group: &str) -> usize { let a = self.area; let r = Self::dict(&b.res); self.p.stream(&format!("/Type/XObject/Subtype/Form/BBox[{} {} {} {}]/Resources<<{}>>{}", num(a[0]), num(a[1]), num(a[2]), num(a[3]), r, group), &b.s, true) }
    fn group_end(&mut self) {
        if self.buf.len() < 2 { return; } self.close(); let mut b = self.buf.pop().expect("묶음"); let g = b.group.take().unwrap_or(Value::Null); if b.s.is_empty() { return; }
        let x = self.form(b, "/Group<</S/Transparency/CS/DeviceRGB>>"); self.close(); let n = self.res("XObject", "X", x);
        let bm = match st(&g["bm"]) { "" => String::new(), m => format!("/BM/{}", m.split('-').map(|w| { let mut c = w.chars(); c.next().map(|x| x.to_ascii_uppercase().to_string() + c.as_str()).unwrap_or_default() }).collect::<String>()) };
        self.b().w("q\n"); let a = alpha(&g["op"]); self.state(format!("/ca {}/CA {}{}", fix(a, 3), fix(a, 3), bm)); self.b().w(&format!("/{} Do\nQ\n", n));
    }

    fn func(&mut self, l: &[(f64, Vec<f64>)]) -> usize {
        let v = |c: &[f64]| c.iter().map(|x| fix(*x, 4)).collect::<Vec<_>>().join(" "); let mut p: Vec<(f64, String)> = vec![];
        for w in l.windows(2) { if w[1].0 - w[0].0 < 1e-7 { continue; } p.push((w[1].0, format!("<</FunctionType 2/Domain[0 1]/C0[{}]/C1[{}]/N 1>>", v(&w[0].1), v(&w[1].1)))); }
        if p.is_empty() { let c = v(&l[l.len() - 1].1); return self.p.add(format!("<</FunctionType 2/Domain[0 1]/C0[{c}]/C1[{c}]/N 1>>")); }
        if p.len() == 1 { return self.p.add(p.remove(0).1); }
        let b = p[..p.len() - 1].iter().map(|x| fix(x.0, 6)).collect::<Vec<_>>().join(" ");
        self.p.add(format!("<</FunctionType 3/Domain[0 1]/Functions[{}]/Bounds[{}]/Encode[{}]>>", p.iter().map(|x| x.1.as_str()).collect::<String>(), b, "0 1 ".repeat(p.len()).trim_end()))
    }
    /// 그라데이션을 지금 오린 자리에 채움
    fn grad(&mut self, g: &Value) {
        let mut s: Vec<(f64, [f64; 3], f64)> = arr(&g["st"]).iter().map(|q| (f(&q[0]), rgb(st(&q[1])), f(&q[2]))).collect(); let mut p: Vec<f64> = arr(&g["p"]).iter().map(f).collect(); let ax = st(&g["k"]) == "l"; if s.is_empty() || p.len() < if ax { 4 } else { 6 } { return; }
        let mix = |a: &(f64, [f64; 3], f64), b: &(f64, [f64; 3], f64), t: f64| { let k = (t - a.0) / (b.0 - a.0).max(1e-9); (t, [0, 1, 2].map(|i| a.1[i] + (b.1[i] - a.1[i]) * k), a.2 + (b.2 - a.2) * k) };
        if !ax { while s.len() > 1 && s[1].0 <= 0.0 { s.remove(0); } if s.len() > 1 && s[0].0 < 0.0 { s[0] = mix(&s[0], &s[1], 0.0); } } // 동그란 것은 가운데보다 안쪽이 없음
        let (a, b) = (if ax { s[0].0 } else { s[0].0.clamp(0.0, 1.0) }, s[s.len() - 1].0); let d = if b - a > 1e-6 { b - a } else { 1e-6 };
        if ax { let (x, y) = (p[2] - p[0], p[3] - p[1]); p = vec![p[0] + x * a, p[1] + y * a, p[0] + x * b, p[1] + y * b]; } else { let (x, y, r) = (p[3] - p[0], p[4] - p[1], p[5] - p[2]); p = vec![p[0] + x * a, p[1] + y * a, p[2] + r * a, p[0] + x * b, p[1] + y * b, p[2] + r * b]; }
        if b - a <= 1e-6 { if ax { p[2] += 1e-3; } else { p[5] += 1e-3; } }
        for q in &mut s { q.0 = (q.0 - a) / d; } if let Some(l) = s.last_mut() { l.0 = 1.0; }
        let (ty, co) = (if ax { 2 } else { 3 }, p.iter().map(|v| fix(*v, 4)).collect::<Vec<_>>().join(" "));
        let fc = self.func(&s.iter().map(|q| (q.0, q.1.to_vec())).collect::<Vec<_>>()); let sh = self.p.add(format!("<</ShadingType {ty}/ColorSpace/DeviceRGB/Coords[{co}]/Function {fc} 0 R/Extend[true true]>>"));
        let same = s.iter().all(|q| (q.2 - s[0].2).abs() < 0.002);
        if same { self.fade(s[0].2, 1.0); } else {
            let fa = self.func(&s.iter().map(|q| (q.0, vec![q.2])).collect::<Vec<_>>()); let sa = self.p.add(format!("<</ShadingType {ty}/ColorSpace/DeviceGray/Coords[{co}]/Function {fa} 0 R/Extend[true true]>>"));
            let mut m = Buf::default(); m.res.insert(("Shading", "S".into()), sa); m.w("/S sh"); let r = Self::dict(&m.res);
            let x = self.p.stream(&format!("/Type/XObject/Subtype/Form/BBox[-1000000 -1000000 1000000 1000000]/Resources<<{}>>/Group<</S/Transparency/CS/DeviceGray>>", r), &m.s, true); self.state(format!("/SMask<</S/Luminosity/G {} 0 R>>", x));
        }
        let n = self.res("Shading", "S", sh); self.b().w(&format!("/{} sh\n", n));
    }
    /// 앞서 q로 열고 오려 둔 자리를 그라데이션으로 채우고 닫음
    fn wash(&mut self, g: &Value) { if !g["m"].is_null() { let t = cm(&geom::mx(&g["m"])); self.b().w(&t); } self.grad(g); self.b().w("Q\n"); }
    /// 무늬: 칸마다 되풀이 (끝에서 끝까지 가는 줄은 이음매가 없게 긴 줄 하나로)
    fn pattern(&mut self, pt: &Value, bb: Box4) {
        let (w, h, m) = (f(&pt["w"]), f(&pt["h"]), geom::mx(&pt["m"])); let Some(i) = inv(&m) else { return }; let a = around(&i, bb); if w <= 0.0 || h <= 0.0 { return; }
        let (c0, c1, r0, r1) = ((a[0] / w).floor() as i64 - 1, (a[2] / w).ceil() as i64 + 1, (a[1] / h).floor() as i64 - 1, (a[3] / h).ceil() as i64 + 1);
        if (c1 - c0).saturating_mul(r1 - r0) > 60_000 { self.note("너무 촘촘한 무늬 하나를 빼고 넣었습니다"); return; }
        self.b().w(&cm(&m));
        for it in arr(&pt["it"]) {
            let s = geom::map(&geom::parse(st(&it["d"])), &geom::mx(&it["m"])); let e = geom::bounds(&s); let (fl, sk) = (&it["f"], &it["s"]); let mut t = String::new(); let mut all = false;
            if fl.is_object() && plain(&s) && e[0] <= 0.01 && e[1] <= 0.01 && e[2] >= w - 0.01 && e[3] >= h - 0.01 { t += &path(&geom::parse(&format!("M{} {}H{}V{}H{}Z", a[0], a[1], a[2], a[3], a[0]))); all = true; }
            // 끝까지 가는 줄: 칸 안에 드는 굵기만큼 긴 띠로 (칸 밖으로 나간 반쪽은 화면에서도 안 보임)
            let g = if sk.is_object() { f(&sk["w"]) / 2.0 } else { 0.0 }; let line = !fl.is_object() && s.len() == 2; let mut band = false;
            if line && (e[2] - e[0]).abs() < 1e-6 && e[1] <= 0.01 && e[3] >= h - 0.01 { let (x, y) = ((e[0] - g).max(0.0), (e[0] + g).min(w)); if y > x { for c in c0..=c1 { t += &rect(x + c as f64 * w, a[1] - h, y - x, a[3] - a[1] + 2.0 * h); } } band = true; }
            else if line && (e[3] - e[1]).abs() < 1e-6 && e[0] <= 0.01 && e[2] >= w - 0.01 { let (x, y) = ((e[1] - g).max(0.0), (e[1] + g).min(h)); if y > x { for r in r0..=r1 { t += &rect(a[0] - w, x + r as f64 * h, a[2] - a[0] + 2.0 * w, y - x); } } band = true; }
            self.b().w("q\n"); self.fade(alpha(&fl["a"]), alpha(&sk["a"])); let mut op = "n\n"; let mut head = String::new();
            if band { self.fade(alpha(&sk["a"]), 1.0); head = ink(st(&sk["c"]), "rg"); op = "f\n"; } else {
                if fl.is_object() { head += &ink(st(&fl["c"]), "rg"); op = "f\n"; }
                if sk.is_object() { head += &format!("{}{} w {} J\n", ink(st(&sk["c"]), "RG"), num(f(&sk["w"])), sk["cap"].as_u64().unwrap_or(0)); op = if fl.is_object() { "B\n" } else { "S\n" }; }
            }
            if !all && !band {
                let over = e[0] - g < -0.01 || e[1] - g < -0.01 || e[2] + g > w + 0.01 || e[3] + g > h + 0.01;
                for r in r0..=r1 { for c in c0..=c1 { let (x, y) = (c as f64 * w, r as f64 * h); let d = path(&geom::map(&s, &[1.0, 0.0, 0.0, 1.0, x, y])); if over { t += &format!("q {}W n\n{d}{op}Q\n", rect(x, y, w, h)); } else { t += &d; } } }
                if over { op = ""; }
            }
            t = head + &t;
            self.b().w(&(t + op + "Q\n"));
        }
    }
    fn shape(&mut self, o: &Value) {
        let m = geom::mx(&o["m"]); let s = geom::parse(st(&o["d"])); if s.len() < 2 { return; }
        let (fl, sk) = (&o["f"], &o["s"]); let e = geom::bounds(&s); let w = if sk.is_object() { f(&sk["w"]) } else { 0.0 }; let g = w / 2.0 * if sk["join"].is_null() && s.len() > 3 { f(&sk["ml"]).max(1.0) } else { 1.42 };
        let bb = around(&m, [e[0] - g, e[1] - g, e[2] + g, e[3] + g]); if !self.clip(o, bb) { return; }
        let page = if o["m"].is_null() { None } else { Some(cm(&m)) }; let eo = o["eo"] == 1; let d = path(&s);
        if fl["g"].is_object() || fl["pt"].is_object() {
            self.b().w("q\n"); if let Some(c) = &page { self.b().w(c); } self.b().w(&(d.clone() + if eo { "W* n\n" } else { "W n\n" }));
            if fl["g"].is_object() { self.wash(&fl["g"]); } else { self.pattern(&fl["pt"], e); self.b().w("Q\n"); }
            if !sk.is_object() { return; }
        }
        let solid = fl["c"].is_string() && fl["g"].is_null(); let (fa, sa) = (if solid { alpha(&fl["a"]) } else { 1.0 }, if sk.is_object() { alpha(&sk["a"]) } else { 1.0 }); if !solid && !sk.is_object() { return; }
        let need = page.is_some() || fa < 0.9995 || sa < 0.9995 || sk.is_object(); if need { self.b().w("q\n"); } if let Some(c) = &page { self.b().w(c); }
        self.fade(fa, sa); let mut t = String::new();
        if solid { t += &ink(st(&fl["c"]), "rg"); }
        if sk.is_object() { let c = if sk["g"].is_object() { self.note("그라데이션을 입힌 선은 첫 색으로 그렸습니다"); st(&sk["g"]["st"][0][1]).to_string() } else { st(&sk["c"]).to_string() };
            t += &format!("{}{} w\n", ink(&c, "RG"), num(w)); if let Some(c) = sk["cap"].as_u64() { t += &format!("{} J\n", c); } if let Some(j) = sk["join"].as_u64() { t += &format!("{} j\n", j); } else if sk["ml"].is_number() { t += &format!("{} M\n", num(f(&sk["ml"]).max(1.0))); }
            if !arr(&sk["d"]).is_empty() { t += &format!("[{}] {} d\n", arr(&sk["d"]).iter().map(|v| num(f(v).max(0.0))).collect::<Vec<_>>().join(" "), num(f(&sk["o"]))); } }
        // 채움과 선이 겹치는 반쪽까지 비치지 않게 칠과 선을 따로
        if solid && sk.is_object() { t += &format!("{d}{}{d}S\n", if eo { "f*\n" } else { "f\n" }); } else { t += &d; t += if solid { if eo { "f*\n" } else { "f\n" } } else { "S\n" }; }
        if need { t += "Q\n"; } self.b().w(&t);
    }

    /// 그림 자료를 한 번만 넣음 → (번호, 바로 세우는 자리표)
    /// see = 보이는 자리(세운 그림의 0~1). 가려져 안 보이는 데가 있으면 보이는 만큼만 잘라 넣음 (잘라 낸 데가 파일에 남지 않게)
    fn picture(&mut self, no: usize, see: Box4) -> Option<(usize, Mx)> {
        let had = (no, see.map(f64::to_bits)); if let Some(r) = self.had.get(&had) { return Some(*r); }
        let pics = self.pics; let pc = pics.get(no)?.as_ref()?; let data = pc.data.get(); // 이 그림만 꺼냄
        let key = data.iter().fold(0xcbf29ce484222325u64 ^ data.len() as u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3));
        use image::{metadata::Orientation as T, ImageDecoder};
            let cur = std::io::Cursor::new(&data[..]); let jpg = pc.ext == "jpg";
            let (icc, turn) = if jpg { let mut d = image::codecs::jpeg::JpegDecoder::new(cur).ok()?; (d.icc_profile().ok().flatten(), d.orientation().unwrap_or(T::NoTransforms)) } else { let mut d = image::codecs::png::PngDecoder::new(cur).ok()?; (d.icc_profile().ok().flatten(), T::NoTransforms) };
            let k = if self.dpi > 0.0 { (self.need.get(no).copied().unwrap_or(1.0) * self.dpi / 96.0).min(1.0) } else { 1.0 };
            let (w, h) = (pc.w, pc.h); let space = |p: &mut Pdf, n: usize| { let plain = ["", "/DeviceGray", "", "/DeviceRGB", "/DeviceCMYK"][n]; match &icc { Some(c) if c.len() > 128 && !c.windows(4).any(|w| w == b"sRGB") && c.get(16..20) == Some(match n { 1 => &b"GRAY"[..], 3 => b"RGB ", _ => b"CMYK" }) => { let i = p.stream(&format!("/N {}/Alternate{}", n, plain), c, true); format!("[/ICCBased {} 0 R]", i) } _ => plain.to_string() } };
            let m: Mx = match turn { T::Rotate90 => [0.0, 1.0, -1.0, 0.0, 1.0, 0.0], T::Rotate180 => [-1.0, 0.0, 0.0, -1.0, 1.0, 1.0], T::Rotate270 => [0.0, -1.0, 1.0, 0.0, 0.0, 1.0], T::FlipHorizontal => [-1.0, 0.0, 0.0, 1.0, 1.0, 0.0], T::FlipVertical => [1.0, 0.0, 0.0, -1.0, 0.0, 1.0], T::Rotate90FlipH => [0.0, 1.0, 1.0, 0.0, 0.0, 0.0], T::Rotate270FlipH => [0.0, -1.0, -1.0, 0.0, 1.0, 1.0], _ => ID };
        let v = around(&inv(&m)?, see); let (pw, ph) = (w as f64, h as f64); let c = [(v[0] * pw - 1.0).floor().max(0.0), (v[1] * ph - 1.0).floor().max(0.0), (v[2] * pw + 1.0).ceil().min(pw), (v[3] * ph + 1.0).ceil().min(ph)];
        let cut = c[2] > c[0] && c[3] > c[1] && (c[0].max(pw - c[2]) > pw * 0.01 || c[1].max(ph - c[3]) > ph * 0.01); let c = if cut { c } else { [0.0, 0.0, pw, ph] };
        let key = (key, c.map(|v| v as u32)); if let Some(r) = self.im.get(&key).copied() { self.had.insert(had, r); return Some(r); }
        let m = geom::mul(&m, &[(c[2] - c[0]) / pw, 0.0, 0.0, (c[3] - c[1]) / ph, c[0] / pw, c[1] / ph]);
        let r = (|| -> Option<(usize, Mx)> {
            let head = |w: u32, h: u32, cs: &str| format!("/Type/XObject/Subtype/Image/Width {w}/Height {h}/ColorSpace{cs}/BitsPerComponent 8");
            if jpg && k > 0.85 && !cut { let (n, adobe) = jpeg(&data)?; let cs = space(&mut self.p, n); return Some((self.p.stream(&format!("{}{}/Filter/DCTDecode", head(w, h, &cs), if n == 4 && adobe { "/Decode[1 0 1 0 1 0 1 0]" } else { "" }), &data, false), m)); }
            let cur = std::io::Cursor::new(&data[..]); let mut im = if jpg { image::DynamicImage::from_decoder(image::codecs::jpeg::JpegDecoder::new(cur).ok()?) } else { image::DynamicImage::from_decoder(image::codecs::png::PngDecoder::new(cur).ok()?) }.ok()?; let small = k <= 0.85; if cut { im = im.crop_imm(c[0] as u32, c[1] as u32, (c[2] - c[0]) as u32, (c[3] - c[1]) as u32); }
            let (w, h) = (im.width(), im.height()); if small { im = im.resize_exact(((w as f64 * k).ceil() as u32).max(1), ((h as f64 * k).ceil() as u32).max(1), image::imageops::FilterType::CatmullRom); }
            let (w, h) = (im.width(), im.height()); let clear = im.color().has_alpha() && im.to_rgba8().pixels().any(|p| p.0[3] != 255);
            let cs = space(&mut self.p, 3);
            if (small || cut) && jpg { let mut o = vec![]; image::codecs::jpeg::JpegEncoder::new_with_quality(&mut o, if small { 88 } else { 93 }).encode_image(&im.to_rgb8()).ok()?; return Some((self.p.stream(&format!("{}/Filter/DCTDecode", head(w, h, &cs)), &o, false), m)); }
            let mask = if clear { let a: Vec<u8> = im.to_rgba8().pixels().map(|p| p.0[3]).collect(); let i = self.p.stream(&head(w, h, "/DeviceGray"), &a, true); format!("/SMask {} 0 R", i) } else { String::new() };
            // 다 비치는 자리의 색은 검정으로 모아 작게
            let raw: Vec<u8> = if clear { im.to_rgba8().pixels().flat_map(|p| if p.0[3] == 0 { [0, 0, 0] } else { [p.0[0], p.0[1], p.0[2]] }).collect() } else { im.to_rgb8().into_raw() };
            let gray = icc.is_none() && raw.chunks(3).all(|p| p[0] == p[1] && p[1] == p[2]);
            let (raw, n, cs) = if gray { (raw.chunks(3).map(|p| p[0]).collect(), 1usize, "/DeviceGray".to_string()) } else { (raw, 3, cs) };
            // 앞 줄과의 차이로 적으면 훨씬 작아짐 (PNG의 Up 방식)
            let row = w as usize * n; let mut o = Vec::with_capacity(raw.len() + h as usize); for y in 0..h as usize { o.push(2); for x in 0..row { o.push(raw[y * row + x].wrapping_sub(if y > 0 { raw[(y - 1) * row + x] } else { 0 })); } }
            Some((self.p.stream(&format!("{}{}/DecodeParms<</Predictor 12/Colors {n}/Columns {w}>>", head(w, h, &cs), mask), &o, true), m))
        })()?;
        self.im.insert(key, r); self.had.insert(had, r); Some(r)
    }
    fn image(&mut self, o: &Value) {
        let (x, y, w, h) = (f(&o["x"]), f(&o["y"]), f(&o["w"]), f(&o["h"])); let m = geom::mx(&o["m"]); if w <= 0.0 || h <= 0.0 || !self.clip(o, around(&m, [x, y, x + w, y + h])) { return; }
        let mut left = meet(around(&m, [x, y, x + w, y + h]), self.area); for i in arr(&o["cl"]) { if let Some(c) = self.clips.get(i.as_u64().unwrap_or(0) as usize) { left = meet(left, c.b); } }
        // 오림 모양을 그림 쪽으로 돌려 놓고 재야 비스듬한 칸에서도 딱 맞음
        let see = inv(&m).map(|q| meet(around(&q, left), self.inner(o, &q))).map(|b| [(b[0] - x) / w, (b[1] - y) / h, (b[2] - x) / w, (b[3] - y) / h]).unwrap_or([0.0, 0.0, 1.0, 1.0]); if empty(see) { return; }
        let Some((id, t)) = self.picture(o["n"].as_u64().unwrap_or(0) as usize, meet(see, [0.0, 0.0, 1.0, 1.0])) else { self.lost += 1; return };
        // 그림은 네모 1×1, 아래가 0 → 바로 세운 뒤 자리로. t는 위가 0인 자리표
        let u = geom::mul(&geom::mul(&[w, 0.0, 0.0, h, x, y], &t), &[1.0, 0.0, 0.0, -1.0, 0.0, 1.0]); let n = self.res("XObject", "I", id); self.b().w(&format!("q\n{}/{} Do\nQ\n", cm(&geom::mul(&m, &u)), n));
    }
    /// 흐린 그림자: 진하기 그림을 만들어 색 하나에 씌움
    fn shadow(&mut self, o: &Value) {
        let (x, y, w, h, b, c) = (f(&o["x"]), f(&o["y"]), f(&o["w"]), f(&o["h"]), f(&o["b"]), st(&o["c"]).to_string()); let m = geom::mx(&o["m"]); let sg = b / 2.0; let ins = o["in"] == 1;
        let q = if ins { let v = &o["o"]; [f(&v[0]), f(&v[1]), f(&v[0]) + f(&v[2]), f(&v[1]) + f(&v[3])] } else { [x - 1.5 * b, y - 1.5 * b, x + w + 1.5 * b, y + h + 1.5 * b] }; if empty(q) || !self.clip(o, around(&m, q)) { return; }
        let step = (sg / 4.0).max(0.5).max((q[2] - q[0]).max(q[3] - q[1]) / 1600.0); let (nx, ny) = (((q[2] - q[0]) / step).ceil() as usize + 1, ((q[3] - q[1]) / step).ceil() as usize + 1); let rd: Vec<f64> = (0..4).map(|i| f(&o["r"][i]).min(w / 2.0).min(h / 2.0)).collect();
        let pad = (3.0 * sg / step).ceil() as usize; let (gx, gy) = (nx + 2 * pad, ny + 2 * pad);
        let mut a = vec![0f32; gx * gy]; for j in 0..gy { for i in 0..gx { let (px, py) = (q[0] + (i as f64 - pad as f64 + 0.5) * step, q[1] + (j as f64 - pad as f64 + 0.5) * step); let (hx, hy) = (w / 2.0, h / 2.0); let (dx, dy) = (px - x - hx, py - y - hy); let r = rd[match (dx < 0.0, dy < 0.0) { (true, true) => 0, (false, true) => 1, (false, false) => 2, _ => 3 }]; let (u, v) = (dx.abs() - hx + r, dy.abs() - hy + r); let d = u.max(0.0).hypot(v.max(0.0)) + u.max(v).min(0.0) - r; let k = (0.5 - d / step).clamp(0.0, 1.0); a[j * gx + i] = if ins { 1.0 - k } else { k } as f32; } }
        let ker: Vec<f32> = (0..=pad).map(|i| (-((i as f64 * step).powi(2)) / (2.0 * sg * sg)).exp() as f32).collect(); let sum = ker[0] + 2.0 * ker[1..].iter().sum::<f32>();
        for (n, k, sn, sk) in [(gy, gx, gx, 1), (gx, gy, 1, gx)] { let mut l = vec![0f32; k]; for r in 0..n { for i in 0..k { l[i] = a[r * sn + i * sk]; } for i in 0..k { let mut v = l[i] * ker[0]; for d in 1..=pad { v += ker[d] * (l[i.saturating_sub(d)] + l[(i + d).min(k - 1)]); } a[r * sn + i * sk] = v / sum; } } }
        let op = alpha(&o["a"]) as f32; let mut g = Vec::with_capacity(nx * ny); for j in 0..ny { for i in 0..nx { g.push((a[(j + pad) * gx + i + pad] * op * 255.0).round() as u8); } }
        let sm = self.p.stream(&format!("/Type/XObject/Subtype/Image/Width {nx}/Height {ny}/ColorSpace/DeviceGray/BitsPerComponent 8/Interpolate true"), &g, true); let c = rgb(&c).map(|v| (v * 255.0).round() as u8);
        let id = self.p.stream(&format!("/Type/XObject/Subtype/Image/Width 1/Height 1/ColorSpace/DeviceRGB/BitsPerComponent 8/SMask {sm} 0 R"), &c, false); let n = self.res("XObject", "I", id);
        self.b().w(&format!("q\n{}/{} Do\nQ\n", cm(&geom::mul(&m, &[nx as f64 * step, 0.0, 0.0, -(ny as f64) * step, q[0], q[1] + ny as f64 * step])), n));
    }

    fn glyph_path(fc: &Face, gid: u32, m: &Mx) -> String {
        let mut o = vec![]; let mut at = (0.0, 0.0); let k = fc.em; let p = |x: f32, y: f32| (x as f64 / k, y as f64 / k);
        for c in fc.outline(gid) { match c { Cmd::M(x, y) => { at = p(x, y); o.push(Seg::M(at.0, at.1)); } Cmd::L(x, y) => { at = p(x, y); o.push(Seg::L(at.0, at.1)); } Cmd::Q(a, b, x, y) => { let (c, e) = (p(a, b), p(x, y)); o.push(Seg::C(at.0 + (c.0 - at.0) * 2.0 / 3.0, at.1 + (c.1 - at.1) * 2.0 / 3.0, e.0 + (c.0 - e.0) * 2.0 / 3.0, e.1 + (c.1 - e.1) * 2.0 / 3.0, e.0, e.1)); at = e; } Cmd::C(a, b, c, d, x, y) => { let (q, r, e) = (p(a, b), p(c, d), p(x, y)); o.push(Seg::C(q.0, q.1, r.0, r.1, e.0, e.1)); at = e; } Cmd::Z => o.push(Seg::Z) } }
        path(&geom::map(&o, m))
    }
    fn glyphs(&mut self, o: &Value) {
        let m = geom::mx(&o["m"]); let sk = &o["s"]; let has = !o["m"].is_null();
        for r in arr(&o["l"]) {
            let ch: Vec<char> = st(&r["s"]).chars().collect(); let xs: Vec<f64> = arr(&r["x"]).iter().map(f).collect(); let (z, y, a) = (f(&r["z"]), f(&r["y"]), alpha(&r["a"])); if ch.is_empty() || xs.len() != ch.len() + 1 || z <= 0.0 { continue; }
            let line = around(&m, [xs[0] - z * 0.3, y - z * 1.3, xs[xs.len() - 1] + z * 0.3, y + z * 0.5]); if (a <= 0.0 && !sk.is_object()) || !self.clip(o, line) { continue; }
            let mut gl = self.book.shape(st(&r["f"]), f(&r["w"]) as u16, r["i"] == 1, st(&r["ft"]), &ch, &xs, z, f(&r["ls"]));
            if gl.is_empty() { self.note("쓸 글꼴을 찾지 못한 글자가 있어 빠졌습니다"); continue; }
            // 용지 밖이거나 칸에서 잘려 안 보이는 글자는 넣지 않음
            let area = self.area; let lim = inv(&m).map(|q| self.inner(o, &q)).unwrap_or([f64::MIN, f64::MIN, f64::MAX, f64::MAX]); let bk = &self.book;
            gl.retain(|g| { let w = bk.faces[g.face].advance(g.gid) / bk.faces[g.face].em * z; let b = [g.x - 0.02 * z, y - z, g.x + w.max(0.05 * z) + 0.02 * z, y + 0.3 * z]; !empty(meet(b, lim)) && !empty(meet(around(&m, b), area)) }); if gl.is_empty() { continue; }
            let mut t = String::new(); let mut i = 0; let c = st(&r["c"]).to_string();
            self.b().w("q\n"); if has { self.b().w(&cm(&m)); } let sa = if sk.is_object() { alpha(&sk["a"]) } else { a }; self.fade(a, sa); t += &ink(&c, "rg");
            while i < gl.len() {
                let fi = gl[i].face; let mut j = i + 1; while j < gl.len() && gl[j].face == fi { j += 1; }
                let (em, slant, bold, locked, nm) = { let q = &self.book.faces[fi]; (q.em, if q.slant { 0.25 } else { 0.0 }, q.bold, q.locked, q.name.clone()) };
                // 굵은 모양이 없는 글꼴: 브라우저처럼 둘레를 덧그려 굵게
                let fat = if bold { z * (1.0 / 24.0 + (z.clamp(9.0, 36.0) - 9.0) / 27.0 * (1.0 / 32.0 - 1.0 / 24.0)) } else { 0.0 };
                let (mode, sw) = if sk.is_object() { (if a <= 0.0 { 1 } else { 2 }, f(&sk["w"]) + fat) } else if bold { (2, fat) } else { (0, 0.0) };
                let gr = r["g"].is_object() && !sk.is_object(); let mode = if gr { 7 } else { mode }; if gr { t += "q\n"; }
                let pen = if mode == 1 || mode == 2 { format!("{}{} w 1 j\n", ink(if sk.is_object() { st(&sk["c"]) } else { &c }, "RG"), num(sw)) } else { String::new() };
                if locked { self.note(&format!("글꼴 「{}」은 파일에 넣지 못하게 막혀 있어, 그 글자는 모양 그대로 도형으로 넣었습니다(복사 · 찾기는 되지 않음)", nm)); t += &pen; let mut all = String::new(); for g in &gl[i..j] { let q = Self::glyph_path(&self.book.faces[fi], g.gid, &[z, 0.0, slant * z, -z, g.x, y - g.dy * z]); if gr { all += &q; } else if !q.is_empty() { t += &q; t += ["f\n", "S\n", "B\n"][mode]; } } if gr { t += &all; t += "W n\n"; self.b().w(&std::mem::take(&mut t)); self.wash(&r["g"]); } i = j; continue; }
                let subs = self.fonts.entry(fi).or_default(); if subs.last().map(|s| s.full()).unwrap_or(true) { let id = self.p.hold(); subs.push(Sub::new(id)); } let sub = subs.last_mut().expect("글꼴"); let obj = sub.obj;
                let id: Vec<u16> = gl[i..j].iter().map(|g| sub.cid(g.gid, &g.t)).collect(); let n = self.res("Font", "F", obj);
                t += &pen; let twice = sk["back"] == 1 && mode == 2;
                for tr in if twice { vec![1, 0] } else { vec![mode] } {
                    t += &format!("BT\n/{} {} Tf {} Tr\n", n, num(z), tr); let (mut pos, mut dy, mut open) = (0.0, f64::NAN, false);
                    for (g, id) in gl[i..j].iter().zip(&id) {
                        if g.dy != dy { if open { t += ">]TJ\n"; } t += &format!("1 0 {} -1 {} {} Tm\n[<", fix(slant, 3), fix(g.x, 3), fix(y - g.dy * z, 3)); pos = g.x; dy = g.dy; open = true; }
                        let k = ((pos - g.x) / z * 1000.0).round(); if k != 0.0 { t += &format!(">{}<", k as i64); pos -= k / 1000.0 * z; }
                        t += &format!("{:04X}", id); pos += self.book.faces[fi].advance(g.gid) / em * z;
                    }
                    t += ">]TJ\nET\n";
                }
                if gr { self.b().w(&std::mem::take(&mut t)); self.wash(&r["g"]); }
                i = j;
            }
            t += "Q\n"; self.b().w(&t);
        }
    }
    /// 페이지 하나를 지금 자리에. base = 페이지 px → 용지 pt, over = 도련(px)
    fn page(&mut self, pg: &Value, base: &Mx, over: f64, at: usize) {
        let (w, h) = (f(&pg["w"]), f(&pg["h"])); self.area = [-over, -over, w + over, h + over]; let ar = self.area;
        self.clips = arr(&pg["clips"]).iter().map(|c| { let s = geom::map(&geom::parse(st(&c["d"])), &geom::mx(&c["m"])); let mut b = geom::bounds(&s); let pl = plain(&s); let mut s = s;
            // 페이지 전체를 오리는 네모는 도련만큼 넓힘
            if over > 0.0 && pl && b[0].abs() < 0.6 && b[1].abs() < 0.6 && (b[2] - w).abs() < 0.6 && (b[3] - h).abs() < 0.6 { b = ar; s = geom::parse(&format!("M{} {}H{}V{}H{}Z", b[0], b[1], b[2], b[3], b[0])); }
            Clip { s, b, eo: c["eo"] == 1, plain: pl } }).collect();
        for n in arr(&pg["notes"]) { let t = st(n).to_string(); self.note(&t); }
        let page = format!("M{} {}H{}V{}H{}Z", fix(ar[0], 3), fix(ar[1], 3), fix(ar[2], 3), fix(ar[3], 3), fix(ar[0], 3)); self.b().w(&format!("q\n{}{}W n\n", cm(base), path(&geom::parse(&page))));
        let deep = self.buf.len();
        for (i, o) in arr(&pg["items"]).iter().enumerate() { match st(&o["t"]) {
            "p" if i == 0 && over > 0.0 && o["f"]["c"].is_string() => { let mut q = o.clone(); q["d"] = Value::from(page.clone()); self.shape(&q); }
            "p" => self.shape(o), "i" => self.image(o), "g" => self.glyphs(o), "s" => self.shadow(o),
            "(" => { self.close(); self.buf.push(Buf { group: Some(o.clone()), ..Default::default() }); }
            ")" => self.group_end(),
            "a" => { let r = &o["r"]; let b = meet(around(&geom::mx(&o["m"]), [f(&r[0]), f(&r[1]), f(&r[0]) + f(&r[2]), f(&r[1]) + f(&r[3])]), [0.0, 0.0, w, h]); if !empty(b) { self.links[at].push((around(base, b), st(&o["href"]).to_string())); } }
            "h" => { let t = st(&o["s"]).trim().to_string(); if !t.is_empty() { self.marks.push((o["lv"].as_u64().unwrap_or(1).clamp(1, 6) as u8, t, at)); } }
            _ => {}
        } }
        while self.buf.len() > deep { self.group_end(); }
        self.close(); self.b().w("Q\n");
    }
}
/// JPEG의 (색 갈래 수, 어도비 표시가 있는가)
fn jpeg(d: &[u8]) -> Option<(usize, bool)> {
    let mut i = 2; let mut ad = false;
    while i + 9 < d.len() { if d[i] != 0xFF { i += 1; continue; } let k = d[i + 1]; if k == 0xFF { i += 1; continue; } if matches!(k, 0x01 | 0xD0..=0xD9) { i += 2; continue; } let n = u16::from_be_bytes([d[i + 2], d[i + 3]]) as usize; if k == 0xEE && d.get(i + 4..i + 9) == Some(b"Adobe") { ad = true; } if matches!(k, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF) { return Some((d[i + 9] as usize, ad)).filter(|x| matches!(x.0, 1 | 3 | 4)); } i += 2 + n; }
    None
}
/// 장면 → PDF 파일. set = 출력 설정(없으면 문서 크기 그대로, 자리 셈은 미리보기와 같은 core의 outlay). 돌려줌: (파일, 알릴 말들)
pub fn write(s: &Scene, set: &Value) -> Result<(Vec<u8>, Vec<String>), String> { let mut b = vec![]; let n = write_to(s, set, &mut b)?; Ok((b, n)) }
/// 만드는 대로 바로 내보냄(파일) — 그림이 많아도 메모리에는 한 장씩만
pub fn write_to(s: &Scene, set: &Value, out: &mut dyn std::io::Write) -> Result<Vec<String>, String> {
    if s.pages.is_empty() { return Err("내보낼 페이지가 없습니다".into()); }
    if s.pages.iter().any(|p| p["pdf"] != 1) { return Err("화면이 PDF용으로 읽은 페이지가 아닙니다".into()); }
    pas_calc::font::set_pretendard(crate::sian_build::FONT_WOFF2);
    let full = |e: std::io::Error| format!("PDF를 파일로 쓰지 못했습니다. 디스크에 빈 자리가 있는지 확인해 주세요 ({})", e); let mut p = Pdf::to(out); let (root, info, tree) = (p.hold(), p.hold(), p.hold());
    // 같은 그림을 가장 크게 쓴 곳 (해상도로 줄일 때)
    let mut need = vec![0.0f64; s.pics.len()];
    let size = |pg: &Value| { let mm = |v: f64| (v * 25.4 / 96.0 * 100.0).round() / 100.0; (mm(f(&pg["w"])), mm(f(&pg["h"]))) }; // 0.01mm로 맞춤
    let mut jobs: Vec<(usize, usize, Lay)> = vec![]; let mut n = 0; while n < s.pages.len() { let l = lay(size(&s.pages[n]), set); let k = l.at.len().min(s.pages.len() - n); jobs.push((n, k, l)); n += k; }
    for (n, k, l) in &jobs { for i in 0..*k { for x in arr(&s.pages[n + i]["items"]) { if x["t"] == "i" { let no = x["n"].as_u64().unwrap_or(0) as usize; if let (Some(v), Some(Some(pc))) = (need.get_mut(no), s.pics.get(no)) { let m = geom::mx(&x["m"]); let g = l.k; let (a, b) = (m[0].hypot(m[1]) * f(&x["w"]) * g, m[2].hypot(m[3]) * f(&x["h"]) * g); let (lo, hi) = (pc.w.min(pc.h).max(1) as f64, pc.w.max(pc.h).max(1) as f64); *v = v.max((a.max(b) / hi).max(a.min(b) / lo)); } } } } }
    let mut d = Pen { p, pics: &s.pics, book: Book::default(), fonts: HashMap::new(), gs: HashMap::new(), im: HashMap::new(), had: HashMap::new(), need, dpi: f(&set["해상도"]).clamp(0.0, 1200.0), buf: vec![], clips: vec![], area: [0.0; 4], notes: vec![], marks: vec![], links: (0..jobs.len()).map(|_| vec![]).collect(), lost: 0 };
    let ids: Vec<usize> = jobs.iter().map(|_| d.p.hold()).collect(); let mut whose: HashMap<i64, usize> = HashMap::new(); let mut boxes = vec![];
    for (j, (n, k, l)) in jobs.iter().enumerate() {
        let (pw, ph) = (l.w * MM, l.h * MM); let one = l.at.len() == 1;
        crate::cdp::step(&format!("PDF로 쓰는 중 {}/{}", j + 1, jobs.len()), j + 1, jobs.len())?;
        d.buf.push(Buf::default()); let mut trim = [0.0, 0.0, pw, ph];
        for i in 0..*k { let pg = &s.pages[n + i]; let [x, y, w, h] = l.at[i].map(|v| v * MM); whose.insert(pg["p"].as_i64().unwrap_or(-1), j);
            let (kx, ky) = (w / f(&pg["w"]).max(1.0), h / f(&pg["h"]).max(1.0));
            d.page(pg, &[kx, 0.0, 0.0, -ky, x, ph - y], l.bleed * MM / kx, j); if one { trim = [x, ph - y - h, x + w, ph - y]; } }
        if !l.lines().is_empty() { let t: String = l.lines().iter().map(|q| path(&[Seg::M(q[0] * MM, ph - q[1] * MM), Seg::L(q[2] * MM, ph - q[3] * MM)])).collect(); d.b().w(&format!("q\n0 G 0.25 w\n{}S\nQ\n", t)); }
        let b = d.buf.pop().expect("페이지"); let c = d.p.stream("", &b.s, true); d.p.fine().map_err(full)?; boxes.push((c, b.res, pw, ph, trim, l.bleed * MM));
    }
    if !d.book.missing.is_empty() { let t: String = d.book.missing.iter().take(12).collect(); d.note(&format!("화면과 같은 글꼴을 찾지 못해 다른 글꼴로 넣은 글자가 있습니다: {}", t)); }
    if d.lost > 0 || s.pics.iter().any(|x| x.is_none()) { d.note("읽지 못한 그림이 있어 빠졌습니다"); }
    let mut fonts: Vec<_> = std::mem::take(&mut d.fonts).into_iter().collect(); fonts.sort_by_key(|x| x.0); let mut no = 0; for (fi, l) in &fonts { crate::cdp::step("글꼴 넣는 중", 0, 0)?; for sb in l { no += 1; sb.write(&mut d.p, &d.book.faces[*fi], no * 7919); } }
    for (j, (c, res, pw, ph, t, bl)) in boxes.into_iter().enumerate() {
        crate::cdp::step(&format!("페이지 묶는 중 {}/{}", j + 1, jobs.len()), j + 1, jobs.len())?;
        let mut an = String::new();
        for (r, h) in std::mem::take(&mut d.links[j]) {
            let to = if let Some(n) = h.strip_prefix("#pg") { match n.parse::<i64>().ok().and_then(|n| whose.get(&n)) { Some(k) => format!("/Dest[{} 0 R/Fit]", ids[*k]), None => continue } } else if ["http://", "https://", "mailto:"].iter().any(|k| h.to_lowercase().starts_with(k)) { format!("/A<</S/URI/URI{}>>", uri(&h)) } else { continue };
            let i = d.p.add(format!("<</Type/Annot/Subtype/Link/Rect[{} {} {} {}]/Border[0 0 0]/F 4{}>>", num(r[0]), num(r[1]), num(r[2]), num(r[3]), to)); an += &format!("{} 0 R ", i);
        }
        let q = |b: [f64; 4]| format!("[{} {} {} {}]", num(b[0]), num(b[1]), num(b[2]), num(b[3])); let whole = [0.0, 0.0, pw, ph];
        let bx = if t == whole { String::new() } else { format!("/BleedBox{}/TrimBox{}", q(meet([t[0] - bl, t[1] - bl, t[2] + bl, t[3] + bl], whole)), q(meet(t, whole))) };
        d.p.set(ids[j], format!("<</Type/Page/Parent {tree} 0 R/MediaBox{}/Rotate 0{}/Resources<<{}>>/Contents {c} 0 R/Group<</S/Transparency/CS/DeviceRGB>>{}>>", q(whole), bx, Pen::dict(&res), if an.is_empty() { an } else { format!("/Annots[{}]", an.trim_end()) }));
    }
    let toc = outline(&mut d.p, &d.marks, &ids);
    d.p.set(tree, format!("<</Type/Pages/Count {}/Kids[{}]>>", ids.len(), ids.iter().map(|i| format!("{} 0 R", i)).collect::<Vec<_>>().join(" ")));
    d.p.set(root, format!("<</Type/Catalog/Pages {tree} 0 R/Lang(ko-KR)/ViewerPreferences<</DisplayDocTitle true/PrintScaling/None/PickTrayByPDFSize true>>{}>>", toc.map(|t| format!("/Outlines {} 0 R", t)).unwrap_or_default()));
    d.p.set(info, format!("<</Title{}/Producer(PAS)/CreationDate(D:{}Z)>>", text(&s.title), chrono::Utc::now().format("%Y%m%d%H%M%S")));
    d.p.done(root, info).map_err(full)?; Ok(d.notes)
}
/// 만든 파일을 다시 열어 장 수와 용지 크기가 셈과 같은지 (0.1mm 안)
pub fn check(b: Vec<u8>, s: &Scene, set: &Value) -> Result<Vec<u8>, String> {
    same(&crate::pdfr::sizes(b.clone())?, s, set)?; Ok(b)
}
/// 파일로 쓴 것을 다시 봄. 통째로 여는 것은 작은 파일만 (큰 문서에서 메모리를 다시 다 쓰지 않게)
pub fn check_file(p: &std::path::Path, s: &Scene, set: &Value) -> Result<(), String> {
    let why = |e| crate::fsname::why(&e, p); let mut f = std::fs::File::open(p).map_err(why)?; same(&super::pdfobj::reopen(&mut f)?, s, set)?;
    if f.metadata().map_err(why)?.len() <= 64 << 20 { same(&crate::pdfr::sizes(std::fs::read(p).map_err(why)?)?, s, set)?; } Ok(())
}
fn same(l: &[(f64, f64)], s: &Scene, set: &Value) -> Result<(), String> {
    let mut n = 0;
    for (w, h) in l { let Some(p) = s.pages.get(n) else { return Err("만든 PDF의 페이지 수가 다릅니다".into()) }; let v = lay((f(&p["w"]) * 25.4 / 96.0, f(&p["h"]) * 25.4 / 96.0), set); if (v.w - w).abs() > 0.1 || (v.h - h).abs() > 0.1 { return Err(format!("만든 PDF의 용지 크기가 다릅니다 ({:.1}×{:.1}mm)", w, h)); } n += v.at.len(); }
    if n < s.pages.len() { return Err("만든 PDF의 페이지 수가 다릅니다".into()); }
    Ok(())
}
/// 책갈피 나무
fn outline(p: &mut Pdf, l: &[(u8, String, usize)], pages: &[usize]) -> Option<usize> {
    if l.is_empty() { return None; } let top = p.hold(); let ids: Vec<usize> = l.iter().map(|_| p.hold()).collect(); let mut up: Vec<Option<usize>> = vec![]; let mut st: Vec<usize> = vec![];
    for (i, x) in l.iter().enumerate() { while st.last().map(|k| l[*k].0 >= x.0).unwrap_or(false) { st.pop(); } up.push(st.last().copied()); st.push(i); }
    let kids = |k: Option<usize>| -> Vec<usize> { (0..l.len()).filter(|i| up[*i] == k).collect() }; let ends = |v: &[usize]| if v.is_empty() { String::new() } else { format!("/First {} 0 R/Last {} 0 R/Count {}", ids[v[0]], ids[v[v.len() - 1]], v.len()) };
    for (i, x) in l.iter().enumerate() { let b = kids(up[i]); let at = b.iter().position(|k| *k == i).unwrap_or(0); let r = |t: &str, k: Option<&usize>| k.map(|k| format!("/{} {} 0 R", t, ids[*k])).unwrap_or_default();
        p.set(ids[i], format!("<</Title{}/Parent {} 0 R/Dest[{} 0 R/Fit]{}{}{}>>", text(&x.1), up[i].map(|k| ids[k]).unwrap_or(top), pages[x.2], if at > 0 { r("Prev", b.get(at - 1)) } else { String::new() }, r("Next", b.get(at + 1)), ends(&kids(Some(i))))); }
    p.set(top, format!("<</Type/Outlines{}>>", ends(&kids(None)))); Some(top)
}

#[cfg(test)]
mod t {
    use super::*;
    use serde_json::json;
    fn scene(w: f64, h: f64, items: Value) -> Scene { Scene { title: "시험".into(), pages: vec![json!({"w": w, "h": h, "pdf": 1, "items": items})], pics: vec![] } }
    fn word(x: f64, y: f64) -> Value { let s = "가나 A1"; let xs: Vec<f64> = (0..=s.chars().count()).map(|i| x + i as f64 * 12.0).collect(); json!({"t": "g", "l": [{"s": s, "x": xs, "y": y, "z": 14, "f": "Pretendard", "w": 400, "c": "#111111", "a": 1}]}) }
    #[test] fn paper_is_kept() {
        for (w, h) in [(1587.4, 1122.52), (793.7, 1122.52), (302.36, 302.36)] {
            let s = scene(w, h, json!([{"t": "p", "d": "M10 10H50V50Z", "f": {"c": "#ff0000", "a": 1}}, word(20.0, 80.0)])); let (b, _) = write(&s, &json!({})).unwrap(); let b = check(b, &s, &json!({})).unwrap();
            let z = crate::pdfr::sizes(b).unwrap(); assert_eq!(z.len(), 1); assert!((z[0].0 - w * 25.4 / 96.0).abs() < 0.1 && (z[0].1 - h * 25.4 / 96.0).abs() < 0.1, "{:?}", z);
        }
    }
    #[test] fn outside_is_left_out() {
        let (inn, _) = write(&scene(400.0, 300.0, json!([])), &json!({})).unwrap();
        let (out, _) = write(&scene(400.0, 300.0, json!([{"t": "p", "d": "M500 10H550V50H500Z", "f": {"c": "#ff0000", "a": 1}}, word(20.0, 400.0), word(-300.0, 40.0)])), &json!({})).unwrap();
        assert!(out.len() < inn.len() + 40, "{} {}", inn.len(), out.len());
        let (on, _) = write(&scene(400.0, 300.0, json!([word(20.0, 40.0)])), &json!({})).unwrap(); assert!(on.len() > inn.len() + 500);
    }
    #[test] fn sheets_follow_the_settings() {
        let mut s = scene(400.0, 300.0, json!([word(20.0, 40.0)])); for _ in 0..4 { let p = s.pages[0].clone(); s.pages.push(p); }
        for (set, n, w) in [(json!({"모아찍기": 2}), 3, 105.83), (json!({"모아찍기": 4}), 2, 105.83), (json!({"용지": {"w": 210, "h": 297}, "맞춤": "맞추기"}), 5, 210.0), (json!({"재단선": true, "도련": 3}), 5, 127.83)] {
            let (b, _) = write(&s, &set).unwrap(); let z = crate::pdfr::sizes(check(b, &s, &set).unwrap()).unwrap(); assert_eq!(z.len(), n, "{}", set); assert!((z[0].0 - w).abs() < 0.1, "{} {:?}", set, z);
        }
    }
    /// 미리보기가 쓰는 셈(outlay)과 실제 PDF에 그려진 자리가 같은지: 페이지마다 색을 칠해 그 색의 네모를 잼
    #[test] fn drawn_where_the_preview_says() {
        const C: [(&str, [u8; 3]); 4] = [("#ff0000", [255, 0, 0]), ("#00ff00", [0, 255, 0]), ("#0000ff", [0, 0, 255]), ("#ff00ff", [255, 0, 255])];
        let mut seen = 0; for (dw, dh) in [(420.0, 297.0), (210.0, 297.0), (200.0, 200.0)] { let (w, h) = (dw * 96.0 / 25.4, dh * 96.0 / 25.4);
            for paper in [None, Some((297.0, 210.0)), Some((210.0, 297.0))] { for fit in [true, false] { for up in [1u64, 2, 4] { for m in [0.0, 10.0] { for (mark, bl) in [(false, 0.0), (true, 0.0), (false, 3.0), (true, 3.0)] {
                if up > 1 && (mark || bl > 0.0) { continue; } let set = pas_core::outlay::set(paper, fit, up, m, 0.0, mark, bl); let l = lay((dw, dh), &set);
                let s = Scene { title: "자리".into(), pages: (0..up as usize).map(|i| json!({"w": w, "h": h, "pdf": 1, "items": [{"t": "p", "d": format!("M-300 -300H{}V{}H-300Z", w + 300.0, h + 300.0), "f": {"c": C[i].0, "a": 1}}]})).collect(), pics: vec![] };
                let (b, _) = write(&s, &set).unwrap(); let b = check(b, &s, &set).unwrap(); let z = crate::pdfr::sizes(b.clone()).unwrap(); assert!(z.len() == 1 && (z[0].0 - l.w).abs() < 0.02 && (z[0].1 - l.h).abs() < 0.02, "{} {:?}", set, z);
                let mut png = vec![]; crate::pdfr::each_png(b, 101.6, |_, _, g| { png = g; Ok(()) }).unwrap(); let im = image::load_from_memory(&png).unwrap().to_rgb8(); // 4화소 = 1mm
                for (i, r) in l.at.iter().enumerate() { let g = l.bleed; let want = [(r[0] - g).max(0.0), (r[1] - g).max(0.0), (r[0] + r[2] + g).min(l.w), (r[1] + r[3] + g).min(l.h)]; let mut q = [f64::MAX, f64::MAX, 0.0, 0.0];
                    for (x, y, p) in im.enumerate_pixels() { if p.0 == C[i].1 { let (x, y) = (x as f64 / 4.0, y as f64 / 4.0); q = [f64::min(q[0], x), f64::min(q[1], y), f64::max(q[2], x + 0.25), f64::max(q[3], y + 0.25)]; } }
                    assert!((0..4).all(|k| (q[k] - want[k]).abs() < 0.45), "{} {}번째: 셈 {:?} 그림 {:?}", set, i, want, q); seen += 1; }
            } } } } } }
        assert!(seen > 150, "{}", seen);
    }
    #[test] fn hatch_line_stays_in_its_cell() {
        // 칸 너비 10 · 선 너비 8이 x=0에: 칸 안에 드는 4만 그려짐 → 40% 검정
        let s = scene(400.0, 400.0, json!([{"t": "p", "d": "M0 0H400V400H0Z", "f": {"pt": {"w": 10, "h": 10, "m": [1, 0, 0, 1, 0, 0], "it": [{"d": "M0 0V10", "s": {"c": "#000000", "a": 1, "w": 8}}]}}}]));
        let (b, _) = write(&s, &json!({})).unwrap(); let mut png = vec![]; crate::pdfr::each_png(b, 96.0, |_, _, g| { png = g; Ok(()) }).unwrap(); let im = image::load_from_memory(&png).unwrap().to_luma8();
        let m = im.pixels().map(|p| p.0[0] as f64).sum::<f64>() / im.pixels().len() as f64 / 255.0; assert!((m - 0.6).abs() < 0.03, "{}", m);
    }
}
