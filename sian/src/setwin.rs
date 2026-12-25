//! 설정 창 하나 — 화면 · 저장 · 윈도우 연결 · 업데이트 · AI · 단축키. 값은 있던 자리를 그대로 씀
//! (화면 = view.rs의 값, 자동 저장 = 저장 창의 체크, 업데이트 = report_page.js 판과 업데이터 · 모두 화면설정.json으로 이 PC에 남음)
use super::*;

fn js(name: &str) -> Option<Function> { Reflect::get(&win(), &name.into()).ok().and_then(|f| f.dyn_into::<Function>().ok()) }
fn hide() { if let Some(d) = q("#setDlg") { cls(&d, "on", false); } if let Some(e) = doc().active_element() { let _ = he(&e).blur(); } cline::focus(); }
fn dlg() -> Option<Element> {
    if let Some(d) = q("#setDlg") { return Some(d); }
    let d = create("div", "bld"); d.set_id("setDlg");
    doc().body()?.append_child(&d).ok()?;
    listen::<MouseEvent>(&d, "click", None, |e| {
        let t = e.target();
        if closest(&t, ".bclose").is_some() || closest(&t, ".bwin").is_none() { hide(); return; }
        let Some(b) = closest(&t, "[data-set]") else { return };
        match data(&b, "set").as_str() {
            "ai" => { hide(); if let Some(f) = js("__sianAi") { let _ = f.call0(&JsValue::NULL); } }
            "prop" => { hide(); if let Some(x) = q("#bProp") { he(&x).click(); } }
            "keys" => { hide(); howto::keys(); }
            "news" => { hide(); howto::versions(); }
            "reveal" => { if e.is_trusted() { winlink::reveal(); } }
            "folder" => { hide(); acts::run("file.saveas"); }
            _ => {}
        }
    });
    listen::<web_sys::Event>(&d, "change", None, |e| {
        let Some(i) = e.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()).filter(|i| i.id() == "setAuto") else { return };
        // 저장 창의 체크와 같은 값 (그쪽 듣기가 적고 알림)
        view::put("pas-auto-on", if i.checked() { "1" } else { "0" });
        if let Some(s) = q("#svAuto").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) { s.set_checked(i.checked()); }
        toast(if i.checked() { "10분마다 자동 저장합니다" } else { "자동 저장을 껐습니다" });
    });
    hub::cap::<KeyboardEvent>("keydown", |e| { if e.key() == "Escape" && q("#setDlg.on").is_some() { e.prevent_default(); e.stop_immediate_propagation(); hide(); } });
    Some(d)
}
/// check = 메뉴 「업데이트 확인」: 업데이트 자리로 가서 바로 확인
pub fn open(check: bool) {
    let Some(d) = dlg() else { return };
    let auto = view::get("pas-auto-on", "1") != "0";
    let dir = q("#expDir").and_then(|e| e.text_content()).map(|t| t.trim_start_matches(['·', '→', ' ']).trim().to_string()).unwrap_or_default();
    let ai = if js("__sianAi").is_some() { r#"<button type="button" class="sm" data-set="ai">AI 연결…</button>"# } else { "" };
    d.set_inner_html(&format!(r#"<div class="bwin howw setw" role="dialog" aria-label="설정"><div class="bh"><b>설정</b><span class="sp"></span><button class="bclose" type="button">닫기</button></div><div class="howb">
<h4 id="setView">화면</h4><div class="vsets"></div>
<h4 id="setSave">저장</h4><label class="ck"><input type="checkbox" id="setAuto"{}> 10분마다 자동 저장</label><div class="brow">저장 폴더: {} <button type="button" class="sm" data-set="reveal" title="마지막에 저장한 문서를 골라서 보여 줍니다">폴더 열기</button><button type="button" class="sm" data-set="folder">저장 창 열기…</button></div>
{}
<h4 id="setUpdH">업데이트</h4><div id="setUpd"></div><div class="brow"><button type="button" class="sm" data-set="news">지난 버전 내용 보기</button></div>
<h4 id="setAi">AI</h4><div class="brow">{}<button type="button" class="sm" data-set="prop">AI 제안 보기</button></div>
<h4 id="setKeys">단축키</h4><div class="brow"><button type="button" class="sm" data-set="keys">단축키 모두 보기</button></div></div></div>"#,
        if auto { " checked" } else { "" }, esc(if dir.is_empty() { "아직 모름" } else { &dir }), winlink::section(), ai));
    cls(&d, "on", true);
    view::draw(); winlink::fill();
    if let (Some(f), Some(h)) = (js("__pasUpdPanel"), q("#setUpd")) { let _ = f.call2(&JsValue::NULL, &h, &check.into()); }
    if check { if let Some(h) = q("#setUpdH") { h.scroll_into_view(); } }
    if let Some(i) = d.query_selector(".bclose").ok().flatten() { let _ = he(&i).focus(); }
}
