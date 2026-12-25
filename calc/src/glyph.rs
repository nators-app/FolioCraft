//! 글자 → 글꼴 속 모양 (PDF에 글꼴을 넣을 때). 글자 자리는 화면이 잰 값을 그대로 쓰고, 여기서는 어느 글꼴의 어느 모양인지만 정함
use crate::font::db;
use harfrust::{Buffer, Feature, ShapeOptions, ShaperFont};
use resvg::usvg::fontdb;
use skrifa::font::glyph::outline::{DrawOptions, PathSink};
use skrifa::raw::TableProvider as _;
use skrifa::{DrawMemory, Font, GlyphId};
use std::collections::HashMap;

/// 글꼴 하나(굵기까지 정해진 것). slant = 기울임을 흉내냄 · fat = 굵게를 흉내낸 두께(글자 크기 1에 대해) · locked = 파일에 (조각으로) 넣지 못하게 막힌 글꼴
pub struct Face { pub font: Font, pub name: String, pub em: f64, pub up: f64, pub down: f64, pub slant: bool, pub bold: bool, pub locked: bool, wt: u16 }
/// x = 글자 자리(px), dy = 위로(em 비율), t = 이 모양이 나타내는 글
pub struct Glyph { pub face: usize, pub gid: u32, pub x: f64, pub dy: f64, pub t: String }
#[derive(Default)]
pub struct Book { pub faces: Vec<Face>, by: HashMap<(fontdb::ID, u16, bool), usize>, lists: HashMap<(String, u16, bool), Vec<usize>>, other: HashMap<(char, u16), Option<fontdb::ID>>, pub missing: Vec<char> }
/// 모양의 길: 곧은 선 · 2차 곡선 · 3차 곡선
#[derive(Clone, Copy, Debug)]
pub enum Cmd { M(f32, f32), L(f32, f32), Q(f32, f32, f32, f32), C(f32, f32, f32, f32, f32, f32), Z }
struct Pen(Vec<Cmd>);
impl PathSink for Pen {
    fn move_to(&mut self, x: f32, y: f32) { self.0.push(Cmd::M(x, y)); }
    fn line_to(&mut self, x: f32, y: f32) { self.0.push(Cmd::L(x, y)); }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) { self.0.push(Cmd::Q(a, b, x, y)); }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) { self.0.push(Cmd::C(a, b, c, d, x, y)); }
    fn close(&mut self) { self.0.push(Cmd::Z); }
}
impl Face {
    pub fn outline(&self, gid: u32) -> Vec<Cmd> {
        let mut p = Pen(vec![]);
        if let Some(o) = self.font.outline_glyphs().get(GlyphId::new(gid)) { let _ = o.draw(&DrawOptions::default(), DrawMemory::Scratch, &mut p); }
        p.0
    }
    pub fn advance(&self, gid: u32) -> f64 { self.font.glyph_metrics().h_advance(GlyphId::new(gid)) as f64 }
    pub fn weight(&self) -> u16 { self.wt }
    fn has(&self, c: char) -> bool { self.font.charmap().map_unicode(c as u32).is_some() }
}
/// 앞 글자에 붙는 글자 (다른 글꼴로 나누지 않음)
fn joins(c: char) -> bool { let u = c as u32; matches!(u, 0x300..=0x36F | 0x200C..=0x200F | 0x20D0..=0x20FF | 0xFE00..=0xFE0F | 0x1F3FB..=0x1F3FF | 0xE0100..=0xE01EF) }
/// 화면이 다른 글꼴을 빌려 올 때 먼저 볼 것들
const NEAR: [&str; 12] = ["Malgun Gothic", "Segoe UI", "Arial", "Noto Sans CJK KR", "Noto Sans KR", "Yu Gothic", "Microsoft YaHei", "Segoe UI Symbol", "Segoe UI Emoji", "Cambria Math", "MS Gothic", "SimSun"];

impl Book {
    fn face(&mut self, id: fontdb::ID, wt: u16, it: bool) -> Option<usize> {
        if let Some(i) = self.by.get(&(id, wt, it)) { return Some(*i); }
        let d = db(); let info = d.face(id)?.clone();
        let f = d.with_face_data(id, |b, i| Font::new(b.to_vec(), i)).flatten()?;
        let var = f.axes().get_by_tag(skrifa::Tag::new(b"wght")).is_some();
        let f = if var { f.instance_builder().variations([("wght", wt as f32)]).build() } else { f };
        let em = f.units_per_em() as f64; let l = f.metrics().hhea_line.clone();
        let ty = f.tables().os2().map(|o| o.fs_type()).unwrap_or(0);
        let face = Face { name: info.families.first().map(|x| x.0.clone()).unwrap_or_default(), em, up: l.as_ref().map(|m| m.ascender.to_f64()).unwrap_or(em * 0.8), down: l.as_ref().map(|m| m.descender.to_f64()).unwrap_or(-em * 0.2),
            slant: it && info.style == fontdb::Style::Normal, bold: !var && wt >= 600 && info.weight.0 < 600, locked: ty & 0xF == 2 || ty & 0x300 != 0, font: f, wt };
        self.faces.push(face); let i = self.faces.len() - 1; self.by.insert((id, wt, it), i);
        Some(i)
    }
    /// 글꼴 이름 목록에서 이 PC에 있는 것들
    fn list(&mut self, fams: &str, wt: u16, it: bool) -> Vec<usize> {
        let key = (fams.to_string(), wt, it); if let Some(l) = self.lists.get(&key) { return l.clone(); }
        let d = db(); let mut l = vec![];
        for n in fams.split(',').map(|x| x.trim().trim_matches(['"', '\''])).filter(|x| !x.is_empty()) {
            let q = |n: &str| d.query(&fontdb::Query { families: &[fontdb::Family::Name(n)], weight: fontdb::Weight(wt), style: if it { fontdb::Style::Italic } else { fontdb::Style::Normal }, ..Default::default() });
            // 화면은 프로그램에 든 Pretendard를 씀 (PC에 따로 깔린 것이 아니라)
            let id = if n == "Pretendard" { d.faces().next().map(|f| f.id) } else { q(n) };
            if let Some(i) = id.and_then(|id| self.face(id, wt, it)) { if !l.contains(&i) { l.push(i); } }
        }
        self.lists.insert(key, l.clone()); l
    }
    /// 목록에 없는 글자: 화면이 잰 폭(em)과 같은 글꼴을 이 PC에서 찾음
    fn borrow(&mut self, c: char, wt: u16, it: bool, w: f64) -> Option<usize> {
        if let Some(r) = self.other.get(&(c, wt)) { return r.and_then(|id| self.face(id, wt, it)); }
        let d = db(); let mut first = None; let mut hit = None;
        let near = NEAR.iter().filter_map(|n| d.query(&fontdb::Query { families: &[fontdb::Family::Name(n)], weight: fontdb::Weight(wt), ..Default::default() }));
        let all = d.faces().filter(|f| f.style == fontdb::Style::Normal && (f.weight.0 >= 600) == (wt >= 600)).map(|f| f.id);
        for id in near.chain(all) {
            let adv = d.with_face_data(id, |b, i| { let f = skrifa::FontRef::from_index(b, i).ok()?; use skrifa::MetadataProvider; let g = f.charmap().map(c)?; let em = f.metrics(skrifa::prelude::Size::unscaled(), skrifa::prelude::LocationRef::default()).units_per_em as f64; Some(f.glyph_metrics(skrifa::prelude::Size::unscaled(), skrifa::prelude::LocationRef::default()).advance_width(g)? as f64 / em) }).flatten();
            let Some(a) = adv else { continue }; if first.is_none() { first = Some(id); }
            if (a - w).abs() < 0.012 { hit = Some(id); break; }
        }
        let r = hit.or(first); self.other.insert((c, wt), r);
        if hit.is_none() && !self.missing.contains(&c) { self.missing.push(c); }
        r.and_then(|id| self.face(id, wt, it))
    }
    /// 한 줄의 글 조각 → 모양들. xs = 글자마다의 왼쪽 자리(글자 수 + 1개, 끝은 오른쪽 끝), z = 글자 크기, ls = 자간
    #[allow(clippy::too_many_arguments)]
    pub fn shape(&mut self, fams: &str, wt: u16, it: bool, feats: &str, ch: &[char], xs: &[f64], z: f64, ls: f64) -> Vec<Glyph> {
        let l = self.list(fams, wt, it); let mut out = vec![]; if xs.len() <= ch.len() || z <= 0.0 { return out; }
        let mut own: Vec<Option<usize>> = Vec::with_capacity(ch.len());
        for (i, &c) in ch.iter().enumerate() {
            let f = if i > 0 && joins(c) { own[i - 1] } else if c.is_whitespace() { own.last().copied().flatten().or(l.first().copied()) }
                else { l.iter().copied().find(|&f| self.faces[f].has(c)).or_else(|| self.borrow(c, wt, it, (xs[i + 1] - xs[i] - ls) / z)) };
            own.push(f.or(l.first().copied()));
        }
        let mut fs: Vec<Feature> = feats.split(',').filter_map(|s| s.trim().parse().ok()).collect();
        if ls != 0.0 { for t in ["liga=0", "clig=0"] { if let Ok(f) = t.parse() { fs.push(f); } } }
        let mut a = 0;
        while a < ch.len() {
            let mut b = a + 1; while b < ch.len() && own[b] == own[a] { b += 1; }
            let Some(fi) = own[a] else { a = b; continue }; let face = &self.faces[fi];
            let mut buf = Buffer::new(); let mut at = vec![]; let mut s = String::new();
            for (i, c) in ch[a..b].iter().enumerate() { let c = if c.is_whitespace() { ' ' } else { *c }; for _ in 0..c.len_utf8() { at.push(a + i); } s.push(c); }
            buf.push_str(&s); buf.guess_segment_properties();
            let sh = ShaperFont::new(&face.font);
            if harfrust::shape(&sh, &mut buf, ShapeOptions::new().features(&fs)).is_ok() {
                let g: Vec<(usize, u32, i32, i32, i32)> = buf.glyph_infos().iter().zip(buf.glyph_positions()).map(|(g, p)| (at.get(g.cluster as usize).copied().unwrap_or(a), g.glyph_id, p.x_advance, p.x_offset, p.y_offset)).collect();
                let mut st: Vec<usize> = g.iter().map(|x| x.0).collect(); st.sort(); st.dedup();
                let (mut last, mut pen) = (usize::MAX, 0.0);
                for (c, id, adv, ox, oy) in g {
                    let new = c != last; if new { pen = 0.0; last = c; }
                    let end = st.iter().copied().find(|x| *x > c).unwrap_or(b);
                    out.push(Glyph { face: fi, gid: id, x: xs[c] + (pen + ox as f64 / face.em) * z, dy: oy as f64 / face.em, t: if new { ch[c..end].iter().collect() } else { String::new() } });
                    pen += adv as f64 / face.em;
                }
            }
            a = b;
        }
        out
    }
}
