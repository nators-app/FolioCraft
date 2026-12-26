//! 오른쪽 클릭 메뉴 — 작가 12-25: 「머리말 · 본문 · 꼬리말 영역을 나눠서 …(빨강 · 주황 · 초록 · 파랑)」
//! - 누른 자리의 영역을 알아내 그 영역의 메뉴를 폄. 줄 · 이름 · 색은 v9/PAS_메뉴표.txt의 [오른쪽 클릭], 펴고 닫는 것은 menu.rs
//! - 메뉴가 열린 동안 그 영역의 테두리를 같은 색으로 보임. 칸이 머리말 · 꼬리말 자리에 걸치면 칸이 먼저
use super::*;
use pas_core::menutab::{self as mt, Item};

#[derive(Clone)]
pub struct Cx { p: usize, x: f64, y: f64, zone: &'static str, cell: Option<tbl::Hit>, stack: Vec<(String, String, bool)> }
thread_local! { static NOW: RefCell<Option<Cx>> = const { RefCell::new(None) }; static PAGE: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) }; }
pub fn now() -> Option<Cx> { NOW.with(|n| n.borrow().clone()) }
/// 오른쪽 클릭 메뉴가 다루는 페이지 (메뉴가 열려 있거나 고른 일을 하는 동안)
pub fn page() -> Option<usize> { PAGE.with(|p| p.get()) }

// ───────────────────────── 영역 ─────────────────────────
/// 종이 자리(mm)가 어느 영역인지. head · foot = 그 띠 (왼, 위, 오른, 아래)
fn band(x: f64, y: f64, head: Option<[f64; 4]>, foot: Option<[f64; 4]>) -> &'static str {
    let inside = |r: Option<[f64; 4]>| r.map(|r| x >= r[0] && x <= r[2] && y >= r[1] && y <= r[3]).unwrap_or(false);
    if inside(head) { "머리" } else if inside(foot) { "꼬리" } else { "여백" }
}
fn rect_mm(e: &Element, sh: &Element, s: f64) -> [f64; 4] {
    let (r, b) = (e.get_bounding_client_rect(), sh.get_bounding_client_rect());
    [(r.left() - b.left()) * s, (r.top() - b.top()) * s, (r.right() - b.left()) * s, (r.bottom() - b.top()) * s]
}
/// 그 페이지의 머리말 띠 · 꼬리말 띠
fn bands(a: &App, sh: &Element, p: usize) -> (Option<[f64; 4]>, Option<[f64; 4]>) {
    let (pe, s) = (a.pan_eff(), a.mm_per_px(sh));
    let (w, h) = { let r = sh.get_bounding_client_rect(); (r.width() * s, r.height() * s) };
    let (l, r) = (fv(&pe["ml"]), w - fv(&pe["mr"]));
    let head = sh.query_selector(".hdA").ok().flatten().map(|e| if e.get_bounding_client_rect().height() > 0.0 { rect_mm(&e, sh, s) } else {
        // 숨긴 머리말: 원래 있던 자리
        let t = fv(&pe["hdrTop"]);
        [l, t, r, t + a.s.hd.get(&p.to_string()).and_then(|v| v["높이"].as_f64()).unwrap_or(fv(&pe["머리높이"]))]
    });
    let mut foot = [l, h - fv(&pe["mb"]).max(4.0), r, h];
    for f in qa_in(sh, ":scope > .ft14, :scope > .foot") { let q = rect_mm(&f, sh, s); if q[3] > q[1] && q[1] > h / 2.0 { foot = [foot[0].min(q[0]), foot[1].min(q[1]), foot[2].max(q[2]), h]; } }
    (head, Some(foot))
}
/// 영역 테두리 (메뉴가 닫히면 사라짐)
fn outline(sh: &Element, r: [f64; 4], z: &mt::Zone) {
    unline();
    let d = create("div", "cxz");
    d.set_attribute("style", &format!("--zl:{};--zd:{};left:{:.2}mm;top:{:.2}mm;width:{:.2}mm;height:{:.2}mm", z.color, z.dark, r[0], r[1], (r[2] - r[0]).max(0.5), (r[3] - r[1]).max(0.5))).ok();
    sh.append_child(&d).ok();
}
fn unline() { for e in by_class("cxz") { e.remove(); } }
/// 메뉴가 닫힐 때 menu.rs가 부름
pub fn gone() { unline(); NOW.with(|n| *n.borrow_mut() = None); PAGE.with(|p| p.set(None)); }

fn label_of(a: &App, k: &str) -> String {
    let l = a.s.lab.get(k).cloned().unwrap_or_else(|| if is_orig(k) { sv(&a.ob(k)["label"]) } else { a.s.add.get(k).map(|x| x.label.clone()).unwrap_or_default() });
    if l.is_empty() { kn(&a.kind_of(k)).to_string() } else { l }
}
/// 누른 자리에 겹친 칸들 (위 → 아래)
fn under(a: &App, p: usize, x: f64, y: f64) -> Vec<(String, f64)> {
    a.stack(p).iter().rev().filter_map(|k| { let r = blk(k)?.get_bounding_client_rect(); (x >= r.left() && x <= r.right() && y >= r.top() && y <= r.bottom()).then(|| (k.clone(), r.width() * r.height())) }).collect()
}

// ───────────────────────── 줄 ─────────────────────────
/// 저절로 채우는 자리의 줄들: (할 일, 이름, 지금 것인지)
pub fn rows(slot: &str) -> Vec<(String, String, bool)> {
    if slot == "자동저장" { return autolist::rows(); }
    if let Some(v) = lyr::rows(slot) { return v; } // 레이어 창의 메뉴
    let Some(c) = now() else { return vec![] };
    let cell = |line: bool| c.cell.iter().flat_map(|h| h.ops.iter()).filter(|o| o.2 == line).map(|o| (format!("tb:{}", o.0), o.1.to_string(), false)).collect();
    match slot {
        "셀" => cell(false), "줄열" => cell(true),
        "겹친 칸" => c.stack.iter().map(|s| (format!("pick:{}", s.0), s.1.clone(), s.2)).collect(),
        _ => vec![],
    }
}
/// 누른 것에 맞지 않는 묶음 (그림이 아닌데 「그림」 …)과 빈 자리를 뺌
fn fill(v: &[Item]) -> Vec<Item> {
    let mut o = vec![];
    for i in v {
        match i {
            Item::Slot(n) => if !rows(n).is_empty() { o.push(i.clone()) },
            Item::Sub(n, x) => {
                let x = fill(x);
                let ids: Vec<&str> = x.iter().filter_map(|i| if let Item::Act(id) = i { Some(*id) } else { None }).collect();
                if x.iter().any(|i| matches!(i, Item::Slot(_))) || ids.iter().any(|id| acts::fits(id)) { o.push(Item::Sub(n, x)); }
            }
            _ => o.push(i.clone()),
        }
    }
    o
}

// ───────────────────────── 펴기 · 하기 ─────────────────────────
fn open(e: &MouseEvent) {
    let t = e.target();
    if closest(&t, "[contenteditable=\"true\"], input, textarea").is_some() { return; }
    let Some(sh) = closest(&t, ".sheet[data-p]") else { return };
    let (x, y) = (e.client_x() as f64, e.client_y() as f64);
    if with(|a| a.placing.is_some()).unwrap_or(false) { e.prevent_default(); edit::stop_placing(); toast("붙여넣기를 그만뒀습니다"); return; }
    e.prevent_default();
    menu::close();
    let p: usize = data(&sh, "p").parse().unwrap_or(0);
    let cell = tbl::hit(&t);
    let on = closest(&t, ".blk[data-k]:not(.gone)");
    let line = on.as_ref().map(|b| has(b, "hdline")).unwrap_or(false);
    let whole = { let r = sh.get_bounding_client_rect(); r.width() * r.height() };
    let Some((zone, k, r)) = with(|a| {
        let s = a.mm_per_px(&sh);
        let b = sh.get_bounding_client_rect();
        let (mx, my) = ((x - b.left()) * s, (y - b.top()) * s);
        let (head, foot) = bands(a, &sh, p);
        let mut k = on.as_ref().map(|b| data(b, "k"));
        // 머리말 · 꼬리말 글이 위에 덮여 있어도 그 밑에 칸이 있으면 칸이 먼저 (페이지를 거의 덮는 바탕 칸은 빼고)
        if k.is_none() && !hed::on() && !foot::on() { k = under(a, p, x, y).into_iter().find(|u| u.1 < whole * 0.6 && blk(&u.0).map(|b| !has(&b, "gone") && !has(&b, "hdline")).unwrap_or(false)).map(|u| u.0); }
        let zone = if line { "머리" } else if k.is_some() { "칸" } else if closest(&t, ".hdA").is_some() { "머리" } else if closest(&t, ".ft14, .foot").is_some() { "꼬리" } else { band(mx, my, head, foot) };
        let r = match zone {
            "머리" => head, "꼬리" => foot,
            "칸" => k.as_ref().and_then(|k| blk(k)).map(|b| rect_mm(&b, &sh, s)),
            _ => { let pe = a.pan_eff(); Some([fv(&pe["ml"]), body_top(&pe, head), b.width() * s - fv(&pe["mr"]), b.height() * s - fv(&pe["mb"])]) }
        }.unwrap_or([0.0, 0.0, b.width() * s, b.height() * s]);
        (zone, k, r)
    }) else { return };
    // 보기 방식에서는 칸 방식으로 바꾸고, 누른 것을 고름. 칸이 아닌 곳이면 고른 것을 풂
    with(|a| if a.mode == Mode::View { a.set_mode(Mode::Blk); });
    match &k {
        Some(k) => { with(|a| if multi::targets(a).len() < 2 || !multi::targets(a).contains(k) { if a.mode == Mode::Blk { grp::pick(a, k) } else { a.select(k) } }); }
        None => { with(|a| a.set_cur(p)); if with(|a| a.sel.is_some() || !multi::targets(a).is_empty()).unwrap_or(false) { multi::none(); } }
    }
    let stack = with(|a| under(a, p, x, y).into_iter().map(|(u, _)| { let (l, me) = (label_of(a, &u), Some(&u) == k.as_ref()); (u, l, me) }).collect::<Vec<_>>()).filter(|v| v.len() > 1).unwrap_or_default();
    let tab = acts::table();
    let Some(z) = tab.zone(zone) else { return };
    let small = match (&k, zone) { (Some(k), "칸") => with(|a| { let n = multi::targets(a).len(); if n > 1 { format!("칸 {}개", n) } else { kn(&a.kind_of(k)).to_string() } }).unwrap_or_default(), _ => String::new() };
    NOW.with(|n| *n.borrow_mut() = Some(Cx { p, x, y, zone, cell, stack }));
    PAGE.with(|n| n.set(Some(p)));
    outline(&sh, r, z);
    menu::open_at(x, y, &mt::tidy(fill(&z.items), &acts::missing()), z.name, &small, z.color, z.dark);
}
/// 본문 자리의 위 끝: 머리말이 있으면 그 아래, 없으면 칸 영역 위
fn body_top(pe: &Value, head: Option<[f64; 4]>) -> f64 { head.map(|h| h[3]).unwrap_or(fv(&pe["hdrTop"])) }

/// 메뉴표의 동작을 오른쪽 클릭 메뉴에서 고름 — 누른 자리 · 누른 페이지를 쓰는 것만 여기서, 나머지는 메뉴바와 같은 길
pub fn run(c: &Cx, id: &str) {
    if let Some(op) = id.strip_prefix("pg.").filter(|o| ["new", "dup", "up", "down", "del"].contains(o)) { acts::note(acts::table().act(id).map(|a| a.id).unwrap_or("")); pg::page_op(c.p, op); return; }
    if id == "edit.paste" { edit::paste_menu(Some((c.x, c.y))); return; }
    PAGE.with(|p| p.set(Some(c.p)));
    acts::run(id);
    PAGE.with(|p| p.set(None));
}
/// 저절로 채운 줄을 고름
pub fn pick(c: &Cx, key: &str) {
    if let Some(op) = key.strip_prefix("tb:") { if let Some(h) = &c.cell { tbl::do_op(op, &h.k, h.r, h.c); } }
    else if key.starts_with("pick:") { edit::act(key); }
}
pub fn wire() { listen::<MouseEvent>(&doc().into(), "contextmenu", None, |e| open(&e)); }
/// 시험용: 지금 열린 오른쪽 클릭 메뉴의 영역
#[wasm_bindgen]
pub fn debug_zone() -> String { now().map(|c| c.zone.to_string()).unwrap_or_default() }

#[cfg(test)]
mod t {
    #[test] fn zones() {
        let (h, f) = (Some([20.0, 10.0, 400.0, 30.0]), Some([20.0, 280.0, 400.0, 297.0]));
        assert_eq!(super::band(100.0, 20.0, h, f), "머리");
        assert_eq!(super::band(100.0, 290.0, h, f), "꼬리");
        assert_eq!(super::band(5.0, 5.0, h, f), "여백");
        assert_eq!(super::band(100.0, 20.0, None, f), "여백"); // 머리말이 없는 페이지
    }
}
