//! 설치 — 이 실행 파일을 %LOCALAPPDATA%\PAS\pas.exe 로 복사, 사용자 PATH에 더함,
//! 이 PC에 있는 AI 앱 설정 파일마다 MCP 서버 「pas」를 등록(다른 등록은 그대로, 고치기 전 시각 붙은 .bak 사본).
//! 지우기 = 등록만 해제(설정 파일의 pas 항목 · PATH 항목만 뺌, 파일은 남김).
//! 리눅스 시험: HOME · APPDATA · LOCALAPPDATA 환경 변수로 경로가 바뀜.
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn exe_name() -> &'static str { if cfg!(windows) { "pas.exe" } else { "pas" } }
pub fn installed_exe() -> PathBuf { crate::pas_home().join(exe_name()) }

/// 등록할 곳 (앱 이름, 설정 파일, 모양)
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shape { McpServers, ClaudeCode, VsCode, Toml }
pub fn targets() -> Vec<(&'static str, PathBuf, Shape)> {
    let h = crate::home();
    let ap = crate::appdata();
    let mut v = vec![
        ("Claude 데스크톱", ap.join("Claude").join("claude_desktop_config.json"), Shape::McpServers),
        ("Claude Code", h.join(".claude.json"), Shape::ClaudeCode),
        ("Gemini CLI", h.join(".gemini").join("settings.json"), Shape::McpServers),
        ("Antigravity", h.join(".gemini").join("config").join("mcp_config.json"), Shape::McpServers),
        ("Antigravity", h.join(".gemini").join("antigravity").join("mcp_config.json"), Shape::McpServers),
        ("ChatGPT 데스크톱 · Codex", h.join(".codex").join("config.toml"), Shape::Toml),
        ("Grok", h.join(".grok").join("config.toml"), Shape::Toml),
        ("VS Code", ap.join("Code").join("User").join("mcp.json"), Shape::VsCode),
    ];
    // v2.6.11: 스토어(MSIX)판 Claude 데스크톱은 설정을 자기 꾸러미 안(Packages\Claude_…\LocalCache\Roaming\Claude)에서 읽음
    //          — 위 자리에만 쓰면 앱이 못 봄. 꾸러미가 있으면 그 안에도 등록.
    if let Ok(rd) = fs::read_dir(crate::local_appdata().join("Packages")) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if !n.starts_with("Claude_") { continue; }
            let c = e.path().join("LocalCache").join("Roaming").join("Claude");
            if c.is_dir() { v.insert(1, ("Claude 데스크톱(스토어판)", c.join("claude_desktop_config.json"), Shape::McpServers)); }
        }
    }
    v
}
/// 앱이 이 PC에 있는지 — 설정 파일이 있거나 그 폴더가 있으면 (Claude Code는 파일이 있어야)
fn present(p: &Path, s: Shape) -> bool { p.exists() || (s != Shape::ClaudeCode && p.parent().map(|d| d.is_dir()).unwrap_or(false)) }

fn backup(p: &Path) -> Result<Option<PathBuf>, String> {
    if !p.exists() { return Ok(None); }
    let b = p.with_file_name(format!("{}.{}.bak", p.file_name().unwrap().to_string_lossy(), crate::stamp()));
    fs::copy(p, &b).map_err(|e| format!("사본을 만들지 못해 건드리지 않음: {} ({})", b.display(), e))?;
    Ok(Some(b))
}
fn entry(s: Shape, exe: &Path) -> Value {
    let cmd = exe.to_string_lossy().to_string();
    match s {
        Shape::VsCode => json!({"type": "stdio", "command": cmd, "args": ["mcp"]}),
        Shape::ClaudeCode => json!({"type": "stdio", "command": cmd, "args": ["mcp"], "env": {}}),
        _ => json!({"command": cmd, "args": ["mcp"]}),
    }
}
/// TOML 글에서 [mcp_servers.pas] 표를 바꾸거나 더함 / 뺌 (다른 내용은 글자 그대로)
pub fn toml_set(text: &str, exe: Option<&Path>) -> String {
    let mut out: Vec<String> = vec![];
    let mut skip = false;
    let is_ours = |l: &str| { let t = l.trim(); t == "[mcp_servers.pas]" || t.starts_with("[mcp_servers.pas.") || t == "[mcp_servers.\"pas\"]" };
    for l in text.lines() {
        let t = l.trim_start();
        if t.starts_with('[') { skip = is_ours(l); }
        if !skip { out.push(l.to_string()); }
    }
    while out.last().map(|l| l.trim().is_empty()).unwrap_or(false) { out.pop(); }
    if let Some(exe) = exe {
        if !out.is_empty() { out.push(String::new()); }
        let p = exe.to_string_lossy();
        // 작은따옴표 = 글자 그대로 (윈도우 \ 를 고칠 필요 없음)
        let lit = if p.contains('\'') { format!("\"{}\"", p.replace('\\', "\\\\").replace('"', "\\\"")) } else { format!("'{}'", p) };
        out.push("[mcp_servers.pas]".into());
        out.push(format!("command = {}", lit));
        out.push("args = [\"mcp\"]".into());
    }
    out.join("\n") + "\n"
}

/// 한 곳에 등록(exe=Some) 또는 해제(None). 돌려줌: 한 줄 결과
pub fn register_one(name: &str, p: &Path, s: Shape, exe: Option<&Path>) -> Result<String, String> {
    let text = if p.exists() { fs::read_to_string(p).map_err(|e| format!("읽지 못함 ({})", e))? } else { String::new() };
    let new_text = if s == Shape::Toml { toml_set(&text, exe) } else {
        let mut v: Value = if text.trim().is_empty() { json!({}) } else { serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| "설정 파일이 JSON이 아니어서(주석 등) 건드리지 않았습니다 — 직접 넣어 주세요".to_string())? };
        if !v.is_object() { return Err("설정 파일 모양이 예상과 달라 건드리지 않았습니다".into()); }
        let key = if s == Shape::VsCode { "servers" } else { "mcpServers" };
        match exe {
            Some(exe) => { if !v[key].is_object() { v[key] = json!({}); } v[key]["pas"] = entry(s, exe); }
            None => { match v.get_mut(key).and_then(|m| m.as_object_mut()) { Some(m) if m.contains_key("pas") => { m.shift_remove("pas"); } _ => return Ok(format!("{}: 등록이 없어 그대로 둠", name)) } }
        }
        serde_json::to_string_pretty(&v).unwrap() + "\n"
    };
    if new_text == text { return Ok(format!("{}: 이미 {}", name, if exe.is_some() { "등록됨" } else { "해제됨" })); }
    let b = backup(p)?;
    if let Some(d) = p.parent() { fs::create_dir_all(d).map_err(|e| e.to_string())?; }
    fs::write(p, new_text).map_err(|e| format!("쓰지 못함 ({})", e))?;
    Ok(format!("{}: {} ({}){}", name, if exe.is_some() { "등록함" } else { "등록 해제함" }, p.display(), b.map(|b| format!(" · 사본 {}", b.file_name().unwrap().to_string_lossy())).unwrap_or_default()))
}

/// 사용자 PATH (윈도우 HKCU\Environment) 에 폴더 더하기 / 빼기
fn user_path(dir: &Path, add: bool) -> Result<String, String> {
    if !cfg!(windows) { return Ok(format!("PATH: 윈도우가 아니라 건너뜀 (필요하면 {} 를 PATH에)", dir.display())); }
    let o = crate::export::hidden(Command::new("reg").args(["query", "HKCU\\Environment", "/v", "Path"])).output().map_err(|e| e.to_string())?;
    let t = String::from_utf8_lossy(&o.stdout).to_string();
    let (kind, cur) = t.lines().find(|l| l.trim_start().starts_with("Path") || l.trim_start().starts_with("PATH")).and_then(|l| {
        let k = if l.contains("REG_EXPAND_SZ") { "REG_EXPAND_SZ" } else { "REG_SZ" };
        l.split(k).nth(1).map(|v| (k, v.trim().to_string()))
    }).unwrap_or(("REG_EXPAND_SZ", String::new()));
    let d = dir.to_string_lossy().to_string();
    let mut parts: Vec<String> = cur.split(';').filter(|x| !x.trim().is_empty()).map(|x| x.to_string()).collect();
    let has = parts.iter().any(|x| x.trim_end_matches('\\').eq_ignore_ascii_case(d.trim_end_matches('\\')));
    if add == has { return Ok(format!("PATH: 이미 {}", if add { "들어 있음" } else { "빠져 있음" })); }
    if add { parts.push(d.clone()); } else { parts.retain(|x| !x.trim_end_matches('\\').eq_ignore_ascii_case(d.trim_end_matches('\\'))); }
    let newv = parts.join(";");
    // reg add 는 setx 와 달리 1024자에서 자르지 않음
    let st = crate::export::hidden(Command::new("reg").args(["add", "HKCU\\Environment", "/v", "Path", "/t", kind, "/d", &newv, "/f"])).status().map_err(|e| e.to_string())?;
    if !st.success() { return Err("PATH를 바꾸지 못했습니다".into()); }
    // 열려 있는 프로그램에 환경이 바뀌었다고 알림 (setx 가 알림을 보냄 — 값은 PAS 폴더라 짧음)
    let _ = crate::export::hidden(Command::new("setx").args(["PAS_HOME", &crate::pas_home().to_string_lossy()])).stdout(std::process::Stdio::null()).status();
    Ok(format!("PATH: {} {}", d, if add { "더함" } else { "뺌" }))
}

pub fn install() -> Result<(), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let dst = installed_exe();
    fs::create_dir_all(crate::pas_home()).map_err(|e| format!("{}: 폴더를 만들지 못함 ({})", crate::pas_home().display(), e))?;
    let same = fs::canonicalize(&me).ok() == fs::canonicalize(&dst).ok();
    let mut lines = vec![];
    if !same {
        if dst.exists() { let old = dst.with_file_name(format!("pas_전판_{}{}", crate::stamp(), if cfg!(windows) { ".exe" } else { "" })); let _ = fs::rename(&dst, &old); }
        fs::copy(&me, &dst).map_err(|e| format!("{}로 복사하지 못함 ({}) — 이 프로그램이 열려 있으면 닫고 다시", dst.display(), e))?;
        lines.push(format!("설치: {}", dst.display()));
    } else { lines.push(format!("설치: 이미 이 자리에서 실행 중 ({})", dst.display())); }
    // v2.6.11: 포트폴리오 폴더를 기억 (MCP · 화면이 폴더를 몰라도 되게)
    if let Some(r) = pas_tools::web::Root::find(None, None) { crate::remember("포트폴리오", &r.root.to_string_lossy()); lines.push(format!("포트폴리오 폴더: {}", r.root.display())); }
    match user_path(&crate::pas_home(), true) { Ok(s) => lines.push(s), Err(e) => lines.push(format!("PATH: 못 함 — {}", e)) }
    let mut n = 0;
    // v2.6.11: Claude 데스크톱은 플러그인(.mcpb)으로 연결 — 설정 파일 등록은 겹치지 않게 걷어 냄
    let plugin = me.parent().map(|d| d.join("PAS_포트폴리오.mcpb")).filter(|p| p.exists());
    for (name, p, s) in targets() {
        if !present(&p, s) { continue; }
        if name.starts_with("Claude 데스크톱") {
            if plugin.is_some() && p.exists() { if let Ok(x) = register_one(name, &p, s, None) { if !x.contains("그대로 둠") { lines.push(format!("{} (플러그인으로 바꿈)", x)); } } }
            if plugin.is_some() { continue; }
        }
        match register_one(name, &p, s, Some(&dst)) { Ok(x) => { n += 1; lines.push(x); } Err(e) => lines.push(format!("{}: 못 함 — {}", name, e)) }
    }
    if let Some(pl) = &plugin {
        #[cfg(windows)]
        { let _ = Command::new("cmd").args(["/c", "start", ""]).arg(pl).status(); }
        lines.push(format!("Claude 데스크톱: 플러그인 설치 창을 띄움 — Claude 창에서 「설치」를 눌러 주세요 ({})", pl.display()));
        n += 1;
    }
    println!("[{}] 설치를 마쳤습니다", crate::VERSION);
    for l in &lines { println!("  · {}", l); }
    if n == 0 { println!("  · 이 PC에서 MCP를 쓰는 AI 앱(Claude 데스크톱 · Claude Code · Gemini · Antigravity · ChatGPT/Codex · Grok · VS Code)을 찾지 못했습니다. 앱을 깐 뒤 다시 설치를 눌러 주세요."); }
    else { println!("  ※ 등록한 앱은 껐다 다시 켜야 「pas」 도구가 보입니다. 새 명령 창부터 `pas` 를 바로 쓸 수 있습니다."); }
    Ok(())
}
pub fn uninstall() -> Result<(), String> {
    let mut lines = vec![];
    for (name, p, s) in targets() {
        if !p.exists() { continue; }
        match register_one(name, &p, s, None) { Ok(x) => lines.push(x), Err(e) => lines.push(format!("{}: 못 함 — {}", name, e)) }
    }
    match user_path(&crate::pas_home(), false) { Ok(s) => lines.push(s), Err(e) => lines.push(format!("PATH: 못 함 — {}", e)) }
    println!("[{}] 등록을 해제했습니다 (프로그램 파일은 {} 에 그대로 있습니다)", crate::VERSION, crate::pas_home().display());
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
