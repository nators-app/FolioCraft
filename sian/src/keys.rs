//! 키보드만으로 다니기 — 페이지 · 탭 · 칸 고르기, 창 안의 초점, 브라우저가 가로채는 글쇠, 단축키 표
//! 단축키 하나하나는 v9/PAS_메뉴표.txt(acts.rs)에 있고, 여기는 자리마다 뜻이 다른 글쇠와 초점만 다룸.
//! 늘 메뉴 다음으로 먼저 받음(lib.rs). 우리가 쓰지 않은 글쇠는 그대로 흘려보냄.
use super::*;
use std::cell::Cell;

thread_local! {
    /// 마지막에 쓴 것이 글쇠인지 (마우스로 연 작은 창에는 초점을 옮기지 않음)
    static KBD: Cell<bool> = const { Cell::new(false) };
    /// 새로고침 · 창 닫기를 처음 누른 때
    static ASK: RefCell<(String, f64)> = const { RefCell::new((String::new(), 0.0)) };
    /// 창이 열리기 전에 글쇠로 가 있던 자리
    static BACK: RefCell<Option<Element>> = const { RefCell::new(None) };
    /// 누르고 있는 화살표가 이미 되돌릴 자리를 남겼는지
    static HELD: Cell<bool> = const { Cell::new(false) };
    /// 마지막 글쇠를 눌렀을 때의 자리 (창이 스스로 초점을 먼저 가져가도 알 수 있게)
    static WAS: RefCell<Option<Element>> = const { RefCell::new(None) };
    static OBS: RefCell<Option<(web_sys::MutationObserver, web_sys::MutationObserver)>> = const { RefCell::new(None) };
}
/// 뒤를 막는 창 · 단추 아래로 펴지는 창
const MODAL: &str = ".bld, #cfm, #dlg, #gdlg";
const POPS: &str = "#savePop, #loadPop, #outPop, #propPop, #chkPop, #ltPop";
/// 위아래 화살표로 다니는 줄 (창, 줄)
const ROWS: [(&str, &str); 10] = [("#unDlg", ".unr"), ("#loadPop", ".ld:not(.off)"), ("#clHelp", "[data-clc]"), ("#pcDlg", ".pcr[data-k]"), ("#fdDlg", ".pcr[data-k]"), ("#chkPop", "li[data-chkk]"), ("#howDlg", "[data-how]"), ("#bdlg", ".fdi"), ("#pgDlg", ".pr[data-i]"), ("#dmapDlg", "[data-go]")];
/// 누를 수 있지만 단추가 아니어서 글쇠로 갈 수 없던 것
const SOFT: &str = "#side .sw, #chkPop i[data-chkf], #chkPop li[data-chkk], #propList b[data-p], #bdlg .chip b[data-unfav], #pcDlg .pcr[data-k], #fdDlg .pcr[data-k], #peEd b[data-pn]";
const FIELD: &str = "input:not([type=range]):not([type=checkbox]):not([type=radio]):not([type=color]):not([type=file]), textarea, select, [contenteditable=\"true\"]";

fn vis(e: &Element) -> bool { let r = e.get_bounding_client_rect(); r.width() > 0.5 && r.height() > 0.5 }
fn act_el() -> Option<Element> { doc().active_element().filter(|e| e.tag_name() != "BODY") }
fn later(ms: i32, f: impl FnOnce() + 'static) { let c = Closure::once_into_js(f); let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), ms); }
fn focus(e: &Element) {
    let _ = he(e).focus();
    if let Some(i) = e.dyn_ref::<HtmlInputElement>() { if matches!(i.type_().as_str(), "text" | "search" | "number") { i.select(); } }
}
fn into_view(e: &Element) { let o = web_sys::ScrollIntoViewOptions::new(); o.set_block(web_sys::ScrollLogicalPosition::Nearest); e.scroll_into_view_with_scroll_into_view_options(&o); }
fn empty_cl(e: &Element) -> bool { e.id() == "clIn" && e.dyn_ref::<HtmlInputElement>().map(|i| i.value().is_empty()).unwrap_or(false) }
/// 화면 읽어 주는 프로그램에만 들리는 말
fn tell(t: &str) { if let Some(e) = q("#kbLive") { e.set_text_content(Some(t)); } }

// ───────────────────────── 창 ─────────────────────────
fn z_of(e: &Element) -> i64 { win().get_computed_style(e).ok().flatten().and_then(|c| c.get_property_value("z-index").ok()).and_then(|v| v.parse().ok()).unwrap_or(0) }
fn modal() -> Option<Element> {
    qa(MODAL).into_iter().filter(|e| has(e, "on") && vis(e)).fold(None, |m: Option<Element>, e| match m { Some(x) if z_of(&x) > z_of(&e) => Some(x), _ => Some(e) })
}
fn pop() -> Option<Element> { qa(POPS).into_iter().rfind(|e| has(e, "on") && vis(e)) }
/// 창 안에서 초점이 갈 수 있는 것
fn stops(d: &Element) -> Vec<Element> {
    qa_in(d, "button, input, select, textarea, summary, a[href], [tabindex=\"0\"]").into_iter().filter(|e| {
        if e.has_attribute("disabled") || e.get_attribute("tabindex").as_deref() == Some("-1") || !vis(e) { return false; }
        match e.dyn_ref::<HtmlInputElement>() { Some(i) if i.type_() == "radio" => i.checked(), _ => true }
    }).collect()
}
fn at(v: &[Element]) -> Option<usize> { let a = act_el()?; v.iter().position(|e| *e == a) }
fn shut_btn(d: &Element) -> Option<Element> { d.query_selector("#cfmNo, #gdNo, #dNo, #repClose, .bclose").ok().flatten() }
/// 창이 열리면 초점을 둘 곳: 찾는 칸 · 적는 칸 → 없으면 닫기 단추
fn first(d: &Element) -> Option<Element> {
    let g = |s: &str| qa_in(d, s).into_iter().find(|e| vis(e) && !e.has_attribute("disabled"));
    if has(d, "bld") { return g(".bh input").or_else(|| shut_btn(d)); }
    g("input[type=text], input:not([type])").or_else(|| g(".ld:not(.off)")).or_else(|| g("button, select, [tabindex=\"0\"]"))
}
fn name_of(d: &Element) -> String {
    d.query_selector(".bh b, .cfmh, .dh, .ph, .chkH b, :scope > b").ok().flatten().and_then(|e| e.child_nodes().item(0)).and_then(|n| n.text_content()).unwrap_or_default().trim().to_string()
}
fn opened_now(d: &Element) {
    let md = d.matches(MODAL).unwrap_or(false);
    if let Some(a) = WAS.with(|w| w.borrow().clone()).filter(|a| KBD.with(|k| k.get()) && !d.contains(Some(a)) && a.id() != "clIn" && a.closest("#board").ok().flatten().is_none() && a.closest(MODAL).ok().flatten().is_none()) { BACK.with(|b| *b.borrow_mut() = Some(a)); }
    let w = d.query_selector("[role=dialog], .bwin, .cfmbox").ok().flatten().unwrap_or_else(|| d.clone());
    if !w.has_attribute("role") { w.set_attribute("role", "dialog").ok(); }
    if md { w.set_attribute("aria-modal", "true").ok(); }
    let n = name_of(d);
    if !n.is_empty() && !w.has_attribute("aria-label") { w.set_attribute("aria-label", &n).ok(); }
    soften();
    if act_el().map(|a| d.contains(Some(&a))).unwrap_or(false) || !(md || KBD.with(|k| k.get())) { return; }
    if let Some(e) = first(d) { rowable(&e); focus(&e); }
}
fn closed_now() {
    // 다른 창으로 이어 간 때는 그 창이 닫힌 뒤에
    if modal().is_some() { return; }
    let Some(b) = BACK.with(|b| b.borrow_mut().take()) else { later(20, cline::focus); return };
    // 명령어 창이 80ms 뒤에 초점을 가져가므로 그 뒤에
    later(110, move || {
        if modal().is_some() || pop().is_some() || !b.is_connected() || !vis(&b) { return; }
        if act_el().map(|a| a.id() == "clIn").unwrap_or(true) { let o = web_sys::FocusOptions::new(); o.set_prevent_scroll(true); let _ = he(&b).focus_with_options(&o); }
    });
}
/// 창이 켜지고 꺼지는 것을 봄 (창마다 고치지 않고 한 곳에서)
fn watch(o: &web_sys::MutationObserver, e: &Element) {
    if !e.matches(&format!("{}, {}", MODAL, POPS)).unwrap_or(false) { return; }
    let i = web_sys::MutationObserverInit::new();
    i.set_attributes(true); i.set_attribute_old_value(true); i.set_attribute_filter(&Array::of1(&"class".into()));
    let _ = o.observe_with_options(e, &i);
}
fn watch_all() {
    let a = Closure::<dyn FnMut(Array, web_sys::MutationObserver)>::new(|recs: Array, _| {
        let mut seen: Vec<Element> = vec![];
        for r in recs.iter().filter_map(|r| r.dyn_into::<web_sys::MutationRecord>().ok()) {
            let Some(e) = r.target().and_then(|t| t.dyn_into::<Element>().ok()) else { continue };
            if seen.contains(&e) { continue; }
            let (was, now) = (r.old_value().unwrap_or_default().split_whitespace().any(|c| c == "on"), has(&e, "on"));
            seen.push(e.clone());
            if now && !was { opened_now(&e); } else if was && !now { closed_now(); }
        }
    });
    let Ok(oa) = web_sys::MutationObserver::new(a.as_ref().unchecked_ref()) else { return };
    a.forget();
    let oa2 = oa.clone();
    let b = Closure::<dyn FnMut(Array, web_sys::MutationObserver)>::new(move |recs: Array, _| {
        for r in recs.iter().filter_map(|r| r.dyn_into::<web_sys::MutationRecord>().ok()) {
            let (add, rm) = (r.added_nodes(), r.removed_nodes());
            for i in 0..add.length() { if let Some(e) = add.item(i).and_then(|n| n.dyn_into::<Element>().ok()) { watch(&oa2, &e); if e.matches(&format!("{}, {}", MODAL, POPS)).unwrap_or(false) && has(&e, "on") { opened_now(&e); } } }
            for i in 0..rm.length() { if let Some(e) = rm.item(i).and_then(|n| n.dyn_into::<Element>().ok()) { if e.matches(MODAL).unwrap_or(false) && has(&e, "on") { closed_now(); } } }
        }
    });
    let Ok(ob) = web_sys::MutationObserver::new(b.as_ref().unchecked_ref()) else { return };
    b.forget();
    for e in qa(&format!("{}, {}", MODAL, POPS)) { watch(&oa, &e); }
    if let Some(d) = doc().body() { let i = web_sys::MutationObserverInit::new(); i.set_child_list(true); let _ = ob.observe_with_options(&d, &i); }
    OBS.with(|o| *o.borrow_mut() = Some((oa, ob)));
}
/// 창 안의 글쇠. 여기서 다 했으면 true
fn in_window(e: &KeyboardEvent, d: &Element, md: bool) -> bool {
    let (k, ctrl, id) = (e.key(), e.ctrl_key() || e.meta_key(), d.id());
    let eat = || { e.prevent_default(); e.stop_immediate_propagation(); true };
    let t = e.target().and_then(|t| t.dyn_into::<Element>().ok());
    let inside = t.as_ref().map(|t| d.contains(Some(t))).unwrap_or(false);
    let field = t.as_ref().map(|t| t.matches(FIELD).unwrap_or(false)).unwrap_or(false);
    if k == "Tab" && !ctrl && !e.alt_key() {
        soften();
        let v = stops(d);
        if v.is_empty() { return md && eat(); }
        let n = match at(&v) { None => if e.shift_key() { v.len() - 1 } else { 0 }, Some(i) => if e.shift_key() { (i + v.len() - 1) % v.len() } else { (i + 1) % v.len() } };
        focus(&v[n]); into_view(&v[n]);
        return eat();
    }
    if k == "Escape" && !e.is_composing() {
        match id.as_str() {
            "cfm" | "pgDlg" | "pcDlg" | "fdDlg" | "gdlg" | "repDlg" => { if let Some(b) = shut_btn(d) { he(&b).click(); return eat(); } }
            "histDlg" if q("#picBig").is_none() => { if let Some(b) = shut_btn(d) { he(&b).click(); return eat(); } }
            "chkPop" => { if let Some(b) = q("#chkPop [data-chk=\"x\"]") { he(&b).click(); closed_now(); return eat(); } }
            "ltPop" => { cls(d, "on", false); return eat(); }
            // 짜던 칸을 잃지 않게 한 번 더 물음
            "bld" => { if twice("bld") { if let Some(b) = shut_btn(d) { he(&b).click(); } } else { toast("한 번 더 Esc를 누르면 만들던 칸을 버리고 닫습니다"); } return eat(); }
            _ => {}
        }
        return false;
    }
    if e.is_composing() { return false; }
    if !inside { return false; }
    let Some(t) = t else { return false };
    if k == "Enter" && ctrl { if let Some(b) = qa_in(d, "button.pri, #svGo, #outGo").into_iter().find(|b| vis(b) && !b.has_attribute("disabled")) { he(&b).click(); return eat(); } }
    if seg(e, &t) { return eat(); }
    // 단추 위의 Enter는 그 단추 것 (「취소」에서 눌러도 저장되던 것)
    if k == "Enter" && matches!(t.tag_name().as_str(), "BUTTON" | "A" | "SUMMARY") { e.stop_immediate_propagation(); return true; }
    if soft_press(e, &t) { return true; }
    if ctrl { return false; }
    if id == "cfm" && k.starts_with("Arrow") { let v = stops(d); if let Some(i) = at(&v) { focus(&v[(i + 1) % v.len()]); } return eat(); }
    if t.has_attribute("data-lc") && k.starts_with("Arrow") {
        let v: Vec<Element> = qa_in(d, "[data-lc]").into_iter().filter(vis).collect();
        let at: Vec<(String, [f64; 4])> = v.iter().map(|x| { let r = x.get_bounding_client_rect(); (String::new(), [r.x(), r.y(), r.width(), r.height()]) }).collect();
        if let Some(i) = v.iter().position(|x| *x == t) { if let Some(n) = near(&at, &at[i].1, &k) { focus(&v[n]); } }
        return eat();
    }
    if rows(e, d, &t, field) { return true; }
    // 글을 적는 칸이 아니면 화살표 · Page Up/Down으로 창 안을 굴림
    if !field && !e.alt_key() && !matches!(t.get_attribute("type").as_deref(), Some("range" | "radio")) {
        let Some(s) = std::iter::once(d.clone()).chain(qa_in(d, "div, section, ul, nav")).filter(|x| x.scroll_height() > x.client_height() + 4 && matches!(css_of(x, "overflow-y").as_str(), "auto" | "scroll")).max_by_key(|x| x.client_height() * x.client_width()) else { return false };
        let h = s.client_height() - 40;
        let to = match k.as_str() { "PageDown" => s.scroll_top() + h, "PageUp" => s.scroll_top() - h, "Home" => 0, "End" => s.scroll_height(), "ArrowDown" => s.scroll_top() + 48, "ArrowUp" => s.scroll_top() - 48, _ => return false };
        s.set_scroll_top(to);
        return eat();
    }
    false
}
/// 나란한 고르기 단추(끔 · 켬, 작게 · 중간 · 크게)에서 ←→
pub fn seg(e: &KeyboardEvent, t: &Element) -> bool {
    let d = match e.key().as_str() { "ArrowRight" => 1, "ArrowLeft" => -1i32, _ => return false };
    if !t.matches("button[data-vset], .peseg button").unwrap_or(false) || e.ctrl_key() || e.alt_key() { return false; }
    let v: Vec<Element> = t.parent_element().map(|p| qa_in(&p, ":scope > button")).unwrap_or_default();
    let Some(i) = v.iter().position(|x| x == t) else { return false };
    focus(&v[(i as i32 + d).rem_euclid(v.len() as i32) as usize]);
    true
}
fn css_of(e: &Element, p: &str) -> String { win().get_computed_style(e).ok().flatten().and_then(|c| c.get_property_value(p).ok()).unwrap_or_default() }
fn rowable(e: &Element) { if !e.has_attribute("tabindex") && !matches!(e.tag_name().as_str(), "BUTTON" | "INPUT" | "SELECT" | "TEXTAREA" | "A" | "SUMMARY") { e.set_attribute("tabindex", "0").ok(); } }
/// 목록: ↑↓ 줄 옮기기 · Home/End · Enter 고르기 · 페이지 차례는 Alt+↑↓로 옮기고 Delete로 뺌
fn rows(e: &KeyboardEvent, d: &Element, t: &Element, field: bool) -> bool {
    let k = e.key();
    let eat = || { e.prevent_default(); e.stop_immediate_propagation(); true };
    let Some((_, s)) = ROWS.iter().find(|r| d.matches(r.0).unwrap_or(false)) else { return false };
    let v: Vec<Element> = qa_in(d, s).into_iter().filter(vis).collect();
    if v.is_empty() { return false; }
    let cur = t.closest(s).ok().flatten().and_then(|r| v.iter().position(|x| *x == r));
    let on_row = cur.map(|i| v[i] == *t).unwrap_or(false);
    let go = |i: usize| { rowable(&v[i]); focus(&v[i]); into_view(&v[i]); };
    let pages = d.id() == "pgDlg";
    if let (true, Some(i)) = (pages, cur) {
        let op = match k.as_str() { "ArrowUp" if e.alt_key() => "up", "ArrowDown" if e.alt_key() => "down", "Delete" if !field => "del", _ => "" };
        if !op.is_empty() {
            let to = match op { "up" => i.saturating_sub(1), "down" => (i + 1).min(v.len() - 1), _ => i.min(v.len().saturating_sub(2)) };
            if let Ok(Some(b)) = v[i].query_selector(&format!("[data-pg=\"{}\"]", op)) { he(&b).click(); }
            if let Some(r) = qa_in(d, s).get(to) { rowable(r); focus(r); into_view(r); }
            return eat();
        }
        if k == "F2" || on_row && k == "Enter" { if let Ok(Some(x)) = v[i].query_selector("input") { focus(&x); } return eat(); }
        if field && k == "Enter" { go(i); return eat(); }
    }
    if e.alt_key() { return false; }
    // 이름의 첫 글자로 그 줄에 (숫자도 이름의 첫 글자로)
    if !field && cur.is_some() && !e.ctrl_key() && (k.chars().count() == 1 && k != " " || e.code().starts_with("Key")) {
        let n: Vec<String> = v.iter().map(|r| r.query_selector("span:not(:empty), .nm").ok().flatten().unwrap_or(r.clone()).text_content().unwrap_or_default().trim_start_matches(|c: char| !c.is_alphanumeric()).to_string()).collect();
        let c = e.code();
        if let Some(i) = find_row(&n, cur, if c.starts_with("Key") { &c } else { "" }, &k) { go(i); }
        return eat();
    }
    let typing = field && t.tag_name() != "SELECT";
    match k.as_str() {
        "ArrowDown" if t.tag_name() != "SELECT" => { go(cur.map(|i| (i + 1).min(v.len() - 1)).unwrap_or(0)); eat() }
        // 첫 줄에서 ↑ = 찾는 칸으로
        "ArrowUp" if cur.is_some() && t.tag_name() != "SELECT" => { match cur { Some(0) => match first(d).filter(|f| f.tag_name() == "INPUT") { Some(f) => focus(&f), None => go(0) }, Some(i) => go(i - 1), None => {} } eat() }
        "Home" if !typing && cur.is_some() => { go(0); eat() }
        "End" if !typing && cur.is_some() => { go(v.len() - 1); eat() }
        "Enter" | " " if on_row && !matches!(t.tag_name().as_str(), "BUTTON" | "A") => { let b = t.query_selector("[data-use], .go").ok().flatten().unwrap_or_else(|| t.clone()); he(&b).click(); eat() }
        // 찾는 칸에서 Enter = 첫 줄 (글꼴 · 명령)
        "Enter" if typing && matches!(d.id().as_str(), "bdlg" | "clHelp") => { let b = v[0].query_selector("[data-use]").ok().flatten().unwrap_or_else(|| v[0].clone()); he(&b).click(); eat() }
        _ => false,
    }
}
/// 단추가 아닌 누를 것들을 글쇠로도 갈 수 있게 (색 견본은 하나만 멈추고 화살표로 다님)
fn soften() {
    for e in qa(SOFT) {
        if e.has_attribute("data-kb") { continue; }
        e.set_attribute("data-kb", "").ok(); if !e.has_attribute("role") { e.set_attribute("role", "button").ok(); }
        if !has(&e, "sw") { e.set_attribute("tabindex", "0").ok(); continue; }
        let g: Vec<Element> = e.parent_element().map(|p| qa_in(&p, ":scope > .sw")).unwrap_or_default();
        let one = g.iter().find(|x| has(x, "on")).or(g.first()).cloned();
        for x in &g { x.set_attribute("tabindex", if Some(x) == one.as_ref() { "0" } else { "-1" }).ok(); x.set_attribute("data-kb", "").ok(); x.set_attribute("role", "button").ok(); if let (Some(t), false) = (x.get_attribute("title").or(x.get_attribute("data-tip")), x.has_attribute("aria-label")) { x.set_attribute("aria-label", &t).ok(); } }
    }
}
fn soft_press(e: &KeyboardEvent, t: &Element) -> bool {
    if !t.has_attribute("data-kb") || e.ctrl_key() || e.alt_key() { return false; }
    let eat = || { e.prevent_default(); e.stop_immediate_propagation(); true };
    let k = e.key();
    if has(t, "sw") {
        let g: Vec<Element> = t.parent_element().map(|p| qa_in(&p, ":scope > .sw")).unwrap_or_default();
        let i = g.iter().position(|x| x == t).unwrap_or(0);
        let n = match k.as_str() { "ArrowRight" | "ArrowDown" => Some((i + 1) % g.len().max(1)), "ArrowLeft" | "ArrowUp" => Some((i + g.len() - 1) % g.len().max(1)), "Home" => Some(0), "End" => g.len().checked_sub(1), _ => None };
        if let Some(x) = n.and_then(|n| g.get(n)) { for y in &g { y.set_attribute("tabindex", if y == x { "0" } else { "-1" }).ok(); } focus(x); return eat(); }
    }
    if k != "Enter" && k != " " { return false; }
    let sw = if has(t, "sw") { t.get_attribute_names().iter().filter_map(|n| n.as_string()).find(|n| n.starts_with("data-sw")).map(|n| format!("#side .sw[{}=\"{}\"]", n, t.get_attribute(&n).unwrap_or_default())) } else { None };
    he(t).click();
    // 색을 고르면 패널을 다시 그리므로 같은 색으로 돌아옴
    if let Some(s) = sw { later(120, move || if let Some(x) = q(&s) { soften(); for y in x.parent_element().map(|p| qa_in(&p, ":scope > .sw")).unwrap_or_default() { y.set_attribute("tabindex", if y == x { "0" } else { "-1" }).ok(); } focus(&x); }); }
    eat()
}

// ───────────────────────── 브라우저가 가로채는 글쇠 ─────────────────────────
fn twice(k: &str) -> bool { let ok = ASK.with(|a| { let a = a.borrow(); a.0 == k && now_ms() - a.1 < 3000.0 }); ASK.with(|a| *a.borrow_mut() = if ok { (String::new(), 0.0) } else { (k.into(), now_ms()) }); ok }
/// true = 여기서 끝
fn guard(e: &KeyboardEvent, n: &str) -> bool {
    let what = match n { "F5" | "Ctrl+F5" | "Shift+F5" | "Ctrl+R" | "BrowserRefresh" => "F5", "Ctrl+W" | "Ctrl+F4" | "Ctrl+Shift+W" => "W", _ => "" };
    if !what.is_empty() {
        if !e.repeat() && twice(what) { return true; } // 두 번째는 브라우저가 하던 대로
        e.prevent_default(); e.stop_immediate_propagation();
        if !e.repeat() { toast(if what == "F5" { "작업을 잃지 않게 새로고침을 막았습니다. 다시 열려면 3초 안에 한 번 더 누르세요" } else { "작업을 잃지 않게 창 닫기를 막았습니다. 닫으려면 3초 안에 한 번 더 누르세요" }); }
        return true;
    }
    if matches!(n, "Alt+ArrowLeft" | "Alt+ArrowRight" | "Alt+Home" | "BrowserBack" | "BrowserForward" | "BrowserHome" | "F3" | "Shift+F3" | "F7" | "Shift+F7" | "Ctrl+N" | "Ctrl+T" | "Ctrl+Shift+N" | "Ctrl+Shift+T" | "Ctrl+Shift+O" | "Ctrl+Shift+B" | "Ctrl+Shift+D" | "Ctrl+Shift+Delete" | "Ctrl+M" | "Ctrl+Shift+M" | "Ctrl+L" | "Ctrl+J" | "Ctrl+U" | "Ctrl+D" | "Ctrl+G" | "Ctrl+Shift+G" | "Ctrl+K" | "Ctrl+P" | "Ctrl+Shift+P" | "Ctrl+O" | "Ctrl+E" | "Ctrl+H" | "Ctrl+Q" | "Ctrl+Shift+A" | "Ctrl+Shift+R" | "Ctrl+Shift+S" | "Ctrl+Shift+C" | "Ctrl+Shift+L") { e.prevent_default(); }
    false
}

// ───────────────────────── 페이지 · 탭 ─────────────────────────
#[derive(Clone, Copy, PartialEq)]
enum To { Step(i32), First, Last }
fn page(to: To) {
    let (Some(b), v) = (q("#board"), qa("#pages .sheet[data-p]").into_iter().filter(vis).collect::<Vec<_>>()) else { return };
    if v.is_empty() { return; }
    let br = b.get_bounding_client_rect();
    let seen = |e: &Element| { let r = e.get_bounding_client_rect(); (r.bottom().min(br.bottom()) - r.top().max(br.top())).max(0.0) / r.height() };
    let cur = with(|a| a.cur).unwrap_or(0).to_string();
    // 지금 페이지가 거의 다 보이면 그 페이지, 아니면 가장 많이 보이는 페이지에서 셈
    let i = v.iter().position(|s| data(s, "p") == cur && seen(s) > 0.6).unwrap_or_else(|| (0..v.len()).fold(0, |m, i| if seen(&v[i]) > seen(&v[m]) + 0.01 { i } else { m }));
    let n = match to { To::First => 0, To::Last => v.len() - 1, To::Step(d) => (i as i64 + d as i64).clamp(0, v.len() as i64 - 1) as usize };
    if n == i && matches!(to, To::Step(_)) { toast(if n == 0 { "첫 페이지입니다" } else { "마지막 페이지입니다" }); }
    let p: usize = data(&v[n], "p").parse().unwrap_or(0);
    with(|a| a.set_cur(p));
    let r = v[n].get_bounding_client_rect();
    let h = b.client_height() as f64;
    let top = if r.height() <= h - 16.0 { (h - r.height()) / 2.0 } else { 16.0 };
    b.set_scroll_top(b.scroll_top() + (r.top() - br.top() - top).round() as i32);
    // 안 보이는 칸이 고른 채로 남아 화살표 · Delete에 바뀌지 않게
    if with(|a| a.sel.as_ref().map(|k| a.page_of(k) != p).unwrap_or(false)).unwrap_or(false) { multi::none(); }
    tell(&format!("{}페이지 / {}", n + 1, v.len()));
}
/// 지금 배율에서 한 페이지가 화면에 다 들어오는지
fn fits() -> bool { q("#board").zip(q("#pages .sheet.cur").filter(vis).or_else(|| qa("#pages .sheet[data-p]").into_iter().find(vis))).map(|(b, s)| s.get_bounding_client_rect().height() <= b.client_height() as f64 + 8.0).unwrap_or(false) }
fn tabs() -> Vec<Element> { qa("#tabs .tab").into_iter().filter(vis).collect() }
fn tab(n: usize) {
    let v = tabs();
    let Some(t) = v.get(n) else { return };
    if let Some(w) = acts::writing() { let _ = he(&w).blur(); }
    he(t).click(); into_view(t);
    tell(&t.text_content().unwrap_or_default());
}
fn tab_step(back: bool) { let v = tabs(); if v.is_empty() { return; } let i = v.iter().position(|t| has(t, "on")).unwrap_or(0); tab(if back { (i + v.len() - 1) % v.len() } else { (i + 1) % v.len() }); }

// ───────────────────────── 칸 고르기 ─────────────────────────
/// 그 페이지의 칸을 읽는 차례로 (그룹은 하나로). 자리 = mm [x, y, 너비, 높이]
fn cells(a: &App, p: usize) -> Vec<(String, [f64; 4])> {
    let mut had: HashSet<String> = HashSet::new();
    let mut v: Vec<(String, [f64; 4])> = vec![];
    for k in a.page_keys(p) {
        if had.contains(&k) || !blk(&k).map(|e| vis(&e)).unwrap_or(false) { continue; }
        for x in grp::unit(a, &k) { had.insert(x); }
        let r = v269::seen(a, &k);
        v.push((k, r));
    }
    let row = |r: &[f64; 4]| (r[1] / 4.0).round() as i64; // 4mm 안의 차이는 같은 줄
    v.sort_by(|x, y| row(&x.1).cmp(&row(&y.1)).then(x.1[0].total_cmp(&y.1[0])));
    v
}
/// 그쪽으로 가장 가까운 칸
fn near(v: &[(String, [f64; 4])], from: &[f64; 4], dir: &str) -> Option<usize> {
    let c = |r: &[f64; 4]| (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    let (x, y) = c(from);
    let mut best: Option<(f64, usize)> = None;
    for (i, (_, r)) in v.iter().enumerate() {
        let (cx, cy) = c(r);
        // 앞으로 간 거리 · 옆으로 벗어난 거리 (서로 걸치면 0)
        let side = |a0: f64, a1: f64, b0: f64, b1: f64| (b0 - a1).max(a0 - b1).max(0.0);
        let (go, off) = match dir {
            "ArrowRight" => (cx - x, side(from[1], from[1] + from[3], r[1], r[1] + r[3])), "ArrowLeft" => (x - cx, side(from[1], from[1] + from[3], r[1], r[1] + r[3])),
            "ArrowDown" => (cy - y, side(from[0], from[0] + from[2], r[0], r[0] + r[2])), _ => (y - cy, side(from[0], from[0] + from[2], r[0], r[0] + r[2])) };
        if go < 0.5 { continue; }
        let slant = if matches!(dir, "ArrowRight" | "ArrowLeft") { (cy - y).abs() } else { (cx - x).abs() };
        let d = go + off * 4.0 + slant * 0.3;
        if best.map(|b| d < b.0).unwrap_or(true) { best = Some((d, i)); }
    }
    best.map(|b| b.1)
}
enum How { Next(bool), Near(String, bool) }
fn choose(how: How) -> bool {
    let got = with(|a| {
        if a.mode == Mode::View { return None; }
        let sel = a.sel.clone().filter(|k| a.live(k) && a.page_of(k) != usize::MAX);
        if sel.is_none() { a.cur_visible(); }
        let p = sel.as_ref().map(|k| a.page_of(k)).unwrap_or(a.cur);
        let v = cells(a, p);
        if v.is_empty() { return None; }
        let me = sel.as_ref().and_then(|s| { let u = grp::unit(a, s); v.iter().position(|x| u.contains(&x.0)) });
        let n = match (&how, me) {
            (How::Next(back), None) => if *back { v.len() - 1 } else { 0 },
            (How::Next(back), Some(i)) => if *back { (i + v.len() - 1) % v.len() } else { (i + 1) % v.len() },
            (How::Near(..), None) => 0,
            (How::Near(d, _), Some(i)) => match near(&v, &v[i].1, d) { Some(n) => n, None => return Some(None) },
        };
        let k = v[n].0.clone();
        if let (How::Near(_, true), Some(_)) = (&how, me) {
            let mut ks = multi::targets(a);
            for x in grp::unit(a, &k) { if !ks.contains(&x) { ks.push(x); } }
            multi::set_in(a, ks, &k);
        } else { grp::pick(a, &k); }
        let nm = a.s.lab.get(&k).cloned().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| kn(&a.kind_of(&k)).to_string());
        Some(Some((k, format!("{} · {}번째 / {}칸", nm, n + 1, v.len()))))
    }).flatten();
    let Some(got) = got else { return false };
    if let Some((k, t)) = got {
        tell(&t);
        if let (Some(e), Some(b)) = (blk(&k), q("#board")) { let (r, b) = (e.get_bounding_client_rect(), b.get_bounding_client_rect()); if r.top() < b.top() || r.bottom() > b.bottom() || r.left() < b.left() || r.right() > b.right() { into_view(&e); with(|a| edit::update_ftb(a)); } }
        cline::focus();
    }
    true
}
/// F2: 고른 칸 하나의 글이나 표를 바로 고침. 글이 없는 칸이면 false (F2의 원래 일)
pub fn edit_text() -> bool {
    if acts::writing().is_some() || cline::running().is_some() || !acts::on_pages() || act_el().map(|e| e.matches(FIELD).unwrap_or(false) && !empty_cl(&e)).unwrap_or(false) { return false; }
    let got = with(|a| {
        if a.mode != Mode::Blk { return None; }
        let ts = multi::targets(a);
        let (1, Some(k)) = (ts.len(), ts.first()) else { return None };
        let el = blk(k)?;
        let tbl = a.s.dat.get(k).and_then(tbl::grid_of).is_some();
        let t = el.query_selector(":scope > .tx").ok().flatten().or_else(|| el.query_selector(".part[data-j] .ptx:not(.hide)").ok().flatten());
        if !tbl && (t.is_none() || is_pick(&a.kind_of(k)) && has(&el, "hasimg")) { return None; }
        if !matches!(hub::lock_of(&a.s, k, a.page_of(k)), "자유" | "글만") { return Some((String::new(), None)); }
        Some((k.clone(), if tbl { None } else { t }))
    }).flatten();
    match got {
        None => false,
        Some((k, _)) if k.is_empty() => { toast("글이 잠긴 칸입니다. 「수정 → 잠금」에서 풀어 주세요"); true }
        Some((k, None)) => { tbl::start_edit(&k); true }
        Some((_, Some(t))) => {
            fitx::begin(&t);
            t.set_attribute("contenteditable", "true").ok();
            let _ = he(&t).focus();
            if let Ok(Some(s)) = win().get_selection() { let _ = s.select_all_children(&t); let _ = s.collapse_to_end(); }
            true
        }
    }
}
/// 화살표로 옮기기의 첫 번째인지 (누르고 있는 동안은 되돌리기 한 번. Ctrl을 누른 채 시작했다가 떼어도 되돌릴 자리는 남김)
pub fn first_move(e: &KeyboardEvent) -> bool { let had = HELD.with(|h| h.replace(true)); !e.repeat() || !had }
/// 그림 손보기에서 화살표 = 칸 안의 그림을 1mm씩 (Shift 5mm · Alt 0.2mm)
fn pan_pic(e: &KeyboardEvent) -> bool {
    let st = if e.shift_key() { 5.0 } else if e.alt_key() { 0.2 } else { 1.0 };
    let (dx, dy) = match e.key().as_str() { "ArrowLeft" => (-st, 0.0), "ArrowRight" => (st, 0.0), "ArrowUp" => (0.0, -st), "ArrowDown" => (0.0, st), _ => return false };
    with(|a| {
        if a.mode != Mode::Img { return false; }
        let Some(k) = a.sel.clone().filter(|k| a.live(k)) else { return false };
        let Some(src) = a.img_of(&k) else { return false };
        if hub::lock_of(&a.s, &k, a.page_of(&k)) != "자유" { toast("잠긴 칸입니다. 「수정 → 잠금」에서 풀어 주세요"); return true; }
        if a.save_timer.is_none() { a.snap(); } // 이어 누른 것은 되돌리기 한 번
        let mut v = a.get_view(&k, &src);
        let (_, _, ar, w0) = a.base(&k, &src);
        let mi = draw::mir_of(a, &k);
        let (w, h) = (w0 * v.z, w0 * v.z / ar);
        v.ox -= if mi.0 { -dx } else { dx } / w; v.oy -= if mi.1 { -dy } else { dy } / h; v.src = src;
        a.s.view.insert(k.clone(), v);
        a.place(&k);
        if let Some(el) = blk(&k) { cls(&el, "edited", true); }
        if let Some(tm) = a.save_timer { win().clear_timeout_with_handle(tm); }
        let c = Closure::once_into_js(move || { with(|a| { a.save_timer = None; a.save(); if a.sel.is_some() { kan::draw_prop(a); } }); });
        a.save_timer = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 500).ok();
        true
    }).unwrap_or(false)
}

// ───────────────────────── 화면의 다섯 자리 ─────────────────────────
/// F6: 묶음 탭 → 아이콘줄 → 왼쪽 도구 → 명령어 창(페이지) → 오른쪽 패널
fn region(back: bool) {
    let at = [("#tabs", "#tabs .tab.on"), ("header.top .row1", "header.top .row1 button:not([disabled])"), (".ltb", ".ltb button"), (".intro", ".intro .itabs button.on"), ("#cl", "#clIn"), (".rtb", ".rtl button.on"), ("#pePane", "#pePane [tabindex=\"0\"]"), ("#side", "#side .sd-tabs button.on, #side input, #side button"), ("#chatPane.on", "#chIn")];
    let v: Vec<(&str, Element)> = at.iter().filter_map(|(c, t)| qa(t).into_iter().find(|e| vis(e) && detach::near(e)).map(|e| (*c, e))).collect();
    if v.is_empty() { return; }
    let a = act_el();
    let i = v.iter().position(|(c, _)| a.as_ref().and_then(|a| a.closest(c).ok().flatten()).is_some());
    let n = match i { Some(i) => if back { (i + v.len() - 1) % v.len() } else { (i + 1) % v.len() }, None => 0 };
    focus(&v[n].1);
}
/// 단추 줄 안에서 화살표 (탭 글쇠로 하나하나 지나지 않게)
fn along(e: &KeyboardEvent, t: &Element) -> bool {
    if t.tag_name() != "BUTTON" { return false; }
    let Some((s, up)) = [("#tabs", false), (".itabs", false), (".sd-tabs", false), ("header.top .row1", false), (".ltb", true), (".rtb", true)].into_iter().find(|x| t.closest(x.0).ok().flatten().is_some()) else { return false };
    let Some(b) = t.closest(s).ok().flatten() else { return false };
    let v: Vec<Element> = qa_in(&b, "button").into_iter().filter(|x| vis(x) && !x.has_attribute("disabled")).collect();
    let Some(i) = v.iter().position(|x| x == t) else { return false };
    let k = e.key();
    let n = match k.as_str() { "Home" => 0, "End" => v.len() - 1, x if x == if up { "ArrowDown" } else { "ArrowRight" } => (i + 1) % v.len(), x if x == if up { "ArrowUp" } else { "ArrowLeft" } => (i + v.len() - 1) % v.len(), _ => return false };
    focus(&v[n]);
    true
}
/// 창 · 통합정보의 숫자 칸: ↑↓ 하나씩 · Shift+↑↓ 열 배 · Alt+↑↓ 십 분의 일 · Page Up/Down 열 배
fn number(e: &KeyboardEvent, t: &Element) -> bool {
    let Some(i) = t.dyn_ref::<HtmlInputElement>().filter(|i| i.type_() == "number") else { return false };
    let k = e.key();
    let m = match k.as_str() { "PageUp" => 10.0, "PageDown" => -10.0, "ArrowUp" | "ArrowDown" => { let s = if k == "ArrowUp" { 1.0 } else { -1.0 }; if e.shift_key() { s * 10.0 } else if e.alt_key() { s * 0.1 } else { s } } _ => return false };
    let nums = || qa("input[type=number]").into_iter().filter(vis).collect::<Vec<_>>();
    let n = nums().iter().position(|x| x == t);
    let g = |n: &str| i.get_attribute(n).and_then(|x| x.parse::<f64>().ok());
    let mut v = i.value().trim().parse::<f64>().or_else(|_| i.placeholder().trim().parse()).unwrap_or(0.0) + m * g("step").filter(|s| *s > 0.0).unwrap_or(1.0);
    if let Some(l) = g("min") { v = v.max(l); } if let Some(h) = g("max") { v = v.min(h); }
    i.set_value(&((v * 1000.0).round() / 1000.0).to_string());
    for ev in ["input", "change"] { let o = web_sys::EventInit::new(); o.set_bubbles(true); if let Ok(x) = web_sys::Event::new_with_event_init_dict(ev, &o) { let _ = t.dispatch_event(&x); } }
    // 값을 넣으면 그 자리를 다시 그리는 곳에서는 같은 차례의 칸으로 돌아옴
    if let Some(n) = n { later(0, move || if act_el().map(|a| a.id() == "clIn").unwrap_or(true) { if let Some(x) = nums().get(n) { focus(x); } }); }
    true
}

// ───────────────────────── 받는 곳 ─────────────────────────
fn on(e: &KeyboardEvent) {
    if !e.is_trusted() { return; }
    let k = e.key();
    if matches!(k.as_str(), "Shift" | "Control" | "Alt" | "Meta") { return; }
    KBD.with(|x| x.set(true));
    if !e.repeat() { HELD.with(|h| h.set(false)); }
    WAS.with(|w| *w.borrow_mut() = act_el());
    let name = acts::key_name(e);
    if guard(e, &name) { return; }
    let eat = || { e.prevent_default(); e.stop_immediate_propagation(); };
    let (ctrl, alt, shift) = (e.ctrl_key() || e.meta_key(), e.alt_key(), e.shift_key());
    if let Some(d) = modal() { if in_window(e, &d, true) { return; } if let Some(t) = act_el() { if number(e, &t) { eat(); } } return; }
    if let Some(d) = pop() {
        let t = act_el();
        let inside = t.as_ref().map(|t| d.contains(Some(t))).unwrap_or(false);
        if inside || matches!(k.as_str(), "Escape") || k == "Tab" && matches!(d.id().as_str(), "savePop" | "loadPop" | "outPop" | "ltPop") { if in_window(e, &d, false) { return; } }
        else if k == "ArrowDown" && !ctrl && !alt && matches!(d.id().as_str(), "savePop" | "loadPop" | "outPop" | "ltPop") { if let Some(f) = first(&d) { rowable(&f); focus(&f); eat(); return; } }
        if inside { return; }
    }
    if menu::is_open() || shp::on().is_some() || on_body_hed() { return; }
    let t = e.target().and_then(|t| t.dyn_into::<Element>().ok());
    // 어디서나
    match name.as_str() {
        "Ctrl+Tab" | "Ctrl+PageDown" => { eat(); tab_step(false); return; }
        "Ctrl+Shift+Tab" | "Ctrl+PageUp" => { eat(); tab_step(true); return; }
        "F6" | "Shift+F6" => { eat(); if !e.repeat() { region(shift); } return; }
        _ => {}
    }
    if alt && !ctrl && !shift { if let Some(n) = e.code().strip_prefix("Digit").and_then(|d| d.parse::<usize>().ok()).filter(|n| *n > 0) { eat(); tab(n - 1); return; } }
    let Some(t) = t else { return };
    if t.get_attribute("contenteditable").as_deref() == Some("true") {
        // Ctrl+Enter = 다 썼음
        if name == "Ctrl+Enter" && !e.is_composing() { eat(); let _ = he(&t).blur(); }
        return;
    }
    if e.is_composing() || number(e, &t) && { eat(); true } || soft_press(e, &t) { return; }
    if k == "Tab" { soften(); }
    if !ctrl && !alt && (seg(e, &t) || along(e, &t)) { eat(); return; }
    // 여기부터는 페이지에서, 아무 데도 적고 있지 않을 때
    if !acts::on_pages() || t.matches(FIELD).unwrap_or(false) && !empty_cl(&t) || cline::running().is_some() || cline::pointing() { return; }
    let free = t.id() == "clIn" || t.tag_name() == "BODY" || t.closest("#board").ok().flatten().is_some();
    match name.as_str() {
        "Shift+PageDown" => { eat(); page(To::Step(1)); return; }
        "Shift+PageUp" => { eat(); page(To::Step(-1)); return; }
        _ => {}
    }
    if !free { return; }
    let picked = with(|a| a.sel.as_ref().map(|k| a.live(k)).unwrap_or(false) && a.mode != Mode::View).unwrap_or(false);
    match name.as_str() {
        "PageDown" if fits() => { eat(); page(To::Step(1)); }
        "PageUp" if fits() => { eat(); page(To::Step(-1)); }
        "Home" => { eat(); page(To::First); }
        "End" => { eat(); page(To::Last); }
        "Tab" | "Shift+Tab" => { if choose(How::Next(shift)) { eat(); } }
        x if x.starts_with("Ctrl+Arrow") || x.starts_with("Ctrl+Shift+Arrow") => { if choose(How::Near(k, shift)) { eat(); } }
        "ArrowLeft" | "ArrowRight" if !picked => { if let Some(b) = q("#board") { if b.scroll_width() > b.client_width() + 2 { eat(); b.set_scroll_left(b.scroll_left() + if k == "ArrowLeft" { -80 } else { 80 }); } } }
        _ if picked && !ctrl && k.starts_with("Arrow") => { if pan_pic(e) { eat(); } }
        _ => {}
    }
}
/// 머리말을 고치는 중 (그쪽 글쇠가 따로 있음)
fn on_body_hed() -> bool { doc().body().map(|b| has(&b, "hdedit")).unwrap_or(false) }

/// 메뉴를 펼친 채 글자를 누르면 그 글자로 시작하는 줄로 (한글은 첫소리, 영어 자판 상태여도 같은 자리). 숫자는 그 번째 줄
pub fn jump(names: &[String], cur: Option<usize>, e: &KeyboardEvent) -> Option<usize> { find_row(names, cur, &e.code(), &e.key()) }
fn find_row(names: &[String], cur: Option<usize>, code: &str, key: &str) -> Option<usize> {
    if let Some(n) = code.strip_prefix("Digit").or(code.strip_prefix("Numpad")).and_then(|d| d.parse::<usize>().ok()) { return n.checked_sub(1).filter(|n| *n < names.len()); }
    const CHO: [&str; 19] = ["KeyR", "KeyR", "KeyS", "KeyE", "KeyE", "KeyF", "KeyA", "KeyQ", "KeyQ", "KeyT", "KeyT", "KeyD", "KeyW", "KeyW", "KeyC", "KeyZ", "KeyX", "KeyV", "KeyG"];
    let hit = |s: &String| s.trim().chars().next().map(|c| { let u = c as u32; if (0xAC00..0xD7A4).contains(&u) { CHO[((u - 0xAC00) / 588) as usize] == code } else { c.to_lowercase().eq(key.chars().flat_map(|k| k.to_lowercase())) || format!("Key{}", c.to_uppercase()) == code } }).unwrap_or(false);
    let n = names.len();
    let from = cur.map(|c| c + 1).unwrap_or(0);
    (0..n).map(|i| (from + i) % n).find(|i| hit(&names[*i]))
}

// ───────────────────────── 단축키 표 ─────────────────────────
/// 메뉴에 없는 글쇠 (자리마다 뜻이 다른 것)
const MORE: [(&str, &[(&str, &str)]); 6] = [
    ("칸 고르기 · 옮기기", &[("다음 칸 고르기", "Tab"), ("앞 칸 고르기", "Shift+Tab"), ("그쪽에 있는 칸 고르기", "Ctrl+화살표"), ("그쪽 칸도 함께 고르기", "Ctrl+Shift+화살표"), ("칸 옮기기", "화살표"), ("0.1mm씩 옮기기 (mm로 놓은 칸)", "Alt+화살표"), ("칸 크기", "Shift+화살표"), ("그림 손보기에서 그림 옮기기", "화살표"), ("그만 · 고르기 풀기", "Esc")]),
    ("글 고치기", &[("고른 칸의 글 · 표 고치기", "F2"), ("다 썼음", "Ctrl+Enter"), ("다 썼음 (한 단계 물러남)", "Esc"), ("표의 다음 셀 · 아래 셀", "Tab · Enter"), ("표 셀 안에서 줄 바꾸기", "Shift+Enter")]),
    ("페이지 · 탭", &[("다음 페이지", "Shift+PageDown"), ("앞 페이지", "Shift+PageUp"), ("첫 페이지", "Home"), ("마지막 페이지", "End"), ("화면만큼 내리기 · 올리기", "PageDown · PageUp"), ("다음 탭", "Ctrl+Tab"), ("앞 탭", "Ctrl+Shift+Tab"), ("몇 번째 탭으로", "Alt+1 ~ 9"), ("화면 움직이기", "스페이스바+끌기")]),
    ("화면 다니기", &[("메뉴 이름으로", "Alt"), ("그 메뉴 펴기 (괄호 안 글자)", "Alt+F"), ("메뉴 안에서 그 글자로 시작하는 줄로", "글자"), ("탭 → 아이콘 → 왼쪽 도구 → 페이지 → 패널", "F6"), ("거꾸로", "Shift+F6"), ("단추 줄 안에서 옆 단추로", "화살표")]),
    ("작은 그림(편집 탭) · 쪽 구성 표", &[("줄 옮기기", "↑ ↓"), ("여러 장 고르기", "Shift+↑ ↓ · Ctrl+A"), ("그 페이지 보기", "Enter"), ("페이지 차례 바꾸기", "Alt+↑ ↓"), ("뒤에 새 페이지", "Insert"), ("복제", "Ctrl+D"), ("빼기", "Delete"), ("표에서 아래 줄 같은 칸", "Enter"), ("묶음 탭 차례 바꾸기", "Alt+← →")]),
    ("창 · 숫자 칸", &[("우클릭 메뉴", "Shift+F10"), ("다음 · 앞 찾은 곳", "F3 · Shift+F3"), ("다음 · 앞 자리", "Tab · Shift+Tab"), ("파란 단추 누르기", "Ctrl+Enter"), ("닫기", "Esc"), ("목록의 줄 옮기기 · 고르기", "↑ ↓ · Enter"), ("페이지 차례에서 줄 옮기기 · 빼기", "Alt+↑ ↓ · Delete"), ("숫자 올리기 · 내리기", "↑ ↓"), ("열 배씩", "Shift+↑ ↓"), ("십 분의 일씩", "Alt+↑ ↓"), ("셈과 단위", "예: 210/2 · +=5 · 2cm")]),
];
/// 찾을 때만 걸리는 한글 이름
fn hangul(k: &str) -> String {
    let mut s = k.to_lowercase();
    for (a, b) in [("ctrl", "컨트롤 콘트롤"), ("shift", "시프트 쉬프트"), ("alt", "알트"), ("delete", "딜리트 지우기"), ("esc", "이에스씨 취소"), ("enter", "엔터"), ("tab", "탭"), ("home", "홈"), ("end", "엔드"), ("pagedown", "페이지다운"), ("pageup", "페이지업")] { if s.contains(a) { s += " "; s += b; } }
    s
}
pub fn table_html() -> String {
    let (t, no) = (acts::table(), acts::missing());
    use pas_core::menutab::Item;
    fn walk(v: &[Item], out: &mut Vec<&'static str>) { for i in v { match i { Item::Act(a) => out.push(a), Item::Sub(_, x) => walk(x, out), _ => {} } } }
    let row = |n: &str, ks: &[&str], sec: &str, id: &str| format!(r#"<div data-kf="{}"><span>{}</span>{}{}</div>"#, esc(&format!("{} {} {}", sec, n, ks.iter().map(|k| hangul(k)).collect::<Vec<_>>().join(" ")).to_lowercase()), esc(n), ks.iter().map(|k| format!("<kbd>{}</kbd>", esc(k))).collect::<String>(), if id.is_empty() { String::new() } else { keyset::button(id) });
    let mut h = String::new();
    for m in &t.menus {
        let mut ids = vec![]; walk(&m.items, &mut ids);
        let rows: String = ids.iter().filter(|i| !no.contains(i)).filter_map(|i| t.act(i)).filter(|a| !a.keys.is_empty()).map(|a| row(a.label(), &a.keys.iter().map(|k| k.k).collect::<Vec<_>>(), m.name, a.id)).collect();
        if !rows.is_empty() { h += &format!(r#"<section><h4>{}</h4><div class="howk">{}</div></section>"#, esc(m.name), rows); }
    }
    for (s, v) in MORE { h += &format!(r#"<section><h4>{}</h4><div class="howk">{}</div></section>"#, s, v.iter().map(|(n, k)| row(n, &[k], s, "")).collect::<String>()); }
    // 단축키가 없는 일에도 내 단축키를 붙일 수 있게 (메뉴에 있는 것만)
    let mut had: HashSet<&str> = HashSet::new();
    for m in &t.menus {
        let mut ids = vec![]; walk(&m.items, &mut ids);
        let rows: String = ids.iter().filter(|i| !no.contains(i)).filter_map(|i| t.act(i)).filter(|a| a.keys.is_empty() && had.insert(a.id)).map(|a| row(a.label(), &[], m.name, a.id)).collect();
        if !rows.is_empty() { h += &format!(r#"<section><h4>아직 단축키가 없는 일 — {}</h4><div class="howk">{}</div></section>"#, esc(m.name), rows); }
    }
    h
}
pub fn filter() {
    let Some(t) = q("#howK").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value().trim().to_lowercase()) else { return };
    let ws: Vec<&str> = t.split_whitespace().collect();
    let mut n = 0;
    for s in qa("#howDlg section") {
        let mut any = false;
        for r in qa_in(&s, "[data-kf]") { let f = data(&r, "kf"); let hit = ws.iter().all(|w| f.contains(w)); if hit { any = true; n += 1; } cls(&r, "no", !hit); }
        cls(&s, "no", !any);
    }
    if let Some(c) = q("#howN") { c.set_text_content(Some(&if t.is_empty() { String::new() } else if n == 0 { "찾는 단축키가 없습니다".into() } else { format!("{}개", n) })); }
}

// ───────────────────────── 이름표 ─────────────────────────
fn mark_tabs() { for t in qa("#tabs .tab") { let v = if has(&t, "on") { "true" } else { "false" }; if t.get_attribute("aria-pressed").as_deref() != Some(v) { t.set_attribute("aria-pressed", v).ok(); } } }
pub fn wire_first() {
    if vq::print_win() { return; }
    hub::cap::<KeyboardEvent>("keydown", |e| on(&e));
    hub::cap::<PointerEvent>("pointerdown", |_| KBD.with(|k| k.set(false)));
}
pub fn wire() {
    if vq::print_win() { return; }
    let Some(b) = doc().body() else { return };
    let l = create("div", ""); l.set_id("kbLive"); l.set_attribute("role", "status").ok(); l.set_attribute("aria-live", "polite").ok(); b.append_child(&l).ok();
    let t = q(".toast").unwrap_or_else(|| { let e = create("div", "toast"); b.append_child(&e).ok(); e });
    t.set_attribute("role", "status").ok(); t.set_attribute("aria-live", "polite").ok();
    for (s, r, n) in [("#board", "main", "페이지"), ("#side", "complementary", "오른쪽 패널"), (".ltb", "toolbar", "왼쪽 도구"), ("#tabs", "", "묶음 탭"), ("#z", "", "보는 크기")] {
        if let Some(e) = q(s) { if !r.is_empty() && !e.has_attribute("role") { e.set_attribute("role", r).ok(); } if !e.has_attribute("aria-label") { e.set_attribute("aria-label", n).ok(); } }
    }
    mark_tabs();
    hub::cap::<MouseEvent>("click", |e| if closest(&e.target(), "#tabs .tab").is_some() { later(0, mark_tabs); });
    listen::<web_sys::Event>(&b, "input", None, |e| if closest(&e.target(), "#howK").is_some() { filter(); });
    watch_all();
}
#[cfg(test)]
mod t {
    use super::*;
    #[test] fn menu_letters() {
        let v: Vec<String> = ["열기…", "저장", "PDF", "지우기", "까닭"].iter().map(|s| s.to_string()).collect();
        assert_eq!(find_row(&v, None, "KeyW", "ㅈ"), Some(1)); assert_eq!(find_row(&v, Some(1), "KeyW", "w"), Some(3)); assert_eq!(find_row(&v, Some(3), "KeyW", "w"), Some(1));
        assert_eq!(find_row(&v, None, "KeyP", "p"), Some(2)); assert_eq!(find_row(&v, None, "KeyR", "r"), Some(4)); assert_eq!(find_row(&v, None, "Digit2", "2"), Some(1)); assert_eq!(find_row(&v, None, "Digit9", "9"), None);
    }
    #[test] fn nearest() {
        let b = |x: f64, y: f64| (String::new(), [x, y, 40.0, 20.0]);
        let v = [b(0.0, 0.0), b(50.0, 0.0), b(0.0, 30.0), b(50.0, 30.0), b(100.0, 60.0)];
        assert_eq!(near(&v, &v[0].1, "ArrowRight"), Some(1)); assert_eq!(near(&v, &v[0].1, "ArrowDown"), Some(2)); assert_eq!(near(&v, &v[3].1, "ArrowUp"), Some(1)); assert_eq!(near(&v, &v[0].1, "ArrowLeft"), None);
        assert_eq!(near(&v, &v[3].1, "ArrowRight"), Some(4));
    }
}
