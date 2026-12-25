//! 레이어 창의 화면 문구 (동작 코드 lyr.rs와 섞지 않음)
pub const TITLE: &str = "레이어";
pub const SPLIT: &str = "끌어서 위아래 높이 바꾸기 — 두 번 누르면 반반";
pub const FOLD: &str = "레이어 창 펴고 접기 (F7)";
pub fn head(page: usize, n: usize) -> String { format!("{}페이지 · 칸 {}개", page, n) }
pub const NONE: &str = "이 페이지에는 칸이 없습니다";
pub const OP: &str = "투명도";
pub const OP_TIP: &str = "고른 칸의 투명도 — 100 = 그대로, 0 = 안 보임";
pub const OP_ROW: &str = "이 줄의 투명도 (100 = 그대로)";
pub const OP_PICK: &str = "칸을 고르면 투명도를 바꿀 수 있습니다";
pub const MIX: &str = "여러 값";
pub const BLEND: &str = "섞기";
/// (바탕과 섞기 켬, 이름, 설명)
pub const BLENDS: [(bool, &str, &str); 2] = [(false, "보통", "아래 칸을 가림"), (true, "겹쳐 비치기", "아래 칸과 곱해져 비침 (흰 바탕의 도면을 겹칠 때)")];
pub const EYE_ON: &str = "숨기기 (Alt = 이것만 보기)";
pub const EYE_OFF: &str = "보이기";
pub const LOCK_ON: &str = "잠그기";
pub fn lock_tip(lv: &str) -> String { if lv == "자유" { LOCK_ON.into() } else { format!("{} — 누르면 풀림", super::words::lock_row(lv).5) } }
pub const LOCK_PAGE: &str = "이 페이지 전체가 잠겨 있습니다. 「수정 → 잠금」에서 페이지 잠금을 먼저 풀어 주세요";
pub const NAME_TIP: &str = "두 번 누르면 이름 바꾸기 · 끌면 앞뒤 차례 바꾸기 · 오른쪽 클릭 = 세부 설정";
pub const GROUP_TIP: &str = "그룹 펴고 접기";
pub fn group_n(n: usize) -> String { format!("칸 {}개", n) }
pub const LOCKED: &str = "잠긴 칸이라 바꾸지 않았습니다. 레이어 줄의 자물쇠를 눌러 풀어 주세요";
pub const LOCKED_NEAR: &str = "사이에 있는 잠긴 칸 때문에 그 자리에 놓을 수 없습니다. 잠금을 풀고 옮겨 주세요";
pub const G_NAME: &str = "그룹 이름을 바꿨습니다";
pub const G_BAD: &str = "이 페이지의 다른 그룹이 쓰는 이름이거나 빈 이름입니다";
pub const PICK: &str = "먼저 칸을 고르세요";
pub fn hid(n: usize, was: Option<f64>) -> String {
    let t = format!("칸 {}개를 숨겼습니다. PDF · 인쇄에도 나오지 않습니다", n);
    match was { Some(v) => format!("{} (투명도 {}%는 이 창을 닫을 때까지 기억)", t, v), None => t }
}
pub fn shown(n: usize) -> String { format!("칸 {}개를 다시 보이게 했습니다", n) }
pub fn hid_note(here: usize, all: usize) -> String {
    let rest = all.saturating_sub(here);
    let more = if rest > 0 { format!(" · 다른 페이지에도 {}개", rest) } else { String::new() };
    if here > 0 { format!("숨긴 칸 {}개는 PDF · 인쇄에 안 나옴{}", here, more) } else { format!("다른 페이지에 숨긴 칸 {}개 (PDF · 인쇄에 안 나옴)", rest) }
}
pub const HID_TIP: &str = "숨긴 칸도 문서에는 그대로 남아 있어 저장하고 다시 열어도 다시 켤 수 있습니다. 받는 사람에게 문서 파일을 주면 그 안의 내용은 남아 있습니다";
pub const HID_ALL: &str = "모두 보이기";
pub const ONLY_BAR: &str = "고른 칸만 보는 중 — 화면에서만 가림. 저장 · PDF는 그대로";
pub const ONLY_X: &str = "끝내기";
pub const COPIED: &str = "같은 자리에 복제했습니다. 끌어서 옮기세요";
pub const MOVED: &str = "앞뒤 차례를 바꿨습니다";
// 오른쪽 클릭 메뉴
pub const M_NAME: &str = "이름 바꾸기";
pub const M_LOCK: &str = "잠금";
pub const M_Z: &str = "앞뒤";
/// (하는 일, 짧은 이름, 설명)
pub const ZS: [(&str, &str, &str); 4] = [("front", "맨 앞", "맨 앞으로 (Ctrl+Shift+])"), ("up", "앞", "앞으로 (Ctrl+])"), ("down", "뒤", "뒤로 (Ctrl+[)"), ("back", "맨 뒤", "맨 뒤로 (Ctrl+Shift+[)")];
pub fn picked(n: usize) -> String { format!("고른 칸 {}개", n) }
// 아래 단추
pub const B_GROUP: &str = "그룹으로 묶기 (Ctrl+G)";
pub const B_UNGROUP: &str = "그룹 풀기 (Ctrl+Alt+G)";
pub const B_DUP: &str = "복제";
pub const B_DEL: &str = "지우기 (Delete)";
pub const HID_GO: &str = "그 칸으로 가기";
pub const B_ALL: &str = "이 페이지에서 숨긴 칸을 모두 보이게";
