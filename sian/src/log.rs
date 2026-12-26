//! 기록 — 화면이 문서를 바꿀 때 남기는 명령 목록 (PAS 문서 「기록」, 최근 500개)
//! `{"때":"20261215-013000","누가":"화면","명령":{"명령":"묶음.빼기","묶음":"P03"}}`
use super::*;

const MAX: usize = 500;
thread_local! { static LOG: RefCell<Vec<Value>> = RefCell::new(vec![]); }

thread_local! { static LKEY: RefCell<String> = RefCell::new(String::new()); }
fn key() -> String { LKEY.with(|k| k.borrow().clone()) }
pub fn stamp() -> String {
    let d = js_sys::Date::new_0();
    format!("{}{:02}{:02}-{:02}{:02}{:02}", d.get_full_year(), d.get_month() + 1, d.get_date(), d.get_hours(), d.get_minutes(), d.get_seconds())
}
fn store() {
    let k = key();
    // v2.6.20 브라우저에는 뒤에서부터 약 30만 자(60만 바이트)까지만 (기록이 자리를 다 차지해 새 작업이 보관되지 않던 것)
    LOG.with(|l| {
        let (mut v, mut n) = (vec![], 0);
        for x in l.borrow().iter().rev() { let t = x.to_string(); n += t.len(); if n > 600_000 { break; } v.push(t); }
        v.reverse();
        if let Some(ls) = win().local_storage().ok().flatten() { let _ = ls.set_item(&k, &format!("[{}]", v.join(","))); }
    });
}
/// 처음 한 번 — 이 시안에서 남긴 기록을 브라우저에서 다시 읽음
pub fn init() {
    let k = with(|a| format!("{}:기록", a.key)).unwrap_or_else(|| "pas-기록".into());
    LKEY.with(|x| *x.borrow_mut() = k);
    let v = win().local_storage().ok().flatten().and_then(|ls| ls.get_item(&key()).ok().flatten())
        .and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v.as_array().cloned()).unwrap_or_default();
    // 저장한 문서를 바탕으로 다시 연 것이면 그 문서에 적힌 고친 과정을 이어받음 (칸 번호는 새로 매겨졌어도 이름표로 찾음)
    let v = if v.is_empty() { q("#editlog").and_then(|e| e.text_content()).and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v.as_array().cloned()).unwrap_or_default() } else { v };
    LOG.with(|l| *l.borrow_mut() = v);
}
// ───── 어느 칸의 기록인가 (v2.6.29) ─────
// 칸 번호는 페이지를 옮기거나 다시 열면 바뀌므로, 기록 줄마다 그 칸의 이름표를 함께 적음
thread_local! { static SEEN: RefCell<BTreeMap<String, String>> = const { RefCell::new(BTreeMap::new()) }; }
/// 지금 이름표들을 바탕으로 삼음 (문서를 열거나 페이지 차례가 바뀐 때)
pub fn see(a: &App) { SEEN.with(|s| s.borrow_mut().clone_from(&a.s.tag)); }
/// 이름표를 고쳤으면 앞의 기록도 새 이름으로
pub fn follow(a: &App) {
    SEEN.with(|s| {
        let mut s = s.borrow_mut();
        if *s == a.s.tag { return; }
        LOG.with(|l| pas_core::trace::follow(&mut l.borrow_mut(), &s, &a.s.tag, true));
        super::comp::renamed(a, &s);
        s.clone_from(&a.s.tag);
    });
}
/// 새로 붙인 이름표(칸, 이름표): 지운 칸이 쓰던 이름이면 그 기록은 버림
pub fn forget(fresh: &[(String, String)]) { if !fresh.is_empty() { LOG.with(|l| pas_core::trace::forget(&mut l.borrow_mut(), fresh)); } }
/// 명령이 고친 칸의 이름표. 이제 없는 칸이면 앞 상태에서
pub fn tag_of(a: &App, prev: Option<&St>, c: &Value) -> String {
    let Some(k) = c["칸"].as_str().filter(|k| !k.is_empty()) else { return String::new() };
    a.s.tag.get(k).or_else(|| prev.and_then(|p| p.tag.get(k))).cloned().unwrap_or_else(|| if a.s.tag.values().any(|t| t == k) { k.into() } else { String::new() })
}
/// 화면에서 한 명령을 기록
pub fn push(cmd: Value) { push_by("화면", cmd); }
/// 누가(화면 · Claude …)를 정해 기록
pub fn push_by(who: &str, cmd: Value) { push_many(who, vec![cmd]); }
/// 여러 명령을 한 번에 (보관은 한 번만 — v2.6.18)
pub fn push_many(who: &str, cmds: Vec<Value>) { push_tagged(who, cmds, &[]) }
/// tags = 명령마다 그 칸의 이름표 (없으면 고친 과정을 읽을 때 안 씀)
pub fn push_tagged(who: &str, cmds: Vec<Value>, tags: &[String]) {
    if cmds.is_empty() { return; }
    let who = &ai::on_log(who, &cmds);
    LOG.with(|l| {
        let mut l = l.borrow_mut();
        for (i, cmd) in cmds.into_iter().enumerate() { l.push(pas_core::trace::mark(json!({"때": stamp(), "누가": who, "명령": cmd}), tags.get(i).map(|t| t.as_str()).unwrap_or(""))); }
        pas_core::trace::trim(&mut l, MAX);
    });
    store();
}
/// 지금 기록 전체 (PAS 문서에 넣음)
pub fn all() -> Value { LOG.with(|l| Value::Array(l.borrow().clone())) }
/// 불러온 문서의 기록으로 바꿈
pub fn set_all(v: &Value) {
    let mut a = v.as_array().cloned().unwrap_or_default();
    pas_core::trace::trim(&mut a, MAX);
    LOG.with(|l| *l.borrow_mut() = a);
    store();
}

thread_local! { static ACTOR: RefCell<String> = RefCell::new("화면".into()); }
/// 지금 바꾸는 주체 (AI 제안을 받는 동안은 「Claude」) — 화면 자동 기록이 같은 변경을 두 번 남기지 않게
pub fn set_actor(who: &str) { ACTOR.with(|a| *a.borrow_mut() = who.to_string()); }
pub fn actor() -> String { ACTOR.with(|a| a.borrow().clone()) }
