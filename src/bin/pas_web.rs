//! PAS 포트폴리오 — 실행 파일 하나로 웹 화면 켜기 (v2.6.11)
//! 두 번 누르면: 포트폴리오 폴더를 찾고 → 가장 최근 문서로 화면을 만들고 → PC 안 뒤쪽 처리(127.0.0.1)를 켜고 → 화면을 띄웁니다.
//! 저장 · 열기 · AI 제안 받기는 뒤쪽 처리가 맡으므로 브라우저에서 폴더를 고를 필요가 없습니다.
//! 쓰는 법: PAS_포트폴리오.exe [--폴더 "C:\Dev\포트폴리오"] [--시안 <이미 만든 시안.html>]
use std::path::PathBuf;

pub const VERSION: &str = "PAS v2.6.29";

/// 업데이터가 「PAS 화면 프로그램」인지 알아보는 표시 (src/upd.rs is_screen)
static MARK: &str = "PAS-WEB-EXE:v1;";

fn main() {
    std::hint::black_box(MARK);
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().to_string()).collect();
    // 탐색기 우클릭: 화면을 켜지 않고 PDF만 만들고 끝남 (파일마다 하나씩 켜지므로 가장 먼저 봄)
    if args.first().map(|a| a == "--do").unwrap_or(false) {
        let Some(w) = args.get(1).and_then(|x| pas_tools::shelljob::What::of(x)) else { std::process::exit(2) };
        std::process::exit(pas_tools::shelljob::run(w, std::env::args_os().skip(3).map(PathBuf::from).collect()));
    }
    #[cfg(windows)]
    { let _ = std::process::Command::new("cmd").args(["/c", "chcp 65001 >nul & title PAS 포트폴리오 (이 창을 닫으면 끝납니다)"]).status(); }
    let mut given: Option<PathBuf> = None;
    let mut sian: Option<PathBuf> = None;
    let mut take: Option<u16> = None;
    let mut want: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--폴더" | "--folder" => { given = args.get(i + 1).map(PathBuf::from); i += 2; }
            "--시안" | "--page" => { sian = args.get(i + 1).map(PathBuf::from); i += 2; }
            "--이어받기" | "--takeover" => { take = args.get(i + 1).and_then(|p| p.parse().ok()); i += 2; }
            "--version" | "판" => { println!("{}", VERSION); return; }
            // 탐색기에서 두 번 누르거나 실행 파일 위에 끌어다 놓은 파일
            a if want.is_none() && !a.starts_with("--") => { want = std::env::args_os().nth(i + 1).map(PathBuf::from).map(|p| if p.is_absolute() { p } else { std::env::current_dir().map(|d| d.join(&p)).unwrap_or(p) }); i += 1; }
            _ => i += 1,
        }
    }
    if let Err(e) = pas_tools::web::run_with(given, sian, VERSION, take, want) {
        eprintln!("[{}] 멈춤: {}", VERSION, e);
        if take.is_some() { std::process::exit(1); } // 업데이트로 켜진 것: 바로 끝내야 옛 버전이 되돌림
        eprintln!("위 글을 클로드에게 그대로 보내 주세요. 아무 키나 누르면 닫힙니다.");
        let _ = std::io::stdin().read_line(&mut String::new());
        std::process::exit(1);
    }
}
