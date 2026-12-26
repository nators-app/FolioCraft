//! v2.6.18 하던 작업 이어서 — 작가 12-25: 「업데이트 전에 자동저장 돌리고 업데이트가 끝나면 자동저장한걸 불러오는 기능」
//! 화면을 새로 만들면(새 버전 · 다시 켜기) 브라우저 보관 이름이 달라져 저장하지 않은 작업이 화면에서 사라지던 것을 고침
//! - 새 버전으로 바꾼 뒤 처음 켜짐: 바꾸기 바로 앞의 자동 저장을 저절로 불러옴
//! - 그냥 다시 켰는데 자동 저장이 마지막 저장보다 새것: 「이어서 하기」를 물어봄
use super::*;
use super::words as w;

thread_local! { static HAD: std::cell::Cell<bool> = const { std::cell::Cell::new(true) }; }
const POS: &str = "pas-pos";
const SKIP: &str = "pas-resume-skip";
/// 다른 문서로 떠날 때 (새 문서 · 최근 문서): 앞 문서의 자리로 굴리지 않음
const TOP: &str = "pas-top";
pub fn from_top() { if let Ok(Some(s)) = win().session_storage() { let _ = s.set_item(TOP, "1"); } }

fn ls() -> Option<web_sys::Storage> { win().local_storage().ok().flatten() }
/// 시작할 때: 이 화면에 이미 보관된 작업이 있나 (있으면 그대로 씀). 남은 보관 정리는 keep.js
pub fn note(key: &str) { HAD.with(|h| h.set(ls().and_then(|s| s.get_item(key).ok().flatten()).is_some() && !keep::missed())); }

/// 창을 다시 불러오기 직전: 보던 페이지와 자리
pub fn keep_pos() {
    let _ = with(|a| {
        let Some(sh) = sheet_of(a.cur) else { return };
        let v = json!({"p": a.cur, "y": sh.get_bounding_client_rect().top(), "t": now_ms()});
        if let Ok(Some(s)) = win().session_storage() { let _ = s.set_item(POS, &v.to_string()); }
    });
}
fn go_pos() {
    let Ok(Some(s)) = win().session_storage() else { return };
    if s.get_item(TOP).ok().flatten().is_some() { let _ = s.remove_item(TOP); let _ = s.remove_item(POS); return; }
    let Some(v) = s.get_item(POS).ok().flatten().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return };
    let _ = s.remove_item(POS);
    if now_ms() - fv(&v["t"]) > 300_000.0 { return; }
    let p = v["p"].as_u64().unwrap_or(0) as usize;
    let Some(sh) = sheet_of(p) else { return };
    if he(&sh).offset_parent().is_none() { return; }
    let Some(b) = view::board() else { return };
    b.set_scroll_top(b.scroll_top() + (sh.get_bounding_client_rect().top() - fv(&v["y"])).round() as i32);
    with(|a| a.set_cur(p));
}

pub async fn run() {
    let r = Reflect::get(&win(), &"__pasResume".into()).ok().filter(|v| v.is_object());
    let print = win().location().hash().unwrap_or_default().starts_with("#print");
    if print { return; }
    keep::ready();
    let take = r.as_ref().and_then(|r| Reflect::get(r, &"take".into()).ok()).map(|v| v.is_truthy()).unwrap_or(false);
    let (Some(r), false) = (r, HAD.with(|h| h.get())) else {
        go_pos();
        if take && keep::went_on() { toast(w::RESUME_DONE); }
        keep::tell(0.0);
        return;
    };
    let doc_t = Reflect::get(&r, &"docT".into()).ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
    let Some((slot, t)) = newest().await else { go_pos(); keep::tell(0.0); return };
    let skip = ls().and_then(|s| s.get_item(SKIP).ok().flatten()).and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0);
    let newer = after(t, skip, now_ms());
    if take && newer && (now_ms() - t).abs() < 600_000.0 {
        if restore(slot, t).await { toast(w::RESUME_DONE); }
        go_pos();
        return;
    }
    let ask = t > doc_t + 2000.0 && newer;
    if !keep::tell(if ask { t } else { 0.0 }) && ask { offer(slot, t); }
}
async fn newest() -> Option<(f64, f64)> {
    let r = call("autoList", &[]).await.ok()?;
    let g = |x: &JsValue, k: &str| Reflect::get(x, &k.into()).ok().and_then(|v| v.as_f64());
    Array::from(&Reflect::get(&r, &"items".into()).ok()?).iter().filter_map(|x| Some((g(&x, "o")?, g(&x, "slot")?, g(&x, "t")?))).max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| (x.1, x.2)) // o = 쓴 차례 (시계가 앞서 있던 때의 것이 늘 새것으로 보이지 않게)
}
/// 이 자동 저장이 「다시 묻지 않음」으로 둔 때보다 뒤의 것인가. 시계가 앞서 있던 때의 것에 답했으면 그것만 다시 묻지 않음 (그 뒤의 진짜 작업까지 묻지 않게 되던 것)
fn after(t: f64, skip: f64, now: f64) -> bool { if skip > now + 60_000.0 { t != skip } else { t > skip } }
/// 지금까지의 자동 저장은 다시 묻지 않음
pub fn skip_now() { if let Some(s) = ls() { let _ = s.set_item(SKIP, &now_ms().to_string()); } }
/// 아직 파일로 저장한 것은 아님
fn unsaved() { with(|a| { a.exp_sig.clear(); a.count(); keep::mark(&a.key, !keep::missed()); }); }
/// v2.6.20 「열기」 목록의 자동 저장: 지금 문서의 것이면 그 위에 얹고(되돌리기 됨), 다른 문서의 것이면 그 문서로 엶
pub async fn open_auto(slot: f64, text: String) {
    let v = serde_json::from_str::<Value>(&text).unwrap_or_default();
    if !pg::server() || sv(&v["바탕"]["지문"]).is_empty() || with(|a| save::mine(a, &v)).unwrap_or(true) {
        // 하던 작업을 먼저 자동 저장에 남김 (못 남기면 열지 않음). 연 글은 이미 손에 있어 그 칸이 덮여도 됨
        if save::keep_first().await.is_none() { return; }
        save::load_text(text, format!("자동 저장 {}번", slot)).await;
        unsaved();
    } else { opens::gate(w::AUTO_ASK, move || spawn_local(async move { if restore_text(text).await { toast(w::RESUME_DONE2); } })); }
}
/// 자동 저장 → 화면. 같은 바탕이면 손본 그대로, 다르면 문서로 저장해 그 문서를 엶
async fn restore(slot: f64, t: f64) -> bool {
    let Some(text) = call("autoGet", &[JsValue::from_f64(slot), JsValue::from_f64(t)]).await.ok().and_then(|v| v.as_string()) else { return false };
    if text.is_empty() { toast(w::AUTO_MOVED); return false; }
    restore_text(text).await
}
async fn restore_text(text: String) -> bool {
    let Ok(v) = serde_json::from_str::<Value>(&text) else { return false };
    if !pg::server() || with(|a| save::mine(a, &v)).unwrap_or(false) {
        save::load_text(text, w::RESUME_FROM.into()).await;
        info::clear_undo();
        unsaved();
        return true;
    }
    let files: Vec<(String, String)> = v["그림"].as_object().map(|o| o.keys().map(|k| k.rsplit('/').next().unwrap_or(k).to_string()).collect::<Vec<_>>()).unwrap_or_default().into_iter()
        .filter_map(|f| with(|a| a.imgs.iter().find(|(_, i)| i.added && i.file == f).map(|(k, _)| k.clone())).flatten().map(|k| (k, f))).collect();
    let of = sv(&v["바탕"]["이름"]);
    let mut name = save::doc_name(&of);
    let arr = save::one_file(&name, &text);
    save::pic_files(&files, &arr).await;
    let how = save::save_new(&arr, &of, &mut name).await.ok().and_then(|v| v.as_string()).unwrap_or_default();
    if how.is_empty() || how == "download" || how == "blocked" { toast(w::RESUME_FAIL); return false; }
    Reflect::set(&win(), &"__pasLeave".into(), &true.into()).ok();
    // 저장한 적이 없는 새 그림은 그 그림을 넣은 브라우저에만 있음: 빈칸으로 열리는 까닭을 알림
    let have: Vec<String> = call("listFiles", &["그림".into(), "".into()]).await.ok().filter(|l| Array::is_array(l)).map(|l| Array::from(&l).iter().filter_map(|x| Reflect::get(&x, &"name".into()).ok().and_then(|v| v.as_string())).collect()).unwrap_or_default();
    let miss = v["그림"].as_object().map(|o| o.keys().filter(|k| { let f = k.rsplit('/').next().unwrap_or(k); !f.is_empty() && !have.iter().any(|h| h == f) }).count()).unwrap_or(0);
    pg::open_base_say(name, None, &if miss > 0 { w::open_pic_miss(miss) } else { String::new() }).await;
    false
}
fn offer(slot: f64, t: f64) {
    let b = create("div", "");
    b.set_id("resBar");
    let d = js_sys::Date::new(&JsValue::from_f64(t));
    b.set_inner_html(&format!(r#"<span>{}</span><button class="on" data-r="1">{}</button><button data-r="0">{}</button>"#, w::resume_ask(d.get_month() + 1, d.get_date(), d.get_hours(), d.get_minutes()), w::RESUME_YES, w::RESUME_NO));
    doc().body().unwrap().append_child(&b).ok();
    listen::<MouseEvent>(&b.clone(), "click", None, move |e| {
        let Some(x) = closest(&e.target(), "[data-r]") else { return };
        b.remove();
        if data(&x, "r") == "1" { spawn_local(async move { if restore(slot, t).await { toast(w::RESUME_DONE2); } }); }
        else if let Some(s) = ls() { let _ = s.set_item(SKIP, &t.to_string()); }
    });
}

#[cfg(test)]
mod tests {
    #[test] fn answer_to_a_future_one_does_not_hide_later_work() {
        let now = 1_000_000_000.0;
        assert!(super::after(now - 5.0, now - 900.0, now) && !super::after(now - 900.0, now - 900.0, now) && !super::after(now - 950.0, now - 900.0, now));
        assert!(!super::after(now + 9e7, now + 9e7, now) && super::after(now - 5.0, now + 9e7, now));
    }
}
