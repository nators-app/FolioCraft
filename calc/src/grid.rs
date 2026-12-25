//! 정렬 · 격자 · 축척
use crate::*;
pub fn arr(v: &Value, n: usize, what: &str) -> R<Vec<f64>> {
    let l: Vec<f64> = v.as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default();
    if l.len() != n || l.iter().any(|x| !x.is_finite()) { return Err(format!("「{}」은(는) 숫자 {}개", what, n)); }
    Ok(l)
}
pub fn align(a: &Value) -> R<Value> {
    let src = a["상자"].as_array().filter(|x| !x.is_empty()).ok_or("「상자」 목록이 필요합니다")?;
    let mut b = vec![];
    for x in src { b.push([num(x, "x")?, num(x, "y")?, num(x, "w")?, num(x, "h")?]); }
    let o = b.clone();
    let f = match &a["기준"] {
        Value::Array(_) => { let v = arr(&a["기준"], 4, "기준")?; [v[0], v[1], v[2], v[3]] }
        Value::String(s) if s == "첫째" => b[0],
        _ => { let m = |i: usize| b.iter().map(|r| r[i]).fold(f64::MAX, f64::min); let e = |i: usize| b.iter().map(|r| r[i] + r[i + 2]).fold(f64::MIN, f64::max); [m(0), m(1), e(0) - m(0), e(1) - m(1)] }
    };
    let ops: Vec<&str> = match &a["할일"] { Value::String(s) => vec![s], v => v.as_array().map(|l| l.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default() };
    if ops.is_empty() { return Err("「할일」이 필요합니다".into()); }
    for op in ops {
        let (ax, k) = match op { "왼쪽" => (0, 0.0), "가로가운데" => (0, 0.5), "오른쪽" => (0, 1.0), "위" => (1, 0.0), "세로가운데" => (1, 0.5), "아래" => (1, 1.0), "가로간격" => (0, -1.0), "세로간격" => (1, -1.0), x => return Err(format!("모르는 할일: {}", x)) };
        if k >= 0.0 { for r in b.iter_mut() { r[ax] = f[ax] + (f[ax + 2] - r[ax + 2]) * k; } continue; }
        let mut ix: Vec<usize> = (0..b.len()).collect();
        ix.sort_by(|i, j| (b[*i][ax] + b[*i][ax + 2] / 2.0).total_cmp(&(b[*j][ax] + b[*j][ax + 2] / 2.0)));
        let total: f64 = b.iter().map(|r| r[ax + 2]).sum();
        let given = a["간격"].as_f64();
        let gap = given.unwrap_or(if b.len() > 1 { (f[ax + 2] - total) / (b.len() - 1) as f64 } else { 0.0 });
        let mut p = if given.is_some() { b[ix[0]][ax] } else { f[ax] };
        for i in ix { b[i][ax] = p; p += b[i][ax + 2] + gap; }
    }
    Ok(json!({"상자": src.iter().zip(b.iter().zip(&o)).enumerate().map(|(i, (s, (n, o)))| json!({"이름": if s["이름"].is_null() { json!(i) } else { s["이름"].clone() }, "x": r3(n[0]), "y": r3(n[1]), "dx": r3(n[0] - o[0]), "dy": r3(n[1] - o[1])})).collect::<Vec<_>>()}))
}
fn tracks(start: f64, size: f64, n: usize, gap: f64, w: Option<Vec<f64>>) -> R<Vec<[f64; 2]>> {
    let w = w.filter(|w| !w.is_empty()).unwrap_or(vec![1.0; n.max(1)]);
    let (sum, free) = (w.iter().sum::<f64>(), size - gap * (w.len() - 1) as f64);
    if sum <= 0.0 || free <= 0.0 || w.len() > 500 { return Err("나눌 자리가 모자랍니다 (간격 · 여백이 너무 크거나 나눔 수가 이상함)".into()); }
    let mut p = start;
    Ok(w.iter().map(|k| { let s = free * k / sum; let r = [p, s]; p += s + gap; r }).collect())
}
pub fn grid(a: &Value) -> R<Value> {
    let r = arr(&a["자리"], 4, "자리")?;
    let m = if a["여백"].is_null() { vec![0.0; 4] } else { arr(&a["여백"], 4, "여백")? };
    let ws = |k: &str| a["비율"][k].as_array().map(|l| l.iter().filter_map(|x| x.as_f64()).collect::<Vec<_>>());
    let n = |k: &str| a[k].as_u64().unwrap_or(1).min(500) as usize;
    let g = |k: &str| a[k].as_f64().unwrap_or(0.0);
    let xs = tracks(r[0] + m[3], r[2] - m[1] - m[3], n("열"), g("가로간격"), ws("열"))?;
    let ys = tracks(r[1] + m[0], r[3] - m[0] - m[2], n("줄"), g("세로간격"), ws("줄"))?;
    let p = |v: &[[f64; 2]]| v.iter().map(|t| json!([r3(t[0]), r3(t[1])])).collect::<Vec<_>>();
    let mut o = json!({"열": p(&xs), "줄": p(&ys), "알림": "열 = [x, 너비], 줄 = [y, 높이] mm"});
    if let Some(l) = a["점"].as_array() {
        let near = |v: &[[f64; 2]], q: f64| v.iter().flat_map(|t| [t[0], t[0] + t[1]]).min_by(|a, b| (a - q).abs().total_cmp(&(b - q).abs())).unwrap_or(q);
        o["맞춘점"] = l.iter().map(|q| { let (x, y) = (q[0].as_f64().unwrap_or(0.0), q[1].as_f64().unwrap_or(0.0)); json!([r3(near(&xs, x)), r3(near(&ys, y))]) }).collect();
    }
    Ok(o)
}
const STD: [f64; 17] = [1.0, 2.0, 5.0, 10.0, 20.0, 30.0, 50.0, 60.0, 100.0, 150.0, 200.0, 250.0, 300.0, 400.0, 500.0, 600.0, 1000.0];
pub fn scale(a: &Value) -> R<Value> {
    let l = |k: &str| a[k].as_array().map(|l| l.iter().filter_map(|x| x.as_f64()).collect::<Vec<_>>()).unwrap_or_default();
    let real = l("실제"); let mut o = json!({});
    let mut n = a["축척"].as_f64().filter(|n| *n > 0.0);
    if a["칸"].is_array() {
        let c = arr(&a["칸"], 2, "칸")?;
        if real.len() < 2 || c[0] <= 0.0 || c[1] <= 0.0 { return Err("「칸」에 넣으려면 「실제」에 [너비 m, 높이 m]가 필요합니다".into()); }
        let need = (real[0] * 1000.0 / c[0]).max(real[1] * 1000.0 / c[1]);
        let s = STD.iter().chain(&[1200.0, 1500.0, 2000.0, 2500.0, 3000.0, 5000.0, 10000.0]).copied().find(|s| *s >= need - 1e-9).unwrap_or((need / 1000.0).ceil() * 1000.0);
        o["꽉찬축척"] = json!(r3(need)); o["권하는축척"] = json!(s);
        n = n.or(Some(s));
    }
    let n = n.ok_or("「축척」이나 「칸」이 필요합니다")?;
    o["축척"] = json!(format!("1:{}", r3(n)));
    if !real.is_empty() { o["종이mm"] = real.iter().map(|m| r3(m * 1000.0 / n)).collect(); }
    let p = l("종이"); if !p.is_empty() { o["실제m"] = p.iter().map(|m| r3(m * n / 1000.0)).collect(); }
    if a["막대"].is_array() {
        let at = arr(&a["막대"], 2, "막대")?;
        // 종이에서 한 칸이 8~20mm 가 되는 반듯한 길이
        let step = [0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0].into_iter().find(|m| m * 1000.0 / n >= 8.0).unwrap_or(1000.0);
        let w = step * 1000.0 / n;
        let mut s = String::new();
        for i in 0..4 { s += &format!(r##"<rect x="{}" y="{}" width="{}" height="1.2" fill="{}" stroke="#1B272B" stroke-width="0.15"/>"##, r3(at[0] + w * i as f64), r3(at[1]), r3(w), if i % 2 == 0 { "#1B272B" } else { "#FFFFFF" }); }
        for i in 0..5 { s += &format!(r##"<text x="{}" y="{}" font-family="Pretendard,sans-serif" font-size="2.2" text-anchor="middle" fill="#1B272B">{}{}</text>"##, r3(at[0] + w * i as f64), r3(at[1] + 3.8), r3(step * i as f64), if i == 4 { "m" } else { "" }); }
        o["막대svg"] = json!(s);
    }
    Ok(o)
}
