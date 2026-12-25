//! ArtCraft 제품군 찾기 · 켜는 인자 · 도구 가리기. (저장소 README · docs/mcp.md 기준, 이름 말고 로고는 쓰지 않음)
//! 열린 창에는 붙지 않고 늘 창 없는 새 프로세스로 켜, 작가님이 작업 중인 것을 건드리지 않음.
use std::path::PathBuf;

/// (이름, 쓰는 차례 — AI 에게 보여 줌)
const APPS: [(&str, &str); 6] = [
    ("PhotoCraft", "그림 보정: doc_open({\"$doc\":…}) → command_list로 명령 확인 → command_run/command_batch → render_preview → doc_export({\"$new\":\"이름.png\"}) → doc_close. 원본은 사본이라 바뀌지 않음."),
    ("VectorCraft", "도형 합치기: 직선이면 calc_path로 충분. 곡선을 살려야 하면 open_file(svg) → pathfinder → export(svg, {\"$new\":\"이름.svg\"})."),
    ("CadCraft", "도면을 그림으로: open({\"$source\":\"….dwg\"}) → inspect_drawing(단위 · 범위) → calc_scale로 축척 → render(흰 바탕, {\"$new\":\"이름.png\"}) 또는 save(….svg). 단위를 모르면 축척을 적지 말고 작가님께 물음."),
    ("PdfCraft", "인쇄 PDF 검사(읽기만): doc_open → print_readiness → text_fonts → page_images → doc_hidden_info → doc_close. 두 PDF 견주기는 doc_compare."),
    ("GridCraft", "표: open_workbook → inspect_workbook(시트 고르기) → read_range(formatted:true) → 「표.붙여넣기」 명령으로 제안."),
    ("DesignCraft", "레이아웃 파일 보기: open_document → render_page."),
];
pub fn args() -> Vec<String> { ["mcp", "--headless", "--automation-read-root", "{읽는폴더}", "--automation-write-root", "{쓰는폴더}"].iter().map(|s| s.to_string()).collect() }
pub fn how(exe: &std::path::Path) -> Option<&'static str> { let s = exe.file_stem()?.to_string_lossy().to_lowercase(); APPS.iter().find(|a| s == format!("{}-cli", a.0.to_lowercase())).map(|a| a.1) }

/// 이 PC에 깔린 것 (이름, 실행 파일). 켜지는 않음
pub fn find() -> Vec<(String, PathBuf)> {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let mut bases = vec![];
    if let Some(l) = env("LOCALAPPDATA") { bases.extend([l.join("Programs").join("ArtCraft"), l.join("Programs"), l.join("ArtCraft")]); }
    for k in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] { if let Some(p) = env(k) { bases.extend([p.join("ArtCraft"), p]); } }
    let path: Vec<PathBuf> = env("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    APPS.iter().filter_map(|(n, _)| {
        let f = format!("{}-cli{}", n.to_lowercase(), std::env::consts::EXE_SUFFIX);
        bases.iter().flat_map(|b| [b.join(n).join(&f), b.join(n).join("bin").join(&f)]).chain(path.iter().map(|d| d.join(&f))).find(|p| p.is_absolute() && p.is_file()).map(|p| (n.to_string(), p))
    }).collect()
}

/// 어떤 프로그램이든 켤 수 없는 도구: 임의 스크립트 · 화면 누르기 · 인쇄 · 서명 · 주소 열기
pub fn never(tool: &str) -> bool {
    let t = tool.to_lowercase();
    ["run_script", "script", "script_ui", "call_app", "command_line", "eval", "exec", "shell", "bash", "run_shell", "doc_print", "click", "drag", "key", "pointer", "press_key", "pointer_gesture", "type_text", "screenshot", "menu_list", "invoke_menu", "link_open", "link_run_javascript", "action_run"].contains(&t.as_str())
        || ["js_", "ui_", "sign_", "dialog_"].iter().any(|p| t.starts_with(p))
}
/// 켤 때 한 번 더 묻는 도구. 까닭을 돌려줌
pub fn careful(tool: &str, destructive: bool) -> Option<&'static str> {
    let t = tool.to_lowercase();
    let any = |l: &[&str]| l.iter().any(|w| t.split(|c: char| !c.is_ascii_alphanumeric()).any(|x| x == *w));
    if any(&["run", "execute", "batch", "command", "call"]) && !any(&["list", "find", "describe"]) { return Some("이 기능 하나로 그 프로그램의 여러 일을 시킬 수 있습니다"); }
    if any(&["send", "upload", "post", "publish", "share", "email", "mail", "fetch", "download", "http", "url", "web", "browser", "generate"]) { return Some("인터넷으로 보내거나 받을 수 있습니다"); }
    if destructive || any(&["delete", "remove", "erase", "overwrite", "write", "save", "move", "rename", "replace"]) { return Some("파일을 쓰거나 지울 수 있습니다"); }
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sorting() {
        for t in ["run_script", "script", "js_run", "ui_click", "doc_print", "Key"] { assert!(never(t), "{}", t); }
        for t in ["doc_open", "render_page", "print_readiness", "keyframes"] { assert!(!never(t) && careful(t, false).is_none(), "{}", t); }
        for t in ["command_run", "command_batch", "execute", "save", "doc_delete", "send_mail"] { assert!(careful(t, false).is_some(), "{}", t); }
        assert!(careful("command_list", false).is_none() && careful("x", true).is_some());
        assert_eq!(how(std::path::Path::new("/a/photocraft-cli")).map(|s| s.contains("doc_open")), Some(true));
    }
}
