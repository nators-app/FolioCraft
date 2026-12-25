//! v2.6.21 바꾸기 전 미리 보기 — 색 · 선 · 정렬 위에 마우스를 올리면 칸에 잠깐 보이고 떠나면 그대로
//! 문서 상태는 바꾸지 않음: 그리는 순간에만 바꿔 칸 하나를 그리고 바로 되돌려 놓음 (되돌리기 · 저장 · 기록에 남지 않음)
use super::*;
thread_local! { static AT: std::cell::Cell<(i32, i32)> = const { std::cell::Cell::new((-1, -1)) }; static ON: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) }; }

fn what(e: &Element) -> Option<(&'static str, String)> {
    for (s, a) in [("#kanProp [data-swbg]:not(.off)", "data-swbg"), ("#kanProp [data-dkb]", "data-dkb"), ("#kanProp [data-ta]", "data-ta"), ("#kanProp [data-dkva]", "data-dkva")] {
        if let Some(x) = e.closest(s).ok().flatten() { return x.get_attribute(a).map(|v| (a, v)); }
    }
    let x = e.closest("#ltPop [data-lc]").ok().flatten()?;
    let v = data(&x, "lc");
    match q("#ltPop").map(|p| data(&p, "for")).as_deref() { Some("bg") => Some(("data-swbg", v)), Some("fg") => Some(("fg", v)), _ => None }
}
fn put(a: &mut App, k: &str, w: &str, v: &str) {
    match w {
        "data-swbg" => kan::bg_in(a, k, v),
        "data-dkb" => dock::border(a, k, v),
        "data-ta" => kan::sty_set(a, k, "ta", if v == "왼쪽" { Value::Null } else { json!(v) }),
        "data-dkva" => kan::sty_set(a, k, "va", if v == "위" { Value::Null } else { json!(v) }),
        _ => kan::sty_set(a, k, "fg", if v.is_empty() { Value::Null } else { json!(v) }),
    }
}
pub fn off() {
    let ks = ON.with(|o| std::mem::take(&mut *o.borrow_mut()));
    if ks.is_empty() { return; }
    with(|a| for k in &ks { if let Some(e) = blk(k) { cls(&e, "dkpeek", false); kan::apply_sty(a, k, &e); } });
}
fn show(w: &str, v: &str) {
    let ks = with(|a| {
        let ks: Vec<String> = multi::targets(a).into_iter().filter(|k| !matches!(hub::lock_of(&a.s, k, a.page_of(k)), "잠김" | "글만")).collect();
        for k in &ks {
            let old = a.s.sty.get(k).cloned();
            put(a, k, w, v);
            if let Some(e) = blk(k) { kan::apply_sty(a, k, &e); cls(&e, "dkpeek", true); }
            match old { Some(o) => { a.s.sty.insert(k.clone(), o); } None => { a.s.sty.remove(k); } }
        }
        ks
    }).unwrap_or_default();
    ON.with(|o| *o.borrow_mut() = ks);
}
pub fn wire() {
    hub::cap::<PointerEvent>("pointerover", |e| {
        if e.buttons() != 0 || e.pointer_type() == "touch" { return; }
        // 누른 뒤 패널이 다시 그려져 생긴 「올림」은 마우스가 움직인 것이 아니므로 건너뜀
        let at = (e.client_x(), e.client_y());
        if AT.with(|a| a.replace(at)) == at { return; }
        let w = e.target().and_then(|t| t.dyn_into::<Element>().ok()).and_then(|t| what(&t));
        off();
        if let Some((w, v)) = w { show(w, &v); }
    });
    hub::cap::<PointerEvent>("pointerdown", |_| off());
    hub::cap::<PointerEvent>("pointermove", |e| AT.with(|a| a.set((e.client_x(), e.client_y()))));
    hub::cap::<KeyboardEvent>("keydown", |_| off());
    let r = doc().document_element();
    if let Some(r) = r { listen::<PointerEvent>(&r, "pointerleave", None, |_| off()); }
}
