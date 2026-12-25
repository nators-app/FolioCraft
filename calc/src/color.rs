//! 색 대비 (WCAG 2 상대 밝기)
use crate::*;
pub fn hex(s: &str) -> R<[f64; 3]> {
    let h = s.trim().trim_start_matches('#');
    let h: String = if h.len() == 3 && h.is_ascii() { h.chars().flat_map(|c| [c, c]).collect() } else { h.into() };
    if h.len() != 6 || !h.is_ascii() { return Err(format!("색 「{}」은(는) #RRGGBB 꼴이어야 합니다", s)); }
    let g = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).map(|v| v as f64).map_err(|_| format!("색 「{}」을(를) 읽지 못했습니다", s));
    Ok([g(0)?, g(2)?, g(4)?])
}
pub fn to_hex(c: [f64; 3]) -> String { format!("#{:02X}{:02X}{:02X}", c[0].round() as u8, c[1].round() as u8, c[2].round() as u8) }
pub fn lum(c: [f64; 3]) -> f64 { let f = |x: f64| { let x = x / 255.0; if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } }; 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2]) }
pub fn ratio(a: [f64; 3], b: [f64; 3]) -> f64 { let (x, y) = (lum(a), lum(b)); (x.max(y) + 0.05) / (x.min(y) + 0.05) }
/// 큰 글(18pt, 굵으면 14pt부터)은 3, 나머지는 4.5
pub fn need(pt: f64, bold: bool) -> f64 { if pt >= 18.0 || bold && pt >= 14.0 { 3.0 } else { 4.5 } }
/// 검정 · 흰색 쪽으로 조금씩 섞어 처음 통과하는 색
pub fn fix(fg: [f64; 3], bg: [f64; 3], want: f64) -> [f64; 3] {
    let to = if ratio([0.0; 3], bg) >= ratio([255.0; 3], bg) { 0.0 } else { 255.0 };
    for i in 0..=100 { let k = i as f64 / 100.0; let c = fg.map(|x| (x + (to - x) * k).round()); if ratio(c, bg) >= want { return c; } }
    [to; 3]
}
pub fn tool(a: &Value) -> R<Value> {
    let mut out = vec![];
    for p in a["짝"].as_array().ok_or("「짝」 목록이 필요합니다")? {
        let (f, b) = (hex(text(p, "글색")?)?, hex(text(p, "바탕")?)?);
        let (r, n) = (ratio(f, b), need(p["pt"].as_f64().unwrap_or(9.0), p["굵게"].as_bool().unwrap_or(false)));
        let mut o = json!({"대비": (r * 100.0).floor() / 100.0, "기준": n, "읽힘": r >= n});
        if r < n { o["권하는글색"] = json!(to_hex(fix(f, b, n))); }
        out.push(o);
    }
    Ok(json!({"짝": out}))
}
