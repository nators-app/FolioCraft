//! 문서가 하나도 없는 폴더에서 켰을 때의 첫 화면: 「새 문서 만들기」 · 「문서 열기」 둘뿐.
//! 누르기 전에는 폴더에 아무것도 만들지 않음. 값(글자 크기 등)은 HTML 들여오기의 기본값과 같음.
use crate::{fsname, inst};
use serde_json::{json, Value};
use std::path::Path;

/// 빈 문서 한 장 (A3 가로)
fn blank(now: &str) -> Value {
    let roles: Vec<Value> = [("title", "대제목", 25.0, true), ("meta", "프로젝트명 · 섹션 경로", 8.5, false), ("sub", "소제목", 12.5, true), ("body", "본문 · 도면 글", 9.6, false), ("cap", "캡션 · 표 · 숫자", 8.2, false), ("num", "쪽번호", 9.0, true)]
        .iter().map(|r| json!({"id": r.0, "name": r.1, "o": r.2, "p": r.2, "b": r.3})).collect();
    json!({"PAS문서": 1, "판번호": 1, "만든때": now, "고친때": now, "통합정보": {}, "그림": {}, "기록": [], "배치표": {
        "버전": "새 문서", "설명": "", "글자위계": roles, "단계규칙": {"단계": []},
        "판": {"w": 420, "h": 297, "ml": 20, "mr": 20, "mt": 45, "mb": 19, "gut": 4, "rgut": 4, "hdrTop": 13, "footY": 286.6, "cols": 12, "rows": 24, "머리높이": 26, "머리간격": 6},
        "프로젝트": {"C": {"연번": "", "이름": "", "짧은이름": "", "연도": "", "역할": "", "선정이유": "", "색": "#1B272B"}},
        "쪽": [{"구역": "C", "묶음": "공통", "이름": "첫 페이지", "블록": []}],
        "묶음": [{"이름": "공통", "종류": "공통", "쪽": 1}]
    }})
}
/// 새 문서를 폴더에 → 파일 이름
pub fn make(exp: &Path) -> Result<String, String> {
    let now = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let p = fsname::write_new(exp, &format!("새 문서_{}", now), "pas.json", blank(&now).to_string().as_bytes()).map_err(|e| fsname::why(&e, exp))?;
    Ok(name(&p))
}
fn name(p: &Path) -> String { p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default() }
/// 화면에서 고른 문서의 내용을 폴더로 가져옴 → (파일 이름, 알릴 것). 있던 파일은 덮지 않음
pub fn bring(exp: &Path, given: &str, body: &[u8]) -> Result<(String, Vec<String>), String> {
    let v: Value = serde_json::from_slice(body.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(body)).map_err(|_| "PAS 문서가 아니거나 깨졌습니다".to_string())?;
    // 다음에 켤 때 문서로 알아보는 이름으로 (.pas.json · 배치표….json)
    let last = given.rsplit(['/', '\\']).next().unwrap_or("");
    let low = last.to_lowercase();
    let cut = if low.ends_with(".pas.json") { 9 } else if low.ends_with(".json") { 5 } else { 0 };
    let stem: String = last.get(..last.len().saturating_sub(cut)).unwrap_or(last).chars().map(|c| if c.is_control() || r#":*?"<>|"#.contains(c) { '_' } else { c }).take(100).collect();
    let stem = if stem.trim().is_empty() { "문서".to_string() } else { stem.trim().to_string() };
    let n = if v.get("PAS문서").is_some() { format!("{}.pas.json", stem) } else if stem.starts_with("배치표") { format!("{}.json", stem) } else { format!("배치표_{}.json", stem) };
    let d = std::env::temp_dir().join(format!("pas_do_{}_{}", std::process::id(), chrono::Local::now().timestamp_micros()));
    std::fs::create_dir(&d).map_err(|e| fsname::why(&e, &d))?;
    let p = d.join(&n);
    let r = inst::write_atomic(&p, body).map_err(|e| fsname::why(&e, &p)).and_then(|_| crate::shellopen::bring(exp, &p));
    let _ = std::fs::remove_file(&p);
    let _ = std::fs::remove_dir(&d);
    r
}

/// 화면 (머리의 표는 web::inject 가 읽어 보안 머리를 붙임)
pub fn html() -> String { include_str!("firstpage.html").replace("__NONCE__", &crate::web::token()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_and_brought_docs_are_found_next_time_and_never_overwrite() {
        let d = std::env::temp_dir().join(format!("pas_ft_{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap();
        let (a, b) = (make(&d).unwrap(), make(&d).unwrap());
        assert_ne!(a, b);
        let t = blank("x").to_string();
        let (c, _) = bring(&d, r"..\..\내 것.json", t.as_bytes()).unwrap();
        assert_eq!(c, "내 것.pas.json");
        assert_ne!(bring(&d, "내 것.pas.json", blank("y").to_string().as_bytes()).unwrap().0, c);
        assert_eq!(std::fs::read_to_string(d.join(&c)).unwrap(), t);
        assert_eq!(bring(&d, "나.json", blank("x")["배치표"].to_string().as_bytes()).unwrap().0, "배치표_나.json");
        assert!(bring(&d, "a.json", b"{}").is_err() && bring(&d, "a.json", b"hi").is_err());
        assert_eq!(crate::sian_build::plans(&d.join("없음"), &d).len(), 5);
        let _ = std::fs::remove_dir_all(&d);
    }
}
