//! v2.6.20 직접 그린 선 · 원 — 칸 크기가 바뀌면 좌표만 다시 계산 (선 굵기가 가로 · 세로로 다르게 늘어나지 않게)
//! 형식은 그대로: 「vb」를 칸 크기(mm)에 맞추고 좌표를 같은 비율로 옮겨 적음
use serde_json::{json, Value};

fn r3(v: f64) -> f64 { (v * 1000.0).round() / 1000.0 }

/// 속성 name="수" 를 f(수)로 바꿈
fn map_attr(el: &str, name: &str, f: impl Fn(f64) -> f64) -> Option<String> {
    let pat = format!(" {}=\"", name);
    let a = el.find(&pat)? + pat.len();
    let b = a + el.get(a..)?.find('"')?;
    let v: f64 = el.get(a..b)?.trim().parse().ok()?;
    Some(format!("{}{}{}", el.get(..a)?, r3(f(v)), el.get(b..)?))
}

/// dat이 직접 그린 선 · 원 하나이고 vb가 칸 크기(w × h mm)와 다르면 고친 dat
pub fn refit(dat: &Value, w: f64, h: f64) -> Option<Value> {
    if dat["종류"] != "도형" || dat["par"] != "none" { return None; }
    let vb = dat["vb"].as_array()?;
    let n = |i: usize| vb.get(i).and_then(|v| v.as_f64());
    let (x0, y0, ow, oh) = (n(0)?, n(1)?, n(2)?, n(3)?);
    let (w, h) = (r3(w), r3(h));
    if x0 != 0.0 || y0 != 0.0 || ow <= 0.0 || oh <= 0.0 || w <= 0.0 || h <= 0.0 { return None; }
    if (ow - w).abs() < 0.01 && (oh - h).abs() < 0.01 { return None; }
    let el = dat["svg"].as_str()?.trim();
    // 요소 하나뿐 · 옮김(transform)이 없는 것만
    let tags = el.matches('<').count();
    if tags > 2 || (tags == 2 && !el.contains("</")) || el.contains("transform=") { return None; }
    let (sx, sy) = (w / ow, h / oh);
    let new = if el.starts_with("<line ") {
        let e = map_attr(el, "x1", |v| v * sx)?;
        let e = map_attr(&e, "x2", |v| v * sx)?;
        let e = map_attr(&e, "y1", |v| v * sy)?;
        map_attr(&e, "y2", |v| v * sy)?
    } else if el.starts_with("<ellipse ") {
        // 테두리 안쪽 여유(반 굵기)는 그대로
        let e = map_attr(el, "rx", |v| (w / 2.0 - (ow / 2.0 - v)).max(0.05))?;
        let e = map_attr(&e, "ry", |v| (h / 2.0 - (oh / 2.0 - v)).max(0.05))?;
        let e = map_attr(&e, "cx", |v| v * sx)?;
        map_attr(&e, "cy", |v| v * sy)?
    } else {
        return None;
    };
    let mut d = dat.clone();
    d["vb"] = json!([0, 0, w, h]);
    d["svg"] = json!(new);
    Some(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ellipse_keeps_stroke_when_resized() {
        let d = json!({"종류": "도형", "vb": [0, 0, 40, 40], "par": "none", "svg": r#"<ellipse cx="20" cy="20" rx="19.87" ry="19.87" stroke="black" stroke-width="0.25" fill="none"/>"#});
        let n = refit(&d, 120.0, 10.0).expect("fit");
        assert_eq!(n["vb"], json!([0, 0, 120.0, 10.0]));
        let s = n["svg"].as_str().unwrap_or("");
        assert!(s.contains(r#"cx="60""#) && s.contains(r#"rx="59.87""#) && s.contains(r#"ry="4.87""#) && s.contains(r#"stroke-width="0.25""#), "{s}");
        assert!(refit(&n, 120.0, 10.0).is_none());
    }

    #[test]
    fn line_follows_size_and_others_are_left_alone() {
        let d = json!({"종류": "도형", "vb": [0, 0, 10, 10], "par": "none", "svg": r#"<line x1="0" y1="10" x2="10" y2="0" stroke="black"/>"#});
        let n = refit(&d, 20.0, 5.0).expect("fit");
        assert_eq!(n["svg"], json!(r#"<line x1="0" y1="5" x2="20" y2="0" stroke="black"/>"#));
        let many = json!({"종류": "도형", "vb": [0, 0, 10, 10], "par": "none", "svg": "<line x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"/><line x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"/>"});
        assert!(refit(&many, 20.0, 5.0).is_none());
        let keep = json!({"종류": "도형", "vb": [0, 0, 10, 10], "svg": "<line x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"/>"});
        assert!(refit(&keep, 20.0, 5.0).is_none());
    }
}
