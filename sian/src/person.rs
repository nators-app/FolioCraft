//! 인적사항 끼워 넣기 (D2) — 글 안의 `{키}`(예: `{이름}` `{연락처}`)를 통합정보 인적사항 값으로
//! - `fill(글)` : 값으로 바꾼 글 (값이 비면 빈칸) — 다른 코드가 부르는 단 하나의 바꾸기 함수
//! - 화면: 쪽에 그려진 글을 훑어 `{키}`를 값 조각(span.pv)으로 보여 줌 · 값이 비면 자리표를 흐리게(출력에서는 안 보임)
//! - 고치는 중(글 상자가 열림)에는 자리표 `{키}` 그대로 보임 — 저장되는 글도 자리표 그대로
//! - 글을 고칠 때 떠 있는 「인적사항 넣기 ▾」로 커서 자리에 `{키}`를 넣음
use super::*;

/// (키, 이름, 숨김) — 통합정보 인적사항항목 차례대로
pub fn items(set: &Value) -> Vec<(String, String, bool)> {
    set["인적사항항목"].as_array().map(|a| a.iter().map(|x| (sv(&x["키"]), sv(&x["이름"]), x["숨김"].as_bool().unwrap_or(false))).filter(|x| !x.0.is_empty()).collect()).unwrap_or_default()
}
/// 아는 키 → 값
fn known(set: &Value) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    for (k, _, _) in items(set) { m.insert(k, String::new()); }
    if let Some(o) = set["인적사항"].as_object() { for (k, v) in o { m.insert(k.clone(), sv(v)); } }
    m
}
enum Seg { T(String), K(String) }
/// 글을 맨글 / `{키}` 조각으로 나눔 (모르는 키는 맨글로 둠). 키가 하나도 없으면 None
fn split(text: &str, kn: &BTreeMap<String, String>) -> Option<Vec<Seg>> {
    if !text.contains('{') { return None; }
    let mut out = vec![];
    let mut buf = String::new();
    let mut rest = text;
    let mut any = false;
    while let Some(i) = rest.find('{') {
        let after = &rest[i + 1..];
        let close = after.find('}').filter(|j| { let k = &after[..*j]; !k.is_empty() && k.chars().count() <= 30 && !k.contains('{') && !k.contains('\n') });
        match close {
            Some(j) if kn.contains_key(after[..j].trim()) => {
                buf += &rest[..i];
                if !buf.is_empty() { out.push(Seg::T(std::mem::take(&mut buf))); }
                out.push(Seg::K(after[..j].trim().to_string()));
                any = true;
                rest = &after[j + 1..];
            }
            _ => { buf += &rest[..i + 1]; rest = after; }
        }
    }
    buf += rest;
    if !buf.is_empty() { out.push(Seg::T(buf)); }
    if any { Some(out) } else { None }
}
/// 값을 정해 주고 바꾸기 (순수 함수 — 시험 · 다른 코드용)
pub fn fill_with(text: &str, set: &Value) -> String {
    let kn = known(set);
    match split(text, &kn) {
        None => text.to_string(),
        Some(segs) => segs.into_iter().map(|s| match s { Seg::T(t) => t, Seg::K(k) => kn.get(&k).cloned().unwrap_or_default() }).collect(),
    }
}
/// 글 안의 `{키}`를 지금 통합정보 인적사항 값으로 (값이 비면 빈칸)
pub fn fill(text: &str) -> String { fill_with(text, &info::set_now()) }

// ───────────────────────── 화면에 그리기 ─────────────────────────
thread_local! {
    static PENDING: RefCell<bool> = RefCell::new(false);
    static OBS: RefCell<Option<web_sys::MutationObserver>> = RefCell::new(None);
    static TARGET: RefCell<Option<Element>> = RefCell::new(None);
}
fn skip(el: &Element) -> bool {
    let t = el.tag_name();
    matches!(t.as_str(), "STYLE" | "SCRIPT" | "TEXTAREA" | "INPUT" | "SELECT") || has(el, "pv") || el.get_attribute("contenteditable").as_deref() == Some("true")
}
fn walk(n: &web_sys::Node, kn: &BTreeMap<String, String>) {
    if n.node_type() == 3 {
        let t = n.text_content().unwrap_or_default();
        let Some(segs) = split(&t, kn) else { return };
        let Some(parent) = n.parent_node() else { return };
        for s in segs {
            let node: web_sys::Node = match s {
                Seg::T(x) => doc().create_text_node(&x).into(),
                Seg::K(k) => {
                    let sp = create("span", "pv");
                    sp.set_attribute("data-pk", &k).ok();
                    let v = kn.get(&k).cloned().unwrap_or_default();
                    if v.is_empty() { cls(&sp, "pv0", true); sp.set_text_content(Some(&format!("{{{}}}", k))); sp.set_attribute("title", &format!("인적사항 「{}」이 비어 있음 — 통합정보에서 채우면 여기 들어감 (출력에는 안 나옴)", k)).ok(); }
                    else { sp.set_text_content(Some(&v)); sp.set_attribute("title", &format!("인적사항 {{{}}} — 통합정보에서 고치면 모든 페이지가 함께 바뀜", k)).ok(); }
                    sp.into()
                }
            };
            parent.insert_before(&node, Some(n)).ok();
        }
        parent.remove_child(n).ok();
        return;
    }
    if n.node_type() != 1 { return; }
    if !n.text_content().map(|t| t.contains('{')).unwrap_or(false) { return; } // 자리표가 없는 곳은 들여다보지 않음
    if let Some(el) = n.dyn_ref::<Element>() { if skip(el) { return; } }
    let kids = n.child_nodes();
    let list: Vec<web_sys::Node> = (0..kids.length()).filter_map(|i| kids.item(i)).collect();
    for c in list { walk(&c, kn); }
}
/// 쪽 전체에 값 넣기 (이미 넣은 조각은 값만 고침)
pub fn paint_all() {
    PENDING.with(|p| *p.borrow_mut() = false);
    let kn = known(&info::set_now());
    for sp in qa("#pages .pv[data-pk]") {
        if sp.closest("[contenteditable=\"true\"]").ok().flatten().is_some() { continue; }
        let k = data(&sp, "pk");
        let Some(v) = kn.get(&k) else { continue };
        let want = if v.is_empty() { format!("{{{}}}", k) } else { v.clone() };
        if sp.text_content().unwrap_or_default() != want { sp.set_text_content(Some(&want)); }
        if has(&sp, "pv0") != v.is_empty() { cls(&sp, "pv0", v.is_empty()); }
    }
    if !kn.is_empty() { for e in lazy::seen() { walk(&e.into(), &kn); } }
    OBS.with(|o| { if let Some(o) = o.borrow().as_ref() { let _ = o.take_records(); } });
}
/// 방금 채운 페이지에 바로 (내보내기가 이어서 읽음)
pub fn paint_in(l: &[Element]) {
    let kn = known(&info::set_now());
    if !kn.is_empty() { for e in l { walk(&e.clone().into(), &kn); } }
}
fn schedule() {
    if PENDING.with(|p| std::mem::replace(&mut *p.borrow_mut(), true)) { return; }
    let c = Closure::once_into_js(paint_all);
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 0);
}
/// 고치기 시작한 글 상자 — 값 조각을 자리표 `{키}`로 되돌림
pub fn unpaint(el: &Element) {
    let sps = qa_in(el, ".pv[data-pk]");
    if sps.is_empty() { return; }
    for sp in sps {
        let t = doc().create_text_node(&format!("{{{}}}", data(&sp, "pk")));
        if let Some(p) = sp.parent_node() { p.replace_child(&t, &sp).ok(); }
    }
    el.normalize();
}

// ───────────────────────── 「인적사항 넣기 ▾」 ─────────────────────────
fn eligible(t: &Element) -> bool {
    if t.get_attribute("contenteditable").as_deref() == Some("true") { return t.closest("#pages").ok().flatten().is_some(); }
    let tag = t.tag_name();
    (tag == "TEXTAREA" && t.closest("#side").ok().flatten().is_some()) || t.has_attribute("data-pins")
}
fn bar_html() -> String {
    let set = info::set_now();
    let vals = known(&set);
    let row = |k: &str, n: &str| {
        let v = vals.get(k).cloned().unwrap_or_default();
        let v1: String = v.lines().next().unwrap_or("").chars().take(14).collect();
        format!(r#"<div class="pi" data-pk="{}"><b>{}</b><small>{}</small></div>"#, esc(k), esc(if n.is_empty() { k } else { n }), if v.is_empty() { "(비어 있음)".to_string() } else { esc(&v1) })
    };
    let its = items(&set);
    let mut h = String::from(r#"<button class="pinsB" title="커서 자리에 {키}를 넣으면, 쪽에는 통합정보 인적사항 값이 보입니다">인적사항 넣기 ▾</button><div class="pinsL">"#);
    for (k, n, hid) in &its { if !hid { h += &row(k, n); } }
    if its.iter().any(|x| x.2) {
        h += r#"<div class="pih">이 문서에서 안 씀</div>"#;
        for (k, n, hid) in &its { if *hid { h += &row(k, n); } }
    }
    if its.is_empty() { h += r#"<div class="pih">통합정보 「인적사항」에 항목이 없습니다</div>"#; }
    h + "</div>"
}
fn place_bar(t: &Element) {
    let Some(b) = q("#pinsBar") else { return };
    let r = t.get_bounding_client_rect();
    let br = b.get_bounding_client_rect();
    let vw = win().inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(1200.0);
    let mut top = r.top() - br.height().max(26.0) - 4.0;
    let hh = q("header.top").map(|h| h.get_bounding_client_rect().bottom()).unwrap_or(0.0);
    if top < hh + 2.0 { top = r.bottom() + 4.0; }
    let mut left = (r.right() - br.width().max(120.0)).min(vw - br.width().max(120.0) - 6.0).max(4.0);
    // 글 서식 도구줄(#rtb)이 떠 있으면 겹치지 않게 그 오른쪽 (자리가 없으면 그 위)
    if let Some(tb) = q("#rtb").filter(|t| has(t, "on")) {
        let tr = tb.get_bounding_client_rect();
        let w = br.width().max(120.0);
        if tr.right() + 6.0 + w < vw - 4.0 { left = tr.right() + 6.0; top = tr.top(); }
        else { top = tr.top() - br.height().max(26.0) - 4.0; left = tr.left().max(4.0); if top < hh + 2.0 { top = tr.bottom() + 4.0; } }
    }
    css(&b, "left", &format!("{}px", left));
    css(&b, "top", &format!("{}px", top));
}
fn show_bar(t: &Element) {
    let Some(b) = q("#pinsBar") else { return };
    b.set_inner_html(&bar_html());
    cls(&b, "open", false);
    cls(&b, "on", true);
    TARGET.with(|x| *x.borrow_mut() = Some(t.clone()));
    place_bar(t);
}
fn hide_bar() { if let Some(b) = q("#pinsBar") { cls(&b, "on", false); cls(&b, "open", false); } TARGET.with(|x| *x.borrow_mut() = None); }
/// 커서 자리에 글 넣기 (글 상자 · 입력 칸 모두)
pub fn insert_at_caret(t: &Element, s: &str) {
    if t.get_attribute("contenteditable").as_deref() == Some("true") {
        let _ = he(t).focus();
        let f: Option<Function> = Reflect::get(&doc(), &"execCommand".into()).ok().and_then(|f| f.dyn_into().ok());
        let ok = f.map(|f| f.call3(&doc(), &"insertText".into(), &false.into(), &s.into()).ok().and_then(|v| v.as_bool()).unwrap_or(false)).unwrap_or(false);
        if !ok { let cur = t.text_content().unwrap_or_default(); t.set_text_content(Some(&(cur + s))); }
        return;
    }
    let start = Reflect::get(t, &"selectionStart".into()).ok().and_then(|v| v.as_f64()).unwrap_or(f64::MAX);
    let end = Reflect::get(t, &"selectionEnd".into()).ok().and_then(|v| v.as_f64()).unwrap_or(start);
    let v = Reflect::get(t, &"value".into()).ok().and_then(|v| v.as_string()).unwrap_or_default();
    let chars: Vec<char> = v.chars().collect();
    let (s0, s1) = ((start as usize).min(chars.len()), (end as usize).min(chars.len()));
    // selectionStart는 UTF-16 자리 — 한글은 1자 = 1단위라 거의 같지만, 넘치면 끝에 붙임
    let nv: String = chars[..s0].iter().collect::<String>() + s + &chars[s1.max(s0)..].iter().collect::<String>();
    Reflect::set(t, &"value".into(), &nv.clone().into()).ok();
    let pos = (s0 + s.chars().count()) as f64;
    if let Ok(f) = Reflect::get(t, &"setSelectionRange".into()).and_then(|f| f.dyn_into::<Function>()) { let _ = f.call2(t, &pos.into(), &pos.into()); }
    let _ = he(t).focus();
    for ev in ["input", "change"] {
        let o = web_sys::EventInit::new(); o.set_bubbles(true);
        if let Ok(e) = web_sys::Event::new_with_event_init_dict(ev, &o) { let _ = t.dispatch_event(&e); }
    }
}

pub fn wire() {
    let b = create("div", "");
    b.set_id("pinsBar");
    doc().body().unwrap().append_child(&b).ok();
    // 누르기로 글 상자 포커스를 잃지 않게
    listen::<PointerEvent>(&b, "pointerdown", None, |e| { e.prevent_default(); });
    listen::<MouseEvent>(&b, "mousedown", None, |e| { e.prevent_default(); });
    listen::<MouseEvent>(&b, "click", None, |e| {
        let t = e.target();
        if closest(&t, ".pinsB").is_some() { if let Some(b) = q("#pinsBar") { let o = !has(&b, "open"); cls(&b, "open", o); if let Some(x) = TARGET.with(|x| x.borrow().clone()) { place_bar(&x); } } return; }
        let Some(it) = closest(&t, ".pi[data-pk]") else { return };
        let k = data(&it, "pk");
        let Some(target) = TARGET.with(|x| x.borrow().clone()) else { return };
        insert_at_caret(&target, &format!("{{{}}}", k));
        if let Some(b) = q("#pinsBar") { cls(&b, "open", false); }
        toast(&format!("{{{}}}를 넣었습니다 — 쪽에는 인적사항 값이 보입니다", k));
    });
    let d: web_sys::EventTarget = doc().into();
    listen::<web_sys::FocusEvent>(&d, "focusin", None, |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if t.get_attribute("contenteditable").as_deref() == Some("true") { unpaint(&t); }
        if eligible(&t) { show_bar(&t); }
    });
    listen::<web_sys::FocusEvent>(&d, "focusout", None, |_| {
        schedule();
        let c = Closure::once_into_js(|| {
            let act = doc().active_element();
            if act.as_ref().map(eligible).unwrap_or(false) { return; }
            hide_bar();
        });
        let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 120);
    });
    // 쪽이 다시 그려지면 다시 넣음
    if let Some(p) = q("#pages") {
        let cb = Closure::<dyn FnMut(Array, web_sys::MutationObserver)>::new(|_r: Array, _o: web_sys::MutationObserver| schedule());
        if let Ok(o) = web_sys::MutationObserver::new(cb.as_ref().unchecked_ref()) {
            let init = web_sys::MutationObserverInit::new();
            init.set_child_list(true); init.set_subtree(true); init.set_character_data(true);
            let _ = o.observe_with_options(&p, &init);
            OBS.with(|x| *x.borrow_mut() = Some(o));
        }
        cb.forget();
    }
    paint_all();
}

/// 다른 도구줄이 뜬 뒤 다시 자리 잡기
pub fn reflow() { if let Some(t) = TARGET.with(|x| x.borrow().clone()) { if q("#pinsBar").map(|b| has(&b, "on")).unwrap_or(false) { place_bar(&t); } } }
