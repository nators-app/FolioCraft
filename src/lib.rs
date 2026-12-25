//! PAS 도구 공용 라이브러리 — P-002 시안 만들기 본체 · PDF 읽기 · 표 읽기 (p002 · pas가 같이 씀)
pub mod pdfr;
pub mod preset_io;
pub mod sian_build;
pub mod tabread;
pub mod openmark;
pub mod web;
#[path = "pas_cli/cdp.rs"]
pub mod cdp; // v2.6.20 PDF 뽑기를 명령줄 · AI 도구 · 화면이 같이 씀
#[path = "pas_cli/export.rs"]
pub mod export;
pub mod pdfcheck;
pub mod pdfjob;
pub mod uiset; // v2.6.21 화면 설정
pub mod upd; // v2.6.13 업데이터
pub mod sysdir; // v2.6.13 프로그램 설정 자리 (05\_System)
pub mod inst; // v2.6.20 한 번만 켜기 · 화면 자리 · 안전한 쓰기
