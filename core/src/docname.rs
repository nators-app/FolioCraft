//! 문서 파일 이름 — 확장자는 여기 한 곳에서만 정함 (작가 결정 2026-12-25 「.folc」)
//! 새로 쓰는 문서는 `.folc`, 예전 `.pas.json` 도 똑같이 문서로 읽음. 속의 내용(JSON)은 둘이 같음
pub const EXT: &str = ".folc";
pub const OLD: &str = ".pas.json";
/// 폴더 목록을 부를 때 쓰는 끝 이름들
pub const EXTS: &str = ".folc,.pas.json";

fn cut<'a>(n: &'a str, e: &str) -> Option<&'a str> {
    let i = n.len().checked_sub(e.len())?;
    (i > 0 && n.is_char_boundary(i) && n[i..].eq_ignore_ascii_case(e)).then(|| &n[..i])
}
/// 우리 문서 이름인가 (앞 버전으로 남긴 것도 참)
pub fn is_doc(n: &str) -> bool { ext_of(n).is_some() }
pub fn ext_of(n: &str) -> Option<&'static str> { [EXT, OLD].into_iter().find(|e| cut(n, e).is_some()) }
/// 앞 버전으로 남긴 문서 (이름.판3.folc)
pub fn is_backup(n: &str) -> bool { n.contains(".판") }
/// 문서 · 배치표 이름의 줄기. 다른 확장자면 그대로
pub fn stem(n: &str) -> &str { [EXT, OLD, ".json"].iter().find_map(|e| cut(n, e)).unwrap_or(n) }
/// 속이 JSON인 이름 (문서 · 배치표 · 설정)
pub fn is_json(n: &str) -> bool { cut(n, EXT).is_some() || cut(n, ".json").is_some() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_names_are_documents() {
        for (n, s) in [("가_1.folc", "가_1"), ("가_1.pas.json", "가_1"), ("가.FOLC", "가"), ("배치표_1.json", "배치표_1"), ("a.b.folc", "a.b"), ("그림.png", "그림.png"), (".folc", ".folc"), ("한", "한")] { assert_eq!(stem(n), s); }
        assert!(is_doc("가.folc") && is_doc("가.PAS.json") && !is_doc("가.json") && !is_doc("가.pas") && !is_doc(".folc"));
        assert!(is_json("가.folc") && is_json("가.json") && !is_json("가.pdf"));
        assert!(is_backup("가.판3.folc") && ext_of("가.판3.pas.json") == Some(OLD));
    }
}
