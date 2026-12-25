//! 「화면이 열려 있음」 표시 (v2.6.22) — 문서 폴더의 `.화면_열림` 파일. 화면이 떠 있는 동안 10초마다 새로 적고, 닫히면 지움.
//! 화면은 늘 자기가 들고 있는 문서를 새 이름으로 저장하므로, 그 사이 AI가 파일을 바로 고치면 다음 저장본에서 그 고침이 빠짐.
//! 그래서 이 표시가 살아 있으면 AI 연결은 바로 저장하지 않고 제안으로 남김.
use std::path::Path;
use std::time::Duration;

const NAME: &str = ".화면_열림";
/// 이만큼 새로 적히지 않으면 꺼진 화면이 남긴 것으로 봄
const STALE: Duration = Duration::from_secs(40);

pub fn touch(dir: &Path) { let _ = std::fs::write(dir.join(NAME), std::process::id().to_string()); }
/// 내가 적은 표시만 지움 (다른 PAS가 같은 폴더를 열고 있을 수 있음)
pub fn clear(dir: &Path) { let f = dir.join(NAME); if std::fs::read_to_string(&f).map(|t| t == std::process::id().to_string()).unwrap_or(false) { let _ = std::fs::remove_file(f); } }
/// 이 문서가 있는 폴더를 지금 화면이 열고 있는가
pub fn open(doc: &Path) -> bool {
    let m = doc.parent().and_then(|d| std::fs::metadata(d.join(NAME)).ok()).and_then(|m| m.modified().ok());
    m.map(|t| t.elapsed().map(|e| e < STALE).unwrap_or(true)).unwrap_or(false)
}
#[cfg(test)]
mod tests {
    #[test]
    fn mark_lives_with_screen() {
        let d = std::env::temp_dir().join(format!("pas_openmark_{}", std::process::id())); std::fs::create_dir_all(&d).unwrap();
        let doc = d.join("a.pas.json");
        assert!(!super::open(&doc)); super::touch(&d); assert!(super::open(&doc)); super::clear(&d); assert!(!super::open(&doc));
        std::fs::write(d.join(super::NAME), "다른 것").unwrap(); super::clear(&d); assert!(super::open(&doc));
        let _ = std::fs::remove_dir_all(&d);
    }
}
