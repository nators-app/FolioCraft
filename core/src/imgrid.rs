//! v2.6.24 레이아웃 그림 → 칸 (AI 없이 계산)
//!
//! 받는 것: 화소(RGB)와 그 크기, 맞출 격자(열 · 줄). 내는 것: 칸마다 자리(그림 크기에 대한 0~1) · 종류 · 확신 정도.
//! 차례: 줄임 → 바탕색 → 바탕과 다른 화소(먹) → 여백으로 나누기 → 덩이 묶기 → 종류 어림 → 격자에 맞추기.
//! 파일 · 시계 · 다른 crate를 쓰지 않음 (화면 · 명령줄 · 시험이 같은 답).

pub const KINDS: [&str; 6] = ["그림", "도면", "글", "제목", "표", "빈 곳"];
/// 일하는 크기: 긴 쪽 화소. 1mm(A3로 볼 때) = LONG / 420
const LONG: usize = 1000;
/// 이보다 가까이 쌓인 글은 한 칸 (mm, A3로 볼 때)
const STACK: f64 = 4.6;
const TEXT: f64 = 0.65;
const MAX_SIDE: usize = 12_000;

#[derive(Clone, Debug, PartialEq)]
pub struct Cell { pub x: f64, pub y: f64, pub w: f64, pub h: f64, pub kind: &'static str, pub sure: f64 }
#[derive(Clone, Debug, Default)]
pub struct Found {
    /// 격자에 맞추기 전 네모 그대로
    pub raw: Vec<Cell>,
    /// 격자 자리 [열, 열수, 줄, 줄수] · 종류 · 확신
    pub cells: Vec<([i64; 4], &'static str, f64)>,
    /// 칸을 놓는 곳(여백 안쪽) [x0, y0, x1, y1] 0~1
    pub area: [f64; 4],
    /// 위 머리(제목 줄) · 아래 꼬리(쪽번호 줄): 칸으로 세지 않음
    pub head: Option<Cell>,
    pub foot: Option<Cell>,
    pub cols: i64,
    pub rows: i64,
    /// 격자에 얼마나 잘 맞는지 0~1
    pub fit: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct R { x0: i32, y0: i32, x1: i32, y1: i32 }
impl R {
    fn w(&self) -> i32 { self.x1 - self.x0 }
    fn h(&self) -> i32 { self.y1 - self.y0 }
    fn area(&self) -> i64 { self.w().max(0) as i64 * self.h().max(0) as i64 }
    fn join(&self, o: &R) -> R { R { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) } }
    fn cross(&self, o: &R) -> i64 { let (w, h) = (self.x1.min(o.x1) - self.x0.max(o.x0), self.y1.min(o.y1) - self.y0.max(o.y0)); if w > 0 && h > 0 { w as i64 * h as i64 } else { 0 } }
    /// 가로로 겹친 길이 · 세로로 겹친 길이 (안 겹치면 음수 = 사이)
    fn over_x(&self, o: &R) -> i32 { self.x1.min(o.x1) - self.x0.max(o.x0) }
    fn over_y(&self, o: &R) -> i32 { self.y1.min(o.y1) - self.y0.max(o.y0) }
}

/// 줄인 그림과 셈 표
struct Map { w: i32, h: i32, mm: f64, loose: f64, px: Vec<[u8; 3]>, ink: Sum, glyph: Sum, hard: Sum, solid: Sum, tall: Vec<(R, i32)> }
/// 네모 안 개수를 바로 세는 표 (누적합)
struct Sum { w: usize, v: Vec<u32> }
impl Sum {
    fn new(w: usize, h: usize, f: impl Fn(usize) -> bool) -> Sum {
        let sw = w + 1;
        let mut v = vec![0u32; sw * (h + 1)];
        for y in 0..h { let mut row = 0u32; for x in 0..w { if f(y * w + x) { row += 1; } v[(y + 1) * sw + x + 1] = v[y * sw + x + 1] + row; } }
        Sum { w: sw, v }
    }
    fn n(&self, r: &R) -> i64 {
        if r.x1 <= r.x0 || r.y1 <= r.y0 { return 0; }
        let g = |x: i32, y: i32| self.v.get(y.max(0) as usize * self.w + x.max(0) as usize).copied().unwrap_or(0) as i64;
        g(r.x1, r.y1) - g(r.x0, r.y1) - g(r.x1, r.y0) + g(r.x0, r.y0)
    }
}

fn shrink(w: usize, h: usize, rgb: &[u8]) -> (usize, usize, Vec<[u8; 3]>) {
    let long = w.max(h);
    let k = (long as f64 / LONG as f64).max(1.0);
    let (nw, nh) = (((w as f64 / k).round() as usize).max(1), ((h as f64 / k).round() as usize).max(1));
    let mut out = Vec::with_capacity(nw * nh);
    for y in 0..nh {
        let (a, b) = (y * h / nh, (((y + 1) * h).div_ceil(nh)).min(h));
        for x in 0..nw {
            let (c, d) = (x * w / nw, (((x + 1) * w).div_ceil(nw)).min(w));
            let (mut s, mut n) = ([0u32; 3], 0u32);
            for yy in a..b { for xx in c..d { let i = (yy * w + xx) * 3; if let Some(p) = rgb.get(i..i + 3) { for q in 0..3 { s[q] += p[q] as u32; } n += 1; } } }
            let n = n.max(1);
            out.push([(s[0] / n) as u8, (s[1] / n) as u8, (s[2] / n) as u8]);
        }
    }
    (nw, nh, out)
}
fn far(a: &[u8; 3], b: &[u8; 3]) -> i32 { (0..3).map(|i| (a[i] as i32 - b[i] as i32).abs()).max().unwrap_or(0) }
/// 바탕색: 가장 흔한 색 (32단계로 묶어 셈). 둘레에 흔한 색을 조금 더 침
fn ground(w: usize, h: usize, px: &[[u8; 3]]) -> [u8; 3] {
    let mut n = vec![0u32; 32 * 32 * 32];
    let key = |p: &[u8; 3]| (p[0] as usize >> 3) << 10 | (p[1] as usize >> 3) << 5 | p[2] as usize >> 3;
    for (i, p) in px.iter().enumerate() { let (x, y) = (i % w, i / w); let edge = x < w / 40 + 1 || y < h / 40 + 1 || x + w / 40 + 1 >= w || y + h / 40 + 1 >= h; n[key(p)] += if edge { 3 } else { 1 }; }
    let best = n.iter().enumerate().max_by_key(|x| x.1).map(|x| x.0).unwrap_or(0);
    // 그 묶음 안에서 가장 흔한 값 그대로
    let mut each = vec![[0u32; 3]; 256];
    for p in px { if key(p) == best { for q in 0..3 { each[p[q] as usize][q] += 1; } } }
    [0, 1, 2].map(|q| each.iter().enumerate().max_by_key(|x| x.1[q]).map(|x| x.0 as u8).unwrap_or(255))
}

fn map(w0: usize, h0: usize, rgb: &[u8]) -> Map {
    let (w, h, px) = shrink(w0, h0, rgb);
    let bg = ground(w, h, &px);
    let mm = w.max(h) as f64 / 420.0;
    // JPG처럼 바탕이 얼룩진 그림은 조금 더 달라야 먹으로 봄
    let (same, close) = px.iter().fold((0u32, 0u32), |z, p| { let d = far(p, &bg); (z.0 + (d == 0) as u32, z.1 + (d < 3) as u32) });
    let least = if same as f64 > close as f64 * 0.94 { 9 } else { 13 };
    let ink: Vec<bool> = px.iter().map(|p| far(p, &bg) > least).collect();
    // 또렷한 먹(글자 · 선)이 이웃한 덩이를 모아, 작은 덩이 = 글자로 봄
    let hard: Vec<bool> = px.iter().map(|p| far(p, &bg) > 40).collect();
    let mut seen = vec![false; w * h];
    let mut glyph = vec![false; w * h];
    let mut tall = vec![];
    let (gh, gw) = ((9.0 * mm) as i32, (13.0 * mm) as i32);
    let mut q: Vec<usize> = vec![];
    for i in 0..w * h {
        if !hard[i] || seen[i] { continue; }
        let mut r = R { x0: w as i32, y0: h as i32, x1: 0, y1: 0 };
        q.clear(); q.push(i); seen[i] = true;
        let mut at = 0;
        while at < q.len() {
            let j = q[at]; at += 1;
            let (x, y) = ((j % w) as i32, (j / w) as i32);
            r = R { x0: r.x0.min(x), y0: r.y0.min(y), x1: r.x1.max(x + 1), y1: r.y1.max(y + 1) };
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1)] {
                let (a, b) = (x + dx, y + dy);
                if a < 0 || b < 0 || a >= w as i32 || b >= h as i32 { continue; }
                let k = b as usize * w + a as usize;
                if hard[k] && !seen[k] { seen[k] = true; q.push(k); }
            }
        }
        let (rw, rh) = (r.w(), r.h());
        // 붙어 버린 낱말: 낮고 길며 속이 성긴 것
        let word = rh <= (10.0 * mm) as i32 && rw <= (90.0 * mm) as i32 && rh as f64 >= 0.9 * mm && { let f = q.len() as f64 / (rw * rh).max(1) as f64; (0.12..0.8).contains(&f) };
        if rh >= 2 && (rh <= gh && rw <= gw || word) { for &j in &q { glyph[j] = true; } tall.push((r, q.len() as i32)); }
    }
    // 이웃 화소와 거의 같은 색 = 고르게 칠한 곳 (사진은 드묾)
    let solid = Sum::new(w, h, |i| ink[i] && i >= w && i % w > 0 && px[i] == px[i - 1] && px[i] == px[i - w]);
    Map { w: w as i32, h: h as i32, mm, loose: if least > 9 { 0.008 } else { 0.0 }, ink: Sum::new(w, h, |i| ink[i]), glyph: Sum::new(w, h, |i| glyph[i]), hard: Sum::new(w, h, |i| hard[i]), solid, tall, px }
}

impl Map {
    fn len(&self, mm: f64) -> i32 { (mm * self.mm).round().max(1.0) as i32 }
    fn row(&self, r: &R, y: i32) -> i64 { self.ink.n(&R { y0: y, y1: y + 1, ..*r }) }
    fn col(&self, r: &R, x: i32) -> i64 { self.ink.n(&R { x0: x, x1: x + 1, ..*r }) }
    /// 먹이 있는 데까지 줄임
    fn trim(&self, mut r: R) -> R {
        while r.y0 < r.y1 && self.row(&r, r.y0) <= 0 { r.y0 += 1; }
        while r.y1 > r.y0 && self.row(&r, r.y1 - 1) <= 0 { r.y1 -= 1; }
        while r.x0 < r.x1 && self.col(&r, r.x0) <= 0 { r.x0 += 1; }
        while r.x1 > r.x0 && self.col(&r, r.x1 - 1) <= 0 { r.x1 -= 1; }
        r
    }
    fn full(&self, r: &R) -> f64 { self.ink.n(r) as f64 / r.area().max(1) as f64 }
    /// 빈 줄 묶음들 (시작, 끝). 가는 선 하나쯤 가로지르는 것은 빈 것으로 침
    fn gaps(&self, r: &R, rows: bool, slack: i64) -> Vec<(i32, i32)> {
        let (a, b) = if rows { (r.y0, r.y1) } else { (r.x0, r.x1) };
        let (mut v, mut from) = (vec![], None);
        for i in a..b {
            let n = if rows { self.row(r, i) } else { self.col(r, i) };
            if n <= slack { from.get_or_insert(i); } else if let Some(f) = from.take() { v.push((f, i)); }
        }
        v
    }
    /// 가로로 긴 가는 선들의 y (너비의 cover 넘게 이어진 줄)
    fn rules(&self, r: &R, cover: f64) -> Vec<i32> {
        let mut v = vec![];
        let mut y = r.y0;
        while y < r.y1 {
            if self.row(r, y) as f64 >= r.w() as f64 * cover {
                let y0 = y;
                while y < r.y1 && self.row(r, y) as f64 >= r.w() as f64 * cover { y += 1; }
                if y - y0 <= self.len(1.0).max(3) { v.push(y0); }
            } else { y += 1; }
        }
        v
    }
    /// 줄 선이 고르게 있는 표인지
    fn table(&self, r: &R) -> f64 {
        if r.w() < self.len(30.0) || r.h() < self.len(12.0) { return 0.0; }
        let v = self.rules(r, 0.86);
        if v.len() < 3 { return 0.0; }
        let mut d: Vec<i32> = v.windows(2).map(|p| p[1] - p[0]).collect();
        d.sort_unstable();
        let mid = d[d.len() / 2].max(1);
        let even = d.iter().filter(|x| (**x - mid).abs() as f64 <= mid as f64 * 0.35).count() as f64 / d.len() as f64;
        let span = (v.last().copied().unwrap_or(0) - v[0]) as f64 / r.h() as f64;
        let text = self.glyph.n(r) as f64 / self.ink.n(r).max(1) as f64;
        if mid > self.len(18.0) || span < 0.55 || even < 0.5 || text < 0.12 { return 0.0; }
        (0.45 + 0.03 * v.len().min(8) as f64 + 0.3 * even).min(0.97)
    }
    /// 좁아도 양쪽이 곧게 끊긴 틈 (사진과 사진 사이)
    fn sheer(&self, r: &R, rows: bool, g: (i32, i32)) -> bool {
        if g.1 - g.0 < self.len(0.8).max(2) { return false; }
        let (a, b, long) = if rows { (r.y0, r.y1, r.w()) } else { (r.x0, r.x1, r.h()) };
        if long < self.len(20.0) || g.0 - a < self.len(8.0) || b - g.1 < self.len(8.0) { return false; }
        let n = |i: i32| if rows { self.row(r, i) } else { self.col(r, i) } as f64 / long as f64;
        n(g.0 - 3) > 0.85 && n(g.1 + 2) > 0.85
    }
    fn cut(&self, r: R, out: &mut Vec<R>, deep: usize) {
        let r = self.trim(r);
        if r.w() < 2 || r.h() < 2 { return; }
        let (gx, gy) = (self.len(2.9), self.len(3.2));
        if deep > 60 || (r.w() < gx * 3 && r.h() < gy * 3) || self.table(&r) > 0.0 { out.push(r); return; }
        let best = |rows: bool, min: i32| {
            // 얼룩진 그림은 틈에 점이 조금 튀어도 틈으로 봄
            let slack = if deep < 3 { 0 } else { 1 }.max((self.loose * if rows { r.w() } else { r.h() } as f64) as i64);
            self.gaps(&r, rows, slack).into_iter().filter(|g| g.1 - g.0 >= min || self.sheer(&r, rows, *g)).max_by_key(|g| g.1 - g.0)
        };
        let (h, v) = (best(true, gy), best(false, gx));
        let pick = match (h, v) {
            (Some(a), Some(b)) => if (a.1 - a.0) as f64 * 1.0 >= (b.1 - b.0) as f64 { (true, a) } else { (false, b) },
            (Some(a), None) => (true, a), (None, Some(b)) => (false, b),
            // 큰 덩이가 안 나뉘면 좁은 틈이라도 (글 줄은 나중에 도로 묶임)
            (None, None) => match if r.w() > self.len(110.0) && r.h() > self.len(50.0) { self.gaps(&r, true, 0).into_iter().filter(|g| g.1 - g.0 >= self.len(1.2)).max_by_key(|g| g.1 - g.0) } else { None } {
                Some(a) => (true, a),
                None => { out.push(r); return; }
            },
        };
        let (a, b) = if pick.0 { (R { y1: pick.1.0, ..r }, R { y0: pick.1.1, ..r }) } else { (R { x1: pick.1.0, ..r }, R { x0: pick.1.1, ..r }) };
        self.cut(a, out, deep + 1);
        self.cut(b, out, deep + 1);
    }
    /// 그 네모 안 글자 높이(가운데 값, 화소)
    fn letter(&self, r: &R) -> f64 {
        let mut v: Vec<i32> = self.tall.iter().filter(|(b, _)| b.x0 >= r.x0 && b.x1 <= r.x1 && b.y0 >= r.y0 && b.y1 <= r.y1).map(|(b, _)| b.h()).collect();
        if v.is_empty() { return 0.0; }
        v.sort_unstable();
        v[v.len() * 3 / 4] as f64
    }
    /// 색이 얼마나 여러 가지인지 (사진 = 많음)
    fn colors(&self, r: &R) -> usize {
        let mut seen = vec![0u16; 4096];
        let step = (((r.area() as f64) / 6000.0).sqrt() as i32).max(1);
        let mut y = r.y0;
        while y < r.y1 { let mut x = r.x0; while x < r.x1 { if let Some(p) = self.px.get((y * self.w + x) as usize) { seen[(p[0] as usize >> 4) << 8 | (p[1] as usize >> 4) << 4 | p[2] as usize >> 4] += 1; } x += step; } y += step; }
        seen.iter().filter(|n| **n > 1).count()
    }
    fn kind(&self, r: &R) -> (&'static str, f64) {
        let t = self.table(r);
        if t > 0.0 { return ("표", t); }
        let ink = self.ink.n(r).max(1) as f64;
        let full = self.full(r);
        let text = self.glyph.n(r) as f64 / self.hard.n(r).max(1) as f64;
        let flat = self.solid.n(r) as f64 / ink;
        let col = self.colors(r);
        if full > 0.93 && flat < 0.5 && col > 18 { return ("그림", (0.6 + col as f64 / 300.0 + (0.5 - flat) * 0.4).min(0.98)); }
        if full > 0.9 && flat >= 0.5 && col <= 40 && r.h() < self.len(45.0) { return ("글", 0.55 + 0.2 * flat); } // 색 상자 안 글
        if text > TEXT && full < 0.8 { return ("글", (0.5 + text * 0.5).min(0.97)); }
        if r.h() <= self.len(11.0) && r.w() >= r.h() && full < 0.75 && text > 0.12 { return ("글", 0.5); } // 낮은 조각은 거의 글 줄
        if full > 0.7 && col > 60 { return ("그림", 0.6); }
        ("도면", (0.5 + (1.0 - text) * 0.35 + (r.area() as f64 / (self.w as f64 * self.h as f64)).min(0.15)).min(0.95))
    }
}

type Box3 = (R, &'static str, f64);
fn textish(k: &str) -> bool { matches!(k, "글" | "제목") }

/// 여백으로 너무 잘게 나뉜 것을 도로 묶음
fn gather(m: &Map, v: Vec<R>) -> Vec<Box3> {
    let mut b: Vec<Box3> = v.into_iter().map(|r| { let (k, s) = m.kind(&r); (r, k, s) }).collect();
    let near = m.len(4.2);
    let stack = m.len(STACK);
    let tidy = |b: &mut Vec<Box3>, ok: &dyn Fn(&Box3, &Box3) -> bool| {
        let mut again = true;
        while again {
            again = false;
            'o: for i in 0..b.len() { for j in 0..b.len() {
                if i == j { continue; }
                let (p, q) = (b[i], b[j]);
                if !ok(&p, &q) { continue; }
                let r = p.0.join(&q.0);
                // 묶은 네모가 다른 덩이를 밟으면 안 됨
                if b.iter().enumerate().any(|(n, o)| n != i && n != j && r.cross(&o.0) * 5 > o.0.area()) { continue; }
                b[i] = (r, p.1, p.2 * 0.97);
                b.remove(j);
                again = true;
                break 'o;
            } }
        }
    };
    // 0) 낱말 사이에서 갈린 글: 같은 줄에서 글자 높이만큼도 안 떨어짐 (글 단 사이는 이보다 넓음)
    tidy(&mut b, &|p, q| {
        if !textish(p.1) || !textish(q.1) { return false; }
        let g = q.0.x0 - p.0.x1;
        let l = m.letter(&p.0).min(m.letter(&q.0));
        g >= 0 && g as f64 <= l && p.0.over_y(&q.0) * 10 >= p.0.h().min(q.0.h()) * 8
    });
    // 1) 글 조각끼리: 위아래로 붙어 있고 왼쪽이 맞음
    let down = |p: &Box3, q: &Box3| {
        if !textish(p.1) || !textish(q.1) || p.0.y0 > q.0.y0 { return false; }
        let gap = q.0.y0 - p.0.y1;
        // 줄 사이가 넓은 글: 글자가 크면 그만큼 더 떨어져도 한 덩이 (8mm까지)
        let wide = || { let (a, b) = (m.letter(&p.0), m.letter(&q.0)); a > 0.0 && b > 0.0 && a.max(b) <= a.min(b) * 1.4 && gap as f64 <= a.min(b) * 1.7 && gap <= m.len(8.0) };
        (gap <= stack || wide()) && p.0.over_x(&q.0) > 0 && ((p.0.x0 - q.0.x0).abs() <= m.len(2.5) || p.0.x0 <= q.0.x0 && p.0.x1 >= q.0.x1)
    };
    tidy(&mut b, &down);
    // 1-2) 한 줄에 나란한 짧은 글 (꼬리표 여럿)
    tidy(&mut b, &|p, q| {
        let g = q.0.x0 - p.0.x1;
        textish(p.1) && textish(q.1) && g >= 0 && g <= m.len(3.8) && p.0.h().max(q.0.h()) <= m.len(6.0) && p.0.over_y(&q.0) * 10 >= p.0.h().min(q.0.h()) * 8
    });
    tidy(&mut b, &down);
    // 2) 도면 조각: 작은 것(글 이름표 포함)을 곁의 큰 도면에
    tidy(&mut b, &|p, q| {
        if p.1 != "도면" || !matches!(q.1, "도면" | "글") || p.0.area() < q.0.area() { return false; }
        let (ox, oy) = (p.0.over_x(&q.0), p.0.over_y(&q.0));
        let small = q.0.area() * 5 <= p.0.area();
        let inside = p.0.cross(&q.0) * 2 > q.0.area();
        inside || (q.1 == "도면" && ((ox >= 0 && oy > -near && ox * 10 >= q.0.w() * 7) || (oy >= 0 && ox > -near && oy * 10 >= q.0.h() * 7)) && small)
    });
    // 3) 그림 바로 아래 한두 줄 = 그 그림의 설명
    tidy(&mut b, &|p, q| {
        if textish(p.1) || p.1 == "표" || !textish(q.1) { return false; }
        let gap = q.0.y0 - p.0.y1;
        (-m.len(1.0)..=m.len(3.6)).contains(&gap) && q.0.h() <= m.len(7.0) && q.0.x0 >= p.0.x0 - m.len(2.5) && q.0.x1 <= p.0.x1 + m.len(2.5)
    });
    b.retain(|x| x.0.area() >= (m.len(6.0) as i64) * (m.len(3.0) as i64));
    b
}

/// 가장 잘 맞는 격자: 너비 (a..b)를 n으로 나누고 사이 g. 돌려줌 = (사이, 맞는 정도)
fn best_gap(edges: &[(f64, f64)], a: f64, b: f64, n: i64, unit: f64) -> (f64, f64) {
    let mut best = (0.0, -1.0);
    let mut g = 0.0;
    while g <= 7.0 * unit {
        let c = (b - a - (n as f64 - 1.0) * g) / n as f64;
        if c <= g { break; }
        let mut s = 0.0;
        for (p, q) in edges {
            let e0 = ((p - a) / (c + g)).round() * (c + g) + a;
            let e1 = ((q - a + g) / (c + g)).round() * (c + g) + a - g;
            s += 1.0 - ((p - e0).abs() / (c / 2.0)).min(1.0) + 1.0 - ((q - e1).abs() / (c / 2.0)).min(1.0);
        }
        let s = s / (edges.len().max(1) as f64 * 2.0);
        if s > best.1 + 1e-6 { best = (g, s); }
        g += 0.25 * unit;
    }
    best
}
fn snap(p: f64, q: f64, a: f64, b: f64, n: i64, g: f64) -> (i64, i64) {
    let step = (b - a + g) / n as f64;
    let i = ((p - a) / step).round().clamp(0.0, (n - 1) as f64) as i64;
    let j = ((q - a + g) / step).round().clamp((i + 1) as f64, n as f64) as i64;
    (i, j - i)
}

/// 그림을 칸으로 나눔. area = 칸을 놓는 곳을 아는 경우 [x0, y0, x1, y1] 0~1 (모르면 그림에서 찾음)
pub fn analyze(w: usize, h: usize, rgb: &[u8], cols: i64, rows: i64, area: Option<[f64; 4]>) -> Result<Found, String> {
    if w < 120 || h < 120 { return Err("그림이 너무 작습니다. 긴 쪽이 600화소보다 큰 그림을 주세요".into()); }
    if w > MAX_SIDE || h > MAX_SIDE { return Err("그림이 너무 큽니다. 한 변이 12000화소보다 작은 그림을 주세요".into()); }
    if rgb.len() < w * h * 3 { return Err("그림을 다 읽지 못했습니다".into()); }
    let (cols, rows) = (cols.clamp(1, 48), rows.clamp(1, 60));
    let m = map(w, h, rgb);
    let page = R { x0: 0, y0: 0, x1: m.w, y1: m.h };
    if m.ink.n(&page) * 2000 < page.area() { return Err("빈 그림입니다. 나눌 칸이 없습니다".into()); }
    let mut parts = vec![];
    m.cut(page, &mut parts, 0);
    let (fw, fh) = (m.w as f64, m.h as f64);
    // 위 머리 · 아래 꼬리: 가장자리의 글 줄 (그림이 아니고 낮음)
    let edge = |r: &R, top: bool| { let k = m.kind(r).0; k != "그림" && k != "표" && r.h() <= m.len(13.0) && if top { (r.y1 as f64) < fh * 0.17 } else { r.y0 as f64 > fh * 0.93 } };
    // 머리로 보려면 그 아래(위) 줄이 페이지 너비로 비어 있어야 함
    let first = parts.iter().filter(|r| !edge(r, true)).map(|r| r.y0).min().unwrap_or(m.h);
    let last = parts.iter().filter(|r| !edge(r, false)).map(|r| r.y1).max().unwrap_or(0);
    let (mut head, mut foot): (Option<R>, Option<R>) = (None, None);
    parts.retain(|r| {
        if edge(r, true) && r.y1 <= first { head = Some(head.map(|x| x.join(r)).unwrap_or(*r)); return false; }
        if edge(r, false) && r.y0 >= last { foot = Some(foot.map(|x| x.join(r)).unwrap_or(*r)); return false; }
        true
    });
    let mut b = gather(&m, parts);
    // 제목: 다른 글보다 눈에 띄게 큰 글
    let mut hs: Vec<f64> = b.iter().filter(|x| x.1 == "글").map(|x| m.letter(&x.0)).filter(|x| *x > 0.0).collect();
    hs.sort_by(|a, b| a.total_cmp(b));
    let usual = hs.get(hs.len() / 2).copied().unwrap_or(0.0);
    for x in b.iter_mut() { if x.1 == "글" && usual > 0.0 && x.0.h() < m.len(40.0) { let l = m.letter(&x.0); if l > usual * 1.5 && l > m.len(2.2) as f64 { x.1 = "제목"; x.2 = (x.2 * (0.7 + (l / usual - 1.5) * 0.2)).min(0.95); } } }
    b.sort_by_key(|x| (x.0.y0, x.0.x0));
    // 칸을 놓는 곳
    let a = area.map(|a| [a[0] * fw, a[1] * fh, a[2] * fw, a[3] * fh]).unwrap_or_else(|| {
        let e = m.len(1.5);
        let pick = |f: &dyn Fn(&R) -> i32, bleed: &dyn Fn(i32) -> bool, small: bool| -> i32 {
            let all: Vec<i32> = b.iter().map(|x| f(&x.0)).collect();
            let inner: Vec<i32> = all.iter().copied().filter(|v| !bleed(*v)).collect();
            let v = if inner.is_empty() { all } else { inner };
            (if small { v.iter().min() } else { v.iter().max() }).copied().unwrap_or(0)
        };
        let (mw, mh) = (m.w, m.h);
        [pick(&|r| r.x0, &|v| v <= e, true) as f64, pick(&|r| r.y0, &|v| v <= e, true) as f64, pick(&|r| r.x1, &|v| v >= mw - e, false) as f64, pick(&|r| r.y1, &|v| v >= mh - e, false) as f64]
    });
    let ex: Vec<(f64, f64)> = b.iter().map(|x| (x.0.x0 as f64, x.0.x1 as f64)).collect();
    let ey: Vec<(f64, f64)> = b.iter().map(|x| (x.0.y0 as f64, x.0.y1 as f64)).collect();
    let (gx, fx) = best_gap(&ex, a[0], a[2], cols, m.mm);
    let (gy, fy) = best_gap(&ey, a[1], a[3], rows, m.mm);
    let frac = |r: &R, k: &'static str, s: f64| Cell { x: r.x0 as f64 / fw, y: r.y0 as f64 / fh, w: r.w() as f64 / fw, h: r.h() as f64 / fh, kind: k, sure: (s * 100.0).round() / 100.0 };
    let mut cells: Vec<([i64; 4], &'static str, f64)> = vec![];
    for (r, k, s) in &b {
        let (c, n) = snap(r.x0 as f64, r.x1 as f64, a[0], a[2], cols, gx);
        let (y, z) = snap(r.y0 as f64, r.y1 as f64, a[1], a[3], rows, gy);
        cells.push(([c, n, y, z], k, (s * 100.0).round() / 100.0));
    }
    unlap(&mut cells);
    grow(&mut cells, cols, rows);
    let mut found = Found { raw: b.iter().map(|x| frac(&x.0, x.1, x.2)).collect(), area: [a[0] / fw, a[1] / fh, a[2] / fw, a[3] / fh], head: head.map(|r| frac(&r, "제목", 0.8)), foot: foot.map(|r| frac(&r, "글", 0.8)), cols, rows, fit: ((fx + fy) * 50.0).round() / 100.0, cells };
    found.cells.extend(empties(&found.cells, cols, rows));
    Ok(found)
}

fn hit(a: &[i64; 4], b: &[i64; 4]) -> (i64, i64) { ((a[0] + a[1]).min(b[0] + b[1]) - a[0].max(b[0]), (a[2] + a[3]).min(b[2] + b[3]) - a[2].max(b[2])) }
/// 격자에 맞추다 한 줄 · 한 열씩 겹친 것을 풂 (겹친 쪽이 얇은 방향으로 물러남)
fn unlap(v: &mut Vec<([i64; 4], &'static str, f64)>) {
    for _ in 0..3 { for i in 0..v.len() { for j in 0..v.len() {
        if i == j { continue; }
        let (a, b) = (v[i].0, v[j].0);
        let (ox, oy) = hit(&a, &b);
        if ox <= 0 || oy <= 0 { continue; }
        let mut n = b;
        if oy <= ox && oy * 2 <= b[3] { if b[2] >= a[2] && b[2] + oy == a[2] + a[3] { n[2] += oy; n[3] -= oy; } else if b[2] + b[3] == a[2] + oy { n[3] -= oy; } }
        else if ox * 2 <= b[1] { if b[0] >= a[0] && b[0] + ox == a[0] + a[1] { n[0] += ox; n[1] -= ox; } else if b[0] + b[1] == a[0] + ox { n[1] -= ox; } }
        if n[1] >= 1 && n[3] >= 1 { v[j].0 = n; }
    } } }
    // 똑같은 자리로 모인 것은 하나로
    let mut i = 0;
    while i < v.len() { if v[..i].iter().any(|x| x.0 == v[i].0) { v.remove(i); } else { i += 1; } }
}
/// 글이 짧아 덜 찬 칸을 곁의 빈 격자로 넓힘 (이웃 칸의 끝선에 맞을 때만)
fn grow(v: &mut Vec<([i64; 4], &'static str, f64)>, cols: i64, rows: i64) {
    let free = |v: &Vec<([i64; 4], &'static str, f64)>, i: usize, g: &[i64; 4]| g[0] >= 0 && g[2] >= 0 && g[0] + g[1] <= cols && g[2] + g[3] <= rows && !v.iter().enumerate().any(|(j, o)| j != i && { let (x, y) = hit(g, &o.0); x > 0 && y > 0 });
    let (mx, my) = ((cols / 6).max(1), (rows / 8).max(1));
    for i in 0..v.len() {
        let g0 = v[i].0;
        for (side, most) in [(0, mx), (1, my), (2, mx), (3, my)] {
            let mut g = v[i].0;
            let mut last = None;
            for _ in 0..most {
                match side { 0 => g[1] += 1, 1 => g[3] += 1, 2 => { g[0] -= 1; g[1] += 1; } _ => { g[2] -= 1; g[3] += 1; } }
                if !free(v, i, &g) { break; }
                // 다른 칸 끝선 · 격자 끝과 만나는 자리에서만 멈춤
                let end = |a: i64, b: i64, x: usize| (side == 0 && x == 0 || side == 1 && x == 1) && (a == b);
                let (e, lim, ax) = match side { 0 => (g[0] + g[1], cols, 0), 1 => (g[2] + g[3], rows, 1), 2 => (g[0], 0, 0), _ => (g[2], 0, 1) };
                let _ = end;
                let meets = e == lim || v.iter().enumerate().any(|(j, o)| j != i && { let a = o.0; let (s, t) = if ax == 0 { (a[0], a[0] + a[1]) } else { (a[2], a[2] + a[3]) }; if side < 2 { t == e || s == e } else { s == e || t == e } });
                if meets { last = Some(g); }
            }
            if let Some(g) = last { v[i].0 = g; }
        }
        if v[i].0 != g0 { v[i].2 = ((v[i].2 * 0.95) * 100.0).round() / 100.0; }
    }
}
/// 비어 있는 큰 네모 (열 3 · 줄 3 이상)
fn empties(v: &[([i64; 4], &'static str, f64)], cols: i64, rows: i64) -> Vec<([i64; 4], &'static str, f64)> {
    let mut used = vec![false; (cols * rows) as usize];
    for (g, _, _) in v { for r in g[2]..(g[2] + g[3]).min(rows) { for c in g[0]..(g[0] + g[1]).min(cols) { if let Some(u) = used.get_mut((r * cols + c) as usize) { *u = true; } } } }
    let mut out = vec![];
    for _ in 0..4 {
        let mut best: Option<[i64; 4]> = None;
        for r in 0..rows { for c in 0..cols {
            let mut width = cols - c;
            for h in 1..=rows - r {
                let mut n = 0;
                while n < width && !used[((r + h - 1) * cols + c + n) as usize] { n += 1; }
                width = n;
                if width == 0 { break; }
                if width >= 3 && h >= 3 && best.map(|b| width * h > b[1] * b[3]).unwrap_or(true) { best = Some([c, width, r, h]); }
            }
        } }
        let Some(g) = best else { break };
        for r in g[2]..g[2] + g[3] { for c in g[0]..g[0] + g[1] { used[(r * cols + c) as usize] = true; } }
        out.push((g, "빈 곳", 0.6));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn paint(v: &mut [u8], w: usize, r: [usize; 4], f: impl Fn(usize, usize) -> [u8; 3]) { for y in r[1]..r[3] { for x in r[0]..r[2] { v[(y * w + x) * 3..][..3].copy_from_slice(&f(x, y)); } } }
    fn noise(x: usize, y: usize) -> [u8; 3] { let n = (x * 7919 + y * 104_729) ^ (x * y); [(40 + n % 160) as u8, (60 + (n / 7) % 150) as u8, (30 + (n / 13) % 170) as u8] }
    /// 1260×891 (A3 300%): 왼쪽 큰 사진, 오른쪽 위 사진, 오른쪽 아래 글 줄 (지어낸 그림)
    fn page() -> (usize, usize, Vec<u8>) {
        let (w, h) = (1260, 891);
        let mut v = vec![255u8; w * h * 3];
        paint(&mut v, w, [60, 60, 624, 831], noise);
        paint(&mut v, w, [636, 60, 1200, 440], noise);
        for l in 0..12 { for c in 0..50 { let (x, y) = (640 + c * 11, 460 + l * 13); paint(&mut v, w, [x, y, x + 7, y + 8], |x, y| if (x + y) % 3 == 0 { [250, 250, 250] } else { [30, 30, 30] }); } }
        (w, h, v)
    }
    #[test]
    fn three_cells() {
        let (w, h, v) = page();
        let f = analyze(w, h, &v, 12, 24, None).unwrap();
        let got: Vec<_> = f.cells.iter().filter(|c| c.1 != "빈 곳").map(|c| (c.0, c.1)).collect();
        assert_eq!(got.len(), 3, "{:?}", f);
        assert_eq!(got.iter().filter(|c| c.1 == "그림").count(), 2, "{:?}", got);
        assert!(got.contains(&([0, 6, 0, 24], "그림")), "{:?}", got);
        assert!(got.iter().any(|c| c.1 == "글" && c.0[0] == 6 && c.0[1] == 6), "{:?}", got);
        assert!(f.cells.iter().all(|c| c.2 > 0.0 && c.2 <= 1.0));
    }
    /// 줄 사이가 넓은 글도 줄마다 쪼개지 않음
    #[test]
    fn wide_lines_are_one_cell() {
        let (w, h) = (900, 636);
        let mut v = vec![255u8; w * h * 3];
        paint(&mut v, w, [45, 60, 855, 400], noise);
        for l in 0..5 { for c in 0..38 { let (x, y) = (45 + c * 11 + (l * 5 + c / 6 * 3) % 5, 460 + l * 25); paint(&mut v, w, [x, y, x + 7, y + 12], |x, y| if (x + y) % 3 == 0 { [250, 250, 250] } else { [30, 30, 30] }); } }
        let f = analyze(w, h, &v, 12, 24, None).unwrap();
        assert_eq!(f.cells.iter().filter(|c| c.1 == "글").count(), 1, "{:?}", f.cells);
    }
    #[test]
    fn odd_pictures_do_not_stop() {
        assert!(analyze(10, 10, &[0; 300], 12, 24, None).is_err());
        assert!(analyze(400, 400, &vec![255; 480_000], 12, 24, None).is_err());
        assert!(analyze(400, 400, &vec![255; 100], 12, 24, None).is_err());
        for s in 0..6usize {
            let (w, h) = (130 + s * 97, 700 - s * 90);
            let v: Vec<u8> = (0..w * h * 3).map(|i| if s % 2 == 0 { ((i * 31 + i / 97) % 256) as u8 } else if i / 300 % (s + 3) == 0 { 20 } else { 255 }).collect();
            for (c, r) in [(1, 1), (12, 24), (48, 60)] { if let Ok(f) = analyze(w, h, &v, c, r, None) { assert!(f.cells.iter().all(|x| x.0[0] >= 0 && x.0[2] >= 0 && x.0[0] + x.0[1] <= c && x.0[2] + x.0[3] <= r)); } }
        }
        let _ = analyze(500, 400, &vec![90; 600_000], 12, 24, Some([0.9, 0.9, 0.1, 0.1]));
    }
}
