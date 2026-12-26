//! PAS 포트폴리오 공용 코어 (v2.6.4)
//!
//! - `doc`   : PAS 문서(`*.pas.json`) — 배치표 · 저장 파일 · PAS 문서를 읽어 한 모양으로 맞춤, 저장, 추가 그림을 `그림/` 파일로
//! - `cmd`   : 명령(모든 변경의 한 단위) — 잠금 검사 → 적용 → 기록 → 되돌리기 명령 돌려줌
//! - `check` : 검사기 — 판밖 · 겹침 · 빈칸 · 작은글자 · 넘칠 수 있음
//! - `bake`  : PAS 문서 → P-002가 읽는 배치표(편집을 배치표에 굳힘)
//!
//! 바깥 의존: serde_json 뿐. 시계 · 파일을 쓰지 않으므로 WASM(화면)에서도 그대로 빌드된다.
//! 쪽 번호는 모두 0부터(칸 이름 「쪽_칸」의 앞 숫자와 같음). 사람에게 보일 때는 +1.
#![recursion_limit = "512"]
pub mod pal;
pub mod b64;
pub mod bake;
pub mod check;
pub mod cmd;
pub mod doc;
pub mod layout;
pub mod preset;
pub mod util;
pub mod xl;
pub mod stamp;
pub mod lead;
pub mod pages;
pub mod pgcmd; // v2.6.21 「쪽.차례」
pub mod range; // v2.6.20 내보낼 범위
pub mod dark;
pub mod hands; // AI가 화면에서 할 수 있는 일의 표
pub mod find;
pub mod rules;
pub mod mend; pub mod docname;
pub mod outlay;
pub mod paper; // v2.6.25 편집용지
pub mod follow; // v2.6.21 칸 크기를 따라가는 표 · 글
pub mod shapefit; pub mod comp; // v2.6.29 등록한 칸과 붙인 칸의 이어짐
pub mod shapes; // v2.6.27 도형 거르기 · 화살촉 · 해치 · 그라데이션
pub mod unbake;
pub mod menutab; // v2.6.21 메뉴표
pub mod dmap; // v2.6.28 데이터 지도
pub mod memo; pub mod memops; // v2.6.28 프로젝트 기억
pub mod toc; // v2.6.27 목차 번호
pub mod trace;
pub mod pic; // v2.6.30 도형을 6,000자씩 읽기
pub mod turns; // v2.6.29 고친 과정 읽기
pub mod refer; // v2.6.29 도장 메모가 가리키는 곳
pub mod tfit; // v2.6.27 글자 스타일을 서식 든 글에
pub mod imgrid; // v2.6.24 레이아웃 그림 → 칸
pub mod imgfill;

pub use doc::PasDoc;

/// 코어 판
pub const CORE_VERSION: &str = concat!("pas_core v", env!("CARGO_PKG_VERSION"));
