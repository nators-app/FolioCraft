//! v2.6.21 메뉴바 — 작가 12-24: 「첫 줄 메뉴바(파일 · 편집 · 수정 …)」. 줄과 이름은 v9/PAS_메뉴표.txt, 하는 일은 acts.rs
//! - 마우스: 누르면 펼침, 펼친 채 옆으로 옮기면 바뀜, 하위 메뉴로 비스듬히 가는 동안은 옆 줄로 새지 않음
//! - 글쇠: 왼쪽 Alt 톡 또는 F10 = 메뉴 이름으로, Alt+글자 = 그 메뉴. 오른쪽 Alt는 한/영 글쇠라 쓰지 않음
//! - 글을 쓰는 중에 메뉴를 열어도 커서와 고른 글이 그대로 남음 (메뉴가 포커스를 가져가지 않음)
use super::*;
use pas_core::menutab::{self as mt, Item};
use std::cell::Cell;

/// 화면에 그린 줄 하나
#[derive(Clone)]
enum Row { Sub(&'static str, Vec<Item>), Act(&'static str), Tab(String), Mine(String), Do(String) }
struct Lv { el: Element, rows: Vec<Row>, cur: Option<usize>, from: Element }
thread_local! {
    static ST: RefCell<Vec<Lv>> = const { RefCell::new(Vec::new()) };
    /// 펼친 메뉴 (보이는 이름 가운데 몇 번째) · 글쇠로 이름 줄에 와 있는지
    static TOP: Cell<Option<usize>> = const { Cell::new(None) };
    static KEYS: Cell<bool> = const { Cell::new(false) };
    static TIMER: Cell<i32> = const { Cell::new(0) };
    static LAST: Cell<Option<(f64, f64)>> = const { Cell::new(None) };
    /// Alt를 톡 누르는 중 · 마우스 단추를 누르고 있는지
    static ALT: Cell<bool> = const { Cell::new(false) };
    static HELD: Cell<bool> = const { Cell::new(false) };
    /// 메뉴 줄을 고른 때 — 바로 뒤에 오는 mouseup · click이 밑에 있던 칸으로 새지 않게 삼킴
    static EAT: Cell<f64> = const { Cell::new(0.0) };
    /// 오른쪽 클릭 메뉴를 열 때 페이지 화면이 굴러가 있던 자리
    static SCR: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
}
fn names() -> Vec<Element> { qa("#mbar .mt").into_iter().filter(|e| !e.has_attribute("hidden")).collect() }
pub fn is_open() -> bool { ST.with(|s| !s.borrow().is_empty()) }
fn active() -> bool { is_open() || KEYS.with(|k| k.get()) }
fn depth() -> usize { ST.with(|s| s.borrow().len()) }
fn el_at(lv: usize) -> Option<Element> { ST.with(|s| s.borrow().get(lv).map(|m| m.el.clone())) }
fn from_at(lv: usize) -> Option<Element> { ST.with(|s| s.borrow().get(lv).map(|m| m.from.clone())) }
fn cur_at(lv: usize) -> Option<usize> { ST.with(|s| s.borrow().get(lv).and_then(|m| m.cur)) }
fn row_at(lv: usize, n: usize) -> Option<Row> { ST.with(|s| s.borrow().get(lv).and_then(|m| m.rows.get(n).cloned())) }
fn row_el(lv: usize, n: usize) -> Option<Element> { el_at(lv)?.query_selector(&format!(".mi[data-n=\"{}\"]", n)).ok().flatten() }
fn no_timer() { let t = TIMER.with(|t| t.replace(0)); if t != 0 { win().clear_timeout_with_handle(t); } }
fn soon(ms: i32, f: impl FnOnce() + 'static) {
    no_timer();
    let c = Closure::once_into_js(move || { TIMER.with(|t| t.set(0)); f(); });
    if let Ok(id) = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), ms) { TIMER.with(|t| t.set(id)); }
}

// ───────────────────────── 그리기 ─────────────────────────
fn build(items: &[Item], label: &str, lv: usize) -> (Element, Vec<Row>) {
    let t = acts::table();
    let (mut rows, mut h) = (vec![], String::new());
    let lt = |r: &str| t.letter(r).map(|c| format!(r#" data-lt="{0}" aria-keyshortcuts="{0}""#, c)).unwrap_or_default();
    let mi = |rows: &mut Vec<Row>, r: Row, role: &str, more: &str, mark: &str, name: &str, end: &str, off: bool| {
        let l = match &r { Row::Act(id) => t.letter(id), Row::Sub(n, _) => t.letter(n), _ => None }.map(|c| format!(r#" data-l="{}""#, c)).unwrap_or_default();
        let n = rows.len(); rows.push(r);
        format!(r#"<div class="mi{}" id="mi{}_{}" data-n="{}" role="{}"{}{}><span class="mk">{}</span><span class="nm"{}>{}</span>{}</div>"#, if off { " off" } else { "" }, lv, n, n, role, more, if off { r#" aria-disabled="true""# } else { "" }, mark, l, esc(name), end)
    };
    for i in items {
        match i {
            Item::Line => h += r#"<div class="ms" role="separator"></div>"#,
            Item::Sub(n, v) => h += &mi(&mut rows, Row::Sub(n, v.clone()), "menuitem", &format!(r#" aria-haspopup="menu" aria-expanded="false"{}"#, lt(n)), "", n, &format!(r#"<span class="ar">{}</span>"#, look::svg("chevr")), false),
            Item::Act(id) => {
                let Some(a) = t.act(id) else { continue };
                let (w, on) = (acts::why(a), acts::marked(a));
                let one = a.mark.map(|m| m.0).unwrap_or(false);
                let mark = match on { Some(true) => if one { r#"<i class="dot"></i>"#.to_string() } else { look::svg("tick") }, _ => if a.icon.is_empty() { String::new() } else { look::svg(a.icon) } };
                let tip = if w.is_empty() { acts::desc(a) } else { w.to_string() };
                let more = format!(r#"{}{}{} data-act-id="{}""#, lt(id), on.map(|o| format!(r#" aria-checked="{}""#, o)).unwrap_or_default(), if tip.is_empty() { String::new() } else { format!(r#" data-tip="{} — {}""#, esc(a.label()), esc(&tip)) }, a.id);
                let key = a.keys.first().map(|k| format!("<kbd>{}</kbd>", esc(k.k))).unwrap_or_default();
                h += &mi(&mut rows, Row::Act(id), if on.is_none() { "menuitem" } else if one { "menuitemradio" } else { "menuitemcheckbox" }, &more, &if on == Some(true) { format!(r#"<b class="ck">{}</b>"#, mark) } else { mark }, a.name, &key, !w.is_empty());
            }
            Item::Slot(s) => for (key, n, on) in cx::rows(s) {
                h += &mi(&mut rows, Row::Do(key.clone()), "menuitem", &format!(r#" data-do="{}""#, esc(&key)), if on { r#"<b class="ck"><i class="dot"></i></b>"# } else { "" }, &n, "", false);
            },
            Item::Mine => for (n, on) in acts::mine() {
                h += &mi(&mut rows, Row::Mine(n.clone()), "menuitemradio", &format!(r#" aria-checked="{}""#, on), if on { r#"<b class="ck"><i class="dot"></i></b>"# } else { "" }, &n, "", false);
            },
            Item::Tabs => for b in qa("#tabs .tab") {
                if he(&b).offset_parent().is_none() { continue; }
                let on = has(&b, "on");
                let n = b.query_selector("small").ok().flatten().and_then(|s| s.text_content()).unwrap_or_default();
                let full = b.text_content().unwrap_or_default();
                let name = full.strip_suffix(n.as_str()).unwrap_or(&full).trim().to_string();
                h += &mi(&mut rows, Row::Tab(data(&b, "tab")), "menuitemradio", &format!(r#" aria-checked="{}""#, on), if on { r#"<b class="ck"><i class="dot"></i></b>"# } else { "" }, &name, &if n.is_empty() { String::new() } else { format!("<kbd>{}페이지</kbd>", esc(&n)) }, false);
            }
        }
    }
    let el = create("div", "mn");
    el.set_attribute("role", "menu").ok(); el.set_attribute("aria-label", label).ok();
    el.set_inner_html(&h);
    (el, rows)
}
/// 화면 안에 들어오게 놓음 (자리는 화면 값, 적는 값은 표시줄 배율로 나눔)
fn place(el: &Element, r: &web_sys::DomRect, side: bool) {
    let z = view::uiz();
    // 딸린 메뉴는 앞 메뉴가 있는 창에
    match on_body("mn").pop().or_else(|| q("body>.mn")).filter(|_| side) { Some(m) => detach::home(el, &m), None => if let Some(b) = doc().body() { b.append_child(el).ok(); } }
    let (w, h) = detach::size_at(el);
    let put = |k: &str, v: f64| css(el, k, &format!("{:.1}px", v / z));
    let (x, y);
    if side {
        put("max-height", h - 12.0);
        let e = el.get_bounding_client_rect();
        let mut l = r.right() - 3.0;
        if l + e.width() > w - 6.0 { l = r.left() - e.width() + 3.0; }
        if l < 6.0 { l = (w - 6.0 - e.width()).max(6.0); }
        x = l; y = (r.top() - 5.0).min(h - 6.0 - e.height()).max(6.0);
    } else {
        y = r.bottom() + 1.0;
        put("max-height", (h - y - 6.0).max(80.0));
        x = r.left().min(w - 6.0 - el.get_bounding_client_rect().width()).max(6.0);
    }
    css(el, "left", &format!("{:.1}px", x)); css(el, "top", &format!("{:.1}px", y));
}
/// 마우스 자리에 놓음 (오른쪽 클릭 메뉴). 오른쪽 · 아래에 자리가 모자라면 왼쪽 · 위로
fn place_at(el: &Element, x: f64, y: f64) {
    if let Some(b) = detach::here() { b.append_child(el).ok(); }
    let (z, (w, h)) = (view::uiz(), detach::size_at(el));
    css(el, "max-height", &format!("{:.1}px", (h - 12.0) / z));
    let e = el.get_bounding_client_rect();
    let l = if x + e.width() > w - 6.0 { (x - e.width()).max(6.0) } else { x };
    css(el, "left", &format!("{:.1}px", l)); css(el, "top", &format!("{:.1}px", y.min(h - 6.0 - e.height()).max(6.0)));
}
/// 메뉴바 밖에서 여는 메뉴 (오른쪽 클릭 · 목록의 작은 메뉴). 머리 줄에 이름과 색, 그 아래는 메뉴바와 똑같이 움직임
pub fn open_at(x: f64, y: f64, items: &[Item], name: &str, small: &str, color: &str, dark: &str) {
    no_timer(); look::hide_tip(); pop_to(0); TOP.with(|t| t.set(None));
    let (el, rows) = build(items, name, 0);
    cls(&el, "cxm", true); cls(&el, "cx0", true);
    el.set_attribute("style", &format!("--zl:{};--zd:{}", color, dark)).ok();
    let _ = el.insert_adjacent_html("afterbegin", &format!(r#"<div class="mh" role="presentation"><i></i><b>{}</b><small>{}</small></div>"#, esc(name), esc(small)));
    place_at(&el, x, y);
    LAST.with(|l| l.set(Some((x, y))));
    SCR.with(|s| s.set(scrolled()));
    ST.with(|s| s.borrow_mut().push(Lv { el, rows, cur: None, from: create("i", "") }));
}
/// Alt와 함께 누른 글쇠를 다른 곳에서 먼저 씀 (Alt만 톡 누른 것이 아님)
pub fn alt_used() { ALT.with(|a| a.set(false)); }
/// 글쇠로 편 메뉴: 첫 줄에 섬
pub fn first_row() { if is_open() { set_cur(0, 0, true); } }
/// 페이지 화면이 굴러간 자리
fn scrolled() -> (i32, i32) { q("#board").map(|b| (b.scroll_left(), b.scroll_top())).unwrap_or((0, 0)) }
/// 메뉴 줄의 설명 풍선 자리: 줄의 오른쪽, 자리가 없으면 왼쪽
pub fn tip_at(r: &web_sys::DomRect, w: f64, vw: f64) -> (f64, f64) {
    let x = r.right() + 8.0;
    let x = if x + w <= vw - 6.0 { x } else { r.left() - w - 8.0 };
    if x < 6.0 { (r.left().max(6.0), r.bottom() + 6.0) } else { (x, r.top()) }
}
fn push(items: &[Item], label: &str, from: &Element, side: bool) {
    let (el, rows) = build(items, label, depth());
    if TOP.with(|t| t.get()).is_none() { cls(&el, "cxm", true); } // 오른쪽 클릭 메뉴에서 펴진 것
    place(&el, &from.get_bounding_client_rect(), side);
    cls(from, "open", true); from.set_attribute("aria-expanded", "true").ok();
    ST.with(|s| s.borrow_mut().push(Lv { el, rows, cur: None, from: from.clone() }));
}
fn pop_to(n: usize) {
    let any = depth() > 0;
    while depth() > n {
        let Some(m) = ST.with(|s| s.borrow_mut().pop()) else { break };
        cls(&m.from, "open", false); m.from.set_attribute("aria-expanded", "false").ok();
        m.el.remove();
    }
    if n == 0 && any { cx::gone(); }
}
fn open_top(i: usize, first: bool) {
    no_timer(); look::hide_tip(); bar::close_more(); acts::close_pops(""); pop_to(0);
    let v = names();
    let Some(b) = v.get(i % v.len().max(1)).cloned() else { return };
    TOP.with(|t| t.set(Some(i % v.len())));
    for e in &v { cls(e, "on", *e == b); cls(e, "cur", false); }
    let (t, no) = (acts::table(), acts::missing());
    if b.has_attribute("data-all") {
        // 자리가 모자라 숨은 메뉴들
        let hid: Vec<Item> = qa("#mbar .mt[hidden]").iter().filter_map(|e| t.menus.get(data(e, "i").parse::<usize>().ok()?)).map(|m| Item::Sub(m.name, mt::tidy(m.items.clone(), &no))).collect();
        push(&hid, "메뉴", &b, false);
    } else if let Some(m) = data(&b, "i").parse::<usize>().ok().and_then(|n| t.menus.get(n)) { push(&mt::tidy(m.items.clone(), &no), m.name, &b, false); }
    if first { step(1); }
}
pub fn close() {
    if !active() { return; }
    no_timer(); look::hide_tip(); pop_to(0);
    TOP.with(|t| t.set(None)); KEYS.with(|k| k.set(false));
    if let Some(b) = q("#mbar") { cls(&b, "keys", false); b.remove_attribute("aria-activedescendant").ok(); }
    for e in qa("#mbar .mt") { cls(&e, "on", false); cls(&e, "cur", false); }
    if doc().active_element().map(|e| e.id() == "mbar").unwrap_or(false) { if let Some(b) = q("#mbar") { let _ = he(&b).blur(); } }
    cline::focus();
}
fn set_cur(lv: usize, n: usize, kbd: bool) {
    if cur_at(lv) == Some(n) && !kbd { return; }
    let Some(m) = el_at(lv) else { return };
    if let Ok(Some(o)) = m.query_selector(".mi.cur") { cls(&o, "cur", false); }
    ST.with(|s| if let Some(m) = s.borrow_mut().get_mut(lv) { m.cur = Some(n); });
    let Some(e) = row_el(lv, n) else { return };
    cls(&e, "cur", true);
    if let Some(b) = q("#mbar") { b.set_attribute("aria-activedescendant", &e.id()).ok(); }
    if !kbd { return; }
    // 메뉴 상자 안에서만 굴림
    let (r, mr, z) = (e.get_bounding_client_rect(), m.get_bounding_client_rect(), view::uiz());
    if r.top() < mr.top() + 4.0 { m.set_scroll_top(m.scroll_top() - ((mr.top() + 5.0 - r.top()) / z).ceil() as i32); }
    if r.bottom() > mr.bottom() - 4.0 { m.set_scroll_top(m.scroll_top() + ((r.bottom() - mr.bottom() + 5.0) / z).ceil() as i32); }
    look::hide_tip();
    if e.has_attribute("data-tip") { soon(500, move || if e.is_connected() && has(&e, "cur") { look::show_tip(e) }); }
}
fn open_sub(lv: usize, n: usize, first: bool) -> bool {
    let (Some(Row::Sub(name, items)), Some(e)) = (row_at(lv, n), row_el(lv, n)) else { return false };
    if from_at(lv + 1).as_ref() != Some(&e) { pop_to(lv + 1); push(&items, name, &e, true); }
    if first { step(1); }
    true
}
fn len_at(lv: usize) -> usize { ST.with(|s| s.borrow().get(lv).map(|m| m.rows.len()).unwrap_or(0)) }
fn step(d: i32) {
    let Some(lv) = depth().checked_sub(1) else { return };
    let n = len_at(lv);
    if n == 0 { return; }
    let k = match cur_at(lv) { None => if d > 0 { 0 } else { n - 1 }, Some(c) => if d > 0 { (c + 1) % n } else { (c + n - 1) % n } };
    set_cur(lv, k, true);
}
fn fire(lv: usize, n: usize) {
    match row_at(lv, n) {
        Some(Row::Sub(..)) => { open_sub(lv, n, true); }
        Some(Row::Tab(t)) => { close(); info::show_tab(&t); }
        Some(Row::Do(k)) => { let c = cx::now(); close(); if autolist::pick(&k) {} else if k.starts_with("ly:") { edit::act(&k); } else if let Some(c) = c { cx::pick(&c, &k); } }
        Some(Row::Mine(n)) => { close(); edit::act(&format!("dock:mine:{}", n)); }
        Some(Row::Act(id)) => {
            let t = acts::table();
            let Some(a) = t.act(id) else { return };
            let w = acts::why(a);
            if !w.is_empty() { toast(w); return; } // 메뉴는 그대로 두고 까닭만
            let c = cx::now();
            close();
            match c { Some(c) => cx::run(&c, id), None => acts::run(id) }
        }
        None => {}
    }
}
/// 편 메뉴에서 그 글자가 적힌 줄을 함
fn lettered(lv: usize, c: char) -> bool {
    let Some(n) = (0..len_at(lv)).find(|n| row_el(lv, *n).map(|e| data(&e, "lt") == c.to_string()).unwrap_or(false)) else { return false };
    set_cur(lv, n, true);
    fire(lv, n);
    true
}
fn on_bar(i: usize) {
    bar::close_more(); KEYS.with(|k| k.set(true));
    if let Some(b) = q("#mbar") {
        cls(&b, "keys", true);
        if acts::writing().is_none() { let o = web_sys::FocusOptions::new(); o.set_prevent_scroll(true); let _ = he(&b).focus_with_options(&o); }
    }
    for (k, e) in names().iter().enumerate() { cls(e, "cur", k == i); }
}

// ───────────────────────── 마우스 ─────────────────────────
/// 앞 자리에서 하위 메뉴의 두 모서리로 이은 세모 안에 있으면 그쪽으로 가는 중
fn toward(p: (f64, f64), q: (f64, f64), r: [f64; 4]) -> bool {
    let ex = if r[0] >= p.0 - 2.0 { r[0] } else { r[2] };
    let s = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| (a.0 - c.0) * (b.1 - c.1) - (b.0 - c.0) * (a.1 - c.1);
    let (b, c) = ((ex, r[1] - 8.0), (ex, r[3] + 8.0));
    let d = [s(q, p, b), s(q, b, c), s(q, c, p)];
    !(d.iter().any(|x| *x < 0.0) && d.iter().any(|x| *x > 0.0)) && (q.0 - p.0).abs() > 0.0
}
fn row_of(t: &Option<web_sys::EventTarget>) -> Option<(usize, usize, Element)> {
    let e = closest(t, ".mn .mi")?;
    let m = e.parent_element()?;
    let lv = ST.with(|s| s.borrow().iter().position(|x| x.el == m))?;
    Some((lv, data(&e, "n").parse().ok()?, e))
}
fn moved(e: &PointerEvent) {
    if e.buttons() != 0 { ALT.with(|a| a.set(false)); }
    if !is_open() { return; }
    let q_ = (e.client_x() as f64, e.client_y() as f64);
    let last = LAST.with(|l| l.replace(Some(q_)));
    let t = e.target();
    if let (Some(b), Some(i)) = (closest(&t, "#mbar .mt"), TOP.with(|t| t.get())) {
        if let Some(n) = names().iter().position(|x| *x == b) { if n != i { open_top(n, false); } }
        return;
    }
    let Some((lv, n, it)) = row_of(&t) else { return };
    if let (Some(sub), Some(from)) = (el_at(lv + 1), from_at(lv + 1)) {
        if from != it {
            let r = sub.get_bounding_client_rect();
            if last.map(|p| toward(p, q_, [r.left(), r.top(), r.right(), r.bottom()])).unwrap_or(false) {
                // 가다가 멈추면 그 줄로
                soon(280, move || if it.is_connected() && it.matches(":hover").unwrap_or(false) { pop_to(lv + 1); set_cur(lv, n, false); open_sub(lv, n, false); });
                return;
            }
            no_timer(); pop_to(lv + 1);
        }
    }
    if cur_at(lv) != Some(n) {
        set_cur(lv, n, false);
        no_timer();
        if matches!(row_at(lv, n), Some(Row::Sub(..))) { soon(110, move || if cur_at(lv) == Some(n) { open_sub(lv, n, false); }); }
    }
}

// ───────────────────────── 글쇠 ─────────────────────────
fn key(e: &KeyboardEvent) -> bool {
    let use_it = || { e.prevent_default(); e.stop_immediate_propagation(); true };
    let (k, code) = (e.key(), e.code());
    let ctrl = e.ctrl_key() || e.meta_key();
    if k == "Alt" {
        if !e.is_trusted() { return false; }
        if code == "AltLeft" && !e.repeat() && !ctrl && !e.shift_key() && !HELD.with(|h| h.get()) { ALT.with(|a| a.set(true)); }
        if code == "AltLeft" { e.prevent_default(); }
        return false;
    }
    ALT.with(|a| a.set(false));
    if acts::covered() { return false; }
    let t = acts::table();
    let letter = code.strip_prefix("Key").and_then(|c| c.chars().next());
    let top_of = |c: char| t.menus.iter().position(|m| m.key == c).map(|i| { let v = names(); v.iter().position(|b| data(b, "i") == i.to_string()).unwrap_or(v.len().saturating_sub(1)) });
    if k == "F10" && !e.shift_key() && !ctrl { if active() { close(); } else { on_bar(0); } return use_it(); }
    if e.is_trusted() && e.alt_key() && !ctrl && !e.shift_key() { if let Some(i) = letter.and_then(top_of) { open_top(i, true); return use_it(); } }
    if !active() { return false; }
    let n = names().len().max(1);
    if !is_open() {
        let c = names().iter().position(|b| has(b, "cur")).unwrap_or(0);
        match k.as_str() {
            "ArrowRight" => on_bar((c + 1) % n), "ArrowLeft" => on_bar((c + n - 1) % n),
            "ArrowDown" | "ArrowUp" | "Enter" | " " => open_top(c, true),
            _ => match letter.filter(|_| !ctrl).and_then(top_of) { Some(i) => open_top(i, true), None => close() },
        }
        return use_it();
    }
    let lv = depth() - 1;
    let cur = cur_at(lv);
    let top = TOP.with(|t| t.get());
    match k.as_str() {
        "ArrowDown" => step(1), "ArrowUp" => step(-1),
        "Home" => set_cur(lv, 0, true), "End" => set_cur(lv, len_at(lv).saturating_sub(1), true),
        "ArrowRight" => if !cur.map(|c| open_sub(lv, c, true)).unwrap_or(false) { if let Some(i) = top { open_top((i + 1) % n, true); } },
        "ArrowLeft" => if lv > 0 { pop_to(lv); if let Some(c) = cur_at(lv - 1) { set_cur(lv - 1, c, true); } } else if let Some(i) = top { open_top((i + n - 1) % n, true); },
        "Enter" | " " => if let Some(c) = cur { fire(lv, c); },
        "Escape" => if lv > 0 { pop_to(lv); if let Some(c) = cur_at(lv - 1) { set_cur(lv - 1, c, true); } } else { let i = top; close(); if let Some(i) = i { on_bar(i); } },
        "Tab" => close(),
        // 줄에 적힌 글자 (새로 만들기(N))
        _ if !ctrl && letter.map(|c| lettered(lv, c)).unwrap_or(false) => {}
        _ if !ctrl && !e.is_composing() => { let v: Vec<String> = (0..len_at(lv)).map(|i| row_el(lv, i).and_then(|r| r.query_selector(".nm").ok().flatten()).and_then(|n| n.text_content()).unwrap_or_default()).collect(); if let Some(i) = keys::jump(&v, cur, e) { set_cur(lv, i, true); } }
        _ => {}
    }
    use_it()
}

/// 글쇠는 다른 어떤 듣기보다 먼저 받아야 하므로 맨 처음에 붙임 (화면이 다 되기 전에는 메뉴가 없어 그냥 지나감)
pub fn wire_keys() {
    if super::vq::print_win() { return; }
    hub::cap::<KeyboardEvent>("keydown", |e| { if q("#mbar").is_none() || key(&e) { return; } acts::on_key(&e); });
    hub::cap::<KeyboardEvent>("keyup", |e| {
        if e.key() != "Alt" || !ALT.with(|a| a.replace(false)) || q("#mbar").is_none() || acts::covered() { return; }
        e.prevent_default();
        if active() { close(); } else { on_bar(0); }
    });
    hub::cap::<PointerEvent>("pointerdown", |e| {
        ALT.with(|a| a.set(false)); HELD.with(|h| h.set(true));
        EAT.with(|x| x.set(0.0)); // 새로 누른 것은 삼키지 않음
        let t = e.target();
        if closest(&t, ".mn").is_some() { e.stop_immediate_propagation(); return; }
        if let Some(b) = closest(&t, "#mbar .mt") {
            e.stop_immediate_propagation();
            if e.button() != 0 { return; }
            let i = names().iter().position(|x| *x == b).unwrap_or(0);
            if TOP.with(|t| t.get()) == Some(i) { close(); } else { open_top(i, false); }
        } // 다른 곳을 눌러 닫는 것은 away.rs 한 곳에서
    });
    // 메뉴를 누를 때 포커스가 옮겨 가지 않게 (쓰던 글의 커서 · 고른 글이 남음)
    hub::cap::<MouseEvent>("mousedown", |e| { if closest(&e.target(), "#mbar, .mn").is_some() { e.prevent_default(); e.stop_immediate_propagation(); } });
    hub::cap::<PointerEvent>("pointermove", |e| moved(&e));
    for ev in ["pointerup", "pointercancel"] { hub::cap::<PointerEvent>(ev, move |e| {
        HELD.with(|h| h.set(false));
        if !is_open() { return; }
        if closest(&e.target(), "#mbar, .mn").is_some() { e.stop_immediate_propagation(); }
        if ev == "pointerup" && e.button() == 0 { if let Some((lv, n, _)) = row_of(&e.target()) { fire(lv, n); EAT.with(|x| x.set(now_ms())); } }
    }); }
    // 줄을 고른 뒤 따라오는 mouseup · click은 삼킴. 때는 일을 마친 뒤부터 잼 (400ms 넘게 걸린 일 뒤에 메뉴 아래의 페이지가 눌리던 것)
    for ev in ["mouseup", "click"] { hub::cap::<MouseEvent>(ev, move |e| { if e.is_trusted() && now_ms() - EAT.with(|x| x.get()) < 400.0 { if ev == "click" { EAT.with(|x| x.set(0.0)); } e.prevent_default(); e.stop_immediate_propagation(); } }); }
    for ev in ["click", "contextmenu", "dblclick"] { hub::cap::<MouseEvent>(ev, |e| { if closest(&e.target(), "#mbar, .mn").is_some() { e.stop_immediate_propagation(); if e.type_() == "contextmenu" { e.prevent_default(); } } }); }
    hub::cap::<WheelEvent>("wheel", |e| { ALT.with(|a| a.set(false)); if is_open() && closest(&e.target(), ".mn").is_none() { close(); } });
    // 오른쪽 클릭 메뉴는 누른 자리의 것이라 페이지가 (글쇠 · 스크롤 막대로) 굴러가면 닫음
    hub::cap::<web_sys::Event>("scroll", |e| if cx::now().is_some() && closest(&e.target(), ".mn").is_none() { let (a, b) = (SCR.with(|s| s.get()), scrolled()); if (a.0 - b.0).abs() + (a.1 - b.1).abs() > 2 { close(); } });
    listen::<web_sys::Event>(win().as_ref(), "blur", None, |_| { ALT.with(|a| a.set(false)); HELD.with(|h| h.set(false)); close(); });
    listen::<web_sys::Event>(win().as_ref(), "resize", None, |_| close());
}
/// 메뉴 이름 줄 놓기
pub fn wire() {
    let Some(h) = q("header.top") else { return };
    let b = create("div", ""); b.set_id("mbar");
    b.set_attribute("role", "menubar").ok(); b.set_attribute("aria-label", "메뉴").ok(); b.set_attribute("tabindex", "-1").ok();
    let mut s: String = acts::table().menus.iter().enumerate().map(|(i, m)| format!(r#"<button type="button" class="mt" role="menuitem" aria-haspopup="menu" aria-expanded="false" tabindex="-1" data-i="{}">{}<i>{}</i></button>"#, i, esc(m.name), m.key)).collect();
    s += r#"<button type="button" class="mt" role="menuitem" aria-haspopup="menu" tabindex="-1" data-all="1" aria-label="나머지 메뉴" hidden>…</button><span class="mdoc"></span>"#;
    b.set_inner_html(&s);
    h.insert_before(&b, h.first_child().as_ref()).ok();
    // 문서 이름 · 손본 칸 수는 메뉴 줄 오른쪽으로
    if let Some(d) = b.query_selector(".mdoc").ok().flatten() { for id in ["#cnt", "#baseNm", "#docNm"] { if let Some(e) = q(id) { d.append_child(&e).ok(); } } }
}
/// 이름이 넘치면 뒤쪽부터 「…」 안으로 (문서 이름은 남는 자리만 씀)
pub fn fit() {
    let Some(b) = q("#mbar") else { return };
    let v = qa("#mbar .mt:not([data-all])");
    let Some(all) = q("#mbar .mt[data-all]") else { return };
    for e in &v { e.remove_attribute("hidden").ok(); }
    all.set_attribute("hidden", "").ok();
    let over = || names().last().map(|e| e.get_bounding_client_rect().right() > b.get_bounding_client_rect().right() - 4.0).unwrap_or(false);
    if !over() { return; }
    all.remove_attribute("hidden").ok();
    for e in v.iter().skip(1).rev() { if !over() { break; } e.set_attribute("hidden", "").ok(); }
}
#[cfg(test)]
mod t {
    #[test] fn triangle() {
        let r = [200.0, 50.0, 400.0, 300.0];
        assert!(super::toward((100.0, 100.0), (110.0, 108.0), r)); // 오른쪽 아래로 비스듬히
        assert!(!super::toward((100.0, 100.0), (100.0, 130.0), r)); // 곧장 아래 줄로
        assert!(!super::toward((100.0, 100.0), (90.0, 104.0), r));
    }
}
