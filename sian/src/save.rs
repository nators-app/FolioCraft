//! 저장하기 · 불러오기 · 자동 저장 · 배치표 내보내기 (시안 v9.3)
//! - 저장하기 = PAS 문서 `<이름>_<YYYYMMDD-HHMMSS>.pas.json` (배치표 + 편집 + 통합정보 + 그림 목록 + 기록 + 판번호)
//!   추가 그림은 문서 옆 `그림\` 폴더에 파일로 (base64로 넣지 않음). Ctrl+S = 지금 폴더에 새 이름으로 바로 (덮어쓰지 않음)
//! - 배치표 내보내기 = `배치표_손봄_*.json` (P-002가 다시 읽는 배치표만) — 저장과 이름이 확실히 다름
//! - 자동 저장: 10분마다, 바뀐 것이 있을 때만 · 1~10번 칸에 가장 오래된 것부터 덮어 씀 (작가 12-26 「10개 정도 가장 오래된것부터」) — PAS 문서와 같은 모양(그림은 브라우저 안에 둠)
//! - 불러오기: PAS 문서(.pas.json, 같은 폴더 `그림\`에서 그림을 읽음) · 예전 저장 파일(배치표_저장_*.json) · HTML · 자동 저장 10칸
use super::*;
use pas_core::docname;

/// 자동 저장 칸 수 (시안틀.html 다리의 AUTO_N과 같게)
pub const AUTO_N: i32 = 10;
thread_local! { static LAST_AUTO: RefCell<String> = RefCell::new(String::new()); }
/// 자동 저장 간격(분) — v2.6.25 작가 12-25 「n분마다 자동저장 … 1분~60분으로」
pub fn auto_min() -> i32 { view::get("pas-auto-min", "10").trim().parse::<i32>().unwrap_or(10).clamp(1, 60) }
thread_local! { static AUTO_T: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) }; }
/// 저장 창과 설정 창에 같이 쓰는 줄
pub fn auto_row(id: &str) -> String {
    let m = auto_min();
    format!(r#"<label class="ck"><input type="checkbox" id="{}"{}> 자동 저장</label> <label class="amin"><input type="number" class="autoMin" min="1" max="60" step="1" value="{}" aria-label="자동 저장 간격(분)"> 분마다</label> <small class="autoSay">{}</small>"#, id, if auto_on() { " checked" } else { "" }, m, auto_say(m))
}
fn auto_say(m: i32) -> String { format!("{}개까지 남기고 가장 오래된 것부터 덮어 씁니다 (최근 {}분쯤)", AUTO_N, m * AUTO_N) }
/// 설정 창의 자동 저장 줄 (값과 바꾸는 길은 저장 창과 같음)
pub fn auto_line() -> String {
    let m = auto_min();
    setwin::row("자동 저장", &format!(r#"<label class="tgl"><input type="checkbox" role="switch" id="setAuto" aria-label="자동 저장"{}></label><input type="number" class="autoMin num" min="1" max="60" step="1" value="{}" aria-label="자동 저장 간격(분)"><span>분마다</span>"#, if auto_on() { " checked" } else { "" }, m), &format!(r#"<p class="nt autoSay">{}</p>"#, auto_say(m)))
}
/// 켬 · 분을 바꿈 (두 창의 값을 같게)
pub fn auto_change(e: &web_sys::Event) -> bool {
    let Some(i) = e.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return false };
    if i.id() == "svAuto" || i.id() == "setAuto" { view::put("pas-auto-on", if i.checked() { "1" } else { "0" }); }
    else if has(&i, "autoMin") {
        match i.value().trim().parse::<f64>() { Ok(v) if v.is_finite() => view::put("pas-auto-min", &(v.round() as i32).clamp(1, 60).to_string()), _ => {} }
        view::put("pas-auto-on", "1");
    } else { return false; }
    let (on, m) = (auto_on(), auto_min());
    AUTO_T.with(|t| t.set(now_ms()));
    for x in qa("#svAuto,#setAuto") { if let Ok(x) = x.dyn_into::<HtmlInputElement>() { x.set_checked(on); } }
    for x in qa(".autoMin") { if let Ok(x) = x.dyn_into::<HtmlInputElement>() { x.set_value(&m.to_string()); } }
    for x in qa(".autoSay") { x.set_text_content(Some(&auto_say(m))); }
    toast(&if on { format!("{}분마다 자동 저장합니다", m) } else { "자동 저장을 껐습니다".into() });
    true
}

fn ls() -> Option<web_sys::Storage> { win().local_storage().ok().flatten() }
fn auto_on() -> bool { ls().and_then(|s| s.get_item("pas-auto-on").ok().flatten()).map(|v| v != "0").unwrap_or(true) }
pub fn stamp_s() -> String { let d = js_sys::Date::new_0(); format!("{}{:02}{:02}-{:02}{:02}{:02}", d.get_full_year(), d.get_month() + 1, d.get_date(), d.get_hours(), d.get_minutes(), d.get_seconds()) }
pub fn hm(t: f64) -> String { let d = js_sys::Date::new(&JsValue::from_f64(t)); format!("{:02}-{:02} {:02}:{:02}", d.get_month() + 1, d.get_date(), d.get_hours(), d.get_minutes()) }

/// 바탕 배치표의 쪽 · 칸 모양 지문 — 같은 시안에서 저장한 것인지 알아봄
pub fn base_sig(plan: &Value) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    let mut add = |s: &str| for b in s.bytes() { h ^= b as u64; h = h.wrapping_mul(0x100000001b3); };
    // 이름만 있는 큰 도형은 알맹이를 넣어 셈 (한 페이지씩)
    match plan["쪽"].as_array() {
        Some(l) => { add("["); for (i, p) in l.iter().enumerate() { if i > 0 { add(","); } let mut one = json!({"쪽": [p]}); pool::full_plan(&mut one); add(&one["쪽"][0].to_string()); } add("]"); }
        None => add(&plan["쪽"].to_string()),
    }
    format!("{:016x}", h)
}
thread_local! { static SIGS: RefCell<(u32, String, String)> = const { RefCell::new((0, String::new(), String::new())) }; }
/// 페이지 차례를 바꾼 배치표의 지문은 쓸 때 셈함 (긴 문서에서 옮길 때마다 모든 도형을 읽지 않게)
pub fn sig_later() -> String { SIGS.with(|s| { let mut s = s.borrow_mut(); s.0 += 1; format!("~{}", s.0) }) }
/// 칸이 하나도 없는 배치표인가 (새로 만든 빈 문서)
pub fn no_cells(plan: &Value) -> bool { plan["쪽"].as_array().map(|l| l.iter().all(|p| p["블록"].as_array().map(|b| b.is_empty()).unwrap_or(true))).unwrap_or(false) }
/// 저장 문서 v가 지금 문서의 것인가. 빈 문서끼리는 지문이 같으므로 이름까지 봄
pub fn mine(a: &App, v: &Value) -> bool { sv(&v["바탕"]["지문"]) == base_of(a) && !(no_cells(&a.plan) && !sv(&v["바탕"]["이름"]).is_empty() && sv(&v["바탕"]["이름"]) != a.plan_name) }
/// 지금 배치표의 지문
pub fn base_of(a: &App) -> String {
    if !a.base.starts_with('~') { return a.base.clone(); }
    if let Some(x) = SIGS.with(|s| { let s = s.borrow(); (s.1 == a.base).then(|| s.2.clone()) }) { return x; }
    let x = pool::ask_sig(&a.plan).unwrap_or_else(|| base_sig(&a.plan));
    SIGS.with(|s| { let mut s = s.borrow_mut(); s.1 = a.base.clone(); s.2 = x.clone(); });
    x
}
fn kv_key(a: &App, k: &str) -> String { format!("{}:{}", a.key, k) }
fn kv_get(a: &App, k: &str) -> Option<String> { ls().and_then(|s| s.get_item(&kv_key(a, k)).ok().flatten()) }
fn kv_set(a: &App, k: &str, v: &str) { if let Some(s) = ls() { let _ = s.set_item(&kv_key(a, k), v); } }
/// PAS 문서 (명세 1절) · 추가 그림 (id, 파일) · 손본 칸 수. bump = 판번호 +1 (저장하기), 자동 저장은 그대로
pub fn pack_doc(a: &App, bump: bool) -> (Value, Vec<(String, String)>, usize) {
    let (mut plan, n, files, _) = a.build_plan();
    if let Some(o) = plan.as_object_mut() { o.remove("편집상태"); o.remove("추가그림_데이터"); o.insert("내견본".into(), a.lib.clone()); }
    // 연 문서에 이미 있던 그림은 폴더에 파일로 있으므로 뺌 (저장할 때마다 「새 그림을 읽지 못해」라고 하던 것)
    let fl: Vec<(String, String)> = files.iter().filter(|s| a.imgs[*s].added).map(|s| (s.clone(), a.imgs[s].file.clone())).collect();
    let mut pics = Map::new();
    for (_, f) in &fl { if !f.is_empty() { pics.insert(format!("추가그림/{}", f), json!(format!("그림/{}", f))); } }
    let ver: i64 = kv_get(a, "판번호").and_then(|v| v.parse().ok()).unwrap_or(0) + if bump { 1 } else { 0 };
    if bump { kv_set(a, "판번호", &ver.to_string()); }
    let now = stamp_s();
    let made = kv_get(a, "만든때").unwrap_or_else(|| { kv_set(a, "만든때", &now); now.clone() });
    let mut doc = json!({"PAS문서": 1, "판번호": ver, "만든때": made, "고친때": now, "바탕": {"지문": base_of(a), "이름": a.plan_name}});
    // 큰 것은 베끼지 않고 옮겨 담음 (200~300장이면 수십 MB)
    let o = doc.as_object_mut().unwrap();
    for (k, v) in [("배치표", plan), ("편집", pool::expand_lean({ let mut e = serde_json::to_value(&a.s).unwrap_or_default(); if let Some(o) = e.as_object_mut() { o.remove("쪽차례"); } e })), ("통합정보", info::set_now()), ("그림", Value::Object(pics)), ("기록", log::all())] { o.insert(k.into(), v); }
    (doc, fl, n)
}
pub fn one_file(name: &str, text: &str) -> Array {
    let (arr, o) = (Array::new(), js_sys::Object::new());
    Reflect::set(&o, &"name".into(), &name.into()).ok();
    if let Ok(b) = out::blob(text.as_bytes(), "application/json") { Reflect::set(&o, &"blob".into(), &b).ok(); }
    arr.push(&o); arr
}
/// 문서 이름 → `<이름>_<초 단위 시각>.folc` (꼬리 시각 · 확장자는 새로)
pub fn doc_name(n: &str) -> String {
    let mut n = docname::stem(n.trim()).to_string();
    n = n.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
    // 끝에 붙은 예전 시각(_YYYYMMDD-HHMMSS 또는 _YYYYMMDD-HHMM)은 떼고 새로
    if let Some(i) = n.rfind('_') { let t = &n[i + 1..]; if (t.len() == 15 || t.len() == 13) && t.chars().all(|c| c.is_ascii_digit() || c == '-') && t.contains('-') { n.truncate(i); } }
    if n.trim().is_empty() { n = "포트폴리오".into(); }
    format!("{}_{}{}", n.trim(), stamp_s(), docname::EXT)
}
fn base_name(n: &str) -> String { let x = doc_name(n); x[..x.rfind('_').unwrap_or(x.len())].to_string() }
fn set_dir_label(t: &str) { for id in ["#expDir", "#svDir"] { if let Some(e) = q(id) { e.set_text_content(Some(t)); } } }
/// 지금 문서 폴더의 이름과 전체 길을 보임 (본체가 있을 때)
pub async fn show_dir() {
    let Some(v) = call("dirNow", &[]).await.ok().and_then(|v| v.as_string()).and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return };
    set_dir_label(&format!("→ {}", sv(&v["이름"])));
    if let Some(p) = q("#svPath") { p.set_inner_html(&format!("{}{}", esc(&sv(&v["길"])), if v["처음"] == json!(true) { "" } else { r#" <button class="sm" id="svBase">원래 폴더로</button>"# })); }
}
/// 윈도우 폴더 창으로 문서 폴더 바꾸기. 바꿨으면 참
pub async fn pick_server(to: &str) -> bool { match pick_why(to).await { Ok(b) => b, Err(e) => { toast(&e); false } } }
/// 위와 같되 바꾸지 못한 까닭을 돌려줌 (설정 창은 그 줄 바로 밑에 보임)
pub async fn pick_why(to: &str) -> Result<bool, String> {
    thread_local! { static ON: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
    if ON.with(|o| o.replace(true)) { return Err("폴더 창이 이미 떠 있습니다. 다른 창 뒤에 있는지 봐 주세요".into()); }
    if to.is_empty() { toast("윈도우 폴더 창을 띄웁니다…"); }
    let r = call("pickDir", &[to.into()]).await;
    ON.with(|o| o.set(false));
    show_dir().await;
    match r {
        Ok(v) if v.as_string().is_some() => { propose::poke(); toast(&format!("이제 「{}」 폴더에 저장하고, 불러오기 · AI 제안도 그 폴더에서 봅니다", v.as_string().unwrap_or_default())); Ok(true) }
        Ok(_) => { toast("폴더를 바꾸지 않았습니다"); Ok(false) }
        Err(e) => Err(format!("폴더를 바꾸지 못했습니다. {}", js_sys::Error::from(e).message().as_string().unwrap_or_default())),
    }
}
/// 본체 없이 연 화면: 브라우저의 폴더 고르기
pub async fn pick_web() -> Result<bool, String> {
    match call("pickDir", &[]).await {
        Ok(v) if v.as_string().as_deref() == Some("blocked") => { set_dir_label("· 폴더 다시 고르기"); Err("「자료소스」는 원본 폴더라 고를 수 없습니다".into()) }
        Ok(v) if v.as_string().is_some() => { let n = v.as_string().unwrap_or_default(); set_dir_label(&format!("→ {}", n)); toast(&format!("이제 「{}」 폴더를 씁니다", n)); Ok(true) }
        Ok(_) => Ok(false),
        Err(_) => Err("이 브라우저는 폴더 고르기를 못 합니다 (크롬 · 엣지에서 열어 주세요)".into()),
    }
}
/// 추가 그림 → 파일 조각 (그림/<파일>)
pub async fn pic_files(files: &[(String, String)], arr: &Array) -> usize {
    let mut n = 0;
    for (id, file) in files {
        let Ok(v) = call("blobDataUrl", &[id.clone().into()]).await else { continue };
        let Some(u) = v.as_string().filter(|u| !u.is_empty()) else { continue };
        let mime = u.split(';').next().unwrap_or("data:image/jpeg").trim_start_matches("data:").to_string();
        let Ok(b) = out::blob(&out::data_bytes(&u), &mime) else { continue };
        let o = js_sys::Object::new();
        Reflect::set(&o, &"name".into(), &format!("그림/{}", file).into()).ok();
        Reflect::set(&o, &"blob".into(), &b).ok();
        arr.push(&o);
        n += 1;
    }
    n
}

/// 새 이름의 문서(files의 첫 것)를 씀. 다른 창이 같은 초에 같은 이름으로 먼저 저장했으면 덮지 않고 다음 초의 이름으로 다시
pub async fn save_new(files: &Array, name: &str, fname: &mut String) -> Result<JsValue, JsValue> {
    for i in 0.. {
        let r = call("saveFiles", &["".into(), files.clone().into(), true.into()]).await?;
        if r.as_string().as_deref() != Some("있음") { return Ok(r); }
        if i >= 5 { break; }
        let was = fname.clone();
        while *fname == was { wait(120).await; *fname = doc_name(name); }
        Reflect::set(&files.get(0), &"name".into(), &fname.as_str().into())?;
    }
    Err(JsValue::NULL)
}
/// 저장하기 — 고른 폴더(처음이면 폴더 고르기)에 PAS 문서 + 그림 폴더
pub async fn do_save(name: String) {
    if safe::ask_old() { return; }
    let Some(_one) = safe::begin_save() else { toast("앞의 저장이 아직 끝나지 않았습니다"); return };
    // sig = 지금 담는 상태. 쓰는 동안 고친 것은 「저장 안 함」으로 남음 (v2.6.20)
    let Some(((doc, files, n), sig)) = with(|a| (pack_doc(a, true), a.full_sig())) else { return };
    let mut fname = doc_name(&name);
    if let Some(s) = ls() { let _ = s.set_item("pas-doc-name", &base_name(&name)); }
    let ver = doc["판번호"].as_i64().unwrap_or(0);
    let text = serde_json::to_string_pretty(&doc).unwrap();
    let arr = Array::new();
    let o = js_sys::Object::new();
    Reflect::set(&o, &"name".into(), &fname.clone().into()).ok();
    if let Ok(b) = out::blob(text.as_bytes(), "application/json") { Reflect::set(&o, &"blob".into(), &b).ok(); }
    arr.push(&o);
    let n_pic = pic_files(&files, &arr).await;
    match save_new(&arr, &name, &mut fname).await {
        Ok(v) => {
            let how = v.as_string().unwrap_or_else(|| if v.is_truthy() { "폴더".into() } else { String::new() });
            if how.is_empty() { return; }
            if how == "blocked" { toast("「자료소스」는 원본 폴더라 저장하지 않습니다 — 「폴더 바꾸기」로 「10_배치표 내보내기」를 골라 주세요"); set_dir_label("· 폴더 다시 고르기"); return; }
            // PAS 본체에 못 쓰고 다운로드 폴더로 간 것은 저장한 것으로 보지 않음 (본체 없이 연 화면은 내려받기가 저장)
            if how == "download" && pg::server() {
                set_dir_label("→ 저장 안 됨 (다운로드 폴더에 내려받음)");
                let why = Reflect::get(&bridge(), &"why".into()).ok().and_then(|v| v.as_string()).filter(|w| !w.is_empty()).unwrap_or_else(|| "PAS 본체(검은 창)를 다시 켠 뒤 한 번 더 저장해 주세요".into());
                toast(&format!("포트폴리오 폴더에 저장하지 못해 「다운로드」 폴더에 내려받았습니다: {} — {}", fname, why));
                return;
            }
            // 새 그림을 못 읽어 폴더에 넣지 못했으면 다 저장한 것이 아님 → 「저장 안 함」 그대로
            let lost = files.len().saturating_sub(n_pic);
            let late = lost == 0 && !with(|a| a.mark_saved(sig)).unwrap_or(true);
            if let Some(s) = ls() { let _ = s.set_item("pas-last-save", &format!("{}|{}", fname, now_ms())); }
            ui::set_doc_name(&format!("· 문서 {} (버전 {})", fname, ver));
            set_dir_label(&if how == "download" { "→ 내려받기".into() } else { format!("→ {}", how) });
            let extra = if n_pic == 0 { String::new() } else { format!(" + 그림 폴더에 {}장", n_pic) };
            toast(&if how == "download" { format!("내려받기: {}{} · 버전 {} · 손본 칸 {}개", fname, extra, ver, n) } else { format!("저장했습니다: {} / {}{} · 버전 {} · 손본 칸 {}개", how, fname, extra, ver, n) });
            if lost > 0 { toast(&format!("「{}」에 문서는 썼지만 새 그림 {}장을 읽지 못해 「그림」 폴더에 넣지 못했습니다. 그 그림을 다시 넣고 한 번 더 저장해 주세요", fname, lost)); }
            else if late { toast("저장했습니다 — 저장하는 동안 고친 것은 아직 저장되지 않았습니다. 한 번 더 저장해 주세요"); }
            if how != "download" { with(|a| kv_set(a, "저장본", &fname)); }
            Reflect::set(&win(), &"__savedName".into(), &fname.into()).ok();
            if let Some(p) = q("#savePop") { cls(&p, "on", false); } // 저장이 늦게 끝나도 그사이 연 「열기」 창은 닫지 않음
        }
        Err(_) => toast("저장에 실패했습니다"),
    }
}
pub fn cur_doc_name() -> String { ls().and_then(|s| s.get_item("pas-doc-name").ok().flatten()).filter(|s| !s.trim().is_empty()).unwrap_or("포트폴리오".into()) }
/// Ctrl+S — 지금 폴더에 새 이름(초 단위 시각)으로 바로
pub fn quick_save() { spawn_local(do_save(cur_doc_name())); }

/// 배치표 내보내기 — `배치표_손봄_*.json` (P-002가 다시 읽는 배치표) + 배치표 옆 추가그림\
pub async fn do_export() {
    let Some((out, n, files, name)) = with(|a| {
        let (out, n, files, name) = a.build_plan();
        let fl: Vec<(String, String)> = files.iter().map(|s| (s.clone(), a.imgs[s].file.clone())).collect();
        (out, n, fl, name)
    }) else { return };
    let text = serde_json::to_string_pretty(&out).unwrap();
    let arr = Array::new();
    for (id, file) in &files { let o = js_sys::Object::new(); Reflect::set(&o, &"id".into(), &id.into()).ok(); Reflect::set(&o, &"file".into(), &file.into()).ok(); arr.push(&o); }
    match call("exportPlan", &[name.clone().into(), text.into(), arr.into()]).await {
        Ok(v) => {
            let how = v.as_string().unwrap_or_default();
            if how.is_empty() { return; }
            if how == "blocked" { toast("「자료소스」는 원본 폴더라 저장하지 않습니다 — 「폴더 바꾸기」로 「10_배치표 내보내기」를 골라 주세요"); set_dir_label("· 폴더 다시 고르기"); return; }
            let extra = if files.is_empty() { String::new() } else { format!(" + 추가그림 {}장", files.len()) };
            toast(&if how == "download" { format!("내려받기: {}{} — 그림은 배치표 옆 「추가그림」 폴더에 넣어 주세요 · 손본 칸 {}개", name, extra, n) } else { format!("「{}」에 내보냄: {}{} · 손본 칸 {}개", how, name, extra, n) });
            close_pops();
        }
        Err(_) => toast("내보내기에 실패했습니다"),
    }
}

thread_local! { static TOUCH: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) }; }
thread_local! { static WHY: RefCell<String> = const { RefCell::new(String::new()) }; }
/// 마지막 자동 저장을 폴더에 쓰지 못한 까닭 (썼으면 빈 글)
pub fn auto_why() -> String { WHY.with(|w| w.borrow().clone()) }
/// 「하던 작업은 자동 저장 N번」 (폴더에 못 썼으면 그 말까지. 화면이 새로 열린 뒤에도 보이게 이 글에 담음)
pub fn kept_say(slot: i64) -> String { let y = auto_why(); let t = words::kept_in(slot); if y.is_empty() { t } else { format!("{} {}", t, words::only_here_short(&y)) } }
fn touched() { TOUCH.with(|t| t.set(now_ms())); }
pub async fn wait(ms: i32) { let _ = JsFuture::from(Promise::new(&mut |ok, _| { let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(&ok, ms); })).await; }
/// 자동 저장 한 번 (force = 바뀐 것이 없어도)
pub async fn auto_save(force: bool) -> Option<i64> {
    if !auto_on() && !force { return None; }
    let (sig, fresh) = with(|a| (a.sig() + &info::set_now().to_string(), serde_json::to_string(&a.fresh()).unwrap()))?;
    if !force && ((sig.starts_with(&fresh) && with(|a| a.s.pp.is_empty()).unwrap_or(true)) || LAST_AUTO.with(|l| *l.borrow() == sig)) { return None; }
    let (doc, _, n) = with(|a| pack_doc(a, false))?;
    let name = with(|a| a.plan_name.clone()).unwrap_or_default();
    let meta = json!({"바탕이름": name, "손본칸": n, "판번호": doc["판번호"]});
    let r = call("autoPut", &[serde_json::to_string(&doc).unwrap().into(), meta.to_string().into()]).await.ok()?;
    let slot = Reflect::get(&r, &"slot".into()).ok().and_then(|v| v.as_f64()).unwrap_or(0.0) as i64;
    let wh = Reflect::get(&r, &"where".into()).ok().and_then(|v| v.as_string()).unwrap_or_default();
    LAST_AUTO.with(|l| *l.borrow_mut() = sig);
    opens::refresh().await;
    if let Some(e) = q("#autoNote") { e.set_text_content(Some(&format!("자동 저장 {}번 · {}", slot, hm(now_ms())))); }
    let why = Reflect::get(&r, &"why".into()).ok().and_then(|v| v.as_string()).unwrap_or_default();
    WHY.with(|w| *w.borrow_mut() = why.clone());
    if !why.is_empty() { toast(&format!("자동 저장 {}번은 이 브라우저에만 남겼습니다. 폴더에는 쓰지 못했습니다: {}", slot, why)); return Some(slot); }
    toast(&format!("자동 저장 {}번 칸{}", slot, if wh.is_empty() || wh == "idb" { String::new() } else { format!(" (+ {})", wh) }));
    Some(slot)
}

// ───────────────────────── 불러오기 ─────────────────────────
/// 「<번호>_<이름>」 파일의 저장 때 그림 번호 (a + 번호)
pub fn old_id(file: &str) -> Option<String> {
    let (pre, rest) = file.split_once('_')?;
    (!rest.is_empty() && (8..=20).contains(&pre.len()) && pre.chars().all(|c| c.is_ascii_alphanumeric())).then(|| format!("a{}", pre))
}
/// 문서 안의 그림 번호를 이 화면 서랍의 번호로 (칸 그림 · 복합 칸 조각 src)
fn remap_ids(v: &mut Value, m: &BTreeMap<String, String>) {
    match v {
        Value::Object(o) => { for (k, x) in o.iter_mut() { if k == "src" { if let Some(n) = x.as_str().and_then(|s| m.get(s)) { *x = json!(n); continue; } } remap_ids(x, m); } }
        Value::Array(a) => for x in a.iter_mut() { remap_ids(x, m); },
        _ => {}
    }
}
/// 그림 파일 하나를 서랍에 (브라우저 안에 넣고 id를 돌려줌)
pub async fn put_image(file: &str, blob: JsValue) -> Option<String> {
    let name = file.splitn(2, '_').nth(1).unwrap_or(file).to_string();
    // v2.6.13: 파일 이름 앞머리가 저장할 때의 그림 번호(「번호_이름」) — 같은 번호로 다시 넣어야 문서의 칸들이 그 그림을 찾음
    let id = old_id(file).filter(|i| with(|a| !a.imgs.contains_key(i)).unwrap_or(false))
        .unwrap_or_else(|| format!("a{}{}", (now_ms() as u64) % 1_000_000_000, rand36()));
    let rec = js_sys::Object::new();
    Reflect::set(&rec, &"name".into(), &name.clone().into()).ok();
    Reflect::set(&rec, &"file".into(), &file.into()).ok();
    Reflect::set(&rec, &"blob".into(), &blob).ok();
    let _ = call("idbPut", &[id.clone().into(), rec.clone().into()]).await;
    let (u, w, h) = info_of(&rec).await?;
    with(|a| { a.imgs.insert(id.clone(), img_from_rec(&name, file, u, w, h)); });
    Some(id)
}
/// 문서가 쓰는 추가 그림: 서랍에 이미 있으면 그것, 없으면 (1) 파일 안 데이터 (2) 고른 폴더의 그림\ 에서 읽음
async fn gather_images(v: &Value) -> (BTreeMap<String, String>, usize) {
    let mut file_map: BTreeMap<String, String> = BTreeMap::new();
    let mut miss = 0;
    let mut want: Vec<(String, String)> = vec![]; // (추가그림/파일, 읽을 곳)
    if let Some(m) = v["그림"].as_object() { for (rel, p) in m { want.push((rel.clone(), sv(p))); } }
    if let Some(m) = v["추가그림_데이터"].as_object() { for (rel, _) in m { if !want.iter().any(|x| &x.0 == rel) { want.push((rel.clone(), String::new())); } } }
    for (rel, path) in want {
        let file = rel.rsplit('/').next().unwrap_or(&rel).to_string();
        if file.is_empty() { continue; } // 이름 없는 그림 자리(예전 저장의 빈 줄)는 건너뜀
        let have = with(|a| a.imgs.iter().find(|(_, i)| i.added && i.file == file).map(|(k, _)| k.clone())).flatten();
        if let Some(id) = have { file_map.insert(rel.clone(), id); continue; }
        let mut got = None;
        if let Some(url) = v["추가그림_데이터"][&rel].as_str().or_else(|| v["그림_데이터"][&rel].as_str()) {
            if let Ok(b) = out::blob(&out::data_bytes(url), url.split(';').next().unwrap_or("data:image/jpeg").trim_start_matches("data:")) { got = put_image(&file, b.into()).await; }
        }
        if got.is_none() && !path.is_empty() {
            if let Ok(f) = call("readFile", &[path.clone().into(), false.into(), true.into()]).await { if !f.is_null() && !f.is_undefined() { got = put_image(&file, f).await; } }
        }
        match got { Some(id) => { file_map.insert(rel, id); } None => miss += 1 }
    }
    with(|a| a.draw_tray());
    (file_map, miss)
}
/// 폴더에 같은 이름이 있고 내용이 다르면(또는 읽을 수 없으면) 안 쓰는 새 이름
async fn free_name(from: String, text: &str) -> String {
    let Ok(l) = call("listFiles", &["".into(), ".folc,.json".into()]).await else { return doc_name(&from) };
    let names: HashSet<String> = Array::from(&l).iter().filter_map(|x| Reflect::get(&x, &"name".into()).ok().and_then(|v| v.as_string())).map(|n| n.to_lowercase()).collect();
    if !names.contains(&from.to_lowercase()) { return from; }
    let old = call(if pg::server() && text.contains("\"svg\":\"@") { "readDoc" } else { "readFile" }, &[from.clone().into(), true.into()]).await.ok().and_then(|v| v.as_string());
    if old.map(|o| o.trim_start_matches('\u{feff}') == text.trim_start_matches('\u{feff}')).unwrap_or(false) { return from; }
    let n = doc_name(&from);
    if !names.contains(&n.to_lowercase()) { return n; }
    let stem = docname::stem(&n).to_string();
    (2..).map(|i| format!("{}-{}{}", stem, i, docname::EXT)).find(|x| !names.contains(&x.to_lowercase())).unwrap_or(n)
}
thread_local! { /// 여는 말에 덧붙일 「하던 작업은 자동 저장 N번」
    static KEPT: RefCell<String> = const { RefCell::new(String::new()) }; }
/// 다른 것을 열기 바로 앞: 저장하지 않은 것이 있으면 자동 저장에 남김. 남기지 못하면 알리고 None (열지 않음). 남겼으면 그 자리를 알리는 말
pub async fn keep_first() -> Option<String> {
    let dirty = opens::dirty();
    KEPT.with(|k| k.borrow_mut().clear());
    // 고친 것이 없으면 남기지 않음: 열기만 해도 칸이 돌아 정작 남겨 둔 작업이 밀려나던 것
    if !dirty { return Some(String::new()); }
    match auto_save(true).await { Some(n) => { let t = kept_say(n); KEPT.with(|k| *k.borrow_mut() = format!(" {}", t)); Some(t) } None => { toast(words::LEAVE_FAIL_AUTO); None } }
}
/// 고른 문서 파일을 엶 (저장하지 않은 것은 먼저 자동 저장에)
pub async fn open_text(text: String, from: String) {
    if serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')).is_ok() && keep_first().await.is_none() { return; }
    load_text(text, from).await;
}
/// 이 문서를 마지막으로 저장한 파일 이름 (이번에 저장한 적이 없으면 연 문서)
pub fn saved_name() -> Option<String> { with(|a| kv_get(a, "저장본").or_else(|| Some(a.plan_name.clone())).filter(|n| docname::is_doc(n))).flatten() }
/// 마지막 저장으로 되돌리기: 저장 시각을 보이고 한 번 묻고, 자동 저장이 된 뒤에만 그 파일을 다시 엶
pub fn revert() {
    let Some(name) = saved_name() else { return };
    if !opens::dirty() { toast(words::RV_SAME); return; }
    spawn_local(async move {
        let at = call("listFiles", &["".into(), docname::EXTS.into()]).await.ok().filter(|l| Array::is_array(l)).and_then(|l| Array::from(&l).iter().find(|x| Reflect::get(x, &"name".into()).ok().and_then(|v| v.as_string()).as_deref() == Some(name.as_str())))
            .and_then(|x| Reflect::get(&x, &"t".into()).ok()).and_then(|v| v.as_f64());
        let Some(at) = at else { toast(&words::rv_gone(&name)); return };
        ui::confirm(words::RV_T, &words::rv_ask(&name, &hm(at)), words::RV_OK, true, move || spawn_local(async move {
            let Some(slot) = auto_save(true).await else { toast(words::KEEP_NOAUTO); return };
            match pg::make_base(name, None).await { Ok(m) => { pg::say_after(&format!("{} {}", m, kept_say(slot))); keep::leave_saved(); } Err(e) => toast(&e) }
        }));
    });
}
/// 저장 파일 → 이 화면. PAS 문서 · 예전 저장 파일 모두. 같은 시안에서 저장한 것이면 손본 그대로, 아니면 칸을 맞춰 최대한 옮겨 담음
pub async fn load_text(text: String, from: String) {
    let Ok(v) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) else { toast("PAS 문서나 배치표 저장 파일이 아닙니다"); return };
    let pas = v.get("PAS문서").is_some();
    let plan_v = if pas { v["배치표"].clone() } else { v.clone() };
    if !plan_v["쪽"].is_array() { toast("PAS 문서나 배치표 저장 파일이 아닙니다 (「쪽」이 없음)"); return; }
    let (file_map, pic_miss) = gather_images(&v).await;
    let (base, st) = if pas { (sv(&v["바탕"]["지문"]), v["편집"].clone()) } else { (sv(&v["편집상태"]["바탕"]), v["편집상태"]["st"].clone()) };
    // 다른 빈 문서: 지문이 같아도 그 문서로 엶 (지금 문서 위에 얹지 않게)
    let other = pas && with(|a| no_cells(&a.plan) && base == base_of(a) && !mine(a, &v)).unwrap_or(false);
    let same = !other && with(|a| base == base_of(a)).unwrap_or(false);
    // v2.6.14 다른 바탕의 문서는 그 문서 그대로 다시 펼침 (예전엔 지금 칸에 맞춰 옮겨 담아 넘치는 페이지가 빠졌음)
    if !same && (other || base_sig(&plan_v) != with(|a| base_of(a)).unwrap_or_default()) && pg::server() && docname::is_json(&from) {
        let Some(kept) = keep_first().await else { return };
        // 같은 이름의 다른 문서가 있으면 덮어쓰지 않고 새 시각 이름으로 (v2.6.20)
        let from = free_name(from.clone(), &text).await;
        if call("saveFiles", &["".into(), one_file(&from, &text).into()]).await.map(|v| v.as_string().unwrap_or_default() != "download").unwrap_or(false) { 
            // 지금 연 바로 그 문서면 하던 작업이 아니라 저장본이 나오게 (하던 작업은 방금 자동 저장에)
            if let Ok(Some(s)) = win().session_storage() { let _ = s.set_item("pas-reopen", "1"); }
            pg::open_base_say(from, None, &[if pic_miss > 0 { words::open_pic_miss(pic_miss) } else { String::new() }, kept].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ")).await;
            return;
        }
    }
    let msg = with(|a| {
        info::rec_snap(a);
        // 본체가 없으면 다시 만들어 줄 곳이 없으므로, 먼저 화면의 페이지 차례를 문서에 맞춤
        let same = if !same && !pg::server() && base_sig(&plan_v) != base_of(a) { pgl::follow(a, &plan_v); base == base_of(a) } else { same };
        let how;
        if same && st.is_object() {
            // 저장 때 번호 → 지금 서랍 번호 (같은 그림이 이미 다른 번호로 서랍에 있을 때)
            let mut st = st.clone();
            let idm: BTreeMap<String, String> = file_map.iter().filter_map(|(rel, id)| old_id(rel.rsplit('/').next().unwrap_or(rel)).filter(|o| o != id).map(|o| (o, id.clone()))).collect();
            if !idm.is_empty() {
                remap_ids(&mut st["dat"], &idm);
                if let Some(o) = st["img"].as_object_mut() { for x in o.values_mut() { if let Some(n) = x.as_str().and_then(|s| idm.get(s)) { *x = json!(n); } } }
            }
            // 저장본에는 차례가 없음: 배치표가 같으면 지금 차례가 그 차례
            match serde_json::from_value::<St>(st) { Ok(mut s) => { s.pp = a.s.pp.clone(); a.s = s; how = "손본 그대로".to_string(); } Err(e) => { info::drop_snap(); a.undo.pop(); return format!("편집 상태를 읽지 못했습니다: {}", e); } }
        } else if base_sig(&plan_v) == base_of(a) {
            a.s = a.fresh();
            how = "이 시안이 바로 그 저장본으로 만든 것 — 처음 상태".into();
        } else {
            how = a.import_plan(&plan_v, &file_map);
        }
        // 내 견본
        if plan_v["내견본"].is_object() {
            for kind in ["칸", "레이아웃"] {
                for it in plan_v["내견본"][kind].as_array().cloned().unwrap_or_default() {
                    let id = sv(&it["id"]);
                    if id.is_empty() { continue; }
                    if let Some(arr) = a.lib[kind].as_array_mut() { if !arr.iter().any(|x| sv(&x["id"]) == id) { arr.push(it); } }
                }
            }
            kan::add_lib_pats(a);
            if let Some(s) = ls() { let _ = s.set_item("pas-lib-v1", &a.lib.to_string()); }
            a.draw_pats(true);
        }
        let missing: Vec<String> = a.s.img.iter().filter(|(_, x)| x.as_ref().map(|s| !a.imgs.contains_key(s)).unwrap_or(false)).map(|(k, _)| k.clone()).collect();
        for k in &missing { if let Some(id) = a.img_of(k) { safe::lose(k, &id, &plan_v); } a.s.img.insert(k.clone(), None); }
        if pas { let ver = v["판번호"].as_i64().unwrap_or(0); let cur: i64 = kv_get(a, "판번호").and_then(|x| x.parse().ok()).unwrap_or(0); kv_set(a, "판번호", &ver.max(cur).to_string()); if let Some(m) = v["만든때"].as_str() { kv_set(a, "만든때", m); } }
        a.sel = None;
        a.g = G::new(&a.pan_eff()); kan::apply_pan_dom(a);
        pool::pack_all(&mut a.s.dat);
        a.render_all(); a.save(); kan::draw_prop(a); kan::draw_pan(a);
        a.mark_exported();
        format!("불러왔습니다: {} — {}{}{}", from, how, if missing.is_empty() { String::new() } else { format!(" · 그림 {}장은 이 PC에 없어 비움", missing.len()) },
            if pic_miss > 0 { format!(" · 그림 폴더에서 {}장을 찾지 못함 (폴더 바꾸기로 문서가 있는 폴더를 골라 주세요)", pic_miss) } else { String::new() })
    }).unwrap_or_default();
    let clean = with(|a| !a.unexported()).unwrap_or(false);
    // 통합정보 · 기록 (PAS 문서 또는 같은 시안의 예전 저장 파일)
    let set = if pas { v["통합정보"].clone() } else if same { v["쪽배분설정"].clone() } else { Value::Null };
    if set.is_object() { info::set_replace(set); }
    pal::ensure(); pal::apply(); pal::draw_editor(); // v2.6.13
    if pas { log::set_all(&v["기록"]); ui::set_doc_name(&format!("· 문서 {} (버전 {})", from, v["판번호"].as_i64().unwrap_or(0))); }
    info::redraw();
    if docname::is_json(&from) || from == words::NEW_NAME { with(|a| kv_set(a, "저장본", &from)); pgback::opened(); }
    if clean { with(|a| a.mark_exported()); } // 통합정보까지 불러온 것이 저장본 (v2.6.20)
    close_pops();
    toast(&format!("{}{}", msg, KEPT.with(|k| std::mem::take(&mut *k.borrow_mut()))));
}
impl App {
    /// 다른 시안에서 저장한 배치표를 이 시안 칸으로 옮겨 담기 (쪽 순서대로, 같은 종류 · 이름의 칸은 그 칸에)
    fn import_plan(&mut self, v: &Value, file_map: &BTreeMap<String, String>) -> String {
        self.s = self.fresh();
        let (mut n_new, mut n_keep, mut n_lost, mut n_img_miss) = (0, 0, 0, 0);
        let base_pages = self.plan["쪽"].as_array().map(|a| a.len()).unwrap_or(0);
        let find_img = |a: &App, sp: &Value| -> Option<String> {
            if !sp.is_object() { return None; }
            if sp.get("추가").and_then(|x| x.as_bool()).unwrap_or(false) {
                let f = sv(&sp["파일"]);
                return file_map.get(&f).cloned().or_else(|| a.imgs.iter().find(|(_, i)| i.added && format!("추가그림/{}", i.file) == f).map(|(k, _)| k.clone()));
            }
            a.imgs.iter().filter(|(_, i)| !i.added && sv(&i.spec["파일"]) == sv(&sp["파일"]) && i.spec.get("쪽") == sp.get("쪽"))
                .min_by_key(|(_, i)| if i.spec.get("자르기") == sp.get("자르기") { 0 } else { 1 }).map(|(k, _)| k.clone())
        };
        for (pi, pg) in v["쪽"].as_array().unwrap().iter().enumerate() {
            let bs = pg["블록"].as_array().cloned().unwrap_or_default();
            if pi >= base_pages { n_lost += bs.len(); continue; }
            let mut orig: Vec<String> = self.page_keys(pi).into_iter().filter(|k| is_orig(k)).collect();
            for b in &bs {
                let kind = sv(&b["k"]);
                let label = sv(&b["label"]);
                let g = [b["c"].as_i64().unwrap_or(0), b["n"].as_i64().unwrap_or(1), b["r"].as_i64().unwrap_or(0), b["m"].as_i64().unwrap_or(1)];
                let same = orig.iter().position(|k| { let o = self.ob(k); sv(&o["k"]) == kind && sv(&o["label"]) == label && o.get("특수") == b.get("특수") });
                let k = match same {
                    Some(i) => { let k = orig.remove(i); self.s.geo.insert(k.clone(), g); n_keep += 1; k }
                    None => {
                        let nk = self.new_block(pi, &kind, &label, g);
                        // 특수 칸(프로젝트 카드 · 단계표 …)은 이 시안의 같은 특수 칸 모양을 빌려 씀
                        if let Some(sp) = b.get("특수").filter(|x| x.is_string()) {
                            let src = (0..base_pages).flat_map(|p| self.plan["쪽"][p]["블록"].as_array().cloned().unwrap_or_default().into_iter().enumerate().map(move |(bi, x)| (format!("{}_{}", p, bi), x)))
                                .find(|(_, x)| x.get("특수") == Some(sp) && x.get("pc") == b.get("pc") && x.get("연번") == b.get("연번")).map(|(k, _)| k);
                            if let Some(f) = src { if let Some(a) = self.s.add.get_mut(&nk) { a.from = Some(f); } }
                        }
                        n_new += 1;
                        nk
                    }
                };
                let im = find_img(self, &b["그림"]);
                if b["그림"].is_object() && im.is_none() { n_img_miss += 1; }
                self.s.img.insert(k.clone(), im);
                self.s.view.remove(&k);
                let o_txt = if is_orig(&k) { sv(&self.ob(&k)["text"]) } else { String::new() };
                let t = sv(&b["text"]);
                if t != o_txt { self.s.txt.insert(k.clone(), t); }
                if is_orig(&k) && label != sv(&self.ob(&k)["label"]) { self.s.lab.insert(k.clone(), label.clone()); }
                match kan::sty_of_block(b) { Some(st) => { self.s.sty.insert(k.clone(), st); } None => { self.s.sty.remove(&k); } }
                match kan::dat_of_block(b, &k) {
                    Some(mut d) => {
                        if let Some(ps) = d.get_mut("칸").and_then(|x| x.as_array_mut()) {
                            for (j, p) in ps.iter_mut().enumerate() { if b["자료"]["칸"][j]["그림"].is_object() { match find_img(self, &b["자료"]["칸"][j]["그림"]) { Some(s) => p["src"] = json!(s), None => { if let Some(o) = p.as_object_mut() { o.remove("src"); } } } } }
                        }
                        self.s.dat.insert(k.clone(), d);
                    }
                    None => { self.s.dat.remove(&k); }
                }
            }
            for k in orig { self.s.del.insert(k, true); }
        }
        if v["판"].is_object() && v["판"] != self.plan["판"] { self.s.pan = v["판"].clone(); }
        format!("다른 시안의 저장본을 옮겨 담음 (그대로 {} · 새 칸 {}{}{} · 보이는 범위는 처음대로)", n_keep, n_new,
            if n_lost > 0 { format!(" · 이 시안에 없는 페이지의 칸 {}개 못 넣음", n_lost) } else { String::new() },
            if n_img_miss > 0 { format!(" · 그림 {}장 못 찾음", n_img_miss) } else { String::new() })
    }
}

// ───────────────────────── 창 (저장하기 ▾ · 불러오기 ▾) ─────────────────────────
fn close_pops() { for id in ["#savePop", "#loadPop"] { if let Some(p) = q(id) { cls(&p, "on", false); } } }
fn open_save() {
    let Some(p) = q("#savePop") else { return };
    let on = !has(&p, "on");
    close_pops();
    outwin::close();
    if !on { return; }
    if let Some(i) = q("#svName").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) { i.set_value(&cur_doc_name()); }
    if let Some(i) = q("#svAuto").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) { i.set_checked(auto_on()); }
    if let Some(e) = q("#svPrev") { e.set_text_content(Some(&format!("저장될 이름: {}", doc_name(&cur_doc_name())))); }
    if let Some(e) = q("#svLast") { e.set_text_content(Some(&ls().and_then(|s| s.get_item("pas-last-save").ok().flatten()).map(|v| { let mut it = v.split('|'); let n = it.next().unwrap_or("").to_string(); let t: f64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0.0); format!("마지막 저장: {} ({})", n, hm(t)) }).unwrap_or("아직 저장 안 함".into()))); }
    if pg::server() { spawn_local(show_dir()); }
    cls(&p, "on", true);
}
/// 자동 저장 칸: (다음 자리, 칸 번호 → (때, 바탕 이름, 손본 칸))
pub async fn autos() -> Option<(i64, BTreeMap<i64, (f64, String, i64)>)> {
    let r = call("autoList", &[]).await.ok()?;
    let num = |x: &JsValue, k: &str| Reflect::get(x, &k.into()).ok().and_then(|v| v.as_f64());
    let items = Reflect::get(&r, &"items".into()).map(|v| Array::from(&v)).unwrap_or_default();
    let m = items.iter().filter_map(|x| {
        let meta: Value = Reflect::get(&x, &"meta".into()).ok().and_then(|v| v.as_string()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
        Some((num(&x, "slot")? as i64, (num(&x, "t").unwrap_or(0.0), sv(&meta["바탕이름"]), meta["손본칸"].as_i64().unwrap_or(0))))
    }).collect();
    Some((num(&r, "next").unwrap_or(1.0) as i64, m))
}
async fn draw_load() {
    let Some(box_) = q("#ldList") else { return };
    let mut h = String::new();
    if let Some((next, m)) = autos().await {
        for i in 1..=AUTO_N as i64 {
            let nx = if i == next { r#"<em>다음 자동 저장 자리</em>"# } else { "" };
            match m.get(&i) {
                Some((t, name, n)) => h += &format!(r#"<div class="ld" data-slot="{}"><b>{}</b><span>{} · 손본 칸 {}<small>{}</small></span>{}<button class="go">열기</button></div>"#, i, i, hm(*t), n, esc(name), nx),
                None => h += &format!(r#"<div class="ld off"><b>{}</b><span>비어 있음</span>{}</div>"#, i, nx),
            }
        }
    }
    box_.set_inner_html(&h);
}
/// 고른 폴더의 PAS 문서 목록 (최근 것 위)
async fn draw_dir_docs(ask: bool) {
    let Some(box_) = q("#ldDocs") else { return };
    let r = call("listFiles", &["".into(), docname::EXTS.into(), ask.into()]).await;
    let list = match r { Ok(v) if Array::is_array(&v) => Array::from(&v), _ => { box_.set_inner_html(r#"<div class="mut">폴더를 아직 고르지 않았거나 열어 볼 허락이 없습니다 — 「폴더에서 PAS 문서 찾기」를 눌러 주세요.</div>"#); return; } };
    let mut items: Vec<(String, f64)> = list.iter().map(|x| (Reflect::get(&x, &"name".into()).ok().and_then(|v| v.as_string()).unwrap_or_default(), Reflect::get(&x, &"t".into()).ok().and_then(|v| v.as_f64()).unwrap_or(0.0))).collect();
    items.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut h = String::new();
    for (n, t) in items.iter().take(12) { h += &format!(r#"<div class="ld doc" data-f="{}"><b>▤</b><span>{}<small>{}</small></span><button class="go">열기</button></div>"#, esc(n), esc(n), hm(*t)); }
    if items.len() > 12 { h += &format!(r#"<div class="mut">{}</div>"#, words::docs_more(items.len() - 12)); }
    if h.is_empty() { h = r#"<div class="mut">이 폴더에 PAS 문서(.folc · .pas.json)가 없습니다.</div>"#.into(); }
    box_.set_inner_html(&h);
}
fn open_load() {
    let Some(p) = q("#loadPop") else { return };
    let on = !has(&p, "on");
    close_pops();
    outwin::close();
    if !on { return; }
    cls(&p, "on", true);
    spawn_local(draw_load());
    spawn_local(draw_dir_docs(false));
}
pub fn wire() {
    let body = doc().body().unwrap();
    let sp = create("div", "pop");
    sp.set_id("savePop");
    sp.set_inner_html(&r#"<div class="ph">저장하기 <small>Ctrl+S = 지금 폴더에 바로</small></div>
<div class="row"><span>문서 이름</span><input id="svName" placeholder="포트폴리오"></div>
<div class="mut" id="svPrev"></div>
<div class="row"><span>폴더</span><b id="svDir">· 처음 저장할 때 고름</b><button id="svPick" class="sm">폴더 바꾸기</button></div>
<div class="mut" id="svPath"></div>
<div class="mut">PAS 문서(<b>.folc</b>) 하나에 손본 것 · 통합정보(페이지 배분 · 인적사항 · 묶음 빼기) · 내 견본 · 기록이 들어가고, 추가 그림은 같은 폴더 <b>그림</b> 폴더에 파일로 저장됩니다. 다른 시안 · 다른 PC에서 「불러오기」로 그대로 엽니다. 저장할 때마다 새 이름(덮어쓰지 않음).</div>
<div class="arow">AUTOROW</div>
<div class="mut" id="svLast"></div><div class="mut" id="autoNote"></div>
<button class="go" id="svGo">저장 (.folc)</button>
<div class="sk" style="margin-top:10px">배치표 내보내기</div>
<div class="mut">손본 배치표만 <b>배치표_손봄_날짜.json</b> 파일로 내보냅니다 (보통은 위의 「저장」이면 됩니다). 추가 그림은 옆 「추가그림」 폴더로.</div>
<button class="sm" id="svExp" style="margin-top:4px">배치표 내보내기 (배치표_손봄_….json)</button>"#.replace("AUTOROW", &auto_row("svAuto")));
    body.append_child(&sp).ok();
    let lp = create("div", "pop");
    lp.set_id("loadPop");
    lp.set_inner_html(r#"<div class="ph">열기 <small>저장하지 않은 작업은 열기 전에 「자동 저장」에 남깁니다</small></div>
<label class="go file">파일 열기… (.folc · .pas.json · HTML)<input type="file" id="ldAny" accept=".folc,.json,.html,.htm" hidden></label>
<input type="file" id="ldFile" accept=".folc,.json" hidden><input type="file" id="ldHtml" accept=".html,.htm" hidden><input type="file" id="ldWeb" accept=".html,.htm" hidden>
<div class="sk" style="margin-top:8px">고른 폴더의 PAS 문서</div><div id="ldDocs"></div>
<button class="sm" id="ldDir">폴더에서 PAS 문서 찾기…</button>
<div class="sk" style="margin-top:8px">자동 저장</div><div id="ldList"></div>
<div class="mut">같은 시안에서 저장한 파일은 손본 그대로, 다른 시안 파일은 같은 페이지 · 같은 이름의 칸에 맞춰 옮겨 담습니다. 추가 그림은 고른 폴더의 「그림」 폴더에서 읽습니다.</div>"#);
    body.append_child(&lp).ok();
    if let Some(b) = q("#bSave") { listen::<MouseEvent>(&b, "click", None, |_| open_save()); }
    if let Some(b) = q("#bLoad") { listen::<MouseEvent>(&b, "click", None, |_| open_load()); }
    if let Some(b) = q("#svGo") {
        listen::<MouseEvent>(&b, "click", None, |_| {
            let name = q("#svName").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value()).unwrap_or_default();
            spawn_local(do_save(name));
        });
    }
    if let Some(i) = q("#svName") {
        listen::<web_sys::Event>(&i, "input", None, |e| {
            let v = e.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value()).unwrap_or_default();
            if let Some(p) = q("#svPrev") { p.set_text_content(Some(&format!("저장될 이름: {}", doc_name(&v)))); }
        });
    }
    if let Some(b) = q("#svExp") { listen::<MouseEvent>(&b, "click", None, |_| spawn_local(do_export())); }
    let pick = |then_list: bool| {
        spawn_local(async move {
            if pg::server() { if pick_server("").await && then_list { draw_dir_docs(true).await; } return; }
            match pick_web().await { Ok(true) => if then_list { draw_dir_docs(true).await; }, Ok(false) => {} Err(e) => toast(&e) }
        });
    };
    if let Some(b) = q("#svPick") { listen::<MouseEvent>(&b, "click", None, move |_| pick(false)); }
    if let Some(p) = q("#svPath") { listen::<MouseEvent>(&p, "click", None, |e| if closest(&e.target(), "#svBase").is_some() { spawn_local(async { pick_server("처음").await; }); }); }
    if let Some(b) = q("#ldDir") { listen::<MouseEvent>(&b, "click", None, move |_| pick(true)); }
    if let Some(i) = q("#savePop .arow") {
        listen::<web_sys::Event>(&i, "change", None, |e| { auto_change(&e); });
    }
    if let Some(l) = q("#ldList") {
        listen::<MouseEvent>(&l, "click", None, |e| {
            let Some(row) = closest(&e.target(), ".ld[data-slot]") else { return };
            let slot: i64 = data(&row, "slot").parse().unwrap_or(0);
            close_pops();
            spawn_local(opens::open_auto(slot));
        });
    }
    if let Some(l) = q("#ldDocs") {
        listen::<MouseEvent>(&l, "click", None, |e| {
            let Some(row) = closest(&e.target(), ".ld[data-f]") else { return };
            let f = data(&row, "f");
            spawn_local(async move {
                match call(if pg::server() { "readDoc" } else { "readFile" }, &[f.clone().into(), true.into(), true.into()]).await {
                    Ok(v) if v.as_string().is_some() => open_text(v.as_string().unwrap(), f).await,
                    _ => toast("파일을 읽지 못했습니다"),
                }
            });
        });
    }
    if let Some(i) = q("#ldHtml") {
        if !pg::server() { i.remove(); }
        listen::<web_sys::Event>(&i, "change", None, |e| {
            let Some(inp) = e.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
            let Some(f) = inp.files().and_then(|l| l.get(0)) else { return };
            inp.set_value("");
            spawn_local(pg::import_html(f.into()));
        });
    }
    webm::wire();
    opens::wire();
    if let Some(i) = q("#ldFile") {
        listen::<web_sys::Event>(&i, "change", None, |e| {
            let Some(inp) = e.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
            let Some(f) = inp.files().and_then(|l| l.get(0)) else { return };
            inp.set_value("");
            spawn_local(async move {
                let name = f.name();
                match JsFuture::from(f.text()).await { Ok(t) => open_text(t.as_string().unwrap_or_default(), name).await, Err(_) => toast("파일을 읽지 못했습니다") }
            });
        });
    }
    // 손을 움직이는 동안에는 자동 저장을 미룸 (긴 문서에서 끌기 · 글쓰기가 멈칫하지 않게)
    hub::cap::<KeyboardEvent>("keydown", |_| touched());
    for ev in ["pointerdown", "pointermove"] { hub::cap::<PointerEvent>(ev, |_| touched()); }
    hub::cap::<WheelEvent>("wheel", |_| touched());
    // 자동 저장 시계
    AUTO_T.with(|t| t.set(now_ms()));
    let c = Closure::<dyn FnMut()>::new(|| {
        if now_ms() - AUTO_T.with(|t| t.get()) < auto_min() as f64 * 60_000.0 { return; }
        AUTO_T.with(|t| t.set(now_ms()));
        spawn_local(async { for _ in 0..60 { if now_ms() - TOUCH.with(|t| t.get()) > 1500.0 { break; } wait(500).await; } let _ = auto_save(false).await; }); });
    let _ = win().set_interval_with_callback_and_timeout_and_arguments_0(c.as_ref().unchecked_ref(), 5000);
    c.forget();
}
