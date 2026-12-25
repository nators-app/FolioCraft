//! 통합정보 탭 — 탭 전환 · 쪽배분 설정표 · 인적사항 · 프로젝트 정보 (Rust → WASM)
//!
//! 둘째 탭줄: 통합정보 / 전체 / 묶음(공통 · 개념정리 · 프로젝트1… · 분야별계획 · 마무리) / 빼기(뺀 묶음).
//! 쪽배분 설정표와 인적사항은 「설정 내보내기」로 설정_쪽배분_*.json 이 되어 P-004 배치생성이 읽고,
//! PAS 문서(.pas.json)의 「통합정보」로도 함께 저장된다.
use super::*;

thread_local! {
    static SET: RefCell<Value> = RefCell::new(Value::Null);
    static SKEY: RefCell<String> = RefCell::new(String::new());
    /// 한 벌만 두고 나눠 봄 (v2.6.18: 화면을 다시 그릴 때마다 통째로 복사해 쌓이던 것)
    static PLAN: RefCell<Rc<Value>> = RefCell::new(Rc::new(Value::Null));
    /// 통합정보 되돌리기: (되돌리기 자리, 그때 St, 바꾸기 전 통합정보)
    static SUNDO: RefCell<Vec<(usize, String, Value)>> = RefCell::new(vec![]);
    /// 통합정보 다시 하기: (다시 하기 자리, 그때 St, 되돌리기 전 통합정보)
    static SREDO: RefCell<Vec<(usize, String, Value)>> = RefCell::new(vec![]);
    /// 방금 만든 자리가 버려지면(바뀐 것 없음) 되살릴 다시 하기
    static STASH: RefCell<Option<(Vec<String>, Vec<(usize, String, Value)>)>> = RefCell::new(None);
}
fn set_key() -> String { SKEY.with(|k| k.borrow().clone()) }
fn save_set() {
    let k = set_key();
    if k.is_empty() { return; }
    SET.with(|s| { if let Some(ls) = win().local_storage().ok().flatten() { let _ = ls.set_item(&k, &s.borrow().to_string()); } });
    super::safe::recount();
}
fn get(f: impl FnOnce(&Value) -> Value) -> Value { SET.with(|s| f(&s.borrow())) }
/// 지금 설정(통합정보) 통째로 · 프로젝트 하나의 정보 (그림 설명이 씀)
pub fn set_now() -> Value { SET.with(|s| s.try_borrow().map(|v| v.clone()).unwrap_or(Value::Null)) }
pub fn pinfo(no: &str) -> Value { if no.is_empty() { return Value::Null; } SET.with(|s| s.try_borrow().map(|v| v["프로젝트정보"][no].clone()).unwrap_or(Value::Null)) }
/// 사본을 고친 뒤 바꿔 넣음 — 고치다 오류가 나도 통합정보가 잠기지 않음 (v2.6.20)
fn upd(f: impl FnOnce(&mut Value)) { let mut v = SET.with(|s| s.borrow().clone()); f(&mut v); let old = set_now(); SET.with(|s| *s.borrow_mut() = v); save_set(); if set_now() != old { keep::set_edited(); } }
/// 통합정보 고치기 (저장까지)
pub fn upd_set(f: impl FnOnce(&mut Value)) { upd(f) }
/// 통합정보 통째로 바꾸기 (불러오기)
pub fn set_replace(v: Value) { SET.with(|s| *s.borrow_mut() = v); ensure_items(); save_set(); }
/// 페이지 차례를 바꾼 뒤 통합정보가 보는 배치표도
pub fn set_plan(plan: &Value) { PLAN.with(|p| *p.borrow_mut() = Rc::new(plan.clone())); }
fn plan_now() -> Rc<Value> { PLAN.with(|p| p.borrow().clone()) }

// ───────────────────────── 되돌리기 (통합정보도 함께) ─────────────────────────
/// 칸 상태 되돌리기 자리 하나 + 그때 통합정보 (App을 빌린 안에서). 새로 고치는 것이므로 다시 하기는 비움
pub fn rec_snap(a: &mut App) {
    a.snap();
    let idx = a.undo.len().saturating_sub(1);
    let rec = (idx, a.undo.last().cloned().unwrap_or_default(), set_now());
    SUNDO.with(|u| { let mut u = u.borrow_mut(); u.retain(|r| r.0 < idx); u.push(rec); if u.len() > 200 { u.remove(0); } });
    let stash = (rec::redo_take(), SREDO.with(|r| std::mem::take(&mut *r.borrow_mut())));
    STASH.with(|x| *x.borrow_mut() = Some(stash));
}
/// 칸 상태 + 통합정보 되돌리기 자리 (App 밖에서)
pub fn snap_all() { with(|a| rec_snap(a)); }
/// 되돌리기 자리를 모두 비움 (이어서 열기 바로 뒤 — 빈 처음 화면으로 되돌아가지 않게)
pub fn clear_undo() { SUNDO.with(|u| u.borrow_mut().clear()); SREDO.with(|u| u.borrow_mut().clear()); rec::redo_take(); with(|a| a.undo.clear()); }
/// v2.6.23 맨 뒤 되돌리기 자리 하나를 버림 (통합정보 짝이 있으면 함께) — AI가 이어서 한 일을 앞 자리 하나로 모을 때
pub fn drop_last() { let Some((n, t)) = with(|a| a.undo.pop().map(|t| (a.undo.len(), t))).flatten() else { return }; SUNDO.with(|u| { let mut u = u.borrow_mut(); if u.last().map(|r| r.0 == n && r.1 == t).unwrap_or(false) { u.pop(); } }); }
/// 바뀐 것이 없을 때 방금 만든 되돌리기 자리를 버림
pub fn drop_snap() { with(|a| drop_snap_in(a)); }
/// App을 빌린 안에서
pub fn drop_snap_in(a: &mut App) {
    SUNDO.with(|u| { u.borrow_mut().pop(); });
    a.undo.pop();
    if let Some((redo, sredo)) = STASH.with(|x| x.borrow_mut().take()) { rec::redo_put(redo); SREDO.with(|r| *r.borrow_mut() = sredo); }
}
/// 되돌리기 · 다시 하기 목록이 꽉 차 앞이 잘렸을 때 자리 번호를 하나씩 당김
pub fn on_trim() { SUNDO.with(|u| { let mut u = u.borrow_mut(); u.retain(|r| r.0 > 0); for r in u.iter_mut() { r.0 -= 1; } }); }
pub fn on_redo_trim() { SREDO.with(|u| { let mut u = u.borrow_mut(); u.retain(|r| r.0 > 0); for r in u.iter_mut() { r.0 -= 1; } }); }
/// 통합정보를 v로 (화면 표 · 묶음은 잠시 뒤 다시 그림)
fn put_back(v: Value) {
    SET.with(|s| *s.borrow_mut() = v);
    save_set();
    let c = Closure::once_into_js(redraw);
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), 0);
}
/// 되돌리기(lib.rs undo)가 자리 하나를 꺼냈을 때 — 그 자리가 통합정보를 바꾼 것이면 통합정보도 돌림 (cur = 지금 St, 다시 하기용)
/// 통합정보가 정말 달라졌으면 true. 도장 · 명령처럼 통합정보가 그대로면 설정표를 다시 그리지 않음 (v2.6.18)
pub fn on_undo(t: &str, idx: usize, cur: &str) -> bool {
    let depth = rec::redo_len();
    SREDO.with(|r| r.borrow_mut().retain(|x| x.0 < depth));
    let hit = SUNDO.with(|u| {
        let mut u = u.borrow_mut();
        u.retain(|r| r.0 <= idx);
        if u.last().map(|r| r.0 == idx) != Some(true) { return None; }
        u.pop().filter(|r| r.1 == t).map(|r| r.2)
    });
    let Some(v) = hit else { return false };
    let now = set_now();
    if now == v { return false; }
    SREDO.with(|r| r.borrow_mut().push((depth, cur.to_string(), now)));
    put_back(v);
    true
}
/// 다시 하기(rec.rs redo)가 자리 하나를 꺼냈을 때 — 통합정보도 되돌리기 전 것으로 (idx = 새 되돌리기 자리, cur = 지금 St)
pub fn on_redo(t: &str, depth: usize, idx: usize, cur: &str) -> bool {
    let hit = SREDO.with(|u| {
        let mut u = u.borrow_mut();
        u.retain(|r| r.0 <= depth);
        if u.last().map(|r| r.0 == depth) != Some(true) { return None; }
        u.pop().filter(|r| r.1 == t).map(|r| r.2)
    });
    let Some(v) = hit else { return false };
    let now = set_now();
    if now == v { return false; }
    SUNDO.with(|u| { let mut u = u.borrow_mut(); u.retain(|r| r.0 < idx); u.push((idx, cur.to_string(), now)); });
    put_back(v);
    true
}
/// 통합정보를 다시 그림 (설정표 · 인적사항 · 프로젝트 정보 · 묶음 화면 · 끼워 넣은 값)
pub fn redraw() {
    let p = plan_now();
    draw_set(&p);
    pitems::draw();
    draw_pinfo(&p);
    bundle::apply();
    person::paint_all();
    super::pal::apply(); super::pal::draw_editor(); // v2.6.20 되돌린 색 프리셋
}

// ───────────────────────── 탭 ─────────────────────────
/// 탭 전환 — 통합정보는 안내 창, 전체는 모든 쪽(뺀 묶음 빼고), 묶음 탭은 그 묶음 쪽만, 빼기 탭은 뺀 묶음
pub fn wire_tabs() {
    for b in qa("#tabs .tab") {
        let t = data(&b, "tab");
        if t == "out" { continue; }
        listen::<MouseEvent>(&b, "click", None, move |_| show_tab(&t));
    }
    let last = win().local_storage().ok().flatten().and_then(|ls| ls.get_item("pas-tab").ok().flatten()).unwrap_or("info".into());
    let ok = qa("#tabs .tab").iter().any(|b| data(b, "tab") == last && !has(b, "bdel") && !(last == "out" && has(b, "empty")));
    show_tab(if ok { &last } else { "info" });
}
pub fn show_tab(t: &str) {
    for b in qa("#tabs .tab") { cls(&b, "on", data(&b, "tab") == t); }
    let body = doc().body().unwrap();
    let _ = body.set_attribute("data-tab", t);
    for w in qa(".pwrap[data-b]") {
        let show = match t { "all" => !has(&w, "bout"), "out" => has(&w, "bout"), _ => data(&w, "b") == t } && !has(&w, "bdel");
        cls(&w, "tabhide", !show);
    }
    if let Some(ls) = win().local_storage().ok().flatten() { let _ = ls.set_item("pas-tab", t); }
    win().scroll_to_with_x_and_y(0.0, 0.0);
    view::home();
    if t == "info" { aiset::shown(); }
    pal::apply(); pal::draw_editor(); // 묶음 목록이 준비된 뒤 다시 그림
}
/// 지금 탭을 다시 적용 (묶음 상태가 바뀐 뒤) — 지운 묶음 탭에 있었으면 전체로
pub fn refresh_tab() {
    let t = doc().body().and_then(|b| b.get_attribute("data-tab")).unwrap_or_default();
    if t.is_empty() { return; }
    let gone = q(&format!("#tabs .tab[data-tab=\"{}\"]", t)).map(|b| has(&b, "bdel")).unwrap_or(false);
    let t = if gone { "all".to_string() } else { t };
    for b in qa("#tabs .tab") { cls(&b, "on", data(&b, "tab") == t); }
    if let Some(b) = doc().body() { let _ = b.set_attribute("data-tab", &t); }
    for w in qa(".pwrap[data-b]") {
        let show = match t.as_str() { "all" => !has(&w, "bout"), "out" => has(&w, "bout"), _ => data(&w, "b") == t } && !has(&w, "bdel");
        cls(&w, "tabhide", !show);
    }
}

/// 설정표 · 인적사항 그리기 (처음 한 번)
pub fn init_info(plan: &Value) {
    SKEY.with(|k| *k.borrow_mut() = with(|a| format!("{}:설정", a.key)).unwrap_or_default());
    PLAN.with(|p| *p.borrow_mut() = Rc::new(plan.clone()));
    let saved = win().local_storage().ok().flatten().and_then(|ls| ls.get_item(&set_key()).ok().flatten()).and_then(|t| serde_json::from_str::<Value>(&t).ok());
    let base = plan.get("쪽배분설정").cloned().filter(|v| v.is_object()).unwrap_or_else(|| default_from_plan(plan));
    SET.with(|s| *s.borrow_mut() = saved.unwrap_or(base));
    ensure_items();
    bundle::init(plan);
    draw_set(&plan_now());
    pitems::draw();
    draw_pinfo(plan);
    bundle::apply();
}
/// 인적사항 항목(차례 · 이름 · 숨김)이 없으면 배치표 「인적사항칸」에서 만듦 (D1)
fn ensure_items() {
    // 빈 목록도 다시 만듦 — 적을 칸이 하나도 없으면 값을 넣을 곳이 없음
    if get(|s| s["인적사항항목"].clone()).as_array().map(|a| !a.is_empty()).unwrap_or(false) { return; }
    let plan = plan_now();
    let fields: Vec<(String, String)> = plan["인적사항칸"].as_array().filter(|a| !a.is_empty()).map(|a| a.iter().map(|kv| (sv(&kv[0]), sv(&kv[1]))).collect()).unwrap_or_else(|| {
        [("이름", "이름"), ("부제", "부제"), ("기간", "기간"), ("한줄소개", "한 줄 소개"), ("프로필", "프로필"), ("강점1", "강점 1"), ("강점2", "강점 2"), ("강점3", "강점 3"), ("경력흐름", "경력 흐름 한 줄"), ("그밖업무", "그 밖의 주요 업무"), ("도구", "다루는 도구"), ("기타현상", "기타 — 현상설계"), ("기타실무", "기타 — 실무"), ("맺음말", "맺음말"), ("연락처", "연락처")]
            .iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    });
    let mut items: Vec<Value> = fields.iter().map(|(k, n)| json!({"키": k, "이름": n, "숨김": false})).collect();
    // 인적사항 값에만 있는 키도 항목으로
    if let Some(o) = get(|s| s["인적사항"].clone()).as_object() { for k in o.keys() { if !fields.iter().any(|f| &f.0 == k) { items.push(json!({"키": k, "이름": k, "숨김": false})); } } }
    SET.with(|s| { let mut s = s.borrow_mut(); if !s.is_object() { *s = json!({}); } s["인적사항항목"] = Value::Array(items); });
    save_set();
}

/// P-004 이전 배치표(쪽배분설정이 없음)에서도 설정표를 쓸 수 있게: 구역 차례로 묶음을 만듦
fn default_from_plan(plan: &Value) -> Value {
    let mut bundles: Vec<Value> = vec![];
    let mut last = String::new();
    for pg in plan["쪽"].as_array().cloned().unwrap_or_default() {
        let sec = sv(&pg["구역"]);
        if sec == last { if let Some(b) = bundles.last_mut() { let n = b["장수"].as_i64().unwrap_or(0) + 1; b["장수"] = json!(n); } continue; }
        last = sec.clone();
        let b = match sec.as_str() { "C" => json!({"종류": "공통", "장수": 1}), "E" => json!({"종류": "마무리", "장수": 1}), s => json!({"종류": "프로젝트", "연번": s.trim_start_matches('P'), "장수": 1}) };
        bundles.push(b);
    }
    let mut pinfo = Map::new();
    if let Some(o) = plan["프로젝트"].as_object() { for (k, v) in o { if let Some(no) = k.strip_prefix('P') { pinfo.insert(no.into(), json!({"연번": no, "이름": v["이름"], "짧은이름": v["짧은이름"], "연도": v["연도"], "결과": v["결과"], "선정이유": ""})); } } }
    json!({"총쪽수": plan["쪽"].as_array().map(|a| a.len()).unwrap_or(0), "배분": "점수순", "최소점수": 50, "묶음": bundles, "프로젝트정보": pinfo, "인적사항": {"이름": plan["프로젝트"]["C"]["이름"]}})
}

fn proj_nos(plan: &Value) -> Vec<(String, String, String)> {
    // (연번, 짧은이름, 폴더 선정이유)
    let mut v = vec![];
    if let Some(o) = plan["프로젝트"].as_object() { for (k, p) in o { if let Some(no) = k.strip_prefix('P') { v.push((no.to_string(), sv(&p["짧은이름"]), sv(&p["선정이유"]))); } } }
    get(|s| s["프로젝트정보"].clone()).as_object().map(|o| for (no, p) in o { if !v.iter().any(|x| &x.0 == no) { v.push((no.clone(), sv(&p["짧은이름"]), String::new())); } });
    v.sort();
    v
}

fn draw_set(plan: &Rc<Value>) {
    let Some(host) = q("#setEd") else { return };
    let s = get(|s| s.clone());
    let projs = proj_nos(plan);
    let mut rows = String::new();
    let bundles = s["묶음"].as_array().cloned().unwrap_or_default();
    let pbs = bundle::all();
    let mut pn = 0;
    let mut fixed = 0;
    let mut tabs = vec!["통합정보".to_string(), "전체".to_string()];
    let on_screen_of = bundle::matched(&s).0;
    for (i, b) in bundles.iter().enumerate() {
        let kind = sv(&b["종류"]);
        let n = b["장수"].as_i64();
        let out = sv(&b["상태"]) == "빼기";
        if !out { fixed += n.unwrap_or(1); }
        let key = bundle::skey(b);
        let on_screen = on_screen_of.get(i).copied().flatten();
        let scr = on_screen.map(|j| format!("{}페이지", pbs[j].pages.len())).unwrap_or_else(|| r#"<span class="mut" title="이 시안에는 아직 페이지가 없는 묶음">—</span>"#.into());
        let mut ko = String::new();
        for k in KINDS { ko += &format!(r#"<option{}>{}</option>"#, if k == kind { " selected" } else { "" }, k); }
        let (who, reason) = if kind == "프로젝트" {
            pn += 1;
            let no = sv(&b["연번"]);
            let mut po = String::new();
            for (pno, nm, _) in &projs { po += &format!(r#"<option value="{}"{}>{} {}</option>"#, pno, if *pno == no { " selected" } else { "" }, pno, esc(nm)); }
            let folder_reason = projs.iter().find(|x| x.0 == no).map(|x| x.2.clone()).unwrap_or_default();
            let r = sv(&s["프로젝트정보"][&no]["선정이유"]);
            if !out { tabs.push(format!("프로젝트{}", pn)); }
            (format!(r#"<select class="sNo" data-i="{}">{}</select>"#, i, po),
             format!(r#"<input class="sRe" data-no="{}" value="{}" placeholder="폴더: {}">"#, no, esc(&r), esc(&folder_reason)))
        } else {
            if !out { tabs.push(if sv(&b["이름"]).is_empty() { kind.clone() } else { sv(&b["이름"]) }); }
            (format!(r#"<input class="sNm" data-i="{}" value="{}" placeholder="{}">"#, i, esc(&sv(&b["이름"])), esc(&kind)), r#"<span class="mut">—</span>"#.to_string())
        };
        rows += &format!(r#"<tr data-i="{i}" data-key="{key}" class="{rc}"><td class="mv"><span class="sGrip" title="끌어서 순서 바꾸기 (둘째 탭줄 · 페이지 차례도 같이)">⠿</span><button class="sUp" data-i="{i}" title="위로">↑</button><button class="sDn" data-i="{i}" title="아래로">↓</button></td>
<td><select class="sKind" data-i="{i}">{ko}</select></td><td>{who}</td>
<td><input class="sN" data-i="{i}" type="number" min="1" max="30" value="{n}" placeholder="{ph}"></td><td>{reason}</td><td class="scr">{scr}</td>
<td class="sst"><button class="sOut{oc}" data-i="{i}" title="{ot}">{ol}</button></td>
<td><button class="sDel" data-i="{i}" title="이 묶음과 그 쪽들을 문서에서 지우기 (묻고 나서 · 되돌리기 가능)">삭제</button></td></tr>"#,
            i = i, key = esc(&key), rc = if out { "bout" } else { "" }, ko = ko, who = who, n = n.map(|x| x.to_string()).unwrap_or_default(), ph = if kind == "프로젝트" { "자동" } else { "1" }, reason = reason, scr = scr,
            oc = if out { " on" } else { "" }, ot = if out { "뺀 묶음 — 누르면 다시 이번 출력에 넣음" } else { "이번 출력에서 빼기 — 탭은 흐리게 남고, 둘째 탭줄 끝 「빼기」 탭에 모임. 전체 출력 · 페이지 번호에서 빠짐" }, ol = if out { "되살리기" } else { "빼기" });
    }
    // 총쪽수를 적지 않았으면 화면에 실제로 있는 페이지 합
    let actual: i64 = bundle::order().iter().filter(|x| x.1 == bundle::S::On).map(|x| x.0.pages.len() as i64).sum();
    let total = s["총쪽수"].as_i64().unwrap_or(actual);
    host.set_inner_html(&format!(r#"<div class="setbar">
<label>전체 페이지 수 <input id="sTot" type="number" min="5" max="60" value="{total}"></label>
<label>나누는 법 <select id="sMode"><option{m1}>점수순</option><option{m2}>돌아가며</option></select></label>
<label>최소점수 <input id="sMin" type="number" min="0" max="200" value="{min}"></label>
<span class="mut">{now}장수를 적은 묶음 {fixed}장 · {spare}</span></div>
<table class="setT"><tr><th></th><th>묶음</th><th>무엇 / 이름</th><th>장수</th><th>선정이유 (비우면 폴더 이름)</th><th>화면</th><th>이번 출력</th><th></th></tr>{rows}</table>
<div class="setnote">⠿를 끌거나 ↑↓로 묶음 순서를 바꾸면 <b>화면의 페이지 차례 · 둘째 탭줄 · 페이지 번호가 바로</b> 바뀝니다. 페이지를 넣고 빼면 그 묶음의 장수가 따라 바뀝니다(적어 둔 장수가 화면과 같던 묶음). <b>여기 장수 · 전체 페이지 수만 고치면 화면의 페이지는 늘거나 줄지 않습니다</b> — 페이지는 「페이지 구성」에서 넣고 뺍니다.</div>
<div class="setbar"><button id="sAdd">묶음 추가</button><button id="sProj" title="마지막 프로젝트 뒤에 새 프로젝트와 새 페이지 한 장 (되돌리기 가능)">새 프로젝트 추가</button><button id="sPages" title="묶음 안 페이지의 차례 · 새 페이지 · 복제 · 빼기">페이지 차례 바꾸기…</button>
<span class="seg"><button id="sExp" class="pri">페이지 배분 · 인적사항 설정 내보내기</button></span>
<button id="sReset" title="묶음 차례 · 장수 · 프로젝트 정보 · 인적사항 값을 처음으로 (색 · 스타일 · 글꼴은 그대로)">설정 처음으로</button></div>
<div class="tabprev"><b>둘째 탭줄 미리보기</b> {tabs}</div>
<div class="mut" style="margin-top:6px">「설정 내보내기」는 지금 페이지 배분 · 인적사항을 <code>설정_쪽배분_….json</code> 파일로 남깁니다. 지금 화면의 페이지는 바뀌지 않습니다.</div>"#,
        total = total, m1 = if sv(&s["배분"]) != "돌아가며" { " selected" } else { "" }, m2 = if sv(&s["배분"]) == "돌아가며" { " selected" } else { "" },
        min = s["최소점수"].as_i64().unwrap_or(50), fixed = fixed, rows = rows,
        spare = if fixed > total { format!("전체 페이지 수보다 {}장 많음", fixed - total) } else { format!("남는 {}장은 장수를 비운 프로젝트에 점수대로", total - fixed) },
        now = if actual != total { format!("<b>지금 화면은 {}장</b> · ", actual) } else { String::new() },
        tabs = tabs.iter().map(|t| format!("<span>{}</span>", esc(t))).collect::<Vec<_>>().join(" / ")));
    if q("#pinfoEd").is_none() { draw_pinfo(plan); }
    let plan2 = plan.clone();
    let redraw_set = move || draw_set(&plan2);
    let idx = |el: &Element| data(el, "i").parse::<usize>().unwrap_or(0);
    for el in qa("#setEd .sUp, #setEd .sDn") {
        let el2 = el.clone();
        listen::<MouseEvent>(&el, "click", None, move |_| {
            let i = idx(&el2);
            let mut perm: Vec<usize> = (0..qa("#setEd tr[data-key]").len()).collect();
            let j = if has(&el2, "sUp") { if i == 0 { return; } i - 1 } else { if i + 1 >= perm.len() { return; } i + 1 };
            if i >= perm.len() { return; }
            perm.swap(i, j);
            bundle::reorder_rows(perm);
        });
    }
    for el in qa("#setEd .sDel") {
        let el2 = el.clone();
        listen::<MouseEvent>(&el, "click", None, move |_| bundle::ask_delete_row(idx(&el2)));
    }
    for el in qa("#setEd .sOut") {
        let el2 = el.clone();
        listen::<MouseEvent>(&el, "click", None, move |_| bundle::set_state_row(idx(&el2), if has(&el2, "on") { "쓰기" } else { "빼기" }));
    }
    for el in qa("#setEd .sKind, #setEd .sNo") {
        let r = redraw_set.clone();
        let el2 = el.clone();
        let projs = projs.clone();
        listen::<web_sys::Event>(&el, "change", None, move |_| {
            let i = idx(&el2);
            let v = el2.clone().dyn_into::<web_sys::HtmlSelectElement>().map(|x| x.value()).unwrap_or_default();
            let is_kind = has(&el2, "sKind");
            let first = projs.first().map(|x| x.0.clone()).unwrap_or_default();
            snap_all();
            bundle::rename_row(i, |s| {
                let b = &mut s["묶음"][i];
                let st = b["상태"].clone();
                if is_kind { *b = if v == "프로젝트" { json!({"종류": v, "연번": first, "장수": null}) } else { json!({"종류": v, "장수": 1}) }; if !st.is_null() { b["상태"] = st; } } else { b["연번"] = json!(v); }
            });
            log::push(json!({"명령": "묶음.설정", "자리": i, "값": if is_kind { json!({"종류": v}) } else { json!({"연번": v}) }}));
            r();
            bundle::apply();
        });
    }
    for el in qa("#setEd .sN, #setEd .sNm, #setEd .sRe, #sTot, #sMin, #sMode") {
        let r = redraw_set.clone();
        let el2 = el.clone();
        listen::<web_sys::Event>(&el, "change", None, move |_| {
            let v = el2.clone().dyn_into::<HtmlInputElement>().map(|x| x.value()).or_else(|_| el2.clone().dyn_into::<web_sys::HtmlSelectElement>().map(|x| x.value())).unwrap_or_default();
            let i = idx(&el2);
            let id = el2.id();
            let is_n = has(&el2, "sN");
            snap_all();
            bundle::rename_row(i, |s| {
                if id == "sTot" { match v.parse::<i64>() { Ok(n) => s["총쪽수"] = json!(n), Err(_) => { if let Some(o) = s.as_object_mut() { o.remove("총쪽수"); } } } }
                else if id == "sMin" { s["최소점수"] = json!(v.parse::<i64>().unwrap_or(50)); }
                else if id == "sMode" { s["배분"] = json!(v); }
                else if is_n { s["묶음"][i]["장수"] = v.parse::<i64>().map(|x| json!(x.max(1))).unwrap_or(Value::Null); }
                else if has(&el2, "sNm") { s["묶음"][i]["이름"] = json!(v); }
                else if has(&el2, "sRe") { let no = data(&el2, "no"); s["프로젝트정보"][&no]["선정이유"] = json!(v); }
            });
            log::push(json!({"명령": "쪽배분.설정", "칸": if id.is_empty() { format!("묶음{}", i) } else { id.clone() }, "값": v}));
            r();
            if is_n || id == "sTot" { toast("적어 두었습니다 — 지금 화면의 페이지는 그대로입니다"); }
            if has(&el2, "sNm") { bundle::apply(); }
        });
    }
    if let Some(b) = q("#sPages") { listen::<MouseEvent>(&b, "click", None, |_| pg::open()); }
    if let Some(b) = q("#sProj") { listen::<MouseEvent>(&b, "click", None, |_| super::pedit::new_project()); }
    if let Some(b) = q("#sAdd") {
        let r = redraw_set.clone();
        listen::<MouseEvent>(&b, "click", None, move |_| { snap_all(); upd(|s| { if let Some(a) = s["묶음"].as_array_mut() { let at = a.len().saturating_sub(1); a.insert(at, json!({"종류": "개념정리", "장수": 1, "상태": "쓰기"})); } }); log::push(json!({"명령": "묶음.추가", "종류": "개념정리"})); r(); toast("묶음을 더했습니다 — 지금 화면에는 페이지가 없습니다"); });
    }
    if let Some(b) = q("#sReset") {
        let p = plan.clone();
        listen::<MouseEvent>(&b, "click", None, move |_| {
            let p = p.clone();
            ui::confirm("설정을 처음으로 돌릴까요?", "묶음 차례 · 장수 · 프로젝트 정보 · 인적사항 값을 이 시안을 만든 때로 돌립니다.\n색 · 칸 스타일 · 글자 스타일 · 글꼴 · 인적사항 항목 · 지운 묶음은 그대로 둡니다. 되돌리기(Ctrl+Z)로 다시 살릴 수 있습니다.", "설정 처음으로", true, move || {
                let base = p.get("쪽배분설정").cloned().filter(|v| v.is_object()).unwrap_or_else(|| default_from_plan(&p));
                snap_all();
                reset_to(&base); ensure_items(); save_set();
                log::push(json!({"명령": "통합정보.처음으로"}));
                redraw();
                toast("묶음 · 프로젝트 정보 · 인적사항 값을 처음으로 돌렸습니다");
            });
        });
    }
    if let Some(b) = q("#sExp") {
        listen::<MouseEvent>(&b, "click", None, move |_| {
            let d = js_sys::Date::new_0();
            let stamp = format!("{}{:02}{:02}-{:02}{:02}{:02}", d.get_full_year(), d.get_month() + 1, d.get_date(), d.get_hours(), d.get_minutes(), d.get_seconds());
            let mut s = get(|s| s.clone());
            s["설명"] = json!("P-004 배치생성 설정 — 시안 통합정보 탭에서 내보냄. 묶음 차례 = 페이지 차례 = 둘째 탭줄. 장수 null = 자동. 상태 빼기 = 이 문서에서 뺀 묶음.");
            s["내보낸때"] = json!(stamp);
            let name = format!("설정_쪽배분_{}.json", stamp);
            let text = serde_json::to_string_pretty(&s).unwrap();
            spawn_local(async move {
                match call("exportPlan", &[name.clone().into(), text.into(), Array::new().into()]).await {
                    Ok(v) => {
                        let how = v.as_string().unwrap_or_default();
                        if how == "blocked" { toast("「자료소스」는 원본 폴더라 저장하지 않습니다 — 「저장하기 ▾」의 「폴더 바꾸기」로 「10_배치표 내보내기」를 골라 주세요"); return; }
                        if how.is_empty() { return; }
                        toast(&format!("{}: {} — 지금 화면의 페이지는 그대로입니다", if how == "download" { "내려받기".to_string() } else { format!("「{}」에 저장", how) }, name));
                    }
                    Err(_) => toast("설정 내보내기에 실패했습니다"),
                }
            });
        });
    }
}

/// 「설정 처음으로」: 이 시안이 만든 값(묶음 · 배분 · 프로젝트 정보 · 인적사항 값)만 돌림. 작가님이 더한 색 · 스타일 · 글꼴 · 항목 · 지운 묶음은 그대로
fn reset_to(base: &Value) {
    let mut base = base.clone();
    // 지운 묶음은 되살리지 않음 (지운 것마다 한 줄씩 뺌)
    let gone: Vec<String> = set_now()["지운묶음"].as_array().map(|a| a.iter().map(sv).collect()).unwrap_or_default();
    if let Some(a) = base["묶음"].as_array_mut() { for g in &gone { let k = g.split('#').next().unwrap_or(g); if let Some(i) = a.iter().position(|b| bundle::skey(b) == k) { a.remove(i); } } }
    SET.with(|s| {
        let mut s = s.borrow_mut();
        bundle::unrename(&mut s);
        if !s.is_object() { *s = json!({}); }
        let Some(o) = s.as_object_mut() else { return };
        for k in ["묶음", "총쪽수", "배분", "최소점수", "프로젝트정보", "인적사항"] {
            match base.get(k) { Some(v) => { o.insert(k.into(), v.clone()); } None => { o.remove(k); } }
        }
    });
}

/// 프로젝트 정보 표 (D7: 통합정보에서 쪽배분 · 인적사항 다음) — 비운 칸은 배치표(폴더 이름에서 읽은) 값을 회색 안내 글로
fn draw_pinfo(plan: &Value) {
    let s = get(|s| s.clone());
    let projs = proj_nos(plan);
    let mut prow = String::new();
    for (pno, _, _) in &projs {
        let pr = &plan["프로젝트"][&format!("P{}", pno)];
        let si = &s["프로젝트정보"][pno];
        let ph = |alt: &[&str]| -> String { alt.iter().map(|x| sv(&pr[*x])).find(|x| !x.is_empty()).unwrap_or_default() };
        let cell = |f: &str, p: String, w: &str| format!(r#"<td><input class="pI" data-no="{}" data-f="{}" value="{}" placeholder="{}" style="width:{}"></td>"#, pno, f, esc(&{ let v = sv(&si[f]); if v == p { String::new() } else { v } }), esc(&p), w);
        prow += &format!(r#"<tr><td><span class="dot" style="background:{}">{}</span></td>{}{}{}{}</tr>"#, sv(&pr["색"]), esc(pno),
            cell("번호", ph(&["번호", "연번"]), "4.5em"), cell("짧은이름", ph(&["짧은이름", "이름"]), "16em"), cell("설명", ph(&["설명", "선정이유"]), "100%;min-width:18em"), cell("결과", ph(&["결과"]), "9em"));
    }
    let h = format!(r#"<div class="pinfo"><span class="mut">그림 설명 띠(번호 · 제목 · 설명 · 결과)에 들어가는 값. 비우면 회색 글(폴더 이름에서 읽은 값)을 씀. 그림 칸에서 직접 고친 글이 있으면 그 칸만 그 글이 먼저입니다.</span>
<table class="setT pinfoT"><tr><th>연번</th><th>번호</th><th>제목 (짧은 이름)</th><th>설명</th><th>결과</th></tr>{}</table></div>"#, prow);
    let host = match q("#pinfoEd") { Some(h) => h, None => {
        let Some(se) = q("#setEd") else { return };
        let d = create("div", ""); d.set_id("pinfoIn"); se.append_child(&d).ok(); d
    } };
    host.set_inner_html(&h);
    for el in qa(".pI") {
        let el2 = el.clone();
        listen::<web_sys::Event>(&el, "input", None, move |_| {
            let (no, f) = (data(&el2, "no"), data(&el2, "f"));
            let v = el2.clone().dyn_into::<HtmlInputElement>().map(|x| x.value()).unwrap_or_default();
            if el2.get_attribute("data-sn").is_none() { el2.set_attribute("data-sn", "1").ok(); snap_all(); }
            upd(|s| { if !s["프로젝트정보"].is_object() { s["프로젝트정보"] = json!({}); } if !s["프로젝트정보"][&no].is_object() { s["프로젝트정보"][&no] = json!({}); } s["프로젝트정보"][&no][&f] = json!(v); });
            with(|a| a.render_all());
        });
        let el4 = el.clone();
        listen::<web_sys::Event>(&el, "blur", None, move |_| { el4.remove_attribute("data-sn").ok(); });
        let el3 = el.clone();
        listen::<web_sys::Event>(&el, "change", None, move |_| {
            el3.remove_attribute("data-sn").ok();
            let (no, f) = (data(&el3, "no"), data(&el3, "f"));
            let v = el3.clone().dyn_into::<HtmlInputElement>().map(|x| x.value()).unwrap_or_default();
            log::push(json!({"명령": "프로젝트.정보", "번호": no, "값": {f: v}}));
        });
    }
}

const KINDS: [&str; 5] = ["공통", "개념정리", "프로젝트", "분야별계획", "마무리"];

#[allow(dead_code)]
fn draw_person(plan: &Value) {
    let Some(host) = q("#personEd") else { return };
    let s = get(|s| s.clone());
    let fields: Vec<(String, String)> = plan["인적사항칸"].as_array().map(|a| a.iter().map(|kv| (sv(&kv[0]), sv(&kv[1]))).collect()).unwrap_or_else(|| {
        [("이름", "이름"), ("부제", "부제"), ("기간", "기간"), ("한줄소개", "한 줄 소개"), ("프로필", "프로필"), ("강점1", "강점 1"), ("강점2", "강점 2"), ("강점3", "강점 3"), ("경력흐름", "경력 흐름 한 줄"), ("그밖업무", "그 밖의 주요 업무"), ("도구", "다루는 도구"), ("기타현상", "기타 — 현상설계"), ("기타실무", "기타 — 실무"), ("맺음말", "맺음말"), ("연락처", "연락처")]
            .iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    });
    // 이 인적사항이 들어가는 칸 (배치표의 「작가정보」)
    let mut used: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (pi, pg) in plan["쪽"].as_array().cloned().unwrap_or_default().iter().enumerate() {
        for (bi, b) in pg["블록"].as_array().cloned().unwrap_or_default().iter().enumerate() {
            let k = sv(&b["작가정보"]);
            if !k.is_empty() { used.entry(k).or_default().push(format!("{}_{}", pi, bi)); }
        }
    }
    let mut h = String::from(r#"<div class="mut" style="margin-bottom:8px">여기 적은 것은 표지 · 프로필 · 수행 범위 · 마무리 페이지의 해당 칸에 바로 들어가고(페이지 시안에서 확인), 「설정 내보내기」를 누르면 설정 파일에 함께 저장되어 다음 생성에도 남습니다. 공개할 범위는 작가님이 정해 주세요.</div><div class="pgrid">"#);
    for (k, label) in &fields {
        let v = sv(&s["인적사항"][k]);
        let n = used.get(k).map(|v| v.len()).unwrap_or(0);
        let tall = v.lines().count() > 1 || matches!(k.as_str(), "프로필" | "그밖업무" | "도구" | "기타현상" | "기타실무" | "맺음말");
        h += &format!(r#"<label class="pf{}"><span>{}<small>{}</small></span><textarea class="pIn" data-k="{}" rows="{}">{}</textarea></label>"#,
            if tall { " tall" } else { "" }, esc(label), if n > 0 { format!(" · 칸 {}개", n) } else { " · 이 문서에 쓰는 칸 없음".into() }, esc(k), if tall { 5 } else { 1 }, esc(&v));
    }
    h += "</div>";
    host.set_inner_html(&h);
    for el in qa("#personEd .pIn") {
        let el2 = el.clone();
        let used = used.clone();
        listen::<web_sys::Event>(&el, "input", None, move |_| {
            let k = data(&el2, "k");
            let v = js_sys::Reflect::get(&el2, &"value".into()).ok().and_then(|x| x.as_string()).unwrap_or_default();
            upd(|s| { if !s["인적사항"].is_object() { s["인적사항"] = json!({}); } s["인적사항"][&k] = json!(v); });
            // 쪽 시안의 그 칸에 바로 반영 (손본 글로 남아 배치표 내보내기에도 들어감)
            if let Some(keys) = used.get(&k) {
                with(|a| {
                    for bk in keys {
                        a.s.txt.insert(bk.clone(), v.clone());
                        if let Some(el) = q(&format!(".blk[data-k=\"{}\"]", bk)) {
                            if el.query_selector(":scope > .tx").ok().flatten().is_none() { let tx = create("div", "tx"); el.append_child(&tx).ok(); }
                            for st in qa_in(&el, ":scope > .state") { st.remove(); }
                            cls(&el, "st-need", false);
                        }
                    }
                    a.render_all(); a.save();
                });
            }
        });
    }
}

// ───── B v2.6.3: 글꼴 · 글자 스타일이 통합정보에 쓰는 문 (style.rs가 부름) ─────
/// 통합정보 한 칸 쓰기 (「글꼴」 · 「글자스타일」)
pub fn set_put(key: &str, v: Value) { upd(|s| { if !s.is_object() { *s = json!({}); } s[key] = v; }); }
