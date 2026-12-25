//! Cartea 찾기 엔진 (cartea-find 0.1.1 · MIT · Copyright (c) 2026 Nators.app · https://github.com/nators-app/pioneer)
//! index · json · search · security · sha256 · text 는 원본 그대로 둠 — 새 버전이 나오면 그 여섯 파일과 Cargo.toml 의 버전만 갈아 끼움
//! 이 파일만 PAS 것: 명령줄(main.rs) 대신 글 다발을 바로 받아 맞는 순서를 돌려줌. 파일 · 네트워크를 건드리지 않음
#![forbid(unsafe_code)]
#![allow(dead_code)]
mod index;
mod json;
mod search;
mod security;
mod sha256;
mod text;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const LICENSE: &str = include_str!("../LICENSE");

/// 글(제목, 본문)들에서 물음에 맞는 순서 — `cartea-find --docs - --json --top N` 과 같은 답
pub fn order(docs: &[(String, String)], q: &str, top: usize) -> Vec<usize> {
    let pol = security::SecPolicy::default();
    let mut st = security::SecStats::default();
    let q = security::scrub_before_index(q, &pol, &mut st);
    let q = security::strip_redaction_placeholders(&q);
    if text::clen(text::strip(&q)) < 2 { return vec![]; }
    let srcs = docs.iter().enumerate().map(|(i, (title, body))| index::Src {
        name: format!("u{:05}.txt", i),
        title: security::scrub_before_index(title, &pol, &mut st),
        text: security::scrub_before_index(body, &pol, &mut st),
        sha: None,
    }).collect();
    let mut ix = index::Index::build(None, srcs, None, index::Split::None, vec![], pol, st);
    search::find(&mut ix, &q, top).order.into_iter().map(|(u, _)| ix.units[u].doc).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_inflected_korean() {
        let d: Vec<(String, String)> = [("1 구조", "트러스 구조로 큰 공간을 엮음"), ("2 외장", "석재와 유리"), ("3 조경", "옥상 정원")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        assert_eq!(order(&d, "트러스를", 5).first(), Some(&0));
        assert_eq!(order(&d, "정원이 어디야?", 5).first(), Some(&2));
        assert!(order(&d, "", 5).is_empty() && order(&[], "정원", 5).is_empty());
    }
}
