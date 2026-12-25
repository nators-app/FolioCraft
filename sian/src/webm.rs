//! 웹 모드 (작가 12-25) — HTML을 원본 모양 그대로 여는 길. 화면은 v9/웹모드.js, 여기서는 파일 고르기와 권하기만
use super::*;
use super::words as w;
use web_sys::HtmlInputElement;

fn why(e: &JsValue) -> String { Reflect::get(e, &"message".into()).ok().and_then(|m| m.as_string()).unwrap_or_default() }
async fn open(f: JsValue) {
    if let Some(p) = q("#loadPop") { cls(&p, "on", false); }
    if let Err(e) = call("webOpen", &[f]).await { toast(&format!("{}: {}", w::WEB_FAIL, why(&e))); }
}
/// 칸으로 바꾸지 못한 HTML: 까닭과 함께 웹 모드를 권함
pub fn offer(f: JsValue, e: &JsValue) {
    if why(e).starts_with(w::WRITE_FAIL) { toast(&format!("{}: {}", w::HTML_FAIL, why(e))); return; } // 저장을 못 한 것은 HTML 탓이 아님
    ui::confirm(w::WEB_ASK, w::WEB_WHY, w::WEB_OK, false, move || spawn_local(open(f)));
}
pub fn wire() {
    let Some(i) = q("#ldWeb") else { return };
    listen::<web_sys::Event>(&i, "change", None, |e| {
        let Some(inp) = e.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
        let Some(f) = inp.files().and_then(|l| l.get(0)) else { return };
        inp.set_value("");
        spawn_local(open(f.into()));
    });
}
