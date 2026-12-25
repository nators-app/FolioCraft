//! v2.6.21 칸 크기를 바꿀 때 안의 표 · 글도 함께 (작가 12-25 「표가 같이 줄게끔」)
//! 새 열쇠는 없음 — 표꼴 {열 · 줄 mm} · 셀꾸밈 {pt · pd · rt} · 글크기 · 복합 칸의 간격 · 줄 · 열 · 조각 글자만 고침
use serde_json::{json, Value};

fn r3(v: f64) -> f64 { (v * 1000.0).round() / 1000.0 }
fn sizes(d: &Value, key: &str) -> Vec<f64> { d["표꼴"][key].as_array().map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect()).unwrap_or_default() }
/// 열 너비 · 줄 높이의 합 (정하지 않은 쪽은 0)
pub fn total(d: &Value) -> [f64; 2] { ["열", "줄"].map(|k| sizes(d, k).iter().sum()) }
fn times(d: &mut Value, key: &str, f: f64) {
    let v = sizes(d, key);
    if v.is_empty() || !f.is_finite() || f <= 0.0 { return; }
    d["표꼴"][key] = json!(v.iter().map(|x| r3(x * f)).collect::<Vec<_>>());
}
/// 안쪽 자리가 from → to(너비 · 높이 mm)로 바뀔 때 열 · 줄도 같은 비율로.
/// 이미 칸보다 큰 표(예전에 칸만 줄인 것)는 새 자리에 꼭 맞춤 — 칸을 도로 키울 때 표가 더 커지지 않게
pub fn shape(d: &mut Value, from: [f64; 2], to: [f64; 2]) {
    let sum = total(d);
    for (i, key) in ["열", "줄"].into_iter().enumerate() {
        if from[i] <= 0.0 || to[i] <= 0.0 || (to[i] - from[i]).abs() < 0.0005 || sum[i] <= 0.0 { continue; }
        times(d, key, to[i] / if sum[i] > from[i] * 1.01 { sum[i] } else { from[i] });
    }
}
/// 표를 자리(너비 · 높이 mm)에 꼭 맞춤 → 글자까지 줄일 때 쓸 비율
pub fn fit(d: &mut Value, to: [f64; 2]) -> f64 {
    let sum = total(d);
    let mut f = f64::INFINITY;
    for (i, key) in ["열", "줄"].into_iter().enumerate() { if sum[i] > 0.0 && to[i] > 0.0 { times(d, key, to[i] / sum[i]); f = f.min(to[i] / sum[i]); } }
    if f.is_finite() { f } else { 1.0 }
}
/// 열 · 줄을 모두 같은 크기로 (전체 크기는 그대로). v를 주면 모두 v mm로
pub fn even(d: &mut Value, key: &str, v: Option<f64>) {
    let n = sizes(d, key);
    if n.is_empty() { return; }
    let x = v.unwrap_or(n.iter().sum::<f64>() / n.len() as f64);
    d["표꼴"][key] = json!(vec![r3(x.clamp(0.5, 1000.0)); n.len()]);
}
/// 모든 열(줄)이 같은 크기면 그 값
pub fn same(d: &Value, key: &str) -> Option<f64> { let v = sizes(d, key); let a = *v.first()?; v.iter().all(|x| (x - a).abs() < 0.01).then_some(a) }
fn cells(d: &Value) -> Vec<(usize, usize)> {
    let ms = crate::xl::merges_of(d);
    let hid = |r: usize, c: usize| ms.iter().any(|m| r >= m[0] && r < m[0] + m[2] && c >= m[1] && c < m[1] + m[3] && (r, c) != (m[0], m[1]));
    let rows = d["표"].as_array().map(|a| a.as_slice()).unwrap_or(&[]);
    let n = rows.iter().map(|r| r.as_array().map(|a| a.len()).unwrap_or(0)).max().unwrap_or(0);
    (0..rows.len()).flat_map(|r| (0..n).map(move |c| (r, c))).filter(|x| !hid(x.0, x.1)).collect()
}
fn pd(d: &Value, x: (usize, usize)) -> Option<Vec<f64>> { d["셀꾸밈"][crate::pal::cell_key(x.0, x.1)]["pd"].as_array().filter(|a| a.len() == 4).map(|a| a.iter().map(|v| v.as_f64().unwrap_or(0.0)).collect()) }
/// 셀 안 여백 (side = 좌우, 아니면 위아래)을 모든 셀에. none = 여백을 정하지 않은 셀에 지금 보이는 여백 [위, 오른, 아래, 왼]
pub fn pad(d: &mut Value, side: bool, v: f64, none: [f64; 4]) {
    for x in cells(d) {
        let mut p = pd(d, x).unwrap_or(none.to_vec());
        for i in if side { [1, 3] } else { [0, 2] } { p[i] = r3(v.clamp(0.0, 50.0)); }
        crate::pal::set_cells(d, &[x], "pd", &json!(p));
    }
}
/// 모든 셀의 좌우(위아래) 여백이 같으면 그 값
pub fn pad_same(d: &Value, side: bool) -> Option<f64> {
    let ix = if side { [1, 3] } else { [0, 2] };
    let mut out = None;
    for x in cells(d) { let p = pd(d, x)?; for i in ix { if *out.get_or_insert(p[i]) != p[i] { return None; } } }
    out
}

fn mul(o: &mut Value, key: &str, f: f64) {
    match o.get_mut(key) {
        Some(Value::Array(a)) => for x in a { if let Some(v) = x.as_f64() { *x = json!(r3(v * f)); } },
        Some(x) => if let Some(v) = x.as_f64() { *x = json!(r3(v * f)); },
        None => {}
    }
}
/// 서식 글 조각의 글자 크기 · 문단 사이
pub fn runs(rt: &mut Value, f: f64) { if let Some(a) = rt.as_array_mut() { for r in a { mul(r, "pt", f); mul(r, "g", f); } } }
/// 칸 꾸밈의 글자 크기 · 제목 글자 · 안쪽 여백 · 들여쓰기 · 부제 띠 (정해 둔 것만)
pub fn style(st: &mut Value, f: f64) {
    for k in ["fs", "lfs", "pd", "pdl", "ti"] { mul(st, k, f); }
    if let Some(s) = st.get_mut("sub") { mul(s, "pt", f); mul(s, "높이", f); }
}
/// 자료 안의 글자 크기 · 셀 여백 · 셀 서식 글, 복합 칸은 사이 간격 · 고정 길이 줄 · 열 · 조각 글자까지
pub fn text(d: &mut Value, f: f64) {
    mul(d, "글크기", f);
    if let Some(m) = d.get_mut("셀꾸밈").and_then(|x| x.as_object_mut()) { for (_, o) in m { mul(o, "pt", f); mul(o, "pd", f); if let Some(rt) = o.get_mut("rt") { runs(rt, f); } } }
    if d["종류"] != "복합" { return; }
    let gap = d["간격"].as_f64().unwrap_or(1.5);
    d["간격"] = json!(r3(gap * f));
    for k in ["줄", "열"] { if let Some(a) = d.get_mut(k).and_then(|x| x.as_array_mut()) { for t in a { if t["방식"] == "mm" { mul(t, "값", f); } } } }
    if let Some(a) = d.get_mut("칸").and_then(|x| x.as_array_mut()) { for p in a {
        // 크기를 정하지 않은 글 · 표 조각은 화면 기본 크기(시안틀 .ptx 6.8pt · .ptbl 6pt)에서
        let base = match p["k"].as_str() { _ if p["text"].as_str().unwrap_or("").is_empty() => None, Some("txt") => Some(6.8), Some("tbl") => Some(6.0), _ => None };
        let Some(fs) = p["my"]["fs"].as_f64().or(p["st"]["fs"].as_f64()).or(base) else { continue };
        if !p["my"].is_object() { p["my"] = json!({}); }
        p["my"]["fs"] = json!(r3(fs * f));
    } }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn t() -> Value { json!({"종류": "표", "표": [["a", "b"], ["c", "d"]], "표꼴": {"열": [60.0, 40.0], "줄": [10.0, 20.0]}, "셀꾸밈": {"0,0": {"pt": 10.0, "pd": [1.0, 2.0, 1.0, 2.0], "rt": [{"t": "a", "pt": 8.0}]}}}) }
    #[test]
    fn shape_goes_with_the_box() {
        let mut d = t(); shape(&mut d, [110.0, 40.0], [55.0, 40.0]);
        assert_eq!(d["표꼴"], json!({"열": [30.0, 20.0], "줄": [10.0, 20.0]}));
        assert_eq!(d["셀꾸밈"], t()["셀꾸밈"]);
    }
    #[test]
    fn too_wide_table_snaps_to_the_box() {
        let mut d = t(); shape(&mut d, [50.0, 40.0], [48.0, 40.0]);
        assert_eq!(total(&d), [48.0, 30.0]);
        let mut d = t(); shape(&mut d, [50.0, 40.0], [100.0, 40.0]);
        assert_eq!(total(&d), [100.0, 30.0]);
        let mut d = t(); assert_eq!(fit(&mut d, [50.0, 60.0]), 0.5);
        assert_eq!(total(&d), [50.0, 60.0]);
    }
    #[test]
    fn letters_go_too() {
        let mut d = t(); text(&mut d, 0.5);
        assert_eq!(d["셀꾸밈"]["0,0"], json!({"pt": 5.0, "pd": [0.5, 1.0, 0.5, 1.0], "rt": [{"t": "a", "pt": 4.0}]}));
        let mut m = json!({"종류": "복합", "간격": 2.0, "줄": [{"방식": "mm", "값": 10.0}, {"방식": "비율", "값": 50.0}], "칸": [{"my": {"fs": 9.0}}, {"k": "img"}, {"k": "txt", "text": "a"}]}); text(&mut m, 0.5);
        assert_eq!(m, json!({"종류": "복합", "간격": 1.0, "줄": [{"방식": "mm", "값": 5.0}, {"방식": "비율", "값": 50.0}], "칸": [{"my": {"fs": 4.5}}, {"k": "img"}, {"k": "txt", "text": "a", "my": {"fs": 3.4}}]}));
    }
    #[test]
    fn even_and_padding() {
        let mut d = t(); even(&mut d, "열", None); assert_eq!(same(&d, "열"), Some(50.0));
        assert_eq!(same(&d, "줄"), None); even(&mut d, "줄", Some(7.0)); assert_eq!(total(&d)[1], 14.0);
        assert_eq!(pad_same(&d, true), None);
        pad(&mut d, true, 3.0, [0.0; 4]); assert_eq!(pad_same(&d, true), Some(3.0));
        assert_eq!(d["셀꾸밈"]["0,0"]["pd"], json!([1.0, 3.0, 1.0, 3.0])); assert_eq!(d["셀꾸밈"]["1,1"]["pd"], json!([0.0, 3.0, 0.0, 3.0]));
    }
}
