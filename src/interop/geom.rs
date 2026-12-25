//! 도형 길(path)을 읽어 곧은 선과 3차 곡선만으로 — 형식마다 이것만 알면 됨
use super::f;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg { M(f64, f64), L(f64, f64), C(f64, f64, f64, f64, f64, f64), Z }
pub type Mx = [f64; 6];
pub fn ap(m: &Mx, x: f64, y: f64) -> (f64, f64) { (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]) }
/// a 다음에 b
pub fn mul(b: &Mx, a: &Mx) -> Mx { [b[0] * a[0] + b[2] * a[1], b[1] * a[0] + b[3] * a[1], b[0] * a[2] + b[2] * a[3], b[1] * a[2] + b[3] * a[3], b[0] * a[4] + b[2] * a[5] + b[4], b[1] * a[4] + b[3] * a[5] + b[5]] }
pub fn mx(v: &Value) -> Mx { let mut m = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]; if let Some(a) = v.as_array().filter(|a| a.len() == 6) { for (i, x) in a.iter().enumerate() { m[i] = f(x); } } m }

/// 길 글의 숫자들 (「1.5.5」 「1-2」 · 호의 붙은 깃발 「0 01」까지)
struct Nums<'a> { b: &'a [u8], i: usize }
impl Nums<'_> {
    fn skip(&mut self) { while self.i < self.b.len() && (self.b[self.i].is_ascii_whitespace() || self.b[self.i] == b',') { self.i += 1; } }
    fn num(&mut self) -> Option<f64> {
        self.skip(); let s = self.i; let b = self.b; let mut dot = false;
        if matches!(b.get(self.i), Some(b'+' | b'-')) { self.i += 1; }
        while let Some(c) = b.get(self.i) { match c { b'0'..=b'9' => self.i += 1, b'.' if !dot => { dot = true; self.i += 1; } b'e' | b'E' if self.i > s && matches!(b.get(self.i + 1), Some(b'0'..=b'9' | b'-' | b'+')) => { dot = true; self.i += 2; } _ => break } }
        let v = std::str::from_utf8(&b[s..self.i]).ok()?.parse::<f64>().ok().filter(|v| v.is_finite());
        if v.is_none() { self.i = s; }
        v
    }
    fn flag(&mut self) -> Option<f64> { self.skip(); match self.b.get(self.i) { Some(b'0') => { self.i += 1; Some(0.0) } Some(b'1') => { self.i += 1; Some(1.0) } _ => None } }
}
pub fn parse(d: &str) -> Vec<Seg> {
    let mut o = vec![];
    let mut t = Nums { b: d.as_bytes(), i: 0 };
    let (mut x, mut y, mut sx, mut sy) = (0.0, 0.0, 0.0, 0.0);
    let (mut px, mut py, mut last) = (0.0, 0.0, b' '); // 앞 곡선의 손잡이
    let mut cmd = b' ';
    loop {
        t.skip();
        let Some(c) = t.b.get(t.i).copied() else { break };
        if c.is_ascii_alphabetic() { cmd = c; t.i += 1; } else if cmd == b' ' || cmd.eq_ignore_ascii_case(&b'z') { break; }
        let r = cmd.is_ascii_lowercase(); let (bx, by) = if r { (x, y) } else { (0.0, 0.0) };
        let up = cmd.to_ascii_uppercase();
        let ok = (|| -> Option<()> { match up {
            b'M' => { x = bx + t.num()?; y = by + t.num()?; sx = x; sy = y; o.push(Seg::M(x, y)); cmd = if r { b'l' } else { b'L' }; }
            b'L' => { x = bx + t.num()?; y = by + t.num()?; o.push(Seg::L(x, y)); }
            b'H' => { x = bx + t.num()?; o.push(Seg::L(x, y)); }
            b'V' => { y = by + t.num()?; o.push(Seg::L(x, y)); }
            b'C' | b'S' => {
                let (a, b) = if up == b'C' { (bx + t.num()?, by + t.num()?) } else if last == b'C' { (2.0 * x - px, 2.0 * y - py) } else { (x, y) };
                let (c, d, e, g) = (bx + t.num()?, by + t.num()?, bx + t.num()?, by + t.num()?);
                o.push(Seg::C(a, b, c, d, e, g)); px = c; py = d; x = e; y = g;
            }
            b'Q' | b'T' => {
                let (a, b) = if up == b'Q' { (bx + t.num()?, by + t.num()?) } else if last == b'Q' { (2.0 * x - px, 2.0 * y - py) } else { (x, y) };
                let (e, g) = (bx + t.num()?, by + t.num()?);
                o.push(Seg::C(x + (a - x) * 2.0 / 3.0, y + (b - y) * 2.0 / 3.0, e + (a - e) * 2.0 / 3.0, g + (b - g) * 2.0 / 3.0, e, g)); px = a; py = b; x = e; y = g;
            }
            b'A' => { let (rx, ry, ro, la, sw) = (t.num()?, t.num()?, t.num()?, t.flag()?, t.flag()?); let (e, g) = (bx + t.num()?, by + t.num()?); arc(&mut o, x, y, rx, ry, ro, la > 0.5, sw > 0.5, e, g); x = e; y = g; }
            b'Z' => { o.push(Seg::Z); x = sx; y = sy; }
            _ => return None,
        } Some(()) })();
        if ok.is_none() { break; }
        last = match up { b'C' | b'S' => b'C', b'Q' | b'T' => b'Q', _ => b' ' };
    }
    o
}
#[allow(clippy::too_many_arguments)]
fn arc(o: &mut Vec<Seg>, x1: f64, y1: f64, rx: f64, ry: f64, ro: f64, la: bool, sw: bool, x2: f64, y2: f64) {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx < 1e-9 || ry < 1e-9 { o.push(Seg::L(x2, y2)); return; }
    let (s, c) = ro.to_radians().sin_cos();
    let (dx, dy) = ((x1 - x2) / 2.0, (y1 - y2) / 2.0);
    let (a, b) = (c * dx + s * dy, -s * dx + c * dy);
    let l = a * a / (rx * rx) + b * b / (ry * ry);
    if l < 1e-18 { return; }
    if l > 1.0 { rx *= l.sqrt(); ry *= l.sqrt(); }
    let q = ((rx * rx * ry * ry - rx * rx * b * b - ry * ry * a * a) / (rx * rx * b * b + ry * ry * a * a)).max(0.0).sqrt() * if la == sw { -1.0 } else { 1.0 };
    let (cx1, cy1) = (q * rx * b / ry, -q * ry * a / rx);
    let (cx, cy) = (c * cx1 - s * cy1 + (x1 + x2) / 2.0, s * cx1 + c * cy1 + (y1 + y2) / 2.0);
    let t1 = ((b - cy1) / ry).atan2((a - cx1) / rx);
    let mut dt = ((-b - cy1) / ry).atan2((-a - cx1) / rx) - t1;
    let tau = std::f64::consts::TAU;
    if sw && dt < 0.0 { dt += tau; } else if !sw && dt > 0.0 { dt -= tau; }
    let k = (dt.abs() / (tau / 4.0) - 1e-6).ceil().max(1.0); let h = dt / k; let al = 4.0 / 3.0 * (h / 4.0).tan();
    let pt = |t: f64, e: f64| { let (st, ct) = t.sin_cos(); let (u, v) = (rx * (ct - e * st), ry * (st + e * ct)); (cx + c * u - s * v, cy + s * u + c * v) };
    for i in 0..k as usize { let (a, b) = (t1 + h * i as f64, t1 + h * (i + 1) as f64); let (p, q, r) = (pt(a, al), pt(b, -al), pt(b, 0.0)); o.push(Seg::C(p.0, p.1, q.0, q.1, r.0, r.1)); }
    if let Some(Seg::C(.., e, g)) = o.last_mut() { *e = x2; *g = y2; }
}
pub fn map(s: &[Seg], m: &Mx) -> Vec<Seg> {
    s.iter().map(|s| match *s { Seg::M(x, y) => { let p = ap(m, x, y); Seg::M(p.0, p.1) } Seg::L(x, y) => { let p = ap(m, x, y); Seg::L(p.0, p.1) }
        Seg::C(a, b, c, d, e, g) => { let (p, q, r) = (ap(m, a, b), ap(m, c, d), ap(m, e, g)); Seg::C(p.0, p.1, q.0, q.1, r.0, r.1) } Seg::Z => Seg::Z }).collect()
}
/// 곡선을 짧은 곧은 선으로 편 갈래들 (점들, 닫힘)
fn flat(s: &[Seg]) -> Vec<(Vec<(f64, f64)>, bool)> {
    let mut o: Vec<(Vec<(f64, f64)>, bool)> = vec![];
    for s in s { match *s {
        Seg::M(x, y) => o.push((vec![(x, y)], false)),
        Seg::Z => { if let Some(l) = o.last_mut() { l.1 = true; } }
        _ => {
            if o.last().map(|l| l.1).unwrap_or(false) { let p = o[o.len() - 1].0[0]; o.push((vec![p], false)); }
            let Some(l) = o.last_mut() else { continue }; let Some(&at) = l.0.last() else { continue };
            match *s { Seg::L(x, y) => l.0.push((x, y)), Seg::C(a, b, c, d, e, g) => for i in 1..=16 { let t = i as f64 / 16.0; let u = 1.0 - t; let (p, q, r, w) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t); l.0.push((p * at.0 + q * a + r * c + w * e, p * at.1 + q * b + r * d + w * g)); }, _ => {} }
        }
    } }
    o
}
/// 면을 네모 안만 남김 (변마다 차례로 자름). c = [왼쪽, 위, 오른쪽, 아래]
pub fn cut_fill(s: &[Seg], c: [f64; 4]) -> Vec<Seg> {
    let mut o = vec![];
    for (mut p, _) in flat(s) {
        for e in 0..4 {
            let v = |q: &(f64, f64)| match e { 0 => q.0 - c[0], 1 => q.1 - c[1], 2 => c[2] - q.0, _ => c[3] - q.1 };
            let mut r = Vec::with_capacity(p.len() + 4);
            for i in 0..p.len() { let (a, b) = (p[i], p[(i + 1) % p.len()]); let (x, y) = (v(&a), v(&b)); if x >= 0.0 { r.push(a); } if (x >= 0.0) != (y >= 0.0) { let t = x / (x - y); r.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)); } }
            p = r; if p.is_empty() { break; }
        }
        if p.len() > 2 { o.push(Seg::M(p[0].0, p[0].1)); o.extend(p[1..].iter().map(|q| Seg::L(q.0, q.1))); o.push(Seg::Z); }
    }
    o
}
/// 선을 네모 안만 남김
pub fn cut_line(s: &[Seg], c: [f64; 4]) -> Vec<Seg> {
    let mut o = vec![]; let mut at = None;
    for (mut p, z) in flat(s) {
        if z { let q = p[0]; p.push(q); }
        for w in p.windows(2) {
            let ((x, y), (u, v)) = (w[0], w[1]); let (dx, dy) = (u - x, v - y); let (mut a, mut b) = (0.0f64, 1.0f64);
            for (k, q) in [(-dx, x - c[0]), (dx, c[2] - x), (-dy, y - c[1]), (dy, c[3] - y)] { if k.abs() < 1e-12 { if q < 0.0 { b = -1.0; } } else if k < 0.0 { a = a.max(q / k); } else { b = b.min(q / k); } }
            if a >= b { continue; }
            let (m, n) = ((x + dx * a, y + dy * a), (x + dx * b, y + dy * b));
            if at != Some(m) { o.push(Seg::M(m.0, m.1)); } o.push(Seg::L(n.0, n.1)); at = Some(if b >= 1.0 { (u, v) } else { n });
        }
        at = None;
    }
    o
}
/// 오려 내는 모양: 다각형들
pub type Poly = Vec<(f64, f64)>;
pub type Shape = Vec<Poly>;
pub fn shape(s: &[Seg]) -> Shape { flat(s).into_iter().map(|(mut p, _)| { p.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6); if p.len() > 1 && (p[0].0 - p[p.len() - 1].0).abs() < 1e-6 && (p[0].1 - p[p.len() - 1].1).abs() < 1e-6 { p.pop(); } p }).filter(|p| p.len() > 2).collect() }
fn cross(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> f64 { (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0) }
fn area(p: &Poly) -> f64 { (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a.0 * b.1 - b.0 * a.1 }).sum::<f64>() / 2.0 }
fn convex(p: &Poly) -> bool {
    let n = p.len(); let s = area(p).signum(); let mut turn = 0.0;
    for i in 0..n { let (a, b, c) = (p[i], p[(i + 1) % n], p[(i + 2) % n]); let k = cross(a, b, c); if k * s < -1e-6 { return false; } turn += k.atan2((b.0 - a.0) * (c.0 - b.0) + (b.1 - a.1) * (c.1 - b.1)); }
    turn.abs() < std::f64::consts::TAU * 1.01
}
/// 볼록한 다각형 c 안만 남김
fn by_convex(p: &Poly, c: &Poly) -> Poly {
    let s = area(c).signum(); let mut p = p.clone();
    for i in 0..c.len() {
        let (a, b) = (c[i], c[(i + 1) % c.len()]); let v = |q: (f64, f64)| cross(a, b, q) * s; let mut r = Vec::with_capacity(p.len() + 4);
        for j in 0..p.len() { let (m, n) = (p[j], p[(j + 1) % p.len()]); let (x, y) = (v(m), v(n)); if x >= 0.0 { r.push(m); } if (x >= 0.0) != (y >= 0.0) { let t = x / (x - y); r.push((m.0 + (n.0 - m.0) * t, m.1 + (n.1 - m.1) * t)); } }
        p = r; if p.is_empty() { break; }
    }
    p
}
/// 오목한 다각형을 세모로 (귀 자르기)
fn ears(p: &Poly) -> Vec<Poly> {
    let mut q = p.clone(); if area(&q) < 0.0 { q.reverse(); } let mut o = vec![];
    'a: while q.len() > 3 {
        let n = q.len();
        for i in 0..n {
            let (a, b, c) = (q[(i + n - 1) % n], q[i], q[(i + 1) % n]); if cross(a, b, c) <= 1e-9 { if cross(a, b, c).abs() <= 1e-9 { q.remove(i); continue 'a; } continue; }
            if q.iter().any(|&t| t != a && t != b && t != c && cross(a, b, t) >= 0.0 && cross(b, c, t) >= 0.0 && cross(c, a, t) >= 0.0) { continue; }
            o.push(vec![a, b, c]); q.remove(i); continue 'a;
        }
        break;
    }
    if q.len() == 3 { o.push(q); }
    o
}
pub fn cut_fill_by(s: &[Seg], c: &Shape) -> Vec<Seg> {
    let mut o = vec![];
    for p in shape(s) { for c in c {
        let r: Vec<Poly> = if convex(c) { vec![by_convex(&p, c)] } else if convex(&p) { vec![by_convex(c, &p)] } else { ears(c).iter().map(|t| by_convex(&p, t)).collect() };
        for r in r { if r.len() > 2 && area(&r).abs() > 0.01 { o.push(Seg::M(r[0].0, r[0].1)); o.extend(r[1..].iter().map(|q| Seg::L(q.0, q.1))); o.push(Seg::Z); } }
    } }
    o
}
fn inside(c: &Shape, x: f64, y: f64) -> bool { let mut k = false; for p in c { for i in 0..p.len() { let (a, b) = (p[i], p[(i + 1) % p.len()]); if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 { k = !k; } } } k }
pub fn cut_line_by(s: &[Seg], c: &Shape) -> Vec<Seg> {
    let mut o = vec![];
    for (mut p, z) in flat(s) {
        if z { let q = p[0]; p.push(q); } let mut on = false;
        for w in p.windows(2) {
            let (a, b) = (w[0], w[1]); let d = (b.0 - a.0, b.1 - a.1); let mut t = vec![0.0, 1.0];
            for q in c { for i in 0..q.len() { let (m, n) = (q[i], q[(i + 1) % q.len()]); let e = (n.0 - m.0, n.1 - m.1); let k = d.0 * e.1 - d.1 * e.0; if k.abs() < 1e-12 { continue; } let g = (m.0 - a.0, m.1 - a.1); let (u, v) = ((g.0 * e.1 - g.1 * e.0) / k, (g.0 * d.1 - g.1 * d.0) / k); if u > 0.0 && u < 1.0 && (0.0..=1.0).contains(&v) { t.push(u); } } }
            t.sort_by(f64::total_cmp);
            for r in t.windows(2) { if r[1] - r[0] < 1e-9 { continue; } let h = (r[0] + r[1]) / 2.0; if !inside(c, a.0 + d.0 * h, a.1 + d.1 * h) { on = false; continue; }
                if !on { o.push(Seg::M(a.0 + d.0 * r[0], a.1 + d.1 * r[0])); on = true; } o.push(Seg::L(a.0 + d.0 * r[1], a.1 + d.1 * r[1])); }
        }
    }
    o
}
/// 처음과 끝 점 (0.1px 단위)
pub fn ends(s: &[Seg]) -> ((i64, i64), (i64, i64)) {
    let k = |x: f64, y: f64| ((x * 10.0).round() as i64, (y * 10.0).round() as i64);
    let g = |s: Option<&Seg>| match s { Some(&(Seg::M(x, y) | Seg::L(x, y) | Seg::C(.., x, y))) => k(x, y), _ => (0, 0) };
    (g(s.first()), g(s.last()))
}
/// [왼쪽, 위, 오른쪽, 아래] — 곡선은 손잡이가 아니라 지나는 자리로
pub fn bounds(s: &[Seg]) -> [f64; 4] {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN]; let mut at = (0.0, 0.0);
    let mut put = |x: f64, y: f64| { b[0] = b[0].min(x); b[1] = b[1].min(y); b[2] = b[2].max(x); b[3] = b[3].max(y); };
    for s in s { match *s { Seg::M(x, y) | Seg::L(x, y) => { put(x, y); at = (x, y); }
        Seg::C(a, b, c, d, e, g) => { for i in 1..=16 { let t = i as f64 / 16.0; let u = 1.0 - t; let (p, q, r, w) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t); put(p * at.0 + q * a + r * c + w * e, p * at.1 + q * b + r * d + w * g); } at = (e, g); } Seg::Z => {} } }
    if b[0] > b[2] { [0.0; 4] } else { b }
}
pub fn d_of(s: &[Seg]) -> String {
    use super::n; let mut o = String::new();
    for s in s { o += &match *s { Seg::M(x, y) => format!("M{} {}", n(x), n(y)), Seg::L(x, y) => format!("L{} {}", n(x), n(y)), Seg::C(a, b, c, d, e, g) => format!("C{} {} {} {} {} {}", n(a), n(b), n(c), n(d), n(e), n(g)), Seg::Z => "Z".into() }; }
    o
}
/// 돌린 칸 안의 네모 → (새 가운데, 돌린 각, 뒤집음)
pub fn turned(o: &Value, x: f64, y: f64, w: f64, h: f64) -> (f64, f64, f64, bool) {
    let (mut cx, mut cy, mut a, mut fl) = (x + w / 2.0, y + h / 2.0, f(&o["rot"]), false);
    let mut t = &o["turn"];
    while t.is_object() {
        let (ox, oy, r) = (f(&t["cx"]), f(&t["cy"]), f(&t["a"]));
        if t["fl"] == 1 { cx = 2.0 * ox - cx; a = -a; fl = !fl; }
        let (s, c) = r.to_radians().sin_cos(); let (dx, dy) = (cx - ox, cy - oy);
        cx = ox + c * dx - s * dy; cy = oy + s * dx + c * dy; a += r;
        t = &t["up"];
    }
    (cx, cy, a.rem_euclid(360.0), fl)
}
/// 도형의 길 (페이지 자리 · 돌림까지 펴 넣음)
pub fn path_of(o: &Value) -> Vec<Seg> {
    let mut s = map(&parse(super::st(&o["d"])), &mx(&o["m"]));
    let mut t = &o["turn"];
    while t.is_object() {
        let (ox, oy, r) = (f(&t["cx"]), f(&t["cy"]), f(&t["a"])); let (si, c) = r.to_radians().sin_cos(); let k = if t["fl"] == 1 { -1.0 } else { 1.0 };
        s = map(&s, &[c * k, si * k, -si, c, ox - c * k * ox + si * oy, oy - si * k * ox - c * oy]);
        t = &t["up"];
    }
    s
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths() {
        assert_eq!(d_of(&parse("m10 10 5 0v5h-5z")), "M10 10L15 10L15 15L10 15Z");
        assert_eq!(d_of(&parse("M0 0Q3 3 6 0T12 0")), "M0 0C2 2 4 2 6 0C8 -2 10 -2 12 0");
        let b = bounds(&parse("M0 5A5 5 0 1110 5A5 5 0 110 5Z")); // 붙여 쓴 깃발
        assert!((b[0]).abs() < 0.05 && (b[1]).abs() < 0.05 && (b[2] - 10.0).abs() < 0.05 && (b[3] - 10.0).abs() < 0.05, "{:?}", b);
        assert_eq!(parse("M1.5.5-2-3e1").len(), 2);
        assert!(parse("헛소리").is_empty() && parse("M1").is_empty());
        let c = [0.0, 0.0, 10.0, 10.0];
        assert_eq!(d_of(&cut_line(&parse("M-5 5L15 5M2 2L3 3L4 2M20 20L30 30"), c)), "M0 5L10 5M2 2L3 3L4 2");
        assert_eq!(bounds(&cut_fill(&parse("M-5 -5H5V5H-5Z"), c)), [0.0, 0.0, 5.0, 5.0]);
        assert!(cut_fill(&parse("M20 20H30V30Z"), c).is_empty());
        // ㄱ자 모양으로 오리기: 가로선은 두 도막, 큰 네모는 ㄱ자 그대로, 오목한 것끼리도 넓이가 맞음
        let l = shape(&parse("M0 0H10V4H4V10H0Z")); assert_eq!(l[0].len(), 6);
        assert_eq!(d_of(&cut_line_by(&parse("M-5 6H20"), &l)), "M0 6L4 6");
        let ar = |s: &[Seg]| shape(s).iter().map(|p| area(p).abs()).sum::<f64>();
        assert!((ar(&cut_fill_by(&parse("M-1 -1H20V20H-1Z"), &l)) - 64.0).abs() < 1e-6);
        assert!((ar(&cut_fill_by(&parse("M10 10H0V6H6V0H10Z"), &l)) - 32.0).abs() < 1e-6, "{}", ar(&cut_fill_by(&parse("M10 10H0V6H6V0H10Z"), &l)));
        let t = serde_json::json!({"turn": {"a": 90, "cx": 0, "cy": 0}}); let r = turned(&t, 10.0, -1.0, 2.0, 2.0);
        assert!((r.0).abs() < 1e-9 && (r.1 - 11.0).abs() < 1e-9 && (r.2 - 90.0).abs() < 1e-9);
    }
}
