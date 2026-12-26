//! PAS 안의 AI 채팅 — 회사와의 통신 · 열쇠 · 돈 셈 · 도구 고리 (문서를 읽고 고치는 일은 화면이 함)
//!
//! - `types`  : 여섯 제공자가 함께 쓰는 한 꼴 (글 · 그림 · 도구 부르기 · 도구 결과 · 쓴 양)
//! - `prov`   : Claude · OpenAI · Grok · Gemini · Ollama · LM Studio 의 요청 만들기와 흐르는 답 읽기
//! - `sse`    : 조각으로 오는 답을 줄로 (한글이 조각 사이에서 잘려도 됨)
//! - `net`    : 보내기. 윈도우는 WinHTTP, 이 PC 안(Ollama · LM Studio · 시험 서버)은 맨 소켓
//! - `call`   : 한 번 부르기 — 다시 해 보기 · 멈춤
//! - `price`  : 값 표 · 비용 셈 · 상한
//! - `agent`  : 도구 고리 (허용 목록 · 값 검사 · 횟수 · 상한 · 멈춤)
//! - `guard`  : AI가 낸 명령 묶음 거르기 (잠금 풀기 · 되돌리기로 덮어쓰기 막기)
//! - `key`    : 열쇠 보관 (윈도우 자격 증명 관리자) · 글에서 열쇠 지우기
//! - `desk`   : 회사 이름 · 알리는 글 · 도구 목록 · 지시 글 (설치판과 웹이 함께 씀)
//! - `screen` : 화면 도구(screen_*)의 이름과 허브의 일로 옮기는 법
//! - `store`  : 대화 저장 · 이어 하기 (그림과 열쇠는 빼고)
pub mod agent;
pub mod call;
pub mod desk;
pub mod guard;
pub mod key;
pub mod net;
pub mod price;
pub mod prov;
pub mod screen;
pub mod sse;
pub mod store;
pub mod types;
