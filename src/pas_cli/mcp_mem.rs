//! v2.6.28 AI 도구 — 데이터 지도 · 낱말 찾기 · 프로젝트 기억 (읽기). 적기는 「후보」에만 (작가가 화면에서 「기억하기」를 눌러야 기억)
//! 나가는 글은 모두 개인 값(전화 · 메일 · 주민번호 · 사용자 폴더 · 열쇠 · 인적사항)을 가림
use crate::mcp::Server;
use pas_tools::mapfs;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const NAMES: [&str; 4] = ["data_map", "find", "recall", "remember"];

/// 문서 둘레의 자료소스 → 지난번에 쓴 것
fn source_of(dir: &Path) -> Option<PathBuf> {
    dir.parent().map(|d| d.join("자료소스")).filter(|p| p.is_dir())
        .or_else(|| crate::remembered()["자료소스"].as_str().map(PathBuf::from).filter(|p| p.is_dir() && crate::gate::allow(p).is_ok()))
}

pub fn call(s: &mut Server, name: &str, args: &Value) -> Result<Value, String> {
    let (p, d) = s.doc(args)?;
    let dir = p.parent().map(|d| d.to_path_buf()).unwrap_or_default();
    let doc = &d.v;
    let extra = mapfs::personal(doc);
    let project = args["project"].as_str().unwrap_or("").trim().to_string();
    if !project.is_empty() && !pas_core::memo::project_ok(&project) { return Err("project는 「공통」이나 번호(01 …)입니다".into()); }
    let mine = |v: &Value| project.is_empty() || v["project"] == project.as_str();
    let mut out = match name {
        "data_map" => {
            let mut m = mapfs::map(doc, &dir, source_of(&dir).as_deref())?;
            for k in ["pages", "uses", "missing", "unused", "low"] { if let Some(a) = m[k].as_array_mut() { a.retain(|v| mine(v)); } }
            if let Some(a) = m["projects"].as_array_mut() { for x in a { let id = x["id"].as_str().unwrap_or("").to_string(); let n = &doc["통합정보"]["프로젝트정보"][&id]["이름"]; if !n.is_null() { x["name"] = n.clone(); } } }
            m
        }
        "find" => mapfs::search(doc, &dir, source_of(&dir).as_deref(), args["query"].as_str().filter(|q| !q.trim().is_empty()).ok_or("query(찾을 말)가 필요합니다")?, &project)?,
        "recall" => mapfs::recall(doc, &dir, &project, args["query"].as_str().unwrap_or("")),
        "remember" => {
            let e = mapfs::propose(&dir, args, &s.who, doc)?;
            json!({"제안": e, "알림": "아직 기억이 아닙니다 — 작가님이 PAS 화면의 AI ▸ 기억 에서 「기억하기」를 눌러야 합니다"})
        }
        _ => return Err("모르는 도구".into()),
    };
    mapfs::mask_all(&mut out, &extra);
    Ok(out)
}
