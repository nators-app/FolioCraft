//! PAS 도구 공용 라이브러리 — P-002 시안 만들기 본체 · PDF 읽기 · 표 읽기 (p002 · pas가 같이 씀)
pub mod pdfr;
pub mod preset_io;
pub mod imgcut; // v2.6.24 레이아웃 그림 → 칸
pub mod lite;
pub mod sian_build;
pub mod tabread;
pub mod openmark;
pub mod web;
pub mod mapfs; // v2.6.28 데이터 지도 · 프로젝트 기억
#[path = "pas_cli/cdp.rs"]
pub mod cdp; // v2.6.20 PDF 뽑기를 명령줄 · AI 도구 · 화면이 같이 씀
#[path = "pas_cli/export.rs"]
pub mod export;
pub mod pdfcheck;
#[path = "pas_cli/fonts.rs"]
pub mod fonts; // 이 PC의 글꼴 이름 (명령줄 · AI 도구 · 화면이 같이 씀)
pub mod firstpage; // 문서가 없는 폴더의 첫 화면
pub mod autoinfo; // 자동 저장 파일의 이름과 페이지 수
pub mod recent; // 시작 화면의 최근 문서
pub mod pdfjob;
pub mod interop; // v2.6.26 파워포인트 · 인디자인 · 일러스트레이터와 연결
pub mod uiset; // v2.6.21 화면 설정
pub mod hub; // v2.6.23 AI의 눈과 손 (화면과 AI를 잇는 곳)
pub mod chat; // AI와 대화 (17번)
pub mod upd; // v2.6.13 업데이터
pub mod report; // 문제 알리기 · 업데이트 상태
pub mod aiapps; // AI 연결 (MCP 등록)
pub mod winpath; // 윈도우 사용자 PATH
mod jsonedit; // AI 연결: 남의 설정 파일을 우리 자리만 고치기
mod tomledit;
pub mod natdir; // v2.6.28 내 문서\Nators-app\FolioCraft
pub mod keybox; // v2.6.28 API 키를 잠근 파일로 옮기기
pub mod sysdir; // v2.6.13 프로그램 설정 자리 (05\_System)
pub mod inst; // v2.6.20 한 번만 켜기 · 화면 자리 · 안전한 쓰기
pub mod ext; // 바깥 프로그램 (MCP) 부르기
pub mod aitools; // AI 도구: 화면 · 계산 · 바깥 프로그램
pub use pas_ai::screen; // 화면 도구(screen_*)의 이름과 옮기는 법
pub mod fsname; // 파일 이름 · 쉬운 오류 말 (23번 윈도우 연결)
pub mod package; // 파일 메뉴 「패키지 만들기」
pub mod pdfjoin; // PDF 여러 개를 하나로
pub mod winsys; // 윈도우 창 · 알림 · 바로가기 · 탐색기
pub mod shellreg; // 확장자 연결 · 우클릭 메뉴 (내 계정 레지스트리만)
pub mod shelljob; // 우클릭에서 화면 없이 도는 일
pub mod shellopen; // 탐색기에서 누른 문서를 켜진 화면에 넘김
pub mod tmpclean; // 두고 간 임시 파일 치우기
pub mod winlink; // 설정 창의 「윈도우 연결」
