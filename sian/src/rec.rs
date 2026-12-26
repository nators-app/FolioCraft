//! 기록 · 잠금 검사 · 다시 하기 (v2.6.3)
//! - 화면이 문서를 바꿀 때마다(저장 직전) 바로 앞 상태와 비교해 「명령」 기록을 남김 (코어 · CLI와 같은 이름)
//! - 잠긴 칸 · 쪽을 바꾼 것이 있으면 그 칸만 되돌리고 알림
//! - 다시 하기 (Ctrl+Y · Ctrl+Shift+Z)
use super::*;
use std::cell::Cell;

thread_local! {
    static LAST: RefCell<Option<St>> = RefCell::new(None);
    /// 방금 셈한 바뀐 칸 (그리고 바로 보관할 때 두 번 견주지 않게)
    static CH: RefCell<Option<HashSet<String>>> = const { RefCell::new(None) };
    static REDO: RefCell<Vec<String>> = RefCell::new(vec![]);
    static QUIET: Cell<bool> = Cell::new(false);
}

pub fn init(a: &App) { log::see(a); LAST.with(|l| *l.borrow_mut() = Some(a.s.clone())); }
pub fn quiet(b: bool) { QUIET.with(|q| q.set(b)); }
fn is_quiet() -> bool { QUIET.with(|q| q.get()) }
pub fn redo_push(s: String) { REDO.with(|r| { let mut r = r.borrow_mut(); r.push(s); if r.len() > 200 { r.remove(0); info::on_redo_trim(); libback::on_redo_trim(); } }); }
pub fn redo_len() -> usize { REDO.with(|r| r.borrow().len()) }
/// 다시 하기 목록을 비우며 꺼냄 · 도로 넣음
pub fn redo_take() -> Vec<String> { REDO.with(|r| std::mem::take(&mut *r.borrow_mut())) }
pub fn redo_put(v: Vec<String>) { REDO.with(|r| *r.borrow_mut() = v); }
/// 기록 목록 (저장할 때 문서에 함께 넣음 · 최근 500개)
pub fn records() -> Value { log::all() }
/// 바깥(불러오기 등)에서 기록을 이어 받을 때
#[allow(dead_code)]
pub fn set_records(v: &Value) { log::set_all(v); }

pub fn can_redo() -> bool { REDO.with(|r| !r.borrow().is_empty()) }
pub fn redo() {
    with(|a| {
        if dragx::cancel(a) { return; }
        let Some(t) = REDO.with(|r| r.borrow_mut().pop()) else { toast("다시 할 것이 없습니다"); return };
        let Ok(s) = serde_json::from_str::<St>(&t) else { return };
        let cur = serde_json::to_string(&a.s).unwrap_or_default();
        let set = info::on_redo(&t, redo_len(), a.undo.len(), &cur);
        let gone = libback::redo(a, &t, redo_len(), a.undo.len(), &cur);
        super::comp::on_redo(a, &t, a.undo.len());
        a.undo.push(cur);
        let old = std::mem::replace(&mut a.s, s);
        super::restore_view(a, &old, set);
        toast(&gone.map(|n| words::lib_deled(&n)).unwrap_or_else(|| "다시 했습니다".into()));
    });
}

fn page_of(s: &St, plan_pages: usize, k: &str) -> usize {
    let _ = plan_pages;
    if is_orig(k) { k.split('_').next().and_then(|x| x.parse().ok()).unwrap_or(usize::MAX) } else { s.add.get(k).map(|a| a.p).unwrap_or(usize::MAX) }
}
fn keys(p: &St, c: &St) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    let mut had: HashSet<String> = HashSet::new();
    let mut add = |it: &mut dyn Iterator<Item = &String>| for k in it { if had.insert(k.clone()) { v.push(k.clone()); } };
    add(&mut p.geo.keys()); add(&mut c.geo.keys()); add(&mut p.del.keys()); add(&mut c.del.keys());
    add(&mut p.sty.keys()); add(&mut c.sty.keys()); add(&mut p.dat.keys()); add(&mut c.dat.keys());
    add(&mut p.txt.keys()); add(&mut c.txt.keys()); add(&mut p.rt.keys()); add(&mut c.rt.keys());
    add(&mut p.lab.keys()); add(&mut c.lab.keys()); add(&mut p.img.keys()); add(&mut c.img.keys());
    add(&mut p.view.keys()); add(&mut c.view.keys());
    v
}
fn jv<T: Serialize>(x: Option<&T>) -> Value { x.map(|v| serde_json::to_value(v).unwrap_or(Value::Null)).unwrap_or(Value::Null) }

/// 표 자료가 칸 글만 바뀌었나 (줄 · 열 수 같음, 다른 설정 같음)
fn cells_only(p: &Value, c: &Value) -> bool {
    let (Some(gp), Some(gc)) = (tbl::grid_of(p), tbl::grid_of(c)) else { return false };
    if gp.len() != gc.len() || gp.iter().zip(gc.iter()).any(|(a, b)| a.len() != b.len()) { return false; }
    let strip = |d: &Value| { let mut d = d.clone(); if let Some(o) = d.as_object_mut() { o.remove("표"); o.remove("항목"); o.remove("손봄"); o.remove("줄색"); } d };
    strip(p) == strip(c)
}
/// 자료 바뀜 → 표.셀 · 표.줄넣기/줄빼기 · 표.열넣기/열빼기 · 칸.자료
fn dat_cmds(k: &str, p: Option<&Value>, c: Option<&Value>) -> Vec<Value> {
    // v2.6.14 도형: 알맹이로 적음 (아주 큰 것은 기록에서만 줄임)
    if let Some(d) = c.filter(|d| v2614::is_shape(d)) { let mut d = pool::full(d); if d["svg"].as_str().map(|s| s.len() > 20000).unwrap_or(false) { d["svg"] = json!(""); return vec![json!({"명령": "칸.자료", "칸": k, "자료": d, "줄임": "큰 도형이라 기록에서는 그림을 줄임"})]; } return vec![json!({"명령": "칸.자료", "칸": k, "자료": d})]; }
    let (Some(p), Some(c)) = (p, c) else { return vec![json!({"명령": "칸.자료", "칸": k, "자료": c.cloned().unwrap_or(Value::Null)})] };
    if let (Some(gp), Some(gc)) = (tbl::grid_of(p), tbl::grid_of(c)) {
        let strip = |d: &Value| { let mut d = d.clone(); if let Some(o) = d.as_object_mut() { o.remove("표"); o.remove("항목"); o.remove("손봄"); o.remove("줄색"); } d };
        if strip(p) == strip(c) {
            if cells_only(p, c) {
                let mut v = vec![];
                for (r, (a, b)) in gp.iter().zip(gc.iter()).enumerate() { for (cc, (x, y)) in a.iter().zip(b.iter()).enumerate() { if x != y { v.push(json!({"명령": "표.셀", "칸": k, "줄": r, "열": cc, "값": y})); } } }
                return v;
            }
            let (np, nc) = (gp.len() as i64, gc.len() as i64);
            let first_diff = |a: &Vec<Vec<String>>, b: &Vec<Vec<String>>| (0..a.len().max(b.len())).find(|&i| a.get(i) != b.get(i)).unwrap_or(0);
            if nc == np + 1 { return vec![json!({"명령": "표.줄넣기", "칸": k, "자리": first_diff(&gp, &gc)})]; }
            if nc + 1 == np { return vec![json!({"명령": "표.줄빼기", "칸": k, "자리": first_diff(&gp, &gc)})]; }
            if np == nc && np > 0 {
                let (cp, cn) = (gp[0].len() as i64, gc[0].len() as i64);
                let col = (0..gp[0].len().max(gc[0].len())).find(|&j| gp.iter().zip(gc.iter()).any(|(a, b)| a.get(j) != b.get(j))).unwrap_or(0);
                if cn == cp + 1 { return vec![json!({"명령": "표.열넣기", "칸": k, "자리": col})]; }
                if cn + 1 == cp { return vec![json!({"명령": "표.열빼기", "칸": k, "자리": col})]; }
            }
        }
    }
    vec![json!({"명령": "칸.자료", "칸": k, "자료": c})]
}
/// 앞 상태 → 지금 상태 차이를 명령으로
fn diff(p: &St, c: &St, ch: &HashSet<String>) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    for (k, a) in &c.add { if !p.add.contains_key(k) {
        let g = c.geo.get(k).copied().unwrap_or([0, 1, 0, 1]);
        out.push(json!({"명령": "칸.넣기", "쪽": a.p, "종류": a.kind, "자리": g, "이름": a.label, "칸": k}));
    } }
    for k in keys(p, c).into_iter().filter(|k| ch.contains(k)) { // 바뀐 칸만 (나머지는 적을 것이 없음)
        let new_now = c.add.contains_key(&k) && !p.add.contains_key(&k);
        let gone = (!is_orig(&k) && p.add.contains_key(&k) && !c.add.contains_key(&k)) || (c.del.get(&k).copied().unwrap_or(false) && !p.del.get(&k).copied().unwrap_or(false));
        if gone { out.push(json!({"명령": "칸.빼기", "칸": k})); continue; }
        if is_orig(&k) && p.del.get(&k).copied().unwrap_or(false) && !c.del.get(&k).copied().unwrap_or(false) { out.push(json!({"명령": "칸.되살리기", "칸": k})); }
        if !c.geo.contains_key(&k) { continue; }
        let mm_ch = p.mm.get(&k) != c.mm.get(&k);
        if (!new_now && (p.geo.get(&k) != c.geo.get(&k) || mm_ch)) || (new_now && c.mm.contains_key(&k)) {
            match c.mm.get(&k) { Some(m) => out.push(json!({"명령": "칸.자리", "칸": k, "mm": m})), None => out.push(json!({"명령": "칸.자리", "칸": k, "자리": jv(c.geo.get(&k))})) }
        }
        if p.tag.get(&k).is_some() && p.tag.get(&k) != c.tag.get(&k) { out.push(json!({"명령": "칸.이름표", "칸": k, "이름표": jv(c.tag.get(&k))})); }
        if p.lab.get(&k) != c.lab.get(&k) { out.push(json!({"명령": "칸.이름", "칸": k, "이름": jv(c.lab.get(&k))})); }
        if p.rt.get(&k) != c.rt.get(&k) && c.rt.contains_key(&k) { out.push(json!({"명령": "칸.서식글", "칸": k, "조각": c.rt[&k]})); }
        else if p.txt.get(&k) != c.txt.get(&k) || (p.rt.contains_key(&k) && !c.rt.contains_key(&k)) { out.push(json!({"명령": "칸.글", "칸": k, "글": jv(c.txt.get(&k))})); }
        if p.img.get(&k) != c.img.get(&k) && !(new_now && c.img.get(&k).map(|x| x.is_none()).unwrap_or(true)) { out.push(json!({"명령": "칸.그림", "칸": k, "그림": jv(c.img.get(&k))})); }
        if p.view.get(&k).map(|v| (v.z, v.ox, v.oy, v.r)) != c.view.get(&k).map(|v| (v.z, v.ox, v.oy, v.r)) {
            let v = c.view.get(&k);
            let mut cmd = json!({"명령": "칸.보기", "칸": k, "z": v.map(|v| v.z), "ox": v.map(|v| v.ox), "oy": v.map(|v| v.oy)});
            let (r0, r1) = (p.view.get(&k).map(|v| v.r).unwrap_or(0), v.map(|v| v.r).unwrap_or(0));
            if r0 != 0 || r1 != 0 { cmd["돌림"] = json!(r1 * 90); }
            out.push(cmd);
        }
        if p.sty.get(&k) != c.sty.get(&k) {
            let (ps, cs) = (p.sty.get(&k).cloned().unwrap_or(json!({})), c.sty.get(&k).cloned().unwrap_or(json!({})));
            let mut val = Map::new();
            for (kk, vv) in cs.as_object().cloned().unwrap_or_default() { if ps.get(&kk) != Some(&vv) { val.insert(kk, vv); } }
            for kk in ps.as_object().map(|o| o.keys().cloned().collect::<Vec<_>>()).unwrap_or_default() { if cs.get(&kk).is_none() { val.insert(kk, Value::Null); } }
            if !val.is_empty() { out.push(json!({"명령": "칸.꾸밈", "칸": k, "값": val})); }
        }
        if p.dat.get(&k) != c.dat.get(&k) { out.extend(dat_cmds(&k, p.dat.get(&k), c.dat.get(&k))); }
    }
    let mut hk: Vec<&String> = p.hd.keys().chain(c.hd.keys()).collect(); hk.sort(); hk.dedup();
    for h in hk { if p.hd.get(h) != c.hd.get(h) { out.push(json!({"명령": "쪽.머리", "쪽": h.parse::<i64>().unwrap_or(0), "값": jv(c.hd.get(h))})); } }
    if p.pan != c.pan { out.push(json!({"명령": "판.설정", "값": c.pan})); }
    let mut lk: Vec<&String> = p.lock.keys().chain(c.lock.keys()).collect(); lk.sort(); lk.dedup();
    for t in lk { if p.lock.get(t) != c.lock.get(t) { out.push(json!({"명령": "잠금", "대상": t, "단계": c.lock.get(t).cloned().unwrap_or("자유".into())})); } }
    out
}

/// 복합 칸에서 조각 설정(my)만 바뀌었나 (꾸밈만 잠금에서 되는 것)
fn my_only(x: &Value, y: &Value) -> bool {
    // v2.6.22 표 셀 꾸밈도 (코어 decor_only와 같게)
    let strip = |v: &Value| { let mut v = v.clone(); if let Some(o) = v.as_object_mut() { o.remove("셀꾸밈"); } if let Some(ps) = v["칸"].as_array_mut() { for p in ps { if let Some(o) = p.as_object_mut() { o.remove("my"); } } } v };
    strip(x) == strip(y)
}
/// 잠긴 칸을 바꾼 것을 되돌림 — 되돌린 칸 수
fn guard(a: &mut App, p: &St) -> usize {
    if p.lock == a.s.lock && p.lock.is_empty() { return 0; }
    // 잠금을 바꾸는 중이거나 문서를 통째로 바꿈(불러오기) — 검사하지 않음. 작가님이 직접 할 때만 (v2.6.22: AI 제안에 잠금을 끼워 검사를 건너뛰지 못하게)
    if p.lock != a.s.lock { if pas_core::rules::mine(&log::actor()) { return 0; } a.s.lock = p.lock.clone(); }
    let np = a.plan["쪽"].as_array().map(|x| x.len()).unwrap_or(0);
    let mut n = 0;
    for k in keys(p, &a.s).into_iter().chain(a.s.add.keys().cloned().collect::<Vec<_>>()) {
        let pg = page_of(&a.s, np, &k).min(page_of(p, np, &k));
        let lv = hub::lock_of(p, &k, pg);
        if lv == "자유" { continue; }
        let text_only = lv == "글만";
        let decor_only = lv == "꾸밈만"; // v2.6.8: 꾸밈(sty) · 조각 설정(my)만 남김
        let mut bad = false;
        // 잠긴 쪽에 새 칸을 넣음
        if !p.add.contains_key(&k) && a.s.add.contains_key(&k) && !is_orig(&k) {
            a.s.add.remove(&k); a.s.geo.remove(&k); a.s.img.remove(&k); a.s.sty.remove(&k); a.s.dat.remove(&k); a.s.txt.remove(&k); a.s.rt.remove(&k); a.s.lab.remove(&k);
            n += 1; continue;
        }
        macro_rules! back { ($m:ident) => { if serde_json::to_string(&p.$m.get(&k)).ok() != serde_json::to_string(&a.s.$m.get(&k)).ok() { bad = true; match p.$m.get(&k) { Some(v) => { a.s.$m.insert(k.clone(), v.clone()); } None => { a.s.$m.remove(&k); } } } }; }
        back!(geo); back!(img); back!(add); back!(del); back!(lab); back!(mm);
        if !decor_only { back!(sty); }
        if p.view.get(&k).map(|v| (v.z, v.ox, v.oy, v.r)) != a.s.view.get(&k).map(|v| (v.z, v.ox, v.oy, v.r)) { bad = true; match p.view.get(&k) { Some(v) => { a.s.view.insert(k.clone(), v.clone()); } None => { a.s.view.remove(&k); } } }
        if !text_only { back!(txt); back!(rt); }
        let dat_ok = match (p.dat.get(&k), a.s.dat.get(&k)) { (Some(x), Some(y)) => x == y || (text_only && (cells_only(x, y) || (v2614::is_shape(x) && v2614::is_shape(y) && x["vb"] == y["vb"]))) || (decor_only && my_only(x, y)), (None, None) => true, _ => false };
        if !dat_ok { back!(dat); }
        if bad { n += 1; }
    }
    // 잠긴 쪽의 머리 칸
    let hk: Vec<String> = p.hd.keys().chain(a.s.hd.keys()).cloned().collect();
    for h in hk {
        let lv = p.lock.get(&format!("p{}", h)).map(|x| x.as_str()).unwrap_or("자유");
        if lv == "자유" || p.hd.get(&h) == a.s.hd.get(&h) { continue; }
        let mut nv = p.hd.get(&h).cloned().unwrap_or(json!({}));
        if lv == "꾸밈만" { for f in pas_core::cmd::HEAD_DECOR { match a.s.hd.get(&h).and_then(|x| x.get(f)) { Some(v) => { nv[f] = v.clone(); } None => { if let Some(o) = nv.as_object_mut() { o.remove(f); } } } } }
        if lv == "글만" { for f in ["글", "부", "쪽"] { match a.s.hd.get(&h).and_then(|x| x.get(f)) { Some(v) => { nv[f] = v.clone(); } None => { if let Some(o) = nv.as_object_mut() { o.remove(f); } } } } }
        if nv.as_object().map(|o| o.is_empty()).unwrap_or(true) { a.s.hd.remove(&h); } else { a.s.hd.insert(h.clone(), nv); }
        if p.hd.get(&h) != a.s.hd.get(&h) || lv == "잠김" { n += 1; }
    }
    n
}

/// 스타일을 지우거나 이름을 바꿔 칸 꾸밈 글만 옮긴 것 (보이는 모양은 그대로) — 잠금 검사가 되돌리지 않게
pub fn accept_sty(a: &App, keys: &[String]) {
    LAST.with(|l| if let Some(p) = l.borrow_mut().as_mut() { for k in keys { match a.s.sty.get(k) { Some(v) => { p.sty.insert(k.clone(), v.clone()); } None => { p.sty.remove(k); } } } });
}
/// 마지막으로 저장(보관)한 뒤 바뀐 칸들 — 그 칸만 다시 그리게. 판 · 머리처럼 칸 밖이 바뀌었으면 None
/// 바로 뒤에 (고치지 않고) 보관해야 함
pub fn touched(a: &App) -> Option<HashSet<String>> {
    let ch = LAST.with(|l| l.borrow().as_ref().and_then(|p| super::changed_keys(p, &a.s)));
    CH.with(|c| *c.borrow_mut() = ch.clone());
    ch
}
/// 저장 직전 (App::save 처음): 잠금 검사 → 기록
/// 돌려줌: 바뀐 칸들 (칸 밖이 바뀌었거나 모르면 None)
pub fn on_save(a: &mut App) -> Option<HashSet<String>> {
    let Some(prev) = LAST.with(|l| l.borrow_mut().take()) else { init(a); return None };
    let mut known = CH.with(|c| c.borrow_mut().take());
    if !is_quiet() {
        let n = guard(a, &prev);
        if n > 0 {
            known = None;
            a.render_all();
            kan::draw_prop(a);
            toast(&format!("잠긴 칸이라 바꾸지 않았습니다 ({}칸) — 풀려면 칸을 고르고 오른쪽 「잠금」에서 「자유」", n));
        }
    }
    let some = known.is_some();
    let ch = known.unwrap_or_else(|| super::changed_cells(&prev, &a.s));
    let mut cmds = diff(&prev, &a.s, &ch);
    if log::actor() == "화면" { trace::attach(a, &prev, &mut cmds); }
    log::follow(a);
    if !cmds.is_empty() {
        // 하나의 기록(log.rs)에 — AI 제안을 받는 중이면 그쪽이 이미 남겼으므로 건너뜀
        if log::actor() == "화면" { let tags: Vec<String> = cmds.iter().map(|c| log::tag_of(a, Some(&prev), c)).collect(); log::push_tagged("화면", cmds, &tags); }
        if !is_quiet() { REDO.with(|r| r.borrow_mut().clear()); }
    }
    let whole = !some && super::beyond_cells(&prev, &a.s);
    let now = if whole { a.s.clone() } else { super::follow(prev, &a.s, &ch) };
    LAST.with(|l| *l.borrow_mut() = Some(now));
    if whole { None } else { Some(ch) }
}
/// 편집 상태(St) 밖의 바뀜(글꼴 · 글자 스타일 같은 통합정보)도 같은 기록에
pub fn log(cmd: Value) { log::push_by(&log::actor(), cmd); }
