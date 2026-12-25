//! 오른쪽 패널 · 작은 도구줄의 화면 문구 (디자인 영역). 동작 코드와 섞지 않음
pub fn num_lim(lo: Option<f64>, hi: Option<f64>) -> String {
    match (lo, hi) { (Some(l), Some(h)) => format!("{}~{} 사이로 맞췄습니다", l, h), (Some(l), None) => format!("가장 작은 값 {}으로 맞췄습니다", l), (None, Some(h)) => format!("가장 큰 값 {}으로 맞췄습니다", h), _ => String::new() }
}
pub fn fs_one(v: f64) -> String { format!("글자 {}pt", v) }
pub fn fs_many(n: usize, up: bool) -> String { format!("칸 {}개의 글자를 저마다 0.5pt씩 {}", n, if up { "키웠습니다" } else { "줄였습니다" }) }
pub const SUB_LAB_ON: &str = "띠가 보이도록 칸 이름을 켰습니다";
pub const DLG_NONE: &str = "바꾼 것이 없습니다";

// ───── v2.6.21 묶음 이름 (차례는 dock.rs의 ORDER) ─────
pub const S_TXT: &str = "글자";
pub const S_BOX: &str = "바탕 · 테두리";
pub const S_PAD: &str = "여백 · 정렬";
pub const S_POS: &str = "자리 · 크기";
pub const S_TTL: &str = "이름 · 제목 띠";
pub const S_CON: &str = "글 내용";
pub const S_IMG: &str = "그림";
pub const S_CAP: &str = "그림 설명";
pub const S_TBL: &str = "표";
pub const S_SHP: &str = "도형";
pub const S_PRT: &str = "칸 안 조각";
pub const S_DAT: &str = "자료 칸";
pub const S_ALN: &str = "맞추기";
pub const S_Z: &str = "앞뒤 · 잠금";
pub const S_TAG: &str = "이름표 · 견본";
pub const V_LOCK: &str = "잠긴 칸이라 바꾸지 않았습니다 (패널의 앞뒤 · 잠금에서 풀기)";
pub const V_BAD: &str = "숫자로 읽을 수 없습니다. 90, 90/2, +=2 처럼 적어 주세요";
pub const V_REL: &str = "값이 서로 달라 더하거나 뺄 수 없습니다. 넣을 숫자를 그대로 적어 주세요";
pub const V_MIX: &str = "여러 값";
pub const WS: [&str; 2] = ["간단", "자세히"];
pub const WS_TIP: &str = "작업공간 — 패널 모양을 고르고 저장합니다";
pub const WS_SAVE: &str = "지금 모습을 내 것으로 저장";
pub const WS_DEL: &str = "내 것에서 지우기";
pub const WS_RESET: &str = "처음 모습으로";
pub const WS_RESET_DONE: &str = "패널을 처음 모습으로 돌렸습니다";
pub const WS_NAME: &str = "작업공간 이름";
pub fn ws_saved(n: &str) -> String { format!("작업공간 「{}」로 저장했습니다", n) }
pub fn ws_gone(n: &str) -> String { format!("작업공간 「{}」를 지웠습니다", n) }
pub const FLOAT: &str = "패널 떼어 놓기";
pub const DOCK: &str = "패널을 제자리에 붙이기";
pub const GRIP: &str = "끌어서 떼어 놓기 — 두 번 누르면 제자리";
pub const EDGE: &str = "끌어서 패널 너비 바꾸기 — 두 번 누르면 처음 너비";
pub const PIN: &str = "맨 위에 고정";
pub const UNPIN: &str = "고정 풀기";
pub const SEC_RESET: &str = "이 묶음 처음대로";
pub const SEC_RESET_DONE: &str = "이 묶음을 처음 값으로 돌렸습니다";
pub const SEC_MOVE: &str = "끌어서 차례 바꾸기";
pub const SEC_TIP: &str = "누르면 펴고 접음 — Alt를 누른 채 누르면 이것만 폄";
pub const SEC_DOT: &str = "처음과 다른 값이 있음";
pub fn more(n: usize) -> String { format!("덜 쓰는 것 {}개 더 보기", n) }
pub const LESS: &str = "덜 쓰는 것 접기";
pub const FIND: &str = "값 찾기 (Ctrl+K)";
pub const VALIGN: &str = "세로";
pub const VA: [&str; 3] = ["위", "가운데", "아래"];
pub const LINE: &str = "선";
pub const LINES: [&str; 5] = ["기본", "없음", "얇게", "보통", "굵게"];
pub const SIZE: &str = "크기";
// 작은 도구줄
pub const F_GRIP: &str = "끌어서 옮기기 — 두 번 누르면 다시 칸 옆으로";
pub const F_FS: &str = "글자 크기 — 옆으로 끌어서 바꾸기";
pub const F_B: &str = "굵게";
pub const F_PIC: &str = "그림 바꾸기";
pub const F_CROP: &str = "그림 자르기 — 칸 안에서 끌고 휠로 확대";
pub const F_FILL: &str = "칸에 꽉 채우기";
pub const F_FIT: &str = "그림 다 보이기";
pub const F_ZOOM: &str = "그림 확대 — 옆으로 끌어서 바꾸기";
pub const F_TBL: &str = "표 고치기";
pub const F_MORE: &str = "패널에서 모두 보기";
pub const FIND_PH: &str = "바꿀 값을 찾아보세요. 예: 여백 4";
pub const FIND_NONE: &str = "맞는 값이 없습니다. 다른 말로 찾아보세요";
pub const FIND_FOOT: &str = "Enter = 바꾸기 · 숫자가 없으면 그 자리로 이동 · Esc = 닫기";
pub const FIND_PICK: &str = "먼저 칸을 골라 주세요";
pub const C_W: &str = "열마다 너비 (표 안의 세로줄을 끌어도 됩니다)";
pub fn col(i: usize) -> String { format!("{}열", i) }
