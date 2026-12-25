//! v2.6.16 칸 안 그림 돌리기 (작가 12-24: 「PAS 이미지칸 내에서 회전 하는 기능을 추가해줄수 있어? 이미지 방향이 잘못들어간게 있어서」)
//! - 그림 칸: 보이는 범위(View)에 r = 시계 방향 90° 횟수. 배치표로 굳힐 때는 「돌리기」 · 「자르기」로 (pas_core::util::turn_spec)
//! - 복합 칸 그림 조각: 조각 설정 my.rot = 0 · 90 · 180 · 270 (시계 방향)
//! 단추 · 오른쪽 메뉴 · 명령이 모두 `turn` 하나를 씀. 화면 글은 words.rs
use super::*;
use super::words as w;

/// 지금 돌림 (그 그림을 보고 있을 때만)
pub fn of(a: &App, k: &str, src: &str) -> i64 { a.s.view.get(k).filter(|v| v.src == src).map(|v| v.r.rem_euclid(4)).unwrap_or(0) }
pub fn css_turn(im: &Element, r: i64) {
    let r = r.rem_euclid(4);
    if r == 0 { let _ = he(im).style().remove_property("transform"); im.remove_attribute("data-r").ok(); }
    else { css(im, "transform", &format!("rotate({}deg)", r * 90)); im.set_attribute("data-r", &r.to_string()).ok(); }
}
/// 옆으로 누운 그림인지 (90° · 270°)
pub fn odd(im: &Element) -> bool { data(im, "r").parse::<i64>().map(|r| r % 2 != 0).unwrap_or(false) }
/// 보이는 범위를 처음대로 — 돌림만 r로
pub fn fresh(a: &mut App, k: &str, r: i64) {
    a.s.view.remove(k);
    if r == 0 { return; }
    if let Some(src) = a.img_of(k) { a.s.view.insert(k.into(), View { src, z: 1.0, ox: 0.5, oy: 0.5, r }); }
}
/// 칸 하나의 그림을 시계 방향으로 by번 더 돌림 — 보던 곳이 그대로 가운데에 남음
fn turn_view(a: &mut App, k: &str, by: i64) -> bool {
    let Some(src) = a.img_of(k) else { return false };
    let mut v = a.get_view(k, &src);
    for _ in 0..by.rem_euclid(4) { (v.ox, v.oy) = (1.0 - v.oy, v.ox); }
    v.r = (v.r + by).rem_euclid(4);
    a.s.view.insert(k.into(), v.clone());
    let (bw, bh, ar, w0) = a.base(k, &src);
    let hold = |b: f64, i: f64, o: f64| if i > b + 0.05 { o.clamp(b / 2.0 / i, 1.0 - b / 2.0 / i) } else { 0.5 };
    v.ox = hold(bw, w0 * v.z, v.ox); v.oy = hold(bh, w0 * v.z / ar, v.oy);
    a.s.view.insert(k.into(), v);
    true
}
/// 고른 칸(들)의 그림 돌리기
pub fn turn(by: i64) {
    with(|a| {
        let ks = multi::targets(a);
        if ks.is_empty() { toast(w::PICK_FIRST); return; }
        a.snap();
        let (mut n, mut locked, mut many) = (0, None, false);
        for k in &ks {
            let lv = hub::lock_of(&a.s, k, a.page_of(k));
            if a.s.dat.get(k).map(|d| d["종류"] == "복합").unwrap_or(false) {
                let sel = part::cur_sel(k);
                let d = &a.s.dat[k];
                let pics: Vec<usize> = part::targets(d, &sel).into_iter().filter(|&j| d["칸"][j]["src"].is_string()).collect();
                if pics.is_empty() { continue; }
                if sel == "all" && pics.len() > 1 { many = true; continue; }
                if lv != "자유" && lv != "꾸밈만" { locked = Some(lv); continue; }
                for j in pics {
                    let r = part::eff(&a.s.dat[k]["칸"][j])["rot"].as_i64().unwrap_or(0);
                    if let Some(d) = a.s.dat.get_mut(k) { let _ = pas_core::preset::part_set(d, &[j], &json!({"rot": (r + by * 90).rem_euclid(360)})); }
                    n += 1;
                }
                continue;
            }
            if a.img_of(k).is_none() { continue; }
            if lv != "자유" { locked = Some(lv); continue; }
            if turn_view(a, k, by) { n += 1; }
        }
        if n == 0 {
            a.undo.pop();
            toast(match locked { Some(l) => w::lock_move_toast(l), None if many => w::TURN_PICK_PART, None => w::TURN_NONE });
            return;
        }
        a.render_all(); a.save(); kan::draw_prop(a); edit::update_ftb(a);
        toast(&w::turn_toast(n, by));
    });
}
/// 패널 단추 줄 (r = 지금 돌림)
pub fn btns(r: i64) -> String {
    let b = |by: i64, ic: &str, tip: &str| format!(r#"<button class="sdbtn" data-turn="{}" title="{}">{}</button>"#, by, tip, look::svg(ic));
    format!(r#"<div class="pmrow turnr"><span>{}</span>{}{}{}<em>{}°</em></div>"#, w::TURN, b(-1, "rotl", w::TURN_L), b(1, "rotr", w::TURN_R), b(2, "rot180", w::TURN_180), r.rem_euclid(4) * 90)
}
