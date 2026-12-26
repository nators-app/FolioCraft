//! 23 윈도우 연결 — 탐색기에서 누른 문서 열기 (저장 안 한 작업은 먼저 물음) · 설정 창의 「윈도우 연결」
//! 파일은 본체가 준 번호로만 가리킴. 사람이 누른 것(is_trusted)에만 움직임
use super::*;

thread_local! { /// 도형 편집 창 때문에 미룬 문서가 있음
    static WAIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// 도형 편집 창을 닫았으면 미룬 문서를 다시 살핌
pub fn again() { if WAIT.with(|w| w.replace(false)) { spawn_local(check()); } }
thread_local! { static BUSY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
fn why(e: &JsValue) -> String {
    if e.is_instance_of::<js_sys::TypeError>() { return "PAS 본체와 이어지지 않습니다".into(); }
    Reflect::get(e, &"message".into()).ok().and_then(|m| m.as_string()).filter(|m| !m.is_empty()).unwrap_or_else(|| "까닭을 알 수 없습니다".into())
}
pub(crate) async fn ask(path: &str, id: &str, body: Option<Value>) -> Result<Value, String> {
    let b = body.map(|b| JsValue::from_str(&b.to_string())).unwrap_or(JsValue::NULL);
    let t = call("win", &[path.into(), id.into(), b]).await.map_err(|e| why(&e))?.as_string().unwrap_or_default();
    serde_json::from_str(&t).map_err(|_| "답을 읽지 못했습니다".to_string())
}

// ───────────────────────── 탐색기에서 연 문서 ─────────────────────────
/// 켜졌을 때 · 본체가 「밖에서열기」를 알렸을 때: 기다리는 문서가 있으면 엶
pub async fn check() {
    if !pg::server() || vq::print_win() || BUSY.with(|b| b.get()) { return; }
    let Ok(l) = ask("shell", "", None).await else { return };
    if let Some(d) = l.as_array().and_then(|l| l.last()).cloned() { offer(d).await; }
}
async fn offer(d: Value) {
    if let Some(o) = q("#winOpen") { o.remove(); }
    if !with(|a| a.unexported()).unwrap_or(true) { go(d, false).await; return; }
    let Some(body) = doc().body() else { return };
    let b = create("div", "keepbar"); b.set_id("winOpen");
    b.set_inner_html(&format!(r#"<span>「{}」을 열까요? 지금 작업에 저장하지 않은 것이 있습니다.</span><button class="on" data-r="save">저장하고 열기</button><button data-r="auto" title="자동 저장에만 남깁니다. 「불러오기」의 자동 저장 목록에서 되찾을 수 있습니다">자동 저장만 하고 열기</button><button data-r="no">열지 않기</button>"#, esc(&sv(&d["이름"]))));
    css(&b, "bottom", &format!("{}px", 96 + 78 * qa(".keepbar").len()));
    body.append_child(&b).ok();
    listen::<MouseEvent>(&b.clone(), "click", None, move |e| {
        if !e.is_trusted() { return; }
        let Some(x) = closest(&e.target(), "[data-r]") else { return };
        b.remove();
        let d = d.clone();
        match data(&x, "r").as_str() { "no" => spawn_local(async move { let _ = ask("shell/drop", &sv(&d["번호"]), Some(Value::Null)).await; check().await; }), r => { let s = r == "save"; spawn_local(go(d, s)) } }
    });
}
/// 지금 작업을 남긴 뒤 엶. 남기지 못하면 열지 않음
async fn go(d: Value, save_first: bool) {
    if BUSY.with(|b| b.replace(true)) { return; }
    if let Err(e) = open(&d, save_first).await { toast(&e); }
    BUSY.with(|b| b.set(false));
}
async fn open(d: &Value, save_first: bool) -> Result<(), String> {
    if ved::unsaved() { WAIT.with(|w| w.set(true)); return Err(words::VED_FIRST.into()); }
    let id = sv(&d["번호"]);
    if save_first {
        Reflect::set(&win(), &"__savedName".into(), &JsValue::NULL).ok();
        save::do_save(save::cur_doc_name()).await;
        if with(|a| a.unexported()).unwrap_or(true) { return Err("저장하지 못해 새 문서를 열지 않았습니다. 지금 작업은 그대로 있습니다".into()); }
    } else if with(|a| a.unexported()).unwrap_or(true) && save::auto_save(true).await.is_none() { return Err("자동 저장을 하지 못해 새 문서를 열지 않았습니다. 먼저 Ctrl+S로 저장해 주세요".into()); }
    if d["html"] == true {
        let f = call("winFile", &[id.as_str().into(), sv(&d["이름"]).into()]).await.map_err(|e| why(&e));
        let _ = ask("shell/drop", &id, Some(Value::Null)).await;
        leave(); pg::import_html(f?).await;
    } else {
        let r = match ask("shell/take", &id, Some(Value::Null)).await { Ok(r) => r, Err(e) => { let _ = ask("shell/drop", &id, Some(Value::Null)).await; return Err(e); } };
        let notes: Vec<String> = r["알림"].as_array().map(|x| x.iter().map(sv).collect()).unwrap_or_default();
        leave(); pg::open_base(sv(&r["이름"]), None).await;
        if !notes.is_empty() { pg::say_after(&notes.join(" · ")); }
    }
    Ok(())
}
/// 위에서 이미 남겼으므로 「나가시겠습니까」를 다시 묻지 않음. 열지 못했으면 곧 원래대로
fn leave() {
    Reflect::set(&win(), &"__pasLeave".into(), &true.into()).ok();
    let c = Closure::once_into_js(|| { Reflect::set(&win(), &"__pasLeave".into(), &false.into()).ok(); });
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 15_000);
}

/// 저장 폴더를 탐색기로. 마지막에 저장한 문서가 있으면 그것을 골라서
pub fn reveal() {
    let last = win().local_storage().ok().flatten().and_then(|s| s.get_item("pas-last-save").ok().flatten()).and_then(|v| v.split('|').next().map(String::from)).unwrap_or_default();
    spawn_local(async move { if let Err(e) = ask("reveal", &last, Some(Value::Null)).await { toast(&format!("폴더를 열지 못했습니다: {}", e)); } });
}
/// 탐색기에서 끌어다 놓은 문서 (그림이 아닌 것). true = 문서라서 여기서 맡음
pub fn dropped(files: &[web_sys::File]) -> bool {
    let is = |f: &web_sys::File, l: &[&str]| { let n = f.name().to_lowercase(); l.iter().any(|e| n.ends_with(e)) };
    let Some(f) = files.iter().find(|f| is(f, &[".folc", ".json", ".html", ".htm"])).cloned() else { return false };
    if files.len() > 1 { toast("문서는 하나씩 끌어다 놓아 주세요"); return true; }
    spawn_local(async move {
        if is(&f, &[".folc", ".json"]) { match JsFuture::from(f.text()).await.ok().and_then(|t| t.as_string()) { Some(t) => save::open_text(t, f.name()).await, None => toast("파일을 읽지 못했습니다") } }
        else if pg::server() { pg::import_html(f.into()).await; } else { toast("HTML은 PAS 프로그램으로 열었을 때 들여올 수 있습니다"); }
    });
    true
}

// ───────────────────────── 설정 창 ─────────────────────────
/// 갈래를 열 때마다 새로 넣음 (누르기를 이 상자에 이으므로 겹치지 않게)
pub const BOX: &str = r#"<div id="setWinBox"><div class="skel" aria-hidden="true"><i></i><i></i><i></i></div><p class="nt" role="status">윈도우 연결을 살펴보는 중입니다.</p></div>"#;
/// 설정 창이 그려진 뒤: 지금 상태를 물어 채움
pub fn fill() {
    let Some(b) = q("#setWinBox") else { return };
    if !pg::server() { b.set_inner_html(setwin::NEED); return; }
    // 체크도 click으로 받음: change는 프로그램이 누른 것도 사람이 누른 것처럼 옴
    listen::<MouseEvent>(&b, "click", None, |e| {
        if !e.is_trusted() { if closest(&e.target(), "#setWinBox input").is_some() { e.prevent_default(); } return; }
        if let Some(i) = e.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()).filter(|i| i.has_attribute("data-win")) { spawn_local(turn(json!({"id": data(&i, "win"), "켬": i.checked()}))); return; }
        let Some(x) = closest(&e.target(), "[data-winall]") else { return };
        if data(&x, "winall") == "on" { spawn_local(all_on()); } else { spawn_local(turn(json!({"모두되돌리기": true}))); }
    });
    spawn_local(async { let r = ask("win", "", None).await; draw(r); });
}
async fn turn(v: Value) {
    for i in qa("#setWinBox input,#setWinBox button") { let _ = i.set_attribute("disabled", ""); }
    let all = v["모두되돌리기"] == true;
    let r = ask("win", "", Some(v)).await;
    match r { Ok(s) => { draw(Ok(s)); toast(if all { "윈도우 연결을 모두 되돌렸습니다" } else { "바꿨습니다" }); } Err(e) => { toast(&e); let r = ask("win", "", None).await; draw(r); } }
}
/// 꺼진 것을 모두 켬 (남이 쓰는 것은 건드리지 않음 · 검은 창 숨기기는 연결이 아니므로 따로)
async fn all_on() {
    let l: Vec<String> = qa("#setWinBox input[data-win]").iter().filter_map(|e| e.dyn_ref::<HtmlInputElement>().filter(|i| !i.checked() && !i.disabled() && data(i, "win") != "win.hide").map(|i| data(i, "win"))).collect();
    for i in qa("#setWinBox input,#setWinBox button") { let _ = i.set_attribute("disabled", ""); }
    let mut bad = None;
    for id in l { if let Err(e) = ask("win", "", Some(json!({"id": id, "켬": true}))).await { bad = Some(e); break; } }
    let r = ask("win", "", None).await; draw(r);
    toast(&bad.unwrap_or_else(|| "윈도우 연결을 모두 켰습니다".into()));
}
fn draw(r: Result<Value, String>) {
    let Some(b) = q("#setWinBox") else { return };
    let r = match r { Ok(r) => r, Err(e) => { b.set_inner_html(&format!(r#"<p class="er" role="alert">상태를 읽지 못했습니다. {}</p>"#, esc(&e))); return } };
    if r["됨"] != true { b.set_inner_html(r#"<p class="off">윈도우에서 켰을 때 쓸 수 있습니다.</p>"#); return; }
    let mut h = String::from("<p>파일 탐색기에서 바로 열고 PDF로 만듭니다. 켠 것만 이 계정에 적고, 끄면 지웁니다.</p>");
    let l = r["항목"].as_array().cloned().unwrap_or_default();
    for (kind, title) in [("메뉴", "파일 우클릭 메뉴"), ("바로가기", "바로가기"), ("창", "프로그램 창")] {
        let rows: String = l.iter().filter(|x| x["갈래"] == kind).map(|x| {
            let s = sv(&x["상태"]);
            format!(r#"<label class="winr"><input type="checkbox" role="switch" data-win="{}"{}{}> <span><b>{}</b><small>{}{}</small></span></label>"#, esc(&sv(&x["id"])), if s == "켬" { " checked" } else { "" }, if s == "남" { " disabled" } else { "" }, esc(&sv(&x["이름"])), esc(&sv(&x["설명"])), if sv(&x["까닭"]).is_empty() { String::new() } else { format!(" <i>{}</i>", esc(&sv(&x["까닭"]))) })
        }).collect();
        if !rows.is_empty() { h += &format!(r#"<div class="winh">{}</div>{}"#, title, rows); }
    }
    h += r#"<div class="acts"><button type="button" class="sm" data-winall="on">모두 켜기</button><button type="button" class="sm" data-winall="off">모두 되돌리기</button></div><p>윈도우 11에서는 우클릭한 뒤 「추가 옵션 표시」(Shift+F10)를 누르면 보입니다. 파일을 100개 넘게 고르면 메뉴가 나오지 않습니다.</p>"#;
    b.set_inner_html(&h);
}
