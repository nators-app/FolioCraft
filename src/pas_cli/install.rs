//! 설치 — 이 실행 파일을 %LOCALAPPDATA%\PAS\pas.exe 로 복사, 사용자 PATH에 더함,
//! 이 PC에 있는 AI 앱 설정마다 MCP 서버 「pas」를 등록. 설정을 고치는 일은 모두 pas_tools::aiapps (편집 화면의 「AI 연결」과 같은 것).
//! 지우기 = 등록만 해제(우리 항목 · PATH 항목만 뺌, 파일은 남김).
//! 리눅스 시험: HOME · APPDATA · LOCALAPPDATA 환경 변수로 경로가 바뀜.
use pas_tools::{aiapps, winpath};
use std::io::{BufRead, Write};

fn env() -> aiapps::Env { aiapps::Env::real(crate::VERSION, pas_tools::web::Root::find(None, None).map(|r| r.root)) }

pub fn install() -> Result<(), String> {
    let e = env();
    let dst = aiapps::ensure_exe(&e)?;
    let mut lines = vec![format!("설치: {}", dst.display())];
    let mut failed = vec![];
    // v2.6.11: 포트폴리오 폴더를 기억 (MCP · 화면이 폴더를 몰라도 되게)
    if let Some(r) = pas_tools::web::Root::find(None, None) { crate::remember("포트폴리오", &r.root.to_string_lossy()); lines.push(format!("포트폴리오 폴더: {}", r.root.display())); }
    match winpath::user_path(&e.pas_home(), true) { Ok(s) => lines.push(s), Err(m) => failed.push(("PATH".to_string(), m, String::new())) }
    let mut n = 0;
    for a in aiapps::apps(&e) {
        if a.state == "none" || a.state == "manual" { continue; }
        // 이미 잘 연결된 것도 connect 를 지나감: 새 폴더(스토어판 등)를 채우고 「이미 등록됨」을 알림
        if matches!(a.state, "disabled") { lines.push(format!("{}: {} — 그대로 둠", a.name, a.label)); n += 1; continue; }
        match aiapps::connect(&e, a.id, false) {
            Ok(m) if m.starts_with("연결했습니다") => { n += 1; lines.push(format!("{}: 등록함 ({})", a.name, a.file)); }
            Ok(m) => { n += 1; lines.push(format!("{}: {}", a.name, m)); }
            Err(m) => failed.push((a.name.to_string(), m, if a.state == "foreign" { String::new() } else { aiapps::snippet(&e, a.id).unwrap_or_default() })),
        }
    }
    println!("[{}] 설치를 마쳤습니다{}", crate::VERSION, if failed.is_empty() { String::new() } else { format!(" — 다만 {}곳은 하지 못했습니다", failed.len()) });
    print_failed(&failed);
    for l in &lines { println!("  · {}", l); }
    if n == 0 && failed.is_empty() { println!("  · 이 PC에서 MCP를 쓰는 AI 앱(Claude 데스크톱 · Claude Code · Gemini · Antigravity · ChatGPT/Codex · Grok · VS Code · Cursor · LM Studio)을 찾지 못했습니다. 앱을 깐 뒤 다시 설치를 눌러 주세요."); }
    else if n > 0 { println!("  ※ 등록한 앱은 껐다 다시 켜야 「pas」 도구가 보입니다. 새 명령 창부터 `pas` 를 바로 쓸 수 있습니다."); }
    Ok(())
}
fn print_failed(failed: &[(String, String, String)]) {
    for (name, why, snippet) in failed {
        println!("  ! {}: 못 함 — {}", name, why);
        if !snippet.is_empty() { println!("    직접 넣을 글:"); for l in snippet.lines() { println!("      {}", l); } }
    }
}
pub fn uninstall() -> Result<(), String> {
    let e = env();
    let (mut lines, mut failed) = (vec![], vec![]);
    for a in aiapps::apps(&e) {
        if a.state == "none" || a.state == "manual" { continue; }
        match aiapps::disconnect(&e, a.id) { Ok(m) => lines.push(format!("{}: {}", a.name, m)), Err(m) => failed.push((a.name.to_string(), m, String::new())) }
    }
    match winpath::user_path(&e.pas_home(), false) { Ok(s) => lines.push(s), Err(m) => failed.push(("PATH".to_string(), m, String::new())) }
    let what = if failed.is_empty() { "등록을 해제했습니다".to_string() } else { format!("{}곳은 해제하지 못했습니다", failed.len()) };
    println!("[{}] {} (프로그램 파일은 {} 에 그대로 있습니다)", crate::VERSION, what, e.pas_home().display());
    print_failed(&failed);
    for l in &lines { println!("  · {}", l); }
    Ok(())
}

/// 그냥 두 번 눌러 열었을 때 — 한국어 메뉴
pub fn menu() {
    println!("════════════════════════════════════════");
    println!("  PAS 포트폴리오 도구 {}", crate::VERSION);
    println!("════════════════════════════════════════");
    println!("  1  설치 (이 PC에 깔고 AI 앱에 연결)");
    println!("  2  지우기 (AI 앱 연결만 해제)");
    println!("  3  사용법");
    println!("  그 밖의 키: 끝내기");
    print!("번호를 누르고 Enter: ");
    let _ = std::io::stdout().flush();
    let mut s = String::new();
    if std::io::stdin().lock().read_line(&mut s).unwrap_or(0) == 0 { return; }
    let r = match s.trim() { "1" => install(), "2" => uninstall(), "3" => { println!("{}", crate::HELP); Ok(()) } _ => return };
    if let Err(e) = r { println!("멈춤: {}", e); }
    print!("\nEnter를 누르면 닫힙니다… ");
    let _ = std::io::stdout().flush();
    let mut s = String::new();
    let _ = std::io::stdin().lock().read_line(&mut s);
}
