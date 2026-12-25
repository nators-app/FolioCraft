//! v2.6.13 표 셀 골라 색 칠하기
//! - 고른 칸 안의 표 셀을 한 번 누르면 그 셀, Shift+누르기 · 끌기로 네모 범위
//! - 떠 있는 도구줄: 바탕/글씨 · 프리셋 1~10번 색(제한 밖은 흐리게) · 흰색 · 굵게 · 정렬 · 지움
//! - 값은 자료.셀꾸밈["줄,열"] = {bg, fg, b, al} — 색은 「$n」(프리셋 번호)이라 프리셋을 바꾸면 함께 바뀜
use super::*;
use pas_core::pal as cp;

#[derive(Clone)]
struct Sel { k: String, sr: bool, a: (usize, usize), b: (usize, usize) }
thread_local! {
    static SEL: RefCell<Option<Sel>> = RefCell::new(None);
    static DOWN: RefCell<(f64, f64, Option<(String, bool, usize, usize)>)> = RefCell::new((0.0, 0.0, None));
    static MODE: RefCell<&'static str> = RefCell::new("bg");
}

fn rc_of(c: &Element) -> Option<(bool, usize, usize)> {
    if let (Ok(r), Ok(cc)) = (data(c, "sr").parse::<usize>(), data(c, "sc").parse::<usize>()) { return Some((true, r, cc)); }
    if let (Ok(r), Ok(cc)) = (data(c, "r").parse::<usize>(), data(c, "c").parse::<usize>()) { return Some((false, r, cc)); }
    None
}
/// 누른 자리의 셀: (칸, 개요식?, 줄, 열)
fn hit(t: &Option<web_sys::EventTarget>) -> Option<(String, bool, usize, usize)> {
    let el = closest(t, ".blk.sel[data-k]")?;
    closest(t, ".dat")?;
    if closest(t, "[contenteditable=\"true\"], .rawtbl").is_some() { return None; }
    let c = closest(t, "[data-sr][data-sc], .dat [data-r][data-c]")?;
    if !el.contains(Some(&c)) { return None; }
    let (sr, r, cc) = rc_of(&c)?;
    Some((data(&el, "k"), sr, r, cc))
}
fn cells(s: &Sel) -> Vec<(usize, usize)> {
    let (r0, r1) = (s.a.0.min(s.b.0), s.a.0.max(s.b.0));
    let (c0, c1) = (s.a.1.min(s.b.1), s.a.1.max(s.b.1));
    let mut v = vec![];
    for r in r0..=r1 { for c in c0..=c1 { v.push((r, c)); } }
    v
}
fn elems(s: &Sel) -> Vec<Element> {
    let Some(el) = blk(&s.k) else { return vec![] };
    let want = cells(s);
    let sel = if s.sr { "[data-sr][data-sc]" } else { ".dat [data-r][data-c]" };
    let l = el.query_selector_all(sel).ok();
    let mut out = vec![];
    if let Some(l) = l { for i in 0..l.length() { if let Some(e) = l.get(i).and_then(|n| n.dyn_into::<Element>().ok()) { if let Some((_, r, c)) = rc_of(&e) { if want.contains(&(r, c)) { out.push(e); } } } } }
    out
}
/// v2.6.13 엑셀 붙여넣기 자리: 고른 셀 범위의 왼쪽 위 (개요식 표는 빼고)
/// 골라 둔 셀들 (칸, 셀, 개요식?)
pub fn selection() -> Option<(String, Vec<(usize, usize)>, bool)> { SEL.with(|s| s.borrow().clone()).map(|s| (s.k.clone(), cells(&s), s.sr)) }
pub fn anchor() -> Option<(String, usize, usize)> { SEL.with(|s| s.borrow().clone()).filter(|s| !s.sr).map(|s| (s.k.clone(), s.a.0.min(s.b.0), s.a.1.min(s.b.1))) }
pub fn clear() {
    for e in qa(".csel") { cls(&e, "csel", false); }
    SEL.with(|s| *s.borrow_mut() = None);
    if let Some(b) = q("#cellBar") { cls(&b, "on", false); }
}
/// 고른 셀 다시 표시 (그린 뒤에도)
pub fn mark() {
    for e in qa(".csel") { cls(&e, "csel", false); }
    let Some(s) = SEL.with(|s| s.borrow().clone()) else { return };
    let es = elems(&s);
    if es.is_empty() { clear(); return; }
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, 0f64, 0f64);
    for e in &es { cls(e, "csel", true); let r = e.get_bounding_client_rect(); x0 = x0.min(r.left()); y0 = y0.min(r.top()); x1 = x1.max(r.right()); y1 = y1.max(r.bottom()); }
    bar(x0, y0, x1, y1);
}
fn bar(x0: f64, y0: f64, x1: f64, y1: f64) {
    let b = q("#cellBar").unwrap_or_else(|| { let e = create("div", ""); e.set_id("cellBar"); doc().body().unwrap().append_child(&e).ok(); e });
    let p = super::pal::preset_for(&super::pal::cur_bundle());
    let lim = cp::usable(&p);
    let cols = cp::colors(&p);
    let mode = MODE.with(|m| *m.borrow());
    let n = SEL.with(|s| s.borrow().as_ref().map(|s| cells(s).len())).unwrap_or(0);
    let mut h = format!(r#"<span class="cbn">셀 {}개</span><span class="cbm"><button data-cm="bg" class="{}">바탕</button><button data-cm="fg" class="{}">글씨</button></span><span class="cbd">"#, n, if mode == "bg" { "on" } else { "" }, if mode == "fg" { "on" } else { "" });
    for i in 1..=cp::N {
        let off = i > lim;
        h += &format!(r#"<b data-cn="{}" class="{}" style="background:var(--c{})" title="{}번 색 {}{}">{}</b>"#, i, if off { "off" } else { "" }, i, i, cols.get(i - 1).cloned().unwrap_or_default(), if off { " — 제한 밖" } else { "" }, if off { "×" } else { "" });
    }
    h += r##"<b data-cn="w" style="background:#FFFFFF" title="흰색 (직접 지정)"></b></span><span class="cbs"><button data-cx="b" title="굵게"><strong>가</strong></button><button data-ca="왼쪽" title="왼쪽 정렬">⇤</button><button data-ca="가운데" title="가운데 정렬">↔</button><button data-ca="오른쪽" title="오른쪽 정렬">⇥</button><button data-cx="clr" title="고른 셀의 꾸밈 지움">지움</button><button data-cx="x" title="닫기 (Esc)">✕</button></span>"##;
    b.set_inner_html(&h);
    cls(&b, "on", true);
    let r = b.get_bounding_client_rect();
    let w = win().inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(1200.0);
    let left = ((x0 + x1) / 2.0 - r.width() / 2.0).clamp(4.0, (w - r.width() - 4.0).max(4.0));
    // 고른 셀 아래 (칸 도구줄이 위에 떠서 겹치지 않게) — 화면 밖이면 위
    let hh = win().inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(800.0);
    let top = if y1 + 8.0 + r.height() < hh - 4.0 { y1 + 8.0 } else { (y0 - r.height() - 8.0).max(4.0) };
    // 칸 도구줄(#ftb)과 겹치면 그 위로
    let mut top = top;
    if let Some(f) = q("#ftb") { let fr = f.get_bounding_client_rect(); if fr.height() > 0.0 && top < fr.bottom() && top + r.height() > fr.top() && left < fr.right() && left + r.width() > fr.left() { top = if fr.top() - r.height() - 6.0 > 4.0 { fr.top() - r.height() - 6.0 } else { fr.bottom() + 6.0 }; } }
    css(&b, "left", &format!("{}px", left));
    css(&b, "top", &format!("{}px", top));
}
fn apply(key: &str, v: Value) {
    let Some(s) = SEL.with(|s| s.borrow().clone()) else { return };
    let cs = cells(&s);
    let done = with(|a| {
        if hub::lock_of(&a.s, &s.k, a.page_of(&s.k)) == "잠김" { toast("잠긴 칸이라 고칠 수 없습니다 — 고른 칸 → 잠금에서 「자유」나 「꾸밈만」"); return false; }
        let Some(d) = a.s.dat.get(&s.k).cloned() else { return false };
        let mut d2 = d.clone();
        // 굵게는 모두 굵으면 끔
        let v = if key == "b" { let all = cs.iter().all(|(r, c)| d["셀꾸밈"][cp::cell_key(*r, *c)]["b"].as_bool() == Some(true)); if all { Value::Null } else { json!(true) } } else { v.clone() };
        cp::set_cells(&mut d2, &cs, key, &v);
        a.snap();
        a.s.dat.insert(s.k.clone(), d2);
        if let Some(el) = blk(&s.k) { if let Some(x) = el.query_selector(":scope > .dat").ok().flatten() { x.remove_attribute("data-sig").ok(); } }
        a.commit();
        let mut val = serde_json::Map::new();
        val.insert(key.to_string(), v);
        log::push(json!({"명령": "표.셀꾸밈", "칸": s.k, "셀": cs.iter().map(|(r, c)| json!([r, c])).collect::<Vec<_>>(), "값": if key == "*" { json!(null) } else { Value::Object(val) }}));
        true
    }).unwrap_or(false);
    if done { mark(); }
}
pub fn wire() {
    hub::cap::<web_sys::PointerEvent>("pointerdown", |e| {
        let t = e.target();
        if closest(&t, "#cellBar").is_some() { return; }
        DOWN.with(|d| *d.borrow_mut() = (e.client_x() as f64, e.client_y() as f64, hit(&t)));
    });
    // 끌어서 범위
    hub::cap::<web_sys::PointerEvent>("pointerup", |e| {
        let (x, y, start) = DOWN.with(|d| d.borrow().clone());
        let t: Option<web_sys::EventTarget> = doc().element_from_point(e.client_x() as f32, e.client_y() as f32).map(|x| x.into());
        if closest(&t, "#cellBar").is_some() || closest(&e.target(), "#cellBar").is_some() { return; }
        let moved = (e.client_x() as f64 - x).abs() + (e.client_y() as f64 - y).abs() > 5.0;
        let now = hit(&t);
        match (start, now) {
            (Some(s0), Some(s1)) if s0.0 == s1.0 && s0.1 == s1.1 => {
                if moved && (s0.2, s0.3) == (s1.2, s1.3) { return; } // 칸 끌기
                let ext = e.shift_key() && SEL.with(|s| s.borrow().as_ref().map(|x| x.k == s1.0 && x.sr == s1.1).unwrap_or(false));
                SEL.with(|s| {
                    let mut s = s.borrow_mut();
                    if ext { if let Some(x) = s.as_mut() { x.b = (s1.2, s1.3); } }
                    else { *s = Some(Sel { k: s1.0.clone(), sr: s1.1, a: (s0.2, s0.3), b: (s1.2, s1.3) }); }
                });
                mark();
            }
            (None, None) if !moved => { if SEL.with(|s| s.borrow().is_some()) && closest(&e.target(), ".blk.sel").is_none() { clear(); } }
            _ => {}
        }
    });
    hub::cap::<KeyboardEvent>("keydown", |e| { if e.key() == "Escape" && SEL.with(|s| s.borrow().is_some()) { clear(); } });
    // 화면이 움직이면 도구줄 자리 다시
    let w: web_sys::EventTarget = win().into();
    listen::<web_sys::Event>(&w, "resize", None, |_| { if SEL.with(|s| s.borrow().is_some()) { mark(); } });
    hub::cap::<web_sys::Event>("scroll", |_| { if SEL.with(|s| s.borrow().is_some()) { mark(); } });
    let body = doc().body().unwrap();
    let b = create("div", ""); b.set_id("cellBar"); body.append_child(&b).ok();
    listen::<MouseEvent>(&b, "click", None, |e| {
        let t = e.target();
        if let Some(x) = closest(&t, "[data-cm]") { let m = if data(&x, "cm") == "fg" { "fg" } else { "bg" }; MODE.with(|v| *v.borrow_mut() = m); mark(); return; }
        if let Some(x) = closest(&t, "[data-cn]") {
            if has(&x, "off") { toast("이 프리셋은 색 수를 줄여 둔 곳이라 그 번호 색은 쓰지 않습니다 (통합정보 8번에서 바꿈)"); return; }
            let n = data(&x, "cn");
            let v = if n == "w" { json!("#FFFFFF") } else { json!(format!("${}", n)) };
            let m = MODE.with(|v| *v.borrow());
            apply(m, v); return;
        }
        if let Some(x) = closest(&t, "[data-ca]") { apply("al", json!(data(&x, "ca"))); return; }
        if let Some(x) = closest(&t, "[data-cx]") {
            match data(&x, "cx").as_str() { "b" => apply("b", json!(true)), "clr" => apply("*", Value::Null), _ => clear() }
        }
    });
}
/// 오른쪽 클릭 메뉴 「이 셀 색 칠하기」
pub fn pick(k: &str, sr: bool, r: usize, c: usize) {
    SEL.with(|s| *s.borrow_mut() = Some(Sel { k: k.into(), sr, a: (r, c), b: (r, c) }));
    mark();
}
