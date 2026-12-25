//! v2.6.27 서식이 든 글에 글자 스타일 · 모양 입히기 (12-08 · 12-10)
//! 글 조각(편집.rt)에는 새 열쇠를 두지 않음: 「가장 많이 쓴 모양」을 바탕으로 보고 그것을 치우면 칸의 글자 스타일이 보임.
//! 바탕과 다른 조각(제목 줄 · 강조)은 남고 「스타일과 다름」으로 셈. 「스타일대로」는 그것까지 치움.
use crate::util::sv;
use serde_json::{json, Map, Value};

/// 글자 스타일이 정하는 칸 꾸밈 열쇠
pub const CELL: [&str; 6] = ["ff", "fs", "fw", "fi", "fg", "lh"];
/// 그와 같은 뜻의 조각 열쇠 (자간 ls · 밑줄 u는 스타일에 없어 그대로 둠)
const RUN: [&str; 7] = ["pt", "c", "f", "b", "i", "w", "lh"];
/// 모양 입히기가 옮기는 조각 열쇠
const LOOK: [&str; 9] = ["pt", "c", "f", "b", "i", "w", "lh", "ls", "u"];

/// 글이 아닌 조각 (문단 사이 · 색 막대 · 번호 상자)
fn deco(r: &Value) -> bool { ["g", "bar", "bx"].iter().any(|k| r.get(*k).map(|v| !v.is_null()).unwrap_or(false)) }
fn look(r: &Value, keys: &[&str]) -> Map<String, Value> { keys.iter().filter_map(|k| r.get(*k).filter(|v| !v.is_null() && **v != json!(false)).map(|v| (k.to_string(), v.clone()))).collect() }
fn base(rt: &Value, keys: &[&str]) -> Option<Map<String, Value>> {
    let mut n: Vec<(Map<String, Value>, usize)> = vec![];
    for r in rt.as_array()?.iter().filter(|r| !deco(r)) {
        let c = sv(&r["t"]).chars().filter(|c| !c.is_whitespace()).count();
        if c == 0 { continue; }
        let l = look(r, keys);
        match n.iter_mut().find(|x| x.0 == l) { Some(x) => x.1 += c, None => n.push((l, c)) }
    }
    let m = n.iter().map(|x| x.1).max()?;
    n.into_iter().find(|x| x.1 == m).map(|x| x.0)
}
/// 글에서 가장 많이 쓴 조각 모양 (모양 복사 · 스포이트용)
pub fn main_look(rt: &Value) -> Value { Value::Object(base(rt, &LOOK).unwrap_or_default()) }
fn join(rt: &mut Value) {
    let Some(a) = rt.as_array_mut() else { return };
    let mut out: Vec<Value> = vec![];
    for r in a.drain(..) {
        let bare = |v: &Value| { let mut v = v.clone(); if let Some(o) = v.as_object_mut() { o.shift_remove("t"); } v };
        match out.last_mut() { Some(p) if !deco(p) && bare(p) == bare(&r) => { let t = sv(&p["t"]) + &sv(&r["t"]); p["t"] = json!(t); } _ => out.push(r) }
    }
    *a = out;
}
/// 글자 스타일을 칸에 붙임: 칸에 직접 적힌 같은 값과 글의 바탕 모양을 치움 (all = 조각마다 다른 모양까지 모두). name이 비면 스타일만 뗌
pub fn apply(sty: &mut Value, rt: Option<&mut Value>, name: &str, all: bool) {
    if !sty.is_object() { *sty = json!({}); }
    let Some(o) = sty.as_object_mut() else { return };
    if name.is_empty() { o.shift_remove("ts"); return; }
    o.insert("ts".into(), json!(name));
    for k in CELL { o.shift_remove(k); }
    let Some(rt) = rt else { return };
    let b = base(rt, &RUN).unwrap_or_default();
    for r in rt.as_array_mut().into_iter().flatten() {
        if deco(r) || !(all || look(r, &RUN) == b || sv(&r["t"]).trim().is_empty()) { continue; }
        if let Some(o) = r.as_object_mut() { for k in RUN { o.shift_remove(k); } }
    }
    join(rt);
}
/// 스타일과 다르게 꾸민 글 조각 수
pub fn differs(rt: &Value) -> usize { rt.as_array().into_iter().flatten().filter(|r| !deco(r) && !sv(&r["t"]).trim().is_empty() && !look(r, &RUN).is_empty()).count() }
/// 글 조각들에 다른 글의 모양을 입힘 (글자는 그대로). 조각이 없던 글이면 새로 만듦. 바꿀 것이 없으면 None
pub fn paint(rt: Option<&Value>, text: &str, l: &Value) -> Option<Value> {
    let l = l.as_object()?;
    if rt.is_none() && (l.is_empty() || text.is_empty()) { return None; }
    let mut v = rt.cloned().unwrap_or_else(|| json!([{"t": text}]));
    for r in v.as_array_mut()?.iter_mut().filter(|r| !deco(r)) {
        let Some(o) = r.as_object_mut() else { continue };
        for k in LOOK { o.shift_remove(k); }
        for (k, x) in l { if LOOK.contains(&k.as_str()) { o.insert(k.clone(), x.clone()); } }
    }
    join(&mut v);
    Some(v)
}

#[cfg(test)]
mod t {
    use super::*;
    fn rt() -> Value { json!([{"t": "제목\n", "pt": 17, "w": 750}, {"t": "", "g": 2}, {"t": "본문이 길게 이어짐 ", "pt": 10, "c": "#111111", "ls": -2}, {"t": "강조", "pt": 10, "c": "#CC0000"}, {"t": " 본문 끝", "pt": 10, "c": "#111111", "ls": -2}]) }
    #[test]
    fn style_reaches_runs() {
        let (mut s, mut r) = (json!({"fs": 9, "fg": "#222222", "bg": "#FFFFFF"}), rt());
        apply(&mut s, Some(&mut r), "본문", false);
        assert_eq!(s, json!({"bg": "#FFFFFF", "ts": "본문"}));
        assert_eq!(r[0]["pt"], 17); assert_eq!(r[1]["g"], 2);
        assert_eq!(r[2], json!({"t": "본문이 길게 이어짐 ", "ls": -2}));
        assert_eq!(r[3]["c"], "#CC0000"); assert_eq!(differs(&r), 2);
        apply(&mut s, Some(&mut r), "본문", true);
        assert_eq!(differs(&r), 0); assert_eq!(r[1]["g"], 2);
        assert_eq!(r.as_array().unwrap().iter().map(|x| sv(&x["t"])).collect::<String>(), "제목\n본문이 길게 이어짐 강조 본문 끝");
        apply(&mut s, None, "", false); assert_eq!(s, json!({"bg": "#FFFFFF"}));
    }
    #[test]
    fn look_moves() {
        let l = main_look(&rt());
        assert_eq!(l, json!({"pt": 10, "c": "#111111", "ls": -2}));
        assert_eq!(paint(None, "가나", &l), Some(json!([{"t": "가나", "pt": 10, "c": "#111111", "ls": -2}])));
        assert_eq!(paint(None, "가나", &json!({})), None);
        let p = paint(Some(&json!([{"t": "a", "c": "#FFFFFF"}, {"t": "", "g": 1}, {"t": "b"}])), "ab", &json!({"pt": 8})).unwrap();
        assert_eq!(p, json!([{"t": "a", "pt": 8}, {"t": "", "g": 1}, {"t": "b", "pt": 8}]));
    }
}
