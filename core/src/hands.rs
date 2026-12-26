//! AI가 화면에서 할 수 있는 일의 표와 허락 규칙. 설치판의 허브(src/hub.rs)와 웹 화면 안의 허브(sian/src/webhub.rs)가 함께 씀.
//! 여기 없는 일은 화면에 보내지도 않음. 규칙을 바꾸면 두 쪽이 같이 바뀜
/// 끔 = 화면을 못 봄 · 보기 = 보고 말함(고칠 것은 제안 파일로) · 손 = 화면을 직접 움직이고 고침 (작가가 화면에서 허락해야만, 30분)
pub const LEVELS: [&str; 3] = ["끔", "보기", "손"];
pub const HAND: usize = 2;
pub fn level_no(s: &str) -> usize { LEVELS.iter().position(|x| *x == s).unwrap_or(0) }
/// (일 이름, 필요한 단계, 화면이나 문서를 움직이는가 — 작가가 만지는 동안 양보하는 일)
pub const JOBS: [(&str, usize, bool); 16] = [
    ("화면.보기", 1, false), ("페이지.읽기", 1, false), ("페이지.찍기", 1, false), ("문제.찾기", 1, false), ("글.찾기", 1, false), ("단추.찾기", 1, false), ("문서.꺼내기", 1, false),
    ("말.하기", 1, false), ("말.지우기", 1, false),
    ("페이지.가기", 2, true), ("칸.고르기", 2, true), ("누르기", 2, true), ("끌기", 2, true), ("입력", 2, true), ("명령.바로", 2, true), ("내것.되돌리기", 2, true),
];
pub fn job(n: &str) -> Option<(usize, bool)> { JOBS.iter().find(|j| j.0 == n).map(|j| (j.1, j.2)) }

/// 손을 허락한 동안 · 「안 함」을 누른 뒤 다시 묻지 않는 동안 · 물어보고 기다리는 동안 (밀리초)
pub const HAND_MS: u64 = 30 * 60 * 1000;
pub const REFUSE_MS: u64 = 5 * 60 * 1000;
pub const ASK_MS: u64 = 25 * 1000;

// ───────── AI에게 돌려주는 말 · 사람에게 보이는 까닭(P_) ─────────
pub const P_STOP: &str = "작가님이 「멈추기」를 눌러 두셨습니다. AI 메뉴의 「AI에게 화면 맡기기」를 열어 「다시 맡기기」를 누르면 이어서 할 수 있습니다.";
pub const P_OFF: &str = "AI가 화면을 보지 못하게 해 두셨습니다. 화면 아래 띠에서 「보기만」으로 바꾸면 이어서 할 수 있습니다.";
pub const STOP: &str = "작가님이 「멈추기」를 눌렀습니다. 작가님이 화면에서 「다시 맡기기」를 누르기 전에는 화면을 다루지 말고, 무엇을 하던 중이었는지만 짧게 알려 주세요.";
pub const OFF: &str = "작가님이 AI가 화면을 보지 못하게 해 두셨습니다.";
pub const NO: &str = "작가님이 화면을 직접 움직이는 것을 허락하지 않으셨습니다. 다시 조르지 말고, 고칠 것은 apply_commands로 제안하세요.";
pub const STOP2: &str = "작가님이 「멈추기」를 눌렀습니다.";
pub const WAIT: &str = "화면을 직접 움직여도 되는지 작가님께 물어봤습니다. 아직 답이 없습니다 — screen_listen으로 「허용 바꿈」을 기다리거나, 고칠 것은 apply_commands로 제안하세요.";
pub const LOST: &str = "화면이 답하지 않습니다 (창이 닫혔거나 멈춰 있음). 한 일이 반영됐는지 「화면.보기」로 먼저 확인하세요.";
