//! 칸 프리셋 폴더 읽기 — `06\칸프리셋\목록.json`(잇는 문서) + 거기 적힌 레이아웃 파일들
//!
//! 목록.json이 레이아웃 파일을 한 줄씩 잇는다. 프로그램은 목록만 읽고, 줄에 적힌 파일만 연다.
//! 파일이 없거나 틀린 줄은 건너뛰고 점검 글로 남긴다(시안 만들기는 멈추지 않음).
use base64::Engine;
use pas_core::preset;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub const DIR: &str = "칸프리셋";
pub const INDEX: &str = "목록.json";

fn sv(v: &Value) -> String { v.as_str().unwrap_or("").to_string() }
fn read(p: &Path) -> Result<Value, String> {
    let t = fs::read_to_string(p).map_err(|e| format!("{}: {}", p.display(), e))?;
    serde_json::from_str(t.trim_start_matches('\u{feff}')).map_err(|e| format!("{}: JSON 오류 {}", p.display(), e))
}

/// 프리셋 폴더 찾기: 06 작업소스 안 `칸프리셋`
pub fn find_dir(work_dir: &Path) -> Option<PathBuf> {
    // v2.6.13 05\_System\칸프리셋 이 먼저 (프로그램 설정 자리)
    if let Some(s) = crate::sysdir::find(work_dir) { let d = s.join(DIR); if d.join(INDEX).exists() { return Some(d); } }
    let d = work_dir.join(DIR);
    if d.join(INDEX).exists() { Some(d) } else { None }
}

pub struct Loaded { pub items: Vec<Value>, pub bundles: Vec<Value>, pub notes: Vec<String> }

/// 목록과 레이아웃 파일들을 읽음. with_preview면 미리보기 그림을 data URL로 넣음(시안 HTML용)
pub fn load(dir: &Path, with_preview: bool) -> Result<Loaded, String> {
    let idx = read(&dir.join(INDEX))?;
    let mut items = vec![];
    let mut notes = vec![];
    for row in idx["레이아웃"].as_array().cloned().unwrap_or_default() {
        let rel = sv(&row["파일"]);
        if rel.is_empty() { notes.push(format!("목록 줄에 파일이 없음: {}", sv(&row["이름"]))); continue; }
        let fp = dir.join(rel.replace('\\', "/"));
        let mut p = match read(&fp) { Ok(p) => p, Err(e) => { notes.push(format!("못 읽음 — {}", e)); continue; } };
        // 목록 줄의 이름 · 분류 · 묶음이 파일보다 우선(목록만 고쳐도 반영되게)
        for k in ["이름", "분류", "묶음"] { if row[k].is_string() { p[k] = row[k].clone(); } }
        if p["id"].as_str().map(|x| x.is_empty()).unwrap_or(true) { p["id"] = row["id"].clone(); }
        let errs = preset::check(&p);
        if !errs.is_empty() { notes.push(format!("건너뜀 — {}: {}", rel, errs.join(" · "))); continue; }
        if with_preview {
            if let Some(pv) = p["미리보기"].as_str() {
                let pp = fp.parent().unwrap_or(dir).join(pv);
                match fs::read(&pp) {
                    Ok(b) => { let mime = if pv.to_lowercase().ends_with(".png") { "image/png" } else { "image/jpeg" }; p["미리보기"] = json!(format!("data:{};base64,{}", mime, base64::engine::general_purpose::STANDARD.encode(b))); }
                    Err(_) => { notes.push(format!("미리보기 그림 없음: {}", pp.display())); p["미리보기"] = Value::Null; }
                }
            }
        } else if let Some(o) = p.as_object_mut() { o.remove("미리보기"); }
        p["파일"] = json!(rel);
        items.push(p);
    }
    Ok(Loaded { items, bundles: idx["묶음"].as_array().cloned().unwrap_or_default(), notes })
}

/// 시안 HTML에 넣을 JSON 글 (없으면 빈 목록)
pub fn embed_json(work_dir: &Path, log: &mut Vec<String>) -> String {
    let Some(dir) = find_dir(work_dir) else { log.push(format!("  · 칸 프리셋 폴더 없음({}\\{}) — 기본 레이아웃만 씀", work_dir.display(), DIR)); return r#"{"레이아웃":[],"묶음":[]}"#.into(); };
    match load(&dir, true) {
        Ok(l) => {
            let kan = l.items.iter().filter(|p| p["종류"] == "칸").count();
            log.push(format!("  · 칸 프리셋 {}개(칸 나누기 {} · 칸 묶음/쪽 {}) · 묶음 {}개 — {}", l.items.len(), kan, l.items.len() - kan, l.bundles.len(), dir.display()));
            for n in &l.notes { log.push(format!("    ! {}", n)); }
            serde_json::to_string(&json!({"레이아웃": l.items, "묶음": l.bundles})).unwrap()
        }
        Err(e) => { log.push(format!("  ! 칸 프리셋 목록을 못 읽음: {}", e)); r#"{"레이아웃":[],"묶음":[]}"#.into() }
    }
}

/// 프리셋 폴더를 찾음 — 차례: 직접 준 폴더(칸프리셋 자체이거나 그걸 품은 곳) → 작업소스(06) → 문서 폴더에서 위로 5단계까지
/// (각 단계에서 `칸프리셋\` 과 `06_*\칸프리셋\` 을 봄)
pub fn locate(explicit: Option<&Path>, work: Option<&Path>, doc: Option<&Path>) -> Option<PathBuf> {
    let here = |d: &Path| -> Option<PathBuf> {
        if d.join(INDEX).exists() && d.file_name().map(|n| n == DIR).unwrap_or(false) { return Some(d.to_path_buf()); }
        if let Some(x) = find_dir(d) { return Some(x); }
        let mut subs: Vec<PathBuf> = fs::read_dir(d).ok()?.flatten().map(|e| e.path())
            .filter(|p| p.is_dir() && p.file_name().map(|n| n.to_string_lossy().starts_with("06")).unwrap_or(false)).collect();
        subs.sort();
        subs.iter().find_map(|s| find_dir(s))
    };
    if let Some(e) = explicit { if e.join(INDEX).exists() { return Some(e.to_path_buf()); } if let Some(x) = here(e) { return Some(x); } }
    if let Some(w) = work { if let Some(x) = here(w) { return Some(x); } }
    let mut cur = doc.and_then(|d| if d.is_dir() { Some(d.to_path_buf()) } else { d.parent().map(|p| p.to_path_buf()) });
    for _ in 0..6 { let Some(c) = cur.clone() else { break }; if let Some(x) = here(&c) { return Some(x); } cur = c.parent().map(|p| p.to_path_buf()); }
    None
}

/// id로 프리셋 정의 하나
pub fn find(dir: &Path, id: &str) -> Result<Value, String> {
    let l = load(dir, false)?;
    l.items.into_iter().find(|p| sv(&p["id"]) == id)
        .ok_or(format!("프리셋 「{}」이(가) {}\\{} 에 없습니다 — `pas 프리셋 목록` 으로 id를 확인하세요", id, dir.display(), INDEX))
}

/// 명령 안의 `칸.프리셋` 가운데 정의 없이 id만 준 것을 채움
pub fn resolve_cmds(cmds: &Value, dir: Option<&Path>) -> Result<Value, String> {
    let fill = |c: &Value| -> Result<Value, String> {
        if c["명령"] != "칸.프리셋" || c["정의"].is_object() { return Ok(c.clone()); }
        let Some(id) = c["id"].as_str().or(c["프리셋"].as_str()) else { return Ok(c.clone()) };
        let d = dir.ok_or("칸프리셋 폴더를 찾지 못했습니다 — --프리셋 <06 작업소스 또는 칸프리셋 폴더> 를 주세요")?;
        let mut c = c.clone();
        c["정의"] = find(d, id)?;
        Ok(c)
    };
    match cmds { Value::Array(a) => Ok(Value::Array(a.iter().map(fill).collect::<Result<Vec<_>, _>>()?)), c => fill(c) }
}

/// AI · CLI가 고르기 좋은 요약 목록 (그림 없이)
pub fn summary(dir: &Path, only_kan: bool, filter: &str) -> Result<Value, String> {
    let l = load(dir, false)?;
    let f = filter.to_lowercase();
    let rows: Vec<Value> = l.items.iter()
        .filter(|p| !only_kan || p["종류"] == "칸")
        .filter(|p| f.is_empty() || [&p["id"], &p["이름"], &p["분류"], &p["묶음"], &p["설명"]].iter().any(|v| sv(v).to_lowercase().contains(&f)))
        .map(|p| json!({"id": p["id"], "이름": p["이름"], "종류": p["종류"], "분류": p["분류"], "묶음": p["묶음"], "설명": p["설명"], "크기": p["크기"],
            "값": p["값"].as_array().map(|a| a.iter().map(|v| json!({"키": v["키"], "이름": v["이름"], "종류": v["종류"], "기본": v["기본"], "최소": v["최소"], "최대": v["최대"]})).collect::<Vec<_>>()),
            "파일": p["파일"]}))
        .collect();
    Ok(json!({"폴더": dir, "개수": rows.len(), "프리셋": rows, "묶음": l.bundles, "알림": l.notes}))
}
