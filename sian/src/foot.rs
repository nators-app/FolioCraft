//! 꼬리말 편집 — 작가 12-25: 「꼬리말 편집(파랑)」. 머리말 편집(hed.rs)과 같은 방식: 다른 것은 흐리게, Esc로 나옴
//! - 꼬리말 글 · 크기 · 색 · 자리는 모든 페이지의 값(페이지 설정 「바닥글」), 숨기기와 왼쪽 시작은 페이지마다(머리.바닥)
//! - 꼬리말 글이 없는 문서는 페이지 번호만 있음 → 번호 설정(「쪽번호」)을 여기서 고치거나 꼬리말 글을 넣음. 문서 형식은 그대로
use super::*;
use pas_core::layout::PNO_SHAPES;
use words::{FT_ADD, FT_BACK, FT_HELLO, FT_NEW, FT_OFF};

thread_local! { static ED: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) }; }
pub fn on() -> bool { ED.with(|e| e.get().is_some()) }
fn r2(v: f64) -> f64 { (v * 100.0).round() / 100.0 }

// ───── 값 ─────
/// 꼬리말 글이 있는 문서인지 (없으면 페이지 번호만)
pub fn has_text(a: &App) -> bool { a.pan_eff()["바닥글"].is_object() }
fn page_val(a: &App, p: usize) -> Value { a.s.hd.get(&p.to_string()).map(|h| h["바닥"].clone()).unwrap_or(Value::Null) }
pub fn hidden(a: &App, p: usize) -> bool { page_val(a, p)["숨김"] == true }
fn pages() -> Vec<usize> { qa(".sheet[data-p]").iter().filter_map(|s| data(s, "p").parse().ok()).collect() }
pub fn all_hidden(a: &App) -> bool { let v = pages(); !v.is_empty() && v.iter().all(|p| hidden(a, *p)) }
/// 페이지들의 꼬리말 값 하나 (null = 지움) — 되돌리기 한 번. 잠긴 페이지는 그대로
fn set_pages(a: &mut App, ps: &[usize], f: &str, v: Value) {
    let open: Vec<usize> = ps.iter().copied().filter(|p| !hed::locked(a, *p)).collect();
    if open.is_empty() { toast("잠긴 페이지라 꼬리말을 바꾸지 않았습니다"); return; }
    a.snap();
    for p in &open {
        let key = p.to_string();
        let mut h = a.s.hd.get(&key).and_then(|x| x.as_object()).cloned().unwrap_or_default();
        let mut b = h.get("바닥").and_then(|x| x.as_object()).cloned().unwrap_or_default();
        if v.is_null() { b.remove(f); } else { b.insert(f.into(), v.clone()); }
        if b.is_empty() { h.remove("바닥"); } else { h.insert("바닥".into(), Value::Object(b)); }
        if h.is_empty() { a.s.hd.remove(&key); } else { a.s.hd.insert(key, Value::Object(h)); }
    }
    a.commit(); kan::draw_prop(a);
    if open.len() < ps.len() { toast(&format!("잠긴 {}개 페이지는 그대로 두었습니다", ps.len() - open.len())); }
}
pub fn hide(p: usize) { with(|a| { let v = if hidden(a, p) { Value::Null } else { json!(true) }; set_pages(a, &[p], "숨김", v); }); }
pub fn hide_all() { with(|a| { let v = if all_hidden(a) { Value::Null } else { json!(true) }; set_pages(a, &pages(), "숨김", v); }); }
/// 모든 페이지의 꼬리말 값 하나
fn set_doc(f: &str, v: Value) {
    with(|a| {
        let mut b = a.pan_eff()["바닥글"].as_object().cloned().unwrap_or_default();
        if v.is_null() { b.remove(f); } else { b.insert(f.into(), v); }
        rule::set(a, "바닥글", Value::Object(b)); kan::draw_prop(a);
    });
}

// ───── 들어가기 · 나오기 ─────
pub fn enter(p: usize) {
    if sheet_of(p).is_none() { return; }
    let fresh = !on();
    hed::stop(); shp::stop(); multi::clear(); hd::unselect_quiet();
    ED.with(|e| e.set(Some(p)));
    with(|a| {
        if a.mode == Mode::View { a.set_mode(Mode::Blk); }
        a.sel = None;
        for x in qa(".blk.sel") { cls(&x, "sel", false); }
        if a.cur != p { a.set_cur(p); }
        after(a); kan::draw_prop(a); edit::side_tab("sel"); edit::update_ftb(a);
    });
    if fresh { toast(FT_HELLO); }
}
pub fn stop() {
    if !on() { return; }
    if let Some(e) = acts::writing().filter(|e| has(e, "ftin")) { let _ = he(&e).blur(); }
    ED.with(|e| e.set(None));
    if let Some(b) = doc().body() { cls(&b, "ftedit", false); }
    for e in by_class("ftmark") { e.remove(); }
    with(|a| kan::draw_prop(a));
}
/// 다 그린 뒤: 편집 중 표시
pub fn after(a: &App) {
    for e in by_class("ftmark") { e.remove(); }
    let Some(p) = ED.with(|e| e.get()) else { return };
    let show = a.mode != Mode::View;
    if let Some(b) = doc().body() { cls(&b, "ftedit", show); }
    if !show { return; }
    if let Some(sh) = sheet_of(p) {
        let m = create("div", "hdmark ftmark");
        m.set_text_content(Some(if hidden(a, p) { "꼬리말 편집 중 · 이 페이지는 숨김" } else { "꼬리말 편집 중" }));
        sh.append_child(&m).ok();
    }
}
/// 그 페이지의 꼬리말 글을 바로 고치게 함
fn write(p: usize) {
    let Some(s) = sheet_of(p).and_then(|s| s.query_selector(":scope > .ft14 > span").ok().flatten()) else { return };
    // 자리표({키})가 보이게 적힌 그대로의 글로
    if let Some(t) = with(|a| sv(&a.pan_eff()["바닥글"]["글"])) { s.set_text_content(Some(&t)); }
    cls(&s, "ftin", true);
    s.set_attribute("contenteditable", "true").ok();
    let o = web_sys::FocusOptions::new(); o.set_prevent_scroll(true);
    let _ = he(&s).focus_with_options(&o);
    if let Ok(Some(g)) = win().get_selection() { let _ = g.select_all_children(&s); }
}

// ───── 오른쪽 패널 ─────
fn num(lab: &str, key: &str, v: f64, lim: (f64, f64, f64), unit: &str) -> String { format!(r#"<label class="pf2">{}<input type="number" min="{}" max="{}" step="{}" data-ft="{}" value="{}"><i>{}</i></label>"#, lab, lim.0, lim.1, lim.2, key, r2(v), unit) }
fn color(lab: &str, key: &str, v: &Value, def: &str) -> String { format!(r#"<label class="pf2">{}<input type="color" data-ft="{}" value="{}"></label>"#, lab, key, v.as_str().filter(|c| c.starts_with('#') && c.len() == 7).unwrap_or(def)) }
fn check(lab: &str, key: &str, on: bool) -> String { format!(r#"<div class="pg2 chk"><label><input type="checkbox" data-ft="{}"{}> {}</label></div>"#, key, if on { " checked" } else { "" }, lab) }
fn pickv(lab: &str, key: &str, all: &[&str], cur: &str) -> String { format!(r#"<label class="pf2">{}<select data-ft="{}">{}</select></label>"#, lab, key, all.iter().map(|x| format!(r#"<option{}>{}</option>"#, if *x == cur { " selected" } else { "" }, x)).collect::<String>()) }
pub fn panel(a: &App, box_: &Element) {
    let Some(p) = ED.with(|e| e.get()) else { return };
    let pe = a.pan_eff();
    let mut o = String::from(r#"<div class="kp-h"><b>꼬리말 편집</b><small>Esc로 나감</small></div><section class="kps"><div class="pg2"><button class="sdbtn pri" data-ftb="out">꼬리말 편집 끝내기</button></div></section>"#);
    let b = &pe["바닥글"];
    if b.is_object() {
        o += &format!(r#"<section class="kps"><div class="kp-sec">글 <small>모든 페이지</small></div><label class="pf2 wide">꼬리말 글<input data-ft="글" value="{}"></label><div class="pg2">{}{}</div></section>"#, esc(&sv(&b["글"])), num("크기", "pt", b["pt"].as_f64().unwrap_or(7.5), (3.0, 40.0, 0.5), "pt"), color("색", "색", &b["색"], "#8C979B"));
        o += &format!(r#"<section class="kps"><div class="kp-sec">페이지 번호 <small>모든 페이지</small></div><div class="pg2">{}{}</div></section>"#, num("크기", "번호pt", b["번호pt"].as_f64().unwrap_or(9.0), (3.0, 40.0, 0.5), "pt"), color("색", "번호색", &b["번호색"], "#1B272B"));
        o += &format!(r#"<section class="kps"><div class="kp-sec">자리 <small>모든 페이지</small></div><div class="pg2">{}</div></section>"#, num("종이 아래에서", "아래", b["아래"].as_f64().unwrap_or(8.5), (0.0, 60.0, 0.5), "mm"));
        let v = page_val(a, p);
        o += &format!(r#"<section class="kps"><div class="kp-sec">이 페이지만</div>{}<div class="pg2">{}</div>{}</section>"#, check("이 페이지 꼬리말 숨기기", "숨김", v["숨김"] == true), num("왼쪽 시작", "x", v["x"].as_f64().unwrap_or(fv(&pe["ml"])), (0.0, 400.0, 0.5), "mm"), check("모든 페이지 꼬리말 숨기기", "모두숨김", all_hidden(a)));
        if a.s.pan["바닥글"].is_object() { o += &format!(r#"<section class="kps"><div class="pg2"><button class="sdbtn" data-ftb="back">{}</button></div></section>"#, if a.plan["판"]["바닥글"].is_object() { FT_BACK } else { FT_OFF }); }
    } else {
        let n = &pe["쪽번호"];
        let set = n.is_object();
        o += &format!(r#"<section class="kps"><div class="kp-sec">페이지 번호 <small>모든 페이지</small></div>{}"#, check("페이지 번호 모양 · 자리를 직접 정하기", "번호켬", set));
        if set {
            o += &check("페이지 번호 보이기", "n-켬", n["켬"].as_bool().unwrap_or(true));
            o += &format!(r#"<div class="pg2">{}{}</div><div class="pg2">{}{}</div>"#, pickv("모양", "n-모양", &PNO_SHAPES, n["모양"].as_str().unwrap_or("01")), pickv("자리", "n-가로", &["가운데", "왼쪽", "오른쪽", "바깥"], n["가로"].as_str().unwrap_or("가운데")), num("크기", "n-pt", n["pt"].as_f64().unwrap_or(7.0), (4.0, 30.0, 0.5), "pt"), color("색", "n-색", &n["색"], "#333333"));
        }
        o += &format!(r#"</section><section class="kps"><div class="kp-sec">꼬리말 글</div><div class="hdnote">{}</div><div class="pg2"><button class="sdbtn" data-ftb="add">{}</button></div></section>"#, words::FT_NOTE, FT_ADD);
    }
    box_.set_inner_html(&o);
}
fn change(key: &str, v: String, checked: bool) {
    let Some(p) = ED.with(|e| e.get()) else { return };
    let n = v.trim().parse::<f64>().ok().filter(|x| x.is_finite());
    let lim = |lo: f64, hi: f64| n.map(|x| json!(r2(x.clamp(lo, hi)))).unwrap_or(Value::Null);
    if let Some(k) = key.strip_prefix("n-") {
        let v = match k { "켬" => json!(checked), "pt" => lim(4.0, 30.0), _ => json!(v) };
        with(|a| { rule::set(a, &format!("쪽번호.{}", k), v); kan::draw_prop(a); });
        return;
    }
    match key {
        "번호켬" => { with(|a| { rule::set(a, "쪽번호", if checked { json!({"켬": true, "표지마무리": "셈만", "모양": "01", "가로": "가운데", "세로": "여백에", "pt": 7}) } else { Value::Null }); kan::draw_prop(a); }); }
        "숨김" => { with(|a| set_pages(a, &[p], "숨김", if checked { json!(true) } else { Value::Null })); }
        "모두숨김" => { with(|a| set_pages(a, &pages(), "숨김", if checked { json!(true) } else { Value::Null })); }
        "x" => { with(|a| { let v = lim(0.0, 400.0); let v = if v.as_f64() == Some(r2(fv(&a.pan_eff()["ml"]))) { Value::Null } else { v }; set_pages(a, &[p], "x", v); }); }
        "pt" | "번호pt" => set_doc(key, lim(3.0, 40.0)),
        "아래" => set_doc(key, lim(0.0, 60.0)),
        "글" | "색" | "번호색" => set_doc(key, json!(v)),
        _ => {}
    }
}
fn press(act: &str) {
    match act {
        "out" => stop(),
        "back" => { with(|a| { rule::set(a, "바닥글", Value::Null); kan::draw_prop(a); }); }
        "add" => {
            with(|a| { rule::set(a, "바닥글", json!({"글": FT_NEW, "pt": 7.5, "색": "#8C979B", "번호pt": 9, "번호색": "#1B272B", "아래": 8.5})); kan::draw_prop(a); });
            if let Some(p) = ED.with(|e| e.get()) { write(p); }
        }
        _ => {}
    }
}

pub fn wire() {
    if vq::print_win() { return; }
    let page_of = |t: &Option<web_sys::EventTarget>| closest(t, ".sheet[data-p]").and_then(|s| data(&s, "p").parse::<usize>().ok());
    hub::cap::<PointerEvent>("pointerdown", move |e| {
        if !on() || e.button() != 0 { return; }
        let t = e.target();
        let Some(p) = page_of(&t) else { return };
        if closest(&t, ".ft14, .foot").is_some() {
            if ED.with(|x| x.replace(Some(p))) != Some(p) { with(|a| { a.set_cur(p); after(a); kan::draw_prop(a); }); }
            if closest(&t, ".ftin").is_none() { e.stop_propagation(); }
            return;
        }
        // 흐려진 곳은 아무 일도 하지 않음 (쓰던 글은 마침)
        if let Some(x) = acts::writing().filter(|e| has(e, "ftin")) { let _ = he(&x).blur(); }
        e.stop_propagation(); e.prevent_default();
    });
    hub::cap::<MouseEvent>("dblclick", move |e| {
        let t = e.target();
        if closest(&t, ".ft14, .foot").is_none() || closest(&t, ".ftin").is_some() { return; }
        let Some(p) = page_of(&t) else { return };
        e.stop_propagation(); e.prevent_default();
        enter(p);
        if closest(&t, ".ft14").is_some() { write(p); }
    });
    hub::cap::<KeyboardEvent>("keydown", |e| {
        if !on() { return; }
        let t = e.target();
        if let Some(x) = closest(&t, ".ftin") {
            if e.is_composing() { return; }
            if e.key() == "Escape" { x.set_text_content(with(|a| sv(&a.pan_eff()["바닥글"]["글"])).as_deref()); }
            if matches!(e.key().as_str(), "Enter" | "Escape") { e.prevent_default(); e.stop_immediate_propagation(); let _ = he(&x).blur(); }
            return;
        }
        if closest(&t, "[contenteditable=\"true\"], #dlg").is_some() || acts::covered() { return; }
        // 빈 명령어 창에는 늘 커서가 있으므로, 적던 것이 있을 때만 그쪽 글쇠로 둠
        if closest(&t, "#clIn").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| !i.value().is_empty()).unwrap_or(false) { return; }
        if e.key() == "Escape" { e.prevent_default(); e.stop_propagation(); stop(); }
    });
    hub::cap::<web_sys::FocusEvent>("focusout", |e| {
        let Some(x) = closest(&e.target(), ".ftin") else { return };
        e.stop_propagation();
        cls(&x, "ftin", false); let _ = x.remove_attribute("contenteditable"); let _ = x.remove_attribute("class");
        let v = he(&x).inner_text().replace('\n', " ").trim().to_string();
        // 그리기는 포커스가 다 옮겨 간 뒤에
        spawn_local(async move { if with(|a| sv(&a.pan_eff()["바닥글"]["글"])).map(|old| old != v).unwrap_or(false) { set_doc("글", json!(v)); } });
    });
    // 내보내기 · 인쇄 전에는 편집 상태에서 나옴
    hub::cap::<MouseEvent>("click", |e| { if on() && closest(&e.target(), "#bOut, #bPrint").is_some() { stop(); } });
    let Some(side) = q("#side") else { return };
    listen::<MouseEvent>(&side, "click", None, |e| { if let Some(b) = closest(&e.target(), "[data-ftb]") { press(&data(&b, "ftb")); } });
    listen::<web_sys::Event>(&side, "change", None, |e| {
        let Some(t) = closest(&e.target(), "input[data-ft],select[data-ft]") else { return };
        let v = Reflect::get(&t, &"value".into()).ok().and_then(|v| v.as_string()).unwrap_or_default();
        let c = t.dyn_ref::<HtmlInputElement>().map(|i| i.checked()).unwrap_or(false);
        change(&data(&t, "ft"), v, c);
    });
}
