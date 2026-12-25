//! v2.6.21 표의 열 너비 (검수 03-12의 열 너비) — 고른 표의 세로줄을 끌거나 패널의 「표」 묶음에서 숫자로
//! 너비를 직접 정한 표(표꼴.열)만. 한 열이 넓어진 만큼 옆 열이 좁아져 표 전체 너비는 그대로
use super::*;
use super::wdock as w;
const LEAST: f64 = 3.0;
struct Pull { k: String, i: usize, x: f64, px: f64, from: Vec<f64>, now: Vec<f64> }
thread_local! { static P: RefCell<Option<Pull>> = const { RefCell::new(None) }; }

fn cols(a: &App, k: &str) -> Option<Vec<f64>> {
    let v: Vec<f64> = a.s.dat.get(k)?["표꼴"]["열"].as_array()?.iter().map(fv).collect();
    if v.len() > 1 && v.iter().all(|x| x.is_finite() && *x > 0.0) { Some(v) } else { None }
}
/// i번째와 그다음 열 사이를 d mm만큼 (둘 다 가장 좁은 너비는 지킴)
fn shift(v: &[f64], i: usize, d: f64) -> Vec<f64> {
    let mut o = v.to_vec();
    let (Some(a), Some(b)) = (v.get(i).copied(), v.get(i + 1).copied()) else { return o };
    let (lo, hi) = ((LEAST - a).min(0.0), (b - LEAST).max(0.0));
    let d = vals::r2(d.clamp(lo, hi));
    o[i] = vals::r2(a + d); o[i + 1] = vals::r2(b - d);
    o
}
fn put(a: &mut App, k: &str, v: Vec<f64>) {
    if cols(a, k).as_ref() == Some(&v) { return; }
    a.snap();
    if let Some(d) = a.s.dat.get_mut(k) { d["표꼴"]["열"] = json!(v); }
    vals::show(a, vec![k.to_string()]);
    a.save(); kan::draw_prop(a);
}
fn free(a: &App, k: &str) -> bool { a.live(k) && hub::lock_of(&a.s, k, a.page_of(k)) == "자유" }
/// 패널의 「표」 묶음 (너비를 정할 수 없는 칸이면 빈 글)
pub fn html(a: &App) -> String {
    let Some((k, v)) = a.sel.as_ref().filter(|_| multi::targets(a).len() == 1).and_then(|k| cols(a, k).map(|v| (k, v))) else { return String::new() };
    if v.len() > 12 || !free(a, k) { return String::new(); }
    let f: String = v.iter().enumerate().map(|(i, x)| format!(r#"<label class="pf2">{}<input type="number" data-dkc="{}" min="{}" step="0.5" value="{}"><i>mm</i></label>"#, w::col(i + 1), i, LEAST, vals::r2(*x))).collect();
    format!(r#"<div class="dkcap">{}</div><div class="pg2 dkcols">{}</div>"#, w::C_W, f)
}
/// 마우스 자리에 있는 세로줄: (칸, 왼쪽 열, 1mm의 화면 픽셀, 열들)
fn line_at(e: &PointerEvent) -> Option<(String, usize, f64, Vec<f64>)> {
    let t = closest(&e.target(), ".blk table.e-mm")?;
    if t.closest(".blk").ok().flatten()?.query_selector("[contenteditable=\"true\"]").ok().flatten().is_some() { return None; }
    let k = data(&t.closest(".blk").ok().flatten()?, "k");
    let v = with(|a| if a.mode == Mode::Blk && a.sel.as_deref() == Some(&k) && multi::targets(a).len() == 1 && free(a, &k) { cols(a, &k) } else { None }).flatten()?;
    let r = t.get_bounding_client_rect();
    let px = r.width() / v.iter().sum::<f64>();
    let mut x = r.left();
    for i in 0..v.len() - 1 { x += v[i] * px; if (e.client_x() as f64 - x).abs() <= 3.0 { return Some((k, i, px, v)); } }
    None
}
fn paint(k: &str, v: &[f64]) { if let Some(b) = blk(k) { for (c, x) in qa_in(&b, "table.e-mm col").iter().zip(v) { css(c, "width", &format!("{:.3}mm", x)); } } }
fn mark(on: bool) { if let Some(b) = doc().body() { if has(&b, "dkcol") != on { cls(&b, "dkcol", on); } } }
pub fn wire() {
    hub::cap::<PointerEvent>("pointerdown", |e| {
        if e.button() != 0 || e.shift_key() || e.ctrl_key() { return; }
        let Some((k, i, px, v)) = line_at(&e) else { return };
        e.prevent_default(); e.stop_propagation();
        P.with(|p| *p.borrow_mut() = Some(Pull { k, i, x: e.client_x() as f64, px, now: v.clone(), from: v }));
    });
    hub::cap::<PointerEvent>("pointermove", |e| {
        let on = P.with(|p| {
            let mut p = p.borrow_mut();
            let Some(p) = p.as_mut() else { return false };
            let d = (e.client_x() as f64 - p.x) / p.px;
            p.now = shift(&p.from, p.i, if e.alt_key() { d } else { (d * 2.0).round() / 2.0 });
            paint(&p.k, &p.now); true
        });
        if on { e.prevent_default(); e.stop_propagation(); return; }
        if e.buttons() == 0 { mark(line_at(&e).is_some()); }
    });
    hub::cap::<PointerEvent>("pointerup", |e| { let Some(p) = P.with(|p| p.borrow_mut().take()) else { return }; e.stop_propagation(); mark(false); with(|a| put(a, &p.k, p.now)); });
    hub::cap::<PointerEvent>("pointercancel", |_| { if let Some(p) = P.with(|p| p.borrow_mut().take()) { mark(false); paint(&p.k, &p.from); } });
    hub::cap::<KeyboardEvent>("keydown", |e| if e.key() == "Escape" { if let Some(p) = P.with(|p| p.borrow_mut().take()) { e.prevent_default(); e.stop_propagation(); mark(false); paint(&p.k, &p.from); } });
    listen::<web_sys::Event>(win().as_ref(), "change", None, |e| {
        let Some(i) = closest(&e.target(), "#kanProp [data-dkc]").and_then(|x| x.dyn_into::<HtmlInputElement>().ok()) else { return };
        let (Ok(c), Ok(x)) = (data(&i, "dkc").parse::<usize>(), i.value().trim().parse::<f64>()) else { with(|a| kan::draw_prop(a)); return };
        with(|a| {
            let Some(k) = a.sel.clone() else { return };
            let Some(v) = cols(a, &k).filter(|v| c < v.len()) else { return };
            // 마지막 열은 왼쪽 열에서, 나머지는 오른쪽 열에서 가져옴
            let n = if c + 1 < v.len() { shift(&v, c, x - v[c]) } else { shift(&v, c - 1, v[c] - x) };
            put(a, &k, n); kan::draw_prop(a);
        });
    });
}
#[cfg(test)]
mod tests {
    #[test] fn keeps_total() {
        let v = [10.0, 20.0, 30.0];
        assert_eq!(super::shift(&v, 0, 5.0), [15.0, 15.0, 30.0]); assert_eq!(super::shift(&v, 1, 99.0), [10.0, 47.0, 3.0]); assert_eq!(super::shift(&v, 0, -99.0), [3.0, 27.0, 30.0]); assert_eq!(super::shift(&v, 2, 5.0), v);
        assert_eq!(super::shift(&[2.0, 2.0], 0, 1.0), [2.0, 2.0]);
    }
}
