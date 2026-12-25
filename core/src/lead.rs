//! v2.6.14 꺾쇠 주기의 자리 셈 — 화면과 명령줄이 같은 식을 씀 (자리는 모두 쪽 위 mm)
use serde_json::Value;

pub const FORMS: [&str; 5] = ["자동", "가로", "세로", "사선", "곧게"];
pub const HEADS: [&str; 4] = ["점", "화살", "동그라미", "없음"];
pub fn ends(d: &Value) -> Vec<[f64; 2]> {
    d["끝"].as_array().map(|a| a.iter().filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?])).collect()).unwrap_or_default()
}
/// 글 칸 r → 가리키는 곳 t 까지의 꺾은 선. 꼴: 자동 | 가로(ㄱ — 옆으로 나와 꺾임) | 세로(ㄴ — 위아래로 나와 꺾임) | 사선 | 곧게. 밑줄 = 글 아래를 지나감
pub fn path(r: [f64; 4], t: [f64; 2], d: &Value) -> Vec<[f64; 2]> {
    let (x0, x1, y0, y1) = (r[0], r[0] + r[2], r[1], r[1] + r[3]);
    let form = d["꼴"].as_str().unwrap_or("자동");
    let under = d["밑줄"] == true;
    let ay = if under { y1 } else { (y0 + y1) / 2.0 };
    let left = t[0] < (x0 + x1) / 2.0;
    let (near, far) = if left { (x0, x1) } else { (x1, x0) };
    let inside = t[0] > x0 && t[0] < x1;
    let mut p: Vec<[f64; 2]> = vec![];
    if under { p.push([far, y1]); }
    match form {
        "세로" => {
            let cx = if under { near } else { (x0 + x1) / 2.0 };
            let sy = if under { y1 } else if t[1] < y0 { y0 } else { y1 };
            p.push([cx, sy]); p.push([cx, t[1]]);
        }
        "사선" => { let s = if left { near - 4.0 } else { near + 4.0 }; p.push([near, ay]); p.push([s, ay]); }
        "곧게" => p.push([if inside && !under { t[0] } else { near }, if inside && !under { if t[1] < y0 { y0 } else { y1 } } else { ay }]),
        _ => {
            if inside && (t[1] < y0 || t[1] > y1) { // 바로 위 · 아래
                p.push([t[0], if under || t[1] > y1 { y1 } else { y0 }]);
            } else { p.push([near, ay]); if (t[1] - ay).abs() > 0.3 { p.push([t[0], ay]); } }
        }
    }
    p.push(t);
    let mut o: Vec<[f64; 2]> = vec![];
    for q in p { if o.last().map(|l| (l[0] - q[0]).hypot(l[1] - q[1]) > 0.005).unwrap_or(true) { o.push(q); } }
    if o.len() == 1 { o.push(t); }
    o
}
/// 선 끝 모양 (b → e 방향)
pub fn head_svg(kind: &str, b: [f64; 2], e: [f64; 2], w: f64, col: &str) -> String {
    match kind {
        "없음" => String::new(),
        "동그라미" => format!(r##"<circle cx="{:.3}" cy="{:.3}" r="{:.3}" fill="#fff" stroke="{}" stroke-width="{:.3}"/>"##, e[0], e[1], (w * 3.2).max(0.7), col, w),
        "화살" => {
            let l = (e[0] - b[0]).hypot(e[1] - b[1]).max(1e-6);
            let (ux, uy) = ((e[0] - b[0]) / l, (e[1] - b[1]) / l);
            let (s, h) = ((w * 7.0).max(1.6), (w * 2.4).max(0.55));
            let (bx, by) = (e[0] - ux * s, e[1] - uy * s);
            format!(r#"<polygon points="{:.3},{:.3} {:.3},{:.3} {:.3},{:.3}" fill="{}"/>"#, e[0], e[1], bx - uy * h, by + ux * h, bx + uy * h, by - ux * h, col)
        }
        _ => format!(r#"<circle cx="{:.3}" cy="{:.3}" r="{:.3}" fill="{}"/>"#, e[0], e[1], (w * 2.4).max(0.55), col),
    }
}
/// 명령으로 들어온 값 검사
pub fn check(d: &Value) -> Result<(), String> {
    let e = ends(d);
    if e.is_empty() || e.len() != d["끝"].as_array().map(|a| a.len()).unwrap_or(0) { return Err("「끝」은 [[x, y], …] (쪽 위 mm) 하나 이상입니다".into()); }
    if let Some(f) = d["꼴"].as_str() { if !FORMS.contains(&f) { return Err(format!("「꼴」은 {} 가운데 하나입니다", FORMS.join(" · "))); } }
    if let Some(f) = d["머리"].as_str() { if !HEADS.contains(&f) { return Err(format!("「머리」는 {} 가운데 하나입니다", HEADS.join(" · "))); } }
    if let Some(c) = d["색"].as_str() { if !crate::pal::ok(c) { return Err("「색」은 #RRGGBB 또는 $1~$10".into()); } }
    Ok(())
}
#[cfg(test)]
mod t {
    use super::*;
    use serde_json::json;
    #[test]
    fn bends() {
        let r = [100.0, 50.0, 40.0, 6.0];
        assert_eq!(path(r, [80.0, 90.0], &json!({})), vec![[100.0, 53.0], [80.0, 53.0], [80.0, 90.0]]); // ㄱ
        assert_eq!(path(r, [80.0, 90.0], &json!({"꼴": "세로"})), vec![[120.0, 56.0], [120.0, 90.0], [80.0, 90.0]]); // ㄴ
        assert_eq!(path(r, [160.0, 20.0], &json!({"밑줄": true})), vec![[100.0, 56.0], [140.0, 56.0], [160.0, 56.0], [160.0, 20.0]]);
        assert_eq!(path(r, [120.0, 90.0], &json!({})), vec![[120.0, 56.0], [120.0, 90.0]]);
        assert!(check(&json!({"끝": [[1, 2]], "꼴": "ㄱ"})).is_err());
        assert!(check(&json!({"끝": [[1, 2]], "꼴": "가로"})).is_ok());
    }
}
