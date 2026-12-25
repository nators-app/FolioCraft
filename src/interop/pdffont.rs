//! PDF에 넣을 글꼴 — 쓴 글자의 모양만 모아 작은 트루타입 하나로 만듦(가변 글꼴은 그 굵기의 모양으로 굳힘). 글자마다 뜻(ToUnicode)을 달아 복사 · 찾기가 됨
use super::pdfobj::Pdf;
use pas_calc::glyph::{Cmd, Face};
use std::collections::HashMap;

#[derive(Default)]
pub struct Sub { ids: HashMap<(u32, String), u16>, list: Vec<(u32, String)>, pub obj: usize }
impl Sub {
    pub fn new(obj: usize) -> Sub { Sub { obj, ..Default::default() } }
    pub fn cid(&mut self, gid: u32, t: &str) -> u16 {
        if let Some(i) = self.ids.get(&(gid, t.to_string())) { return *i; }
        self.list.push((gid, t.to_string())); let i = self.list.len() as u16; self.ids.insert((gid, t.to_string()), i); i
    }
    pub fn full(&self) -> bool { self.list.len() > 60_000 }
    pub fn write(&self, p: &mut Pdf, f: &Face, no: usize) {
        let g: Vec<(Vec<u8>, [i16; 4], usize, usize)> = std::iter::once(outline(&f.outline(0))).chain(self.list.iter().map(|(g, _)| outline(&f.outline(*g)))).collect();
        let adv: Vec<f64> = std::iter::once(f.advance(0)).chain(self.list.iter().map(|(g, _)| f.advance(*g))).collect();
        let (bb, tt) = truetype(&g, &adv, f.em, f.up, f.down);
        let k = 1000.0 / f.em; let mut tag = String::new(); let mut v = no; for _ in 0..6 { tag.push((b'A' + (v % 26) as u8) as char); v = v / 26 + 7; }
        let nm: String = f.name.chars().filter(|c| c.is_ascii_alphanumeric()).collect(); let nm = format!("{}+{}-{}{}", tag, if nm.is_empty() { "Font" } else { &nm }, f.weight(), if f.slant { "i" } else { "" });
        let file = p.stream(&format!("/Length1 {}", tt.len()), &tt, true);
        let r = |v: f64| (v * k).round() as i64;
        let ds = p.add(format!("<</Type/FontDescriptor/FontName/{nm}/Flags 4/FontBBox[{} {} {} {}]/ItalicAngle 0/Ascent {}/Descent {}/CapHeight {}/StemV {}/FontFile2 {} 0 R>>", r(bb[0] as f64), r(bb[1] as f64), r(bb[2] as f64), r(bb[3] as f64), r(f.up), r(f.down), r(f.em * 0.71), 50 + f.weight() as i64 / 8, file));
        let w: String = adv.iter().map(|a| super::pdfobj::num(a * k)).collect::<Vec<_>>().join(" ");
        let d = p.add(format!("<</Type/Font/Subtype/CIDFontType2/BaseFont/{nm}/CIDSystemInfo<</Registry(Adobe)/Ordering(Identity)/Supplement 0>>/FontDescriptor {ds} 0 R/DW 1000/W[0[{w}]]/CIDToGIDMap/Identity>>"));
        let mut m = String::from("/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo<</Registry(Adobe)/Ordering(UCS)/Supplement 0>>def\n/CMapName/Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000><FFFF>\nendcodespacerange\n");
        let l: Vec<String> = self.list.iter().enumerate().filter(|(_, (_, t))| !t.is_empty()).map(|(i, (_, t))| format!("<{:04X}><{}>\n", i + 1, t.encode_utf16().map(|u| format!("{:04X}", u)).collect::<String>())).collect();
        for c in l.chunks(100) { m += &format!("{} beginbfchar\n{}endbfchar\n", c.len(), c.concat()); }
        m += "endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend"; let tu = p.stream("", m.as_bytes(), true);
        p.set(self.obj, format!("<</Type/Font/Subtype/Type0/BaseFont/{nm}/Encoding/Identity-H/DescendantFonts[{d} 0 R]/ToUnicode {tu} 0 R>>"));
    }
}

/// 모양 → 트루타입 글자 자료 (자료, 둘레, 점 수, 갈래 수). 3차 곡선은 2차 곡선 여럿으로
fn outline(c: &[Cmd]) -> (Vec<u8>, [i16; 4], usize, usize) {
    let r = |v: f32| v.round().clamp(-32000.0, 32000.0) as i16;
    let mut cs: Vec<Vec<(i16, i16, bool)>> = vec![]; let mut at = (0.0f32, 0.0f32);
    for x in c { match *x {
        Cmd::M(x, y) => { cs.push(vec![(r(x), r(y), true)]); at = (x, y); }
        Cmd::L(x, y) => { if let Some(l) = cs.last_mut() { l.push((r(x), r(y), true)); } at = (x, y); }
        Cmd::Q(a, b, x, y) => { if let Some(l) = cs.last_mut() { l.push((r(a), r(b), false)); l.push((r(x), r(y), true)); } at = (x, y); }
        Cmd::C(a, b, c, d, x, y) => {
            let Some(l) = cs.last_mut() else { continue };
            let e = ((x - 3.0 * c + 3.0 * a - at.0).hypot(y - 3.0 * d + 3.0 * b - at.1)) * 0.0481; let n = (e / 0.4).cbrt().ceil().clamp(1.0, 8.0) as usize;
            let p = |t: f32| { let u = 1.0 - t; (u * u * u * at.0 + 3.0 * u * u * t * a + 3.0 * u * t * t * c + t * t * t * x, u * u * u * at.1 + 3.0 * u * u * t * b + 3.0 * u * t * t * d + t * t * t * y) };
            let v = |t: f32| { let u = 1.0 - t; (3.0 * (u * u * (a - at.0) + 2.0 * u * t * (c - a) + t * t * (x - c)), 3.0 * (u * u * (b - at.1) + 2.0 * u * t * (d - b) + t * t * (y - d))) };
            for i in 0..n { let (t, s) = (i as f32 / n as f32, (i + 1) as f32 / n as f32); let h = (s - t) / 2.0; let (p0, p1, v0, v1) = (p(t), p(s), v(t), v(s)); l.push((r((p0.0 + v0.0 * h + p1.0 - v1.0 * h) / 2.0), r((p0.1 + v0.1 * h + p1.1 - v1.1 * h) / 2.0), false)); l.push((r(p1.0), r(p1.1), true)); }
            at = (x, y);
        }
        Cmd::Z => { if let Some(l) = cs.last_mut() { if l.len() > 1 && l[0] == l[l.len() - 1] { l.pop(); } } }
    } }
    cs.retain(|l| l.len() > 1); if cs.is_empty() { return (vec![], [0; 4], 0, 0); }
    let all = cs.iter().flatten(); let mut b = [i16::MAX, i16::MAX, i16::MIN, i16::MIN]; for p in all { b = [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]; }
    let mut o = vec![]; let put = |o: &mut Vec<u8>, v: i16| o.extend(v.to_be_bytes());
    put(&mut o, cs.len() as i16); for v in b { put(&mut o, v); }
    let mut n = 0usize; for l in &cs { n += l.len(); o.extend(((n - 1) as u16).to_be_bytes()); } o.extend([0, 0]);
    let (mut fl, mut xs, mut ys, mut lx, mut ly) = (vec![], vec![], vec![], 0i32, 0i32);
    for (i, p) in cs.iter().flatten().enumerate() {
        let (dx, dy) = (p.0 as i32 - lx, p.1 as i32 - ly); lx = p.0 as i32; ly = p.1 as i32; let mut f = p.2 as u8; if i == 0 { f |= 0x40; }
        for (d, v, short, same) in [(dx, &mut xs, 2u8, 16u8), (dy, &mut ys, 4, 32)] { if d == 0 { f |= same; } else if d.abs() < 256 { f |= short | if d > 0 { same } else { 0 }; v.push(d.unsigned_abs() as u8); } else { v.extend((d as i16).to_be_bytes()); } }
        fl.push(f);
    }
    o.extend(fl); o.extend(xs); o.extend(ys); if o.len() % 2 == 1 { o.push(0); }
    (o, b, n, cs.len())
}
fn truetype(g: &[(Vec<u8>, [i16; 4], usize, usize)], adv: &[f64], em: f64, up: f64, down: f64) -> ([i16; 4], Vec<u8>) {
    let w16 = |l: &[i32]| l.iter().flat_map(|v| (*v as u16).to_be_bytes()).collect::<Vec<u8>>();
    let mut bb = [0i16; 4]; for x in g.iter().filter(|x| !x.0.is_empty()) { bb = [bb[0].min(x.1[0]), bb[1].min(x.1[1]), bb[2].max(x.1[2]), bb[3].max(x.1[3])]; }
    let (mut glyf, mut loca, mut hmtx) = (vec![], vec![], vec![]);
    for (x, a) in g.iter().zip(adv) { loca.extend((glyf.len() as u32).to_be_bytes()); glyf.extend(&x.0); while glyf.len() % 4 != 0 { glyf.push(0); } hmtx.extend(w16(&[a.round() as i32, x.1[0] as i32])); }
    loca.extend((glyf.len() as u32).to_be_bytes()); let n = g.len() as i32; let top = adv.iter().cloned().fold(0.0, f64::max).round() as i32;
    let mut head = vec![0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0x5F, 0x0F, 0x3C, 0xF5]; head.extend(w16(&[0, em as i32])); head.extend([0u8; 16]); head.extend(w16(&[bb[0] as i32, bb[1] as i32, bb[2] as i32, bb[3] as i32, 0, 8, 2, 1, 0]));
    let mut hhea = vec![0, 1, 0, 0]; hhea.extend(w16(&[up as i32, down as i32, 0, top, bb[0] as i32, 0, bb[2] as i32, 1, 0, 0, 0, 0, 0, 0, 0, n]));
    let mut maxp = vec![0, 1, 0, 0]; maxp.extend(w16(&[n, g.iter().map(|x| x.2).max().unwrap_or(0) as i32, g.iter().map(|x| x.3).max().unwrap_or(0) as i32, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0]));
    let t: [(&[u8; 4], Vec<u8>); 6] = [(b"glyf", glyf), (b"head", head), (b"hhea", hhea), (b"hmtx", hmtx), (b"loca", loca), (b"maxp", maxp)];
    let sum = |b: &[u8]| b.chunks(4).fold(0u32, |s, c| { let mut q = [0u8; 4]; q[..c.len()].copy_from_slice(c); s.wrapping_add(u32::from_be_bytes(q)) });
    let mut o = vec![0, 1, 0, 0]; o.extend(w16(&[6, 64, 2, 32])); let mut at = 12 + 16 * t.len(); let mut head_at = 0;
    for (k, d) in &t { if *k == b"head" { head_at = at; } o.extend(*k); o.extend(sum(d).to_be_bytes()); o.extend((at as u32).to_be_bytes()); o.extend((d.len() as u32).to_be_bytes()); at += d.len().div_ceil(4) * 4; }
    for (_, d) in &t { o.extend(d); while o.len() % 4 != 0 { o.push(0); } }
    let c = 0xB1B0AFBAu32.wrapping_sub(sum(&o)); o[head_at + 8..head_at + 12].copy_from_slice(&c.to_be_bytes());
    (bb, o)
}
