//! 본체 없는 웹 화면의 기억 — 내 문서 Nators-app\FolioCraft\Cartea (폴더를 고르기 전에는 브라우저 안)
//! 파일을 읽고 쓰는 일은 demo/보관.js 의 __fcStore, 글을 고치는 일은 core 의 memops
use super::*;
use pas_core::{dmap, memops};
use serde_json::Map;

fn store() -> Option<JsValue> { Reflect::get(&win(), &"__fcStore".into()).ok().filter(|v| v.is_object()) }
pub fn on() -> bool { store().is_some() }
/// 웹에서 API 키로 AI를 부르는 기능이 켜졌는가 (꺼져 있으면 키 넣는 칸을 보이지 않음)
pub fn ai() -> bool { !pg::server() && store().and_then(|s| Reflect::get(&s, &"ai".into()).ok()).map(|v| v.is_truthy()).unwrap_or(false) }
/// 키 없이 바깥 AI의 답을 적어 넣는 「AI 조언」 칸이 켜졌는가. 켜졌으면 미리 적은 예시 조언 목록
pub fn tips() -> Option<Value> {
    if pg::server() { return None; }
    let v = Reflect::get(&store()?, &"tips".into()).ok().filter(|v| v.is_object())?;
    js_sys::JSON::stringify(&v).ok().and_then(|t| t.as_string()).and_then(|t| serde_json::from_str(&t).ok())
}
/// 제안을 이 브라우저 안에 둘 수 있는가
pub fn has_box() -> bool { ai() || tips().is_some() }
/// 설정 창에 웹 전용 줄을 그림
pub fn draw(what: &str, at: &str) {
    let (Some(s), Some(h)) = (store(), q(at)) else { return };
    let d = match h.query_selector("[data-fc]").ok().flatten() { Some(d) => d, None => { let d = create("div", ""); if h.append_child(&d).is_err() { return; } d } };
    if let Some(f) = Reflect::get(&s, &what.into()).ok().and_then(|f| f.dyn_into::<Function>().ok()) { let _ = f.call1(&s, &d); }
}
async fn go(name: &str, a: &JsValue) -> Result<JsValue, String> {
    let e = |x: JsValue| x.as_string().or_else(|| Reflect::get(&x, &"message".into()).ok().and_then(|m| m.as_string())).unwrap_or_else(|| "저장 자리를 쓰지 못했습니다".into());
    let s = store().ok_or("저장 자리가 없습니다")?;
    let f: Function = Reflect::get(&s, &name.into()).map_err(e)?.dyn_into().map_err(e)?;
    let p: Promise = f.call1(&s, a).map_err(e)?.dyn_into().map_err(e)?;
    JsFuture::from(p).await.map_err(e)
}
async fn put_to(o: JsValue, name: &str, a: &[JsValue]) -> Result<JsValue, JsValue> {
    let f: Function = Reflect::get(&o, &name.into())?.dyn_into()?;
    JsFuture::from(Promise::resolve(&f.apply(&o, &a.iter().collect::<Array>())?)).await
}
/// 부르기.js 의 __fcAi 에 묻기
pub async fn ask(name: &str, a: &[JsValue]) -> Result<JsValue, JsValue> { put_to(Reflect::get(&win(), &"__fcAi".into())?, name, a).await }
/// 보관.js 의 제안 칸
pub async fn boxed(name: &str, a: &[JsValue]) -> Result<JsValue, JsValue> { put_to(Reflect::get(&store().ok_or(JsValue::NULL)?, &"box".into())?, name, a).await }
fn now() -> (String, String) {
    let d = js_sys::Date::new_0();
    let v = [d.get_full_year(), d.get_month() + 1, d.get_date(), d.get_hours(), d.get_minutes(), d.get_seconds()];
    (format!("{}-{:02}-{:02} {:02}:{:02}", v[0], v[1], v[2], v[3], v[4]), format!("{}{:02}{:02}-{:02}{:02}{:02}", v[0], v[1], v[2], v[3], v[4], v[5]))
}
/// 답이 달린 도장 (지금 문서의 것만)
fn stamps(d: &Value) -> Vec<Value> {
    let pages = dmap::pages(&d["배치표"]);
    d["편집"]["도장"].as_array().into_iter().flatten().filter(|s| !sv(&s["답"]).is_empty()).take(60).map(|s| {
        let p = s["쪽"].as_u64();
        json!({"project": p.and_then(|p| pages.get(p as usize)).map(|p| p["project"].clone()).unwrap_or(json!("공통")), "page": p.map(|x| x + 1), "tag": sv(&s["칸이름"]), "memo": sv(&s["메모"]), "answer": sv(&s["답"]), "when": sv(&s["처리한때"])})
    }).collect()
}
/// AI에게 줄 기억: 설치판과 같이 고르고(core memops), 나가기 전에 개인 값을 가림
async fn recall(body: &Value) -> Result<Value, String> {
    let project = sv(&body["project"]);
    if !project.is_empty() && !pas_core::memo::project_ok(&project) { return Err("그런 프로젝트가 없습니다".into()); }
    let d = with(|a| save::pack_doc(a, false).0).ok_or("화면이 준비되지 않았습니다")?;
    let m = Box::pin(run(json!({}))).await?;
    let mut out = memops::recall(&d, &m, stamps(&d), &project, &sv(&body["query"]));
    let (extra, re) = (memops::personal(&d), js_sys::RegExp::new(memops::SECRETS, "g"));
    memops::each(&mut out, &|t| { let mut t = t.to_string(); for x in &extra { t = t.replace(x.as_str(), "[가림]"); } js_sys::JsString::from(t).replace_by_pattern(&re, "[가림]").into() });
    Ok(out)
}
pub async fn run(body: Value) -> Result<Value, String> {
    if body["op"] == "recall" { return recall(&body).await; }
    let how = if sv(&body["op"]).is_empty() { "memoRead" } else { "memo" };
    // 파일을 읽어 넘겨받고, 바뀐 파일만 돌려줌 (그 사이 다른 창이 끼어들지 못함)
    let f = Closure::once_into_js(move |files: String| -> Result<JsValue, JsValue> {
        let mut m: Map<String, Value> = serde_json::from_str(&files).unwrap_or_default();
        let (when, stamp) = now();
        let ch = memops::run(&mut m, &body, &when, &stamp).map_err(|e| JsValue::from_str(&e))?;
        Ok(json!({"files": ch, "reply": memops::list(&m)}).to_string().into())
    });
    let t = go(how, &f).await?.as_string().ok_or("답이 비어 있습니다")?;
    let mut v: Value = serde_json::from_str(&t).map_err(|_| "답을 읽지 못했습니다".to_string())?;
    v["stamps"] = json!(with(|a| save::pack_doc(a, false).0).map(|d| stamps(&d)).unwrap_or_default());
    Ok(v)
}
/// 폴더를 처음 고를 때: 브라우저 안의 기억을 폴더로 합칠 파일 (보관.js 가 부름)
#[wasm_bindgen]
pub fn fc_merge(into: &str, from: &str) -> String {
    let p = |t: &str| serde_json::from_str::<Map<String, Value>>(t).unwrap_or_default();
    json!(memops::merge(&p(into), &p(from))).to_string()
}
