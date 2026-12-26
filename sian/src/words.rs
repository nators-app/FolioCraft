//! 화면 문구 표 (v2.6.8) — 작가님 결정 2026-12-15 13:00: 「화면에 어떻게 표기할지는 일단 구현하되 위치나 구성 방식은
//! 바뀔 수 있게 디자인 영역과 코드를 구분」. 새 기능의 화면 이름 · 설명 · 알림 글 · 고름 목록은 여기 한 곳에만 둡니다.
//! 동작 코드는 안쪽 값(자유 · 꾸밈만 · 글만 · 잠김, 막대 · 띠 …)만 쓰고, 보이는 말은 이 표에서 찾습니다.
//! 문구나 차례를 바꾸려면 이 파일만 고치면 됩니다 (동작은 그대로).

/// 잠금 단계: (안쪽 값, 단추 글, 설명, 잠근 뒤 알림, 칸 위 표시, 표시 설명)
pub const LOCKS: [(&str, &str, &str, &str, &str, &str); 4] = [
    ("자유", "자유", "무엇이든 고칠 수 있음", "잠금을 풀었습니다", "", ""),
    ("꾸밈만", "꾸밈만", "사람이 정한 자리 · 크기 · 글은 그대로 두고 꾸밈(색 · 글자 크기 · 띠 · 조각 설정)만 고칠 수 있음 — AI에게 다듬기를 맡길 때", "꾸밈만 고칠 수 있게 잠갔습니다 — 자리 · 크기 · 글은 그대로 지킵니다", "꾸밈", "꾸밈만 고칠 수 있는 칸 (자리 · 크기 · 글 고정)"),
    ("글만", "글만", "글 · 표 칸 글만 고칠 수 있음 (옮기기 · 크기 · 꾸밈은 막음)", "글만 고칠 수 있게 잠갔습니다", "글", "글만 고칠 수 있는 칸"),
    ("잠김", "잠김", "아무것도 못 고침", "잠갔습니다 — 옮기기 · 고치기를 막습니다", "잠김", "잠긴 칸 — 고른 칸 → 잠금에서 풀기"),
];
pub fn lock_row(lv: &str) -> (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str) {
    LOCKS.iter().copied().find(|r| r.0 == lv).unwrap_or(LOCKS[0])
}
/// 잠긴 칸을 옮기려 할 때 알림
pub fn lock_move_toast(lv: &str) -> &'static str {
    match lv { "잠김" => "잠긴 칸이라 옮길 수 없습니다 — 고른 칸 → 잠금에서 풀기", "꾸밈만" => "꾸밈만 고칠 수 있는 칸입니다 — 자리 · 크기 · 글은 그대로 (고른 칸 → 잠금에서 풀기)", _ => "글만 고칠 수 있는 칸입니다 — 두 번 눌러 글을 고치세요" }
}

/// 부제 띠 패널
pub const SUB_TITLE: &str = "부제 띠";
pub const SUB_NOTE: &str = "칸 위 이름표를 부제처럼 — 보기 · 인쇄에도 그대로 나옵니다. 이름 글은 위 「이름」 칸에서.";
pub const SUB_ON: &str = "부제 띠 쓰기";
/// 모양: (안쪽 값, 보이는 글)
pub const SUB_SHAPES: [(&str, &str); 5] = [("막대", "막대"), ("띠", "색 띠"), ("밑줄", "밑줄"), ("윗줄", "윗줄"), ("글자만", "글자만")];
pub const SUB_PT: &str = "글자";
pub const SUB_H: &str = "띠 높이";
pub const SUB_BG: &str = "띠 · 선 색";
pub const SUB_FG: &str = "글씨 색";

/// 머리 넣기 · 머리줄 선
pub const HEAD_ADD_BTN: &str = "이 페이지에 머리 넣기";
pub const HEAD_ADD_TIP: &str = "머리 칸이 없는 페이지(표지 등)에 머리 자리를 만들고 머리 틀을 고를 수 있게 합니다";
pub const HEAD_DEL_BTN: &str = "넣은 머리 빼기";
pub const HEAD_ADD_TOAST: &str = "이 페이지에 머리를 넣었습니다 — 머리를 눌러 글 · 틀 · 선을 고르세요";
pub const HEAD_DEL_TOAST: &str = "넣은 머리를 뺐습니다";
pub const LINE_TITLE: &str = "머리줄 선";
/// 선 자리: (안쪽 값, 보이는 글)
pub const LINE_POS: [(&str, &str); 5] = [("", "페이지 규칙대로"), ("아래", "아래"), ("위", "위"), ("위아래", "위아래"), ("없음", "없음")];
pub const LINE_W: &str = "굵기";
pub const LINE_C: &str = "선 색";

/// 칸 안 크기 (복합 칸 줄 · 열) — 칸 안 나누기 편집기
pub const TRK_TITLE: &str = "칸 안 크기";
pub const TRK_ROWS: &str = "줄 (위부터)";
pub const TRK_COLS: &str = "열 (왼쪽부터)";
pub const TRK_CUT_TIP: &str = "끌어서 경계 옮기기";
/// 크기 방식: (안쪽 값, 보이는 글)
pub const TRK_MODES: [(&str, &str); 3] = [("비율", "비율 %"), ("mm", "mm 고정"), ("채움", "남은 자리")];
pub const TRK_AUTO: &str = "자동";
pub const TRK_NOW: &str = "지금";
pub const TRK_NOTE_ON: &str = "칸 크기가 바뀌어도 mm 고정 줄은 그대로, 남은 자리만 늘고 줆";
pub const TRK_NOTE_OFF: &str = "지금은 처음 비율 그대로 (칸이 커지면 모두 함께 커짐)";
/// 단추: (id, 글, 설명, 누른 뒤 알림)
pub const TRK_BTNS: [(&str, &str, &str, &str); 3] = [
    ("bT100", "100 비율로", "모든 줄 · 열을 칸 전체 100에 대한 비율로", "줄 · 열을 칸 전체 100에 대한 비율로 맞췄습니다"),
    ("bTfix", "위아래 고정 · 그림은 남은 자리", "그림 · 도면이 없는 줄은 지금 높이로 고정, 그림 줄은 남은 자리를 채움", "그림 없는 줄은 고정, 그림 줄은 남은 자리를 채웁니다"),
    ("bTclr", "처음 비율", "줄 · 열 크기 설정을 지우고 처음 비율로", "줄 · 열 크기 설정을 지웠습니다 (처음 비율)"),
];

/// v2.6.9 칸 이름표 (명령 · AI가 칸을 부르는 이름, 보이는 이름과 따로)
pub const TAG_TITLE: &str = "이름표";
pub const TAG_TIP: &str = "명령 · AI가 이 칸을 부르는 이름 (보이는 이름과 따로, 문서 안에서 하나뿐)";
pub const TAG_SAME: &str = "이 이름표는 다른 칸이 씁니다 — 다른 이름으로";
pub const TAG_BAD: &str = "이름표로 쓸 수 없는 글입니다 (비었거나 「3_2」 같은 칸 이름 꼴)";
pub const TAG_OK: &str = "이름표를 바꿨습니다";

/// v2.6.9 밀리미터 자리
pub const MM_TITLE: &str = "자리 · 크기 (mm)";
pub const MM_NOTE_GRID: &str = "격자에 들어 있음. 숫자를 바꾸면 격자에서 빠지고 그 mm 그대로 고정";
pub const MM_NOTE_FIX: &str = "끌면 0.5mm씩, 옆 칸 끝선 가까이에서는 선에 붙음 (끄는 동안 Alt = 안 붙음)";
/// 칸: (안쪽 값, 보이는 글)
pub const MM_FIELDS: [(&str, &str); 4] = [("x", "왼쪽"), ("y", "위"), ("w", "너비"), ("h", "높이")];
pub const MM_SNAP: &str = "격자에 넣기";
pub const MM_SNAP_TIP: &str = "가장 가까운 격자 칸에 맞춥니다. 끌면 격자 단위로 움직입니다";
pub const MM_FREE: &str = "격자에 안 넣기";
pub const MM_FREE_TIP: &str = "지금 보이는 자리 그대로 격자에서 뺍니다. 끌면 0.5mm씩 자유롭게 움직입니다";
/// on = 격자에 넣음, n = 바꾼 칸 수, lk = 잠겨서 그대로 둔 칸 수
pub fn mm_toast(on: bool, n: usize, lk: usize) -> String {
    let a = if n > 1 { format!("칸 {}개를", n) } else { "칸을".into() };
    let b = if on { "격자에 넣었습니다" } else { "격자에서 뺐습니다 (자리는 그대로)" };
    if lk > 0 { format!("{} {} · 잠긴 칸 {}개는 그대로 둠", a, b, lk) } else { format!("{} {}", a, b) }
}
pub const MM_SET_TOAST: &str = "칸을 mm 자리에 고정했습니다";

/// v2.6.9 칸 스타일 (작가님 2026-12-15 19:43: 고치면 쓰는 칸이 모두 함께 · 「새 스타일」은 값만 옮겨 적음)
pub const KS_TITLE: &str = "칸 스타일";
pub const KS_NONE: &str = "(없음 — 이 칸만)";
pub const KS_NEW: &str = "새 스타일";
pub const KS_NEW_TIP: &str = "지금 칸의 꾸밈 값을 옮겨 적어 새 스타일을 만들고 이 칸에 붙임";
pub const KS_PUSH: &str = "스타일 고치기";
pub const KS_PUSH_TIP: &str = "이 칸의 지금 꾸밈을 스타일에 적음 — 이 스타일을 쓰는 칸이 모두 함께 바뀜";
pub const KS_RESET: &str = "스타일대로";
pub const KS_RESET_TIP: &str = "이 칸에서 따로 바꾼 꾸밈을 지우고 스타일 그대로";
pub const KS_DEL: &str = "스타일 지움";
pub const KS_DEL_TIP: &str = "스타일을 지움 — 쓰던 칸은 지금 모양 그대로 남음";
pub fn ks_users(n: usize, own: usize) -> String { if own == 0 { format!("이 스타일을 쓰는 칸 {}개", n) } else { format!("이 스타일을 쓰는 칸 {}개 · 이 칸만 다른 꾸밈 {}개", n, own) } }
pub fn ks_new_toast(name: &str) -> String { format!("새 칸 스타일 「{}」 — 이 칸 값을 옮겨 적었습니다", name) }
pub fn ks_push_toast(name: &str, n: usize, locked: usize) -> String { if locked == 0 { format!("「{}」 스타일을 고쳤습니다 — 쓰는 칸 {}개가 함께 바뀜", name, n) } else { format!("「{}」 스타일을 고쳤습니다 — 쓰는 칸 {}개가 함께 바뀜 (잠긴 칸 {}개 포함)", name, n, locked) } }
pub const KS_SET_TOAST: &str = "칸 스타일을 붙였습니다";
pub const KS_OFF_TOAST: &str = "칸 스타일을 뗐습니다 (모양은 그대로)";
pub const KS_RESET_TOAST: &str = "스타일 그대로 되돌렸습니다";
pub const KS_DEL_TOAST: &str = "칸 스타일을 지웠습니다 (쓰던 칸은 모양 그대로)";

/// v2.6.10 단추 그림표 · 설명 (작가님 2026-12-20: 「아이콘화 할수 있는건 아이콘화 하고 마우스를 위에 두면 이게 무슨 기능이다 알려주게」)
/// (찾는 열쇠, 그림표 이름, 보임, 설명) — 열쇠: `#id` = 단추 id · `@act` = data-act · `=글` = 단추 글 그대로
/// 보임: "i" = 그림표만 (글은 설명으로) · "l" = 그림표 + 글 · "" = 그림표 없이 설명만
/// 설명이 빈 칸이면 원래 붙어 있던 설명을 그대로 둡니다. 그림표 모양은 look.rs 의 그림표 표에 있습니다.
pub const BTN_LOOK: &[(&str, &str, &str, &str)] = &[
    // 위 도구줄 — 파일
    ("#bLoad", "open", "i", "열기 — PAS 문서 · 예전 저장 파일 · HTML · 자동 저장 (10칸)"),
    ("#bSave", "save", "i", "저장 (Ctrl+S) — 누르면 이름 · 폴더 · 배치표 내보내기"),
    ("#bOut", "export", "i", "내보내기 — PDF · PNG · JPG 등, 나올 모습을 미리 보고 형식 · 페이지 · 용지를 고름"),
    ("#bPrint", "print", "i", "인쇄 · PDF (Ctrl+P) — 나올 용지를 미리 보고 PDF로 저장하거나 종이로 인쇄"),
    // 위 도구줄 — 되돌리기
    ("#bUndo", "undo", "i", "되돌리기 (Ctrl+Z)"),
    ("#bRedo", "redo", "i", "다시 하기 (Ctrl+Y)"),
    // 위 도구줄 — 일하는 방식
    ("#mView", "eye", "l", "보기 — 고치지 않고 넘겨 보기"),
    ("#mImg", "image", "l", "그림 손보기 — 그림을 끌어 보이는 범위 옮기기 · 휠로 확대 · 그림 서랍"),
    ("#mBlk", "layout", "l", "칸 손보기 — 칸 옮기기 · 크기 · 견본 · 레이아웃 · 칸 꾸미기"),
    // 위 도구줄 — 보는 법
    ("#b2", "pages2", "i", "두 쪽씩 나란히 보기"),
    ("#bl", "tag", "i", "칸 이름표 보이기 · 숨기기 (출력도 이대로)"),
    ("#bs", "dashed", "i", "빈칸 표시(자료 있음 · 준비 필요) 보이기 · 숨기기"),
    ("#zOut", "zoomout", "i", "작게 보기"),
    ("#zIn", "zoomin", "i", "크게 보기"),
    // 위 도구줄 — 살피기
    ("#bChk", "check", "i", "검사 — 글 넘침 · 페이지 밖 · 겹침 · 작은 글자 · 빈 칸을 찾아 목록으로 (한 번 더 누르면 닫힘)"),
    ("#bStamp", "stamp", "i", "검수 도장 — 쪽에 도장을 찍고 메모를 달아 AI에게 「여기를 봐 줘」 (출력에는 안 나옴 · Esc = 끝)"),
    ("#bFind", "find", "i", "찾아 바꾸기 — 모든 페이지의 글 · 머리 · 도형 글 · 표에서 (Ctrl+H)"),
    ("#bPages", "pages", "i", "페이지 차례 — 새 페이지 · 복제 · 빼기 · 순서 · 이름과 묶음 바꾸기"),
    ("#bLead", "leadg", "i", "꺾쇠 주기 — 가리킬 곳을 누르고 글 자리를 누르면 ㄱ · ㄴ 꺾쇠로 이어진 주기가 생김 (Esc = 그만)"),
    ("#bProp", "inbox", "i", "AI 제안 — 문서 폴더 「제안」에 놓인 고칠 거리를 보고 받거나 버리기"),
    ("#bHelp", "help", "i", ""),
    // 떠 있는 도구줄 · 오른쪽 클릭 메뉴 (data-act)
    ("@fs-", "textdown", "i", "글자 작게"),
    ("@fs+", "textup", "i", "글자 크게"),
    ("@font", "type", "i", ""),
    ("@para", "pilcrow", "i", ""),
    ("@front", "tofront", "i", ""),
    ("@back", "toback", "i", ""),
    ("@up", "up1", "i", ""),
    ("@down", "down1", "i", ""),
    ("@copy", "copy", "i", ""),
    ("@cut", "cut", "i", ""),
    ("@paste", "paste", "i", ""),
    ("@del", "trash", "i", ""),
    ("@rotl", "rotl", "i", ""),
    ("@rotr", "rotr", "i", ""),
    ("@rot180", "rot180", "i", ""),
    ("@group", "group", "i", ""),
    ("@ungroup", "ungroup", "i", ""),
    ("@reg", "plusbox", "i", ""),
    ("#zFit", "fitpg", "i", "한 페이지 맞춤 (Ctrl+0) — 지금 페이지가 화면에 다 보이게"),
    ("@prop", "sliders", "i", "칸 속성 — 오른쪽 「고른 칸」 열기"),
    ("@same", "copyall", "i", ""),
    ("@tsman", "type", "i", ""),
    // 오른쪽 서랍 탭
    ("=그림", "image", "l", ""),
    ("=칸 넣기", "plusbox", "l", ""),
    ("=고른 칸", "pointer", "l", ""),
    ("=페이지", "frame", "l", ""),
    // 통합정보 · 패널의 작은 단추
    ("=↑", "up", "i", "위로"),
    ("=↓", "down", "i", "아래로"),
    ("=빼기", "eyeoff", "i", "이 묶음 빼기 — 전체 출력 · 페이지 번호에서 빠짐 (뺀 묶음 탭에서 다시 넣기)"),
    ("=삭제", "trash", "i", "지우기 (한 번 묻고, 되돌리기로 살릴 수 있음)"),
    ("=숨기기", "eyeoff", "i", "이 항목 숨기기"),
    ("=묶음 추가", "plus", "l", "페이지 배분 표에 묶음 한 줄 더하기"),
    ("=항목 추가", "plus", "l", "인적사항에 항목 한 줄 더하기"),
    ("=내 그림 추가", "plus", "l", "내 그림 넣기 — 탐색기에서 칸 · 페이지 · 서랍에 바로 끌어 놓아도 되고, 복사한 그림은 Ctrl+V"),
    ("=페이지 배분 · 인적사항 설정 내보내기", "export", "l", ""),
    ("=페이지 설정 처음대로", "reset", "l", ""),
    ("=왼쪽", "alignl", "i", "왼쪽"),
    ("=가운데", "alignc", "i", "가운데"),
    ("=오른쪽", "alignr", "i", "오른쪽"),
    ("=양쪽", "alignj", "i", "양쪽"),
    ("=자유", "unlock", "l", ""),
    ("=꾸밈만", "brush", "l", ""),
    ("=글만", "type", "l", ""),
    ("=잠김", "lock", "l", ""),
    ("=새 스타일", "plus", "l", ""),
    ("=칸 견본 만들기 (그려서)", "plus", "l", ""),
    ("=스타일 더하기", "plus", "l", ""),
    ("=이 페이지에 머리 넣기", "plus", "l", ""),
    ("=저장", "save", "l", ""),
    ("=폴더 바꾸기", "open", "l", ""),
    ("=저장 (.folc)", "save", "l", ""),
    ("=출력", "export", "l", ""),
];
/// 「?」 단추: 지금 보는 방식의 쓰는 법이 뜸. 보기 방식일 때 글
pub const HELP_VIEW: &str = "<b>보기</b> — 페이지를 넘겨 봅니다. 고치려면 위의 <b>그림</b>이나 <b>칸</b>을 누르세요. 단추 위에 마우스를 올리면 하는 일이 뜹니다.";
/// 이름 자리 (위 왼쪽)
pub const BRAND: &str = "PAS";
pub const BRAND_TIP: &str = "Portfolio Agent Service — 포트폴리오 배치 시안 편집";

// ───────────────────────── v2.6.14 꺾쇠 주기 · 도형 고치기 ─────────────────────────
pub const QUOTA_FULL: &str = "브라우저 자동 보관 자리가 꽉 찼습니다 — Ctrl+S로 문서를 저장해 두세요 (화면의 내용은 그대로입니다)";
pub const LEAD_NAME: &str = "꺾쇠 주기";
pub const LEAD_1: &str = "가리킬 곳을 누르세요 (Esc = 그만)";
pub const LEAD_2: &str = "이제 글을 놓을 자리를 누르세요";
pub const LEAD_SAME: &str = "같은 페이지 안에서 글 자리를 눌러 주세요";
pub const LEAD_STOP: &str = "꺾쇠 주기를 그만뒀습니다";
pub const LEAD_DONE: &str = "주기 글을 쓰세요 — 글 칸을 끌면 선이 따라오고, 끝 점을 끌면 가리키는 곳이 바뀝니다";
pub const LEAD_TITLE: &str = "꺾쇠 주기";
pub const LEAD_NOTE: &str = "끝 점을 끌어 가리키는 곳 바꾸기";
/// (안쪽 값, 그림표, 설명)
pub const LEAD_FORMS: &[(&str, &str, &str)] = &[("자동", "leada", "자동 — 자리에 맞춰 꺾음"), ("가로", "leadg", "ㄱ 꺾쇠 — 옆으로 나와 꺾임"), ("세로", "leadn", "ㄴ 꺾쇠 — 위아래로 나와 꺾임"), ("사선", "leads", "비스듬히"), ("곧게", "leadl", "꺾지 않고 곧게")];
pub const LEAD_HEADS: &[(&str, &str, &str)] = &[("점", "hdot", "끝: 점"), ("화살", "harrow", "끝: 화살표"), ("동그라미", "hring", "끝: 빈 동그라미"), ("없음", "hnone", "끝 모양 없음")];
pub const LEAD_COL: &str = "선 색";
pub const LEAD_W: &str = "굵기";
pub const LEAD_UNDER: &str = "글 밑줄";
pub const LEAD_DASH: &str = "점선";
pub const LEAD_MORE: &str = "가리키는 곳 더하기";
pub const LEAD_MORE_TIP: &str = "같은 주기로 여러 곳을 가리킴 — 새로 생긴 끝 점을 끌어 놓으세요";
pub const LEAD_LESS: &str = "하나 빼기";

pub const SHP_TITLE: &str = "도형";
pub const SHP_NOTE: &str = "안의 글은 두 번 눌러 바로 고침";
pub const SHP_EDIT: &str = "도형 고치기";
pub const SHP_END: &str = "고치기 끝내기";
pub const SHP_EDIT_TIP: &str = "안의 선 · 면 · 글을 하나씩 골라 옮기고 색 · 굵기를 바꾸고, 새 영역 · 글 · 치수를 그려 넣음";
pub const SHP_ON_TOAST: &str = "고칠 선 · 면 · 글을 누르세요 (Esc = 끝)";
pub const SHP_OVER: &str = "그림 위에 표시하기";
pub const SHP_OVER_TIP: &str = "그림은 그대로 두고 그 위에 영역 · 화살표 · 치수 · 번호 · 글을 그려 넣음";
pub const SHP_EMPTY: &str = "빈 글로 둘 수 없습니다 — 없애려면 「도형 고치기」에서 글을 골라 지우세요";
/// (안쪽 값, 그림표, 이름, 하는 법)
pub const SHP_TOOLS: &[(&str, &str, &str, &str)] = &[
    ("영역", "poly", "영역", "꼭짓점을 차례로 누르고 Enter (또는 첫 점을 다시 누름) · Shift = 곧게 · Backspace = 한 점 취소"),
    ("네모", "rect", "네모", "마주 보는 두 모서리를 누르세요"),
    ("선", "line", "선", "두 끝을 누르세요 · Shift = 곧게"),
    ("화살표", "arrow", "화살표", "시작과 끝을 누르세요 · Shift = 곧게"),
    ("치수", "dim", "치수", "재는 두 끝을 누르고 숫자를 쓰세요 · Shift = 곧게"),
    ("다각형", "poly", "다각형", "가운데를 누르고, 꼭짓점 하나를 누르세요"),
    ("별", "poly", "별", "가운데를 누르고, 뾰족한 끝 하나를 누르세요"),
    ("호", "ellipse", "호", "가운데 → 시작 → 끝 차례로 누르세요 (시계 방향)"),
    ("글", "type", "글", "글을 놓을 자리를 누르세요"),
    ("번호", "numc", "번호", "번호를 놓을 자리를 누르세요 (1, 2, 3 차례로)"),
];
/// (안쪽 값, 그림표, 이름, 설명)
pub const SHP_OPS: &[(&str, &str, &str, &str)] = &[
    ("same", "poly", "같은 모양으로 영역 그리기", "고른 면의 색 · 선 · 투명도를 이어받아 새 영역을 그림"),
    ("dup", "copy", "복제", "조금 옆에 하나 더"),
    ("front", "tofront", "맨 앞", "도형 안에서 맨 앞으로"),
    ("back", "toback", "맨 뒤", "도형 안에서 맨 뒤로"),
    ("rm", "trash", "지우기", "고른 것을 지움 (Delete)"),
];
pub const SHP_SEL: &str = "고른 것";
pub const SHP_TXT: &str = "글";
pub const SHP_FILL: &str = "면";
pub const SHP_LINE: &str = "선";
pub const SHP_W: &str = "굵기";
/// 용지 밖으로 나간 칸의 작은 표시
pub const LAY_OUT: &str = "밖";
pub const LAY_OUT_TIP: &str = "용지 밖으로 나간 칸입니다. 인쇄와 내보내기에서는 용지 끝에서 잘립니다";
pub const LAY_TITLE: &str = "이 페이지의 칸 목록 (위에 있는 칸부터)";
pub const LAY_NONAME: &str = "(이름 없음)";
pub const VW_Z: &str = "확대"; pub const VW_X: &str = "가로"; pub const VW_Y: &str = "세로";
pub const VW_TIP: &str = "그림이 칸에서 놓이는 자리. 0 = 왼쪽(위) 끝, 50 = 가운데, 100 = 오른쪽(아래) 끝";
pub const VW_ORIG: &str = "처음 그림으로";
pub const VW_ORIG_TIP: &str = "문서를 열었을 때 들어 있던 그림으로 되돌림";
pub const VW_ORIG_DONE: &str = "처음 그림으로 되돌렸습니다 (Ctrl+Z로 취소)";
pub const SHP_DASH: &str = "선 모양";
pub const SHP_DASHES: &[(&str, &str)] = &[("", "실선"), ("1 .7", "점선"), ("2.4 1.2", "긴 점선"), (".3 .8", "가는 점"), ("2.4 .7 .5 .7", "일점쇄선")];
pub const SHP_OP: &str = "진하기";
pub const SHP_SIZE: &str = "크기";
pub const SHP_NONE: &str = "없앰";
pub const SHP_IS_NONE: &str = "없음";
pub const SHP_NONE_TIP: &str = "색을 비움";
pub const SHP_PICK_NOTE: &str = "도형 안의 선 · 면 · 글을 누르면 여기서 고칩니다. 끌면 옮겨지고, 화살표 키로 조금씩 옮깁니다.";
pub const SHP_LOOK_ON: &str = "고른 면의 모양을 이어받아 그리는 중";
pub const SHP_LOOK_OFF: &str = "기본 모양으로";
pub const SHP_TEXTS: &str = "안의 글 모두";
pub const SHP_NEW_TEXT: &str = "글";
pub const SHP_NEW_DIM: &str = "0,000";
pub fn shape_name(tag: &str) -> &'static str { match tag { "text" | "tspan" => "글", "polygon" => "영역", "rect" => "네모", "circle" | "ellipse" => "동그라미", "image" => "그림", "line" | "polyline" => "선", _ => "선 · 면" } }

// v2.6.14 페이지 차례 · 문서 바꿔 열기
pub const PG_TITLE: &str = "페이지 차례";
pub const PG_NOTE: &str = "줄을 끌어 순서를 바꿉니다. 「적용」을 누르면 바로 바뀝니다. 되돌리기(Ctrl+Z)로 돌아가며, 저장하기를 해야 문서에 남습니다.";
pub const PG_BTN: &str = "페이지";
pub const PG_APPLY: &str = "적용";
pub const PG_BACK: &str = "앞 문서로 되돌아가기";
pub const PG_NEW: &str = "새로";
pub const PG_DUP: &str = "복제";
pub const PG_NEWNAME: &str = "새 페이지";
pub const PG_GRIP: &str = "끌어서 페이지 차례 바꾸기 (같은 묶음 안)";
pub const PG_LIST_TIP: &str = "모든 페이지를 한 목록에서 옮기기 · 묶음 바꾸기";
pub const PG_FIRST: &str = "이 묶음의 첫 페이지입니다 — 다른 묶음으로 옮기려면 「페이지 차례」에서";
pub const PG_LAST: &str = "이 묶음의 마지막 페이지입니다 — 다른 묶음으로 옮기려면 「페이지 차례」에서";
pub const PG_SAME: &str = "끌어 옮기기는 같은 묶음 안에서 됩니다 — 다른 묶음으로는 「페이지 차례」에서";
pub const PG_DEL_T: &str = "이 페이지를 뺄까요?";
pub const PG_DEL_B: &str = "페이지와 그 안의 칸을 뺍니다. 되돌리기(Ctrl+Z)로 다시 살릴 수 있습니다.";
pub const PG_DEL_OK: &str = "페이지 빼기";
pub const PG_UNDO_T: &str = "페이지 차례를 바꾸기 전 문서로 돌아갈까요?";
pub const PG_UNDO_B: &str = "아래 문서를 다시 엽니다. 지금 문서에서 그 뒤에 고치고 저장하지 않은 것은 남지 않습니다.";
/// (일, 그림표, 설명) — 페이지 위 줄 · 목록의 줄마다
pub const PG_OPS: &[(&str, &str, &str)] = &[
    ("up", "up", "한 칸 앞으로"), ("down", "down", "한 칸 뒤로"), ("dup", "copy", "이 페이지 복제"), ("new", "plus", "다음에 새 페이지"), ("del", "trash", "이 페이지 빼기"),
];
pub const PG_OLD: &str = "이 제안을 만든 뒤 페이지 차례나 이름이 바뀌어 받을 수 없습니다. 문서를 저장하고 AI에게 다시 부탁해 주세요";
pub const PG_PROP: &str = "페이지 차례 — 받으면 화면에서 바로 바뀝니다 (저장하기를 해야 문서에 남음)";
pub const PG_BUSY: &str = "문서를 저장하고 화면을 다시 만드는 중입니다…";
pub const PG_ONE: &str = "페이지는 한 장 이상 있어야 합니다";
pub const PG_NOSAVE: &str = "문서를 저장하지 못해 멈췄습니다";
pub const PG_NOSRV: &str = "AI가 낸 페이지 차례 제안은 PAS 프로그램으로 연 화면에서 받을 수 있습니다";
pub const PG_TIED: &str = "다른 페이지의 칸이 이 페이지의 칸 모양을 이어받아 쓰고 있어 바꾸지 못했습니다. 이어받은 칸을 먼저 지우고 다시 해 주세요";
pub const HTML_BTN: &str = "HTML 문서 들여오기…";
pub const HTML_MISS: &str = "HTML에서 옮기지 못한 것이 있습니다. 이 자리는 그림으로 넣어 주세요.";
pub const HTML_FAIL: &str = "HTML을 들여오지 못했습니다";
/// 시안틀.html 의 put()이 내는 말의 앞부분
pub const WRITE_FAIL: &str = "쓰기 실패";
pub const WEB_ASK: &str = "웹 모드로 열까요?";
pub const WEB_WHY: &str = "이 HTML은 PAS 칸으로 바꾸지 못했습니다. 페이지로 나뉘지 않은 웹 페이지일 수 있습니다.\n웹 모드는 HTML을 바꾸지 않고 원본 모양 그대로 엽니다.";
pub const WEB_OK: &str = "웹 모드로 열기";
pub const WEB_FAIL: &str = "웹 모드로 열지 못했습니다";
pub const HTML_BUSY: &str = "HTML을 PAS 칸으로 바꾸는 중입니다…";


// v2.6.14 그림 목록
pub const PC_TITLE: &str = "그림 목록";
pub const PC_TIP: &str = "페이지마다 들어간 그림의 크기와 선명도를 보고 바꿔 넣기";
pub const PC_NONE: &str = "그림 없음";
pub const PC_BLUR: &str = "흐림";
pub const PC_BROKEN: &str = "파일을 읽지 못함";
pub const PC_LOW: &str = "인쇄하면 흐릴 수 있음";
pub const PC_SWAP: &str = "바꾸기…";
pub const PC_PUT: &str = "넣기…";
pub const PC_ALL: &str = "같은 그림";
pub const PC_ALL2: &str = "곳 모두";
pub const PC_ONLY: &str = "살필 것만";
pub const PC_MANY: &str = "이름이 같은 파일로 한꺼번에…";
pub const PC_MANY_TIP: &str = "여러 그림 파일을 고르면 이름이 같은 칸의 그림을 바꿔 넣음 (보이는 범위는 그대로)";
pub const PC_NOMATCH: &str = "이름이 같은 그림이 문서에 없습니다";
pub const PC_OK: &str = "살필 그림이 없습니다";
pub const PC_CHANGE: &str = "그림 바꾸기…";

// v2.6.14 글 칸 늘림 · 모양 복사
pub const FIT_LIKE: &str = "옆 칸과 같은 모양을 입혔습니다 (Ctrl+Z로 되돌리기)";
pub const LOOK_COPIED: &str = "모양을 복사했습니다. 다른 칸을 골라 Ctrl+Alt+V";
pub const LOOK_PICK: &str = "먼저 칸을 한 번 눌러 고르세요";
pub const LOOK_NONE: &str = "복사한 모양이 없습니다. 칸을 고르고 Ctrl+Alt+C";
pub const LOOK_DONE: &str = "모양을 입혔습니다";

// v2.6.14 찾아 바꾸기
pub const FD_TITLE: &str = "찾아 바꾸기";
pub const FD_A: &str = "찾을 글";
pub const FD_B: &str = "바꿀 글";
pub const FD_ALL: &str = "모두 바꾸기";
pub const FD_ONE: &str = "여기만 바꾸기";
pub const FD_NONE: &str = "찾는 글이 없습니다";
pub const FD_HEAD: &str = "페이지 머리";
pub const FD_LOCK: &str = "잠겨 있어 바꾸지 않음";

// ───────────────────────── v2.6.16 ─────────────────────────
pub const PICK_FIRST: &str = "먼저 칸을 한 번 눌러 고르세요";
pub const CANCEL: &str = "취소";
pub fn n_cells(n: usize) -> String { format!("칸 {}개", n) }

// 그림 돌리기
pub const TURN: &str = "그림 회전";
pub const TURN_L: &str = "그림 왼쪽으로 90° 회전";
pub const TURN_R: &str = "그림 오른쪽으로 90° 회전";
pub const TURN_180: &str = "그림 180° 회전";
pub const TURN_NONE: &str = "고른 칸에 회전할 그림이 없습니다";
pub const TURN_PICK_PART: &str = "그림이 여러 장인 칸입니다 — 회전할 그림을 한 번 눌러 고른 뒤 다시 하세요";
pub fn turn_toast(n: usize, by: i64) -> String {
    let d = match by { 2 | -2 => "180°", b if b < 0 => "왼쪽으로 90°", _ => "오른쪽으로 90°" };
    if n > 1 { format!("그림 {}장을 {} 회전했습니다", n, d) } else { format!("그림을 {} 회전했습니다", d) }
}

// 그룹 · 칸 등록
pub const GP_NAME: &str = "그룹";
pub const GP_TITLE: &str = "그룹";
pub const GP_DO: &str = "그룹으로 묶기";
pub const GP_DO_TIP: &str = "고른 칸들을 한 그룹으로 (Ctrl+G). 그룹 안의 칸 하나만 고치려면 두 번 누르세요";
pub const GP_UNDO: &str = "그룹 풀기";
pub const GP_UNDO_TIP: &str = "그룹을 풀어 낱개 칸으로 (Ctrl+Alt+G). 등록해 둔 칸 견본은 그대로 남습니다";
pub const GP_NEED2: &str = "그룹은 칸 두 개부터 — Shift를 누르고 칸을 더 고르거나, 빈 곳에서 끌어 여러 칸을 고르세요";
pub const GP_ONE_PAGE: &str = "한 페이지 안의 칸끼리만 묶을 수 있습니다";
pub const GP_NONE: &str = "고른 칸이 그룹에 들어 있지 않습니다";
pub const GP_IN: &str = "그룹 안으로 들어왔습니다 — 칸을 하나씩 고칩니다 (Esc 또는 그룹 밖을 누르면 나감)";
pub fn gp_done(n: usize) -> String { format!("칸 {}개를 그룹으로 묶었습니다 — 하나만 고치려면 두 번 누르세요", n) }
pub fn gp_off(n: usize) -> String { format!("그룹을 풀었습니다 (칸 {}개)", n) }
// v2.6.29 등록한 칸과 쓴 곳의 이어짐
pub const CP_CODE_TIP: &str = "이음 코드의 앞 다섯 자리는 등록한 칸, 뒤 세 자리는 그 안의 조각 번호입니다";
pub fn cp_info(name: &str, places: usize, pages: usize, code: &str, r: i64, c: i64) -> String { format!("등록한 칸 「{}」 · 모두 {}곳(페이지 {}장)<br>코드 {} · {}행 {}열", name, places, pages, code, r, c) }
pub fn cp_off_btn(n: usize) -> String { if n > 1 { format!("고른 칸 {}개 떼어 내기", n) } else { "이 칸만 떼어 내기".into() } }
pub const CP_OFF_TIP: &str = "모양은 그대로 두고 이어짐만 끊습니다. 등록한 칸을 고쳐도 이 칸은 바뀌지 않습니다";
pub const CP_HERE: &str = "이 모양으로 견본 고치기";
pub const CP_HERE_TIP: &str = "지금 칸의 모양을 등록한 칸에 담고, 쓴 곳도 함께 바꿉니다. 몇 곳이 바뀌는지 먼저 보여 줍니다";
pub fn cp_now(n: usize) -> String { format!("지금 견본에 맞추기 ({}곳)", n) }
pub const CP_NOW_TIP: &str = "견본을 고칠 때 잠겨 있었거나 다른 문서에서 고쳐 아직 앞 모양인 곳을 맞춥니다";
pub fn cp_title(name: &str) -> String { format!("「{}」을(를) 쓴 곳도 함께 바꿀까요?", name) }
pub fn cp_now_title(name: &str) -> String { format!("「{}」 앞 모양이던 곳을 맞출까요?", name) }
pub const CP_NOW_OK: &str = "맞추기";
pub fn cp_both(name: &str, n: usize) -> String { format!("{} 다른 창에서도 고쳤습니다. 나중에 고친 이 창의 모양이 남았습니다", if n > 1 { format!("「{}」 등 견본 {}개를", name, n) } else { format!("견본 「{}」을(를)", name) }) }
pub fn cp_alive(name: &str) -> String { format!("견본 「{}」은(는) 그 사이 다른 창에서 고쳐서 목록에 남겨 두었습니다", name) }
pub fn cp_ask(places: usize, pages: usize, gone: usize, kept: usize, locked: usize, now: bool) -> String {
    let mut s = if places > 0 { format!("쓴 곳 {}곳(페이지 {}장)이 바뀝니다.", places, pages) } else { "함께 바뀔 곳은 없습니다.".to_string() };
    if gone > 0 { s += &format!(" 견본에서 뺀 칸 {}개가 지워집니다.", gone); }
    if kept > 0 { s += &format!(" 따로 고친 칸 {}개는 남습니다.", kept); }
    if locked > 0 { s += &format!(" 잠긴 {}곳은 바꾸지 않습니다.", locked); }
    s + " 되돌리기 한 번이면 모두 돌아옵니다." + if now { "" } else { " 취소하면 견본도 고치지 않습니다." }
}
pub const CP_OK: &str = "함께 바꾸기";
pub const CP_OK_ONLY: &str = "견본 고치기";
pub fn cp_title_only(name: &str) -> String { format!("견본 「{}」을(를) 고칠까요?", name) }
fn short(t: &str) -> String { let t = t.split_whitespace().collect::<Vec<_>>().join(" "); if t.is_empty() { return "빈 글".into(); } let c: Vec<char> = t.chars().collect(); if c.len() > 16 { format!("{}…", c[..15].iter().collect::<String>()) } else { t } }
/// 글이 견본과 다를 때 꺼진 채로 보이는 고르는 칸. n = 글이 바뀌는 곳 수
pub fn cp_pick(said: &[(String, String)], added: &[String], n: usize) -> String {
    let at = if n > 0 { format!("({}곳)", n) } else { "(견본만)".into() };
    match said.first() {
        Some((x, y)) => format!("글도 바꾸기: 『{}』 → 『{}』{} {}", short(x), short(y), if said.len() > 1 { format!(" 등 글 {}개", said.len()) } else { String::new() }, at),
        None => format!("새로 더한 칸의 글도 넣기: 『{}』{} {}", short(added.first().map(|x| x.as_str()).unwrap_or("")), if added.len() > 1 { format!(" 등 글 {}개", added.len()) } else { String::new() }, at),
    }
}
pub fn cp_pick_note(said: &[(String, String)], added: &[String]) -> String {
    if added.is_empty() { String::new() } else if said.is_empty() { "끄면 새로 더한 칸은 글을 비운 채 들어갑니다.".into() } else { format!("새로 더한 칸의 글 『{}』{}도 켤 때만 들어갑니다. 끄면 그 칸은 글을 비운 채 들어갑니다.", short(&added[0]), if added.len() > 1 { format!(" 등 {}개", added.len()) } else { String::new() }) }
}
pub const CP_KEPT: &str = " 견본과 쓴 곳의 글은 그대로 둡니다.";
pub const CP_DRAWN: &str = " 도형 안에 더하거나 뺀 글은 도형과 함께 바뀝니다.";
pub fn cp_kept_done(name: &str, same: bool) -> String { if same { format!("「{}」은(는) 글만 다르고 모양이 같아 그대로 두었습니다", name) } else { format!("「{}」의 모양만 바꿨습니다. 글은 그대로입니다", name) } }
pub fn cp_done(name: &str, n: usize) -> String { if n > 0 { format!("「{}」을(를) 고치고 쓴 곳 {}곳을 함께 바꿨습니다", name, n) } else { format!("「{}」을(를) 고쳤습니다. 함께 바뀔 곳은 없습니다", name) } }
pub fn cp_caught(name: &str, n: usize, locked: usize) -> String { let l = if locked > 0 { format!(" 잠긴 {}곳은 그대로입니다", locked) } else { String::new() }; if n > 0 { format!("「{}」 {}곳을 지금 견본에 맞췄습니다{}", name, n, l) } else if locked > 0 { l.trim().to_string() } else { "모두 지금 견본과 같습니다".into() } }
pub fn cp_off(n: usize) -> String { format!("칸 {}개를 등록한 칸에서 떼어 냈습니다", n) }
pub fn cp_news(name: &str, n: usize) -> String { let who = if n > 1 { format!("「{}」 등 {}개가", name, n) } else { format!("「{}」이(가)", name) }; format!("내 견본의 {} 이 문서에 든 더 새로운 모양으로 바뀌었습니다", who) }
pub const CP_NONE: &str = "등록한 칸에서 온 칸을 고르세요";
pub const REG_DO: &str = "칸으로 등록";
pub const REG_DO_TIP: &str = "고른 칸들을 하나의 칸 견본으로 등록 (Ctrl+Shift+G). 「칸 넣기 → 내 견본」에서 다시 꺼내 씁니다";
pub const REG_TITLE: &str = "칸으로 등록";
pub fn reg_count(n: usize) -> String { if n > 1 { format!("칸 {}개를 하나로", n) } else { "칸 하나".into() } }
pub const REG_NAME: &str = "이름";
pub const REG_WITH_TEXT: &str = "안에 쓴 글도 함께 등록";
pub const REG_NOTE: &str = "그림 자리는 비워서 등록합니다. 나중에 그룹을 풀거나 페이지에서 칸을 지워도 등록한 견본은 남습니다.";
pub const REG_OK: &str = "등록 (Enter)";
pub const REG_NEED_NAME: &str = "이름을 적어 주세요";
pub fn reg_done(name: &str, again: bool) -> String { format!("「{}」을(를) {} — 칸 넣기의 「내 견본」에 있습니다", name, if again { "같은 이름에 다시 등록했습니다" } else { "칸으로 등록했습니다" }) }

// 화면 (어두운 화면 · 마우스 휠)
pub const VIEW_TITLE: &str = "화면";
pub const THEME: &str = "화면 밝기";
pub const THEMES: [(&str, &str); 3] = [("light", "밝게"), ("dark", "다크모드"), ("auto", "컴퓨터 설정대로")];
pub const WHEEL: &str = "마우스 휠";
pub const WHEELS: [(&str, &str); 2] = [("scroll", "위아래로 이동"), ("zoom", "확대 · 축소 (캐드처럼)")];
pub const VIEW_NOTE: &str = "Ctrl 또는 Alt를 누르고 휠을 굴리면 언제나 마우스가 있는 자리를 기준으로 확대 · 축소합니다. 가운데 단추를 누르고 끌거나 Space를 누르고 끌면 화면이 움직입니다. Ctrl+0은 한 페이지 맞춤입니다.";

// v2.6.17 칸 모드 = 그리드 스냅 (낱개로 놓인 바탕에 그리드가 끌어당기는 세기를 정함)
pub const SNAP: &str = "칸 모드";
pub const SNAP_TIP: &str = "칸 모드(그리드 스냅) 켜고 끄기 (F9) — 끄면 낱개로 자유롭게, 켜면 끄는 칸이 그리드 선에 붙음";
pub const SNAP_LESS: &str = "그리드에 약하게 붙게";
pub const SNAP_MORE: &str = "그리드에 강하게 붙게";
pub const SNAP_SET: &str = "그리드 세기 · 간격 · 맞추기";
pub const SNAP_LV: [&str; 4] = ["약하게", "보통", "강하게", "딱 맞춤"];
pub const SNAP_FREE: &str = "낱개";
pub const SNAP_OFF: &str = "칸 모드를 껐습니다 — 칸을 낱개로 자유롭게 놓습니다";
pub fn snap_on(lv: &str) -> String { format!("칸 모드 — 그리드에 {} 붙습니다 (Alt를 누르고 끌면 붙지 않음)", if lv == "딱 맞춤" { "딱 맞게" } else if lv == "보통" { "보통 세기로" } else { lv }) }
/// v2.6.20 칸을 다른 페이지로 끌기
pub const HD_SIZE: &str = "끌어서 크기 바꾸기 (Shift 비율 그대로 · Alt 붙지 않음 · Ctrl 글자까지 함께)";
pub const HD_SIZE_N: &str = "끌어서 고른 칸들을 비율 그대로 함께 키우고 줄이기 (Ctrl 글자까지 함께)";
pub const HD_ROT: &str = "끌어서 돌리기 (Shift 15도씩)";
pub const MV_HERE: &str = "이 페이지로 옮기기";
pub fn mv_done(n: usize) -> String { if n > 1 { format!("칸 {}개를 다른 페이지로 옮겼습니다 (맨 앞 · Ctrl+Z로 되돌리기)", n) } else { "칸을 다른 페이지로 옮겼습니다 (맨 앞 · Ctrl+Z로 되돌리기)".into() } }
pub const SNAP_T1: &str = "그리드에 붙는 세기";
pub const SNAP_N1: &str = "약하게 2mm · 보통 5mm · 강하게 10mm 안에 선이 있으면 붙음. 딱 맞춤은 늘 가장 가까운 선에 붙음";
pub const SNAP_T2: &str = "그리드 간격";
pub const SNAP_DIV: [(usize, &str); 3] = [(1, "그대로"), (2, "절반"), (4, "4분의 1")];
pub const SNAP_OB: &str = "옆 객체의 끝선 · 가운데에도 붙기";
pub const SNAP_OB_ON: &str = "옆 객체에 붙기를 켰습니다";
pub const SNAP_OB_OFF: &str = "옆 객체에 붙기를 껐습니다";
pub const SNAP_FIT: &str = "고른 칸 맞추기";
pub const SNAP_FITP: &str = "이 페이지 모두 맞추기";
pub const SNAP_FIT_NONE: &str = "지금 세기로 옮길 칸이 없습니다";
pub fn snap_fit(n: usize) -> String { format!("칸 {}개를 그리드에 맞췄습니다 (Ctrl+Z로 되돌리기)", n) }
// 긁어서 고르기
pub const MQ_IN: &str = "다 들어온 것만";
pub const MQ_CROSS: &str = "걸친 것 모두";
pub fn mq_none(cross: bool) -> String { if cross { "네모에 걸친 칸이 없습니다".into() } else { "네모 안에 다 들어온 칸이 없습니다 (오른쪽에서 왼쪽으로 긁으면 걸친 칸도 고름)".into() } }
pub fn mq_done(n: usize, cross: bool) -> String { format!("{} 칸 {}개를 골랐습니다", if cross { "걸친" } else { "안에 든" }, n) }

// v2.6.18 AI 제안 모두 받기
pub const PROP_ALL_NOTE: &str = "위에서부터 차례로 한꺼번에 적용";
pub const PROP_FAR: &str = "받기 전에 그림을 살펴봐 주세요. 받은 뒤에도 되돌리기로 돌아갑니다";
pub const PROP_ALL_TIP: &str = "목록의 제안을 위에서부터 모두 받습니다. 되돌리기(Ctrl+Z) 한 번으로 모두 취소됩니다";
pub fn prop_all_btn(n: usize) -> String { format!("모두 받기 ({}건)", n) }
// v2.6.18 하던 작업 이어서
pub const RESUME_FROM: &str = "업데이트 전 자동 저장";
pub const RESUME_DONE: &str = "새 버전으로 바뀌었습니다. 하던 작업을 그대로 불러왔습니다";
pub const RESUME_DONE2: &str = "저장하지 않은 작업을 불러왔습니다. Ctrl+S로 저장해 주세요";
pub const RESUME_FAIL: &str = "하던 작업을 저절로 불러오지 못했습니다. 「불러오기」의 자동 저장 목록에서 맨 위 것을 골라 주세요";
pub const RESUME_YES: &str = "이어서 하기";
// v2.6.20 보관 자리 · 멈춤 알림
pub const KEEP_ON: &str = "저장하지 않은 작업을 이어서 열었습니다. Ctrl+S로 저장해 주세요";
pub const KEEP_OK: &str = "확인";
pub const KEEP_NOAUTO: &str = "지금 작업을 자동 저장에 남기지 못해 그대로 둡니다. Ctrl+S로 저장해 주세요";
pub const KEEP_TWO: &str = "같은 문서가 다른 창에도 열려 있습니다. 이 창은 지금까지의 작업을 베껴 와 따로 보관하며, 두 창에서 고친 것은 합쳐지지 않습니다. 한 창에서만 고쳐 주세요";
pub const KEEP_TWO0: &str = "같은 문서가 다른 창에도 열려 있습니다. 이 창은 저장한 문서에서 시작했고, 두 창에서 고친 것은 합쳐지지 않습니다. 한 창에서만 고쳐 주세요";
pub const KEEP_OPEN: &str = "그 문서 열기";
pub const KEEP_LATER: &str = "나중에";
pub const KEEP_DROP: &str = "다시 묻지 않기";
pub const KEEP_DROPPED: &str = "이 작업은 다시 묻지 않습니다";
pub fn keep_left(n: &str, mo: u32, d: u32, h: u32, m: u32) -> String { format!("「{}」에 저장하지 않은 작업이 남아 있습니다 ({}월 {}일 {:02}:{:02})", n, mo, d, h, m) }
pub const CRASH_TITLE: &str = "화면이 멈췄습니다";
pub const CRASH_BODY: &str = "지금부터 고치는 것은 저장되지 않습니다. 멈추기 전까지 고친 것은 브라우저에 남아 있으니, 아래 단추로 다시 불러와 이어서 해 주세요.";
pub const CRASH_TYPED: &str = "입력하던 글입니다. 필요하면 복사해 두세요.";
pub const CRASH_GO: &str = "다시 불러와 이어서 하기";
pub const CRASH_AGAIN: &str = "이어서 열어도 또 멈추면 「저장한 문서로 시작」을 눌러 주세요. 저장하지 않은 작업은 열지 않습니다.";
pub const RESUME_NO: &str = "저장한 문서로 시작";
pub fn resume_ask(mo: u32, d: u32, h: u32, m: u32) -> String { format!("마지막 저장보다 새로운 자동 저장이 있습니다 ({}월 {}일 {:02}:{:02})", mo, d, h, m) }
// v2.6.19 표시줄 크기
pub const UI_SIZE: &str = "표시줄 크기";
pub const UI_SIZES: [&str; 3] = ["작게", "중간", "크게"];
pub const UI_TIP: &str = "위 · 왼쪽 · 오른쪽 · 아래 표시줄의 아이콘과 글 크기. 자리가 모자라면 아이콘이 다음 줄로 내려와 모두 보입니다";
// v2.6.19 도장 옮기기 · 그림 · 지난 도장
pub const ST_PIC_N: &str = "붙인 그림 수";
pub const ST_PIC_DEL: &str = "이 그림 떼기";
pub const ST_PIC_LOST: &str = "그림 없음";
pub const ST_PIC_FULL: &str = "도장 하나에 그림은 20장까지 붙습니다. 넘는 그림은 붙이지 않았습니다";
pub const ST_PIC_FAIL: &str = "그림을 저장하지 못했습니다. PAS 실행 파일로 켠 화면에서 다시 붙여 주세요";
pub const ST_MOVE_OUT: &str = "페이지 밖에 놓아서 옮기지 않았습니다";
/// 바꾼 뒤 알림의 끝 (작가 12-26: 「되돌리기 됨」은 이미 되돌렸다는 말로 읽힘)
pub const UNDO_ASK: &str = "변경이 마음에 안 드시면 Ctrl+Z를 눌러 주세요";
pub fn st_moved(no: u64, p: usize) -> String { format!("{}번 도장을 {}페이지로 옮겼습니다. {}", no, p, UNDO_ASK) }
pub fn st_deleted(no: u64) -> String { format!("{}번 도장을 지웠습니다. {}", no, UNDO_ASK) }
pub fn st_all_done(n: usize) -> String { format!("도장 {}개를 지웠습니다. {}", n, UNDO_ASK) }
pub fn st_pic_add(n: usize, max: usize) -> String { if n == 0 { format!("참고 그림 붙이기: 캡처한 뒤 Ctrl+V, 또는 여기를 눌러 고르기 ({}장까지)", max) } else { format!("그림 더 붙이기 (Ctrl+V) · {}/{}장", n, max) } }
pub const HIST_TITLE: &str = "지난 도장 · AI 답 기록";
pub const HIST_FIND: &str = "메모 · 답 · 칸 이름으로 찾기";
pub const ST_ALL: &str = "전체 도장 지우기";
pub const ST_ALL_TIP: &str = "문서의 도장을 모두 지웁니다. 지우기 전에 한 번 묻습니다";
pub const ST_ALL_OK: &str = "모두 지우기";
pub fn st_all_t(n: usize) -> String { format!("도장 {}개를 모두 지울까요?", n) }
pub fn st_all_b(n: usize, ans: usize) -> String {
    let no = n - ans;
    let a = if no == 0 { "모두 AI 답이 달린 도장입니다.".to_string() } else if ans == 0 { "아직 AI 답이 달리지 않은 도장입니다. 지우면 AI가 이 부탁들을 읽지 못합니다.".to_string() } else { format!("AI 답이 달린 도장이 {}개, 아직 답이 없는 도장이 {}개입니다. 지우면 답이 없는 부탁은 AI가 읽지 못합니다.", ans, no) };
    format!("{}\n지운 도장의 메모와 답은 「지난 도장」에 남고, 되돌리기(Ctrl+Z)로 다시 살릴 수 있습니다.", a)
}
pub const HIST_NOTE: &str = "처리한 도장은 문서 폴더의 「도장기록」에 쌓입니다. 문서를 바꿔 열어도 남고, AI도 이 기록을 읽을 수 있습니다";
pub const HIST_FILE: &str = "처리한 검수 도장과 AI 답 기록. 붙인 그림은 옆 「도장그림」 폴더에 있음";
pub const HIST_NONE: &str = "아직 처리한 도장이 없습니다. 이 버전부터 처리하는 도장이 여기에 쌓입니다";
pub const HIST_NOFIND: &str = "찾는 말이 든 기록이 없습니다";
pub const HIST_BACK: &str = " · 되돌려서 지금 화면에 있음";
pub const HIST_NOMEMO: &str = "(메모 없음)";
pub const HIST_DID: &str = "이때 바꾼 것";
pub fn hist_more(n: usize) -> String { format!("모두 {}건 가운데 새것 200건만 보입니다. 찾기로 좁혀 보세요", n) }
pub const ST_KEPT: &str = "못 한 일이 있어 도장은 남겨 두었습니다";
/// v2.6.21 칸 크기를 바꿀 때 안의 내용
pub const IN_TITLE: &str = "칸 크기를 바꿀 때 안의 내용";
/// (안쪽 값, 단추 글, 설명)
pub const IN_MODES: [(&str, &str, &str); 3] = [
    ("그대로", "그대로", "칸만 바뀌고 안의 표 · 글은 그대로"),
    ("간격", "표 간격만", "표의 열 너비 · 줄 높이가 칸과 같은 비율로 (글자 크기는 그대로)"),
    ("모두", "글자까지", "표 간격 · 글자 크기 · 안쪽 여백, 나눈 칸의 사이 간격까지 같은 비율로"),
];
pub const IN_NOTE: &str = "끄는 동안 Ctrl을 누르면 「글자까지」와 「표 간격만」을 그때만 바꿔 씁니다";
pub const IN_OVER: &str = "글이 표 칸보다 커서 넘칩니다 — 칸 설정에서 「글자까지」를 켜고 다시 줄이거나, 글자 크기를 줄이세요";
pub const TG_TITLE: &str = "표 간격";
pub const TG_FIT: &str = "칸에 맞추기";
pub const TG_FIT_TIP: &str = "열 너비와 줄 높이의 비율을 지키며 표 전체를 지금 칸 크기에 맞춥니다 (「글자까지」를 켰으면 글자도)";
pub const TG_COL: &str = "열 고르게";
pub const TG_COL_TIP: &str = "모든 열을 같은 너비로 (표 전체 너비는 그대로)";
pub const TG_ROW: &str = "줄 고르게";
pub const TG_ROW_TIP: &str = "모든 줄을 같은 높이로 (표 전체 높이는 그대로)";
/// (안쪽 값, 이름)
pub const TG_FIELDS: [(&str, &str); 4] = [("열", "모든 열 너비"), ("줄", "모든 줄 높이"), ("좌우", "셀 여백 좌우"), ("위아래", "셀 여백 위아래")];
pub const TG_MIX: &str = "여러 값";
pub const TG_AUTO: &str = "이 표의 열 · 줄은 칸 너비와 글에 맞춰 저절로 정해집니다";
// ───── 꼬리말 편집 (foot.rs) ─────
pub const FT_HELLO: &str = "꼬리말 편집 — 꼬리말을 두 번 눌러 글을 고칩니다. Esc로 나갑니다";
pub const FT_ADD: &str = "꼬리말 글 넣기";
pub const FT_NOTE: &str = "지금은 페이지 번호만 있습니다. 글을 넣으면 왼쪽에 글, 오른쪽에 번호가 놓이고, 페이지마다 숨길 수 있습니다.";
pub const FT_NEW: &str = "꼬리말 글";
pub const FT_OFF: &str = "꼬리말 글 빼기 (번호만)";
pub const FT_BACK: &str = "꼬리말 처음대로";
// ───── 나만의 테마 (theme.rs) ─────
pub const TH_NAME: &str = "테마";
pub const TH_OPEN: &str = "테마와 스킨…";
pub const TH_TITLE: &str = "테마와 스킨";
pub const TH_NOTE: &str = "편집 화면만 바뀝니다. 포트폴리오 페이지와 출력 색은 그대로입니다.";
/// (안쪽 값, 이름)
pub const TH_PARTS: [(&str, &str); 7] = [("base", "전체"), ("menu", "메뉴바"), ("top", "아이콘줄"), ("ltb", "도구상자"), ("side", "도구창"), ("cl", "명령어 창"), ("board", "작업 바탕")];
pub const TH_PATS: [(&str, &str); 4] = [("", "없음"), ("grid", "모눈"), ("line", "빗금"), ("dot", "점")];
pub const SK_OWN: &str = "기본과 공식 스킨";
pub const TH_ADD: &str = "테마 추가";
pub fn th_new(n: usize) -> String { format!("내 테마 {n}") }
pub fn th_added(n: &str) -> String { format!("「{n}」를 만들었습니다. 이제 고치는 것은 여기에 바로 담깁니다") }
pub const TH_MINE: &str = "내 테마와 스킨";
pub const TH_EDIT: &str = "꾸미기";
pub const TH_BACK: &str = "처음 모양으로";
pub const TH_PLAIN: &str = "처음 모양으로 돌렸습니다. 저장해 둔 테마와 스킨은 그대로 있습니다";
pub const SK_SCREEN: &str = "이 스킨에 맞는 화면 밝기로 함께 바꿨습니다. 다른 테마를 고르면 되돌아옵니다";
pub const SK_PUT: &str = "그림 넣기…";
pub const SK_CHG: &str = "그림 바꾸기…";
pub const SK_OFF: &str = "그림 빼기";
pub const SK_FIT: &str = "놓기";
pub const SK_FITS: [(&str, &str); 4] = [("cover", "꽉 채움"), ("tile", "이어 붙임"), ("bottom", "아래 끝"), ("right", "오른쪽 끝")];
pub const SK_OP: &str = "뚜렷함";
pub const SK_SIZE: &str = "크기";
pub const SK_MOVE: &str = "움직임";
pub const SK_MOVES: [(&str, &str); 4] = [("", "없음"), ("x", "옆으로"), ("y", "위로"), ("float", "둥실")];
pub const SK_SP: &str = "한 바퀴(초)";
pub const SK_STILL: &str = "움직임 멈추기";
pub const SK_OUT: &str = "스킨 파일로 내보내기";
pub const SK_IN: &str = "스킨 불러오기…";
pub const SK_BIG: &str = "그림이 너무 큽니다. 한 장에 4MB까지 넣을 수 있습니다";
pub const SK_DOTS: &str = "그림의 가로 · 세로가 너무 큽니다. 한 장은 1,600만 화소(4000×4000), 스킨 하나는 모두 합쳐 4,000만 화소까지입니다";
pub const SK_CUT: &str = "빠르게 깜빡이거나 너무 긴 움직이는 그림은 첫 장면만 넣었습니다";
pub fn th_over(n: &str) -> String { format!("「{n}」이(가) 이미 있습니다. 바꾸려면 저장을 한 번 더 누르세요") }
pub const SK_SAFE: &str = "지난번에 스킨을 입힌 채 화면이 멈춘 것 같아 처음 모양으로 켰습니다. 스킨은 「테마와 스킨」에서 다시 고를 수 있습니다";
pub const SK_FULL: &str = "이 PC에 스킨 그림을 담는 자리(50MB)가 찼습니다. 지금은 보이지만 나중에 그림이 사라질 수 있으니, 쓰지 않는 내 스킨을 골라 「이 테마 빼기」로 지워 주세요";
pub const SK_KIND: &str = "PNG · JPG · GIF · WebP 그림만 넣을 수 있습니다";
pub const SK_BAD: &str = "스킨 파일을 읽지 못했습니다. skin.json 이 든 zip 이나, 푼 폴더 안의 파일을 모두 골라 주세요";
pub const SK_FAIL: &str = "그림을 이 브라우저에 담지 못했습니다";
pub const SK_NONE: &str = "먼저 테마를 고르거나 색을 바꿔 주세요";
pub fn sk_in(n: &str) -> String { format!("스킨 「{n}」을(를) 불러왔습니다") }
pub fn sk_miss(n: usize) -> String { format!("그림 {n}개는 파일에 없거나 쓸 수 없어 빼고 불러왔습니다") }
pub fn sk_out(n: &str) -> String { format!("{n} 파일로 내보냈습니다") }
pub const SK_README: &str = "FolioCraft 스킨 고치는 법\r\n\r\n1. 이 압축 파일을 풉니다.\r\n2. 그림 파일을 고치거나 같은 이름의 새 그림으로 바꿉니다. PNG, JPG, GIF, WebP 를 쓸 수 있고, 움직이는 GIF 와 WebP 는 그대로 움직입니다. 한 장에 4MB까지입니다.\r\n3. 색이나 움직임은 skin.json 을 메모장으로 열어 고칩니다.\r\n4. 보기 > 테마와 스킨 > 「스킨 불러오기」에서 폴더 안의 파일을 모두 고르거나, 다시 zip 으로 묶어 고릅니다.\r\n\r\n자리 이름 (parts)\r\n  base 전체, menubar 메뉴바, iconbar 아이콘줄, toolbox 도구상자, panel 도구창, command 명령어 창, desktop 작업 바탕\r\n\r\n값\r\n  screen       dark 어두운 화면, light 밝은 화면에 맞춘 스킨\r\n  accent       강조색 0~360\r\n  hue          색 0~360\r\n  strength     진하기 0~50\r\n  light        밝기 -8~10\r\n  pattern      무늬: grid 모눈, line 빗금, dot 점, 비우면 없음\r\n  image        그림 파일 이름\r\n  fit          cover 꽉 채움, tile 이어 붙임, bottom 아래 끝, right 오른쪽 끝\r\n  opacity      그림의 뚜렷함 5~100. 글자가 있는 자리에서는 글자가 읽히는 만큼까지만 보입니다\r\n  size         그림 크기 10~300 (%)\r\n  move         x 옆으로, y 위로, float 둥실, 비우면 없음\r\n  seconds      한 번 도는 데 걸리는 초 2~120\r\n";
pub const TH_HUE: &str = "색";
pub const TH_SAT: &str = "진하기";
pub const TH_LIT: &str = "밝기";
pub const TH_PAT: &str = "무늬";
pub const TH_ACC: &str = "강조색";
pub const TH_SAME: &str = "전체와 같게";
pub const TH_FOLLOW: &str = "지금은 「전체」의 색을 따릅니다. 아래 값을 움직이면 이 패널만 따로 정해집니다.";
pub const TH_FOLLOW_TOP: &str = "지금은 「아이콘줄」의 색을 따릅니다. 아래 값을 움직이면 메뉴바만 따로 정해집니다.";
pub const TH_SAME_TOP: &str = "아이콘줄과 같게";
pub const TH_SAVE: &str = "저장";
pub const TH_NAME_PH: &str = "내 테마 이름";
pub const TH_NEED: &str = "테마 이름을 적어 주세요";
pub const TH_TAKEN: &str = "처음부터 있는 테마 이름입니다. 다른 이름을 적어 주세요";
pub const TH_DEL: &str = "이 테마 빼기";
pub const TH_EDITED: &str = "저장하지 않은 테마";
pub fn th_saved(n: &str) -> String { format!("테마 「{}」을(를) 저장했습니다", n) }
// ───── 처음으로 되돌리기 (pgback.rs) ─────
pub const BK_BTN: &str = "처음으로 되돌리기";
pub const BK_OK: &str = "처음으로 되돌리기";
pub const BK_SAME: &str = "이 문서를 연 뒤 바뀐 것이 없는 페이지입니다";
pub const BK_SAME_I: &str = "이 문서를 연 뒤 이 자리에서 바뀐 것이 없습니다";
pub const BK_NEW: &str = "문서를 연 뒤에 새로 만든 페이지라 돌아갈 처음 모습이 없습니다";
pub const BK_LOCK: &str = "잠긴 페이지입니다. 잠금을 먼저 풀어 주세요";
pub const BK_LOST: &str = "이 문서를 연 때의 모습을 보관하지 못해 되돌릴 수 없습니다. 문서를 다시 열면 됩니다";
pub const BK_PAGE_T: &str = "이 페이지를 처음으로 되돌릴까요?";
/// 「12-26 14:03에 문서를 연 때」
fn bk_when(t: &str) -> String { if t.is_empty() { "문서를 연 때".into() } else { format!("{}에 문서를 연 때", t) } }
pub fn bk_tip(t: &str) -> String { format!("이 페이지만 {}의 모습으로 (한 번 묻고, Ctrl+Z로 살릴 수 있음)", bk_when(t)) }
pub fn bk_tip_i(t: &str) -> String { format!("이 자리만 {}의 값으로 (한 번 묻고, Ctrl+Z로 살릴 수 있음)", bk_when(t)) }
pub fn bk_page(n: usize, name: &str, t: &str) -> String { format!("{}페이지 「{}」의 칸 · 글 · 그림 · 머리말을 {}의 모습으로 되돌립니다.\n다른 페이지와 찍은 도장 · 잠금은 그대로입니다. 되돌리기(Ctrl+Z) 한 번이면 지금 모습으로 돌아옵니다.", n, name, bk_when(t)) }
pub fn bk_done(n: usize, away: usize, left: bool) -> String { format!("{}페이지를 처음으로 되돌렸습니다 (Ctrl+Z로 살림){}{}", n, if left { " · 잠긴 칸은 그대로 두었습니다" } else { "" }, if away > 0 { format!(" · 다른 페이지로 옮긴 칸 {}개는 그 페이지에 그대로 있습니다", away) } else { String::new() }) }
/// (자리, 이름, 되돌리는 것)
pub const BK_SECS: &[(&str, &str, &str)] = &[
    ("i-set", "페이지 배분", "묶음의 차례 · 이름 · 장수 · 빼기와 전체 페이지 수 · 나누는 법 · 선정이유를"), ("i-rule", "페이지 규칙", "머리 줄 · 페이지 번호 규칙을"),
    ("i-pages", "페이지 구성", "페이지의 차례 · 이름 · 묶음을 되돌리고, 뺀 페이지는 살리고 새로 넣은 페이지는 빼서"), ("i-person", "인적사항", "인적사항의 값과 항목을"),
    ("i-proj", "프로젝트 정보", "프로젝트마다 적은 번호 · 제목 · 설명 · 결과를"), ("i-pal", "색상 프리셋", "색상 프리셋 목록과 프로젝트마다 고른 색을"),
];
pub fn bk_sec_t(n: &str) -> String { format!("「{}」을(를) 처음으로 되돌릴까요?", n) }
pub fn bk_sec(what: &str, t: &str) -> String { format!("{} {}의 것으로 돌립니다.\n통합정보의 다른 자리는 그대로입니다. 되돌리기(Ctrl+Z) 한 번이면 지금 것으로 돌아옵니다.", what, bk_when(t)) }
pub fn bk_sec_done(n: &str) -> String { format!("「{}」을(를) 처음으로 되돌렸습니다 (Ctrl+Z로 살림)", n) }
pub const BK_TIED: &str = "뺀 페이지의 칸을 다른 페이지가 이어받아 쓰고 있어 되돌리지 못했습니다. 이어받은 칸을 먼저 지우고 다시 해 주세요";
// ───── 등록한 칸 지우기 (libback.rs) ─────
pub const LIB_DEL_T: &str = "등록한 칸을 지울까요?";
pub const LIB_DEL_OK: &str = "지우기";
pub fn lib_del(n: &str) -> String { format!("내 견본에서 「{}」을(를) 지웁니다. 문서에 이미 놓은 칸은 그대로입니다.\n지운 바로 뒤에는 되돌리기(Ctrl+Z)로 다시 살릴 수 있습니다.", n) }
pub fn lib_deled(n: &str) -> String { format!("내 견본에서 「{}」을(를) 지웠습니다 (Ctrl+Z로 살림)", n) }
pub fn lib_back(n: &str) -> String { format!("지운 견본 「{}」을(를) 살렸습니다", n) }
// ───── 마지막 저장으로 되돌리기 (save.rs) ─────
pub const RV_T: &str = "마지막 저장으로 되돌릴까요?";
pub const RV_OK: &str = "되돌리기";
pub const RV_SAME: &str = "저장한 뒤 바뀐 것이 없습니다";
pub fn rv_ask(name: &str, t: &str) -> String { format!("{}에 저장한 「{}」을(를) 다시 엽니다. 그 뒤에 고친 것은 화면에서 사라집니다.\n지금 작업은 먼저 자동 저장에 남기며, 남기지 못하면 되돌리지 않습니다. 「파일 → 최근 파일 열기」에서 다시 열 수 있습니다.", t, name) }
pub fn rv_gone(name: &str) -> String { format!("마지막으로 저장한 「{}」을(를) 저장 폴더에서 찾지 못했습니다. 지금 작업은 그대로 있습니다", name) }
pub fn kept_in(slot: i64) -> String { format!("하던 작업은 자동 저장 {}번에 있습니다.", slot) }
pub const CHAT_DEL_T: &str = "지난 대화를 지울까요?";
pub const CHAT_DEL_B: &str = "이 PC에 있는 대화 파일을 지웁니다. 지운 대화는 되돌릴 수 없습니다. 문서와 찍은 도장은 그대로입니다.";
/// 웹 화면 (본체 없이)
pub const CHAT_DEL_B_WEB: &str = "이 브라우저에 둔 대화를 지웁니다. 지운 대화는 되돌릴 수 없습니다. 문서와 찍은 도장은 그대로입니다.";
pub const AIBAR_WEB: &str = "「AI와 대화」의 AI에 걸립니다.\n보기만: 화면을 보고, 고칠 것은 제안으로 냄\n직접 움직이기: 30분 동안 화면에서 직접 고침\n화면 못 보게: AI에게 부탁할 수 없음";
// 「AI 조언」 칸 (tip.rs, 웹 화면에서만)
pub const TIP_T: &str = "AI 조언";
pub const TIP_TIP: &str = "쓰는 AI에게 이 페이지를 보이고, 받은 조언을 「AI 제안」으로 바꿈 (API 키 없이)";
pub const TIP_1: &str = "1. 페이지 내용과 적는 방법을 AI에게 보이기";
pub const TIP_1_NOTE: &str = "ChatGPT, Claude, Gemini 같은 AI에 복사해 붙이세요. 붙인 글은 그 AI 회사로 갑니다. 화면을 읽는 AI는 아래 글을 바로 읽으면 됩니다.";
pub const TIP_WANT: &str = "바라는 것 (안 적어도 됩니다)";
pub const TIP_WANT_EX: &str = "예: 글을 짧고 또렷하게";
pub const TIP_2: &str = "2. AI의 답을 붙이기";
pub const TIP_IN_EX: &str = "AI가 준 답을 그대로 붙여 넣으세요";
pub const TIP_GO: &str = "제안으로 보기";
pub const TIP_3: &str = "쓰는 AI가 없다면";
pub const TIP_3_NOTE: &str = "미리 적어 둔 예시입니다. AI가 지금 쓴 것이 아니며, 예시 문서에서만 됩니다.";
pub const TIP_DONE: &str = "「AI 제안」에 올렸습니다. 문서는 아직 그대로입니다. 제안에서 받거나 버리세요.";
pub const TIP_OLD: &str = "내용을 보여 준 뒤 페이지가 바뀌었습니다. 「다시 읽기」를 누르고 새 내용으로 조언을 받아 주세요.";
pub const TIP_OTHER: &str = "이 예시는 처음의 예시 문서에서만 됩니다. 그 칸이 없거나 이름이 바뀌었습니다.";
pub const PROP_WEB_HEAD: &str = "이 브라우저와 문서 폴더 「제안」";
pub const PROP_WEB_FOOT: &str = "받으면 화면에 바로 적용됩니다. 이 브라우저에 둔 제안은 받거나 버리면 지워집니다. 받은 것은 되돌리기(Ctrl+Z) 한 번으로 모두 취소됩니다.";
pub const CHAT_DEL_OK: &str = "대화 지우기";
// ───── 새로 만들기 · 열기 (opens.rs) ─────
pub const NEW_NAME: &str = "새 문서";
pub const NEW_ASK: &str = "새 문서를 만들까요? 지금 작업에 저장하지 않은 것이 있습니다.";
pub const NEW_DONE: &str = "새 문서를 만들었습니다. 크기와 여백은 「편집용지 설정」에서 다시 바꿀 수 있습니다";
pub const NEW_BUSY: &str = "새 문서를 만드는 중입니다";
pub const RECENT_ASK: &str = "다른 문서를 열까요? 지금 작업에 저장하지 않은 것이 있습니다.";
pub const RECENT_BUSY: &str = "문서를 여는 중입니다";
pub const NEW_FAIL: &str = "새 문서를 만들지 못했습니다. PAS 본체가 켜져 있는지 봐 주세요";
pub fn docs_more(n: usize) -> String { format!("이보다 전에 저장한 문서가 {}개 더 있습니다. 「파일 열기…」로 고르세요.", n) }
pub const AUTO_ASK: &str = "자동 저장을 열까요? 지금 작업에 저장하지 않은 것이 있습니다.";
pub const LEAVE_SAVE: &str = "저장하고 계속";
pub const LEAVE_AUTO: &str = "자동 저장만 하고 계속";
pub const LEAVE_AUTO_TIP: &str = "파일로 저장하지 않고 자동 저장 칸에만 남깁니다. 「최근 파일」에서 되찾을 수 있습니다";
pub const LEAVE_NO: &str = "취소";
pub const VED_FIRST: &str = "도형 편집 창에 저장하지 않은 것이 있습니다. 그 창을 먼저 저장하거나 닫아 주세요";
pub const LEAVE_FAIL: &str = "저장하지 못해 멈췄습니다. 지금 작업은 그대로 있습니다";
pub const ONLY_HERE_T: &str = "이 브라우저에만 남았습니다";
pub const ONLY_HERE_OK: &str = "그래도 계속";
pub fn only_here(slot: i64, why: &str) -> String { format!("자동 저장 {}번은 이 브라우저 안에만 남고 문서 폴더에는 쓰지 못했습니다.\n{}\n\n브라우저 기록을 지우면 사라집니다. 취소하고 Ctrl+S로 저장하는 것이 안전합니다.", slot, why) }
pub fn only_here_short(why: &str) -> String { format!("이 브라우저에만 남았고 폴더에는 쓰지 못했습니다: {}", why) }
pub const LEAVE_FAIL_AUTO: &str = "자동 저장을 하지 못해 멈췄습니다. 먼저 Ctrl+S로 저장해 주세요";
pub const OPEN_AS_T: &str = "형식을 지정하여 열기";
/// (파일 고르는 자리, 이름, 설명)
pub const OPEN_AS: &[(&str, &str, &str)] = &[
    ("#ldFile", "PAS 문서 · 배치표", ".folc · .pas.json · 배치표 .json"),
    ("#ldHtml", "HTML을 칸으로 바꿔서", "글 · 그림 · 표 · 도형을 칸으로 바꿔 새 문서로 엽니다. 「열기」로 HTML을 고를 때와 같습니다"),
    ("#ldWeb", "HTML을 원본 모양 그대로 (웹 모드)", "칸으로 바꾸지 않고 원본 모양 그대로 열어 봅니다. PC · 태블릿 · 폰 너비로 볼 수 있습니다"),
];
pub const OPEN_AS_NOTE: &str = "PDF와 파워포인트 파일은 아직 열 수 없습니다.";
pub fn open_pic_miss(n: usize) -> String { format!("새로 넣은 그림 {}장을 찾지 못했습니다. 문서와 함께 있던 「그림」 폴더를 지금 폴더에 복사한 뒤 다시 열어 주세요", n) }
pub fn open_cannot(n: &str) -> String { format!("「{}」은 아직 열 수 없는 형식입니다. .folc · .pas.json · HTML 파일을 골라 주세요", n) }
pub const AUTO_NONE: &str = "자동 저장이 아직 없습니다";
pub const AUTO_EMPTY: &str = "그 칸은 비어 있습니다";
/// 자동 저장 한 줄의 글: 「12-26 10:20 · 6페이지 · 손본 칸 3」 (모르는 것은 뺌)
pub fn auto_when(t: &str, pages: i64, n: i64) -> String { let mut s = t.to_string(); if pages > 0 { s += &format!(" · {}페이지", pages); } if n >= 0 { s += &format!(" · 손본 칸 {}", n); } s }
pub fn auto_line(i: i64, when: &str, name: &str, from: &str) -> String { let s = pas_core::docname::stem(name); let s: String = if s.chars().count() > 24 { s.chars().take(23).chain(['…']).collect() } else { s.into() }; [format!("자동저장 {}", i), when.into(), s, from.into()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ") }
pub const AUTO_FOLDER: &str = "폴더에서";
pub const AUTO_FOLDER_TIP: &str = "저장 폴더의 「자동저장」에 있는 것입니다. 이 브라우저에는 없거나 내용이 다릅니다";
pub const AUTO_HERE: &str = "이 브라우저에서";
pub const AUTO_HERE_TIP: &str = "이 브라우저에 남은 것입니다. 저장 폴더에는 없거나 내용이 다릅니다";
pub const AUTO_NEXT: &str = "다음 자동 저장 자리";
pub const AUTO_VOID: &str = "비어 있음";
pub const AUTO_BAD: &str = "읽지 못함";
pub const AUTO_BAD_TIP: &str = "폴더의 자동 저장 파일을 읽지 못해 열 수 없습니다. 다른 칸은 그대로 열 수 있습니다";
pub const AUTO_LOOK: &str = "폴더를 보는 중…";
pub const AUTO_GONE: &str = "그 자동 저장이 그사이 없어졌습니다. 「열기」를 다시 눌러 골라 주세요";
pub const AUTO_MISS: &str = "이름을 읽지 못했습니다";
pub const AUTO_MISS_TIP: &str = "폴더가 잠깐 대답하지 않아 이름과 페이지 수를 모릅니다. 여는 것은 됩니다";
pub const AUTO_NOLOOK: &str = "폴더를 보지 못해 열지 못했습니다. 잠시 뒤 「열기」를 다시 눌러 골라 주세요";
pub const AUTO_BUSY: &str = "이름을 읽는 중…";
pub const AUTO_NOFOLDER: &str = "폴더를 보지 못했습니다";
pub const AUTO_MOVED: &str = "그사이 이 칸에 새 자동 저장이 들어왔습니다. 「열기」를 다시 눌러 골라 주세요";
/// 오른쪽 세로 탭 줄: (번호, 이름, 여는 창, 단추 번호, 설명). 한 줄 더하면 탭이 늘어남. 창은 그 번호로 화면(body) 바로 아래에 만들어 두면 됨
pub const RTABS: &[(&str, &str, &str, &str, &str)] = &[
    ("side", "도구", "#side", "sdTab", "도구 창: 그림 · 칸 넣기 · 고른 칸 · 레이어"),
    ("pages", "편집", "#pePane", "peTog", "페이지 편집: 작은 그림으로 차례 바꾸기"),
];
pub const RT_BAR: &str = "오른쪽 창 탭";
pub const RT_SHUT: &str = "오른쪽 창 닫기";
pub const RT_OPEN: &str = "오른쪽 창 열기";
// v2.6.28 도구창 떼어내기
pub const OUT_SIDE: &str = "도구창";
pub const OUT_LTB: &str = "도구 모음";
pub const OUT_GO_SIDE: &str = "따로 뜨는 창으로 떼어내기 — 다른 모니터로 옮길 수 있음";
pub const OUT_GO_LTB: &str = "도구 모음을 따로 뜨는 창으로 떼어내기";
pub const OUT_BACK: &str = "본 창에 도로 붙이기";
pub const OUT_DONE: &str = "떼어냈습니다. 원하는 모니터로 옮겨 두면 그 자리를 기억합니다. 창을 닫으면 제자리로 돌아옵니다";
pub const OUT_BLOCKED: &str = "브라우저가 새 창을 막아 떼어내지 못했습니다. 주소 줄 오른쪽의 막힌 팝업 표시를 눌러 허용한 뒤 다시 눌러 주세요";
pub const OUT_WAIT: &str = "떼어 둔 도구창이 있습니다. 화면 가장자리의 삼각형을 누르면 그 자리에 다시 뜹니다";
pub const OUT_SIDE_NO: &str = "본 창에서 「그림」이나 「칸」 방식을 고르면\n여기에 도구가 나옵니다";
pub const OUT_LTB_NO: &str = "본 창에서 「그림」이나\n「칸」 방식을 고르면\n도구가 나옵니다";
