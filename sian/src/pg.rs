//! v2.6.14 페이지 차례(넣기 · 복제 · 빼기 · 옮기기 · 이름) · 문서 바꿔 열기 · HTML 들여오기
//! 바탕이 바뀌는 일이라 본체(web.rs /api/open)가 문서를 굳혀 새 이름으로 저장하고 화면을 다시 만듦. 앞 문서는 그대로 남음
use super::*;
use super::words as w;

/// 한 줄: 원래 쪽(새 페이지면 모양을 이어받을 쪽), 새 페이지인가, 복제인가, 이름, 묶음
#[derive(Clone)]
/// src = 저장 문서에서 몇 번째 (본체가 이 번호로 고침), at = 지금 화면 배치표에서 몇 번째
pub(super) struct Row { pub(super) src: usize, pub(super) at: usize, pub(super) blank: bool, dup: bool, pub(super) name: String, pub(super) grp: String }
thread_local! { static ROWS: RefCell<Vec<Row>> = const { RefCell::new(Vec::new()) }; static FROM: RefCell<Option<usize>> = const { RefCell::new(None) }; }

pub fn server() -> bool { Reflect::get(&win(), &"__pasBridge".into()).and_then(|b| Reflect::get(&b, &"server".into())).map(|v| v.is_truthy()).unwrap_or(false) }
fn ss() -> Option<web_sys::Storage> { win().session_storage().ok().flatten() }
/// 지금 페이지들을 저장 문서의 차례로 (묶음 순서를 바꾸거나 지웠으면 화면 배치표 번호와 다름)
pub(super) fn first() -> Vec<Row> {
    with(|a| {
        // 이름 · 묶음만 있으면 되므로 칸까지 담은 배치표를 짓지 않음 (페이지가 많을 때)
        let mut o = pgl::thin(&a.plan);
        if let Some(o) = o.as_object_mut() { bundle::reorder_plan(o); }
        let pages = o["쪽"].as_array().cloned().unwrap_or_default();
        let n = a.plan["쪽"].as_array().map(|p| p.len()).unwrap_or(0);
        pages.iter().zip(bundle::saved_order(n)).enumerate().map(|(i, (p, at))| Row { src: i, at, blank: false, dup: false, name: sv(&p["이름"]), grp: sv(&p["묶음"]) }).collect()
    }).unwrap_or_default()
}
/// AI 제안의 「쪽.차례」를 지금 저장하면 될 문서에 맞춰 봄 (v2.6.21). 그 사이 페이지 차례가 바뀌었거나 할 수 없는 일이면 까닭
pub fn fit(a: &App, d: &pas_core::PasDoc, prop: &Value, cmds: &[Value]) -> Result<pas_core::pgcmd::Plan, String> {
    if !server() { return Err(w::PG_NOSRV.into()); }
    let now = pas_core::PasDoc { v: json!({"배치표": a.build_plan().0}) };
    if sv(&prop["문서지문"]) != pas_core::find::doc_sig(&now) { return Err(w::PG_OLD.into()); }
    let n = a.plan["쪽"].as_array().map(|p| p.len()).unwrap_or(0);
    let pages: Vec<_> = bundle::saved_order(n).into_iter().take(now.page_count()).enumerate().map(|(i, at)| {
        let p = &now.plan()["쪽"][i];
        pas_core::pgcmd::Pg { name: sv(&p["이름"]), grp: sv(&p["묶음"]), ..pas_core::pgcmd::page(d, at) }
    }).collect();
    pas_core::pgcmd::steps(&pages, cmds)
}
pub(super) fn change(v: &mut Vec<Row>, i: usize, op: &str) -> Option<usize> {
    match op {
        "up" => { if i == 0 { return None; } v.swap(i, i - 1); Some(i - 1) }
        "down" => { if i + 1 >= v.len() { return None; } v.swap(i, i + 1); Some(i + 1) }
        "dup" => { let mut r = v[i].clone(); r.dup = true; v.insert(i + 1, r); Some(i + 1) }
        "new" => { let r = Row { src: v[i].src, at: v[i].at, blank: true, dup: false, name: w::PG_NEWNAME.into(), grp: v[i].grp.clone() }; v.insert(i + 1, r); Some(i + 1) }
        "del" => { if v.len() < 2 { toast(w::PG_ONE); return None; } v.remove(i); Some(i.min(v.len() - 1)) }
        _ => None,
    }
}
/// 차례를 고친 목록(저장 문서 번호)대로 바로 바꿈 — 되돌리기 한 번 · 새로고침 없음. go = 끝난 뒤 보여 줄 자리
/// 화면에서 바로 할 수 없는 드문 경우만 저장 · 다시 열기 (Err의 글은 까닭)
pub fn reorder(list: Vec<Value>, go: usize) -> Result<String, String> {
    match pgl::arrange(&list, go) {
        Err(e) if e == pgl::REOPEN => { if !server() { return Err(w::PG_TIED.into()); } spawn_local(reopen(list, go)); Ok(w::PG_BUSY.into()) }
        r => r,
    }
}
pub(super) fn apply(v: Vec<Row>, go: usize) {
    let f0 = first();
    let list: Vec<Value> = v.iter().map(|r| {
        let mut o = json!({ if r.blank { "빈" } else { "쪽" }: r.src });
        let b = &f0[r.src];
        if r.blank || r.name != b.name { o["이름"] = json!(r.name); }
        if r.grp != b.grp { o["묶음"] = json!(r.grp); }
        o
    }).collect();
    match reorder(list, go) { Ok(m) => toast(&m), Err(e) => toast(&e) }
}
/// 지금 것 저장 → 차례를 고친 새 문서로 열기
async fn reopen(list: Vec<Value>, go: usize) {
    toast(w::PG_BUSY);
    Reflect::set(&win(), &"__savedName".into(), &JsValue::NULL).ok();
    save::do_save(save::cur_doc_name()).await;
    let Some(name) = Reflect::get(&win(), &"__savedName".into()).ok().and_then(|v| v.as_string()) else { toast(w::PG_NOSAVE); return };
    toast(w::PG_BUSY);
    if let Some(s) = ss() { let _ = s.set_item("pas-go", &go.to_string()); }
    open_base(name, Some(Value::Array(list).to_string())).await;
}
pub fn reload() { let _ = win().location().reload(); }
/// 다시 열린 뒤 보일 말
pub fn say_after(m: &str) { if let Some(s) = ss() { let _ = s.set_item("pas-msg", m); } }
pub async fn open_base(name: String, list: Option<String>) { open_base_say(name, list, "").await }
pub fn say_new(m: &str) { if let Some(s) = ss() { let _ = s.set_item("pas-say", m); } }
/// 다시 열린 뒤의 말에 more를 덧붙임
pub async fn open_base_say(name: String, list: Option<String>, more: &str) { match make_base(name, list).await { Ok(m) => { if !more.is_empty() { say_after(&format!("{} {}", m, more)); } reload() } Err(e) => toast(&e) } }
pub(super) async fn make_base(name: String, list: Option<String>) -> Result<String, String> {
    if ved::unsaved() { return Err(w::VED_FIRST.into()); }
    match call("openBase", &[name.clone().into(), list.clone().unwrap_or_default().into()]).await {
        Ok(v) => {
            let r: Value = v.as_string().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            let m = format!("{} {}", sv(&r["name"]), sv(&r["msg"]));
            if let Some(s) = ss() {
                let _ = s.set_item("pas-msg", &m);
                if list.is_some() { let _ = s.set_item("pas-back", &name); let _ = s.set_item("pas-back-of", &sv(&r["name"])); } else { let _ = s.remove_item("pas-back"); let _ = s.remove_item("pas-back-of"); }
            }
            Ok(m)
        }
        Err(e) => Err(format!("문서를 열지 못했습니다: {}", Reflect::get(&e, &"message".into()).ok().and_then(|m| m.as_string()).unwrap_or_default())),
    }
}
/// 들여온 뒤 처음 켜질 때: 옮기지 못한 것이 있으면 한 번 알림
pub fn import_note() {
    let Ok(Some(s)) = win().session_storage() else { return };
    if let Ok(Some(n)) = s.get_item("pas-in-note") { let _ = s.remove_item("pas-in-note"); let _ = win().alert_with_message(&format!("{}\n\n{}", w::HTML_MISS, n)); }
}
pub async fn import_html(f: JsValue) {
    let Some(kept) = save::keep_first().await else { return };
    toast(w::HTML_BUSY);
    match call("importHtml", &[f.clone()]).await {
        Ok(v) => { let r: Value = v.as_string().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default(); 
            let n: Vec<String> = r["notes"].as_array().map(|x| x.iter().map(sv).collect()).unwrap_or_default();
            if let Ok(Some(s)) = win().session_storage() { let _ = if n.is_empty() { s.remove_item("pas-in-note") } else { s.set_item("pas-in-note", &n.join("\n")) }; }
            open_base_say(sv(&r["name"]), None, &kept).await; }
        Err(e) => webm::offer(f, &e),
    }
}
fn ops() -> String { w::PG_OPS.iter().map(|(o, ic, tip)| format!(r#"<button type="button" data-pg="{}" title="{}">{}</button>"#, o, tip, look::svg(ic))).collect() }
fn dlg() -> Element {
    q("#pgDlg").unwrap_or_else(|| {
        let d = create("div", "bld"); d.set_id("pgDlg"); doc().body().unwrap().append_child(&d).ok();
        listen::<MouseEvent>(&d, "click", None, |e| {
            let t = e.target();
            if closest(&t, ".bclose").is_some() || closest(&t, ".bwin").is_none() { hide(); return; }
            if closest(&t, "#pgGo").is_some() { let v = ROWS.with(|r| r.borrow().clone()); hide(); apply(v, 0); return; }
            if let (Some(b), Some(r)) = (closest(&t, "[data-pg]"), closest(&t, ".pr[data-i]")) {
                let i: usize = data(&r, "i").parse().unwrap_or(0);
                if ROWS.with(|v| change(&mut v.borrow_mut(), i, &data(&b, "pg"))).is_some() { draw(); }
            }
        });
        listen::<web_sys::Event>(&d, "input", None, |e| {
            let Some(r) = closest(&e.target(), ".pr[data-i]") else { return };
            let i: usize = data(&r, "i").parse().unwrap_or(0);
            let Some(t) = e.target() else { return };
            if let Some(x) = t.dyn_ref::<HtmlInputElement>() { ROWS.with(|v| v.borrow_mut()[i].name = x.value()); }
            else if let Some(x) = t.dyn_ref::<web_sys::HtmlSelectElement>() { ROWS.with(|v| v.borrow_mut()[i].grp = x.value()); }
        });
        listen::<web_sys::DragEvent>(&d, "dragstart", None, |e| { if let Some(r) = closest(&e.target(), ".pr[data-i]") { FROM.with(|f| *f.borrow_mut() = data(&r, "i").parse().ok()); cls(&r, "drag", true); } });
        listen::<web_sys::DragEvent>(&d, "dragover", None, |e| { if FROM.with(|f| f.borrow().is_none()) { return; } e.prevent_default(); let r = closest(&e.target(), ".pr[data-i]"); for x in qa("#pgDlg .pr.over") { cls(&x, "over", false); } if let Some(r) = r { cls(&r, "over", true); } });
        listen::<web_sys::DragEvent>(&d, "drop", None, |e| {
            let (Some(f), Some(r)) = (FROM.with(|f| f.borrow_mut().take()), closest(&e.target(), ".pr[data-i]")) else { return };
            e.prevent_default();
            let to: usize = data(&r, "i").parse().unwrap_or(0);
            ROWS.with(|v| { let mut v = v.borrow_mut(); let x = v.remove(f); let at = if f < to { to - 1 } else { to }; v.insert(at, x); });
            draw();
        });
        listen::<web_sys::DragEvent>(&d, "dragend", None, |_| { FROM.with(|f| *f.borrow_mut() = None); draw(); });
        listen::<KeyboardEvent>(&doc().into(), "keydown", None, |e| { if e.key() == "Escape" && q("#pgDlg.on").is_some() { hide(); } });
        d
    })
}
fn hide() { if let Some(d) = q("#pgDlg") { cls(&d, "on", false); } }
/// 페이지 작은 그림: 칸 자리를 줄여 그림 · 색 바탕 · 글 줄로
pub(super) fn mini(p: usize) -> String {
    with(|a| {
        let pe = a.pan_eff();
        let (pw, ph) = (fv(&pe["w"]).max(1.0), fv(&pe["h"]).max(1.0));
        let mut ks: Vec<String> = a.page_keys(p).into_iter().filter(|k| a.live(k)).collect();
        ks.sort_by_key(|k| a.s.sty.get(k).and_then(|s| s["z"].as_i64()).unwrap_or(0));
        let mut h = String::new();
        for k in ks.iter().take(160) {
            let r = v269::rect(a, k);
            let bx = format!("left:{:.1}%;top:{:.1}%;width:{:.1}%;height:{:.1}%", r[0] / pw * 100.0, r[1] / ph * 100.0, r[2] / pw * 100.0, r[3] / ph * 100.0);
            if let Some(i) = a.img_of(k).and_then(|s| a.imgs.get(&s)) { h += &format!(r#"<img {} loading="lazy" draggable="false" style="{}">"#, imgq::attr(&i.url), bx); continue; }
            let bg = a.s.sty.get(k).and_then(|s| s["bg"].as_str()).filter(|c| pas_core::pal::ok(c)).map(pal::css);
            if let Some(c) = bg { h += &format!(r#"<u style="{};background:{}"></u>"#, bx, c); }
            else if !kan::text_of(a, k).trim().is_empty() || a.s.dat.contains_key(k) { h += &format!(r#"<u class="t" style="{}"></u>"#, bx); }
        }
        format!(r#"<i class="pgm" style="aspect-ratio:{}/{}">{}</i>"#, pw, ph, h)
    }).unwrap_or_default()
}
fn draw() {
    let d = dlg();
    let top = d.query_selector(".pgl").ok().flatten().map(|l| l.scroll_top()).unwrap_or(0);
    let mut grps: Vec<String> = vec![];
    for r in first() { if !grps.contains(&r.grp) { grps.push(r.grp); } }
    let mut h = String::new();
    ROWS.with(|v| for (i, r) in v.borrow().iter().enumerate() {
        let tag = if r.blank { w::PG_NEW.to_string() } else if r.dup { format!("{} {}", r.src + 1, w::PG_DUP) } else if r.src != i { format!("앞 {}페이지", r.src + 1) } else { String::new() };
        let sel: String = grps.iter().map(|g| format!(r#"<option{}>{}</option>"#, if *g == r.grp { " selected" } else { "" }, esc(g))).collect();
        h += &format!(r#"<div class="pr{}" draggable="true" data-i="{}"><b>{}</b>{}<small>{}</small><input value="{}"><select>{}</select>{}</div>"#, if r.blank || r.dup { " new" } else { "" }, i, i + 1, if r.blank { "<i class=\"pgm\"></i>".into() } else { mini(r.at) }, tag, esc(&r.name), sel, ops());
    });
    let back = ss().and_then(|s| s.get_item("pas-back").ok().flatten()).map(|_| format!(r#"<button class="bclose" id="pgBack">{}</button>"#, w::PG_BACK)).unwrap_or_default();
    d.set_inner_html(&format!(r#"<div class="bwin"><div class="bh"><b>{}</b><span class="sp"></span>{}<button class="bclose">닫기</button><button class="sm pri" id="pgGo">{}</button></div><div class="mut">{}</div><div class="pgl">{}</div></div>"#, w::PG_TITLE, back, w::PG_APPLY, w::PG_NOTE, h));
    if let Some(b) = q("#pgBack") { listen::<MouseEvent>(&b, "click", None, |e| { e.stop_propagation(); go_back(); }); }
    if let Some(l) = d.query_selector(".pgl").ok().flatten() { l.set_scroll_top(top); }
}
/// 페이지 하나에 바로 (op = up · down · dup · new · del). p = 화면 배치표 번호. 앞 · 뒤 옮기기는 같은 묶음 안에서만
pub fn page_op(p: usize, op: &str) {
    let mut v = first();
    let Some(i) = v.iter().position(|r| r.at == p) else { return };
    let near = match op { "up" => i.checked_sub(1), "down" => Some(i + 1), _ => Some(i) };
    if matches!(op, "up" | "down") && near.and_then(|j| v.get(j)).map(|r| r.grp != v[i].grp).unwrap_or(true) { toast(if op == "up" { w::PG_FIRST } else { w::PG_LAST }); return; }
    if op == "del" {
        let name = v[i].name.clone();
        ui::confirm(w::PG_DEL_T, &format!("「{}」 {}", name, w::PG_DEL_B), w::PG_DEL_OK, true, move || { let mut v = v.clone(); if let Some(go) = change(&mut v, i, "del") { apply(v, go); } });
        return;
    }
    if let Some(go) = change(&mut v, i, op) { apply(v, go); }
}
/// 끌어 옮기기: from 페이지를 to 페이지 자리로 (같은 묶음 안에서만)
fn page_move(from: usize, to: usize) {
    let mut v = first();
    let (Some(f), Some(t)) = (v.iter().position(|r| r.at == from), v.iter().position(|r| r.at == to)) else { return };
    if f == t { return; }
    if v[f].grp != v[t].grp { toast(w::PG_SAME); return; }
    let r = v.remove(f);
    v.insert(t.min(v.len()), r);
    apply(v, t);
}
fn wrap_page(t: &Option<web_sys::EventTarget>) -> Option<usize> { closest(t, ".pwrap").and_then(|w| w.query_selector(".sheet").ok().flatten()).and_then(|s| data(&s, "p").parse::<usize>().ok()) }
fn page_at(x: f64, y: f64) -> Option<usize> { doc().element_from_point(x as f32, y as f32).and_then(|e| e.closest(".pwrap").ok().flatten()).and_then(|w| w.query_selector(".sheet").ok().flatten()).and_then(|s| data(&s, "p").parse().ok()) }
fn wire_drag() {
    thread_local! { static DRAG: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) }; }
    hub::cap::<PointerEvent>("pointerdown", |e| {
        if e.button() != 0 || closest(&e.target(), ".pgops .pggrip").is_none() { return; }
        let Some(p) = wrap_page(&e.target()) else { return };
        e.prevent_default(); e.stop_propagation();
        DRAG.with(|d| d.set(Some(p)));
    });
    hub::cap::<PointerEvent>("pointermove", |e| {
        if DRAG.with(|d| d.get()).is_none() { return; }
        for x in qa(".pwrap.pgover") { cls(&x, "pgover", false); }
        if let Some(w) = page_at(e.client_x() as f64, e.client_y() as f64).and_then(sheet_of).and_then(|s| s.closest(".pwrap").ok().flatten()) { cls(&w, "pgover", true); }
    });
    hub::cap::<PointerEvent>("pointerup", |e| {
        let Some(from) = DRAG.with(|d| d.take()) else { return };
        for x in qa(".pwrap.pgover") { cls(&x, "pgover", false); }
        if let Some(to) = page_at(e.client_x() as f64, e.client_y() as f64) { page_move(from, to); }
    });
}
/// 되돌릴 것이 없을 때: 방금 페이지 차례를 바꿔 연 문서면 바꾸기 전 문서로 갈지 물음 (물었으면 true)
pub fn back_ask(cur: &str) -> bool {
    let Some(s) = ss() else { return false };
    let (Ok(Some(prev)), Ok(Some(now))) = (s.get_item("pas-back"), s.get_item("pas-back-of")) else { return false };
    if now != cur { return false; }
    ui::confirm(w::PG_UNDO_T, &format!("{}\n\n{}", w::PG_UNDO_B, prev), w::PG_BACK, false, move || { spawn_local(open_base(prev.clone(), None)); });
    true
}
fn go_back() { if let Some(n) = ss().and_then(|s| s.get_item("pas-back").ok().flatten()) { hide(); spawn_local(open_base(n, None)); } }
pub fn open() { ROWS.with(|r| *r.borrow_mut() = first()); draw(); cls(&dlg(), "on", true); }
// ───── 저장 이름 (v2.6.15의 「문서 바꿔 열기」 단추는 v2.6.17에서 칸 모드(그리드 스냅) 단추로 바뀜 — snapto.rs) ─────
/// 문서 이름 → (꼬리 시각을 뗀 이름, 모드). `포트폴리오_30장_칸_20261224-1430.pas.json` → (`포트폴리오_30장`, `칸`)
fn stem(n: &str) -> String {
    let mut s = pas_core::docname::stem(n).to_string();
    if let Some(i) = s.rfind('_') { let t = &s[i + 1..]; if [8, 13, 15].contains(&t.len()) && t.chars().all(|c| c.is_ascii_digit() || c == '-') { s.truncate(i); } }
    s
}
fn wire_mode(name: &str) {
    // 문서를 바꿔 열면 저장할 이름도 그 문서 것으로 (앞 문서 이름으로 저장되던 것)
    if let (true, Some(l)) = (pas_core::docname::is_doc(name), win().local_storage().ok().flatten()) {
        if l.get_item("pas-doc-of").ok().flatten().as_deref() != Some(name) { let _ = l.set_item("pas-doc-of", name); let _ = l.set_item("pas-doc-name", &stem(name)); }
    }
}
#[cfg(test)]
mod mode_tests {
    #[test]
    fn names() {
        assert_eq!(super::stem("포트폴리오_30장_고침_20261224.pas.json"), "포트폴리오_30장_고침");
    }
}
pub fn wire() {
    if super::vq::print_win() { return; }
    if server() { wire_mode(&with(|a| a.plan_name.clone()).unwrap_or_default()); }
    if let Some(c) = q("#bLead") {
        let b = create("button", ""); b.set_id("bPages"); b.set_attribute("type", "button").ok(); b.set_text_content(Some(w::PG_BTN));
        if let Some(p) = c.parent_node() { p.insert_before(&b, Some(&c)).ok(); }
        listen::<MouseEvent>(&b, "click", None, |_| open());
    }
    // 작은 칸이 많은 문서면 손잡이를 숨겨 둠
    let dense = with(|a| a.plan["쪽"].as_array().map(|p| p.iter().any(|p| p["블록"].as_array().map(|b| b.len() > 24).unwrap_or(false))).unwrap_or(false)).unwrap_or(false);
    if let Some(b) = doc().body() { cls(&b, "dense", dense); }
    {
        for c in qa(".pwrap > .pcap") {
            let s = create("span", "pgops");
            s.set_inner_html(&format!(r#"<span class="pggrip" title="{}">⠿</span>{}<button type="button" data-pg="list" title="{}">{}</button>{}"#, w::PG_GRIP, ops(), w::PG_LIST_TIP, w::PG_TITLE, pgback::button()));
            c.append_child(&s).ok();
        }
        hub::cap::<MouseEvent>("click", |e| {
            let Some(b) = closest(&e.target(), ".pgops [data-pg]") else { return };
            let op = data(&b, "pg");
            if op == "list" { open(); return; }
            let Some(p) = wrap_page(&e.target()) else { return };
            if op == "back" { pgback::ask_page(p); return; }
            page_op(p, &op);
        });
        wire_drag();
    }
    // 다시 만든 뒤: 알림과 보던 페이지
    if let Some(s) = ss() {
        if let Ok(Some(m)) = s.get_item("pas-msg") { let _ = s.remove_item("pas-msg"); toast(&format!("열었습니다: {}", m)); }
        if let Ok(Some(m)) = s.get_item("pas-say") { let _ = s.remove_item("pas-say"); toast(&m); }
        // 옮긴 페이지가 든 묶음 탭을 엶 (「전체」를 보고 있었으면 그대로). 묶음 차례가 바뀌면 탭 번호도 바뀜
        if let Ok(Some(g)) = s.get_item("pas-go") {
            let _ = s.remove_item("pas-go");
            if let Some(p) = q(&format!("#pg{}", g)) {
                let tab = doc().body().and_then(|b| b.get_attribute("data-tab")).unwrap_or_default();
                if tab != "all" { if let Some(t) = p.closest(".pwrap").ok().flatten().and_then(|w| q(&format!("#tabs .tab[data-tab=\"{}\"]", data(&w, "b")))) { he(&t).click(); } }
                p.scroll_into_view();
            }
        }
    }
}
