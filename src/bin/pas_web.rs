//! PAS 포트폴리오 — 실행 파일 하나로 웹 화면 켜기 (v2.6.11)
//! 두 번 누르면: 포트폴리오 폴더를 찾고 → 가장 최근 문서로 화면을 만들고 → PC 안 뒤쪽 처리(127.0.0.1)를 켜고 → 화면을 띄웁니다.
//! 저장 · 열기 · AI 제안 받기는 뒤쪽 처리가 맡으므로 브라우저에서 폴더를 고를 필요가 없습니다.
//! 쓰는 법: PAS_포트폴리오.exe [--폴더 "C:\Dev\포트폴리오"] [--시안 <이미 만든 시안.html>]
use std::path::PathBuf;

pub const VERSION: &str = "PAS v2.6.21";

/// 업데이터가 「PAS 화면 프로그램」인지 알아보는 표시 (src/upd.rs is_screen)
static MARK: &str = "PAS-WEB-EXE:v1;";

fn main() {
    std::hint::black_box(MARK);
    #[cfg(windows)]
    { let _ = std::process::Command::new("cmd").args(["/c", "chcp 65001 >nul & title PAS 포트폴리오 (이 창을 닫으면 끝납니다)"]).status(); }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut given: Option<PathBuf> = None;
    let mut sian: Option<PathBuf> = None;
    let mut take: Option<u16> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--폴더" | "--folder" => { given = args.get(i + 1).map(PathBuf::from); i += 2; }
            "--시안" | "--page" => { sian = args.get(i + 1).map(PathBuf::from); i += 2; }
            "--이어받기" | "--takeover" => { take = args.get(i + 1).and_then(|p| p.parse().ok()); i += 2; }
            "--version" | "판" => { println!("{}", VERSION); return; }
            _ => i += 1,
        }
    }
    if let Err(e) = pas_tools::web::run_at(given, sian, VERSION, take) {
        eprintln!("[{}] 멈춤: {}", VERSION, e);
        if take.is_some() { std::process::exit(1); } // 업데이트로 켜진 것: 바로 끝내야 옛 버전이 되돌림
        eprintln!("위 글을 클로드에게 그대로 보내 주세요. 아무 키나 누르면 닫힙니다.");
        let _ = std::io::stdin().read_line(&mut String::new());
        std::process::exit(1);
    }
}
