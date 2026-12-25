//! 대화 저장 · 이어 하기. 그림은 빼고(쪽만 적힘), 제공자 원래 답(생각 블록 · 서명)도 빼고, 열쇠가 섞였으면 지움.
//! 원래 답을 빼는 까닭: 그림이 빠진 앞글에 생각 블록을 붙여 보내면 Claude 가 400으로 거절함.
use crate::key::Secret;
use crate::types::*;
use serde_json::{json, Value};

fn part(p: &Part) -> Value {
    match p {
        Part::Text(t) => json!({"글": t}), Part::Image { .. } => json!({"글": "[그림은 저장하지 않음]"}),
        Part::Call { id, name, args } => json!({"부름": name, "번호": id, "값": args}),
        Part::Result { id, name, parts, is_error } => json!({"결과": name, "번호": id, "안됨": is_error, "내용": parts.iter().map(part).collect::<Vec<_>>()}),
    }
}
fn back(v: &Value) -> Option<Part> {
    let s = |k: &str| v[k].as_str().map(String::from);
    if let Some(t) = s("글") { return Some(Part::Text(t)); }
    if let Some(n) = s("부름") { return Some(Part::Call { id: s("번호")?, name: n, args: v["값"].clone() }); }
    Some(Part::Result { name: s("결과")?, id: s("번호")?, is_error: v["안됨"] == true, parts: v["내용"].as_array()?.iter().filter_map(back).collect() })
}
pub fn save(msgs: &[Msg], keys: &[&Secret]) -> String {
    let l: Vec<Value> = msgs.iter().map(|m| match m { Msg::User(p) => json!({"누가": "나", "조각": p.iter().map(part).collect::<Vec<_>>()}), Msg::Assistant { parts, .. } => json!({"누가": "AI", "조각": parts.iter().map(part).collect::<Vec<_>>()}) }).collect();
    let mut t = serde_json::to_string_pretty(&json!({"PAS대화": 1, "말": l})).unwrap_or_default();
    for k in keys { t = k.scrub(&t); }
    t
}
pub fn load(t: &str) -> Result<Vec<Msg>, String> {
    let v: Value = serde_json::from_str(t).map_err(|_| "대화 파일을 읽지 못했습니다".to_string())?;
    if v["PAS대화"] != 1 { return Err("PAS 대화 파일이 아닙니다".into()); }
    let mut m: Vec<Msg> = v["말"].as_array().into_iter().flatten().map(|x| { let p = x["조각"].as_array().into_iter().flatten().filter_map(back).collect(); if x["누가"] == "나" { Msg::User(p) } else { Msg::Assistant { parts: p, raw: None } } }).collect();
    mend(&mut m);
    Ok(m)
}
/// 도구를 부르고 끝난 채 꺼졌으면(정전 · 멈춤) 그 뒤를 잘라 냄. 짝 없는 부르기는 모든 제공자가 거절함
pub fn mend(m: &mut Vec<Msg>) {
    while let Some(Msg::Assistant { parts, .. }) = m.last() { if parts.is_empty() || parts.iter().any(|p| matches!(p, Part::Call { .. })) { m.pop(); } else { break; } }
}
