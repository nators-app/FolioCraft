//! v2.6.25 편집용지 — 용지 크기 · 방향 · 여백을 한 번에 바꾸는 셈
//! 용지 크기는 국제 표준(ISO 216 · JIS P 0138 · 북미 규격)의 숫자. 새 용지에 칸을 옮기는 규칙은 우리가 정한 것:
//! 종이 끝 · 여백선 · 본문 끝을 서로 맞는 선끼리 잇고 그 사이는 고르게 늘리거나 줄임
//! → 종이 끝에 붙은 칸은 새 종이 끝에, 여백선에 맞춘 칸은 새 여백선에 그대로 붙음
use crate::util::fv;
use serde_json::{json, Value};

/// 이름, 짧은 변, 긴 변 (mm)
pub const SIZES: [(&str, f64, f64); 12] = [
    ("A5", 148.0, 210.0), ("A4", 210.0, 297.0), ("A3", 297.0, 420.0), ("A2", 420.0, 594.0), ("A1", 594.0, 841.0),
    ("B5 (JIS)", 182.0, 257.0), ("B4 (JIS)", 257.0, 364.0), ("레터", 215.9, 279.4), ("리걸", 215.9, 355.6), ("타블로이드", 279.4, 431.8),
    ("화면 16:9", 190.5, 338.67), ("정사각", 210.0, 210.0),
];
fn r2(x: f64) -> f64 { (x * 100.0).round() / 100.0 }
/// 지금 크기의 이름 (없으면 직접 적은 크기)
pub fn name_of(w: f64, h: f64) -> Option<&'static str> {
    let (a, b) = (w.min(h), w.max(h));
    SIZES.iter().find(|s| (s.1 - a).abs() < 0.3 && (s.2 - b).abs() < 0.3).map(|s| s.0)
}
/// 여백 · 간격을 용지 넓이 비율로 (0.5mm 단위)
pub fn scaled(v: f64, from: (f64, f64), to: (f64, f64)) -> f64 {
    let k = ((to.0 * to.1) / (from.0 * from.1).max(1.0)).sqrt();
    (v * k * 2.0).round() / 2.0
}
/// 칸이 들어갈 자리가 남는지 (못 쓰는 값이면 까닭)
pub fn check(p: &Value) -> Result<(), String> {
    for (k, n) in [("w", "너비"), ("h", "높이")] { let x = fv(&p[k]); if !(50.0..=2000.0).contains(&x) { return Err(format!("용지 {}는 50~2000mm 사이로 적어 주세요", n)); } }
    let g = crate::util::Grid::new(p);
    if g.cw < 2.0 { return Err("왼쪽 · 오른쪽 여백이나 칸 간격이 커서 칸이 들어갈 너비가 없습니다".into()); }
    if g.rh < 1.0 { return Err("위 · 아래 여백이나 칸 간격이 커서 칸이 들어갈 높이가 없습니다".into()); }
    Ok(())
}
/// 새 문서 창에서 「화면」 갈래에 보일 크기 (나머지는 「인쇄」)
pub const SCREEN: [&str; 2] = ["화면 16:9", "정사각"];
/// 편집용지에서 고치는 여백 · 간격 이름
pub const EDGES: [&str; 6] = ["hdrTop", "mb", "ml", "mr", "gut", "rgut"];
/// 새 문서 창의 규격 목록: 크기마다 여백 · 간격을 새 문서 기본값(A3)에서 용지 넓이 비율로
pub fn starts() -> Value {
    let b = crate::doc::blank("")["배치표"]["판"].clone();
    let from = (fv(&b["w"]), fv(&b["h"]));
    SIZES.iter().map(|s| {
        let mut o = json!({"n": s.0, "k": if SCREEN.contains(&s.0) { "screen" } else { "print" }, "a": s.1, "b": s.2});
        for k in EDGES { o[k] = json!(scaled(fv(&b[k]), from, (s.1, s.2))); }
        o
    }).collect()
}
fn lines(p: &Value) -> ([f64; 4], [f64; 5]) {
    let (w, h) = (fv(&p["w"]), fv(&p["h"]));
    ([0.0, fv(&p["ml"]), w - fv(&p["mr"]), w], [0.0, fv(&p["hdrTop"]), fv(&p["mt"]), h - fv(&p["mb"]), h])
}
/// 옛 선들 a 위의 자리 x → 새 선들 b 위의 자리
fn along(x: f64, a: &[f64], b: &[f64]) -> f64 {
    let n = a.len() - 1;
    if x <= a[0] { return b[0] + (x - a[0]); }
    if x >= a[n] { return b[n] + (x - a[n]); }
    for i in 0..n {
        if x <= a[i + 1] { let d = a[i + 1] - a[i]; return if d < 1e-6 { b[i] } else { b[i] + (x - a[i]) / d * (b[i + 1] - b[i]) }; }
    }
    b[n]
}
/// mm 자리 [왼, 위, 너비, 높이]를 옛 판에서 새 판으로
pub fn fit(m: [f64; 4], old: &Value, new: &Value) -> [f64; 4] {
    let ((ax, ay), (bx, by)) = (lines(old), lines(new));
    let (x0, x1) = (along(m[0], &ax, &bx), along(m[0] + m[2], &ax, &bx));
    let (y0, y1) = (along(m[1], &ay, &by), along(m[1] + m[3], &ay, &by));
    [r2(x0), r2(y0), r2((x1 - x0).max(0.5)), r2((y1 - y0).max(0.5))]
}
/// 판 설정에 넣을 값: 바뀐 것만. 높이가 바뀌면 아래 여백도 함께 적어 쪽번호가 새 종이 아래로 따라감
pub fn patch(old: &Value, want: &Value) -> Value {
    let mut o = json!({});
    for k in ["w", "h", "ml", "mr", "hdrTop", "mb", "gut", "rgut"] {
        if let Some(x) = want[k].as_f64() { if (x - fv(&old[k])).abs() > 0.004 { o[k] = json!(r2(x)); } }
    }
    if o.get("h").is_some() && o.get("mb").is_none() { o["mb"] = json!(want["mb"].as_f64().unwrap_or(fv(&old["mb"]))); }
    o
}
#[cfg(test)]
mod tests {
    use super::*;
    fn a4() -> Value { json!({"w": 297, "h": 210, "ml": 14, "mr": 14, "hdrTop": 16, "mt": 34, "mb": 18, "gut": 3, "rgut": 3, "cols": 12, "rows": 12}) }
    fn a3() -> Value { json!({"w": 420, "h": 297, "ml": 20, "mr": 20, "hdrTop": 20, "mt": 40, "mb": 20, "gut": 3, "rgut": 3, "cols": 12, "rows": 12}) }
    #[test]
    fn edges_and_margins_stay_put() {
        assert_eq!(fit([0.0, 0.0, 297.0, 210.0], &a4(), &a3()), [0.0, 0.0, 420.0, 297.0]);
        assert_eq!(fit([14.0, 34.0, 269.0, 158.0], &a4(), &a3()), [20.0, 40.0, 380.0, 237.0]);
        let m = [31.3, 50.7, 88.8, 12.4];
        let back = fit(fit(m, &a4(), &a3()), &a3(), &a4());
        for i in 0..4 { assert!((m[i] - back[i]).abs() < 0.02, "{:?} {:?}", m, back); }
        assert_eq!(fit(m, &a4(), &a4()), m);
        assert_eq!(fit([-5.0, 0.0, 10.0, 34.0], &a4(), &a3())[0], -5.0);
    }
    #[test]
    fn every_start_size_makes_a_doc_both_ways() {
        let l = starts(); let l = l.as_array().unwrap(); assert_eq!(l.len(), SIZES.len());
        let a3 = l.iter().find(|s| s["n"] == "A3").unwrap(); assert_eq!((fv(&a3["ml"]), fv(&a3["hdrTop"]), fv(&a3["mb"]), fv(&a3["gut"])), (20.0, 13.0, 19.0, 4.0));
        for s in l { for (w, h) in [("a", "b"), ("b", "a")] {
            let mut p = s.clone(); p["w"] = s[w].clone(); p["h"] = s[h].clone();
            let d = crate::doc::blank_with("t", &p).unwrap_or_else(|e| panic!("{} {}", s["n"], e));
            let q = &d["배치표"]["판"];
            assert_eq!(name_of(fv(&q["w"]), fv(&q["h"])), s["n"].as_str());
            assert!(fv(&q["footY"]) < fv(&q["h"]) && fv(&q["footY"]) > fv(&q["h"]) - fv(&q["mb"]));
        } }
    }
    #[test]
    fn names_checks_patch() {
        assert_eq!(name_of(297.0, 210.0), Some("A4")); assert_eq!(name_of(210.0, 297.0), Some("A4")); assert_eq!(name_of(300.0, 210.0), None);
        assert!(check(&a4()).is_ok());
        let mut p = a4(); p["ml"] = json!(150); p["mr"] = json!(140); assert!(check(&p).is_err());
        let mut p = a4(); p["w"] = json!(10); assert!(check(&p).is_err());
        assert_eq!(patch(&a4(), &a4()), json!({}));
        let mut q = a4(); q["h"] = json!(297); q["w"] = json!(210); assert_eq!(patch(&a4(), &q), json!({"w": 210.0, "h": 297.0, "mb": 18.0}));
        assert_eq!(scaled(14.0, (297.0, 210.0), (420.0, 297.0)), 20.0);
    }
}
