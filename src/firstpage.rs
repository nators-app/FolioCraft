//! 문서가 하나도 없는 폴더에서 켰을 때의 첫 화면. 시작 화면과 새 문서 창은 편집 화면과 같은 것을 씀 (sian/src/start.js · start.css).
//! 누르기 전에는 폴더에 아무것도 만들지 않음. 값(글자 크기 등)은 HTML 들여오기의 기본값과 같음.
use crate::{fsname, inst};
use serde_json::Value;
use std::path::Path;

use pas_core::doc::{blank_with, new_name};

/// 새 문서를 폴더에 → 파일 이름. spec = 새 문서 창에서 정한 값 (없으면 A3 한 페이지)
pub fn make(exp: &Path, spec: &Value) -> Result<String, String> {
    let now = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let d = blank_with(&now, spec)?;
    let p = fsname::write_new(exp, &format!("{}_{}", clean(&new_name(spec)), now), &pas_core::docname::EXT[1..], d.to_string().as_bytes()).map_err(|e| fsname::why(&e, exp))?;
    Ok(name(&p))
}
/// 파일 이름에 쓸 수 없는 글자를 바꿈
fn clean(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_control() || r#":*?"<>|/\"#.contains(c) { '_' } else { c }).take(100).collect();
    let s = s.trim().trim_start_matches('.').trim_end_matches(['.', ' ']);
    if s.is_empty() { "문서".into() } else { s.replace(".판", "_판") }
}
fn name(p: &Path) -> String { p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default() }
/// 화면에서 고른 문서의 내용을 폴더로 가져옴 → (파일 이름, 알릴 것). 있던 파일은 덮지 않음
pub fn bring(exp: &Path, given: &str, body: &[u8]) -> Result<(String, Vec<String>), String> {
    let v: Value = serde_json::from_slice(body.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(body)).map_err(|_| "PAS 문서가 아니거나 깨졌습니다".to_string())?;
    // 다음에 켤 때 문서로 알아보는 이름으로 (.folc · 배치표….json)
    let last = given.rsplit(['/', '\\']).next().unwrap_or("");
    let stem: String = pas_core::docname::stem(last).chars().map(|c| if c.is_control() || r#":*?"<>|"#.contains(c) { '_' } else { c }).take(100).collect();
    let stem = if stem.trim().is_empty() { "문서".to_string() } else { stem.trim().to_string() };
    let n = if v.get("PAS문서").is_some() { format!("{}{}", stem, pas_core::docname::ext_of(last).unwrap_or(pas_core::docname::EXT)) } else if stem.starts_with("배치표") { format!("{}.json", stem) } else { format!("배치표_{}.json", stem) };
    let d = std::env::temp_dir().join(format!("pas_do_{}_{}", std::process::id(), chrono::Local::now().timestamp_micros()));
    std::fs::create_dir(&d).map_err(|e| fsname::why(&e, &d))?;
    let p = d.join(&n);
    let r = inst::write_atomic(&p, body).map_err(|e| fsname::why(&e, &p)).and_then(|_| crate::shellopen::bring(exp, &p));
    let _ = std::fs::remove_file(&p);
    let _ = std::fs::remove_dir(&d);
    r
}

/// 화면 (머리의 표는 web::inject 가 읽어 보안 머리를 붙임)
pub fn html() -> String { include_str!("firstpage.html").replace("__NONCE__", &crate::web::token()).replace("/*CSS*/", include_str!("../sian/src/start.css")).replace("/*START*/", include_str!("../sian/src/start.js")).replace("\"SIZES\"", &pas_core::paper::starts().to_string()) }

#[cfg(test)]
mod tests {
    use super::*;
    use pas_core::doc::blank;
    #[test]
    fn new_and_brought_docs_are_found_next_time_and_never_overwrite() {
        let d = std::env::temp_dir().join(format!("pas_ft_{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap();
        let (a, b) = (make(&d, &Value::Null).unwrap(), make(&d, &Value::Null).unwrap());
        assert_ne!(a, b);
        let n = make(&d, &serde_json::json!({"이름": "../가:나.판3", "쪽수": 2})).unwrap(); assert!(n.starts_with("_가_나_판3_") && d.join(&n).is_file(), "{}", n); std::fs::remove_file(d.join(n)).unwrap();
        assert!(make(&d, &serde_json::json!({"쪽수": 0})).is_err());
        let t = blank("x").to_string();
        let (c, _) = bring(&d, r"..\..\내 것.json", t.as_bytes()).unwrap();
        assert_eq!(c, "내 것.folc");
        assert_ne!(bring(&d, "내 것.pas.json", blank("y").to_string().as_bytes()).unwrap().0, c);
        assert_eq!(std::fs::read_to_string(d.join(&c)).unwrap(), t);
        assert_eq!(bring(&d, "나.json", blank("x")["배치표"].to_string().as_bytes()).unwrap().0, "배치표_나.json");
        assert!(bring(&d, "a.json", b"{}").is_err() && bring(&d, "a.json", b"hi").is_err());
        assert_eq!(crate::sian_build::plans(&d.join("없음"), &d).len(), 5);
        let _ = std::fs::remove_dir_all(&d);
    }
}
