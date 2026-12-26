//! v2.6.29 고친 과정 남기기 — 도형을 고칠 때마다 「무엇을 골라 무엇을 어떻게」를 기록 한 줄(칸.자료)의 「손질」에 짧은 글로
//! - 글은 앞뒤 그림을 견줘 core가 지음 (pas_core::trace). 편집 창은 step · back · again · drop 만 부르면 됨
//! - 창 밖의 「도형 고치기」는 저장(rec::on_save)에서 저절로 남음
use super::*;
use pas_core::trace as t;
use std::cell::Cell;

#[derive(Default)]
struct Run { done: Vec<Vec<String>>, undone: Vec<Vec<String>> }
thread_local! { static RUN: RefCell<HashMap<String, Run>> = RefCell::new(HashMap::new()); }

fn unit(a: &App, k: &str, vb: &Value) -> f64 { let r = v269::rect(a, k); t::unit(vb, r[2], r[3]) }
/// 요소가 아주 많아 읽지 않는 그림이 달라졌나
fn lots(before: &str, after: &str) -> bool { before != after && (t::huge(before) || t::huge(after)) }
fn lines(before: &str, after: &str, mm: f64) -> Vec<String> { if lots(before, after) { return vec![t::LOTS.into()]; } match (t::read(before, mm), t::read(after, mm)) { (Some(a), Some(b)) => t::diff(&a, &b), _ => vec![] } }
/// 창에서 한 번 고칠 때마다. 이름은 차이만으로 알 수 없는 것만 (「정렬」 「스포이드」 …). App을 빌리지 않은 자리에서 부름
pub fn step(k: &str, before: &str, after: &str, name: &str) {
    let mut l = with(|a| unit(a, k, &a.s.dat.get(k).map(|d| d["vb"].clone()).unwrap_or(Value::Null))).map(|mm| lines(before, after, mm)).unwrap_or_default();
    l.truncate(4);
    if let Some(f) = l.first_mut() { *f = t::named(name, f); }
    // 적을 말이 없는 고침도 빈 자리로 셈. 창의 되돌리기와 짝이 맞아야 함
    RUN.with(|r| { let mut r = r.borrow_mut(); let e = r.entry(k.to_string()).or_default(); e.done.push(l); e.undone.clear(); });
}
/// 창 안의 되돌리기 · 다시 하기
pub fn back(k: &str) { RUN.with(|r| if let Some(e) = r.borrow_mut().get_mut(k) { if let Some(x) = e.done.pop() { e.undone.push(x); } }) }
pub fn again(k: &str) { RUN.with(|r| if let Some(e) = r.borrow_mut().get_mut(k) { if let Some(x) = e.undone.pop() { e.done.push(x); } }) }
/// 저장하지 않고 닫을 때
pub fn drop(k: &str) { RUN.with(|r| { r.borrow_mut().remove(k); }) }

thread_local! { static UNDO: Cell<bool> = const { Cell::new(false) }; }
/// 문서 되돌리기로 저장하는 동안은 새로 고친 것으로 적지 않고 「되돌림」으로만 (그 앞의 한 줄이 없던 일이 됨)
pub fn undoing(on: bool) { UNDO.with(|u| u.set(on)); }

// 칸(이름표)마다 이번에 고치기 시작할 때의 그림 · 마지막으로 본 그림 (그 사이 AI가 바꿨으면 거기서 새로 셈)
thread_local! { static ORIGIN: RefCell<HashMap<String, (String, String)>> = RefCell::new(HashMap::new()); }
fn origin(k: &str, prev: &str, now: &str) -> String {
    ORIGIN.with(|o| { let mut o = o.borrow_mut(); let e = o.entry(k.to_string()).or_insert_with(|| (prev.into(), prev.into())); if e.1 != prev { e.0 = prev.into(); } e.1 = now.into(); e.0.clone() })
}
/// 그 상태에서 칸의 글
fn words(a: &App, s: &St, k: &str) -> String {
    if let Some(p) = s.rt.get(k).and_then(|r| r.as_array()) { return p.iter().map(|x| sv(&x["t"])).collect(); }
    s.txt.get(k).cloned().unwrap_or_else(|| if is_orig(k) { sv(&a.ob(k)["text"]) } else { String::new() })
}
/// 저장할 때: 모아 둔 차례를, 없으면 앞뒤 차이를 그 칸의 기록 줄에 붙임
pub fn attach(a: &App, prev: &St, cmds: &mut [Value]) {
    let undo = UNDO.with(|u| u.get());
    for c in cmds.iter_mut().filter(|c| c["칸"].is_string()) {
        if undo { c[t::FIELD] = json!([t::UNDO]); }
        let k = c["칸"].as_str().unwrap_or("").to_string();
        // 글은 몇 자였는지만
        if !undo && matches!(c["명령"].as_str(), Some("칸.글" | "칸.서식글")) { c[t::FIELD] = json!([t::text_edit(&words(a, prev, &k), &words(a, &a.s, &k))]); }
        if c["명령"] != "칸.자료" { continue; }
        let run = RUN.with(|r| r.borrow_mut().remove(&k)).map(|r| r.done.concat()).unwrap_or_default();
        let (Some(p), Some(n)) = (prev.dat.get(&k), a.s.dat.get(&k)) else { continue };
        if !v2614::is_shape(p) || !v2614::is_shape(n) || run.is_empty() && p["svg"] == n["svg"] { continue; }
        let (mm, ps, ns) = (unit(a, &k, &n["vb"]), pool::svg(p), pool::svg(n));
        if lots(&ps, &ns) { if !undo { c[t::FIELD] = json!([t::LOTS]); } continue; }
        let os = origin(a.s.tag.get(&k).unwrap_or(&k), &ps, &ns);
        let (Some(o), Some(y)) = (t::read(&os, mm), t::read(&ns, mm)) else { if !undo && !run.is_empty() { c[t::FIELD] = json!(t::fold(run)); } continue };
        let l = if undo { std::iter::once(t::UNDO.to_string()).chain(t::net(&o, &y)).collect() } else { t::read(&ps, mm).map(|x| t::lines(&o, &x, &y, run)).unwrap_or_default() };
        if !l.is_empty() { c[t::FIELD] = json!(l); }
    }
}
/// 고친 과정을 읽을 칸들의 그림 알맹이 · 처음 그림 · 기록을 문서에 채움 (AI 대화가 화면의 문서로 읽을 때)
pub fn fill(a: &App, d: &mut pas_core::PasDoc, ks: &[String]) {
    d.v["기록"] = log::all();
    fill_pics(a, d, ks);
}
/// 기록은 빼고 그림 알맹이만
pub fn fill_pics(a: &App, d: &mut pas_core::PasDoc, ks: &[String]) {
    take::fill_shapes(a, d, ks.iter().cloned());
    for k in ks {
        let Some((p, i)) = pas_core::util::split_key(k) else { continue };
        let b = &a.plan["쪽"][p]["블록"][i]["자료"];
        if v2614::is_shape(b) { d.v["배치표"]["쪽"][p]["블록"][i]["자료"] = pool::full(b); }
    }
}
