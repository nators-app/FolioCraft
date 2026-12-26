//! 자리마다의 글쇠 둘째 묶음 — 작은 그림(편집 탭) · 쪽 구성 표 · 숫자 칸의 셈 · 이름표 · 우클릭 메뉴 글쇠 · 다음 찾은 곳 · 되돌리기 목록
use super::*;
use std::cell::Cell;

thread_local! {
    /// 다시 그린 뒤 돌아갈 자리: (어느 줄 모음, 몇째 줄, 그 안의 칸, 언제까지)
    static WANT: RefCell<Option<(String, usize, String, f64)>> = const { RefCell::new(None) };
    /// 여러 장 고르기의 시작 줄
    static FROM: Cell<Option<usize>> = const { Cell::new(None) };
    /// 우클릭 메뉴 글쇠를 누른 때 (윈도우가 뒤이어 보내는 것을 막음)
    static CTX: Cell<f64> = const { Cell::new(0.0) };
    static HIT: Cell<Option<usize>> = const { Cell::new(None) };
}
const PANE: &str = "#pePane .pec";
const TABLE: &str = "#peEd tr[data-at]";
fn later(ms: i32, f: impl FnOnce() + 'static) { let c = Closure::once_into_js(f); let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), ms); }
fn vis(e: &Element) -> bool { let r = e.get_bounding_client_rect(); r.width() > 0.5 && r.height() > 0.5 }
fn into_view(e: &Element) { let o = web_sys::ScrollIntoViewOptions::new(); o.set_block(web_sys::ScrollLogicalPosition::Nearest); e.scroll_into_view_with_scroll_into_view_options(&o); }
fn go(e: &Element) { let o = web_sys::FocusOptions::new(); o.set_prevent_scroll(true); let _ = he(e).focus_with_options(&o); into_view(e); if let Some(i) = e.dyn_ref::<HtmlInputElement>() { if i.type_() == "text" { i.select(); } } }
fn at_of(e: &Element) -> usize { data(e, "at").parse().unwrap_or(usize::MAX) }
fn field(e: &Element) -> bool { e.matches("input:not([type=range]):not([type=checkbox]):not([type=radio]):not([type=color]), textarea, select, [contenteditable=\"true\"]").unwrap_or(false) }
fn want(s: &str, n: usize, part: &str) { WANT.with(|w| *w.borrow_mut() = Some((s.into(), n, part.into(), now_ms() + 2500.0))); }
fn back() {
    let Some((s, n, part, till)) = WANT.with(|w| w.borrow().clone()) else { return };
    if now_ms() > till { WANT.with(|w| *w.borrow_mut() = None); return; }
    // 그 사이 다른 곳을 쓰기 시작했으면 두고, 확인 창이 떠 있어도 둠
    if acts::covered() || doc().active_element().map(|a| a.id() != "clIn" && a.tag_name() != "BODY" && a.closest("#pePane, #peEd").ok().flatten().is_none()).unwrap_or(false) { return; }
    let v = qa(&s);
    let Some(r) = v.get(n.min(v.len().saturating_sub(1))) else { return };
    let e = if part.is_empty() { Some(r.clone()) } else { r.query_selector(&part).ok().flatten() };
    if let Some(e) = e.filter(vis) { roam(&s, &e); if doc().active_element().map(|a| a != e).unwrap_or(true) { go(&e); } }
}
/// 줄 모음에서 탭 글쇠로는 한 곳만
fn roam(s: &str, on: &Element) { for x in qa(s) { x.set_attribute("tabindex", if x == *on { "0" } else { "-1" }).ok(); } }
/// 작은 그림이나 표를 다시 그린 뒤 (pedit.rs가 부름)
pub fn drawn() {
    if let Some(l) = q("#pePane .pel") { l.set_attribute("role", "listbox").ok(); l.set_attribute("aria-multiselectable", "true").ok(); l.set_attribute("aria-label", "페이지 작은 그림").ok(); }
    for b in qa("#pePane .peadd") { b.set_attribute("tabindex", "-1").ok(); }
    let pick = pedit::picked();
    for s in [PANE, TABLE, "#pePane .pegh.g", "#peEd .pegh.g"] {
        let v = qa(s);
        let one = v.iter().find(|r| pick.contains(&at_of(r))).or(v.first()).cloned();
        if let Some(o) = one { roam(s, &o); }
        for r in &v { r.set_attribute("aria-selected", if pick.contains(&at_of(r)) { "true" } else { "false" }).ok(); }
    }
    for r in qa(PANE) { r.set_attribute("role", "option").ok(); let t = format!("{}페이지 {}", r.query_selector("b").ok().flatten().and_then(|b| b.text_content()).unwrap_or_default(), r.query_selector("span").ok().flatten().and_then(|b| b.text_content()).unwrap_or_default()); r.set_attribute("aria-label", &t).ok(); }
    for g in qa("#pePane .pegh.g, #peEd .pegh.g") { g.set_attribute("role", "button").ok(); }
    for b in qa(".peseg button") { b.set_attribute("aria-pressed", if has(&b, "on") { "true" } else { "false" }).ok(); }
    label("#peEd");
    if WANT.with(|w| w.borrow().is_some()) { back(); later(130, back); }
}
fn choose(v: &[Element], i: usize, wide: bool) {
    let from = if wide { FROM.with(|f| f.get()).unwrap_or(i).min(v.len() - 1) } else { FROM.with(|f| f.set(Some(i))); i };
    pedit::set_pick(v[from.min(i)..=from.max(i)].iter().map(at_of).collect());
    for r in v { r.set_attribute("aria-selected", if has(r, "on") { "true" } else { "false" }).ok(); }
}
/// 작은 그림 · 표의 줄 위에서. 여기서 다 했으면 true
fn on_rows(e: &KeyboardEvent, t: &Element) -> bool {
    let Some(s) = [PANE, TABLE].into_iter().find(|s| t.matches(s).unwrap_or(false)) else { return false };
    let v: Vec<Element> = qa(s).into_iter().filter(vis).collect();
    let Some(i) = v.iter().position(|x| x == t) else { return false };
    let (k, ctrl, alt, shift) = (e.key(), e.ctrl_key() || e.meta_key(), e.alt_key(), e.shift_key());
    // 고른 것이 이 줄을 품으면 고른 것 모두, 아니면 이 줄만
    let some = || { let p = pedit::picked(); if p.contains(&at_of(t)) { p } else { vec![at_of(t)] } };
    let to = |n: usize| { if shift && FROM.with(|f| f.get()).is_none() { FROM.with(|f| f.set(Some(i))); } roam(s, &v[n]); go(&v[n]); choose(&v, n, shift); };
    match (k.as_str(), ctrl, alt) {
        ("ArrowDown", false, false) => to((i + 1).min(v.len() - 1)),
        ("ArrowUp", false, false) => to(i.saturating_sub(1)),
        ("Home", _, false) => to(0),
        ("End", _, false) => to(v.len() - 1),
        ("PageDown", false, false) => to((i + 8).min(v.len() - 1)),
        ("PageUp", false, false) => to(i.saturating_sub(8)),
        ("ArrowUp" | "ArrowDown", false, true) => {
            if e.repeat() { return true; }
            let ps = some();
            let ix: Vec<usize> = (0..v.len()).filter(|n| ps.contains(&at_of(&v[*n]))).collect();
            let (Some(a), Some(b)) = (ix.first().copied(), ix.last().copied()) else { return true };
            let near = if k == "ArrowUp" { a.checked_sub(1) } else { Some(b + 1).filter(|n| *n < v.len()) };
            let Some(n) = near else { toast(if k == "ArrowUp" { "첫 페이지입니다" } else { "마지막 페이지입니다" }); return true };
            want(s, if k == "ArrowUp" { n } else { n + 1 - ix.len() }, "");
            FROM.with(|f| f.set(None));
            pedit::move_pages(&ps, at_of(&v[n])); pedit::refresh();
        }
        (_, true, false) if e.code() == "KeyA" => { pedit::set_pick(v.iter().map(at_of).collect()); }
        (_, true, false) if e.code() == "KeyD" => if !e.repeat() { want(s, i + 1, ""); pedit::one(at_of(t), "dup"); },
        ("Insert", false, false) => if !e.repeat() { want(s, i + 1, ""); pedit::one(at_of(t), "new"); },
        ("Delete" | "Backspace", false, false) => {
            let ps = some();
            if ps.len() < 2 { want(s, i, ""); WANT.with(|w| if let Some(w) = w.borrow_mut().as_mut() { w.3 = now_ms() + 60000.0; }); pedit::one(at_of(t), "del"); return true; }
            let rows = pg::first();
            if ps.len() >= rows.len() { toast("페이지를 모두 뺄 수는 없습니다"); return true; }
            let first = v.iter().position(|x| ps.contains(&at_of(x))).unwrap_or(0);
            ui::confirm(&format!("고른 {}장을 뺄까요?", ps.len()), words::PG_DEL_B, words::PG_DEL_OK, true, move || {
                let left: Vec<pg::Row> = rows.into_iter().filter(|r| !ps.contains(&r.at)).collect();
                let n = first.min(left.len().saturating_sub(1));
                want(s, n, ""); pedit::set_pick(vec![]); pg::apply(left, n);
            });
        }
        ("Enter" | " " | "F2", false, false) => {
            if s == TABLE { if let Ok(Some(x)) = t.query_selector(".peN") { go(&x); } }
            else if k != "F2" { choose(&v, i, false); if let Some(p) = sheet_of(at_of(t)) { with(|a| a.set_cur(at_of(t))); p.scroll_into_view(); go(t); } }
        }
        _ => return false,
    }
    true
}
/// 묶음 이름 줄 (프로젝트 단위) · 묶음 탭: 통째로 옮기기
fn on_group(e: &KeyboardEvent, t: &Element) -> bool {
    let k = e.key();
    if t.matches(".pegh.g").unwrap_or(false) {
        let s = if t.closest("#pePane").ok().flatten().is_some() { "#pePane .pegh.g" } else { "#peEd .pegh.g" };
        let v = qa(s);
        let Some(i) = v.iter().position(|x| x == t) else { return false };
        let n = match k.as_str() { "ArrowUp" => i.checked_sub(1), "ArrowDown" => Some(i + 1).filter(|n| *n < v.len()), _ => return false };
        if let Some(n) = n { if e.alt_key() { want(s, n, ""); pedit::move_group(&data(t, "g"), &data(&v[n], "g")); pedit::refresh(); } else { roam(s, &v[n]); go(&v[n]); } }
        return true;
    }
    if e.alt_key() && !e.ctrl_key() && matches!(k.as_str(), "ArrowLeft" | "ArrowRight") && t.matches("#tabs .tab[data-key]").unwrap_or(false) {
        if e.repeat() { return true; }
        let v = qa("#tabs .tab[data-key]");
        let Some(i) = v.iter().position(|x| x == t) else { return true };
        let n = if k == "ArrowLeft" { i.checked_sub(1) } else { Some(i + 1).filter(|n| *n < v.len()) };
        if let Some(n) = n {
            pedit::move_group(&data(t, "tab"), &data(&v[n], "tab")); pedit::refresh();
            let key = data(t, "key");
            later(260, move || if let Some(x) = qa("#tabs .tab").into_iter().find(|x| data(x, "key") == key) { go(&x); });
        }
        return true;
    }
    false
}
/// 쪽 구성 표의 칸: Enter = 아래 줄 같은 칸, ↑↓ = 위아래 줄 같은 칸
fn on_table(e: &KeyboardEvent, t: &Element) -> bool {
    let Some(c) = ["peN", "peT"].into_iter().find(|c| t.matches(&format!("#peEd input.{}", c)).unwrap_or(false)) else { return false };
    if e.ctrl_key() || e.alt_key() || e.is_composing() { return false; }
    let d = match e.key().as_str() { "Enter" => if e.shift_key() { -1 } else { 1i32 }, "ArrowDown" => 1, "ArrowUp" => -1, "Escape" => {
        if let Some(i) = t.dyn_ref::<HtmlInputElement>() { i.set_value(&i.default_value()); }
        if let Ok(Some(r)) = t.closest(TABLE) { if let Some(n) = qa(TABLE).iter().position(|x| *x == r) { want(TABLE, n, ""); } roam(TABLE, &r); go(&r); } return true; } _ => return false };
    let sel = format!("input.{}", c);
    let v = qa(TABLE);
    let Some(mut i) = t.closest(TABLE).ok().flatten().and_then(|r| v.iter().position(|x| *x == r)).map(|i| i as i32) else { return false };
    loop {
        i += d;
        if i < 0 || i as usize >= v.len() { let _ = he(t).blur(); return true; }
        if let Ok(Some(x)) = v[i as usize].query_selector(&sel) { want(TABLE, i as usize, &sel); go(&x); return true; }
    }
}

// ───────────────────────── 이름표 ─────────────────────────
/// 이름이 없는 칸에 표의 줄 · 열 이름을 붙임
fn label(s: &str) {
    for e in qa(&format!("{0} input, {0} select, {0} textarea", s)) {
        if e.has_attribute("aria-label") || e.get_attribute("title").map(|t| !t.is_empty()).unwrap_or(false) || e.closest("label").ok().flatten().is_some() { continue; }
        let t = |x: Option<Element>| x.and_then(|x| x.text_content()).unwrap_or_default().trim().chars().take(24).collect::<String>();
        let mut n = String::new();
        if let (Ok(Some(td)), Ok(Some(tr))) = (e.closest("td"), e.closest("tr")) {
            let col = std::iter::successors(td.previous_element_sibling(), |x| x.previous_element_sibling()).count();
            let head = tr.closest("table").ok().flatten().and_then(|b| b.query_selector_all("tr:first-child > th").ok()).and_then(|h| h.item(col as u32)).and_then(|x| x.dyn_into::<Element>().ok());
            let first = tr.first_element_child().filter(|x| *x != td);
            n = format!("{} {}", t(first), t(head)).trim().to_string();
        }
        if n.is_empty() { n = t(e.previous_element_sibling().filter(|x| !field(x))); }
        if n.is_empty() { n = t(e.parent_element().and_then(|p| p.previous_element_sibling())); }
        if n.is_empty() { n = ["data-k", "data-f", "placeholder"].iter().filter_map(|a| e.get_attribute(a)).find(|x| x.chars().any(|c| ('가'..='힣').contains(&c))).unwrap_or_default(); }
        if n.is_empty() && e.get_attribute("type").as_deref() == Some("color") { n = "색".into(); }
        if !n.is_empty() { e.set_attribute("aria-label", &n).ok(); }
    }
}

// ───────────────────────── 숫자 칸의 셈 ─────────────────────────
/// 숫자만 받던 칸에 셈이나 단위를 적기 시작하면 글 칸으로 바꿔 받고, 다 쓰면 셈한 값으로
fn calc_key(e: &KeyboardEvent, t: &Element) {
    let Some(i) = t.dyn_ref::<HtmlInputElement>().filter(|i| i.type_() == "number" && !i.read_only()) else { return };
    let k = e.key();
    if e.ctrl_key() || e.alt_key() || e.is_composing() || !matches!(k.as_str(), "+" | "-" | "*" | "/" | "(" | ")" | "c" | "m" | "p" | "i") { return; }
    let v = i.value();
    if k == "-" && v.is_empty() { return; }
    if t.get_attribute("data-was").is_none() { t.set_attribute("data-was", &i.default_value()).ok(); }
    i.set_type("text"); t.set_attribute("inputmode", "decimal").ok(); t.set_attribute("data-calc", "").ok();
    let n = v.chars().count() as u32; let _ = i.set_selection_range(n, n);
}
/// 셈을 끝냄 (Enter · 칸을 떠날 때). 못 읽으면 앞의 값
fn calc_end(t: &Element) {
    let Some(i) = t.dyn_ref::<HtmlInputElement>().filter(|_| t.has_attribute("data-calc")) else { return };
    let was = t.get_attribute("data-was").unwrap_or_default();
    let name = format!("{} {} {}", t.get_attribute("title").unwrap_or_default(), t.get_attribute("aria-label").unwrap_or_default(), t.closest("label").ok().flatten().or(t.parent_element()).and_then(|p| p.text_content()).unwrap_or_default());
    let unit = if name.contains("mm") || name.contains("밀리") { "mm" } else if name.contains("pt") { "pt" } else { "" };
    let old = was.parse::<f64>().unwrap_or(0.0);
    let txt = i.value();
    let g = |n: &str| t.get_attribute(n).and_then(|x| x.parse::<f64>().ok());
    t.remove_attribute("data-calc").ok(); t.remove_attribute("data-was").ok();
    let v = if txt.trim().is_empty() { None } else { match vals::parse_in(&txt, old, unit) { Some(vals::How::To(Some(v))) => Some(v), Some(vals::How::By(d)) => Some(old + d), _ => { toast(wdock::V_BAD); was.parse().ok() } } };
    let v = v.map(|v| { let v = g("min").map(|l| v.max(l)).unwrap_or(v); let v = g("max").map(|h| v.min(h)).unwrap_or(v); if g("step").map(|s| s.fract() != 0.0).unwrap_or(false) { (v * 1000.0).round() / 1000.0 } else { v.round() } });
    i.set_type("number"); i.set_value(&v.map(|v| v.to_string()).unwrap_or_default());
}
fn wire_calc() {
    hub::cap::<web_sys::FocusEvent>("focusin", |e| {
        let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if let Some(i) = t.dyn_ref::<HtmlInputElement>() { if i.type_() == "number" { t.set_attribute("data-was", &i.value()).ok(); } }
        if let Some(p) = t.closest(".ipane.on").ok().flatten() { if !p.id().is_empty() { label(&format!("#{}", p.id())); } else { label(".ipane.on"); } }
    });
    // 셈을 적는 동안에는 반쯤 적은 글을 값으로 넘기지 않음
    hub::cap::<web_sys::Event>("input", |e| if e.target().and_then(|t| t.dyn_into::<Element>().ok()).map(|t| t.has_attribute("data-calc")).unwrap_or(false) { e.stop_immediate_propagation(); });
    hub::cap::<web_sys::Event>("change", |e| if let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) { if t.has_attribute("data-calc") { calc_end(&t); fire(&t, "input"); } });
    hub::cap::<web_sys::FocusEvent>("focusout", |e| if let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) { calc_end(&t); });
}
pub fn fire(t: &Element, ev: &str) { let o = web_sys::EventInit::new(); o.set_bubbles(true); if let Ok(x) = web_sys::Event::new_with_event_init_dict(ev, &o) { let _ = t.dispatch_event(&x); } }

// ───────────────────────── 우클릭 메뉴 글쇠 ─────────────────────────
fn context() -> bool {
    if !acts::on_pages() || acts::covered() || acts::writing().is_some() { return false; }
    if let Some(a) = doc().active_element() { if field(&a) && a.id() != "clIn" { return false; } }
    let Some(b) = q("#board").map(|b| b.get_bounding_client_rect()) else { return false };
    let k = with(|a| { if a.sel.is_none() { a.cur_visible(); } a.sel.clone().filter(|k| a.live(k)) }).flatten();
    let cur = with(|a| a.cur).unwrap_or(0);
    let Some(t) = k.and_then(|k| blk(&k)).or_else(|| sheet_of(cur)) else { return false };
    let r = t.get_bounding_client_rect();
    let cell = has(&t, "blk");
    if r.bottom() < b.top() || r.top() > b.bottom() { into_view(&t); }
    let r = t.get_bounding_client_rect();
    let mid = |a: f64, z: f64, lo: f64, hi: f64| (a.max(lo) + z.min(hi)) / 2.0;
    let (x, y) = if cell { (mid(r.left(), r.right(), b.left(), b.right()), mid(r.top(), r.bottom(), b.top(), b.bottom())) } else { (r.left().max(b.left()) + 3.0, mid(r.top(), r.bottom(), b.top(), b.bottom())) };
    let o = web_sys::MouseEventInit::new(); o.set_bubbles(true); o.set_cancelable(true); o.set_button(2); o.set_client_x(x as i32); o.set_client_y(y as i32);
    CTX.with(|c| c.set(0.0));
    if let Ok(ev) = MouseEvent::new_with_mouse_event_init_dict("contextmenu", &o) { let _ = t.dispatch_event(&ev); }
    menu::first_row();
    CTX.with(|c| c.set(now_ms()));
    menu::is_open()
}

// ───────────────────────── 다음 찾은 곳 ─────────────────────────
fn next_hit(back: bool, first: bool) -> bool {
    if !acts::on_pages() || q("#fdA").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value().is_empty()).unwrap_or(true) { return false; }
    find::list();
    let v = qa("#fdDlg .pcr[data-k]");
    if v.is_empty() { toast("찾는 글이 없습니다"); return true; }
    let n = match HIT.with(|h| h.get()).filter(|_| !first) { None => if back { v.len() - 1 } else { 0 }, Some(i) => if back { (i.min(v.len()) + v.len() - 1) % v.len() } else { (i + 1) % v.len() } };
    HIT.with(|h| h.set(Some(n)));
    he(&v[n]).click();
    toast(&format!("찾은 곳 {} / {} · F3 다음, Shift+F3 앞", n + 1, v.len()));
    true
}

// ───────────────────────── 되돌리기 목록 ─────────────────────────
/// 두 때의 다른 점을 한 줄로
fn what(p: &Value, n: &Value) -> String {
    const N: [(&str, &str); 17] = [("쪽차례", "페이지 차례"), ("add", "칸 더하기"), ("del", "칸 지우기"), ("geo", "자리 · 크기"), ("mm", "자리 · 크기"), ("img", "그림 바꾸기"), ("view", "그림 보이는 범위"), ("rt", "글"), ("txt", "글"), ("lab", "칸 제목"), ("sty", "칸 꾸밈"), ("dat", "표 · 도형"), ("tpl", "칸 모양"), ("pan", "페이지 설정"), ("hd", "머리말"), ("lock", "잠금"), ("도장", "검수 도장")];
    let mut out: Vec<&str> = vec![]; let mut cells: Vec<String> = vec![];
    for (k, name) in N {
        if p[k] == n[k] { continue; }
        // 지운 칸을 더하기 · 더한 칸의 딸린 값은 앞의 말 하나로
        if !out.contains(&name) { out.push(name); }
        if let (Some(a), Some(b)) = (p[k].as_object().or(n[k].as_object()), n[k].as_object().or(p[k].as_object())) { for c in a.keys().chain(b.keys()) { if p[k][c.as_str()] != n[k][c.as_str()] && !cells.contains(c) { cells.push(c.clone()); } } }
    }
    if out.contains(&"칸 더하기") { out = vec!["칸 더하기"]; }
    if out.is_empty() { return "그 밖의 설정".into(); }
    let mut pages: Vec<usize> = cells.iter().filter_map(|c| c.split_once('_')?.0.parse::<usize>().ok()).map(|x| x + 1).collect(); pages.sort(); pages.dedup();
    let at = if pages.is_empty() { String::new() } else { format!(" — {}{}페이지", pages[0], if pages.len() > 1 { format!(" 밖 {}", pages.len() - 1) } else { String::new() }) };
    format!("{}{}", out.join(" · "), at)
}
pub fn undos() {
    const MANY: usize = 30;
    let v: Vec<String> = with(|a| { let mut v: Vec<String> = a.undo.iter().rev().take(MANY).cloned().collect(); v.insert(0, serde_json::to_string(&a.s).unwrap_or_default()); v }).unwrap_or_default();
    if v.len() < 2 { toast("되돌릴 것이 없습니다"); return; }
    let d = q("#unDlg").or_else(|| {
        let d = create("div", "bld"); d.set_id("unDlg"); doc().body()?.append_child(&d).ok()?;
        listen::<MouseEvent>(&d, "click", None, |e| {
            let t = e.target();
            let n: usize = closest(&t, ".unr").and_then(|r| data(&r, "n").parse().ok()).unwrap_or(0);
            if n == 0 && closest(&t, ".bclose").is_none() && closest(&t, ".bwin").is_some() { return; }
            if let Some(d) = q("#unDlg") { cls(&d, "on", false); }
            if n > 0 { for _ in 0..n { undo(); } toast(&format!("{}단계를 되돌렸습니다 (Ctrl+Y로 다시)", n)); }
        });
        Some(d)
    });
    let Some(d) = d else { return };
    let mut h = String::new();
    let mut next: Value = serde_json::from_str(&v[0]).unwrap_or(Value::Null);
    for (i, s) in v.iter().enumerate().skip(1) {
        let p: Value = serde_json::from_str(s).unwrap_or(Value::Null);
        h += &format!(r#"<div class="unr" tabindex="{}" role="button" data-n="{}"><b>{}</b><span>{}</span></div>"#, if i == 1 { "0" } else { "-1" }, i, if i == 1 { "방금".to_string() } else { format!("{}번 앞", i - 1) }, esc(&what(&p, &next)));
        next = p;
    }
    d.set_inner_html(&format!(r#"<div class="bwin" role="dialog"><div class="bh"><b>되돌리기 목록</b><span class="sp"></span><button class="bclose" type="button">닫기</button></div><p class="mut">고른 줄까지 한 번에 되돌립니다. 위가 가장 최근입니다.</p><div class="howb">{}</div></div>"#, h));
    cls(&d, "on", true);
    if let Ok(Some(f)) = d.query_selector(".unr") { let _ = he(&f).focus(); }
}

// ───────────────────────── 받는 곳 (단축키보다 먼저) ─────────────────────────
fn on(e: &KeyboardEvent) {
    if !e.is_trusted() { return; }
    if e.key() != "Alt" { menu::alt_used(); }
    if keyset::on_key(e) { return; }
    let eat = || { e.prevent_default(); e.stop_immediate_propagation(); };
    let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let k = e.key();
    if menu::is_open() { return; }
    if !acts::covered() && !matches!(k.as_str(), "Shift" | "Control" | "Alt" | "Meta") { WANT.with(|w| *w.borrow_mut() = None); }
    if k == "ContextMenu" || k == "F10" && e.shift_key() { if context() { eat(); } return; }
    if t.id() == "fdA" && k == "Enter" && !e.is_composing() && !e.ctrl_key() { if next_hit(false, true) { eat(); } return; }
    if k == "F3" && !e.ctrl_key() && !e.alt_key() && (!acts::covered() || q("#fdDlg.on").is_some()) { if next_hit(e.shift_key(), false) { eat(); } return; }
    if acts::covered() { calc_key(e, &t); return; }
    if on_rows(e, &t) || on_group(e, &t) || on_table(e, &t) { eat(); return; }
    // AI와 대화: 빈 칸에서 ↑ = 앞서 보낸 말
    if t.id() == "chIn" && k == "ArrowUp" && !e.is_composing() {
        if let Some(i) = t.dyn_ref::<web_sys::HtmlTextAreaElement>().filter(|i| i.value().is_empty()) { if let Some(m) = qa("#chatPane .me").last().and_then(|m| m.text_content()) { i.set_value(m.trim()); eat(); } }
        return;
    }
    calc_key(e, &t);
}
pub fn wire_first() {
    if vq::print_win() { return; }
    keyset::wire();
    hub::cap::<KeyboardEvent>("keydown", |e| on(&e));
    // 메뉴 글쇠를 떼면 윈도우가 한 번 더 보내는 것
    hub::cap::<MouseEvent>("contextmenu", |e| if e.is_trusted() && now_ms() - CTX.with(|c| c.get()) < 600.0 && menu::is_open() { e.prevent_default(); e.stop_immediate_propagation(); });
    hub::cap::<web_sys::Event>("input", |e| if closest(&e.target(), "#fdA").is_some() { HIT.with(|h| h.set(None)); });
    wire_calc();
}
#[cfg(test)]
mod t {
    #[test] fn says_what() {
        let a = serde_json::json!({"geo": {"2_1": [1, 1, 1, 1]}, "txt": {}, "del": {}});
        let mut b = a.clone(); b["geo"]["2_1"] = serde_json::json!([2, 1, 1, 1]);
        assert_eq!(super::what(&a, &b), "자리 · 크기 — 3페이지");
        let mut c = b.clone(); c["txt"]["4_0"] = serde_json::json!("가"); assert_eq!(super::what(&b, &c), "글 — 5페이지");
        assert_eq!(super::what(&a, &a), "그 밖의 설정");
    }
}
