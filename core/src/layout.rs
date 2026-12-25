//! 판 규칙 (v2.6.4) — 머리 띠(머리도 칸 줄) · 전체 줄 수 · 쪽번호
//!
//! 판 설정 `머리띠` = {줄수: 0|1|2, 줄: [윗줄mm, 아랫줄mm], 같게: bool, 전체줄: N, 줄사이: mm, 틀: 머리 틀 id,
//!                     윗줄pt, 아랫줄pt, 글자맞춤: bool, 없는쪽: "늘림"|"빈자리"}
//!   · 같게 = 머리 줄도 본문 칸과 같은 높이 → 줄 높이 = (판 높이 − 위·아래 여백 − 간격×(N−1)) ÷ N,
//!           머리 = 줄수 × 줄 높이, 본문 = N − 줄수 줄. N을 바꾸면 모든 칸 높이가 같이 변함 (12×14 → 12×13 · 12×15)
//!   · 따로 = 머리 줄 높이는 「줄」 값 그대로, 본문 N − 줄수 줄이 남은 높이를 나눔
//!   · 머리띠가 없으면 예전 규칙(머리높이 · 머리간격 · rows) 그대로 — 예전 문서는 모습이 바뀌지 않음
//! 판 설정 `쪽번호` = {켬, 표지마무리: "표기"|"셈만"|"제외", 모양, 가로, 세로: "여백에"|"칸 안", pt, 굵게, 기울임, 밑줄, 색, 시작}
use crate::util::fv;
use serde_json::{json, Value};

pub const HEAD_KEYS: [&str; 15] = ["줄수", "줄", "같게", "전체줄", "줄사이", "틀", "윗줄pt", "아랫줄pt", "글자맞춤", "없는쪽", "선", "진한색", "연한색", "선자리", "선굵기"];
/// v2.6.8 머리줄 선 자리
pub const LINE_POS: [&str; 4] = ["아래", "위", "위아래", "없음"];
/// v2.6.8 부제 띠 모양
pub const SUB_SHAPES: [&str; 5] = ["막대", "띠", "밑줄", "윗줄", "글자만"];
fn hex(v: &Value) -> bool { v.as_str().map(|c| c.is_empty() || crate::pal::ok(c)).unwrap_or(false) } // v2.6.13: 「$n」(색 묶음 n번)도
/// v2.6.13 칸 제목 꾸밈 값 검사 (mk 그림 · mkw/mkg mm · mkc/lfc 색 · lfs pt · lff 글꼴 · lfw 굵게)
pub fn check_ttl(k: &str, x: &Value) -> Result<(), String> {
    if x.is_null() { return Ok(()); }
    match k {
        "mk" => { let s = x.as_str().unwrap_or(""); if !(s.is_empty() || s.starts_with("data:image/")) { return Err("mk(제목 앞 표시 그림)는 data:image/… 그림 글 (svg · png · jpg)".into()); } if s.len() > 600_000 { return Err("mk 그림이 너무 큽니다 (450KB 안)".into()); } }
        "mkw" | "mkg" => if !matches!(x.as_f64(), Some(f) if (0.0..=30.0).contains(&f)) { return Err(format!("{}는 0~30 mm", k)); },
        "mkc" | "lfc" => if !hex(x) { return Err(format!("{}는 #RRGGBB 또는 $1~$10 (색 묶음 번호)", k)); },
        "lfs" => if !matches!(x.as_f64(), Some(f) if (3.0..=60.0).contains(&f)) { return Err("lfs(제목 글자)는 3~60 pt".into()); },
        "lff" => if !x.is_string() { return Err("lff(제목 글꼴)는 글꼴 이름".into()); },
        "lfw" => if !x.is_boolean() { return Err("lfw(제목 굵게)는 true|false".into()); },
        _ => {}
    }
    Ok(())
}
/// 머리줄 선 값 검사 (판 머리띠 · 쪽.머리 같은 이름)
pub fn check_line(k: &str, x: &Value) -> Result<(), String> {
    if x.is_null() { return Ok(()); }
    match k {
        "선자리" => if !x.as_str().map(|s| LINE_POS.contains(&s)).unwrap_or(false) { return Err(format!("선자리는 {}", LINE_POS.join(" · "))); },
        "선굵기" => if !matches!(x.as_f64(), Some(f) if (0.1..=3.0).contains(&f)) { return Err("선굵기는 0.1~3 mm".into()); },
        "선색" => if !hex(x) { return Err("선색은 #RRGGBB".into()); },
        _ => {}
    }
    Ok(())
}
/// 부제 띠 값 검사 (칸.꾸밈 sub)
pub fn check_sub(v: &Value) -> Result<(), String> {
    if v.is_null() { return Ok(()); }
    let o = v.as_object().ok_or("sub(부제 띠)는 {켬, pt, 모양, 색, 글색, 높이} 묶음")?;
    for (k, x) in o {
        if x.is_null() { continue; }
        match k.as_str() {
            "켬" => if !x.is_boolean() { return Err("sub.켬은 true|false".into()); },
            "pt" => if !matches!(x.as_f64(), Some(f) if (3.0..=40.0).contains(&f)) { return Err("sub.pt는 3~40".into()); },
            "모양" => if !x.as_str().map(|s| SUB_SHAPES.contains(&s)).unwrap_or(false) { return Err(format!("sub.모양은 {}", SUB_SHAPES.join(" · "))); },
            "색" | "글색" => if !hex(x) { return Err(format!("sub.{}은 #RRGGBB 또는 $1~$10", k)); },
            "높이" => if !matches!(x.as_f64(), Some(f) if (2.0..=40.0).contains(&f)) { return Err("sub.높이는 2~40 mm".into()); },
            _ => return Err(format!("sub(부제 띠)에 모르는 값 「{}」 (켬 · pt · 모양 · 색 · 글색 · 높이)", k)),
        }
    }
    Ok(())
}
pub const PNO_KEYS: [&str; 12] = ["켬", "표지마무리", "모양", "가로", "세로", "pt", "굵게", "기울임", "밑줄", "색", "시작", "간격"];
pub const PNO_SHAPES: [&str; 7] = ["01", "1", "-1-", "(1)", "p.1", "1 / N", "01 / N"];

fn r2(x: f64) -> f64 { (x * 100.0).round() / 100.0 }

/// 머리띠가 켜져 있는지
pub fn head_on(p: &Value) -> bool { p["머리띠"].is_object() }

/// 판 값에 머리띠 · 쪽번호 규칙을 풀어 넣음 (rows · 머리높이 · 머리간격 · mt · 머리줄높이 · mb(칸 안 쪽번호) · footY)
pub fn derive(p: &mut Value) {
    crate::mend::clamp_pan(p); // v2.6.22 화면이 멈추는 큰 수
    let h = fv(&p["h"]);
    let mb0 = fv(&p["mb"]);
    // 쪽번호를 칸 영역 안에 두면 그 높이만큼 칸 아래 끝을 올림
    let pn = p["쪽번호"].clone();
    if pn.is_object() && pn["켬"].as_bool() != Some(false) && pn["세로"].as_str() == Some("칸 안") {
        let pt = pn["pt"].as_f64().unwrap_or(7.0).clamp(4.0, 30.0);
        let band = r2(pt * 0.3528 * 1.4 + fv(&pn["간격"]).max(1.5));
        p["mb"] = json!(r2(mb0 + band));
        p["footY"] = json!(r2(h - mb0 - band / 2.0));
        p["쪽번호띠"] = json!(band);
    } else if pn.is_object() && pn["세로"].as_str() == Some("여백에") {
        p["footY"] = json!(r2(h - mb0 / 2.0));
    }
    if !head_on(p) { return; }
    let hb = p["머리띠"].clone();
    let rows0 = p["rows원래"].as_i64().or(p["rows"].as_i64()).unwrap_or(12);
    p["rows원래"] = json!(rows0);
    let nh = hb["줄수"].as_i64().unwrap_or(2).clamp(0, 2);
    let n = hb["전체줄"].as_i64().unwrap_or(rows0 + 2).clamp(nh + 4, 40);
    let rgut = fv(&p["rgut"]);
    let top = fv(&p["hdrTop"]);
    let avail = h - top - fv(&p["mb"]);
    let same = hb["같게"].as_bool().unwrap_or(false);
    let rows = n - nh;
    let (lines, head, gap): (Vec<f64>, f64, f64) = if same {
        let rh = (avail - (n as f64 - 1.0) * rgut) / n as f64;
        let ls: Vec<f64> = (0..nh).map(|_| r2(rh)).collect();
        let head = if nh > 0 { nh as f64 * rh + (nh as f64 - 1.0) * rgut } else { 0.0 };
        (ls, head, if nh > 0 { rgut } else { 0.0 })
    } else {
        let given: Vec<f64> = hb["줄"].as_array().map(|a| a.iter().map(fv).collect()).unwrap_or_default();
        let hh0 = fv(&p["머리높이"]);
        let def = [r2(hh0 * 0.4), r2(hh0 * 0.6)];
        let ls: Vec<f64> = (0..nh as usize).map(|i| given.get(i).copied().filter(|x| *x > 0.0).unwrap_or(if nh == 1 { hh0 } else { def[i] }).clamp(2.0, 80.0)).collect();
        let inner = fv(&hb["줄사이"]).max(0.0);
        let head = ls.iter().sum::<f64>() + if nh > 1 { inner } else { 0.0 };
        let gap = if nh > 0 { p.get("머리간격").map(fv).unwrap_or(rgut) } else { 0.0 };
        (ls, head, gap)
    };
    p["rows"] = json!(rows);
    p["머리높이"] = json!(r2(head));
    p["머리간격"] = json!(r2(gap));
    p["머리줄높이"] = json!(lines);
    p["머리줄사이"] = json!(if same { rgut } else { fv(&hb["줄사이"]).max(0.0) });
    p["mt"] = json!(r2(top + head + gap));
}

/// 쪽번호 글: shape 모양, n 번호, total 전체
pub fn pno_text(shape: &str, n: usize, total: usize) -> String {
    match shape {
        "1" => n.to_string(),
        "-1-" => format!("- {} -", n),
        "(1)" => format!("({})", n),
        "p.1" => format!("p.{}", n),
        "1 / N" => format!("{} / {}", n, total),
        "01 / N" => format!("{:02} / {:02}", n, total),
        _ => format!("{:02}", n),
    }
}

/// 판.설정 값 검사 (머리띠 · 쪽번호)
pub fn check_set(key: &str, v: &Value) -> Result<(), String> {
    if v.is_null() { return Ok(()); }
    let o = v.as_object().ok_or(format!("「{}」는 {{…}} 묶음입니다", key))?;
    let keys: &[&str] = if key == "머리띠" { &HEAD_KEYS } else { &PNO_KEYS };
    for (k, x) in o {
        if !keys.contains(&k.as_str()) { return Err(format!("「{}」에 모르는 값 「{}」 (쓸 수 있는 것: {})", key, k, keys.join(" · "))); }
        match (key, k.as_str()) {
            ("머리띠", "줄수") => { if !matches!(x.as_i64(), Some(0..=2)) { return Err("머리띠.줄수는 0 · 1 · 2".into()); } }
            ("머리띠", "전체줄") => { if !matches!(x.as_i64(), Some(6..=40)) { return Err("머리띠.전체줄은 6~40".into()); } }
            ("머리띠", "없는쪽") => { if !matches!(x.as_str(), Some("늘림" | "빈자리")) { return Err("머리띠.없는쪽은 늘림 · 빈자리".into()); } }
            ("머리띠", "선자리" | "선굵기") => check_line(k, x).map_err(|e| format!("머리띠.{}", e))?,
            ("쪽번호", "모양") => { if !x.as_str().map(|s| PNO_SHAPES.contains(&s)).unwrap_or(false) { return Err(format!("쪽번호.모양은 {}", PNO_SHAPES.join(" · "))); } }
            ("쪽번호", "표지마무리") => { if !matches!(x.as_str(), Some("표기" | "셈만" | "제외")) { return Err("쪽번호.표지마무리는 표기 · 셈만 · 제외".into()); } }
            ("쪽번호", "세로") => { if !matches!(x.as_str(), Some("여백에" | "칸 안")) { return Err("쪽번호.세로는 여백에 · 칸 안".into()); } }
            ("쪽번호", "가로") => { if !matches!(x.as_str(), Some("가운데" | "왼쪽" | "오른쪽" | "바깥")) { return Err("쪽번호.가로는 가운데 · 왼쪽 · 오른쪽 · 바깥".into()); } }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn base() -> Value { json!({"w": 297, "h": 210, "ml": 14, "mr": 14, "mt": 34.0, "mb": 17.5, "gut": 2.4, "rgut": 3.0, "hdrTop": 16.5, "footY": 201.5, "cols": 12, "rows": 12, "머리높이": 15.05, "머리간격": 2.45}) }
    #[test]
    fn legacy_unchanged() { let mut p = base(); derive(&mut p); assert_eq!(p["rows"], 12); assert_eq!(p["mt"], 34.0); }
    #[test]
    fn same_rows() {
        for n in [13, 14, 15] {
            let mut p = base(); p["머리띠"] = json!({"같게": true, "전체줄": n}); derive(&mut p);
            assert_eq!(p["rows"].as_i64().unwrap(), n - 2);
            // 본문 줄 높이 = 머리 줄 높이
            let rows = p["rows"].as_f64().unwrap();
            let rh = (210.0 - fv(&p["mt"]) - 17.5 - (rows - 1.0) * 3.0) / rows;
            assert!((rh - fv(&p["머리줄높이"][0])).abs() < 0.02, "n={} rh={} head={}", n, rh, p["머리줄높이"][0]);
        }
    }
    #[test]
    fn apart() {
        let mut p = base(); p["머리띠"] = json!({"줄": [6, 9]}); derive(&mut p);
        assert_eq!(p["rows"], 12); assert_eq!(p["머리높이"], 15.0); assert!((fv(&p["mt"]) - 33.95).abs() < 0.01);
        let mut q = base(); q["머리띠"] = json!({"줄수": 1, "줄": [7]}); derive(&mut q); assert_eq!(q["rows"], 13);
    }
    #[test]
    fn pno_inside() { let mut p = base(); p["쪽번호"] = json!({"세로": "칸 안", "pt": 7}); derive(&mut p); assert!(fv(&p["mb"]) > 17.5); assert_eq!(pno_text("-1-", 3, 9), "- 3 -"); }
}
