//! v2.6.17 화면 문구 표 (둘째 묶음): 명령어 창 · 그리기 도구 · 왼쪽 도구 모음. words.rs와 같은 규칙 — 화면 글은 여기에만
pub const TITLE: &str = "명령어 창";
pub const PH: &str = "명령을 적으세요 (H = 모든 명령)";
pub const GRIP: &str = "끌어서 떼거나 아래에 붙이기 · 두 번 누르면 떼기/붙이기";
pub const ROWS_TIP: &str = "끌어서 기록 줄 수 바꾸기 (1~5줄) · 두 번 누르면 5줄/2줄";
pub const LOG_TIP: &str = "지난 기록 펴기 · 접기 (F2)";
pub const HELP_TIP: &str = "모든 명령 보기";
pub const NOCMD: &str = "그런 명령이 없습니다";
pub const CANCEL: &str = "그만둠";
pub const PICK: &str = "칸을 고르고 Enter";
pub const PICK2: &str = "칸을 둘 이상 고르고 Enter";
pub const BASE: &str = "기준점을 누르거나 옮길 거리를 적으세요 (가로,세로 mm)";
pub const TO: &str = "옮길 자리를 누르세요";
pub const TO_COPY: &str = "놓을 자리를 누르세요 (Enter = 끝)";
pub const TO_PASTE: &str = "기준점을 놓을 자리를 누르세요 (Enter = 끝)";
pub const BASE_COPY: &str = "기준점을 누르거나 놓을 거리를 적으세요 (가로,세로 mm)";
pub const COPYQ: &str = "어떻게 복사할까요";
pub const STEPQ: &str = "간격을 고르거나 mm로 적으세요";
pub const F1: &str = "시작 자리를 누르세요";
pub const F2: &str = "끝 자리를 누르세요";
pub const FN: &str = "모두 몇 개로 채울까요";
pub const STEP_HOW: &str = "마우스를 놓을 쪽에 두고 Ctrl+V나 누르기 · 숫자 = 간격(mm) · Enter = 끝";
pub const STEP_GRID: &str = "그리드에 맞게";
pub const STEP_NUM: &str = "간격을 숫자로";
pub const STEP_SAME: &str = "같은 자리";
pub const NO_ROOM: &str = "그쪽에는 자리가 없습니다";
pub const NO_SPOT: &str = "마우스를 페이지 위에 두세요";
pub const NEED_TWO: &str = "간격을 잴 칸을 꼭 두 개 고르세요";
pub const NO_GAP: &str = "두 칸이 겹치거나 비스듬히 놓여 간격을 잴 수 없습니다";
pub fn mm(v: f64) -> String { format!("{}mm", (v * 100.0).round() / 100.0) }
pub fn copied(n: usize) -> String { format!("칸 {}개 복사함 — Ctrl+V 하고 놓을 자리를 누르세요", n) }
pub fn copied_same(n: usize) -> String { format!("칸 {}개 복사함 — Ctrl+V를 누르면 지금 보는 페이지의 같은 자리에 놓입니다", n) }
pub fn copied_base(n: usize) -> String { format!("칸 {}개를 기준점과 함께 복사함", n) }
pub fn copied_step(n: usize) -> String { format!("칸 {}개 등간격 복사 — 마우스가 있는 쪽으로 Ctrl+V", n) }
pub fn fill_label(n: usize, gap: f64) -> String { format!("{}개 · 사이 {}", n, mm(gap)) }
pub fn filled(n: usize, gap: f64) -> String { format!("사이 채우기: 칸 {}개를 더 놓음 (사이 {})", n, mm(gap)) }
pub const P1: &str = "첫 모서리를 누르거나 끌어서 그리세요";
pub const P2: &str = "반대쪽 모서리를 누르거나 너비,높이를 적으세요 (mm)";
pub const L1: &str = "선의 시작점을 누르세요";
pub const L2: &str = "선의 끝점을 누르세요";
pub const M1: &str = "잴 첫 점을 누르세요";
pub const M2: &str = "둘째 점을 누르세요";
pub const EYE: &str = "모양을 가져올 칸을 누르세요";
pub const ANGLE: &str = "돌릴 각도 (시계 방향)";
pub const FACTOR: &str = "비율 (0.5 = 절반 · 200% = 두 배)";
pub const WH: &str = "너비,높이 (mm)";
pub const COLS: &str = "가로 개수";
pub const ROWS: &str = "세로 개수";
pub const GAPX: &str = "가로 사이 간격 (mm)";
pub const GAPY: &str = "세로 사이 간격 (mm)";
pub const GAPDIR: &str = "어느 방향";
pub const GAP: &str = "간격 (mm)";
pub const TROWS: &str = "표의 줄 수";
pub const TCOLS: &str = "표의 칸 수";
pub const COLORQ: &str = "색 이름이나 #RRGGBB";
pub const WIDTHQ: &str = "굵기 (mm · 0 = 없음)";
pub const RADQ: &str = "둥글기 (mm · 0 = 각지게)";
pub const OPQ: &str = "진하기 (0~100)";
pub const PTQ: &str = "글자 크기 (pt)";
pub const TRQ: &str = "자간 (% · 0 = 처음대로)";
pub const LHQ: &str = "줄 간격 (%)";
pub const INQ: &str = "안쪽 여백 (mm)";
pub const HOW: &str = "어떻게";
pub const WHERE: &str = "어디에";
pub const NAMEQ: &str = "칸 견본 이름";
pub const PAGEQ: &str = "페이지 번호";
pub const ZOOMQ: &str = "배율 (%)";
pub const MDQ: &str = "글 (md · 빈 줄에서 Enter = 끝)";
pub const BADNUM: &str = "숫자를 알아볼 수 없습니다";
pub const BADCOL: &str = "색을 알아볼 수 없습니다";
pub const BADOPT: &str = "고를 수 있는 것 가운데 없습니다";
pub const MIR_NONE: &str = "뒤집을 그림이나 도형이 없습니다";
pub const NO_AGAIN: &str = "다시 할 변형이 없습니다";
pub const NO_CLIP: &str = "담아 둔 칸이 없습니다";
pub const NO_COMP: &str = "그 이름의 칸 견본이 없습니다";
pub const NO_COMPS: &str = "등록한 칸 견본이 없습니다 (Ctrl+Shift+G로 등록)";
pub const NO_SHAPE: &str = "도형 칸을 골라 주세요";
pub const NO_TEXT: &str = "글 칸을 하나만 골라 주세요";
pub const NO_PAGE: &str = "그 번호의 페이지가 없습니다";
pub const NO_SAME: &str = "같은 칸이 더 없습니다";
pub const NOFILE: &str = "명령어 표 파일은 PAS_포트폴리오.exe로 연 화면에서 고칠 수 있습니다";
pub const FILE_OPEN: &str = "명령어 표를 메모장으로 열었습니다. 저장하고 돌아오면 바로 반영됩니다";
pub const FILE_NEW: &str = "명령어 표를 다시 읽었습니다";
pub const PAN_ON: &str = "끌어서 화면을 움직이세요 (Esc = 끝)";
pub const MD_TABLE: &str = "표를 글 아래에 넣었습니다";
pub const MD_NOPIC: &str = "그 이름의 그림이 서랍에 없습니다";
pub const LOCKED: &str = "잠긴 칸입니다";
pub const H_TITLE: &str = "PAS 명령어";
pub const H_NOTE: &str = "줄을 누르면 바로 실행합니다. 한글 자판 상태로 적어도 됩니다. 짧은 글쇠는 명령어 표 파일에서 바꿀 수 있습니다";
pub const H_FIND: &str = "명령 찾기";
pub const H_EDIT: &str = "명령어 표 고치기 (메모장)";
pub const SHAPE_NAME: &str = "원";
pub const LINE_NAME: &str = "선";
pub const RECT_NAME: &str = "사각형";
pub const TEXT_NAME: &str = "글";
pub const IMG_NAME: &str = "그림";
pub const TBL_NAME: &str = "표";
pub fn done(name: &str, n: usize) -> String { format!("{}: 칸 {}개", name, n) }
pub fn dist(d: f64, x: f64, y: f64) -> String { format!("거리 {:.2}mm (가로 {:.2} · 세로 {:.2})", d, x, y) }
pub fn selected(n: usize) -> String { format!("칸 {}개를 골랐습니다", n) }
pub fn bad_line(i: usize, why: &str) -> String { format!("명령어 표 {}번째 줄을 건너뜁니다: {}", i, why) }
pub const WHY_FORM: &str = "「글쇠, *명령어, 이름」 꼴이 아닙니다";
pub fn why_unknown(id: &str) -> String { format!("*{}라는 명령어가 없습니다", id) }
pub fn why_dup(k: &str, id: &str) -> String { format!("글쇠 {}를 *{}가 먼저 씁니다", k, id) }
/// 고를 수 있는 것: (글쇠, 보이는 이름, 안에서 쓰는 값)
pub type Opt = (&'static str, &'static str, &'static str);
pub const O_CP: &[Opt] = &[("C", "그냥 복사", "plain"), ("S", "같은 자리", "same"), ("E", "등간격", "step"), ("B", "기준점", "base")];
pub const O_ST: &[Opt] = &[("N", "간격을 숫자로", "num"), ("G", "그리드에 맞게", "grid"), ("F", "있는 간격 따라가기", "follow"), ("B", "사이 채우기", "fill")];
pub const O_ROT: &[Opt] = &[("R", "오른쪽 90°", "90"), ("L", "왼쪽 90°", "-90"), ("B", "180°", "180")];
pub const O_MIR: &[Opt] = &[("H", "좌우", "h"), ("V", "위아래", "v")];
pub const O_FIT: &[Opt] = &[("F", "꽉 채우기", "cover"), ("A", "다 보이기", "contain"), ("C", "그림을 가운데로", "center"), ("R", "칸을 그림 비율로", "frame")];
pub const O_FP: &[Opt] = &[("P", "페이지 전체", "p"), ("M", "여백 안쪽", "m")];
pub const O_SNAP: &[Opt] = &[("T", "켜기/끄기", "t"), ("1", "약하게", "lv0"), ("2", "보통", "lv1"), ("3", "강하게", "lv2"), ("4", "딱 맞춤", "lv3"), ("O", "옆 객체에 붙기", "ob")];
pub const O_GF: &[Opt] = &[("S", "고른 칸", "fit"), ("P", "이 페이지 모두", "fitp")];
pub const O_GRID: &[Opt] = &[("Y", "격자에 넣기", "gridin"), ("N", "안 넣기", "gridout")];
pub const O_AL: &[Opt] = &[("L", "왼쪽", "l"), ("C", "가로 가운데", "c"), ("R", "오른쪽", "r"), ("T", "위", "t"), ("M", "세로 가운데", "m"), ("B", "아래", "b")];
pub const O_DIR: &[Opt] = &[("H", "가로", "gx"), ("V", "세로", "gy")];
pub const O_SS: &[Opt] = &[("W", "너비", "sw"), ("H", "높이", "sh"), ("B", "둘 다", "ss")];
pub const O_DR: &[Opt] = &[("F", "맨 앞", "front"), ("U", "앞으로", "up"), ("D", "뒤로", "down"), ("B", "맨 뒤", "back")];
pub const O_LK: &[Opt] = &[("F", "풀기", "자유"), ("S", "꾸밈만", "꾸밈만"), ("T", "글만", "글만"), ("L", "모두 잠금", "잠김")];
pub const O_TJ: &[Opt] = &[("L", "왼쪽", "왼쪽"), ("C", "가운데", "가운데"), ("R", "오른쪽", "오른쪽"), ("J", "양쪽", "양쪽")];
pub const O_VA: &[Opt] = &[("T", "위", "위"), ("M", "가운데", "가운데"), ("B", "아래", "아래")];
pub const O_PG: &[Opt] = &[("+", "다음", "+"), ("-", "앞", "-")];
pub const O_ZOOM: &[Opt] = &[("A", "한 페이지", "A"), ("+", "크게", "+"), ("-", "작게", "-")];
pub const O_MO: &[Opt] = &[("V", "보기", "#mView"), ("I", "그림 손보기", "#mImg"), ("B", "칸 고치기", "#mBlk")];
pub const O_COL: &[Opt] = &[("K", "검정", "#1B272B"), ("W", "흰색", "#FFFFFF"), ("GY", "회색", "#8A969A"), ("R", "빨강", "#C23B33"), ("O", "주황", "#D9822B"), ("Y", "노랑", "#E8C547"), ("G", "초록", "#3C7A4B"), ("BL", "파랑", "#2F6FDE"), ("N", "없음", "")];
pub const O_MD: &[Opt] = &[("# ", "제목", ""), ("## ", "작은 제목", ""), ("### ", "소제목", ""), ("- ", "목록", ""), ("1. ", "번호 목록", ""), ("> ", "덧붙임", ""), ("| ", "표", ""), ("--- ", "나누는 줄", ""), ("**", "굵게", ""), ("![", "그림", "")];

// 왼쪽 도구 모음: (하는 일, 그림표, 이름, 명령어). 빈 줄 = 나눔선
pub const TOOLS: &[(&str, &str, &str, &str)] = &[
    ("select", "pointer", "고르기 — 누르거나 빈 곳에서 긁어 고름", ""),
    ("cmd", "marquee", "긁어서 고르기 — 칸 위에서도 긁음", "MARQUEE"),
    ("", "", "", ""),
    ("cmd", "type", "글 넣기", "TEXT"),
    ("cmd", "image", "그림 넣기", "IMAGE"),
    ("cmd", "rect", "사각형", "RECTANGLE"),
    ("cmd", "ellipse", "원 · 타원", "ELLIPSE"),
    ("cmd", "line", "선", "LINE"),
    ("cmd", "tablei", "표 넣기", "TABLE"),
    ("cmd", "leada", "꺾쇠 주기", "LEADER"),
    ("cmd", "poly", "도형 고치기", "SHAPE"),
    ("", "", "", ""),
    ("cmd", "move", "옮기기 — 두 점이나 거리로", "MOVE"),
    ("cmd", "copy", "여러 번 복사해 놓기", "COPY B"),
    ("cmd", "copyall", "가로 · 세로로 늘어놓기", "ARRAY"),
    ("cmd", "rotr", "돌리기", "ROTATE"),
    ("cmd", "mirror", "뒤집기", "MIRROR"),
    ("cmd", "scale", "비율로 크기 바꾸기", "SCALE"),
    ("cmd", "pipette", "스포이트 — 다른 칸의 모양 가져오기", "EYEDROPPER"),
    ("cmd", "dim", "거리 재기", "MEASURE"),
    ("", "", "", ""),
    ("cmd", "hand", "화면 움직이기", "PAN"),
    ("cmd", "fitpg", "한 페이지가 다 보이게", "ZOOM A"),
    ("snap", "grid", "칸 모드(그리드 스냅) 켜고 끄기 (F9)", ""),
];
pub const T_FILL: &str = "바탕색";
pub const T_TEXT: &str = "글자색";
pub const T_LINE: &str = "테두리 색";
pub const T_MORE: &str = "다른 색";
pub const T_HIDE: &str = "도구 모음 접기";
pub const T_SHOW: &str = "도구 모음 펴기";
pub const T_BAR: &str = "편집 도구 모음";
