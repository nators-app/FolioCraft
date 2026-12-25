//! v2.6.28 복사의 방식 — 작가 12-26: 「C에 명령어를 한겹 더 둘까? … 그냥복사, 같은자리에 복사, 등간격 복사, 기준점을 잡는 개념으로 하고
//!   분여넣기 할때 마지막으로 복사된 개념을 인지해서 PA나 CTRL V는 범용적으로 동작하게 … 외부에서 다른 복사 활동이나 내부에서 다른 CTRL+C가 활성화 되면 풀리는식으로」
//!   「미리보기+보이는채로 간격 바꾸기로 하지. 다만 있는 간격 따라가기, 사이채우기도 옵션으로」
//! - 방식은 이 화면의 기억일 뿐 문서에 들어가지 않음. 복사할 때마다 다른 표시를 윈도우 클립보드에 넣고, 붙일 때 견주어 그대로일 때만 그 방식을 씀
//! - 등간격: 마지막에 놓은 칸(chain)에서 마우스가 있는 쪽으로. 되돌려서 없어진 칸은 건너뛰므로 기준도 함께 돌아감
//! - 흐린 칸은 종이 위의 .drawghost 하나 (인쇄 · 저장 · 되돌리기에 안 들어감)
use super::*;
use super::cwords as c;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum How { Plain, Same, Step, Base(usize, [f64; 2]) }
struct St {
    how: How, grid: bool, gap: f64,
    /// 이번 복사의 표시 · 클립보드에 들어갔는지 · 그 뒤 다른 복사가 있었을 수 있는지
    token: String, wrote: Option<bool>, dirty: bool,
    page: usize, rect: [f64; 4], parts: Vec<[f64; 4]>,
    chain: Vec<Vec<String>>,
}
thread_local! {
    static ST: RefCell<St> = const { RefCell::new(St { how: How::Plain, grid: false, gap: 5.0, token: String::new(), wrote: None, dirty: false, page: 0, rect: [0.0; 4], parts: Vec::new(), chain: Vec::new() }) };
    static MOUSE: std::cell::Cell<(f64, f64)> = const { std::cell::Cell::new((-1.0, -1.0)) };
}
fn st<R>(f: impl FnOnce(&mut St) -> R) -> R { ST.with(|s| f(&mut s.borrow_mut())) }
fn r3(v: f64) -> f64 { (v * 1000.0).round() / 1000.0 }
fn page_h(a: &App) -> f64 { fv(&a.pan_eff()["h"]) }

// ───────────────────────── 복사 ─────────────────────────
/// 칸을 담을 때마다(어느 길로든) 불림 → 그냥 복사로 돌아가고 자리를 기억. 돌려주는 글 = 클립보드에 넣을 표시
pub fn taken(a: &App, ks: &[String], name: &str) -> String {
    let rect = draw::bounds(a, ks);
    let parts = ks.iter().map(|k| { let r = handles::vis(a, k); [r[0] - rect[0], r[1] - rect[1], r[2], r[3]] }).collect();
    thread_local! { static N: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }
    let n = N.with(|n| { n.set(n.get() + 1); n.get() });
    let token = format!("#{:x}{:x}", (js_sys::Date::now() as u64) & 0xfff_ffff, n);
    let page = a.page_of(&ks[0]);
    st(|s| { s.how = How::Plain; s.token = token.clone(); s.wrote = None; s.dirty = false; s.page = page; s.rect = rect; s.parts = parts; s.chain = vec![ks.to_vec()]; });
    format!("PAS-칸 {} {}", name, token)
}
/// 윈도우 클립보드에 표시 넣기 — 브라우저가 거절했는지도 기억
pub fn write(t: &str) {
    let token = st(|s| s.token.clone());
    let done = move |ok: bool| st(|s| if s.token == token { s.wrote = Some(ok); });
    let p = (|| { let nav = Reflect::get(&win(), &"navigator".into()).ok()?; let cb = Reflect::get(&nav, &"clipboard".into()).ok()?; let f: Function = Reflect::get(&cb, &"writeText".into()).ok()?.dyn_into().ok()?; f.call1(&cb, &t.into()).ok()?.dyn_into::<Promise>().ok() })();
    let Some(p) = p else { done(false); return };
    spawn_local(async move { done(JsFuture::from(p).await.is_ok()); });
}
/// 클립보드의 글이 이 화면에서 마지막에 복사한 칸인가
pub fn ours(text: &str) -> bool {
    if !with(|a| a.clip.is_some()).unwrap_or(false) { return false; }
    st(|s| !s.token.is_empty() && (text.trim_end().ends_with(&s.token) || s.wrote == Some(false) && !s.dirty))
}
/// 그 뒤 다른 복사가 없었던 것이 확실한가 (아니면 클립보드를 읽어 견줌)
pub fn sure() -> bool { st(|s| !s.dirty) }
/// 밖에서 온 것을 붙임 → 방식이 풀림
pub fn release() { st(|s| s.how = How::Plain); }

pub fn copy(how: How) -> bool {
    let Some((_, n)) = edit::take_sel(false) else { return false };
    st(|s| s.how = how);
    toast(&match how { How::Plain => c::copied(n), How::Same => c::copied_same(n), How::Base(..) => c::copied_base(n), How::Step => c::copied_step(n) });
    true
}
/// 기준점을 누른 때 (같은 점으로 이어 놓는 동안은 다시 담지 않음)
pub fn copy_base(p: usize, m: [f64; 2]) {
    let ks = with(|a| multi::targets(a)).unwrap_or_default();
    if st(|s| s.how != How::Base(p, m) || s.chain.first() != Some(&ks)) { copy(How::Base(p, m)); }
}

// ───────────────────────── 붙이기 ─────────────────────────
/// 마지막 복사 방식대로 (PA · Ctrl+V · 메뉴). at = 화면에서 누른 자리
pub fn paste(at: Option<(f64, f64)>) {
    let Some(clip) = with(|a| a.clip.clone()).flatten() else { toast(c::NO_CLIP); return };
    if let Some(m) = at { MOUSE.with(|x| x.set(m)); }
    cline::stop(false);
    match st(|s| s.how) {
        How::Plain => edit::start_placing(clip, at),
        How::Same => draw::paste_in_place(),
        How::Base(..) => match at { Some((x, y)) => { if let Some((p, m)) = page_at(x, y) { place_base(p, m); } } None => cline::base_on() },
        How::Step => { place_next(); cline::step_on(); }
    }
}
/// 화면 자리 → (페이지, mm)
fn page_at(x: f64, y: f64) -> Option<(usize, [f64; 2])> {
    let sh = cline::under_sheet(x, y)?;
    let p = data(&sh, "p").parse().ok()?;
    Some((p, with(|a| mm_in(a, &sh, x, y))?))
}
fn mm_in(a: &App, sh: &Element, x: f64, y: f64) -> [f64; 2] { let (r, s) = (sh.get_bounding_client_rect(), a.mm_per_px(sh)); [(x - r.left()) * s, (y - r.top()) * s] }
/// 담은 칸을 p페이지의 to(전체 네모의 왼쪽 위)에 — 되돌리기 점은 부른 쪽이
fn put(a: &mut App, p: usize, to: [f64; 2]) -> Vec<String> {
    let Some(clip) = a.clip.clone() else { return vec![] };
    let g = |i: usize| clip["g0"][i].as_i64().unwrap_or(0);
    let n = a.place_any(&clip, p, g(0), g(1));
    let b = draw::bounds(a, &n);
    let (dx, dy) = (to[0] - b[0], to[1] - b[1]);
    if dx.abs() < 0.001 && dy.abs() < 0.001 { return n; }
    for k in &n {
        let m = v269::seen(a, k);
        multi::put_mm(a, k, [r3(m[0] + dx), r3(m[1] + dy), m[2], m[3]]);
        // 꺾쇠가 가리키는 곳도 함께
        if let Some(e) = a.s.dat.get_mut(k).filter(|d| note::is_lead(d)).and_then(|d| d["끝"].as_array_mut()) { for t in e { *t = json!([r3(fv(&t[0]) + dx), r3(fv(&t[1]) + dy)]); } }
    }
    n
}
fn finish(a: &mut App, ks: &[String]) {
    a.commit(); kan::draw_prop(a);
    if ks.len() > 1 { let l = ks[ks.len() - 1].clone(); multi::set_in(a, ks.to_vec(), &l); } else if let Some(k) = ks.first() { a.select(k); }
    edit::update_ftb(a);
}
/// 기준점이 누른 점 m에 오게
pub fn place_base(p: usize, m: [f64; 2]) {
    let How::Base(_, b) = st(|s| s.how) else { return };
    let r = st(|s| s.rect);
    with(|a| { a.snap(); let n = put(a, p, [m[0] - b[0] + r[0], m[1] - b[1] + r[1]]); finish(a, &n); toast(&c::done(cline::name_of("PASTE"), n.len())); });
}
/// 기준점 붙이기의 흐린 칸: (기준점, 칸들)
pub fn base_boxes() -> Option<([f64; 2], Vec<[f64; 4]>)> {
    st(|s| match s.how { How::Base(_, b) => Some((b, s.parts.iter().map(|x| [x[0] + s.rect[0], x[1] + s.rect[1], x[2], x[3]]).collect())), _ => None })
}

// ───────────────────────── 등간격 ─────────────────────────
#[derive(Clone, Copy, PartialEq, Debug)]
enum Dir { L, R, U, D }
/// 마지막 칸에서 마우스가 있는 쪽: 칸 밖이면 더 멀리 벗어난 축, 칸 안이면 가운데에서 치우친 쪽
fn toward(b: [f64; 4], m: [f64; 2]) -> Dir {
    let (cx, cy) = (b[0] + b[2] / 2.0, b[1] + b[3] / 2.0);
    let out = |v: f64, lo: f64, len: f64| (lo - v).max(v - lo - len).max(0.0);
    let (ox, oy) = (out(m[0], b[0], b[2]), out(m[1], b[1], b[3]));
    let (dx, dy) = (m[0] - cx, m[1] - cy);
    let across = if ox > 0.0 || oy > 0.0 { ox >= oy } else { dx.abs() / b[2].max(0.1) >= dy.abs() / b[3].max(0.1) };
    if across { if dx < 0.0 { Dir::L } else { Dir::R } } else if dy < 0.0 { Dir::U } else { Dir::D }
}
/// b에서 한 걸음: 간격 gap, 또는 그리드(왼쪽 · 위 끝이 붙을 선)에서 b와 겹치지 않는 다음 자리
fn step(b: [f64; 4], sz: [f64; 2], d: Dir, gap: f64, grid: Option<(&[f64], &[f64])>) -> Option<[f64; 2]> {
    const E: f64 = 0.05;
    let first = |v: &[f64], at: f64| v.iter().copied().filter(|x| *x >= at - E).min_by(|a, b| a.total_cmp(b));
    let last = |v: &[f64], at: f64| v.iter().copied().filter(|x| *x <= at + E).max_by(|a, b| a.total_cmp(b));
    Some(match (d, grid) {
        (Dir::R, None) => [b[0] + b[2] + gap, b[1]], (Dir::L, None) => [b[0] - gap - sz[0], b[1]],
        (Dir::D, None) => [b[0], b[1] + b[3] + gap], (Dir::U, None) => [b[0], b[1] - gap - sz[1]],
        (Dir::R, Some(g)) => [first(g.0, b[0] + b[2])?, b[1]], (Dir::L, Some(g)) => [last(g.0, b[0] - sz[0])?, b[1]],
        (Dir::D, Some(g)) => [b[0], first(g.1, b[1] + b[3])?], (Dir::U, Some(g)) => [b[0], last(g.1, b[1] - sz[1])?],
    })
}
fn hit(a: [f64; 4], b: [f64; 4]) -> bool { let o = |i: usize| (a[i] + a[i + 2]).min(b[i] + b[i + 2]) - a[i].max(b[i]); o(0) > 0.2 && o(1) > 0.2 }
/// 다음 자리 — 이어 놓은 칸들과 겹치면 그쪽으로 더 나아감
fn next_at(b: [f64; 4], sz: [f64; 2], d: Dir, gap: f64, grid: Option<(&[f64], &[f64])>, mine: &[[f64; 4]]) -> Option<[f64; 2]> {
    let mut from = b;
    for _ in 0..300 {
        let t = step(from, sz, d, gap, grid)?;
        let r = [t[0], t[1], sz[0], sz[1]];
        if !mine.iter().any(|m| hit(*m, r)) { return Some(t); }
        from = r;
    }
    None
}
fn fits(t: [f64; 2], sz: [f64; 2], w: f64, h: f64) -> bool { t[0] >= -0.05 && t[1] >= -0.05 && t[0] + sz[0] <= w + 0.05 && t[1] + sz[1] <= h + 0.05 }

struct Aim { p: usize, to: Option<[f64; 2]>, from: Option<[f64; 4]>, d: Dir }
fn aim(a: &App, s: &St) -> Option<Aim> {
    let (x, y) = MOUSE.with(|m| m.get());
    let live: Vec<(usize, [f64; 4])> = s.chain.iter().filter(|ks| ks.iter().all(|k| a.live(k))).map(|ks| (a.page_of(&ks[0]), draw::bounds(a, ks))).collect();
    let (p, b) = live.last().copied().unwrap_or((s.page, s.rect));
    let sz = [s.rect[2], s.rect[3]];
    let over = cline::under_sheet(x, y).and_then(|e| data(&e, "p").parse::<usize>().ok());
    // 다른 페이지 위에 마우스가 있으면 그 페이지의 같은 자리부터 이어 감
    if let Some(q) = over.filter(|q| *q != p) { return Some(Aim { p: q, to: Some([b[0], b[1]]).filter(|t| fits(*t, sz, a.g.w, page_h(a))), from: None, d: Dir::R }); }
    let sh = sheet_of(p).filter(|e| e.get_bounding_client_rect().width() > 1.0)?;
    let d = toward(b, mm_in(a, &sh, x, y));
    let g = s.grid.then(|| snapto::grid(a, p));
    let mine: Vec<[f64; 4]> = live.iter().filter(|l| l.0 == p).map(|l| l.1).collect();
    let to = next_at(b, sz, d, s.gap, g.as_ref().map(|g| (&g[0][..], &g[2][..])), &mine).filter(|t| fits(*t, sz, a.g.w, page_h(a)));
    Some(Aim { p, to, from: Some(b), d })
}
fn place_next() {
    let ok = with(|a| {
        let Some((p, to)) = st(|s| aim(a, s)).map(|m| (m.p, m.to)) else { toast(c::NO_SPOT); return };
        let Some(to) = to else { toast(c::NO_ROOM); return };
        a.snap();
        let n = put(a, p, to);
        finish(a, &n);
        st(|s| { s.chain.retain(|ks| ks.iter().all(|k| a.live(k))); s.chain.push(n.clone()); });
        toast(&c::done(cline::name_of("COPYSTEP"), n.len()));
    });
    let _ = ok;
}
/// 미리보기 중에 페이지를 누름
pub fn click(x: f64, y: f64) { MOUSE.with(|m| m.set((x, y))); place_next(); show(); }
pub fn gap_label() -> String { st(|s| if s.grid { c::STEP_GRID.to_string() } else { c::mm(s.gap) }) }
pub fn is_grid() -> bool { st(|s| s.grid) }
pub fn set_grid(on: bool) { st(|s| s.grid = on); show(); }
/// 간격 (mm). keep = 다음에도 이 간격으로 시작
pub fn set_gap(v: f64, keep: bool) { let v = v.clamp(0.0, 1000.0); st(|s| { s.gap = v; s.grid = false; }); if keep { view::put("pas-copygap", &kan::fmt_mm(v)); } show(); }
/// 다음 자리의 흐린 칸
pub fn show() {
    if !cline::stepping() { return; }
    let r = with(|a| st(|s| aim(a, s).map(|m| (m, s.parts.clone(), [s.rect[2], s.rect[3]], s.gap)))).flatten();
    let Some((m, parts, sz, gap)) = r else { draw::ghost_clear(); return };
    let t = m.to.or_else(|| m.from.and_then(|b| step(b, sz, m.d, gap, None)));
    let Some(t) = t else { draw::ghost_clear(); return };
    let boxes: Vec<[f64; 4]> = parts.iter().map(|b| [t[0] + b[0], t[1] + b[1], b[2], b[3]]).collect();
    // 마지막 칸과 다음 자리 사이의 가운데에 간격을 적음
    let link = m.from.map(|b| { let (bx, by, cx, cy) = (b[0], b[1], b[0] + b[2] / 2.0, b[1] + b[3] / 2.0); match m.d { Dir::R => [bx + b[2], cy, t[0], cy], Dir::L => [bx, cy, t[0] + sz[0], cy], Dir::D => [cx, by + b[3], cx, t[1]], Dir::U => [cx, by, cx, t[1] + sz[1]] } });
    let label = if m.to.is_none() { c::NO_ROOM.to_string() } else if m.from.is_none() { c::STEP_SAME.to_string() } else { gap_label() };
    ghost(m.p, &boxes, link, [t[0], t[1]], &label, m.to.is_some());
}
fn ghost(p: usize, boxes: &[[f64; 4]], link: Option<[f64; 4]>, at: [f64; 2], label: &str, ok: bool) {
    let Some(sh) = sheet_of(p) else { return };
    let g = q(".drawghost").unwrap_or_else(|| create("div", "drawghost"));
    if g.parent_element().map(|x| !x.is_same_node(Some(&sh))).unwrap_or(true) { sh.append_child(&g).ok(); }
    let (w, h) = with(|a| (a.g.w, page_h(a))).unwrap_or((420.0, 297.0));
    let (ink, fill) = if ok { ("#2F6FDE", "rgba(47,111,222,.16)") } else { ("#C23B33", "rgba(194,59,51,.12)") };
    let mut b: String = boxes.iter().map(|b| format!(r#"<rect x="{:.3}" y="{:.3}" width="{:.3}" height="{:.3}" fill="{}" stroke="{}" stroke-width=".35" stroke-dasharray="1.6 1.1"/>"#, b[0], b[1], b[2], b[3], fill, ink)).collect();
    if let Some(l) = link { b += &format!(r#"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}" stroke="{}" stroke-width=".5"/>"#, l[0], l[1], l[2], l[3], ink); }
    g.set_inner_html(&format!(r#"<svg viewBox="0 0 {} {}">{}</svg><b style="left:{:.3}mm;top:{:.3}mm;background:{}">{}</b>"#, w, h, b, at[0].clamp(0.0, (w - 20.0).max(0.0)) + 1.0, at[1].clamp(0.0, (h - 8.0).max(0.0)) + 1.0, ink, esc(label)));
}

/// 고른 것이 (그룹은 하나로 쳐서) 꼭 둘인가 → [먼저 것, 마지막에 고른 것]
fn two(a: &App) -> Option<[Vec<String>; 2]> {
    let ks = multi::targets(a);
    let mut u: Vec<Vec<String>> = vec![];
    for k in &ks { if u.iter().any(|v| v.contains(k)) { continue; } let m = grp::members(a, k); u.push(if m.is_empty() { vec![k.clone()] } else { m }); }
    if u.len() != 2 || a.page_of(&u[0][0]) != a.page_of(&u[1][0]) { return None; }
    if a.sel.as_ref().map(|s| u[0].contains(s)).unwrap_or(false) { u.swap(0, 1); }
    let b = u.pop()?; Some([u.pop()?, b])
}
pub fn has_two() -> bool { with(|a| two(a).is_some()).unwrap_or(false) }
/// 두 네모 사이의 빈 거리. 겹치거나 대각선이면 없음
fn between(a: [f64; 4], b: [f64; 4]) -> Option<f64> {
    let far = |i: usize| (b[i] - a[i] - a[i + 2]).max(a[i] - b[i] - b[i + 2]);
    let (x, y) = (far(0), far(1));
    match (x > -0.05, y > -0.05) { (true, false) => Some(x.max(0.0)), (false, true) => Some(y.max(0.0)), _ => None }
}
/// 등간격 복사 시작 (num · grid · follow) → 미리보기를 켤지
pub fn begin(kind: &str) -> bool {
    let mut chain = None;
    if kind == "follow" {
        let Some(u) = with(|a| two(a)).flatten() else { toast(c::NEED_TWO); return false };
        let Some(gap) = with(|a| between(draw::bounds(a, &u[0]), draw::bounds(a, &u[1]))).flatten() else { toast(c::NO_GAP); return false };
        // 마지막에 고른 것을 담음
        with(|a| { let l = u[1][0].clone(); if u[1].len() > 1 { multi::set_in(a, u[1].clone(), &l) } else { multi::clear(); a.select(&l) } });
        st(|s| { s.gap = gap; s.grid = false; });
        chain = Some(u.to_vec());
    } else {
        st(|s| { s.grid = kind == "grid"; if let Ok(v) = view::get("pas-copygap", "5").parse::<f64>() { if kind == "num" { s.gap = v; } } });
    }
    if !copy(How::Step) { return false; }
    if let Some(ch) = chain { st(|s| s.chain = ch); }
    true
}

// ───────────────────────── 사이 채우기 ─────────────────────────
const NEAR: f64 = 3.0;
/// 시작 s · 끝 e 사이에 n개 → (자리들, 사이 간격). 가로세로는 더 긴 쪽, 앞뒤 칸은 시작 · 끝 점에 꼭 닿음
fn slots(src: [f64; 4], s: [f64; 2], e: [f64; 2], n: usize) -> Option<(Vec<[f64; 2]>, f64)> {
    let i = if (e[0] - s[0]).abs() >= (e[1] - s[1]).abs() { 0 } else { 1 };
    let (mut lo, mut hi, size) = (s[i].min(e[i]), s[i].max(e[i]), src[i + 2]);
    // 원래 칸의 줄에서 눌렀으면 그 줄에 맞추고, 원래 칸의 끝 가까이를 눌렀으면 그 끝부터 (살짝 어긋나 거의 겹친 칸이 생기지 않게)
    let j = 1 - i;
    let on = s[j] >= src[j] - 0.5 && s[j] <= src[j] + src[j + 2] + 0.5;
    let row = if on { src[j] } else { s[j] };
    if on && (lo - src[i]).abs() < NEAR { lo = src[i]; }
    if on && (hi - src[i] - size).abs() < NEAR { hi = src[i] + size; }
    let rest = hi - lo - size * n as f64;
    if n == 0 || rest < -0.05 { return None; }
    let gap = if n > 1 { rest / (n - 1) as f64 } else { 0.0 };
    let v = (0..n).map(|k| { let at = if n == 1 { lo + rest / 2.0 } else { lo + k as f64 * (size + gap) }; if i == 0 { [r3(at), row] } else { [row, r3(at)] } }).collect();
    Some((v, gap))
}
fn fill_plan(a: &App, p: usize, s: [f64; 2], e: [f64; 2], n: usize) -> Option<(Vec<[f64; 2]>, f64, [f64; 4])> {
    let ks = multi::targets(a);
    let k0 = ks.first()?;
    let b = draw::bounds(a, &ks.iter().filter(|k| a.page_of(k) == a.page_of(k0)).cloned().collect::<Vec<_>>());
    let (v, gap) = slots(b, s, e, n)?;
    if !v.iter().all(|t| fits(*t, [b[2], b[3]], a.g.w, page_h(a))) { return None; }
    // 원래 칸이 이미 있는 자리는 그 칸으로 침
    let here = a.page_of(k0) == p;
    Some((v.into_iter().filter(|t| !(here && (t[0] - b[0]).abs() < 0.3 && (t[1] - b[1]).abs() < 0.3)).collect(), gap, b))
}
pub fn fill_show(p: usize, s: [f64; 2], e: [f64; 2], n: usize) {
    let Some(plan) = with(|a| fill_plan(a, p, s, e, n.clamp(1, 60))) else { return };
    match plan {
        Some((v, gap, b)) => ghost(p, &v.iter().map(|t| [t[0], t[1], b[2], b[3]]).collect::<Vec<_>>(), None, *v.first().unwrap_or(&s), &if n > 1 { c::fill_label(n, gap) } else { n.to_string() }, true),
        None => ghost(p, &[[s[0].min(e[0]), s[1].min(e[1]), (e[0] - s[0]).abs(), (e[1] - s[1]).abs()]], None, s, c::NO_ROOM, false),
    }
}
pub fn fill(p: usize, s: [f64; 2], e: [f64; 2], n: usize) {
    let Some(Some((v, gap, _))) = with(|a| fill_plan(a, p, s, e, n)) else { toast(c::NO_ROOM); return };
    if !copy(How::Step) { return; }
    with(|a| {
        a.snap();
        let mut all = vec![];
        for t in &v { let n = put(a, p, *t); all.push(n); }
        let flat: Vec<String> = all.iter().flatten().cloned().collect();
        finish(a, &flat);
        // 이어서 붙이면 같은 간격으로
        st(|s| { s.gap = r3(gap); s.grid = false; s.chain.extend(all); });
        toast(&c::filled(v.len(), gap));
    });
}

pub fn wire() {
    hub::cap::<PointerEvent>("pointermove", |e| { MOUSE.with(|m| m.set((e.client_x() as f64, e.client_y() as f64))); show(); });
    listen::<web_sys::Event>(win().as_ref(), "scroll", Some(true), |_| show());
    // 다른 복사가 있었을 수 있는 때: 다른 창에 다녀옴 · 이 화면에서 글을 복사함
    listen::<web_sys::Event>(win().as_ref(), "blur", None, |_| st(|s| s.dirty = true));
    for ev in ["copy", "cut"] { hub::cap::<web_sys::Event>(ev, |_| st(|s| s.dirty = true)); }
}

#[cfg(test)]
mod t {
    use super::*;
    const B: [f64; 4] = [100.0, 50.0, 40.0, 20.0];
    #[test] fn dirs() {
        for (m, d) in [([200.0, 60.0], Dir::R), ([20.0, 60.0], Dir::L), ([120.0, 5.0], Dir::U), ([138.0, 90.0], Dir::D), ([135.0, 60.0], Dir::R), ([120.0, 52.0], Dir::U), ([150.0, 100.0], Dir::D)] { assert_eq!(toward(B, m), d, "{:?}", m); }
    }
    #[test] fn steps() {
        let z = [40.0, 20.0];
        let f = |d, g| next_at(B, z, d, 5.0, g, &[B]);
        assert_eq!([f(Dir::R, None), f(Dir::L, None), f(Dir::U, None), f(Dir::D, None)], [Some([145.0, 50.0]), Some([55.0, 50.0]), Some([100.0, 25.0]), Some([100.0, 75.0])]);
        let (x, y) = ([10.0, 55.0, 100.0, 145.0, 190.0], [10.0, 50.0, 90.0]);
        let g = Some((&x[..], &y[..]));
        assert_eq!([f(Dir::R, g), f(Dir::L, g), f(Dir::U, g), f(Dir::D, g)], [Some([145.0, 50.0]), Some([55.0, 50.0]), Some([100.0, 10.0]), Some([100.0, 90.0])]);
        // 오른쪽에 하나 놓은 뒤 왼쪽으로 가면 처음 칸을 건너뜀
        let r = [145.0, 50.0, 40.0, 20.0];
        assert_eq!(next_at(r, z, Dir::L, 5.0, None, &[B, r]), Some([55.0, 50.0]));
        assert_eq!(next_at([190.0, 50.0, 40.0, 20.0], z, Dir::R, 0.0, g, &[]), None);
        assert!(!fits([400.0, 0.0], z, 420.0, 297.0) && fits([380.0, 277.0], z, 420.0, 297.0));
    }
    #[test] fn gaps() {
        assert_eq!(between(B, [147.0, 55.0, 10.0, 10.0]), Some(7.0)); assert_eq!(between([147.0, 55.0, 10.0, 10.0], B), Some(7.0));
        assert_eq!(between(B, [110.0, 73.0, 10.0, 10.0]), Some(3.0));
        assert_eq!(between(B, [150.0, 90.0, 10.0, 10.0]), None); assert_eq!(between(B, [110.0, 60.0, 10.0, 10.0]), None);
    }
    #[test] fn fills() {
        let (v, g) = slots(B, [100.0, 60.0], [300.0, 66.0], 4).unwrap();
        assert!((g - 40.0 / 3.0).abs() < 1e-9); assert_eq!(v[0], [100.0, 50.0]); assert_eq!(v[3], [260.0, 50.0]);
        assert_eq!(slots(B, [300.0, 60.0], [100.0, 60.0], 4).unwrap().0, v);
        assert_eq!(slots(B, [101.4, 60.0], [300.0, 60.0], 4).unwrap().0, v); // 끝을 조금 빗겨 눌러도
        assert_eq!(slots(B, [10.0, 100.0], [20.0, 200.0], 2).unwrap().0, [[10.0, 100.0], [10.0, 180.0]]);
        assert!(slots(B, [100.0, 60.0], [200.0, 60.0], 3).is_none());
    }
}
