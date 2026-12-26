//! 등록한 칸(내 견본) 지우기 — 어디서 지우든 한 번 묻고, 되돌리기(Ctrl+Z) · 다시 하기로 돌아옴
//! 견본은 문서가 아니라 이 PC에 있어 편집 상태(St)에 없으므로, 되돌리기 자리 번호와 짝지어 지운 것을 기억
use super::*;
use super::words as w;

#[derive(Clone)]
struct Gone { at: usize, t: String, kind: &'static str, i: usize, it: Value }
thread_local! { static U: RefCell<Vec<Gone>> = const { RefCell::new(Vec::new()) }; static R: RefCell<Vec<Gone>> = const { RefCell::new(Vec::new()) }; }

fn find(a: &App, uid: &str) -> Option<(&'static str, usize, Value)> {
    ["칸", "레이아웃"].into_iter().find_map(|k| a.lib[k].as_array().and_then(|v| v.iter().position(|x| sv(&x["id"]) == uid).map(|i| (k, i, v[i].clone()))))
}
pub fn ask(uid: &str) {
    let Some(Some((_, _, it))) = with(|a| find(a, uid)) else { return };
    let uid = uid.to_string();
    ui::confirm(w::LIB_DEL_T, &w::lib_del(&sv(&it["name"])), w::LIB_DEL_OK, true, move || del(&uid));
}
fn del(uid: &str) {
    let name = with(|a| {
        let (kind, i, it) = find(a, uid)?;
        info::rec_snap(a);
        let at = a.undo.len().saturating_sub(1);
        let t = a.undo.last().cloned().unwrap_or_default();
        R.with(|r| r.borrow_mut().clear());
        U.with(|u| { let mut u = u.borrow_mut(); u.retain(|g| g.at < at); u.push(Gone { at, t, kind, i, it: it.clone() }); });
        if let Some(v) = a.lib[kind].as_array_mut() { v.remove(i); }
        kan::refresh_lib(a);
        Some(sv(&it["name"]))
    }).flatten();
    if let Some(n) = name { toast(&w::lib_deled(&n)); }
}
/// 되돌리기가 자리 하나(at, 그때 상태 t)를 꺼냈을 때. cur = 되돌리기 전 상태, depth = 다시 하기 자리
pub fn undo(a: &mut App, t: &str, at: usize, cur: &str, depth: usize) {
    R.with(|r| r.borrow_mut().retain(|g| g.at < depth));
    let hit = U.with(|u| { let mut u = u.borrow_mut(); u.retain(|g| g.at <= at); if u.last().map(|g| g.at == at && g.t == t).unwrap_or(false) { u.pop() } else { None } });
    let Some(g) = hit else { return };
    if let Some(v) = a.lib[g.kind].as_array_mut() { if !v.iter().any(|x| x["id"] == g.it["id"]) { let i = g.i.min(v.len()); v.insert(i, g.it.clone()); } }
    kan::refresh_lib(a);
    toast(&w::lib_back(&sv(&g.it["name"])));
    R.with(|r| r.borrow_mut().push(Gone { at: depth, t: cur.to_string(), ..g }));
}
/// 다시 하기: 다시 지움. 지웠으면 이름
pub fn redo(a: &mut App, t: &str, depth: usize, at: usize, cur: &str) -> Option<String> {
    let g = R.with(|r| { let mut r = r.borrow_mut(); r.retain(|g| g.at <= depth); if r.last().map(|g| g.at == depth && g.t == t).unwrap_or(false) { r.pop() } else { None } })?;
    if let Some(v) = a.lib[g.kind].as_array_mut() { v.retain(|x| x["id"] != g.it["id"]); }
    kan::refresh_lib(a);
    let n = sv(&g.it["name"]);
    U.with(|u| { let mut u = u.borrow_mut(); u.retain(|x| x.at < at); u.push(Gone { at, t: cur.to_string(), ..g }); });
    Some(n)
}
fn shift(v: &mut Vec<Gone>) { v.retain(|g| g.at > 0); for g in v.iter_mut() { g.at -= 1; } }
/// 되돌리기 · 다시 하기 목록이 꽉 차 앞이 잘렸을 때
pub fn on_trim() { U.with(|u| shift(&mut u.borrow_mut())); }
pub fn on_redo_trim() { R.with(|r| shift(&mut r.borrow_mut())); }
