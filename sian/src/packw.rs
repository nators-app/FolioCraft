//! 파일 메뉴 「패키지 만들기」 창 — 무엇이 들어가는지 보이고, 폴더를 고르고, 진행을 보이고, 멈춤
//! 파일을 모으는 일은 이 PC의 본체(/api/pack)가 함. PDF는 있는 내보내기 길로 만든 것을 넘겨 담음
//! 메뉴에서 부를 이름: `packw::open()` (메뉴표로는 「pack」)
use super::*;
use super::wpack as w;
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq)]
enum Now { Idle, Look, Run }
thread_local! {
    static NOW: Cell<Now> = const { Cell::new(Now::Idle) };
    static HALT: Cell<bool> = const { Cell::new(false) };
    /// 창을 새로 열 때마다 하나씩 (앞 창에서 늦게 온 답을 버림)
    static TURN: Cell<u32> = const { Cell::new(0) };
    static SEEN: RefCell<Value> = const { RefCell::new(Value::Null) };
}
fn now() -> Now { NOW.with(|n| n.get()) }
fn halted() -> bool { HALT.with(|h| h.get()) }

pub(crate) fn why(x: JsValue) -> String { x.as_string().or_else(|| Reflect::get(&x, &"message".into()).ok().and_then(|m| m.as_string())).unwrap_or_else(|| "까닭을 알 수 없음".into()) }
async fn ask(what: &str, q: Value, body: JsValue) -> Result<Value, String> {
    let t = call("pack", &[what.into(), q.to_string().into(), body]).await.map_err(why)?.as_string().ok_or("답이 비어 있습니다")?;
    serde_json::from_str(&t).map_err(|_| "답을 읽지 못했습니다".into())
}
pub(crate) fn css_once() {
    if q("#pkcss").is_some() { return; }
    if let Some(b) = doc().body() { let s = create("style", ""); s.set_id("pkcss"); s.set_text_content(Some(w::CSS)); b.append_child(&s).ok(); }
}
/// 잠깐 쉼
pub(crate) async fn nap(ms: i32) {
    let p = js_sys::Promise::new(&mut |ok, _| { let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(&ok, ms); });
    let _ = wasm_bindgen_futures::JsFuture::from(p).await;
}
fn dlg() -> Option<Element> {
    if let Some(d) = q("#pkDlg") { return Some(d); }
    css_once();
    let d = create("div", "bld"); d.set_id("pkDlg");
    doc().body()?.append_child(&d).ok()?;
    listen::<MouseEvent>(&d, "click", None, |e| {
        let Some(b) = closest(&e.target(), "[data-pk]") else { return };
        match data(&b, "pk").as_str() {
            "x" => hide(),
            "pick" => spawn_local(async { match ask("pick", json!({}), JsValue::NULL).await { Ok(v) => { SEEN.with(|s| { let mut s = s.borrow_mut(); if v["길"].is_string() { s["길"] = v["길"].clone(); s["빈자리"] = v["빈자리"].clone(); } }); place(); } Err(e) => { place(); note(&e); } } }),
            "go" => start(),
            "stop" => halt(),
            "open" => spawn_local(async { if let Err(e) = ask("open", json!({}), JsValue::NULL).await { toast(&e); } }),
            _ => {}
        }
    });
    listen::<web_sys::Event>(&d, "change", None, |_| place());
    hub::cap::<KeyboardEvent>("keydown", |e| { if e.key() == "Escape" && q("#pkDlg.on").is_some() { e.prevent_default(); e.stop_immediate_propagation(); if now() != Now::Run { hide(); } } });
    Some(d)
}
fn hide() {
    if now() == Now::Run { return; } // 만드는 중에는 「멈춤」으로만
    if now() == Now::Look { spawn_local(async { let _ = ask("stop", json!({}), JsValue::NULL).await; }); }
    TURN.with(|t| t.set(t.get() + 1));
    NOW.with(|n| n.set(Now::Idle));
    if let Some(d) = q("#pkDlg") { cls(&d, "on", false); }
    cline::focus();
}
fn put(sel: &str, html: &str) { if let Some(e) = q(sel) { e.set_inner_html(html); } }
fn text(sel: &str, t: &str) { if let Some(e) = q(sel) { e.set_text_content(Some(t)); } }
fn note(t: &str) { text("#pkMsg", t); }
fn on(id: &str) -> bool { q(&format!("#pk_{}", id)).and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.checked()).unwrap_or(false) }
fn frame(body: &str, foot: &str) {
    if let Some(d) = dlg() {
        d.set_inner_html(&format!(r#"<div class="bwin pkw" role="dialog" aria-label="{}"><div class="bh"><b>{}</b></div>{}<div class="pkb">{}</div></div>"#, w::TITLE, w::TITLE, body, foot));
        cls(&d, "on", true);
    }
}
fn btn(what: &str, name: &str, pri: bool) -> String { format!(r#"<button type="button" class="{}" data-pk="{}">{}</button>"#, if pri { "sm pri" } else { "sm" }, what, name) }

pub fn open() {
    if !pg::server() { toast(w::NEED); return; }
    if now() == Now::Run { return; }
    let turn = TURN.with(|t| { t.set(t.get() + 1); t.get() });
    NOW.with(|n| n.set(Now::Look));
    frame(&format!(r#"<p>{}</p><p id="pkMsg" role="status">{}</p>"#, w::LEAD, w::LOOK), &btn("x", w::CLOSE, false));
    spawn_local(async move {
        let live = || TURN.with(|t| t.get()) == turn;
        let r = look(&live).await;
        if !live() { return; }
        NOW.with(|n| n.set(Now::Idle));
        match r { Ok(v) => { SEEN.with(|s| *s.borrow_mut() = v); form(); } Err(e) => note(&e) }
    });
}
/// 무엇이 들어가나 + 아직 저장하지 않은 그림은 본체에 올려 둠
async fn look(live: &dyn Fn() -> bool) -> Result<Value, String> {
    let (d, files, _) = with(|a| save::pack_doc(a, false)).ok_or("문서를 읽지 못했습니다")?;
    let body = json!({"doc": d}).to_string();
    // 본체가 세고 있는 수를 그대로 보임 (셀 것이 없는 동안은 하는 일만)
    let busy = Rc::new(Cell::new(true));
    let (tick, turn) = (busy.clone(), TURN.with(|t| t.get()));
    spawn_local(async move {
        loop {
            nap(300).await;
            let mine = || tick.get() && TURN.with(|t| t.get()) == turn;
            if !mine() { break; }
            let Ok(v) = ask("now", json!({}), JsValue::NULL).await else { continue };
            if !mine() { break; }
            if v["하는중"] == true { note(&w::looking(&sv(&v["말"]), v["한것"].as_u64().unwrap_or(0), v["모두"].as_u64().unwrap_or(0))); }
        }
    });
    // 앞 창이 보던 일이 아직 끝나지 않았으면 잠깐 기다림
    let mut r = ask("look", json!({}), body.as_str().into()).await;
    for _ in 0..20 { if !live() || !matches!(&r, Err(e) if e.contains("만드는 중")) { break; } nap(250).await; r = ask("look", json!({}), body.as_str().into()).await; }
    busy.set(false);
    let mut v = r?;
    let want: Vec<String> = v["올릴"].as_array().into_iter().flatten().map(sv).collect();
    let last = |f: &str| f.rsplit('/').next().unwrap_or(f).to_string();
    let mut sent = vec![];
    let all = want.len() as u64;
    for (i, f) in want.into_iter().enumerate() {
        if !live() { return Ok(v); }
        note(&w::looking(w::LOOK_UP, i as u64, all));
        let Some((id, file)) = files.iter().find(|x| last(&x.1) == last(&f)) else { continue };
        let Some(u) = call("blobDataUrl", &[id.clone().into()]).await.ok().and_then(|v| v.as_string()).filter(|u| !u.is_empty()) else { continue };
        let b = out::data_bytes(&u);
        v["크기"] = json!(fv(&v["크기"]) + b.len() as f64); v["문서크기"] = json!(fv(&v["문서크기"]) + b.len() as f64);
        let Ok(b) = out::blob(&b, "application/octet-stream") else { continue };
        ask("pic", json!({"name": last(file)}), b.into()).await?;
        sent.push(f);
    }
    if let Some(l) = v["빠짐"].as_array_mut() { l.retain(|m| !sent.contains(&sv(&m["파일"]))); }
    v["그림수"] = json!(v["그림수"].as_u64().unwrap_or(0) + sent.len() as u64);
    Ok(v)
}
/// 스마트 오브젝트 (파일 이름, 내용): 도형은 svg 하나씩, 이 문서에 쓴 등록한 칸은 정보를 json 하나씩
async fn smart_files() -> Vec<(String, String)> {
    let mut o = smart::package().await;
    for x in with(|a| comp::used_items(a)).unwrap_or_default() {
        let (n, c) = (pas_core::doc::safe_name(&sv(&x["name"])), sv(&x["코드"]));
        o.push((format!("등록한 칸_{}_{}.json", n, c), serde_json::to_string_pretty(&x).unwrap_or_default()));
    }
    o
}
fn form() {
    let v = SEEN.with(|s| s.borrow().clone());
    let opts: String = w::OPTS.iter().map(|(id, n, d, on)| format!(r#"<label class="pko"><input type="checkbox" id="pk_{}"{}><span>{}<small>{}</small></span></label>"#, id, if *on { " checked" } else { "" }, n, d)).collect();
    let miss = v["빠짐"].as_array().cloned().unwrap_or_default();
    let miss = if miss.is_empty() { String::new() } else { format!(r#"<details class="pkm"><summary class="bad">{}</summary><p>{}</p><div class="pkl">{}</div></details>"#, w::miss(miss.len()), w::MISS_NOTE, lost(&miss)) };
    frame(&format!(r#"<p>{}</p><p><b>{}</b> <span id="pkSum"></span></p>{}{}<div class="pkn"><p id="pkDocW">{}</p><p>{}</p><p id="pkOutW">{}</p></div><div class="pkw1"><b>{}</b><span id="pkDir"></span>{}</div><p id="pkMsg" class="bad" role="status"></p>"#,
        w::LEAD, w::sum(v["쪽수"].as_u64().unwrap_or(0), v["그림수"].as_u64().unwrap_or(0)), miss, opts, w::WARN_DOC, w::WARN_ALL, w::WARN_OUT, w::WHERE, btn("pick", w::PICK, false)),
        &(btn("x", w::CLOSE, false) + &btn("go", w::GO, true)));
    place();
    if let Some(b) = q("#pkDlg [data-pk=pick]") { let _ = he(&b).focus(); }
}
fn lost(l: &[Value]) -> String { l.iter().take(300).map(|m| format!("<div>{}페이지 {} · {}{}</div>", m["쪽"], esc(&sv(&m["칸"])), esc(&sv(&m["파일"])), m["까닭"].as_str().filter(|x| !x.is_empty()).map(|x| format!(" · {}", esc(x))).unwrap_or_default())).collect() }
/// 고른 폴더 · 크기 · 알림을 지금 고른 것에 맞춤
fn place() {
    let v = SEEN.with(|s| s.borrow().clone());
    if q("#pkSum").is_none() { return; }
    let need = fv(&v["크기"]) + if on("doc") { fv(&v["문서크기"]) } else { 0.0 } + if on("font") { fv(&v["글꼴크기"]) } else { 0.0 };
    text("#pkSum", &w::about(need));
    let dir = sv(&v["길"]);
    let free = v["빈자리"].as_f64();
    text("#pkDir", &if dir.is_empty() { w::NOWHERE.to_string() } else { match free { Some(f) => format!("{} ({})", dir, w::free(f)), None => dir.clone() } });
    for (id, show) in [("#pkDocW", on("doc")), ("#pkOutW", !on("doc"))] { if let Some(e) = q(id) { css(&e, "display", if show { "" } else { "none" }); } }
    // PDF 크기를 몰라 넉넉히: 그림만큼 더 드는 것으로 봄
    let want = need + if on("pdf") { fv(&v["크기"]) } else { 0.0 };
    note(if !dir.is_empty() && free.map(|f| f < want * 1.05).unwrap_or(false) { w::FULL } else { "" });
    if let Some(b) = q("#pkDlg [data-pk=go]") { if dir.is_empty() { b.set_attribute("disabled", "").ok(); } else { b.remove_attribute("disabled").ok(); } }
}
fn halt() {
    HALT.with(|h| h.set(true));
    if let Some(b) = q("#pkDlg [data-pk=stop]") { b.set_attribute("disabled", "").ok(); b.set_text_content(Some(w::STOPPING)); }
    spawn_local(async { let _ = call("pdfStop", &[]).await; let _ = ask("stop", json!({}), JsValue::NULL).await; });
}
fn start() {
    if now() != Now::Idle { return; }
    let (d, p, f, s) = (on("doc"), on("pdf"), on("font"), on("smart"));
    NOW.with(|n| n.set(Now::Run)); HALT.with(|h| h.set(false));
    frame(r#"<p id="pkMsg" role="status"></p><progress id="pkBar"></progress>"#, &btn("stop", w::STOP, false));
    spawn_local(async move {
        let r = run(d, p, f, s).await;
        NOW.with(|n| n.set(Now::Idle));
        let _ = Reflect::set(&win(), &"__packDone".into(), &match &r { Ok(v) => v.0.to_string(), Err(e) => format!("오류: {}", e) }.into());
        match r {
            Ok((v, no_pdf)) => {
                let miss = v["빠짐"].as_array().cloned().unwrap_or_default();
                let mut b = format!(r#"<p><b>{}</b></p><p class="pkl">{}</p><p>{}</p>"#, w::DONE, esc(&sv(&v["길"])), w::done(v["파일수"].as_u64().unwrap_or(0), fv(&v["크기"])));
                if !no_pdf.is_empty() { b += &format!(r#"<p class="bad">{}</p>"#, esc(&w::no_pdf(&no_pdf))); }
                if !miss.is_empty() { b += &format!(r#"<p class="bad">{}</p><div class="pkl">{}</div>"#, w::miss(miss.len()), lost(&miss)); }
                frame(&b, &(btn("x", w::CLOSE, false) + &btn("open", w::OPEN, true)));
            }
            Err(e) => frame(&format!(r#"<p>{}</p>"#, esc(&if halted() { w::STOPPED.to_string() } else { e })), &btn("x", w::CLOSE, true)),
        }
    });
}
async fn run(with_doc: bool, with_pdf: bool, font: bool, smart: bool) -> Result<(Value, String), String> {
    let stop = || if halted() { Err(w::STOPPED.to_string()) } else { Ok(()) };
    let (mut pdf, mut no_pdf) = (Value::Null, String::new());
    if with_pdf {
        note("PDF를 만드는 중…");
        match pdfout::whole(out::sheets_of("전체", with(|a| a.cur).unwrap_or(0))).await { Ok(v) => pdf = v["파일"].clone(), Err(e) => no_pdf = why(e) }
        // 멈추면 막 만든 PDF는 내보내기 폴더에 그대로 남음
        stop()?;
    }
    if smart {
        for (name, t) in smart_files().await {
            let b = out::blob(t.as_bytes(), "application/octet-stream").map_err(why)?;
            ask("pic", json!({"name": name, "smart": "1"}), b.into()).await?;
            stop()?;
        }
    }
    let d = with(|a| save::pack_doc(a, false).0).ok_or("문서를 읽지 못했습니다")?;
    let body = json!({"doc": d, "스마트": smart, "name": pdfout::doc_title(), "문서": with_doc, "글꼴": font, "pdf": pdf, "pdf못함": no_pdf}).to_string();
    drop(d);
    let on = Rc::new(Cell::new(true));
    let tick = on.clone();
    spawn_local(async move {
        while tick.get() {
            if let Ok(v) = ask("now", json!({}), JsValue::NULL).await {
                if !tick.get() { break; }
                let (a, b) = (v["한것"].as_u64().unwrap_or(0), v["모두"].as_u64().unwrap_or(0));
                note(&if b > 0 { format!("{} · 남은 것 {}개", sv(&v["말"]), b.saturating_sub(a)) } else { sv(&v["말"]) });
                if let Some(p) = q("#pkBar") { if b > 0 { p.set_attribute("max", &b.to_string()).ok(); p.set_attribute("value", &a.to_string()).ok(); } else { p.remove_attribute("value").ok(); } }
            }
            nap(300).await;
        }
    });
    let r = ask("make", json!({}), body.into()).await;
    on.set(false);
    Ok((r?, no_pdf))
}
