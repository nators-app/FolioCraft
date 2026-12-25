//! v2.6.27 출력 자리 셈 — 문서 페이지를 어느 용지의 어디에 얼마나 크게 놓는지. 출력 창의 미리보기와 PDF가 같은 셈을 씀
//! 설정이 비어 있으면 언제나 문서 크기 그대로 (가로 문서 = 가로 용지)
use serde_json::{json, Value};

/// 재단선이 놓이는 바깥 자리 (mm)
pub const MARK: f64 = 8.0;
#[derive(Clone, Debug, PartialEq)]
pub struct Lay {
    /// 용지 (mm)
    pub w: f64, pub h: f64,
    /// 페이지가 놓이는 자리 [왼, 위, 너비, 높이] (mm) — 한 장에 1 · 2 · 4개
    pub at: Vec<[f64; 4]>,
    /// 문서 1mm가 용지에서 몇 mm인지
    pub k: f64,
    /// 페이지 밖으로 더 그리는 너비 (용지에서 mm)
    pub bleed: f64,
    pub marks: bool,
}
impl Lay {
    /// 용지 밖으로 나가 잘리는 페이지가 있는지
    pub fn cut(&self) -> bool { self.at.iter().any(|r| r[0] < -0.1 || r[1] < -0.1 || r[0] + r[2] > self.w + 0.1 || r[1] + r[3] > self.h + 0.1) }
    /// 재단선 (용지 mm, x1 y1 x2 y2). 한 장에 한 페이지일 때만
    pub fn lines(&self) -> Vec<[f64; 4]> {
        let Some(r) = self.at.first().filter(|_| self.marks && self.at.len() == 1) else { return vec![] };
        let (a, b, g) = (r[0], r[1], self.bleed + 1.0);
        let (c, d, e) = (a + r[2], b + r[3], self.bleed + MARK - 1.0);
        let mut o = vec![];
        for x in [a, c] { o.push([x, b - e, x, b - g]); o.push([x, d + g, x, d + e]); }
        for y in [b, d] { o.push([a - e, y, a - g, y]); o.push([c + g, y, c + e, y]); }
        o
    }
}
fn n(v: &Value, d: f64) -> f64 { v.as_f64().filter(|x| x.is_finite()).unwrap_or(d) }
/// doc = 문서 페이지 크기 (mm)
pub fn lay(doc: (f64, f64), set: &Value) -> Lay {
    let (dw, dh) = (doc.0.max(1.0), doc.1.max(1.0));
    let up = match set["모아찍기"].as_u64() { Some(2) => 2, Some(4) => 4, _ => 1usize };
    let marks = up == 1 && set["재단선"] == true;
    let bleed = if up == 1 { n(&set["도련"], 0.0).clamp(0.0, 20.0) } else { 0.0 };
    let out = bleed + if marks { MARK } else { 0.0 };
    let own = &set["용지"];
    let (w, h) = if own.is_object() { (n(&own["w"], dw).clamp(20.0, 3000.0), n(&own["h"], dh).clamp(20.0, 3000.0)) } else { (dw + out * 2.0, dh + out * 2.0) };
    let m = n(&set["여백"], 0.0).clamp(0.0, w.min(h) * 0.4);
    // 줄이거나 늘릴 때만 배율이 바뀜. 여백 · 모아찍기는 언제나 자리에 맞춤
    let fit = up > 1 || m > 0.0 || own.is_object() && set["맞춤"] == "맞추기";
    let pad = m.max(if fit { out } else { 0.0 });
    let gap = if up > 1 { 4.0 } else { 0.0 };
    let (aw, ah) = (w - pad * 2.0, h - pad * 2.0);
    let size = |c: f64, r: f64| ((aw - gap * (c - 1.0)) / c / dw).min((ah - gap * (r - 1.0)) / r / dh);
    let (c, r) = match up { 2 => if size(2.0, 1.0) >= size(1.0, 2.0) - 1e-9 { (2, 1) } else { (1, 2) }, 4 => (2, 2), _ => (1, 1) };
    let k = if fit { size(c as f64, r as f64).max(0.01) } else { 1.0 };
    let (pw, ph) = (dw * k, dh * k);
    let (cw, ch) = ((aw - gap * (c - 1) as f64) / c as f64, (ah - gap * (r - 1) as f64) / r as f64);
    let at = (0..up).map(|i| { let (x, y) = (i % c, i / c); [pad + x as f64 * (cw + gap) + (cw - pw) / 2.0, pad + y as f64 * (ch + gap) + (ch - ph) / 2.0, pw, ph] }).collect();
    Lay { w, h, at, k, bleed, marks }
}
/// 직접 적은 페이지 「1-3, 7」 → 차례 (0부터). all = 고를 수 있는 페이지 수
pub fn picks(text: &str, all: usize) -> Result<Vec<usize>, String> {
    let mut o = vec![];
    for part in text.split([',', ' ', '·']).map(|x| x.trim()).filter(|x| !x.is_empty()) {
        let mut it = part.splitn(2, ['-', '~']).map(|x| x.trim().parse::<usize>());
        let (a, b) = match (it.next(), it.next()) { (Some(Ok(a)), None) => (a, a), (Some(Ok(a)), Some(Ok(b))) => (a.min(b), a.max(b)), _ => return Err(format!("「{}」을(를) 알 수 없습니다. 1-3, 7 처럼 적어 주세요", part)) };
        if a == 0 || b > all { return Err(format!("페이지는 1부터 {}까지입니다", all)); }
        for p in a - 1..b { if !o.contains(&p) { o.push(p); } }
    }
    if o.is_empty() { Err("페이지를 1-3, 7 처럼 적어 주세요".into()) } else { Ok(o) }
}
/// 아무것도 바꾸지 않은 설정인가 (문서 크기 그대로 한 장에 한 페이지)
pub fn plain(doc: (f64, f64), set: &Value) -> bool { let l = lay(doc, set); l.at.len() == 1 && !l.marks && l.bleed == 0.0 && (l.w - doc.0).abs() < 0.05 && (l.h - doc.1).abs() < 0.05 && (l.k - 1.0).abs() < 1e-6 }
/// 설정 하나 (용지가 없으면 문서 크기)
pub fn set(paper: Option<(f64, f64)>, fit: bool, up: u64, margin: f64, dpi: f64, marks: bool, bleed: f64) -> Value {
    json!({"여백": margin, "용지": paper.map(|p| json!({"w": p.0, "h": p.1})), "맞춤": if fit { "맞추기" } else { "그대로" }, "모아찍기": up, "해상도": dpi, "재단선": marks, "도련": bleed})
}
#[cfg(test)]
mod tests {
    use super::*;
    const SIZES: [(f64, f64); 5] = [(297.0, 210.0), (210.0, 297.0), (420.0, 297.0), (210.0, 210.0), (338.67, 190.5)];
    #[test]
    fn empty_setting_is_the_document() {
        for d in SIZES { for s in [json!(null), json!({}), set(None, false, 1, 0.0, 0.0, false, 0.0), set(None, true, 1, 0.0, 0.0, false, 0.0)] {
            let l = lay(d, &s); assert_eq!((l.w, l.h, l.k), (d.0, d.1, 1.0)); assert_eq!(l.at, vec![[0.0, 0.0, d.0, d.1]]); assert!(plain(d, &s));
        } }
    }
    #[test]
    fn stays_inside_and_keeps_shape() {
        for d in SIZES { for p in [None, Some((210.0, 297.0)), Some((297.0, 210.0))] { for up in [1, 2, 4] { for m in [0.0, 10.0] { for b in [0.0, 3.0] {
            let l = lay(d, &set(p, true, up, m, 0.0, b > 0.0, b));
            assert_eq!(l.at.len(), up as usize); assert!(!l.cut(), "{:?} {:?}", d, l);
            for r in &l.at { assert!((r[2] / r[3] - d.0 / d.1).abs() < 1e-6); }
            for x in l.lines() { assert!(x[0] >= -0.01 && x[1] >= -0.01 && x[2] <= l.w + 0.01 && x[3] <= l.h + 0.01, "{:?} {:?}", d, x); }
        } } } } }
    }
    #[test]
    fn typed_pages() {
        assert_eq!(picks("1-3, 7", 9), Ok(vec![0, 1, 2, 6])); assert_eq!(picks("3~2 2", 9), Ok(vec![1, 2]));
        for bad in ["", "0", "10", "a", "1-", "1-99999999"] { assert!(picks(bad, 9).is_err(), "{}", bad); }
    }
    #[test]
    fn real_size_marks_and_two_up() {
        let l = lay((420.0, 297.0), &set(Some((297.0, 210.0)), false, 1, 0.0, 0.0, false, 0.0)); assert_eq!(l.k, 1.0); assert!(l.cut());
        let l = lay((297.0, 210.0), &set(None, false, 1, 0.0, 0.0, true, 3.0)); assert_eq!((l.w, l.h), (319.0, 232.0)); assert_eq!(l.at[0], [11.0, 11.0, 297.0, 210.0]); assert_eq!(l.lines().len(), 8);
        let l = lay((297.0, 210.0), &set(Some((210.0, 297.0)), true, 2, 0.0, 0.0, false, 0.0)); assert!(l.at[0][0] == l.at[1][0] && l.at[1][1] > l.at[0][1]);
        assert!(!plain((297.0, 210.0), &set(Some((210.0, 297.0)), true, 1, 0.0, 0.0, false, 0.0)));
    }
}
