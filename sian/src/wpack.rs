//! 「패키지 만들기」 · 「HTML로 내보내기」의 화면 문구와 모양 (동작 코드 packw.rs · htmlout.rs와 섞지 않음)
pub const TITLE: &str = "패키지 만들기";
pub const LEAD: &str = "고른 폴더 안에 새 폴더를 만들어 문서, PDF, 페이지가 쓴 그림과 글을 페이지별로 모읍니다. 원본 파일은 그대로 두고 복사만 합니다.";
pub const NEED: &str = "패키지는 PAS 프로그램으로 켰을 때 만들 수 있습니다";
pub const LOOK: &str = "무엇이 들어가는지 보는 중…";
pub const LOOK_UP: &str = "저장하지 않은 그림을 담는 중";
/// 보는 동안: 하는 일 · 다 본 수 / 모두
pub fn looking(what: &str, at: u64, all: u64) -> String { if all > 0 { format!("{} · 그림 {}/{}", what, at, all) } else if what.is_empty() { LOOK.into() } else { format!("{}…", what) } }
/// (안쪽 값, 이름, 설명, 처음에 켜 둠)
pub const OPTS: [(&str, &str, &str, bool); 4] = [
    ("doc", "문서 파일", "다른 PC의 PAS에서 이 폴더만으로 다시 열어 고칠 수 있습니다", true),
    ("pdf", "PDF", "전체 페이지를 인쇄용으로 만듭니다", true),
    ("smart", "스마트 오브젝트", "도형은 svg 파일로, 쓴 등록 칸은 정보 파일(json)로 하나씩 넣습니다", true),
    ("font", "Pretendard 글꼴", "프로그램에 든 무료 글꼴을 라이선스 글과 함께 넣습니다. 다른 글꼴은 이름만 적습니다", false),
];
pub const WARN_DOC: &str = "문서 파일에 인적사항과 도장 메모, 작업 기록이 들어 있습니다. 남에게 줄 때는 문서 파일을 빼세요.";
pub const WARN_ALL: &str = "페이지에 적은 이름과 연락처는 PDF와 글 파일에도 그대로 나옵니다.";
pub const WARN_OUT: &str = "문서 파일을 빼면 숨긴 칸의 글과 뺀 묶음의 페이지도 넣지 않습니다.";
pub const WHERE: &str = "만들 곳";
pub const NOWHERE: &str = "아직 고르지 않았습니다";
pub const PICK: &str = "폴더 고르기";
pub const GO: &str = "만들기";
pub const STOP: &str = "멈춤";
pub const STOPPING: &str = "멈추는 중…";
pub const STOPPED: &str = "멈췄습니다. 만들던 폴더는 치웠습니다.";
pub const CLOSE: &str = "닫기";
pub const OPEN: &str = "폴더 열기";
pub const DONE: &str = "패키지를 만들었습니다";
pub const FULL: &str = "고른 디스크에 빈 자리가 모자랄 수 있습니다. 다른 폴더를 고르거나 자리를 비워 주세요.";
pub fn sum(pages: u64, pics: u64) -> String { format!("{}페이지 · 그림 {}개", pages, pics) }
pub fn size(b: f64) -> String { if b >= 1e9 { format!("{:.1}GB", b / 1_073_741_824.0) } else { format!("{:.1}MB", (b / 1_048_576.0).max(0.1)) } }
pub fn about(b: f64) -> String { format!("약 {} (PDF 제외)", size(b)) }
pub fn free(b: f64) -> String { format!("빈 자리 {}", size(b)) }
pub fn miss(n: usize) -> String { format!("찾지 못한 그림 {}개", n) }
pub const MISS_NOTE: &str = "이 그림은 빼고 만들고, 목록에 적어 둡니다.";
pub fn no_pdf(why: &str) -> String { format!("PDF는 만들지 못해 빼고 담았습니다. {}", why.trim_start_matches("브라우저가 PDF로 바꾸지 못했습니다. ")) }
pub fn done(files: u64, b: f64) -> String { format!("파일 {}개 · {}", files, size(b)) }

pub const H_TITLE: &str = "HTML로 내보내기";
pub const H_LEAD: &str = "고른 페이지를 파일 하나로 만듭니다. 받은 사람은 프로그램 없이 웹 브라우저로 열어 봅니다.";
/// (안쪽 값, 이름)
pub const H_SCOPE: [(&str, &str); 4] = [("전체", "전체 페이지"), ("쪽", "지금 페이지"), ("묶음", "지금 묶음"), ("골라", "페이지 번호로 고르기")];
pub const H_RANGE: &str = "예: 1-3, 5";
pub const H_NOTE: &str = "검수 도장, 작업 기록, 숨긴 칸, 용지 완전히 밖에 있는 칸은 들어가지 않습니다. 페이지에 적은 이름과 연락처는 그대로 나옵니다.";
pub const H_PICS: &str = "그림";
pub const H_USES: [&str; 3] = ["원본 그대로 (파일이 큼)", "선명하게 (200dpi)", "가볍게 (150dpi)"];
pub const H_GO: &str = "내보내기";
pub const H_NONE: &str = "내보낼 페이지가 없습니다";
pub const H_BAD: &str = "페이지 번호를 다시 적어 주세요. 예: 1-3, 5";
pub fn h_at(i: usize, n: usize) -> String { format!("페이지를 담는 중 {}/{}", i, n) }
pub fn h_done(name: &str, dir: &str) -> String { if dir.is_empty() { format!("「{}」을 내려받았습니다", name) } else { format!("「{}」 폴더에 「{}」을 저장했습니다", dir, name) } }
pub fn h_fonts(l: &[String]) -> String { format!("이 글꼴은 파일에 넣지 못했습니다. 받는 PC에 없으면 비슷한 글꼴로 보입니다: {}", l.join(", ")) }

pub const CSS: &str = "\
.bld .pkw{width:min(560px,calc(94vw/var(--uiz,1)));background:var(--sf);color:var(--t1);line-height:1.55}.pkw p{margin:6px 0}\
.pkw .pko{display:flex;gap:8px;align-items:flex-start;padding:6px 0;border-top:1px solid var(--line);cursor:pointer}.pkw .pko input{margin-top:3px;flex:none}.pkw .pko small{display:block;color:var(--t2);font-size:11.5px}\
.pkw .pkn{background:var(--sf2);border-radius:7px;padding:8px 10px;margin:8px 0}.pkw .pkn p{margin:2px 0}\
.pkw .pkw1{display:flex;gap:8px;align-items:center;margin:8px 0}.pkw .pkw1>span{flex:1;min-width:0;overflow-wrap:anywhere}.pkw .pkw1>b{flex:none}\
.pkw .pkb{display:flex;gap:8px;justify-content:flex-end;margin-top:10px}.pkw .pkb button,.pkw .pkw1 button{flex:none}\
.pkw .pkl{max-height:calc(24vh/var(--uiz,1));overflow:auto;font-size:11.5px;overflow-wrap:anywhere}.pkw progress{width:100%;height:10px}\
.pkw .pkr{display:grid;grid-template-columns:auto 1fr;gap:8px 12px;align-items:center;margin:8px 0}.pkw select,.pkw input[type=text]{font:inherit;background:var(--sf);color:var(--t1);border:1px solid var(--line2);border-radius:6px;padding:5px 8px;min-width:0}\
.pkw button[disabled]{opacity:.45;cursor:default}.pkw #hxMsg{white-space:pre-line}.pkw .bad{color:var(--bad,#C2410C)}\
@media print{#pkDlg,#hxDlg{display:none!important}}body.prt #pkDlg,body.prt #hxDlg{display:none!important}";
