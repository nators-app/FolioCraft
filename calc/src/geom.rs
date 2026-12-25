//! 경로 계산 — 합치기 · 간격 · 재기 (곡선은 오차 안의 직선으로)
use crate::*;
use i_overlay::core::{fill_rule::FillRule, overlay_rule::OverlayRule};
use i_overlay::float::{simplify::SimplifyShape, single::SingleFloatOverlay};
use i_overlay::mesh::float::{outline::offset::OutlineOffset, stroke::offset::StrokeOffset, style::{LineCap, LineJoin, OutlineStyle, StrokeStyle}};
use svgtypes::{SimplePathSegment as S, SimplifyingPathParser};

pub type P = [f64; 2];
pub struct Line { pub p: Vec<P>, pub closed: bool }
/// d → 꺾은선들
pub fn flat(d: &str, tol: f64) -> R<Vec<Line>> {
    let (mut out, mut cur, mut n): (Vec<Line>, Vec<P>, usize) = (vec![], vec![], 0);
    let end = |cur: &mut Vec<P>, out: &mut Vec<Line>, closed: bool| { if cur.len() > 1 { out.push(Line { p: std::mem::take(cur), closed }); } else { cur.clear(); } };
    let bez = |cur: &mut Vec<P>, c: [P; 3]| {
        let a = *cur.last().unwrap_or(&c[0]);
        // 두 번째 차이로 필요한 조각 수를 정함
        let dd = |i: usize| ((a[i] - 2.0 * c[0][i] + c[1][i]).abs()).max((c[0][i] - 2.0 * c[1][i] + c[2][i]).abs());
        let k = ((0.75 * dd(0).hypot(dd(1)) / tol).sqrt().ceil() as usize).clamp(1, 400);
        for i in 1..=k { let t = i as f64 / k as f64; let u = 1.0 - t; let f = |j: usize| u * u * u * a[j] + 3.0 * u * u * t * c[0][j] + 3.0 * u * t * t * c[1][j] + t * t * t * c[2][j]; cur.push([f(0), f(1)]); }
    };
    for s in SimplifyingPathParser::from(d) {
        n += 1; if n > 200_000 { return Err("경로가 너무 깁니다".into()); }
        match s.map_err(|e| format!("경로를 읽지 못했습니다: {}", e))? {
            S::MoveTo { x, y } => { end(&mut cur, &mut out, false); cur.push([x, y]); }
            S::LineTo { x, y } => cur.push([x, y]),
            S::CurveTo { x1, y1, x2, y2, x, y } => bez(&mut cur, [[x1, y1], [x2, y2], [x, y]]),
            S::Quadratic { x1, y1, x, y } => { let a = *cur.last().unwrap_or(&[x1, y1]); let m = |p: f64, q: f64| p + (q - p) * 2.0 / 3.0; bez(&mut cur, [[m(a[0], x1), m(a[1], y1)], [m(x, x1), m(y, y1)], [x, y]]) }
            S::ClosePath => end(&mut cur, &mut out, true),
        }
    }
    end(&mut cur, &mut out, false);
    if out.iter().flat_map(|l| &l.p).any(|p| !p[0].is_finite() || !p[1].is_finite() || p[0].abs() > 1e7 || p[1].abs() > 1e7) { return Err("경로의 숫자가 너무 큽니다".into()); }
    Ok(out)
}
fn area(c: &[P]) -> f64 { (0..c.len()).map(|i| { let (a, b) = (c[i], c[(i + 1) % c.len()]); a[0] * b[1] - b[0] * a[1] }).sum::<f64>() / 2.0 }
fn length(c: &[P], closed: bool) -> f64 { let n = if closed { c.len() } else { c.len() - 1 }; (0..n).map(|i| { let (a, b) = (c[i], c[(i + 1) % c.len()]); (a[0] - b[0]).hypot(a[1] - b[1]) }).sum() }
type Shapes = Vec<Vec<Vec<P>>>;
/// 거의 한 줄 위의 점 빼기 (Douglas–Peucker)
fn thin(c: &[P], tol: f64) -> Vec<P> {
    if c.len() < 5 { return c.to_vec(); }
    let mut keep = vec![false; c.len()]; keep[0] = true; keep[c.len() - 1] = true;
    let mut st = vec![(0, c.len() - 1)];
    while let Some((a, b)) = st.pop() {
        let (p, q) = (c[a], c[b]); let l = (q[0] - p[0]).hypot(q[1] - p[1]);
        let dist = |r: P| if l < 1e-12 { (r[0] - p[0]).hypot(r[1] - p[1]) } else { ((q[0] - p[0]) * (p[1] - r[1]) - (p[0] - r[0]) * (q[1] - p[1])).abs() / l };
        if let Some((i, d)) = (a + 1..b).map(|i| (i, dist(c[i]))).max_by(|x, y| x.1.total_cmp(&y.1)) { if d > tol { keep[i] = true; st.push((a, i)); st.push((i, b)); } }
    }
    c.iter().zip(keep).filter(|x| x.1).map(|x| *x.0).collect()
}
fn to_d(s: &Shapes, tol: f64) -> String {
    let mut d = String::new();
    for c in s.iter().flatten() { for (i, p) in thin(c, tol / 2.0).iter().enumerate() { d += &format!("{}{} {}", if i == 0 { "M" } else { "L" }, r3(p[0]), r3(p[1])); } d.push('Z'); }
    d
}
fn facts(s: &Shapes, n: Option<f64>) -> Value {
    let (mut ar, mut len, mut cx, mut cy) = (0.0, 0.0, 0.0, 0.0);
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for sh in s { for (i, c) in sh.iter().enumerate() {
        let a = area(c).abs() * if i == 0 { 1.0 } else { -1.0 }; ar += a; len += length(c, true);
        let sg = area(c).signum() * if i == 0 { 1.0 } else { -1.0 };
        for j in 0..c.len() { let (p, q) = (c[j], c[(j + 1) % c.len()]); let k = (p[0] * q[1] - q[0] * p[1]) * sg; cx += (p[0] + q[0]) * k / 6.0; cy += (p[1] + q[1]) * k / 6.0; b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]; }
    } }
    if s.is_empty() { return json!({"빈것": true, "넓이": 0}); }
    let mut o = json!({"넓이": r3(ar), "둘레": r3(len), "가운데": [r3(cx / ar), r3(cy / ar)], "상자": [r3(b[0]), r3(b[1]), r3(b[2] - b[0]), r3(b[3] - b[1])], "덩이": s.len(), "구멍": s.iter().map(|x| x.len() - 1).sum::<usize>()});
    if let Some(n) = n { o["실제㎡"] = json!(r3(ar * n * n / 1e6)); o["실제둘레m"] = json!(r3(len * n / 1000.0)); }
    o
}
pub fn path_tool(a: &Value) -> R<Value> {
    let tol = a["오차"].as_f64().unwrap_or(0.02).clamp(0.001, 5.0);
    let ds: Vec<&str> = match &a["d"] { Value::String(s) => vec![s.as_str()], v => v.as_array().map(|l| l.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default() };
    if ds.is_empty() { return Err("「d」가 필요합니다".into()); }
    if ds.iter().map(|d| d.len()).sum::<usize>() > MAX_SVG { return Err("경로가 너무 깁니다".into()); }
    let fr = if a["채움"].as_str() == Some("evenodd") { FillRule::EvenOdd } else { FillRule::NonZero };
    let lines: Vec<Vec<Line>> = ds.iter().map(|d| flat(d, tol)).collect::<R<_>>()?;
    let polys: Vec<Vec<Vec<P>>> = lines.iter().map(|l| l.iter().filter(|c| c.p.len() > 2).map(|c| c.p.clone()).collect()).collect();
    let op = text(a, "할일")?;
    // 하나씩 먼저 다듬어(스스로 겹친 것 · 도는 방향) 그 다음 셈
    let norm = |p: &Vec<Vec<P>>| -> Shapes { p.simplify_shape(fr) };
    let fold = |rule: OverlayRule| -> Shapes { let mut it = polys.iter(); let mut s = norm(it.next().unwrap()); for p in it { s = s.overlay(&norm(p), rule, FillRule::NonZero); } s };
    let many = |s: &str| if polys.len() < 2 { Err(format!("「{}」에는 경로가 둘 이상 필요합니다", s)) } else { Ok(()) };
    let round = (tol * 8.0 / a["거리"].as_f64().unwrap_or(1.0).abs().max(0.05)).sqrt().clamp(0.05, 1.0);
    let join = match a["모서리"].as_str() { Some("둥글") => LineJoin::Round(round), Some("깎기") => LineJoin::Bevel, _ => LineJoin::Miter(0.25) };
    let s: Shapes = match op {
        "합치기" => fold(OverlayRule::Union),
        "빼기" => { many(op)?; fold(OverlayRule::Difference) }
        "겹친곳" => { many(op)?; fold(OverlayRule::Intersect) }
        "겹친곳빼기" => { many(op)?; fold(OverlayRule::Xor) }
        "간격" => { let g = num(a, "거리")?; fold(OverlayRule::Union).outline(&OutlineStyle::new(g).line_join(join)) }
        "선을면으로" => {
            let w = num(a, "거리")?; if w <= 0.0 { return Err("선 굵기는 0보다 커야 합니다".into()); }
            let mut all: Shapes = vec![];
            for l in lines.iter().flatten() { let st = StrokeStyle::new(w).line_join(join.clone()).start_cap(LineCap::Butt).end_cap(LineCap::Butt); let one = l.p.stroke(st, l.closed); all = if all.is_empty() { one } else { all.overlay(&one, OverlayRule::Union, FillRule::NonZero) }; }
            all
        }
        "재기" => {
            let s = fold(OverlayRule::Union);
            let mut o = facts(&s, a["축척"].as_f64());
            let l: f64 = lines.iter().flatten().map(|l| length(&l.p, l.closed)).sum();
            o["선길이"] = json!(r3(l)); if let Some(n) = a["축척"].as_f64() { o["실제선길이m"] = json!(r3(l * n / 1000.0)); }
            return Ok(o);
        }
        x => return Err(format!("모르는 할일: {}", x)),
    };
    let mut o = facts(&s, a["축척"].as_f64());
    o["d"] = json!(to_d(&s, tol));
    if s.len() + s.iter().map(|x| x.len()).sum::<usize>() > 0 { o["채움"] = json!("nonzero"); }
    Ok(o)
}
