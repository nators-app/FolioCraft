//! 파일 메뉴의 새로 만들기 · 열기 · 형식을 지정하여 열기 · 최근 파일 — 작가 12-26 「새문서 가 없어」 「굳이 html 문서 열기 버튼하고 구분할 필요가 잇는지 모르겟어」
//! - 시작 화면 · 새 문서 창: 작가 12-26 「새문서는 클린룸 방식으로 … 오프닝 화면, 그리고 새문서 화면을 참고해서 만들어줘」 (모양은 start.js · start.css)
//! - 새로 만들기: 창에서 정한 크기로 지금 폴더에 빈 문서를 새 이름으로 만들어 엶. 만들 때 저장하지 않은 것이 있으면 먼저 물음. 있던 파일은 그대로
//! - 열기: 단추 하나로 문서 · 배치표 · HTML. 무엇인지는 파일 이름으로 알아봄
//! - 형식을 지정하여 열기: 같은 HTML도 칸으로 바꿀지, 원본 모양 그대로 볼지 고름
//! - 최근 파일: 자동 저장 1~10 (메뉴표의 `@자동저장` 자리를 채움)
use super::*;
use super::words as w;
use web_sys::HtmlInputElement;

thread_local! { static START: RefCell<JsValue> = const { RefCell::new(JsValue::NULL) }; }
thread_local! { static AUTOS: RefCell<Vec<(i64, String)>> = const { RefCell::new(Vec::new()) }; }
const KEY: &str = "auto:";

fn leave() { Reflect::set(&win(), &"__pasLeave".into(), &true.into()).ok(); }
fn stay() { Reflect::set(&win(), &"__pasLeave".into(), &false.into()).ok(); }
pub fn dirty() -> bool { with(|a| a.unexported()).unwrap_or(true) }

/// 지금 문서를 떠나기 전: 저장하지 않은 것이 있으면 어떻게 할지 묻고, 남긴 뒤에만 f
pub fn gate(title: &str, f: impl FnOnce() + 'static) {
    if !dirty() { f(); return; }
    if let Some(o) = q("#leaveAsk") { o.remove(); }
    let b = create("div", "keepbar"); b.set_id("leaveAsk"); b.set_attribute("role", "alertdialog").ok();
    b.set_inner_html(&format!(r#"<span>{}</span><button class="on" data-r="save">{}</button><button data-r="auto" title="{}">{}</button><button data-r="no">{}</button>"#, esc(title), w::LEAVE_SAVE, w::LEAVE_AUTO_TIP, w::LEAVE_AUTO, w::LEAVE_NO));
    doc().body().unwrap().append_child(&b).ok();
    if let Some(x) = q("#leaveAsk .on") { let _ = he(&x).focus(); }
    let f = std::cell::Cell::new(Some(f));
    listen::<KeyboardEvent>(&b, "keydown", None, |e| if e.key() == "Escape" { e.prevent_default(); e.stop_propagation(); if let Some(b) = q("#leaveAsk") { b.remove(); } });
    listen::<MouseEvent>(&b.clone(), "click", None, move |e| {
        let Some(x) = closest(&e.target(), "[data-r]") else { return };
        b.remove();
        let Some(f) = f.take() else { return };
        match data(&x, "r").as_str() {
            "save" => spawn_local(async move { save::do_save(save::cur_doc_name()).await; if dirty() { toast(w::LEAVE_FAIL); } else { f() } }),
            "auto" => spawn_local(async move { match save::auto_save(true).await {
                None => toast(w::LEAVE_FAIL_AUTO),
                // 폴더에는 못 쓰고 이 브라우저에만 남았으면, 알고 떠나게 한 번 더 물음
                Some(n) => { let y = save::auto_why(); if y.is_empty() { keep::answered(); f() } else { ui::confirm(w::ONLY_HERE_T, &w::only_here(n, &y), w::ONLY_HERE_OK, true, f) } }
            } }),
            _ => {}
        }
    });
}

// ───────────────────────── 시작 화면 · 새 문서 창 (start.js) ─────────────────────────
/// 프로그램을 켜서 연 화면이면 (주소 끝 #home) 시작 화면부터. 다른 듣기보다 먼저 불러야 글쇠가 뒤로 새지 않음
pub fn first(plan_name: &str) {
    let s = create("style", ""); s.set_text_content(Some(include_str!("start.css"))); doc().head().unwrap().append_child(&s).ok();
    let Some(f) = jsx::func("start", "O", include_str!("start.js")) else { return };
    let o = js_sys::Object::new();
    let set = |k: &str, v: JsValue| { Reflect::set(&o, &k.into(), &v).ok(); };
    set("sizes", js_sys::JSON::parse(&pas_core::paper::starts().to_string()).unwrap_or(JsValue::NULL));
    set("srv", pg::server().into());
    set("doc", plan_name.into());
    let c = Closure::<dyn FnMut(String, JsValue)>::new(|what: String, x: JsValue| spawn_local(run(what, x.as_string().unwrap_or_default())));
    set("run", c.as_ref().clone()); c.forget();
    let Ok(r) = f.call1(&JsValue::NULL, &o) else { return };
    let launched = Reflect::get(&r, &"launched".into()).map(|v| v.is_truthy()).unwrap_or(false);
    START.with(|s| *s.borrow_mut() = r);
    if launched && view::get("pas-home", "1") != "0" { home(); }
}
fn start(name: &str, x: &[JsValue]) { START.with(|s| { if let Some(f) = Reflect::get(&s.borrow(), &name.into()).ok().and_then(|f| f.dyn_into::<Function>().ok()) { let _ = f.apply(&JsValue::NULL, &x.iter().collect()); } }); }
pub fn home() { close_pops(); start("home", &[]); }
/// 새로 만들기: 창에서 크기 · 여백 · 페이지 수를 정한 뒤 「만들기」 (Ctrl+N은 브라우저가 가져가므로 메뉴와 글쇠 N으로)
pub fn new_doc() { close_pops(); start("fresh", &[]); }
async fn run(what: String, x: String) {
    // 시작 화면은 문서를 다 읽기 전에 뜸
    for _ in 0..600 { if with(|_| ()).is_some() && Reflect::get(&win(), &"__sianReady".into()).map(|v| v.is_truthy()).unwrap_or(false) { break; } save::wait(100).await; }
    match what.as_str() {
        "new" => gate(w::NEW_ASK, move || spawn_local(make(x))),
        "recent" => gate(w::RECENT_ASK, move || spawn_local(recent(x))),
        "open" => if let Some(i) = q("#ldAny") { he(&i).click(); },
        _ => {}
    }
}
async fn recent(name: String) {
    leave(); start("busy", &[true.into()]); start("say", &[w::RECENT_BUSY.into(), true.into()]);
    match pg::make_base(name, None).await {
        Ok(_) => { resume::from_top(); pg::reload() }
        Err(e) => { stay(); start("busy", &[false.into()]); start("say", &[e.as_str().into()]); }
    }
}
async fn make(spec: String) {
    if !pg::server() {
        // 본체 없이 연 화면: 만들 폴더가 없으므로 이 화면을 빈 문서로
        let v: Value = serde_json::from_str(&spec).unwrap_or_default();
        match pas_core::doc::blank_with(&save::stamp_s(), &v) {
            Ok(d) => { let n = pas_core::doc::new_name(&v); save::load_text(d.to_string(), n.clone()).await; view::put("pas-doc-name", &n); start("hide", &[]); toast(w::NEW_DONE); }
            Err(e) => start("say", &[e.as_str().into()]),
        }
        return;
    }
    leave(); start("busy", &[true.into()]); start("say", &[w::NEW_BUSY.into(), true.into()]);
    match call("newDoc", &[spec.into()]).await {
        Ok(_) => { if let Ok(Some(s)) = win().session_storage() { let _ = s.set_item("pas-fresh", "1"); } resume::from_top(); pg::say_new(w::NEW_DONE); pg::reload(); }
        Err(e) => { stay(); start("busy", &[false.into()]); start("say", &[why(&e).into()]); }
    }
}
fn why(e: &JsValue) -> String { Reflect::get(e, &"message".into()).ok().and_then(|m| m.as_string()).filter(|m| !m.is_empty()).unwrap_or(w::NEW_FAIL.into()) }
fn close_pops() { acts::close_pops(""); }

// ───────────────────────── 열기 ─────────────────────────
/// 파일 이름 → 맡을 자리 (숨은 파일 칸의 이름)
fn door(name: &str, html_ok: bool) -> Option<&'static str> {
    let n = name.to_lowercase();
    if pas_core::docname::is_json(&n) { Some("#ldFile") } else if n.ends_with(".html") || n.ends_with(".htm") { Some(if html_ok { "#ldHtml" } else { "#ldWeb" }) } else { None }
}
/// 고른 파일을 그 형식을 여는 자리로 넘김
fn take(f: web_sys::File) {
    let Some(id) = door(&f.name(), pg::server()) else { toast(&w::open_cannot(&f.name())); return };
    let (Some(i), Ok(d)) = (q(id).and_then(|i| i.dyn_into::<HtmlInputElement>().ok()), web_sys::DataTransfer::new()) else { return };
    if d.items().add_with_file(&f).is_err() { return; }
    i.set_files(d.files().as_ref());
    if let Ok(ev) = web_sys::Event::new("change") { let _ = i.dispatch_event(&ev); }
}
/// 형식을 지정하여 열기
pub fn open_as() {
    close_pops();
    let d = q("#asDlg").unwrap_or_else(|| {
        let d = create("div", "bld"); d.set_id("asDlg"); doc().body().unwrap().append_child(&d).ok();
        listen::<MouseEvent>(&d, "click", None, |e| {
            let t = e.target();
            if let Some(b) = closest(&t, "[data-as]") { hide(); if let Some(i) = q(&data(&b, "as")) { he(&i).click(); } return; }
            if closest(&t, ".bclose").is_some() || closest(&t, ".bwin").is_none() { hide(); }
        });
        listen::<KeyboardEvent>(&doc().into(), "keydown", None, |e| if e.key() == "Escape" && q("#asDlg.on").is_some() { hide(); });
        d
    });
    let rows: String = w::OPEN_AS.iter().filter(|r| r.0 != "#ldHtml" || pg::server()).map(|(id, n, tip)| format!(r#"<button type="button" class="asr" data-as="{}"><b>{}</b><small>{}</small></button>"#, id, n, tip)).collect();
    d.set_inner_html(&format!(r#"<div class="bwin" role="dialog" aria-label="{0}"><div class="bh"><b>{0}</b><span class="sp"></span><button class="bclose" aria-label="닫기">✕</button></div>{1}<div class="mut">{2}</div></div>"#, w::OPEN_AS_T, rows, w::OPEN_AS_NOTE));
    cls(&d, "on", true);
    if let Some(b) = q("#asDlg .asr") { let _ = he(&b).focus(); }
}
fn hide() { if let Some(d) = q("#asDlg") { cls(&d, "on", false); } }

// ───────────────────────── 최근 파일 (자동 저장) ─────────────────────────
/// 메뉴에 보일 줄을 미리 읽어 둠 (메뉴는 기다리지 않고 펼쳐지므로)
pub async fn refresh() {
    let Some((_, v)) = save::autos().await else { return };
    let mut v: Vec<_> = v.into_iter().collect();
    v.sort_by(|a, b| b.1.0.total_cmp(&a.1.0)); // 새것이 위
    AUTOS.with(|a| *a.borrow_mut() = v.iter().map(|(i, (t, name, n))| (*i, w::auto_line(*i, &save::hm(*t), name, *n))).collect());
}
/// 메뉴표의 `@자동저장` 자리
pub fn rows() -> Vec<(String, String, bool)> {
    let v: Vec<_> = AUTOS.with(|a| a.borrow().iter().map(|(i, n)| (format!("{KEY}{i}"), n.clone(), false)).collect());
    if v.is_empty() { vec![(format!("{KEY}0"), w::AUTO_NONE.into(), false)] } else { v }
}
/// 그 줄을 고름. 내 줄이 아니면 거짓
pub fn pick(k: &str) -> bool {
    let Some(i) = k.strip_prefix(KEY).and_then(|x| x.parse::<i64>().ok()) else { return false };
    if i > 0 { spawn_local(open_auto(i)); }
    true
}
pub async fn open_auto(slot: i64) {
    match call("autoGet", &[JsValue::from_f64(slot as f64)]).await {
        Ok(v) if v.as_string().is_some() => resume::open_auto(slot as f64, v.as_string().unwrap_or_default()).await,
        _ => toast(w::AUTO_EMPTY),
    }
}

pub fn wire() {
    let s = create("style", ""); s.set_text_content(Some(CSS)); doc().head().unwrap().append_child(&s).ok();
    if let Some(i) = q("#ldAny") {
        listen::<web_sys::Event>(&i, "change", None, |e| {
            let Some(inp) = e.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
            let Some(f) = inp.files().and_then(|l| l.get(0)) else { return };
            inp.set_value("");
            start("hide", &[]);
            take(f);
        });
    }
    spawn_local(refresh());
    listen::<web_sys::Event>(win().as_ref(), "focus", None, |_| spawn_local(refresh())); // 다른 창에서 남긴 것도
}
const CSS: &str = "#asDlg .bwin{width:min(460px,calc(92vw/var(--uiz,1)))}#asDlg .asr{display:block;width:100%;text-align:left;font:inherit;color:inherit;background:none;border:1px solid var(--rule);border-radius:8px;padding:9px 12px;margin:8px 0 0;cursor:pointer}#asDlg .asr:hover,#asDlg .asr:focus-visible{border-color:var(--teal)}#asDlg .asr b{display:block;font-size:13px}#asDlg .asr small{display:block;color:var(--ink3);font-size:11.5px;margin-top:2px}#asDlg .mut{margin-top:10px;font-size:11.5px;color:var(--ink3)}#loadPop{max-height:calc(100vh/var(--uiz,1) - var(--hh,86px) - 16px);overflow-y:auto}@media print{#asDlg,#leaveAsk{display:none!important}}";

#[cfg(test)]
mod tests {
    #[test] fn door_by_name() {
        for (n, s) in [("가.folc", "#ldFile"), ("가.PAS.JSON", "#ldFile"), ("배치표_1.json", "#ldFile"), ("a.HTML", "#ldHtml"), ("a.htm", "#ldHtml")] { assert_eq!(super::door(n, true), Some(s)); }
        assert_eq!(super::door("a.html", false), Some("#ldWeb"));
        for n in ["a.pdf", "a.pptx", "folc", "html"] { assert_eq!(super::door(n, true), None); }
    }
}
