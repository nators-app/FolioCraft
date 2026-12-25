//! v2.6.20 글 고치기 고침 모음 (검수 03)
//! - 서식 든 글(편집.rt 조각) 칸도 칸 값(크기 · 색 · 글꼴 · 굵기 …)을 바꾸면 함께 바뀜
use super::*;

/// 조각마다 적힌 값을 고침 (조각이 없는 칸은 그대로)
fn runs(a: &mut App, k: &str, f: impl Fn(&mut Map<String, Value>)) {
    if let Some(rs) = a.s.rt.get_mut(k).and_then(|r| r.as_array_mut()) { for r in rs { if let Some(o) = r.as_object_mut() { f(o); } } }
}
/// 칸 글자 크기를 v pt로 — 크기를 따로 정한 조각은 같은 비율로 (제목 · 부제 비율 유지).
/// 되돌리기 · 다시 그리기는 부른 쪽이 (kan::prop_change 안에서 부름)
pub(crate) fn set_fs(a: &mut App, k: &str, v: f64) {
    let base = style::effective(a, k)["fs"].as_f64()
        .or_else(|| blk(k).and_then(|e| e.query_selector(":scope > .tx").ok().flatten()).and_then(|t| data(&t, "fs0").trim_end_matches("pt").parse().ok()))
        .filter(|b| *b > 0.0).unwrap_or(7.5);
    let r = v / base;
    runs(a, k, |o| if let Some(p) = o.get("pt").and_then(|p| p.as_f64()) { o.insert("pt".into(), json!((p * r * 10.0).round() / 10.0)); });
    kan::sty_set(a, k, "fs", json!(v));
}
/// 칸 꾸밈 열쇠 하나(fs · fg · ff · fw · fi · fu · ls · lh, 그 밖은 그대로)를 바꾸면서 조각의 같은 값을 치움.
/// v = Null이면 처음대로. 되돌리기 · 다시 그리기는 부른 쪽이
pub(crate) fn set_look(a: &mut App, k: &str, key: &str, v: Value) {
    if key == "fs" { if let Some(n) = v.as_f64() { set_fs(a, k, n); return; } }
    let drop: &[&str] = match key { "fg" => &["c"], "ff" => &["f"], "fw" => &["b", "w"], "fi" => &["i"], "fu" => &["u"], "ls" => &["ls"], "lh" => &["lh"], _ => &[] };
    if !drop.is_empty() { runs(a, k, |o| for d in drop { o.shift_remove(*d); }); }
    kan::sty_set(a, k, key, v);
}

// ───────────────────────── 글 고치는 중 (03-02 · 03 · 06 · 07 · 09-01 · 11-01) ─────────────────────────
thread_local! {
    /// 고치기를 시작한 글 상자와 그때의 모양 (안 바꾸고 나가면 아무것도 적지 않으려고)
    static BEFORE: RefCell<Option<(Element, String)>> = const { RefCell::new(None) };
}
/// 지금 글을 고치고 있는 글 상자
fn editing() -> Option<HtmlElement> {
    doc().active_element().and_then(|e| e.dyn_into::<HtmlElement>().ok()).filter(|e| e.get_attribute("contenteditable").as_deref() == Some("true"))
}
/// 고치던 글을 확정함 (focusout이 저장)
pub(crate) fn finish() { if let Some(e) = editing() { let _ = e.blur(); } }
/// 고치기 시작한 뒤로 글 · 모양이 그대로인가 (한 번만 물음)
pub(crate) fn unchanged(t: &Element) -> bool {
    BEFORE.with(|b| b.borrow_mut().take()).map(|(e, h)| e == *t && t.inner_html() == h).unwrap_or(false)
}
/// 글 상자 밖이지만 글 고치기를 이어 가야 하는 곳 (글 도구줄 · 인적사항 넣기 · 글꼴 창)
const KEEP: &str = "#rtb, #pinsBar, #bdlg";

pub fn wire() {
    // 고치기 시작 — 인적사항이 {키}로 바뀐 뒤의 모양을 기억해야 해서 window의 거품 단계(문서 듣기 뒤)
    let w: web_sys::EventTarget = win().into();
    listen::<web_sys::FocusEvent>(&w, "focusin", None, |_| {
        if let Some(t) = editing() { let t: Element = t.into(); let h = t.inner_html(); BEFORE.with(|b| *b.borrow_mut() = Some((t, h))); }
    });
    // 03-02: 칸 끌기가 누르기를 막아 글 상자에서 포커스가 안 빠지던 것 — 밖을 누르면 먼저 확정
    hub::cap::<PointerEvent>("pointerdown", |e| {
        let Some(ed) = editing() else { return };
        let Some(n) = e.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok()) else { return };
        if ed.contains(Some(&n)) { return; }
        let t = e.target();
        if closest(&t, KEEP).is_some() || closest(&t, "html") .is_none() { return; }
        let _ = ed.blur();
    });
    // 03-07 · 09-01: 글 · 입력 칸을 고치는 중의 Ctrl+S = 먼저 확정하고 저장
    hub::cap::<KeyboardEvent>("keydown", |e| {
        if !(e.ctrl_key() || e.meta_key()) || e.alt_key() || e.shift_key() || e.code() != "KeyS" { return; }
        let Some(t) = e.target().and_then(|t| t.dyn_into::<HtmlElement>().ok()) else { return };
        if t.id() == "clIn" || !(t.is_content_editable() || matches!(t.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT")) { return; }
        e.prevent_default(); e.stop_propagation();
        if e.repeat() { return; }
        let _ = t.blur(); // focusout · change가 값을 넣은 뒤
        save::quick_save(); // (저장은 그다음 차례에 돎)
    });
    // 03-03: 새로고침 · 창 닫기 전에 치던 글을 확정 — 안 내보낸 것 묻기(거품 단계)보다 먼저 잡는 단계
    hub::cap::<web_sys::Event>("beforeunload", |_| finish());
}

/// 03-08: 두 번 누르면 전체 선택이 아니라 누른 자리에 커서 (빈 글 · 이름표 칸은 예전처럼 전체)
pub(crate) fn caret(t: &Element, x: f64, y: f64) {
    let Ok(Some(sel)) = win().get_selection() else { return };
    if has(t, "lt") || t.text_content().unwrap_or_default().trim().is_empty() { let _ = sel.select_all_children(t); return; }
    let hit = Reflect::get(&doc(), &"caretRangeFromPoint".into()).ok().and_then(|f| f.dyn_into::<Function>().ok())
        .and_then(|f| f.call2(&doc(), &x.into(), &y.into()).ok()).and_then(|r| r.dyn_into::<web_sys::Range>().ok());
    if let Some(r) = hit {
        if let (Ok(n), Ok(o)) = (r.start_container(), r.start_offset()) {
            if t.contains(Some(&n)) { let _ = sel.collapse_with_offset(Some(&n), o); return; }
        }
    }
    let _ = sel.select_all_children(t);
    let _ = sel.collapse_to_end();
}
/// 03-10: 표 셀을 고치는 중 여러 셀(탭 · 엑셀 표)을 붙이면 그 셀부터 나눠 채움. 다룬 것이면 true
pub(crate) fn paste_cells(ed: &Element, html: &str, text: &str) -> bool {
    let (Ok(r), Ok(c)) = (data(ed, "r").parse::<usize>(), data(ed, "c").parse::<usize>()) else { return false };
    if ed.closest(".blk .dat").ok().flatten().is_none() { return false; }
    let Some(k) = ed.closest(".blk[data-k]").ok().flatten().map(|b| data(&b, "k")) else { return false };
    let ok = with(|a| a.s.dat.get(&k).map(|d| { let kd = sv(&d["종류"]); d["표"].is_array() && (kd == "표" || tbl::is_flat(&kd)) }).unwrap_or(false)).unwrap_or(false);
    if !ok { return false; }
    let Some(b) = xlp::built(html, text) else { return false };
    if b.grid.len() * b.grid.first().map(|r| r.len()).unwrap_or(0) < 2 { return false; }
    finish(); // 고치던 셀을 먼저 저장 (focusout)
    spawn_local(async move {
        with(|a| {
            if hub::lock_of(&a.s, &k, a.page_of(&k)) != "자유" { toast("잠긴 칸이라 표를 붙일 수 없습니다 — 고른 칸 → 잠금에서 「자유」로"); return; }
            let Some(mut d) = a.s.dat.get(&k).cloned() else { return };
            a.snap();
            pas_core::xl::put(&mut d, &b, (r, c), false);
            if d.get("파일").is_some() { d["손봄"] = json!(true); }
            a.s.dat.insert(k.clone(), d);
            if let Some(x) = blk(&k).and_then(|e| e.query_selector(":scope > .dat").ok().flatten()) { let _ = x.remove_attribute("data-sig"); }
            a.render_all(); a.save();
            log::push(json!({"명령": "표.붙여넣기", "칸": k, "표": b.grid, "합침": b.merges, "셀꾸밈": b.looks, "자리": [r, c]}));
            toast(&format!("{}줄 × {}열을 고치던 셀부터 채웠습니다", b.grid.len(), b.grid.first().map(|r| r.len()).unwrap_or(0)));
        });
    });
    true
}
/// 03-13: 한글을 짜는 중의 Enter · Tab은 글자가 다 들어온 뒤 한 번만 옮김. true면 이번 누름은 넘김 (cline.rs와 같은 방식)
pub(crate) fn ime_wait(e: &KeyboardEvent, t: &Element) -> bool {
    thread_local! { static WAIT: std::cell::Cell<(bool, f64)> = const { std::cell::Cell::new((false, -1000.0)) }; }
    let code = e.code();
    let key = match code.as_str() { "Enter" | "NumpadEnter" => Some("Enter"), "Tab" => Some("Tab"), _ => None };
    let now = || win().performance().map(|p| p.now()).unwrap_or(0.0);
    if !(e.is_composing() || e.key_code() == 229) {
        if key.is_none() || !e.is_trusted() { return false; }
        let (waiting, fired) = WAIT.with(|w| w.replace((false, -1000.0)));
        if !waiting && now() - fired < 150.0 { e.prevent_default(); return true; } // 방금 대신 옮김
        return false;
    }
    let Some(key) = key else { return true };
    if key == "Tab" { e.prevent_default(); }
    WAIT.with(|w| w.set((true, -1000.0)));
    let (t, shift) = (t.clone(), e.shift_key());
    let f = Closure::once_into_js(move || {
        if !WAIT.with(|w| w.get().0) { return; } // 조합이 끝난 뒤 진짜 Enter가 이미 옴
        WAIT.with(|w| w.set((false, now())));
        let o = web_sys::KeyboardEventInit::new();
        o.set_key(key); o.set_code(key); o.set_shift_key(shift); o.set_bubbles(true); o.set_cancelable(true);
        if let Ok(ev) = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &o) { let _ = t.dispatch_event(&ev); }
    });
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(f.unchecked_ref(), 40);
    true
}
