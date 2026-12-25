//! 명령을 화면에 — 몸통은 take.rs(코어로 적용), 보이는 말은 say.rs (v2.6.22에 따로 풀던 것을 없앰)
use super::*;

pub use super::say::{line as describe, page_of as page_of_cmd};

/// 시험용: 인적사항 바꾸기 (D2 순수 함수)
#[wasm_bindgen]
pub fn debug_fill(text: String) -> String { person::fill(&text) }
/// 시험용: 기록
#[wasm_bindgen]
pub fn debug_log() -> String { log::all().to_string() }
/// 시험용: 통합정보
#[wasm_bindgen]
pub fn debug_set() -> String { info::set_now().to_string() }
